// The map drawn: its elements, walls and doors, zones, tokens and the GM's tray.
import { button, dialog, el, session } from "./app.js";
import { addEntity } from "./entities.js";
import { Media } from "./media.js";
import { cardFor } from "./map.js";
import { wholeLog } from "./dialogs.js";
import { cellShade, showAsks, stopAiming } from "./mapaim.js";
import { doorEndParts } from "./mapdoors.js";
import { drawDrawings } from "./mapdrawings.js";
import { drawFog, mapChooser, seeAsChooser } from "./mapfog.js";
import { sizeFinds, areaCells, distanceWords, areaName, fillOf, inkOn, middle, namesOnMap, propBoxes, radius, svg, tokenCircles, ZOOM_STEP } from "./mapgeometry.js";
import { cancelled, clicked, pointed, pressed, released } from "./mapinput.js";
import { describe, keyed } from "./mapkeys.js";
import { drawLayers, drawNotes } from "./maplayers.js";
import { drawSiteButtons, drawSites, partyCounts } from "./mapsites.js";
import { cancelDrag, edit, freeMoveOn } from "./mapmoving.js";
import { drawOverlay } from "./mapoverlay.js";
import { endRun } from "./mappaint.js";
import { isFinding, movedName, showNames, watchFinds } from "./mapfind.js";
import { clearRuler } from "./mapruler.js";
import { drawing, many, overlaySwitches, state, tiles, tokens, view } from "./mapstate.js";
import { cellSide, drawGround, looksOf, picturesComing, themeColour, tilePicture } from "./maptiles.js";
import { keyNodes, mapKey, wallKind } from "./mapkey.js";
import { drawOptions, drawToolbar, freeMoveSwitch } from "./maptoolbar.js";
import { grabChip } from "./maptray.js";
import { remindMe } from "./maptriggers.js";
import { undo } from "./mapundo.js";
import { fit, onDrawing, toggleFold, toggleGrid, wheeled, zoomBy } from "./mapview.js";

/** The map can be dragged, which a screen with no pointer gives nothing to
 * show: its first time on one, in this browser, a line says so over the top of
 * the map, which takes no room, and nothing moves for it (see Tools for
 * everyone in docs/page/maps.md). A touch of the map, or a few seconds, puts it away. */
const HINTED = "charming.mapPanHinted";
function panHint(stage) {
  if (!matchMedia("(hover: none) and (pointer: coarse)").matches || localStorage.getItem(HINTED)) {
    return;
  }
  localStorage.setItem(HINTED, "yes");
  const hint = el("p", { className: "map-pan-hint", role: "status" }, "Drag the map to move it. Pinch to zoom.");
  const away = () => {
    clearTimeout(timer);
    hint.classList.add("gone");
    setTimeout(() => hint.remove(), 500);
  };
  const timer = setTimeout(away, 8000);
  stage.addEventListener("pointerdown", away, { once: true });
  stage.append(hint);
}

// The elements of the map, which stay through every redraw of the page.

