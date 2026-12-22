// The map's toolbar and the options of each tool.
import { button, el, helpLink, session } from "./app.js";
import { stopAiming } from "./mapaim.js";
import { doorOptions } from "./mapdoors.js";
import { drawWalls } from "./mapdraw.js";
import { drawOptionsList } from "./mapdrawings.js";
import { layerOptions } from "./maplayers.js";
import { edit } from "./mapmoving.js";
import { overlayOptions, triggerOptions } from "./mapoverlay.js";
import { endRun, removeArea } from "./mappaint.js";
import { manyOptions } from "./mappicked.js";
import { clearRuler } from "./mapruler.js";
import { openMaps } from "./mapsettings.js";
import { drawing, state } from "./mapstate.js";
import { groundsOf, looksOf } from "./maptiles.js";
import { undo } from "./mapundo.js";

/** The GM's choice of free move (see Free move in docs/engine/maps.md). */
export function freeMoveSwitch() {
  if (!session.gm) {
    return "";
  }
  const asIs = session.summary.free_move;
  const words = { scenario: "as the scenario says", system: "as the game says" };
  // A map may say for itself, where the GM has not (the map's own distances pass time)
  const says = asIs.maps?.[state.map?.id] === undefined ? words[asIs.set_by] : "as this map says";
  const rules = `Free move: ${says ?? "as the rules say"}`;
  const picker = el(
    "select",
    {
      ariaLabel: "Free move",
      // It is the whole world's, players' tokens too, not only the GM's drags
      title: "Free move is for everyone at the table: while it is on, nobody's move uses the rules, and no door or trap goes off.",
      onchange: () => edit({ kind: "free_move", on: JSON.parse(picker.value) }),
    },
    el("option", { value: "null" }, asIs.set_by === "gm" ? "Free move: as the rules say" : rules),
    el("option", { value: "true" }, "Free move: on, for everyone"),
    el("option", { value: "false" }, "Free move: off, for everyone"),
  );
  picker.value = asIs.set_by === "gm" ? String(asIs.on) : "null";
  return picker;
}

/** The tools there are, each a press of a button away: those everyone has,
 * and those only the GM has, which change the map, apart under a heading. */
function toolList() {
  return {
    everyone: [
      ["select", "Select"],
      ["ruler", "Ruler"],
      ["ping", "Ping"],
      ["draw", "Draw"],
      ...(session.gm || state.map?.layers?.length ? [["layers", "Layers"]] : []),
    ],
    gm: session.gm
      ? [
        ["many", "Select many"], ["walls", "Walls"], ["doors", "Doors"], ["land", "Land"], ["areas", "Areas"], ["sites", "Sites"], ["triggers", "Triggers"],
        ["fog", "Fog"], ["light", "Light"], ["overlay", "Overlay"], ["maps", "Maps"], ["undo", "Undo"],
      ]
      : [],
  };
}

export function drawToolbar() {
  const held = JSON.stringify([state.tool, session.gm, Boolean(state.map?.layers?.length)]);
  if (state.parts.toolbar.dataset.held === held) {
    return;
  }
  state.parts.toolbar.dataset.held = held;
  const tool = ([name, label]) => {
    const b = button(label, () => chooseTool(name), state.tool === name ? "map-tool is-held" : "map-tool");
    b.ariaPressed = String(state.tool === name);
    return b;
  };
  const tools = toolList();
  state.parts.toolbar.replaceChildren(
    ...tools.everyone.map(tool),
    ...(tools.gm.length > 0
      ? [el("div", { className: "map-tool-group", role: "group", ariaLabel: "Design tools" }, el("span", { className: "map-tool-heading" }, "Design tools"), ...tools.gm.map(tool))]
      : []),
  );
  state.parts.stage.dataset.tool = state.tool;
}

/** Puts the ordinary pointer in hand, as a world opens: a tool kept from
 * another world's drawing is not the table's to find in play. */
export function pointerInHand() {
  if (state.tool === "select") {
    return;
  }
  if (!state.parts) {
    state.tool = "select";
    return;
  }
  chooseTool("select");
}

/** Takes the Triggers tool in hand, as the Endings tab asks for a trigger
 * which ends the scenario. */
export function triggersInHand() {
  if (state.parts && state.tool !== "triggers") {
    chooseTool("triggers");
  }
}

