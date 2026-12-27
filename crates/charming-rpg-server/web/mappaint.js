// The GM's tools for a map, each an edit, so the server says what is so: walls, and painting land, areas and fog.
import { button, dialog, el } from "./app.js";
import { show } from "./dialogs.js";
import { cellShade } from "./mapaim.js";
import { stretches } from "./mapdraw.js";
import { svg } from "./mapgeometry.js";
import { pointIn } from "./mapinput.js";
import { edit, editFrom } from "./mapmoving.js";
import { same } from "./mapruler.js";
import { drawing, state } from "./mapstate.js";
import { looksOf } from "./maptiles.js";
import { toolHint } from "./maptoolbar.js";

// The GM's tools for a map. Each is an edit, so the server says what is so.

export function wallClick(point, onWall) {
  if (state.map.grid.kind === "hex") {
    if (onWall != null) {
      return edit({ kind: "wall", map: state.map.id, remove: onWall });
    }
    const near = state.shape.edgeNear(point.x, point.y);
    return near ? edit({ kind: "wall", map: state.map.id, add: { edges: [near], stops: drawing.stops, look: wallLook() } }) : null;
  }
  const corner = state.shape.cornerNear(point.x, point.y);
  const from = drawing.from;
  // A wall can start on another, as at a T, so a click on a wall starts
  // a run there; a second in the same place, before anything is drawn,
  // removes the wall
  const startWall = drawing.startWall;
  if (startWall != null && from && !drawing.drawn && same(from, corner)) {
    endRun();
    state.parts.status.textContent = toolHint("walls");
    return edit({ kind: "wall", map: state.map.id, remove: startWall });
  }
  drawing.from = corner;
  showRun(point);
  if (!from) {
    drawing.drawn = false;
    drawing.startWall = onWall;
    if (onWall != null) {
      state.parts.status.textContent = "Click another corner to draw a wall from here, or here again to remove the wall.";
    }
    return null;
  }
  if (same(from, corner)) {
    return null;
  }
  drawing.drawn = true;
  drawing.startWall = null;
  state.parts.status.textContent = toolHint("walls");
  return edit({ kind: "wall", map: state.map.id, add: { points: [from, corner], stops: drawing.stops, look: wallLook() } });
}