export function build() {
  const ground = el("canvas", { className: "map-ground" });
  const fog = el("canvas", { className: "map-fog", hidden: true });
  const lower = el("div", { className: "map-layers" });
  const upper = el("div", { className: "map-layers" });
  // The marks' words, over the walls and doors, each in a box of its layer
  const notes = el("div", { className: "map-layers map-notes" });
  const overlay = el("div", { className: "map-overlay" });
  const scenery = svg("g", { class: "map-scenery" });
  const barriers = svg("g", { class: "map-barriers" });
  const regions = svg("g", { class: "map-regions" });
  // Sites, over the fog (below), and the party's count, over what stands
  // (see Sites in docs/page/maps.md)
  const sites = svg("g", { class: "map-sites" });
  const party = svg("g", { class: "map-parties" });
  // Zones are under all else that stands on the map (see Zones in docs/dsl/maps.md).
  const zones = svg("g", { class: "map-zones" });
  const standing = svg("g", { class: "map-tokens" });
  const drawings = svg("g", { class: "map-drawings" });
  // What can be reached is under what stands there, so it does not dim them.
  const reach = svg("g", { class: "map-reaching" });
  const things = svg("svg", { class: "map-things" }, zones, regions, reach, scenery, standing, party, drawings);
  // Over the fog, as a wall runs along the edge of a known cell, and a door
  // half under the black could not be read or pressed; and sites, as one
  // found is known where the land round it is not
  const edges = svg("svg", { class: "map-things map-edges" }, barriers, sites);
  // The GM's names of areas and terrain, over the walls, so a wall never
  // runs through one: the Areas tool's, and the overlay's
  const regionNames = svg("g", { class: "map-region-names" });
  const overlayNames = svg("g", { class: "map-overlay-names" });
  const names = svg("svg", { class: "map-things map-names" }, regionNames, overlayNames);
  const tools = svg("svg", { class: "map-tools" });
  const findNames = svg("g", { class: "map-find-names" });
  const flashes = svg("svg", { class: "map-tools map-flashes" }, findNames);
  // From the bottom, as Drawing the map in docs/page/maps.md has it, but that the ground is
  // solid, so layers under tokens go over it.
  const world = el("div", { className: "map-world" }, ground, lower, things, upper, overlay, fog, edges, names, notes, tools, flashes);
  const seeAsBox = el("span", { className: "map-see-as" });
  // What the map says of itself, over its top edge (see `.map-bands`)
  const notice = el("p", { className: "map-notice", role: "note", hidden: true });
  const warning = el("p", { className: "map-warning", role: "note", hidden: true });
  const stage = el("div", { className: "map-stage" }, world, el("div", { className: "map-bands" }, notice, warning));
  panHint(stage);
  const status = el("p", { className: "map-status", role: "status" });
  // Cut to one line where the bar is, so whole in its title
  new MutationObserver(() => {
    status.title = status.textContent;
  }).observe(status, { childList: true, characterData: true, subtree: true });
  const asks = el("div", { className: "buttons map-asks" });
  const sitesBar = el("div", { className: "buttons map-sites-bar" });
  const options = el("div", { className: "map-options", hidden: true });
  const toolbar = el("div", { className: "map-toolbar", role: "toolbar", ariaLabel: "Map tools" });
  const legend = el("p", { className: "map-legend", hidden: true });
  const name = el("h2", {});
  const about = el("span", { className: "map-about" });
  const chooser = el("span", { className: "map-chooser" });
  const percent = el("output", { className: "map-zoom" });
  const panel = button("Panel", toggleFold, "map-fold");
  // On a phone the Log's whole is one tap away over the map, not a scroll
  // down the page to a panel of its last lines
  const log = button("Log", wholeLog, "map-log");
  log.ariaLabel = "Whole Log";
  // A player's "Open in a window", which the page gives (see A player's
  // windows in docs/page/playing.md).
  const outBox = el("span", { className: "map-out" });
  const tray = el("div", { className: "map-tray" });
  state.pane = el(
    "section",
    { className: "map-pane", ariaLabel: "Map" },
    el("header", { className: "map-head" }, name, about, chooser, seeAsBox, log, panel, outBox),
    el("div", { className: "map-middle" }, toolbar, stage),
    el(
      "div",
      { className: "map-bar" },
      status,
      legend,
      sitesBar,
      asks,
      options,
      el(
        "div",
        { className: "buttons map-view-buttons" },
        button("−", () => zoomBy(1 / ZOOM_STEP), "map-zoom-out"),
        percent,
        button("+", () => zoomBy(ZOOM_STEP), "map-zoom-in"),
        button("Fit", () => fit(true)),
        button("Grid", toggleGrid),
      ),
    ),
    tray,
  );
  watchFinds(standing);
  state.pane.querySelector(".map-zoom-out").ariaLabel = "Zoom out";
  state.pane.querySelector(".map-zoom-in").ariaLabel = "Zoom in";
  state.parts = {
    world, stage, ground, lower, upper, notes, overlay, names, regionNames, overlayNames, warning, fog, edges, reach, regions, sites, party, sitesBar, zones, scenery, barriers, standing, drawings, things, tools, flashes, findNames, status, name, about, chooser, seeAsBox, outBox,
    percent, tray, toolbar, asks, notice, options, legend,
  };
  stage.addEventListener("pointerdown", pressed);
  stage.addEventListener("pointermove", pointed);
  stage.addEventListener("pointerup", released);
  stage.addEventListener("pointercancel", cancelled);
  stage.addEventListener("pointerleave", () => cardFor(null, null));
  stage.addEventListener("lostpointercapture", cancelled);
  stage.addEventListener("wheel", wheeled, { passive: false });
  stage.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    if (session?.gm && state.seeAs == null && state.map) {
      remindMe(onDrawing(event), event.target);
    }
  });
  state.pane.addEventListener("keydown", keyed);
  state.pane.addEventListener("focusin", (event) => {
    const token = event.target.closest?.(".token");
    state.focused = token ? Number(token.dataset.id) : null;
    if (token) {
      describe(state.focused);
    }
  });
  // The map is fitted again as the window changes, or the stage's width by
  // a tenth or more, but not as a scrollbar coming or going changes it by a
  // few pixels, nor as its height alone does: a tool's panel or hint line
  // opening under it takes some of its height, and fitting again would
  // change its scale and place under the pointer. A player's has no tools,
  // so a frame which grows or shrinks by a tenth or more, as the page
  // settles after the map was fitted, fits it again, so it fills the frame,
  // not the top half
  let stageWide = 0;
  let stageHigh = 0;
  let windowMoved = false;
  window.addEventListener("resize", () => {
    windowMoved = true;
  });
  const byATenth = (now, was) => was > 0 && Math.abs(now - was) * 10 >= was;
  new ResizeObserver(() => {
    const wide = stage.clientWidth;
    const high = stage.clientHeight;
    // Not shown, as another tab is: what was last seen stays, so coming back
    // at the same size keeps the zoom and the place the GM left, and is not
    // a map shown for the first time
    if (!wide || !high) {
      return;
    }
    const taller = !session?.gm && byATenth(high, stageHigh);
    if (!view.adjusted && (stageWide === 0 || byATenth(wide, stageWide) || windowMoved || taller)) {
      fit(false);
    }
    stageWide = wide;
    stageHigh = high;
    windowMoved = false;
  }).observe(stage);
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      escaped(event);
    }
    const typing = event.target.closest?.("input, select, textarea");
    if ((event.key === "z" || event.key === "Z") && (event.ctrlKey || event.metaKey) && !event.shiftKey
      && session?.gm && state.map && !typing && !dialog.open) {
      event.preventDefault();
      undo();
    }
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    if ((event.key === "g" || event.key === "G") && plain && state.map && !typing && !dialog.open) {
      toggleGrid();
    }
  });
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => draw(true));
}