function chooseTool(name) {
  if (name === "maps") {
    return openMaps();
  }
  if (name === "undo") {
    return undo();
  }
  if (name === "layers" && state.tool !== "layers") {
    state.parts.stage.dataset.tool = name;
  }
  clearRuler();
  stopAiming();
  endRun();
  state.tool = name;
  state.parts.status.textContent = toolHint(name);
  drawOptions();
  drawToolbar();
  if (state.map) {
    drawWalls();
  }
}

/** What the Land and Areas tools say, by how they paint. `using` is where
 * the map is not the one in hand, as the workshop's tools draw one: its
 * `grid`, how it paints (`how`) and the kind of paint (`kind`). */
function paintHint(what, using = {}) {
  const grid = using.grid ?? state.map?.grid;
  const how = grid?.kind === "measured" ? "brush" : using.how ?? drawing.how;
  const kind = using.kind ?? drawing.land.kind;
  const to = what === "land" ? "paint it" : "mark it";
  // A ground is chosen, not named (a play-test, 2026-11-30)
  const named = what !== "land" ? "Name the area" : kind === "ground" ? "Choose a ground" : "Name the land";
  if (how === "fill" && what === "land") {
    return `${named}, then click a cell to paint all that is joined to it, up to the walls.`;
  }
  if (how === "box") {
    return `${named}, then drag a box to ${to} every cell in it.`;
  }
  return `${named}, then drag over cells to ${to}.`;
}

/** What a tool says on the status line as it is chosen. */
export function toolHint(name, using = {}) {
  const said = {
    ruler: "Press and drag to measure. Each click adds a corner, and Esc clears it.",
    ping: session?.gm ? "Click to flash a point for everyone. Shift moves their view there too." : "Click to flash a point for everyone.",
    walls: (using.grid ?? state.map?.grid)?.kind === "hex"
      ? "Click the side of a cell to add a wall. Click a wall to remove it."
      : "Click corners to draw, on a wall or not. Esc ends the run. Click a wall twice in one place to remove it.",
    land: paintHint("land", using),
    areas: paintHint("area", using),
    fog: "Choose how the map hides things. Drag over cells to reveal or hide them.",
    light: "Set the light where nothing else gives any. Lights are things, placed like any other.",
    layers: session?.gm
      ? "Turn layers off and on for yourself, show them to players, and add marks by clicking the map."
      : "Turn layers off and on. This is your own choice, and changes nothing in the game.",
    overlay: "What only you can see over the map.",
    triggers: "Click the map to add a trigger there, or right-click anywhere at any time.",
    sites: "Click a cell to put a site there, a place which leads to another map. Click a site to change it.",
    many: "Drag a box round what to choose, or Shift-click. Drag any of them to move them all.",
    draw: "Drag to draw, or click for text. Drawings are table talk, not part of the game.",
    doors: "Choose a door, then click beside a cell's side to put it there, in any wall. Drag a door's circle to move it, and its ends to turn or lengthen it.",
  };
  return said[name] ?? "";
}

/** A tool's choice, with its label. */
const field = (label, control) => el("label", { className: "map-option" }, label, control);

/** A box for `held[key]`, offering the names in `list`, a datalist's id. */
function textBox(held, key, list) {
  const box = el("input", {
    type: "text",
    value: held[key],
    oninput: () => {
      held[key] = box.value;
    },
  });
  box.setAttribute("list", list);
  return box;
}

/** A box to tick for `held[key]`. */
const tickBox = (held, key) => el("input", {
  type: "checkbox",
  checked: held[key],
  onchange: (event) => {
    held[key] = event.target.checked;
  },
});

const nameList = (id, list) => el("datalist", { id }, ...list.map((value) => el("option", { value })));

/** The **Walls** tool's choices: what a wall stops, and its look. */
function wallOptions() {
  const stops = el(
    "select",
    {
      onchange: () => {
        drawing.stops = JSON.parse(stops.value);
      },
    },
    el("option", { value: '["move","senses"]' }, "Movement and sight"),
    el("option", { value: '["move"]' }, "Movement only"),
    el("option", { value: '["senses"]' }, "Sight only"),
  );
  stops.value = JSON.stringify(drawing.stops);
  const shown = [field("A wall stops", stops)];
  const looks = looksOf(state.map);
  if (looks.length) {
    const look = el(
      "select",
      {
        onchange: () => {
          drawing.look = look.value;
        },
      },
      el("option", { value: "" }, state.map.wall_look ? "As the map's walls" : "Plain"),
      ...looks.map((l) => el("option", { value: l.name }, l.label)),
    );
    look.value = looks.some((l) => l.name === drawing.look) ? drawing.look : "";
    look.ariaLabel = "Look";
    shown.push(field("Look", look));
  }
  return shown;
}