export function showRun(point) {
  const corner = state.shape.cornerNear?.(point.x, point.y);
  if (!drawing.from || !corner) {
    return;
  }
  const [a, b] = [drawing.from, corner].map(state.shape.corner);
  state.parts.tools.replaceChildren(svg("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, class: "wall map-run" }));
}

export function endRun() {
  drawing.from = null;
  drawing.drawn = false;
  drawing.startWall = null;
  state.parts?.tools.replaceChildren();
}

/** The look a new wall is drawn with, if one of the map's sets has it. */
function wallLook() {
  return looksOf(state.map).some((l) => l.name === drawing.look) ? drawing.look : undefined;
}

function painting() {
  return state.tool === "land" ? drawing.land : drawing.area;
}

// Past this many cells, a fill or a box says how many before it paints
const PAINT_ASKS = 200;

/** How the Land and Areas tools paint now: a measured map's cells are
 * made as they are dragged over, so it has only the brush. */
export function paintHow() {
  const grid = state.map?.grid.kind;
  if (state.tool === "fog" || grid === "measured" || (state.tool === "areas" && drawing.how === "fill")) {
    return "brush";
  }
  return drawing.how;
}

/** Shows `cells` as the ones to paint, in place of any shown. */
export function paintCells(cells) {
  drawing.painted = cells;
  state.parts.tools.replaceChildren(...cells.map((c) => cellShade(c, "map-covered")));
}

/** The cells of the dragged rectangle, from the cell it began in and the
 * point where it began to the point where it is. A square map's are the
 * cells from one corner cell to the other; a hex map's, those whose
 * middles fall in it, and the two the rectangle's corners are in. */
export function boxCells(first, from, to) {
  const last = pointIn(to);
  if (!last) {
    return [first];
  }
  if (state.map.grid.kind === "square") {
    const [c, r] = [[first[0], last[0]], [first[1], last[1]]].map((p) => p.map(Number));
    const cells = [];
    for (let y = Math.min(...r); y <= Math.max(...r); y++) {
      for (let x = Math.min(...c); x <= Math.max(...c); x++) {
        cells.push([String(x), String(y)]);
      }
    }
    return cells;
  }
  const [x0, x1] = [Math.min(from.x, to.x), Math.max(from.x, to.x)];
  const [y0, y1] = [Math.min(from.y, to.y), Math.max(from.y, to.y)];
  return state.shape.cells().filter((c) => {
    const { x, y } = state.shape.centre(c);
    return (x >= x0 && x <= x1 && y >= y0 && y <= y1) || same(c, first) || same(c, last);
  });
}

/** What a cell has for the Fill to compare: its terrain, or its painted
 * ground, whichever the Land tool is painting, or "" for none. */
function paintedWith() {
  const at = new Map();
  if (drawing.land.kind === "ground") {
    for (const g of state.map.grounds ?? []) {
      for (const c of g.cells ?? []) {
        at.set(c.join(","), g.name);
      }
    }
  } else {
    for (const t of state.map.terrain ?? []) {
      for (const c of t.cells ?? []) {
        at.set(c.join(","), `${at.get(c.join(",")) ?? ""}${t.name}\n`);
      }
    }
  }
  return (c) => at.get(c.join(",")) ?? "";
}

/** Whether a wall lies between two cells next to each other: one of its
 * stretches crosses the line from the middle of one to the other's. */
function wallBetween(a, b, walls) {
  const [p, q] = [state.shape.centre(a), state.shape.centre(b)];
  const turn = (o, u, v) => (u.x - o.x) * (v.y - o.y) - (u.y - o.y) * (v.x - o.x);
  const side = (n) => (Math.abs(n) < 1e-6 ? 0 : Math.sign(n));
  return walls.some(([u, v]) => {
    const [d1, d2, d3, d4] = [side(turn(p, q, u)), side(turn(p, q, v)), side(turn(u, v, p)), side(turn(u, v, q))];
    return d1 * d2 <= 0 && d3 * d4 <= 0;
  });
}

/** The cells joined to `start` which have what it has, as the Land tool
 * paints it, stopping at walls and the map's edge, like a paint bucket. */
export function floodFrom(start) {
  const have = paintedWith();
  const wanted = have(start);
  // A door, open or shut, stops it along the line it runs, as a wall does
  const walls = [...(state.map.walls ?? []), ...(state.map.barriers ?? [])].flatMap(stretches);
  const steps = state.map.grid.kind === "hex"
    ? [[1, 0], [-1, 0], [0, 1], [0, -1], [1, -1], [-1, 1]]
    : [[1, 0], [-1, 0], [0, 1], [0, -1]];
  const found = new Map([[start.join(","), start]]);
  const queue = [start];
  while (queue.length) {
    const here = queue.shift();
    for (const [dx, dy] of steps) {
      const next = state.shape.step(here, dx, dy);
      if (!next || found.has(next.join(",")) || have(next) !== wanted || wallBetween(here, next, walls)) {
        continue;
      }
      found.set(next.join(","), next);
      queue.push(next);
    }
  }
  return [...found.values()];
}

export function paintAt(point) {
  const at = pointIn(point);
  if (!at) {
    return;
  }
  const cell = state.map.grid.kind === "measured" ? snapped(at) : at;
  if (drawing.painted.some((c) => same(c, cell))) {
    return;
  }
  drawing.painted.push(cell);
  state.parts.tools.append(cellShade(cell, "map-covered"));
}

/** Which painted ground each of `cells` has, by the ground's name. */
export function groundsAt(cells) {
  const had = new Map();
  for (const ground of state.map.grounds ?? []) {
    const on = cells.filter((c) => (ground.cells ?? []).some((d) => same(c, d)));
    if (on.length) {
      had.set(ground.name, on);
    }
  }
  return had;
}

/** A stroke of the Land tool with a ground: the ground on the cells, or,
 * rubbing out, whatever ground each has taken off. */
function paintGround(cells, held) {
  if (held.off) {
    const off = [...groundsAt(cells)].map(([ground, on]) =>
      ({ kind: "ground", map: state.map.id, ground, cells: on, on: false }));
    if (off.length === 0) {
      return null;
    }
    return edit(off.length === 1 ? off[0] : { kind: "batch", edits: off });
  }
  if (!held.ground) {
    state.parts.status.textContent = "Choose a ground first.";
    return null;
  }
  return edit({ kind: "ground", map: state.map.id, ground: held.ground, cells, on: true });
}

/** The middle of the hidden lattice's cell a point is in. */
export function snapped([x, y]) {
  const step = Number(state.map.grid.step);
  const middle_ = (n) => String(Math.floor(Number(n) / step) * step + step / 2);
  return [middle_(x), middle_(y)];
}

export function paintDone() {
  const cells = drawing.painted;
  if (cells.length > PAINT_ASKS && paintHow() !== "brush") {
    show(
      "Paint a lot of cells",
      el("p", {}, `This will paint ${cells.length} cells. One Undo takes them back.`),
      el(
        "div",
        { className: "buttons" },
        button("Paint them", () => {
          dialog.close();
          paintCellsNow(cells);
        }),
        button("Cancel", () => dialog.close()),
      ),
    );
    dialog.addEventListener("close", () => {
      drawing.painted = [];
      state.parts?.tools.replaceChildren();
    }, { once: true });
    return null;
  }
  return paintCellsNow(cells);
}

function paintCellsNow(cells) {
  drawing.painted = [];
  state.parts.tools.replaceChildren();
  if (state.tool === "fog") {
    return cells.length === 0
      ? null
      : edit({ kind: "fog", map: state.map.id, cells, revealed: drawing.fog.revealed });
  }
  const held = painting();
  if (cells.length === 0) {
    return null;
  }
  if (state.tool === "land" && held.kind === "ground") {
    return paintGround(cells, held);
  }
  const name = state.tool === "land" ? held.name.trim() : held.label.trim();
  if (!name) {
    state.parts.status.textContent = "Give it a name first.";
    return null;
  }
  if (state.tool === "land") {
    return edit({ kind: "paint", map: state.map.id, terrain: name, label: name, color: held.color, cells, on: !held.off });
  }
  // An area is typed by its label: the one it is, or a new one, keyed from it.
  // The cells it has are those the server has for it as this is sent, so a
  // stroke adds to one just before it which the page has not read back
  const { off, hidden } = held;
  return editFrom(({ id, regions }) => {
    const key = areaKey(name, regions);
    const was = regions.find((r) => r.name === key);
    const had = was?.cells ?? [];
    const kept = had.filter((c) => !off || !cells.some((d) => same(c, d)));
    const added = off ? [] : cells.filter((c) => !had.some((d) => same(c, d)));
    // What players read is what was typed, or the label the area has
    return { kind: "region", map: id, name: key, label: was?.label || name, visible: !hidden, cells: [...kept, ...added] };
  });
}

/** The key of the area a label names: the area of that label or key on this map, or a new key made from the label, unique among the map's areas (`far_wall`, `far_wall_2`). */
export function areaKey(typed, regions = state.map?.regions ?? []) {
  const lower = typed.trim().toLowerCase();
  const had = regions.find((r) => r.name === typed.trim() || (r.label ?? "").trim().toLowerCase() === lower || r.name.toLowerCase() === lower);
  if (had) {
    return had.name;
  }
  const made = lower.replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
  const base = !made ? "area" : /^[0-9]/.test(made) ? `area_${made}` : made;
  let key = base;
  for (let n = 2; regions.some((r) => r.name === key); n += 1) {
    key = `${base}_${n}`;
  }
  return key;
}

export function removeArea() {
  const typed = drawing.area.label.trim();
  return editFrom(({ id, regions }) => {
    const name = typed ? areaKey(typed, regions) : "";
    if (regions.some((r) => r.name === name)) {
      return { kind: "region", map: id, name, remove: true };
    }
    state.parts.status.textContent = "Give the name of an area on this map.";
    return null;
  });
}