/** An Escape gives up the one thing under way: a drag, an aim, the ruler or a
 * run of walls; and with none, puts down the chosen creature, as a click on
 * empty ground does, if nothing else wanted it. */
function escaped(event) {
  if (state.press?.dragging) {
    cancelDrag();
  } else if (state.aiming) {
    stopAiming();
  } else if (state.ruler) {
    clearRuler();
  } else if (drawing.from) {
    endRun();
  } else if (putsDown(event)) {
    clicked(null);
  }
}

/** Whether an Escape is for putting down the chosen creature: nothing else
 * has used it (a dialog, a field, a menu of options open over To hand, an
 * explanation), and one is chosen. */
function putsDown(event) {
  if (event.defaultPrevented || dialog.open || !session) {
    return false;
  }
  if (session.gm ? session.chosen == null : session.mapChosen == null) {
    return false;
  }
  if (event.target.closest?.("input, select, textarea, details, dialog, .why-box")) {
    return false;
  }
  return !document.querySelector("details[open].act-group, details[open].choose-group, details[open].bar-more, button.why[aria-expanded='true']");
}

/** The stretches of a wall or barrier on the drawing. */
export function stretches(line) {
  if (line.edges) {
    return line.edges.map((edge) => state.shape.edge(edge));
  }
  const corners = line.points.map(state.shape.corner);
  return corners.slice(1).map((to, i) => [corners[i], to]);
}

/** What the walls are drawn from, so they are drawn again only when it
 * changes: with a look, its picture's arriving too. */
function wallsKey() {
  return JSON.stringify([state.map.id, state.map.grid, state.map.walls, state.map.barriers, state.tool === "walls", state.tool === "doors", state.map.wall_look, looksOf(state.map), tiles.ready]);
}

/** Only what has changed is drawn again, as a door taken out of the page
 * loses the keyboard's focus, and a wall a pointer is on goes from under
 * it. */
export function drawWalls() {
  markRegions();
  markZones();
  const removing = state.tool === "walls";
  const looks = looksOf(state.map);
  const drawn = wallsKey();
  if (drawn === state.drawnWalls) {
    return;
  }
  state.drawnWalls = drawn;
  const line = ([from, to], kind, id) =>
    svg("line", {
      x1: from.x,
      y1: from.y,
      x2: to.x,
      y2: to.y,
      class: kind,
      ...(id === undefined ? {} : { "data-wall": id }),
    });
  // A wall with a look of the map's sets is a stroke filled with its
  // picture, over a darker edge (see Tile sets in docs/dsl/maps.md)
  const patterns = new Map();
  const lookOf = (wall) => {
    const look = looks.find((l) => l.name === (wall.look ?? state.map.wall_look));
    if (!look || !tilePicture(look.image)) {
      return null;
    }
    if (!patterns.has(look.name)) {
      const side = Number(look.span) * cellSide();
      patterns.set(look.name, svg(
        "pattern",
        { id: `map-look-${patterns.size}`, patternUnits: "userSpaceOnUse", width: side, height: side },
        svg("image", { href: look.image, width: side, height: side, preserveAspectRatio: "none" }),
      ));
    }
    return { look, id: patterns.get(look.name).id };
  };
  const walls = state.map.walls.flatMap((wall) => {
    const kind = { both: "wall", move: "wall move-only", sight: "wall see-through" }[wallKind(wall.stops)];
    const drawnAs = lookOf(wall);
    const width = drawnAs ? Number(drawnAs.look.width) * cellSide() : 0;
    const looked = (part) => {
      const edge = line(part, "wall-edge");
      edge.style.strokeWidth = `${width + 3}px`;
      const face = line(part, `${kind} wall-look`);
      face.style.stroke = `url(#${drawnAs.id})`;
      face.style.strokeWidth = `${width}px`;
      return [edge, face];
    };
    return stretches(wall).flatMap((part) => [
      ...(drawnAs ? looked(part) : [line(part, kind)]),
      ...(removing ? [line(part, "wall-hit", wall.id)] : []),
    ]);
  });
  const defs = patterns.size ? [svg("defs", {}, ...patterns.values())] : [];
  state.parts.barriers.replaceChildren(...defs, ...walls, ...state.map.barriers.flatMap(barrierParts));
}