/** The **Land** tool's choices: terrain, which rules read, or a ground of the
 * map's tile sets, which is for the eye alone (see Tile sets in
 * docs/dsl/maps.md). */
function landOptions() {
  const kind = el(
    "select",
    {
      onchange: () => {
        drawing.land.kind = kind.value;
        drawOptions();
        state.parts.status.textContent = toolHint("land");
      },
    },
    el("option", { value: "terrain" }, "Terrain"),
    el("option", { value: "ground" }, "Ground"),
  );
  kind.value = drawing.land.kind;
  kind.ariaLabel = "Paint";
  return [
    paintHowField(["brush", "fill", "box"]),
    field("Paint", kind),
    ...(drawing.land.kind === "ground"
      ? [...groundOptions(), helpLink("maps", "How to paint maps", "help-words")]
      : terrainOptions()),
  ];
}

/** The **Land** tool's choices for terrain: its name and colour. */
function terrainOptions() {
  const color = el("input", {
    type: "color",
    value: drawing.land.color,
    oninput: () => {
      drawing.land.color = color.value;
    },
  });
  return [
    field("Land", textBox(drawing.land, "name", "map-land-names")),
    nameList("map-land-names", (state.map?.terrain ?? []).map((t) => t.name)),
    field("Colour", color),
    field("Rub out", tickBox(drawing.land, "off")),
  ];
}

/** The **Areas** tool's choices. */
function areaOptions() {
  return [
    paintHowField(["brush", "box"]),
    field("Area", textBox(drawing.area, "label", "map-area-names")),
    nameList("map-area-names", (state.map?.regions ?? []).map((r) => r.label || r.name)),
    field("GM only", tickBox(drawing.area, "hidden")),
    field("Rub out", tickBox(drawing.area, "off")),
    button("Remove area", removeArea),
  ];
}

/** What each tool asks, for those which ask anything. */
const TOOL_OPTIONS = {
  walls: () => wallOptions(),
  land: () => landOptions(),
  areas: () => areaOptions(),
  fog: () => fogOptions(),
  light: () => lightOptions(),
  layers: () => layerOptions(field),
  overlay: () => overlayOptions(field),
  triggers: () => triggerOptions(),
  draw: () => drawOptionsList(field),
  doors: () => doorOptions(field),
  many: () => manyOptions(),
};

/** What a tool asks, by the status line. */
export function drawOptions() {
  const shown = TOOL_OPTIONS[state.tool]?.() ?? [];
  // The tool's rows are given room of their own: the stage keeps the height
  // it had as they open, so the map is not squeezed, and its bottom hidden
  // behind them, and the page grows instead. Layers' list and the Doors
  // tool's are not rows: they float over the map's edge, so nothing moves and
  // the page never scrolls (see Layers and Doors in PAGE.md)
  const { stage, options } = state.parts;
  const floating = state.tool === "layers" || state.tool === "doors";
  const opening = shown.length > 0 && options.hidden;
  if (shown.length === 0) {
    stage.style.minHeight = "";
  } else if (opening && !floating) {
    stage.style.minHeight = `${stage.offsetHeight}px`;
  }
  options.classList.toggle("map-options-float", floating && shown.length > 0);
  // Clear of the tools beside the map and above the tool's own line, so the
  // box never hides the words which explain it (kept as the window changes)
  clearOfHint(state);
  if (!state.floatKept) {
    state.floatKept = true;
    addEventListener("resize", () => clearOfHint(state));
  }
  options.classList.toggle("map-options-doors", state.tool === "doors" && shown.length > 0);
  options.hidden = shown.length === 0;
  state.parts.options.replaceChildren(...shown.filter((x) => x));
}

/** A floating box's foot just above the tool's own line, where it is
 * measured as the box opens and as the window changes. */
function clearOfHint(state) {
  const { options, status, toolbar } = state.parts;
  // Clear of the tools beside the map, wherever their edge is: at 1366 by 768
  // the GM's are in two columns, wider than the 9rem the float began at
  const edge = toolbar.getBoundingClientRect().right;
  const beside = options.classList.contains("map-options-float") && edge > 0 && edge < innerWidth / 2;
  options.style.setProperty("--float-left", beside ? `${Math.ceil(edge) + 8}px` : "");
  const hint = status.getBoundingClientRect();
  const above = options.classList.contains("map-options-float") && hint.height > 0 && hint.top > 0;
  options.style.setProperty("--float-bottom", above ? `${Math.ceil(innerHeight - hint.top) + 4}px` : "");
}

