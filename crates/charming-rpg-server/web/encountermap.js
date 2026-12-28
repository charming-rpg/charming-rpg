// An encounter's map in the workshop: who stands where, dragged, moved by the
// keyboard, or typed.
import { drawScenery } from "./designmap.js";
import { focusOnMount } from "./encounters.js";
import { NEW_AREA, creatureLabel, creaturesOf, fail, mapOf, placeInfo, placeOf, same, setPoints } from "./encountertext.js";
import { wizardChanged } from "./encounterwizard.js";
import { MapPanel } from "./map.js";
import { svg } from "./mapgeometry.js";
import { Dom, h } from "./vdom.js";

/** Cells of the map nothing stands on, nor any creature is at: the
 * nearest to `near`, the cells where the encounter's creatures already
 * are, or where it starts, if any are said; else the nearest to the
 * map's middle, those at least `AWAY` cells from whoever stands there
 * first, so a fight is not set beside the party. A character's token
 * takes its cell either way. */
const AWAY = 3;

export function freeCells(map, block, wanted, near = []) {
  const shape = MapPanel.shapeOf(map.grid);
  if (!shape) {
    return [];
  }
  const taken = takenCells(map, block);
  const standing = (map.tokens ?? []).map((t) => t.at);
  const cells = shape.cells();
  const free = cells.filter((c) => !taken.some((t) => same(t, c)));
  // Presentation only, to order cells by: how far each is on the page
  const dist = (p, q) => Math.hypot(p.x - q.x, p.y - q.y);
  const byDistance = (list, points) => {
    const nearest = (c) => Math.min(...points.map((p) => dist(shape.centre(c), p)));
    return list.map((c) => [nearest(c), c]).sort((x, y) => x[0] - y[0]).map(([, c]) => c);
  };
  if (near.length) {
    return byDistance(free, near.map((n) => shape.centre(n))).slice(0, wanted);
  }
  // No place of its own said: by the map's middle, not along its left edge
  const centres = cells.map((c) => shape.centre(c));
  const count = Math.max(1, centres.length);
  const mid = { x: centres.reduce((sum, p) => sum + p.x, 0) / count, y: centres.reduce((sum, p) => sum + p.y, 0) / count };
  const centred = byDistance(free, [mid]);
  const far = (c) => standing.every((t) => Math.max(Math.abs(Number(t[0]) - Number(c[0])), Math.abs(Number(t[1]) - Number(c[1]))) >= AWAY);
  return [...centred.filter(far), ...centred.filter((c) => !far(c))].slice(0, wanted);
}

/** Where new creatures go beside: those already placed in the
 * encounter, else the area which starts it, in the wizard. */
export function nearCells(ui, map, block) {
  const placed = creaturesOf(block).flatMap((c) => c.points);
  if (placed.length) {
    return placed;
  }
  const w = ui.wizard;
  if (w && w.starts === "enter" && w.region === NEW_AREA) {
    return w.area.cells;
  }
  return w && w.starts === "enter" && w.region ? map.regions?.find((r) => r.name === w.region)?.cells ?? [] : [];
}

function takenCells(map, block) {
  return [
  ...(map.tokens ?? []).flatMap((t) => t.cells ?? [t.at]),
  ...creaturesOf(block).flatMap((c) => c.points),
];
}

/** The least a cell is drawn, in pixels, and the width the drawing has to
 * fit (its box's own, `.en-map`'s 36rem). */
const LEAST_CELL = 24;
const FITS = 576;

/** The map of the encounter's place, with each creature's points. */
export function drawMap(ui, enc, map) {
  const shape = MapPanel.shapeOf(map.grid);
  if (!shape) {
    return h("p", { className: "hint" }, "This map's grid is not drawn here: give points in the text.");
  }
  // A move by the keys not yet saved is drawn where it will be
  const creatures = creaturesOf(enc.block).map((c) => {
    const m = ui.moving;
    return m && m.creature === c.name ? { ...c, points: c.points.map((p, i) => (i === m.point ? m.cell : p)) } : c;
  });
  // The radius of a token, and of a creature's mark
  const r = shape.unitWidth * 0.38;
  const pad = 4;
  const drawing = svg("svg", {
    class: "en-map",
    viewBox: `${-pad} ${-pad} ${shape.width + pad * 2} ${shape.height + pad * 2}`,
    role: "img",
  });
  // A cell is never drawn smaller than `LEAST_CELL` pixels, so a large map's
  // marks and numbers can be read and pointed at: the drawing is then wider
  // than its box, which scrolls (a fen of 44 by 36 was about 8 pixels a mark)
  const wide = shape.width + pad * 2;
  const scale = Math.max(FITS / wide, LEAST_CELL / shape.unitWidth);
  drawing.style.minWidth = `${Math.ceil(wide * scale)}px`;
  drawing.style.setProperty("--en-text", `${(11 / scale).toFixed(2)}px`);
  drawing.setAttribute("aria-label", `Map of ${placeInfo(ui, placeOf(enc.block))?.name ?? "the place"}`);
  drawScenery(drawing, shape, map, r);
  drawMapMarks(ui, drawing, shape, creatures, r);
  mapKeys(ui, drawing, shape, creatures);
  mapPointer(ui, drawing, shape, creatures);
  // The drawing is made anew each time, and is put in as it is: it handles
  // its own pointer and keys
  return h(
    "figure",
    { className: "en-figure" },
    h("div", { className: "en-scroll" }, h(Dom, { node: drawing })),
    h(
      "figcaption",
      { className: "hint" },
      "Numbered: this encounter's creatures, by their number in the list; drag one to move it, or focus it and use the arrow keys, Delete to remove it. Plain: who stands there now. Shaded: regions.",
    ),
  );
}