/** Where a door's knob, or its padlock, of radius `r`, is drawn: at the
 * middle of the door, or along it, or smaller, as covers least of the tokens
 * standing by it, so one there, or in the cell beside it, stays readable. */
function knobPlace(parts_, mean, r) {
  const circles = tokenCircles();
  const [from, to] = parts_[0] ?? [mean, mean];
  const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
  const along = { x: (to.x - from.x) / length, y: (to.y - from.y) / length };
  const reach = Math.max(0, (length * parts_.length) / 2 - r);
  const covered = (x, y, rr) => circles.reduce((sum, c) => sum + Math.max(0, c.r + rr - Math.hypot(c.x - x, c.y - y)), 0);
  let best = { x: mean.x, y: mean.y, scale: 1, over: covered(mean.x, mean.y, r) };
  for (const scale of [1, 0.7]) {
    for (const t of [0, reach / 2, -reach / 2, reach, -reach]) {
      const [x, y] = [mean.x + along.x * t, mean.y + along.y * t];
      const over = covered(x, y, r * scale);
      if (over < best.over - 0.5) {
        best = { x, y, scale, over };
      }
    }
  }
  return best;
}

/** A line, with a circle at its middle to click (see Doors are entities in
 * docs/engine/maps.md). One which stops nothing that moves is drawn dashed. */
function barrierParts(barrier) {
  const open = !barrier.stops.includes("move");
  const locked = Boolean(barrier.locked) && !open;
  const parts_ = stretches(barrier);
  const lines = parts_.map(([from, to]) =>
    svg("line", {
      x1: from.x,
      y1: from.y,
      x2: to.x,
      y2: to.y,
      class: open ? "barrier barrier-open" : locked ? "barrier barrier-locked" : "barrier",
      "data-of": barrier.id,
    })
  );
  const spots = parts_.flat();
  const mean = {
    x: spots.reduce((sum, p) => sum + p.x, 0) / spots.length,
    y: spots.reduce((sum, p) => sum + p.y, 0) / spots.length,
  };
  const { x: knobX, y: knobY, scale: knobScale } = knobPlace(parts_, mean, locked ? 13 : 10);
  const knob = svg(
    "g",
    {
      class: `barrier-knob${open ? " barrier-open" : ""}${locked ? " barrier-locked" : ""}${barrier.hidden ? " token-faded" : ""}`,
      transform: `translate(${knobX} ${knobY})${knobScale === 1 ? "" : ` scale(${knobScale})`}`,
      tabindex: 0,
      role: "button",
      "aria-label": `${barrier.name}, ${open ? "open" : locked ? "locked" : "shut"}`,
      "data-id": barrier.id,
      "data-name": barrier.name,
    },
    svg("title", {}, barrier.name),
    svg("circle", { r: locked ? 13 : 10 }),
    ...(locked ? [
      // A padlock: a shackle over a body
      svg("path", { class: "barrier-lock", d: "M-3.5 -1 V-4 a3.5 3.5 0 0 1 7 0 V-1" }),
      svg("rect", { class: "barrier-lock barrier-lock-body", x: -5.5, y: -1, width: 11, height: 8, rx: 1.5 }),
    ] : []),
  );
  return [...lines, knob, ...doorEndParts(barrier)];
}

/** Each zone the viewer is shown: the cells it covers, in its colour, and
 * its name on the first of them (see Zones in docs/dsl/maps.md). */
function markZones() {
  const marks_ = (state.map.zones ?? []).map((zone) => {
    const shades = zone.cells.map((cell) =>
      svg("polygon", {
        class: zone.color ? "map-zone-cell" : "map-zone-cell map-zone-plain",
        points: state.shape.outline(cell).map((p) => p.join(",")).join(" "),
        ...(zone.color ? { fill: zone.color } : {}),
      }),
    );
    const parts_ = [svg("title", {}, zone.label), ...shades];
    if (zone.cells.length > 0) {
      const first = state.shape.centre(zone.cells[0]);
      parts_.push(svg("text", { class: "map-zone-name", x: first.x, y: first.y, "text-anchor": "middle" }, zone.label));
    }
    return svg("g", { class: "map-zone", "data-zone": zone.label }, ...parts_);
  });
  state.parts.zones.replaceChildren(...marks_);
}

/** The GM's Areas tool shows each region, with its name. */
function markRegions() {
  const shown = state.tool === "areas" ? state.map.regions : [];
  // A region written as an area, a circle or a square, by its cells
  const cellsOf = (region) => (region.cells?.length ? region.cells : areaCells(region.area));
  const marks_ = shown.flatMap((region) => cellsOf(region).map((cell) => cellShade(cell, region.visible === false ? "map-region map-region-secret" : "map-region")));
  state.parts.regions.replaceChildren(...marks_);
  // Its key says the areas which only the GM sees, while they are drawn
  drawLegend();
  // Each name over the walls, in a layer of their own, off the props
  const taken = shown.length ? propBoxes() : [];
  const names = shown
    .filter((region) => cellsOf(region).length)
    .map((region) => {
      const others = shown.filter((other) => other !== region).flatMap(cellsOf);
      return areaName(cellsOf(region), region.label, "map-region-name", others, taken);
    });
  state.parts.regionNames.replaceChildren(...names);
  namesOnMap(state.parts.regionNames);
}