/** How to paint, for the Land and Areas tools: with a brush dragged over
 * cells, by filling what is joined to one, or by a dragged box. A measured
 * map has only the brush. */
function paintHowField(which) {
  if (state.map?.grid.kind === "measured") {
    return null;
  }
  const names = { brush: "Brush", fill: "Fill", box: "Box" };
  const how = el(
    "select",
    {
      onchange: () => {
        drawing.how = how.value;
        state.parts.status.textContent = toolHint(state.tool);
      },
    },
    ...which.map((w) => el("option", { value: w }, names[w])),
  );
  if (!which.includes(drawing.how)) {
    drawing.how = "brush";
  }
  how.value = drawing.how;
  how.ariaLabel = "Paint with";
  return field("Paint with", how);
}

/** The **Land** tool's choices for a ground: the map's sets' grounds, each
 * with a little of its picture. */
function groundOptions() {
  const grounds = groundsOf(state.map);
  if (grounds.length === 0) {
    return [el("p", { className: "hint" }, state.map?.tilesets?.length
      ? "The map's tile sets are not here yet."
      : "Choose this map's tile sets in the Maps dialog first.")];
  }
  if (!grounds.some((g) => g.name === drawing.land.ground)) {
    drawing.land.ground = grounds[grounds.length - 1].name;
  }
  const swatch = el("span", { className: "map-swatch", role: "img" });
  const show = () => {
    const ground = grounds.find((g) => g.name === drawing.land.ground);
    swatch.ariaLabel = `Picture of ${ground?.label ?? "the ground"}`;
    swatch.title = ground?.label ?? "";
    // A little of its picture: its small copy, where it has one
    const picture = ground?.small?.[0] ?? ground?.images?.[0];
    swatch.style.backgroundImage = picture ? `url("${picture}")` : "";
    swatch.style.backgroundColor = ground?.color ?? "";
  };
  const choice = el(
    "select",
    {
      onchange: () => {
        drawing.land.ground = choice.value;
        show();
      },
    },
    ...grounds.map((g) => el("option", { value: g.name }, g.label)),
  );
  choice.value = drawing.land.ground;
  choice.ariaLabel = "Ground";
  show();
  return [field("Ground", choice), field("Looks like", swatch), field("Rub out", tickBox(drawing.land, "off"))];
}

/** The **Fog** tool's choices (see Who sees what in docs/engine/maps.md). */
function fogOptions() {
  const fog = (body) => edit({ kind: "fog", map: state.map.id, ...body });
  const mode = el(
    "select",
    { onchange: () => edit({ kind: "map", map: state.map.id, set: { fog: mode.value } }) },
    el("option", { value: "off" }, "Off: everyone sees all of it"),
    el("option", { value: "manual" }, "By hand: what is revealed"),
    el("option", { value: "sight" }, "By sight: what characters see"),
  );
  mode.value = state.map?.fog ?? "off";
  const paint = el(
    "select",
    {
      onchange: () => {
        drawing.fog.revealed = paint.value === "reveal";
      },
    },
    el("option", { value: "reveal" }, "Reveal"),
    el("option", { value: "hide" }, "Hide"),
  );
  paint.value = drawing.fog.revealed ? "reveal" : "hide";
  const groups = session.overlay?.groups ?? [];
  const whose = el(
    "select",
    {},
    el("option", { value: "" }, "Everyone"),
    ...groups.map((g) => el("option", { value: g }, g)),
  );
  const reset = () => (whose.value
    ? fog({ reset: true, group: whose.value })
    : fog({ reset: true }));
  return [
    field("Mode", mode),
    field("Dragging", paint),
    button("Reveal all", () => fog({ all: true, revealed: true })),
    button("Hide all", () => fog({ all: true, revealed: false })),
    field("Forget for", whose),
    button("Reset", reset),
  ];
}

/** The **Light** tool's choices. */
function lightOptions() {
  const level = el("input", { type: "number", min: "0", step: "1", value: state.map?.ambient ?? "2" });
  return [
    el("p", { className: "hint" }, "How bright the map is where no light of its own shines: 0 is dark and a higher number is brighter. The game says what each level means."),
    field("Ambient light", level),
    button("Set", () => edit({ kind: "map", map: state.map.id, set: { ambient: level.value } })),
  ];
}
