// Fog, the character the GM looks as, and the choice of map.
import { refresh } from "./actions.js";
import { el, session } from "./app.js";
import { CANVAS_LIMIT } from "./mapgeometry.js";
import { state, view } from "./mapstate.js";
import { themeColour } from "./maptiles.js";

/** The cells of the map by their numbers, as `Grid::cells` counts them. */
export function numbered() {
  if (!state.numberedCells || state.numberedCells.of !== JSON.stringify(state.map.grid)) {
    state.numberedCells = { of: JSON.stringify(state.map.grid), cells: countCells() };
  }
  return state.numberedCells.cells;
}

function countCells() {
  if (state.map.grid.kind !== "measured") {
    const key = ([x, y]) => [Number(y), Number(x)];
    return [...state.shape.cells()].sort((a, b) => {
      const [ay, ax] = key(a);
      const [by, bx] = key(b);
      return ay - by || ax - bx;
    });
  }
  // In thousandths, as the server counts them.
  const thousandths = (n) => Math.round(Number(n) * 1000);
  const [wide, high, step] = [state.map.grid.width, state.map.grid.height, state.map.grid.step].map(thousandths);
  const middle_ = (n) => n * step + Math.trunc(step / 2);
  const cells = [];
  for (let row = 0; row < Math.ceil(high / step); row++) {
    for (let column = 0; column < Math.ceil(wide / step); column++) {
      const [x, y] = [middle_(column), middle_(row)];
      if (x <= wide && y <= high) {
        cells.push([String(x / 1000), String(y / 1000)]);
      }
    }
  }
  return cells;
}

/** The cells of some runs. */
export function inRuns(runs) {
  const cells = numbered();
  return (runs ?? []).flatMap(([start, length]) => cells.slice(start, start + length));
}

/** Whether the party knows the cell `at` of the map shown, by the GM's
 * overlay (`known`): `null` where that is not known, as a map with no fog or
 * with measured places, or when the GM looks as a character. */
export function partyKnows(at) {
  const known = session.gm && state.seeAs == null && state.map?.grid.kind !== "measured" ? session.overlay?.known : null;
  if (!known || !at || !state.shape) {
    return null;
  }
  if (state.knownCells?.of !== known) {
    state.knownCells = { of: known, keys: new Set(inRuns(known).map(([x, y]) => `${Number(x)},${Number(y)}`)) };
  }
  return state.knownCells.keys.has(`${Number(at[0])},${Number(at[1])}`);
}

export function outlineOf(cells) {
  const path = new Path2D();
  for (const cell of cells) {
    const [first, ...rest] = state.shape.outline(cell);
    path.moveTo(...first);
    rest.forEach((point) => path.lineTo(...point));
    path.closePath();
  }
  return path;
}

/** A canvas the size of the map, ready to draw on as the map is measured. */
export function penOn(canvas) {
  const scale = Math.min(2, CANVAS_LIMIT / Math.max(state.shape.width, state.shape.height));
  canvas.width = Math.ceil(state.shape.width * scale);
  canvas.height = Math.ceil(state.shape.height * scale);
  canvas.style.width = `${state.shape.width}px`;
  canvas.style.height = `${state.shape.height}px`;
  const pen = canvas.getContext("2d");
  pen.scale(scale, scale);
  return pen;
}

/** Unseen cells are black. Remembered ones are dim, with what was there,
 * and visible ones are clear. It is drawn from what the server sent, so
 * nothing is under the black which was not meant to be. */
export function drawFog() {
  const sight = state.map.sight;
  state.parts.fog.hidden = !sight;
  const drawn = JSON.stringify([state.map.grid, sight, themeColour("--map-unseen")]);
  if (!sight || drawn === state.drawnFog) {
    state.drawnFog = sight ? drawn : null;
    return;
  }
  state.drawnFog = drawn;
  const pen = penOn(state.parts.fog);
  pen.fillStyle = themeColour("--map-unseen");
  pen.fillRect(0, 0, state.shape.width, state.shape.height);
  const all = (key) => Object.values(sight[key]).flatMap(inRuns);
  const visible = [...all("visible"), ...inRuns(sight.own)];
  const remembered = all("remembered");
  pen.globalCompositeOperation = "destination-out";
  pen.fill(outlineOf([...visible, ...remembered]));
  pen.globalCompositeOperation = "source-over";
  pen.fillStyle = themeColour("--map-remembered");
  const lit = new Set(visible.map((c) => c.join()));
  pen.fill(outlineOf(remembered.filter((c) => !lit.has(c.join()))));
}

/** For the GM seeing as a character, the forms that character's player
 * is given, as a table display shows them (see Windows in docs/page/gm-screen.md). */
export function lookingAs() {
  return session?.gm && state.seeAs != null ? `&as=${state.seeAs}` : "";
}

/** The GM's **See as**: the map as one character sees it. */
export function seeAsChooser() {
  if (!session.gm || !state.map) {
    return "";
  }
  if (state.seeAs == null) {
    state.characters = state.map.tokens.filter((t) => t.kind === "character");
  }
  if (state.characters.length === 0) {
    return "";
  }
  const picker = el(
    "select",
    {
      ariaLabel: "See as",
      onchange: () => {
        state.seeAs = picker.value ? Number(picker.value) : null;
        state.drawnFog = null;
        refresh();
      },
    },
    el("option", { value: "" }, "See as: the GM"),
    ...state.characters.map((t) => el("option", { value: String(t.id) }, `See as: ${t.name}`)),
  );
  picker.value = state.seeAs == null ? "" : String(state.seeAs);
  return picker;
}

/** The GM can open any map (see The `map` panel in docs/page/maps.md). */
export function mapChooser() {
  const known = session.gm ? session.maps ?? [] : [];
  if (known.length < 2) {
    return "";
  }
  const picker = el(
    "select",
    {
      ariaLabel: "Map",
      onchange: () => {
        session.mapId = Number(picker.value);
        view.adjusted = false;
        refresh();
      },
    },
    ...known.map((m) => el("option", { value: String(m.id) }, m.name)),
  );
  picker.value = String(state.map.id);
  return picker;
}