function tokenBars(token, r) {
  const wide = r * 1.5;
  const high = Math.max(3, r * 0.14);
  return token.bars.map((bar, i) => {
    const full = Math.max(0, Math.min(1, Number(bar.value) / Number(bar.max) || 0));
    const y = r + 3 + i * (high + 2);
    return svg(
      "g",
      { class: "token-bar" },
      svg("title", {}, `${bar.name}: ${bar.value} of ${bar.max}`),
      svg("rect", { x: -wide / 2, y, width: wide, height: high, rx: 1, class: "token-bar-back" }),
      svg("rect", { x: -wide / 2, y, width: wide * full, height: high, rx: 1, class: "token-bar-fill" }),
    );
  });
}

function tokenBadges(token, r) {
  return token.badges.map((badge, i) => {
    const wide = Math.max(14, 8 + badge.text.length * 7);
    const x = r * 0.7 - i * (wide + 2);
    const y = -r * 0.95;
    return svg(
      "g",
      { class: "token-badge", transform: `translate(${x} ${y})` },
      svg("title", {}, badge.title ?? badge.text),
      svg("rect", { x: -wide / 2, y: -7, width: wide, height: 14, rx: 7 }),
      svg("text", { "text-anchor": "middle", y: 4 }, badge.text),
    );
  });
}

/** How far above the ground a token is, "up 30", where its `token` says it is
 * off the ground (see The `token` block in docs/dsl/maps.md): at its upper
 * left, as its marks are at its upper right, and its shadow lies lower, so a
 * flyer is not taken for standing beside the one under it. */
function tokenHeight(token, r) {
  if (!token.height) {
    return [];
  }
  const text = `${Number(token.height) < 0 ? "down" : "up"} ${String(token.height).replace("-", "")}`;
  const wide = Math.max(14, 8 + text.length * 6);
  return [
    svg(
      "g",
      { class: "token-height", transform: `translate(${-r * 0.7 + wide / 2 - 4} ${-r * 0.95})` },
      svg("title", {}, heightWords(token)),
      svg("rect", { x: -wide / 2, y: -7, width: wide, height: 14, rx: 7 }),
      svg("text", { "text-anchor": "middle", y: 4 }, text),
    ),
  ];
}

/** "30 feet up", or "5 feet down" below the ground, in the map's words. */
function heightWords(token) {
  const n = Number(token.height);
  return `${distanceWords(state.map, String(token.height).replace("-", ""))} ${n < 0 ? "down" : "up"}`;
}

/** What each mark on the tokens stands for, one line under the map, with the
 * creatures which wear it, as a mark is a letter and the creature is not
 * the reader, e.g. "Marks: B Bloodied (Ogre, Imp), P Prone (Imp)". */
export function drawLegend() {
  const seen = new Map();
  for (const token of state.map.tokens ?? []) {
    for (const badge of token.badges ?? []) {
      const key = `${badge.text} ${badge.title ?? badge.text}`;
      const names = seen.get(key) ?? [];
      if (token.name && !names.includes(token.name)) {
        names.push(token.name);
      }
      seen.set(key, names);
    }
  }
  const words = [...seen].map(([key, names]) => (names.length ? `${key} (${names.join(", ")})` : key)).sort();
  // A pale token is one the players cannot see, said where the GM looks for
  // what a mark means (the GM's map alone has them)
  const pale = (state.map.tokens ?? []).filter((t) => t.hidden && t.name).map((t) => t.name);
  const said = [
    words.length ? `Marks: ${words.join(", ")}` : "",
    pale.length ? `Pale: the players cannot see ${[...new Set(pale)].join(", ")}` : "",
  ].filter(Boolean);
  // What the GM's map says by a line or a colour (walls, areas, land), which
  // players are not told: they see what they may know
  const key = session.gm && state.seeAs == null ? keyNodes(mapKey(state.map, state.tool === "areas" || overlaySwitches.regions), el) : null;
  state.parts.legend.hidden = said.length === 0 && !key;
  state.parts.legend.replaceChildren(said.join(". "), ...(key ? [said.length ? ". " : "", ...key.flatMap((n, i) => [i ? ". " : "", n])] : []));
}

/** A pointer on a token which is the player's own, so it is not told by
 * colour alone. */
function yoursMark(r) {
  return svg(
    "g",
    { class: "token-yours-mark", transform: `translate(${r * 0.7} ${r * 0.75})` },
    svg("title", {}, "You play this one"),
    svg("path", { d: "M0 -8 L2.4 -2.5 L8 -2.5 L3.6 1 L5.2 7 L0 3.5 L-5.2 7 L-3.6 1 L-8 -2.5 L-2.4 -2.5 Z" }),
  );
}