/** A creature's number on the map, as its encounter lists it: several of one
 * kind are told apart, "1.1", "1.2", not all "1". */
export function markNumber(c, n, i) {
  return c.points.length > 1 ? `${n + 1}.${i + 1}` : String(n + 1);
}

/** A creature's mark at `x`, `y`: its number in a circle, named by its
 * tooltip and to a screen reader. */
export function creatureMark({ x, y }, r, number, name, attrs) {
  const mark = svg(
    "g",
    attrs,
    svg("circle", { cx: x, cy: y, r }),
    svg("text", { x, y, "text-anchor": "middle", "dominant-baseline": "central" }, number),
    svg("title", {}, name),
  );
  mark.setAttribute("aria-label", name);
  return mark;
}

/** What a mark is called, to a screen reader and in its tooltip: its number
 * on the map too, as two creatures may stand on one cell. */
function markName(ui, c, n, i, p) {
  return `${creatureLabel(ui, c)} ${markNumber(c, n, i)} at ${p[0]}, ${p[1]}`;
}

/** The marks of this encounter's creatures, numbered as the list is. */
function drawMapMarks(ui, drawing, shape, creatures, r) {
  creatures.forEach((c, n) => {
    c.points.forEach((p, i) => {
      const attrs = { class: `en-point${ui.placing === c.name ? " placing" : ""}`, tabindex: "0", "data-creature": c.name, "data-point": i };
      drawing.append(creatureMark(shape.centre(p), r, markNumber(c, n, i), markName(ui, c, n, i, p), attrs));
    });
  });
}

/** A creature's point moved by a key: the mark moves at once, keeping its
 * focus, and the move is saved once the keys stop, so a run of presses is
 * one revision, not one for each cell. */
function movePending(ui, creatures, c, i, cell, mark, shape) {
  if (ui.moving && (ui.moving.creature !== c.name || ui.moving.point !== i)) {
    saveMoving(ui);
  }
  clearTimeout(ui.moving?.timer);
  const { x, y } = shape.centre(cell);
  mark.querySelector("circle")?.setAttribute("cx", x);
  mark.querySelector("circle")?.setAttribute("cy", y);
  mark.querySelector("text")?.setAttribute("x", x);
  mark.querySelector("text")?.setAttribute("y", y);
  ui.moving = { creature: c.name, point: i, cell, timer: setTimeout(() => saveMoving(ui), 400) };
  ui.moving.points = c.points;
  const name = markName(ui, c, creatures.indexOf(c), i, cell);
  mark.setAttribute("aria-label", name);
  mark.querySelector("title")?.replaceChildren(name);
}

/** Saves a move waiting for the keys to stop. */
export function saveMoving(ui) {
  const m = ui.moving;
  if (!m) {
    return;
  }
  ui.moving = null;
  clearTimeout(m.timer);
  const points = [...m.points];
  points[m.point] = m.cell;
  ui.focusPoint = { creature: m.creature, point: m.point };
  setPoints(ui, { name: m.creature }, points);
}

