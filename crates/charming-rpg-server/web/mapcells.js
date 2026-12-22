// The cells of a map a ground, terrain or region is on, as the workshop's
// blocks show them (see Cells in the blocks in MVP44.md): a list written of
// points and rectangles, `[point(6, 3), rect(point(0, 0), point(5, 7))]`,
// said by how many cells it is and picked on the map, where the language
// would show a line of numbers. A list worked out, or with anything else in
// it, is not read here, and the blocks show it as written. Numbers become
// floating point here for drawing alone.
import { MapPanel } from "./map.js";
import { paintMap, themed } from "./mappictures.js";
import { Component, Fragment, h, hbutton, hnamed } from "./vdom.js";

// The most cells a list is read as, so a rectangle typed far too large is
// shown as written, not worked through
const MOST_CELLS = 100000;
// The widest and tallest the map is drawn to pick on, in CSS pixels
const PICK_WIDE = 720;
const PICK_HIGH = 480;

const POINT = /^point\(\s*(\d+)\s*,\s*(\d+)\s*\)$/;
const RECT = /^rect\(\s*point\(\s*(\d+)\s*,\s*(\d+)\s*\)\s*,\s*point\(\s*(\d+)\s*,\s*(\d+)\s*\)\s*\)$/;

/** The items of a list as written, split at the commas between them. */
function itemsOf(inner) {
  const items = [];
  let depth = 0;
  let from = 0;
  for (let i = 0; i < inner.length; i++) {
    const c = inner[i];
    if (c === "(" || c === "[") {
      depth += 1;
    } else if (c === ")" || c === "]") {
      depth -= 1;
    } else if (c === "," && depth === 0) {
      items.push(inner.slice(from, i).trim());
      from = i + 1;
    }
  }
  const last = inner.slice(from).trim();
  // A list may end with a comma
  if (last) {
    items.push(last);
  }
  return items;
}

const keyOf = ([x, y]) => `${x},${y}`;

/** A binary heap, the item `before` puts first at its top. */
class Heap {
  constructor(before) {
    this.before = before;
    this.items = [];
  }

  get size() {
    return this.items.length;
  }

  push(item) {
    const items = this.items;
    items.push(item);
    let i = items.length - 1;
    while (i > 0) {
      const up = (i - 1) >> 1;
      if (this.before(items[up], items[i]) <= 0) {
        break;
      }
      [items[up], items[i]] = [items[i], items[up]];
      i = up;
    }
  }

  pop() {
    const items = this.items;
    const top = items[0];
    const last = items.pop();
    if (items.length) {
      items[0] = last;
      let i = 0;
      for (;;) {
        const [a, b] = [2 * i + 1, 2 * i + 2];
        let first = i;
        if (a < items.length && this.before(items[a], items[first]) < 0) {
          first = a;
        }
        if (b < items.length && this.before(items[b], items[first]) < 0) {
          first = b;
        }
        if (first === i) {
          break;
        }
        [items[first], items[i]] = [items[i], items[first]];
        i = first;
      }
    }
    return top;
  }
}