/** What makes a token findable at a glance: a ring, drawn in screen pixels
 * whatever the map's zoom (`sizeFinds` in mapgeometry.js sets it, as the
 * view changes). The player's own token has a ring of its own colour, at
 * least a size; the GM's seated characters a ring just outside the token,
 * and their names, which free seats lack, are shown over every token while
 * one is pointed at, chosen or found (`mapfind.js`; see Reading a map in
 * docs/page/maps.md). */
function findMark(r, own) {
  return svg(
    "g",
    { class: `token-find ${own ? "token-find-own" : "token-find-seated"}`, "data-r": r },
    svg("circle", { class: "token-find-dark" }),
    svg("circle", { class: "token-find-ring" }),
  );
}

/** A crossed eye: the GM sees this, and players do not. */
function hiddenMark(r) {
  return svg(
    "g",
    { class: "token-hidden", transform: `translate(${-r * 0.72} ${-r * 0.72})` },
    svg("circle", { r: 8 }),
    svg("path", { d: "M-5 0 Q0 -4 5 0 Q0 4 -5 0 Z" }),
    svg("line", { x1: -5, y1: 5, x2: 5, y2: -5 }),
  );
}

/** A cross over a token which is down, e.g. dead (see The `token` block in
 * DSL.md), so it is not told by colour alone. */
function downMark(r) {
  const d = r * 0.6;
  return svg(
    "g",
    { class: "token-down-mark" },
    svg("line", { x1: -d, y1: -d, x2: d, y2: d }),
    svg("line", { x1: -d, y1: d, x2: d, y2: -d }),
  );
}

/** A token's portrait, cut to its circle, in place of its letters. */
function portraitParts(token, r) {
  const clip = `portrait-clip-${token.id}`;
  return [
    svg("clipPath", { id: clip }, svg("circle", { r: r - 1 })),
    svg("image", {
      class: "token-portrait",
      href: token.portrait,
      x: -r,
      y: -r,
      width: 2 * r,
      height: 2 * r,
      preserveAspectRatio: "xMidYMid slice",
      "clip-path": `url(#${clip})`,
    }),
  ];
}

function tokenParts(token) {
  const r = radius(token);
  const fill = fillOf(token);
  const size = Math.max(10, Math.min(r * 0.8, 22));
  const title = [token.name, token.height ? `, ${heightWords(token)}` : "", token.down ? " (down)" : "", token.hidden ? " (players cannot see this)" : ""].join("");
  return [
    svg("title", {}, title),
    svg("ellipse", { class: "token-shadow", rx: r * 0.92, ry: r * 0.3, cy: r * (token.height ? 1.15 : 0.82) }),
    svg("circle", { class: "token-turn", r: r + 4 }),
    svg("circle", { class: "token-chosen", r: r + 2 }),
    svg("circle", { class: "token-target", r: r + 6 }),
    // An item lying there is a rounded square, not the circle of a creature
    token.carriable && !token.portrait
      ? svg("rect", { class: "token-body token-item", x: -r * 0.86, y: -r * 0.86, width: r * 1.72, height: r * 1.72, rx: r * 0.28, fill })
      : svg("circle", { class: "token-body", r, fill }),
    ...(token.portrait
      ? portraitParts(token, r)
      : [svg("text", {
        class: "token-label",
        "text-anchor": "middle",
        "dominant-baseline": "central",
        // More letters than three, which tell tokens apart, are set smaller to fit
        "font-size": token.label.length > 3 ? (size * 3) / token.label.length : size,
        fill: inkOn(fill),
      }, token.label)]),
    ...tokenBars(token, r),
    ...tokenBadges(token, r),
    ...tokenHeight(token, r),
    ...(token.yours && !session.gm ? [findMark(r, true), yoursMark(r)] : []),
    ...(session.gm && token.seated && token.kind === "character" ? [findMark(r, false)] : []),
    ...(token.down ? [downMark(r)] : []),
    ...(token.hidden ? [hiddenMark(r)] : []),
  ];
}

export function placeToken(node, x, y) {
  node.setAttribute("transform", `translate(${x} ${y})`);
  movedName(node.dataset.id, x, y);
  node.dataset.x = x;
  node.dataset.y = y;
}

/** Says the token can be found, with a distance when one comes. */
function tokenLabel(token) {
  const parts_ = [token.name];
  if (token.down) {
    parts_.push("down");
  }
  if (token.hidden) {
    parts_.push("hidden from players");
  }
  if (token.height) {
    parts_.push(heightWords(token));
  }
  // Its marks, in words, as the letters on it are not read out
  for (const badge of token.badges ?? []) {
    parts_.push(badge.title ?? badge.text);
  }
  // The GM is shown the creature they have chosen as "yours" too, and does
  // not play it
  if (token.yours && !session.gm) {
    parts_.push("you play it");
  }
  return parts_.join(", ");
}

/** Tokens of one name on a map, numbered in entity order, "Gw1" and "Gw2",
 * as the GM's world list numbers them in their place. The world keeps
 * their names; the number is the page's (see The GM's table on the page in docs/page/gm-screen.md). */