/** The keyboard on the map. */
function mapKeys(ui, drawing, shape, creatures) {
  // A point focused moves a cell at a time by the arrow keys, and is
  // removed by Delete, for the keyboard
  const stepY = Math.abs(shape.centre([0, 1]).y - shape.centre([0, 0]).y) || shape.unitWidth;
  drawing.addEventListener("keydown", (event) => {
    const mark = event.target.closest?.(".en-point");
    const c = mark && creatures.find((x) => x.name === mark.dataset.creature);
    if (!c) {
      return;
    }
    const i = Number(mark.dataset.point);
    const p = c.points[i];
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      setPoints(ui, c, c.points.filter((_, j) => j !== i));
      return;
    }
    const by = { ArrowLeft: [-shape.unitWidth, 0], ArrowRight: [shape.unitWidth, 0], ArrowUp: [0, -stepY], ArrowDown: [0, stepY] }[event.key];
    if (!by) {
      return;
    }
    event.preventDefault();
    // The cell it moves from is where it was last moved to, not yet saved
    const pending = ui.moving?.creature === c.name && ui.moving.point === i ? ui.moving : null;
    const from = pending ? pending.cell : p;
    const { x, y } = shape.centre(from);
    const cell = shape.at(x + by[0], y + by[1]);
    if (cell && !same(cell, from)) {
      movePending(ui, creatures, c, i, cell, mark, shape);
    }
  });
  // Moved but not yet saved when the focus goes elsewhere: saved then
  drawing.addEventListener("focusout", (event) => {
    if (!drawing.contains(event.relatedTarget)) {
      saveMoving(ui);
    }
  });
  if (ui.focusPoint) {
    const again = ui.focusPoint;
    ui.focusPoint = null;
    queueMicrotask(() => drawing.querySelector(`.en-point[data-creature="${CSS.escape(again.creature)}"][data-point="${again.point}"]`)?.focus());
  }
}

/** The pointer on the map: a creature's mark dragged, or a cell clicked
 * while placing. */
function mapPointer(ui, drawing, shape, creatures) {
  const cellAt = (event) => {
    const m = drawing.getScreenCTM();
    if (!m) {
      return null;
    }
    const pt = new DOMPoint(event.clientX, event.clientY).matrixTransform(m.inverse());
    return shape.at(pt.x, pt.y);
  };
  let dragging = null;
  drawing.addEventListener("pointerdown", (event) => {
    const mark = event.target.closest?.(".en-point");
    if (mark) {
      const m = drawing.getScreenCTM();
      const from = m ? new DOMPoint(event.clientX, event.clientY).matrixTransform(m.inverse()) : { x: 0, y: 0 };
      dragging = { creature: mark.dataset.creature, point: Number(mark.dataset.point), mark, from };
      mark.classList.add("dragged");
      drawing.setPointerCapture(event.pointerId);
      event.preventDefault();
    }
  });
  // The mark follows the pointer while it is dragged
  drawing.addEventListener("pointermove", (event) => {
    if (!dragging) {
      return;
    }
    const m = drawing.getScreenCTM();
    if (!m) {
      return;
    }
    const pt = new DOMPoint(event.clientX, event.clientY).matrixTransform(m.inverse());
    dragging.mark.setAttribute("transform", `translate(${pt.x - dragging.from.x}, ${pt.y - dragging.from.y})`);
  });
  drawing.addEventListener("pointerup", (event) => {
    const cell = cellAt(event);
    const c = creatures.find((x) => x.name === (dragging?.creature ?? ui.placing));
    if (dragging) {
      const was = dragging;
      dragging = null;
      was.mark.removeAttribute("transform");
      was.mark.classList.remove("dragged");
      if (c && cell && !same(c.points[was.point], cell)) {
        const points = [...c.points];
        points[was.point] = cell;
        setPoints(ui, c, points);
      }
      return;
    }
    if (c && cell) {
      // One placed for each click: a creature of the scenario stands
      // at one point, and one more is made at another
      ui.placing = null;
      setPoints(ui, c, c.entity ? [cell] : [...c.points, cell]);
    }
  });
}

/** The input for typing a point while placing, focused as it appears. */
export function typedPoint(ui, c, name, map) {
  const onkeydown = (event) => {
    if (event.key !== "Enter") {
      return;
    }
    event.preventDefault();
    const typed = /^\s*(-?\d+)\s*[, ]\s*(-?\d+)\s*$/.exec(event.target.value);
    if (!typed) {
      fail(ui, new Error("A point is two whole numbers, x then y, e.g. 3, 4."));
      return;
    }
    const cell = [Number(typed[1]), Number(typed[2])];
    const shape = MapPanel.shapeOf(map.grid);
    const { x, y } = shape.centre(cell);
    if (shape.at(x, y) == null) {
      fail(ui, new Error(`${cell[0]}, ${cell[1]} is off the map.`));
      return;
    }
    ui.placing = null;
    setPoints(ui, c, c.entity ? [cell] : [...c.points, cell]);
  };
  // While placing, a point typed as "x, y" and Enter, as a click on that
  // cell would place it, for the keyboard
  return h(
    "label",
    { className: "en-typed-label" },
    " or type ",
    h("input", {
      autocomplete: "off",
      spellcheck: false,
      placeholder: "x, y",
      size: 6,
      className: "en-typed",
      "aria-label": `Point for ${name}, as x, y`,
      onkeydown,
      ref: focusOnMount,
    }),
  );
}