export const MapCells = {
  /**
   * What a list of cells holds, `{ cells, rects, points }`, each cell
   * `[x, y]` once, in the order written; `null` for anything but points
   * and rectangles of whole numbers.
   */
  read(text) {
    const written = (text ?? "").trim();
    if (!written.startsWith("[") || !written.endsWith("]")) {
      return null;
    }
    const cells = [];
    const seen = new Set();
    const add = (x, y) => {
      const key = `${x},${y}`;
      if (!seen.has(key)) {
        seen.add(key);
        cells.push([x, y]);
      }
    };
    let rects = 0;
    let points = 0;
    for (const item of itemsOf(written.slice(1, -1))) {
      const point = POINT.exec(item);
      const rect = point ? null : RECT.exec(item);
      if (point) {
        points += 1;
        add(Number(point[1]), Number(point[2]));
      } else if (rect) {
        rects += 1;
        const [a, b, c, d] = rect.slice(1).map(Number);
        const [left, right, top, bottom] = [Math.min(a, c), Math.max(a, c), Math.min(b, d), Math.max(b, d)];
        if ((right - left + 1) * (bottom - top + 1) + cells.length > MOST_CELLS) {
          return null;
        }
        for (let y = top; y <= bottom; y++) {
          for (let x = left; x <= right; x++) {
            add(x, y);
          }
        }
      } else {
        return null;
      }
    }
    return { cells, rects, points };
  },

  /**
   * Cells written as the language writes them: on a square map, the
   * largest rectangle first, then the largest of what is left, the first
   * row by row of those as large, and what is left alone as points; on any
   * other, points. Each is written row by row from the top, by its upper
   * left cell, so the same cells are always written the same.
   */
  write(cells, rectangles) {
    const left = new Set(cells.map(keyOf));
    const order = (a, b) => a[1] - b[1] || a[0] - b[0];
    const parts = [];
    // The largest rectangle with its upper left at a cell, of those left
    const bestAt = ([x, y]) => {
      let best = { at: [x, y], wide: 1, high: 1 };
      let high = Infinity;
      for (let wide = 1; left.has(keyOf([x + wide - 1, y])); wide++) {
        let down = 0;
        while (down < high && left.has(keyOf([x + wide - 1, y + down]))) {
          down += 1;
        }
        high = down;
        if (wide * high > best.wide * best.high) {
          best = { at: [x, y], wide, high };
        }
      }
      return best;
    };
    // The largest first, the first row by row of those as large. A cell's
    // rectangle only shrinks as others are taken, so one is worked out
    // again only as it comes to the top
    const before = (a, b) => b.wide * b.high - a.wide * a.high || order(a.at, b.at);
    const heap = new Heap(before);
    for (const at of [...cells].sort(order)) {
      if (left.has(keyOf(at))) {
        heap.push(rectangles ? bestAt(at) : { at, wide: 1, high: 1 });
      }
    }
    while (heap.size) {
      const top = heap.pop();
      if (!left.has(keyOf(top.at))) {
        continue;
      }
      const now = rectangles ? bestAt(top.at) : top;
      if (now.wide * now.high !== top.wide * top.high) {
        heap.push(now);
        continue;
      }
      const [x, y] = now.at;
      for (let row = y; row < y + now.high; row++) {
        for (let col = x; col < x + now.wide; col++) {
          left.delete(keyOf([col, row]));
        }
      }
      parts.push(now);
    }
    parts.sort((a, b) => order(a.at, b.at));
    const written = ({ at: [x, y], wide, high }) => (wide * high > 1 ? `rect(point(${x}, ${y}), point(${x + wide - 1}, ${y + high - 1}))` : `point(${x}, ${y})`);
    return `[${parts.map(written).join(", ")}]`;
  },

  /** How many cells a list is, in words, e.g. "48 cells, 0, 0 to 5, 7". */
  said(read) {
    const n = read.cells.length;
    if (n === 0) {
      return "no cells";
    }
    const count = n === 1 ? "1 cell" : `${n} cells`;
    if (read.rects === 1 && read.points === 0 && n > 1) {
      const xs = read.cells.map((c) => c[0]);
      const ys = read.cells.map((c) => c[1]);
      return `${count}, ${Math.min(...xs)}, ${Math.min(...ys)} to ${Math.max(...xs)}, ${Math.max(...ys)}`;
    }
    if (n === 1) {
      return `${count}, ${read.cells[0][0]}, ${read.cells[0][1]}`;
    }
    return count;
  },

  /**
   * The map a block of a file is on: the nearest block holding it, or it,
   * which says its `grid`, with the key of the file's block it is in, as
   * the design's maps are keyed. `structure` is the file's, and `at` the
   * block's place in it.
   */
  mapOf(structure, at) {
    const chain = [];
    let node = { body: structure?.elements ?? [] };
    for (const i of at ?? []) {
      node = node?.body?.[i];
      if (!node) {
        return null;
      }
      chain.push(node);
    }
    const value = (block, key) => block.body?.find((x) => x.kind === "attribute" && x.key === key)?.value?.trim();
    const unquoted = (text) => text?.replace(/^"(.*)"$/, "$1");
    const holder = [...chain].reverse().find((block) => block.kind === "block" && value(block, "grid"));
    if (!holder) {
      return null;
    }
    const grid = {
      kind: unquoted(value(holder, "grid")),
      columns: Number(value(holder, "columns")),
      rows: Number(value(holder, "rows")),
      orientation: unquoted(value(holder, "orientation")) ?? "flat",
    };
    if (!(grid.kind === "square" || grid.kind === "hex") || !(grid.columns > 0) || !(grid.rows > 0)) {
      return null;
    }
    return { grid, key: chain[0]?.labels?.[0] ?? null };
  },

  /**
   * The map drawn to pick cells on, in the dialog: a click or a drag over
   * cells adds them, or, begun on a cell already in, takes them out. Done
   * gives the cells chosen; `backdrop` is the map as the design's maps
   * last gave it, drawn under them, where it is the same grid.
   */
  Window: class extends Component {
    state = { chosen: new Set(this.props.cells.map(keyOf)) };

    componentDidMount() {
      this.paint();
    }

    componentDidUpdate() {
      this.paint();
    }

    shape() {
      return MapPanel.shapeOf(this.props.grid);
    }

    paint() {
      const canvas = this.canvas;
      const shape = this.shape();
      if (!canvas || !shape) {
        return;
      }
      const scale = Math.min(2, PICK_WIDE / shape.width, PICK_HIGH / shape.height);
      const density = window.devicePixelRatio || 1;
      canvas.width = Math.max(1, Math.round(shape.width * scale * density));
      canvas.height = Math.max(1, Math.round(shape.height * scale * density));
      canvas.style.width = `${Math.round(shape.width * scale)}px`;
      const pen = canvas.getContext("2d");
      if (!pen) {
        return;
      }
      pen.setTransform(scale * density, 0, 0, scale * density, 0, 0);
      const { backdrop, grid } = this.props;
      const same = backdrop && backdrop.grid?.kind === grid.kind && Number(backdrop.grid.columns) === grid.columns && Number(backdrop.grid.rows) === grid.rows;
      paintMap(pen, shape, same ? backdrop : { grid, tokens: [] }, scale);
      // The cells chosen, over all
      pen.fillStyle = themed("--accent", "#8a3b12");
      pen.strokeStyle = themed("--panel", "#fffdf8");
      pen.lineWidth = 1 / scale;
      pen.globalAlpha = 0.55;
      for (const key of this.state.chosen) {
        const at = key.split(",");
        const corners = shape.outline(at);
        pen.beginPath();
        corners.forEach(([x, y], i) => (i ? pen.lineTo(x, y) : pen.moveTo(x, y)));
        pen.closePath();
        pen.fill();
        pen.globalAlpha = 1;
        pen.stroke();
        pen.globalAlpha = 0.55;
      }
      pen.globalAlpha = 1;
    }

    /** The cell under the pointer, by the map's own drawing. */
    cellAt(event) {
      const shape = this.shape();
      const box = this.canvas.getBoundingClientRect();
      const at = shape?.at(((event.clientX - box.left) / box.width) * shape.width, ((event.clientY - box.top) / box.height) * shape.height);
      return at ? keyOf(at.map(Number)) : null;
    }

    touch(event) {
      const key = this.cellAt(event);
      if (key == null || this.adding == null) {
        return;
      }
      const adding = this.adding;
      // From the state as it is, so moves quicker than drawing add up
      this.setState(({ chosen }) => {
        if (chosen.has(key) === adding) {
          return null;
        }
        const next = new Set(chosen);
        if (adding) {
          next.add(key);
        } else {
          next.delete(key);
        }
        return { chosen: next };
      });
    }

    render({ what, help, done }, { chosen }) {
      const cells = [...chosen].map((k) => k.split(",").map(Number));
      return h(
        Fragment,
        null,
        help ? h("p", { className: "hint" }, help.replace(/`/g, "")) : null,
        h("p", { className: "hint" }, "Click or drag over cells to add them; begun on a cell already in, it takes them out."),
        hnamed(
          h("canvas", {
            className: "blk-cells-map",
            role: "img",
            ref: (node) => {
              this.canvas = node;
            },
            onpointerdown: (event) => {
              const key = this.cellAt(event);
              if (key == null) {
                return;
              }
              event.preventDefault();
              event.currentTarget.setPointerCapture?.(event.pointerId);
              this.adding = !this.state.chosen.has(key);
              this.touch(event);
            },
            onpointermove: (event) => event.buttons && this.touch(event),
            onpointerup: () => {
              this.adding = null;
            },
            onpointercancel: () => {
              this.adding = null;
            },
          }),
          `The map, ${MapCells.said({ cells, rects: 0, points: cells.length })} of ${what} marked`,
        ),
        h("p", { className: "blk-cells-count", role: "status" }, `${MapCells.said({ cells, rects: 0, points: cells.length })} chosen`),
        h(
          "div",
          { className: "buttons" },
          hbutton("Done", () => done(cells), "main"),
          hbutton("Clear", () => this.setState({ chosen: new Set() })),
          hbutton("Cancel", () => document.getElementById("dialog").close()),
        ),
      );
    }
  },
};

const NUMBER = "(-?\\d+(?:\\.\\d+)?)";
const CORNER = new RegExp(`^point\\(\\s*${NUMBER}\\s*,\\s*${NUMBER}\\s*\\)$`);
const EDGE = /^\[\s*(-?\d+)\s*,\s*(-?\d+)\s*,\s*([0-5])\s*\]$/;

/**
 * A wall's `points`, as the workshop's blocks show them (see Walls in the
 * blocks in MVP44.md): on a square or measured map its corners in order,
 * `[point(6, 0), point(6, 3)]`, said as where it goes; on a hex map the
 * edges it stands on, `[[3, 4, 0], [3, 4, 1]]`, said by how many. Picked
 * on the map, corner by corner or edge by edge, where the language would
 * show a line of numbers. Anything else is not read here, and the blocks
 * show it as written.
 */
export const MapCorners = {
  /** The corners or edges of a wall as written, `{ corners }` or `{ edges }`,
   * or `null` for anything else. Corners are kept as written, edges as
   * whole numbers. */
  read(text, hex) {
    const written = (text ?? "").trim();
    if (!written.startsWith("[") || !written.endsWith("]")) {
      return null;
    }
    const items = itemsOf(written.slice(1, -1));
    if (hex) {
      const edges = items.map((item) => EDGE.exec(item));
      return edges.every(Boolean) ? { edges: edges.map((m) => m.slice(1).map(Number)) } : null;
    }
    const corners = items.map((item) => CORNER.exec(item));
    return corners.every(Boolean) ? { corners: corners.map((m) => [m[1], m[2]]) } : null;
  },

  /** Corners or edges written as the language writes them. */
  write(read) {
    if (read.edges) {
      return `[${read.edges.map((e) => `[${e.join(", ")}]`).join(", ")}]`;
    }
    return `[${read.corners.map(([x, y]) => `point(${x}, ${y})`).join(", ")}]`;
  },

  /** Where a wall goes, in words: "6, 0 to 6, 3", "3 sides, 0, 0 to 4, 2",
   * "4 sides, all round from 2, 2", or on a hex map "5 edges". */
  said(read) {
    if (read.edges) {
      const n = read.edges.length;
      return n === 0 ? "no edges" : n === 1 ? "1 edge" : `${n} edges`;
    }
    const corners = read.corners;
    const n = corners.length;
    const at = ([x, y]) => `${x}, ${y}`;
    if (n === 0) {
      return "no corners";
    }
    if (n === 1) {
      return `1 corner, ${at(corners[0])}`;
    }
    if (n === 2) {
      return `${at(corners[0])} to ${at(corners[1])}`;
    }
    const sides = `${n - 1} sides`;
    const round = n > 3 && keyOf(corners[0]) === keyOf(corners[n - 1]);
    return round ? `${sides}, all round from ${at(corners[0])}` : `${sides}, ${at(corners[0])} to ${at(corners[n - 1])}`;
  },

  /** Whether two readings are the same wall. */
  same(a, b) {
    return MapCorners.write(a) === MapCorners.write(b);
  },

  /**
   * The map drawn to pick a wall on, in the dialog: on a square map a click
   * adds the corner nearest it, the wall drawn from corner to corner, with
   * Take back the last corner; on a hex map a click puts the wall on the
   * edge nearest it, or takes it off. Done gives what was picked, read as
   * `read` reads; `backdrop` as for cells.
   */
  Window: class extends Component {
    state = { picked: this.props.read };

    componentDidMount() {
      this.paint();
    }

    componentDidUpdate() {
      this.paint();
    }

    shape() {
      return MapPanel.shapeOf(this.props.grid);
    }

    paint() {
      const canvas = this.canvas;
      const shape = this.shape();
      if (!canvas || !shape) {
        return;
      }
      const scale = Math.min(2, PICK_WIDE / shape.width, PICK_HIGH / shape.height);
      const density = window.devicePixelRatio || 1;
      canvas.width = Math.max(1, Math.round(shape.width * scale * density));
      canvas.height = Math.max(1, Math.round(shape.height * scale * density));
      canvas.style.width = `${Math.round(shape.width * scale)}px`;
      const pen = canvas.getContext("2d");
      if (!pen) {
        return;
      }
      pen.setTransform(scale * density, 0, 0, scale * density, 0, 0);
      const { backdrop, grid } = this.props;
      const same = backdrop && backdrop.grid?.kind === grid.kind && Number(backdrop.grid.columns) === grid.columns && Number(backdrop.grid.rows) === grid.rows;
      paintMap(pen, shape, same ? backdrop : { grid, tokens: [] }, scale);
      // The wall picked, over all
      const { picked } = this.state;
      pen.strokeStyle = themed("--accent", "#8a3b12");
      pen.fillStyle = themed("--accent", "#8a3b12");
      pen.lineWidth = 5 / scale;
      pen.lineCap = "round";
      const stroke = (from, to) => {
        pen.beginPath();
        pen.moveTo(from.x, from.y);
        pen.lineTo(to.x, to.y);
        pen.stroke();
      };
      if (picked.edges) {
        picked.edges.forEach((edge) => stroke(...shape.edge(edge)));
        return;
      }
      const corners = picked.corners.map(shape.corner);
      corners.slice(1).forEach((to, i) => stroke(corners[i], to));
      corners.forEach((c, i) => {
        pen.beginPath();
        pen.arc(c.x, c.y, (i === corners.length - 1 ? 6 : 4) / scale, 0, Math.PI * 2);
        pen.fill();
      });
    }

    /** Where the pointer is, on the map's own drawing. */
    pointAt(event) {
      const shape = this.shape();
      const box = this.canvas.getBoundingClientRect();
      return [((event.clientX - box.left) / box.width) * shape.width, ((event.clientY - box.top) / box.height) * shape.height];
    }

    pick(event) {
      const shape = this.shape();
      const [px, py] = this.pointAt(event);
      const { picked } = this.state;
      if (picked.edges) {
        const edge = shape.edgeNear(px, py)?.map(Number);
        if (!edge) {
          return;
        }
        // An edge is the same edge from either cell beside it
        const middle = (e) => {
          const [a, b] = shape.edge(e);
          return `${Math.round(a.x + b.x)},${Math.round(a.y + b.y)}`;
        };
        const there = picked.edges.findIndex((e) => middle(e) === middle(edge));
        const edges = there >= 0 ? picked.edges.filter((_, i) => i !== there) : [...picked.edges, edge];
        this.setState({ picked: { edges } });
        return;
      }
      const corner = shape.cornerNear(px, py);
      const last = picked.corners[picked.corners.length - 1];
      if (!last || keyOf(last.map(Number)) !== keyOf(corner.map(Number))) {
        this.setState({ picked: { corners: [...picked.corners, corner] } });
      }
    }

    render({ what, help, done }, { picked }) {
      const said = MapCorners.said(picked);
      const corners = picked.corners;
      return h(
        Fragment,
        null,
        help ? h("p", { className: "hint" }, help.replace(/`/g, "")) : null,
        h("p", { className: "hint" }, corners ? "Click where each corner goes, in order; the wall runs from one to the next." : "Click an edge to put the wall on it; click it again to take it off."),
        hnamed(
          h("canvas", {
            className: "blk-cells-map",
            role: "img",
            ref: (node) => {
              this.canvas = node;
            },
            onclick: (event) => this.pick(event),
          }),
          `The map, ${what} marked: ${said}`,
        ),
        h("p", { className: "blk-cells-count", role: "status" }, said),
        h(
          "div",
          { className: "buttons" },
          hbutton("Done", () => done(picked), "main"),
          corners
            ? h("button", { type: "button", disabled: corners.length === 0, onclick: () => this.setState({ picked: { corners: corners.slice(0, -1) } }) }, "Take back the last corner")
            : null,
          hbutton("Clear", () => this.setState({ picked: corners ? { corners: [] } : { edges: [] } })),
          hbutton("Cancel", () => document.getElementById("dialog").close()),
        ),
      );
    }
  },
};