function numberedTwins(tokens) {
  const byName = new Map();
  for (const t of tokens) {
    byName.set(t.name, [...(byName.get(t.name) ?? []), t]);
  }
  const out = new Map();
  for (const list of byName.values()) {
    if (list.length > 1) {
      [...list].sort((a, b) => a.id - b.id).forEach((t, i) => out.set(t.id, i + 1));
    }
  }
  return out;
}

/** A token as it is shown: numbered by the page if another of its name
 * is on the map, or, with numbers hidden, without the number the engine
 * gave it, "Goblin warrior" and "Gw" for "Goblin warrior 2" and "Gw2"
 * (see Names told apart in docs/engine/worlds.md). */
function shownToken(placed, twin) {
  if (state.numbers.hidden) {
    const plain = state.numbers.plain.get(placed.name);
    if (plain === undefined) {
      return placed;
    }
    const n = placed.name.slice(plain.length + 1);
    const label = placed.label.endsWith(n) ? placed.label.slice(0, -n.length) : placed.label;
    return { ...placed, name: plain, label };
  }
  return twin ? { ...placed, name: `${placed.name} ${twin}`, label: `${placed.label}${twin}` } : placed;
}

/** Things lower on the screen in front, each kind in its own part, and
 * anything down beneath everything standing, so it never hides them. */
function drawTokens() {
  const seen = new Set();
  const twins = state.numbers.hidden ? new Map() : numberedTwins(state.map.tokens);
  // Of those sharing a cell, as a party travelling does, the viewer's own
  // character, or the GM's chosen one, is drawn on top, so it is what a
  // press takes and what the party's marker shows
  const onTop = (t) => Number(Boolean(t.yours) || (session.gm && t.id === session.chosen));
  const order = [...state.map.tokens].sort((a, b) => {
    const [p, q] = [middle(a), middle(b)];
    return Number(b.down ?? false) - Number(a.down ?? false) || p.y - q.y || p.x - q.x || onTop(a) - onTop(b) || a.id - b.id;
  });
  for (const placed of order) {
    seen.add(placed.id);
    const token = shownToken(placed, twins.get(placed.id));
    // Its portrait, where this viewer may see one (see Assets in a world in docs/server/api-server.md)
    token.portrait = Media.portraitUrl(token.id);
    const text = JSON.stringify(token);
    let held = tokens.get(token.id);
    if (!held) {
      const node = svg("g", { tabindex: 0, role: "button", class: "token", "data-id": token.id });
      held = { node, text: null };
      tokens.set(token.id, held);
    }
    const { node } = held;
    node.dataset.name = placed.name;
    node.setAttribute("aria-label", tokenLabel(token));
    node.setAttribute("class", `token token-${token.kind}${token.yours ? " token-yours" : ""}${token.hidden ? " token-faded" : ""}${token.down ? " token-down" : ""}${isFinding(token.id) ? " token-found" : ""}`);
    if (held.text !== text) {
      node.replaceChildren(...tokenParts(token));
      held.text = text;
    }
    const { x, y } = middle(token);
    placeToken(node, x, y);
  }
  for (const [id, { node }] of tokens) {
    if (!seen.has(id)) {
      node.remove();
      tokens.delete(id);
    }
  }
  const inOrder = (group, kind) => {
    const wanted = order.filter((t) => (t.kind === "scenery") === kind).map((t) => tokens.get(t.id).node);
    const same = wanted.length === group.childNodes.length
      && wanted.every((node, i) => group.childNodes[i] === node);
    if (!same) {
      group.replaceChildren(...wanted);
    }
  };
  inOrder(state.parts.scenery, true);
  inOrder(state.parts.standing, false);
  if (state.focused != null) {
    tokens.get(state.focused)?.node.focus({ preventScroll: true });
  }
  sizeFinds();
  marks();
}

/** Who is chosen, whose turn it is, and what an action pointed at would
 * act on. */
export function marks() {
  if (state.targeted.from && !state.targeted.from.isConnected) {
    state.targeted = { ids: new Set(), from: null };
  }
  const turns = session?.summary.turns;
  const up = turns && turns.current < turns.order.length ? turns.who : [];
  const chosen = chosenId();
  for (const [id, { node }] of tokens) {
    node.classList.toggle("token-up", up.includes(id));
    node.classList.toggle("is-chosen", id === chosen);
    node.classList.toggle("is-picked", many.has(id));
    node.classList.toggle("is-target", state.targeted.ids.has(id));
  }
  for (const knob of state.parts.barriers.querySelectorAll(".barrier-knob")) {
    knob.classList.toggle("is-chosen", Number(knob.dataset.id) === chosen);
  }
  drawSiteButtons();
  showAsks();
  showNames(chosen);
}

export function chosenId() {
  return session?.gm ? session.chosen : session?.mapChosen ?? null;
}