/** What is wrong with where they stand: a point taken, or off the map. */
export function pointProblems(ui, enc, map) {
  const shape = MapPanel.shapeOf(map.grid);
  // On the map if the drawing finds it there, cells or none
  const inside = (p) => {
    if (!shape) {
      return true;
    }
    const { x, y } = shape.centre(p);
    return shape.at(x, y) != null;
  };
  const problems = [];
  const seen = [];
  for (const c of creaturesOf(enc.block)) {
    for (const p of c.points) {
      const who = `${creatureLabel(ui, c)} at ${p[0]}, ${p[1]}`;
      if (!inside(p)) {
        problems.push(`${who} is off the map.`);
      } else if ((map.tokens ?? []).some((t) => (t.cells ?? [t.at]).some((x) => same(x, p)) && !(c.entity && ui.known?.entities?.find((e) => e.key === c.entity)?.name === t.name))) {
        problems.push(`${who}: something stands there, so it goes to the nearest free cell as it starts.`);
      } else if (seen.some((s) => same(s, p))) {
        problems.push(`${who}: another creature is there, so it goes to the nearest free cell as it starts.`);
      }
      seen.push(p);
    }
  }
  return problems;
}

/** The creatures of the draft which are already in the scenario, one of
 * which someone may see to start it, where the place has sight fog (see
 * `"sees"` in Triggers in docs/dsl/maps.md). */
export function seeable(ui, w, enc) {
  const sight = mapOf(ui, enc.block)?.fog === "sight";
  return sight ? creaturesOf(enc.block).filter((c) => c.entity) : [];
}

/** The place's map, to mark the cells of a new area on: a click or a drag
 * over cells adds those not marked, or takes off those which are. It is
 * the wizard's own map, so the draft is never left for Draw the maps. It
 * paints its own cells as the pointer moves, and is put in as it is. */
export function markArea(ui, w, map) {
  const shape = MapPanel.shapeOf(map.grid);
  const pad = 4;
  const drawing = svg("svg", { class: "en-map", viewBox: `${-pad} ${-pad} ${shape.width + pad * 2} ${shape.height + pad * 2}`, role: "img" });
  drawing.setAttribute("aria-label", `Map of ${placeInfo(ui, w.place)?.name ?? "the place"}, to mark the area on`);
  drawScenery(drawing, shape, map, shape.unitWidth * 0.38);
  const outline = (at) => shape.outline(at).map(([x, y]) => `${x},${y}`).join(" ");
  const marked = svg("g", {});
  const show = () => marked.replaceChildren(...w.area.cells.map((at) => svg("polygon", { points: outline(at), class: "rc-picked" })));
  show();
  drawing.append(marked);
  const cellAt = (event) => {
    const m = drawing.getScreenCTM();
    if (!m) {
      return null;
    }
    const pt = new DOMPoint(event.clientX, event.clientY).matrixTransform(m.inverse());
    return shape.at(pt.x, pt.y);
  };
  let painting = null;
  const paint = (cell) => {
    const had = w.area.cells.some((c) => same(c, cell));
    if (painting === "add" && !had) {
      w.area.cells = [...w.area.cells, cell];
    } else if (painting === "remove" && had) {
      w.area.cells = w.area.cells.filter((c) => !same(c, cell));
    } else {
      return;
    }
    show();
  };
  drawing.addEventListener("pointerdown", (event) => {
    const cell = cellAt(event);
    if (cell) {
      painting = w.area.cells.some((c) => same(c, cell)) ? "remove" : "add";
      paint(cell);
      drawing.setPointerCapture(event.pointerId);
      event.preventDefault();
    }
  });
  drawing.addEventListener("pointermove", (event) => {
    const cell = painting && cellAt(event);
    if (cell) {
      paint(cell);
    }
  });
  drawing.addEventListener("pointerup", () => {
    if (painting) {
      painting = null;
      wizardChanged(ui, () => {});
    }
  });
  return h(
    "figure",
    { className: "en-figure" },
    h(Dom, { node: drawing }),
    h("figcaption", { className: "hint" }, `Click or drag over cells to mark the area, again to take them off: ${w.area.cells.length} marked. Shaded: the place's areas. It is written with the encounter, hidden from the players.`),
  );
}
