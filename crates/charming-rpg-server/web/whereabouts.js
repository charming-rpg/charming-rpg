// Where the chosen one is on a map, in words and in a small map of the cells
// round it (see Where it is on the map in PAGE.md). It reads
// `GET .../maps/{map}` and draws with the map's own shapes
// (`MapPanel.shapeOf`), as the encounter builder's maps do, so no drawing
// is copied from map.js.
import { el, session } from "./app.js";
import { MapPanel } from "./map.js";
import { svg } from "./mapgeometry.js";
import { request } from "./world.js";

export const Whereabouts = (() => {
  // How many cells round it the small map shows
  const AROUND = 3;
  // What was last said of each, so a redraw shows it until the answer comes
  const lastSaid = new Map();
  // The box last drawn, and what for, so the GM's screen drawn again with
  // the world as it was, as a search is typed, asks for no map
  let drawn = null;

  const cellText = (at) => `(${at[0]}, ${at[1]})`;

  /** What a map says of where `id` is: `{words, cell}`, or `null` if it is
   * not there. */
  function find(map, id) {
    const token = map.tokens.find((t) => t.id === id);
    if (token?.at) {
      const regions = (map.regions ?? []).filter((r) => (r.cells ?? []).some((c) => c[0] === token.at[0] && c[1] === token.at[1]));
      const area = regions.length ? `, in ${regions.map((r) => r.label).join(" and ")}` : "";
      return { words: `On ${map.name}${area}, at ${cellText(token.at)}`, cell: token.at };
    }
    const tray = (map.tray ?? []).find((t) => t.id === id);
    if (tray) {
      return { words: tray.place === "off_map" ? "Off the map" : `On ${map.name}, in the tray`, cell: null };
    }
    return null;
  }

  /** The small map: the cells within a few of `at`, with the areas, walls
   * and what stands there, and the chosen one marked. */
  function nearby(map, at, id) {
    const shape = MapPanel.shapeOf(map.grid);
    if (!shape || !["square", "hex"].includes(map.grid.kind)) {
      return null;
    }
    const middle = shape.centre(at);
    const reach = shape.unitWidth * (AROUND + 0.5);
    const near = (cell) => {
      const c = shape.centre(cell);
      return Math.abs(c.x - middle.x) <= reach && Math.abs(c.y - middle.y) <= reach;
    };
    const drawing = svg("svg", {
      class: "en-map where-map",
      viewBox: `${middle.x - reach} ${middle.y - reach} ${reach * 2} ${reach * 2}`,
      role: "img",
    });
    drawing.setAttribute("aria-label", `The cells round ${cellText(at)} on ${map.name}`);
    const outline = (cell) => shape.outline(cell).map(([x, y]) => `${x},${y}`).join(" ");
    for (const cell of shape.cells().filter(near)) {
      drawing.append(svg("polygon", { points: outline(cell), class: "en-cell" }));
    }
    for (const r of map.regions ?? []) {
      for (const cell of (r.cells ?? []).filter(near)) {
        drawing.append(svg("polygon", { points: outline(cell), class: "en-region" }, svg("title", {}, r.label)));
      }
    }
    for (const w of map.walls ?? []) {
      const stretches = w.edges
        ? w.edges.map((edge) => shape.edge(edge))
        : [(w.points ?? []).map((p) => shape.corner(p))];
      for (const line of stretches.filter((l) => l.length)) {
        drawing.append(svg("polyline", { points: line.map(({ x, y }) => `${x},${y}`).join(" "), class: "en-wall" }));
      }
    }
    for (const t of (map.tokens ?? []).filter((t) => t.at && near(t.at))) {
      const { x, y } = shape.centre(t.at);
      const mine = t.id === id;
      drawing.append(svg("circle", {
        cx: x, cy: y, r: shape.unitWidth * 0.38, class: mine ? "en-token where-self" : "en-token",
      }, svg("title", {}, t.name)));
    }
    return drawing;
  }

  /** The line and small map for `row` in Chosen, filled in when the map
   * is read. `held` is the map holding it, or `null`; `maps` the world's. */
  function draw({ row, held, maps }) {
    const key = JSON.stringify([row.id, row.parent ?? null, held ?? null, maps.map((m) => m.id), session?.summary?.last_entry ?? null]);
    if (drawn?.key === key) {
      return drawn.box;
    }
    const words = el("p", { className: "where-words" }, lastSaid.get(row.id) ?? "");
    words.hidden = !words.textContent;
    const box = el("div", { className: "where", ariaLabel: "Where it is" }, words);
    // On a map, or else, taken off every map, in the tray of one of them
    const ask = held ?? (row.parent == null ? maps[0]?.id : null);
    if (ask == null || ask === undefined) {
      return box;
    }
    request(`/maps/${ask}`)
      .then((answer) => {
        const map = MapPanel.points(answer);
        const found = find(map, row.id);
        if (!found) {
          lastSaid.delete(row.id);
          return;
        }
        lastSaid.set(row.id, found.words);
        words.textContent = found.words;
        words.hidden = false;
        const small = found.cell ? nearby(map, found.cell, row.id) : null;
        if (small) {
          box.append(small);
        }
      })
      .catch(() => {});
    drawn = { key, box };
    return box;
  }

  return { draw, find };
})();