function drawTray() {
  const items = state.map.tray;
  if (!session.gm) {
    state.parts.tray.hidden = true;
    return;
  }
  state.parts.tray.hidden = false;
  // A chip must not go from under the pointer when nothing about it changed.
  const text = JSON.stringify(items);
  if (text === state.drawnTray) {
    return;
  }
  state.drawnTray = text;
  const group = (zone, title) => {
    const chips = items.filter((item) => item.place === zone).map((item) => {
      const fill = fillOf(item);
      const dot = el("span", { className: "map-dot" }, item.label);
      dot.style.background = fill;
      dot.style.color = inkOn(fill);
      const chip = el("button", {
        type: "button",
        className: `map-chip map-chip-${item.kind}`,
        title: "Drag onto the map",
      }, dot, item.name);
      chip.dataset.id = item.id;
      chip.addEventListener("pointerdown", (event) => grabChip(event, item));
      return chip;
    });
    const zoneBox = el(
      "div",
      { className: "map-zone" },
      el("h3", {}, title),
      ...(chips.length ? chips : [el("p", { className: "map-empty" }, "Nothing")]),
    );
    zoneBox.dataset.zone = zone;
    return zoneBox;
  };
  const add = button("Add...", addEntity);
  state.parts.tray.replaceChildren(group("map", "Not placed"), group("off_map", "Off Map"), add);
}

export function draw(force) {
  if (!state.map || !state.shape) {
    return;
  }
  // A portrait set changes no map, but its tokens
  const text = JSON.stringify([state.map, Media.portraitsKey()]);
  const ground = JSON.stringify([
    state.map.id, state.map.grid, state.map.terrain, themeColour("--map-ground"),
    state.map.tilesets, state.map.base, state.map.grounds, state.map.tilesets?.length ? [state.map.walls, state.map.barriers, tiles.ready] : null,
  ]);
  if (force || ground !== state.drawnGround) {
    drawGround();
    state.drawnGround = ground;
  }
  if (force || text !== state.drawnText) {
    state.parts.things.setAttribute("width", state.shape.width);
    state.parts.things.setAttribute("height", state.shape.height);
    state.parts.edges.setAttribute("width", state.shape.width);
    state.parts.edges.setAttribute("height", state.shape.height);
    state.parts.names.setAttribute("width", state.shape.width);
    state.parts.names.setAttribute("height", state.shape.height);
    state.parts.tools.setAttribute("width", state.shape.width);
    state.parts.tools.setAttribute("height", state.shape.height);
    state.parts.flashes.setAttribute("width", state.shape.width);
    state.parts.flashes.setAttribute("height", state.shape.height);
    drawWalls();
    drawSites();
    drawTokens();
    partyCounts();
    drawDrawings();
    drawTray();
    state.drawnText = text;
  } else {
    marks();
    // A wall's picture may have come since
    if (wallsKey() !== state.drawnWalls) {
      drawWalls();
    }
  }
  state.parts.name.textContent = state.map.name;
  const kind = { square: "Square", hex: "Hex", measured: "Measured" }[state.map.grid.kind];
  const scale = state.map.grid.scale ?? state.map.grid.step;
  // Where free move is off, that is said to everyone, with the GM's way to
  // turn it on beside the map's name (see Free move in docs/page/maps.md)
  const freeOff = !freeMoveOn();
  state.parts.about.textContent = `${kind}, ${distanceWords(state.map, scale)}${freeOff ? ", free move is off" : ""}`;
  state.parts.chooser.replaceChildren(
    mapChooser(),
    freeMoveSwitch(),
    session.gm && freeOff ? button("Turn free move on", () => edit({ kind: "free_move", on: true }), "small free-move-switch") : "",
  );
  if (document.activeElement?.parentElement !== state.parts.seeAsBox) {
    state.parts.seeAsBox.replaceChildren(seeAsChooser());
  }
  drawLayers();
  drawNotes();
  drawOverlay();
  drawFog();
  state.parts.warning.hidden = !state.map.warnings?.length;
  state.parts.warning.textContent = (state.map.warnings ?? []).join(" ");
  // Not while someone types or chooses in them; a button they last
  // pressed there is drawn again with the rest.
  const typing = state.parts.options.contains(document.activeElement)
    && document.activeElement.matches("input, textarea, select");
  if (["layers", "overlay", "triggers", "draw", "doors", "many", "land"].includes(state.tool) && !typing) {
    drawOptions();
  }
  drawLegend();
  state.parts.notice.hidden = !freeMoveOn();
  state.parts.notice.replaceChildren(
    session.gm
      ? "Free move is on for everyone, players too. Moving does not use the rules: doors and traps do not go off."
      : "Free move is on. Moving does not use the rules: doors and traps do not go off.",
    session.gm ? " " : "",
    // In sight with the notice, so it is turned off without hunting for it
    session.gm ? button("Turn free move off", () => edit({ kind: "free_move", on: false }), "small free-move-switch") : "",
  );
  // The notice is on the map's stage, whose pointer handling would take the
  // press: the switch is the button's own
  state.parts.notice.querySelector("button")?.addEventListener("pointerdown", (event) => event.stopPropagation());
  drawToolbar();
  // A map opened is open once it is drawn with its tiles' pictures
  if (state.opening && !picturesComing()) {
    const opened = state.opening;
    state.opening = null;
    opened();
  }
}
