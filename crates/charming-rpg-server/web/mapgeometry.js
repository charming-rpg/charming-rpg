// The map's geometry (see Drawing the map in docs/page/maps.md): the points the API sends and takes, each kind of grid's
// shape, the sizes of a token and its colours, as pure functions of what they are given.
import { request } from "./world.js";
import { layerOn } from "./maplayers.js";
import { state, view } from "./mapstate.js";

const SVG = "http://www.w3.org/2000/svg";

/** What the API sends as a point, `{"x": "3", "y": "4"}`, and a hex
 * wall's edge, `{"cell": {...}, "side": 2}`, as the pairs every shape here
 * works in, `["3", "4"]` and `[3, 4, 2]` (see Numbers in docs/API.md). A
 * pair is left as it is, so it may be given twice. */
export const points = (v) => {
  if (Array.isArray(v)) {
    return v.map(points);
  }
  if (v == null || typeof v !== "object") {
    return v;
  }
  const keys = Object.keys(v);
  if (keys.length === 2 && typeof v.x === "string" && typeof v.y === "string") {
    return [v.x, v.y];
  }
  if (keys.length === 2 && typeof v.side === "number" && typeof v.cell?.x === "string") {
    return [Number(v.cell.x), Number(v.cell.y), v.side];
  }
  return Object.fromEntries(Object.entries(v).map(([k, field]) => [k, points(field)]));
};

// The fields of a request to the world which hold a point, and a list of
// them, as the API takes them
const POINT_FIELDS = new Set(["at", "pin", "point", "area"]);
const POINTS_FIELDS = new Set(["cells", "points", "path", "steps"]);
const isPair = (p) => Array.isArray(p) && p.length === 2 && p.every((n) => typeof n === "string" || typeof n === "number");
const asPoint = ([x, y]) => ({ x: String(x), y: String(y) });

/** A request's body as the API takes it: a point this panel works in,
 * `["3", "4"]`, as `{"x": "3", "y": "4"}`, and a hex edge, `[3, 4, 2]`, as
 * `{"cell": {...}, "side": 2}`, by the fields which hold them. */
export const sendable = (v, field = null) => {
  if (Array.isArray(v)) {
    if (POINT_FIELDS.has(field) && isPair(v)) {
      return asPoint(v);
    }
    if (POINTS_FIELDS.has(field) && v.every(isPair)) {
      return v.map(asPoint);
    }
    if (field === "edges" && v.every((e) => Array.isArray(e) && e.length === 3)) {
      return v.map(([q, r, side]) => ({ cell: asPoint([q, r]), side: Number(side) }));
    }
    return v.map((item) => sendable(item));
  }
  if (v === null || typeof v !== "object") {
    return v;
  }
  return Object.fromEntries(Object.entries(v).map(([k, f]) => [k, sendable(f, k)]));
};

/** A request to the world, its points as the API takes them and as this
 * panel draws them. */
export const fromServer = async (path, options) => {
  const sent = options?.body === undefined ? options : { ...options, body: sendable(options.body) };
  const answer = await request(path, sent);
  return options?.binary ? answer : points(answer);
};
// The width of a cell on the map's own drawing, before zooming.
export const CELL = 48;
const SQRT3 = Math.sqrt(3);
// A side of a canvas, past which browsers refuse or go slowly.
export const CANVAS_LIMIT = 4096;
const TOKEN_FILL = 0.42;
// What a token's ring and shadow take beyond its circle, in the map's pixels
const TOKEN_RING = 6;
const SCENERY_FILL = 0.36;
// The least a token is drawn, of a cell, so its label can be read.
const SMALLEST = 0.26;
export const ZOOM_MIN = 0.1;
export const ZOOM_MAX = 4;
// The least a cell may be on a player's screen as it fits, in pixels, so
// a finger can tap one
export const TAP = 32;
// The least a cell may be as a player's fit takes in the creatures they see
// with a mouse or trackpad, which can point at a smaller one: a token is
// still a token at this size, not a dot
export const POINT = 20;
// The least the fit of what a viewer knows of a map shows, in cells each way
export const KNOWN_LEAST = 8;
// How much of the map, each way, what they know may be before the whole map
// is fitted as it always was
export const KNOWN_WHOLE = 0.9;
// How far, in pixels, a view may be from the frame Fit gives and still be
// that frame, so Fit pressed again shows the whole map
export const FIT_SAME = 4;
export const ZOOM_STEP = 1.25;
export const DRAG_PIXELS = 5;
export const PING_MS = 1600;
export const STEP_MS = 130;
export const WALK_MS = 1800;
// Whole numbers of a tenth of a unit are close enough to aim at by hand.
const MEASURED_DIGITS = 1;
// For a thing whose `token` gives no colour, chosen by its name.
const PALETTE = [
  "#b5482c", "#2c6fb5", "#3f8f4f", "#8a5bb0",
  "#a8801f", "#23888a", "#b0386f", "#5f6b7a",
];

/** Makes an SVG element, with attributes and children. */
export function svg(tag, attributes, ...children) {
  const node = document.createElementNS(SVG, tag);
  for (const [key, value] of Object.entries(attributes ?? {})) {
    node.setAttribute(key, value);
  }
  node.append(...children.filter((c) => c != null && c !== undefined));
  return node;
}

// Where things are on the drawing. Each kind of map gives the same few
// functions, so the rest of this file does not ask which it is.

function squareShape({ columns, rows }) {
  const inside = (c, r) => c >= 0 && r >= 0 && c < columns && r < rows;
  return {
    width: columns * CELL,
    height: rows * CELL,
    unitWidth: CELL,
    centre: ([x, y]) => ({ x: (Number(x) + 0.5) * CELL, y: (Number(y) + 0.5) * CELL }),
    corner: ([x, y]) => ({ x: Number(x) * CELL, y: Number(y) * CELL }),
    at(px, py) {
      const [c, r] = [Math.floor(px / CELL), Math.floor(py / CELL)];
      return inside(c, r) ? [String(c), String(r)] : null;
    },
    outline(at) {
      const { x, y } = this.corner(at);
      return [[x, y], [x + CELL, y], [x + CELL, y + CELL], [x, y + CELL]];
    },
    cells() {
      const all = [];
      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < columns; c++) {
          all.push([String(c), String(r)]);
        }
      }
      return all;
    },
    /** What numbers the edges: a cell for each column along the top and each
     * row down the left, with the number a point's x or y is there. */
    axes() {
      const [across, down] = [[], []];
      for (let c = 0; c < columns; c++) {
        across.push({ at: [c, 0], text: String(c) });
      }
      for (let r = 0; r < rows; r++) {
        down.push({ at: [0, r], text: String(r) });
      }
      return { across, down };
    },
    /** The corner of a cell nearest a point of the drawing. */
    cornerNear(px, py) {
      const fit = (n, most) => Math.max(0, Math.min(most, Math.round(n / CELL)));
      return [String(fit(px, columns)), String(fit(py, rows))];
    },
    step: ([x, y], dx, dy) => (inside(Number(x) + dx, Number(y) + dy)
      ? [String(Number(x) + dx), String(Number(y) + dy)]
      : null),
    /** The side of a cell nearest a point of the drawing, as its two
     * corners, as a door is put along it. */
    sideNear(px, py) {
      const [c, r] = [Math.floor(px / CELL), Math.floor(py / CELL)];
      return inside(c, r) ? nearestSide(px / CELL - c, py / CELL - r, (x, y) => [String(c + x), String(r + y)]) : null;
    },
  };
}

/** Of a cell's four sides, the one nearest a point `fx`, `fy` across it,
 * each from 0 to 1, as its two corners, each made by `corner` from its
 * place on the cell, 0 or 1 across and down. */
function nearestSide(fx, fy, corner) {
  const sides = [
    [fy, [0, 0], [1, 0]],
    [1 - fy, [0, 1], [1, 1]],
    [fx, [0, 0], [0, 1]],
    [1 - fx, [1, 0], [1, 1]],
  ];
  sides.sort((a, b) => a[0] - b[0]);
  return sides[0].slice(1).map(([x, y]) => corner(x, y));
}

/** Hex cells, with `q` and `r` as the server has them. A rectangle of them
 * is shifted on odd rows when pointy and odd columns when flat. */
function hexShape({ columns, rows, orientation }) {
  const flat = orientation === "flat";
  // The distance from a centre to a corner, so a cell is `CELL` across its
  // flat sides.
  const size = CELL / SQRT3;
  const axial = (c, r) => (flat
    ? [c, r - (c - (c & 1)) / 2]
    : [c - (r - (r & 1)) / 2, r]);
  const offset = (q, r) => (flat
    ? [q, r + (q - (q & 1)) / 2]
    : [q + (r - (r & 1)) / 2, r]);
  const inside = (q, r) => {
    const [c, row] = offset(q, r);
    return c >= 0 && row >= 0 && c < columns && row < rows;
  };
  const raw = (q, r) => (flat
    ? { x: size * 1.5 * q, y: size * SQRT3 * (r + q / 2) }
    : { x: size * SQRT3 * (q + r / 2), y: size * 1.5 * r });
  const all = [];
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < columns; c++) {
      all.push(axial(c, r));
    }
  }
  // A corner is at thirds of `q` and `r` from its cell (see geometry.rs).
  const corners = [[1, 1], [-1, 2], [-2, 1], [-1, -1], [1, -2], [2, -1]];
  const points = all.flatMap(([q, r]) => corners.map(([a, b]) => raw(q + a / 3, r + b / 3)));
  const left = Math.min(...points.map((p) => p.x));
  const top = Math.min(...points.map((p) => p.y));
  const place = (q, r) => {
    const { x, y } = raw(q, r);
    return { x: x - left, y: y - top };
  };
  const nearest = (px, py) => {
    const [x, y] = [px + left, py + top];
    const q = flat ? x / (size * 1.5) : (x / (size * SQRT3)) - (y / (size * 1.5)) / 2;
    const r = flat ? (y / (size * SQRT3)) - (x / (size * 1.5)) / 2 : y / (size * 1.5);
    const s = -q - r;
    const rs = Math.round(s);
    let [rq, rr] = [Math.round(q), Math.round(r)];
    const [dq, dr, ds] = [Math.abs(rq - q), Math.abs(rr - r), Math.abs(rs - s)];
    if (dq > dr && dq > ds) {
      rq = -rr - rs;
    } else if (dr > ds) {
      rr = -rq - rs;
    }
    return [rq, rr];
  };
  return {
    width: Math.max(...points.map((p) => p.x)) - left,
    height: Math.max(...points.map((p) => p.y)) - top,
    unitWidth: CELL,
    centre: ([q, r]) => place(Number(q), Number(r)),
    corner: ([q, r]) => place(Number(q), Number(r)),
    edge: ([q, r, side]) => [
      place(q + corners[(side + 5) % 6][0] / 3, r + corners[(side + 5) % 6][1] / 3),
      place(q + corners[side][0] / 3, r + corners[side][1] / 3),
    ],
    at(px, py) {
      const [q, r] = nearest(px, py);
      return inside(q, r) ? [String(q), String(r)] : null;
    },
    /** The side of a cell nearest a point of the drawing, as `[q, r, side]`. */
    edgeNear(px, py) {
      const [q, r] = nearest(px, py);
      if (!inside(q, r)) {
        return null;
      }
      const far = (side) => {
        const [a, b] = this.edge([q, r, side]);
        return Math.hypot((a.x + b.x) / 2 - px, (a.y + b.y) / 2 - py);
      };
      const sides = [0, 1, 2, 3, 4, 5].sort((a, b) => far(a) - far(b));
      return [q, r, sides[0]];
    },
    outline: ([q, r]) => corners.map(([a, b]) => {
      const { x, y } = place(Number(q) + a / 3, Number(r) + b / 3);
      return [x, y];
    }),
    cells: () => all.map(([q, r]) => [String(q), String(r)]),
    /** The first cell of each column and of each row, with its `q, r` where
     * the other number is not the same all along the edge. */
    axes() {
      const [across, down] = [[], []];
      for (let c = 0; c < columns; c++) {
        const [q, r] = all[c];
        across.push({ at: [q, r], text: flat ? `${q}, ${r}` : String(q) });
      }
      for (let row = 0; row < rows; row++) {
        const [q, r] = all[row * columns];
        down.push({ at: [q, r], text: flat ? String(r) : `${q}, ${r}` });
      }
      return { across, down };
    },
    step([q, r], dx, dy) {
      const [nq, nr] = [Number(q) + dx, Number(r) + dy];
      return inside(nq, nr) ? [String(nq), String(nr)] : null;
    },
  };
}

function measuredShape({ width, height, step }) {
  const pace = CELL / Number(step);
  const [wide, high] = [Number(width), Number(height)];
  const shown = (n, most) => String(Number(Math.min(most, Math.max(0, n)).toFixed(MEASURED_DIGITS)));
  return {
    width: wide * pace,
    height: high * pace,
    unitWidth: pace,
    pace,
    lattice: Number(step) * pace,
    centre: ([x, y]) => ({ x: Number(x) * pace, y: Number(y) * pace }),
    corner: ([x, y]) => ({ x: Number(x) * pace, y: Number(y) * pace }),
    at(px, py) {
      const [x, y] = [px / pace, py / pace];
      const off = x < 0 || y < 0 || x > wide || y > high;
      return off ? null : [shown(x, wide), shown(y, high)];
    },
    // A cell of the hidden lattice, around its middle.
    outline([x, y]) {
      const half = (Number(step) * pace) / 2;
      const [cx, cy] = [Number(x) * pace, Number(y) * pace];
      return [[cx - half, cy - half], [cx + half, cy - half], [cx + half, cy + half], [cx - half, cy + half]];
    },
    cells: () => [],
    /** A number at each step of the lattice, for a point is typed in the map's own units. */
    axes() {
      const [across, down] = [[], []];
      for (let x = 0; x <= wide; x += Number(step)) {
        across.push({ at: [x, 0], text: String(x) });
      }
      for (let y = 0; y <= high; y += Number(step)) {
        down.push({ at: [0, y], text: String(y) });
      }
      return { across, down };
    },
    cornerNear: (px, py) => [shown(px / pace, wide), shown(py / pace, high)],
    // A side of a cell of the hidden lattice, from one of its corners
    sideNear(px, py) {
      const unit = Number(step);
      const [x, y] = [px / pace, py / pace];
      if (x < 0 || y < 0 || x > wide || y > high) {
        return null;
      }
      const [c, r] = [Math.floor(x / unit), Math.floor(y / unit)];
      return nearestSide(x / unit - c, y / unit - r, (a, b) => [shown((c + a) * unit, wide), shown((r + b) * unit, high)]);
    },
    step: ([x, y], dx, dy) => [shown(Number(x) + dx * Number(step), wide), shown(Number(y) + dy * Number(step), high)],
  };
}

/** A distance in the map's words, as the engine says it (`SpaceWords::said`):
 * a whole one in the game's larger units, the two largest which are not
 * nought, "1 mile and 20 feet", "5 feet"; one with a fraction in the unit
 * alone. `map` holds `unit`, `units` and `larger`, smallest first, each with
 * `name`, `units` and `of`. */
export function distanceWords(map, distance) {
  const n = Number(distance);
  const plural = (k, one, many) => `${k} ${k === 1 ? one : many}`;
  if (!Number.isSafeInteger(n) || n <= 0 || !map.larger?.length) {
    return `${distance} ${n === 1 ? map.unit : map.units}`;
  }
  const sizes = [{ unit: map.unit, units: map.units, size: 1 }];
  for (const l of map.larger) {
    sizes.push({ unit: l.name, units: l.units, size: sizes[sizes.length - 1].size * l.of });
  }
  let left = n;
  const said = [];
  for (const { unit, units, size } of sizes.reverse()) {
    const k = Math.floor(left / size);
    left %= size;
    if (k > 0 && said.length < 2) {
      said.push(plural(k, unit, units));
    }
  }
  return said.join(" and ");
}

export function shapeOf(grid) {
  switch (grid.kind) {
    case "square":
      return squareShape(grid);
    case "hex":
      return hexShape(grid);
    case "measured":
      return measuredShape(grid);
    default:
      return null;
  }
}

// A token's size on the drawing.

export function middle(token) {
  const spots = token.cells.map(state.shape.centre);
  return {
    x: spots.reduce((sum, p) => sum + p.x, 0) / spots.length,
    y: spots.reduce((sum, p) => sum + p.y, 0) / spots.length,
  };
}

/** How far a token's middle is from where it stands, as a large token's
 * position is one of its cells. */
export function offsetOf(token) {
  const [m, at] = [middle(token), state.shape.centre(token.at)];
  return { x: m.x - at.x, y: m.y - at.y };
}

/** Where a token's middle would be, standing at `goal`. */
export function middleAt(token, goal) {
  const [at, off] = [state.shape.centre(goal), offsetOf(token)];
  return { x: at.x + off.x, y: at.y + off.y };
}

export function radius(token) {
  const fill = token.kind === "scenery" ? SCENERY_FILL : TOKEN_FILL;
  if (state.map.grid.kind === "measured") {
    return Math.max((Number(token.size) * state.shape.pace) / 2, CELL * SMALLEST);
  }
  const centre = middle(token);
  const far = Math.max(...token.cells.map((c) => {
    const p = state.shape.centre(c);
    return Math.hypot(p.x - centre.x, p.y - centre.y);
  }));
  return far + fill * CELL;
}

/** Its colour to the top layer whose sense found it, if that says one. If
 * a viewer turns a layer off, the next sense which found it is used. */
function seenColour(thing) {
  const layers = (state.map?.layers ?? []).filter((l) => l.sense && layerOn(l));
  const top = [...layers].reverse().find((l) => thing.found?.includes(l.sense));
  return top ? thing.appears?.[top.sense] : undefined;
}

export function fillOf(thing) {
  const seen = seenColour(thing);
  if (seen) {
    return seen;
  }
  if (thing.color) {
    return thing.color;
  }
  let sum = 0;
  for (const letter of thing.name) {
    sum = (sum * 31 + letter.charCodeAt(0)) % 9973;
  }
  return PALETTE[sum % PALETTE.length];
}

/** The label's colour on a fill, so it can always be read. */
export function inkOn(fill) {
  const part = (at) => parseInt(fill.slice(at, at + 2), 16);
  const light = 0.299 * part(1) + 0.587 * part(3) + 0.114 * part(5);
  return light > 150 ? "#26221c" : "#fffdf8";
}

/** The name of an area of `cells`, `label`, at its middle, as large as
 * its width has room for, from a third to three fifths of a cell, so a
 * building's name reads across it and a well's fits it. Where that is off
 * the area, as an L-shaped area's middle may be, or over another area,
 * `others`, the cells of the other areas shown, as a square's is over its
 * well, or over a prop, `taken`, the boxes of `propBoxes`, as a door's is
 * over its mark, it is the nearest place on its own cells over none of
 * them, or else just under or over the area, or else its middle (see The
 * GM's overlay in docs/page/maps.md). */
export function areaName(cells, label, kind, others = [], taken = []) {
  const side = state.shape.lattice ?? CELL;
  const centres = cells.map((cell) => state.shape.centre(cell));
  const mean = {
    x: centres.reduce((sum, c) => sum + c.x, 0) / centres.length,
    y: centres.reduce((sum, c) => sum + c.y, 0) / centres.length,
  };
  const xs = centres.map((c) => c.x);
  const ys = centres.map((c) => c.y);
  const wide = Math.max(...xs) - Math.min(...xs) + side;
  const size = Math.min(side * 0.6, Math.max(side / 3, wide / (Math.max(1, label.length) * 0.6)));
  // Somewhere on the area: within three quarters of a cell of a cell of it
  const away = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
  const onIt = (spot) => centres.some((c) => away(c, spot) <= side * 0.75);
  // The name's box at a spot, and whether another area's cell or a prop
  // meets it
  const across = (size * 0.6 * label.length) / 2;
  const down = size * 0.6;
  const boxAt = (spot) => ({ x0: spot.x - across, y0: spot.y - down, x1: spot.x + across, y1: spot.y + down });
  const meets = (a, b) => a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
  const blocks = [
    ...others.map((cell) => state.shape.centre(cell)).map((c) => ({ x0: c.x - side / 2, y0: c.y - side / 2, x1: c.x + side / 2, y1: c.y + side / 2 })),
    ...taken,
  ];
  const clear = (spot) => !blocks.some((b) => meets(boxAt(spot), b));
  // The middle, then its column on each row nearer it, then the cells
  const rows = [...new Set(ys)].map((y) => ({ x: mean.x, y }));
  const byNear = (spots) => spots.sort((a, b) => away(a, mean) - away(b, mean));
  const spots = [mean, ...byNear(rows), ...byNear([...centres])].filter(onIt);
  // Just under the area, or over it, where all on it is taken
  const beside = [
    { x: mean.x, y: Math.max(...ys) + side / 2 + down + 2 },
    { x: mean.x, y: Math.min(...ys) - side / 2 - down - 2 },
  ];
  const at = spots.find(clear) ?? beside.find(clear) ?? spots[0] ?? centres[0];
  const name = svg("text", { class: kind, x: at.x, y: at.y, "text-anchor": "middle", "dominant-baseline": "central" }, label);
  name.style.fontSize = `${size}px`;
  name.style.strokeWidth = `${size / 4}px`;
  return name;
}

/** Each name in `group` kept on the map: a label longer than its area runs
 * over it, but not off the map, where it would be cut short. */
export function namesOnMap(group, which = "text") {
  for (const name of group.querySelectorAll(which)) {
    const box = name.getBBox?.();
    if (!box || box.width === 0) {
      continue;
    }
    // Its halo too, which the box leaves out, with the room a browser
    // gives a stroke's corners
    const halo = Number.parseFloat(name.style.strokeWidth) || 0;
    const shift = Math.max(0, halo - box.x) - Math.max(0, box.x + box.width + halo - state.shape.width);
    if (shift !== 0) {
      name.setAttribute("x", String(Number(name.getAttribute("x")) + shift));
    }
  }
}

// The most of a mark's words its note shows
const NOTE_CHARACTERS = 32;

/** The circles of the tokens on the map, which a mark's note keeps off. */
export function tokenCircles() {
  // With the room a token's ring and shadow take, drawn beyond its circle
  return state.map.tokens.filter((t) => t.cells?.length).map((t) => ({ ...middle(t), r: radius(t) + TOKEN_RING }));
}

/** Where a mark's note goes, at `at`, its words `shown` and its width:
 * the first of the mark's right, left, top and bottom which covers none of
 * `blocked`, the tokens' circles, and meets none of `taken`, the boxes of
 * the notes put before it, else the first which covers no token, or its
 * right if none is clear. The box it takes is `box`, `{x0, y0, x1, y1}`. */
export function notePlace(text, at, blocked, whole = false, taken = []) {
  const shown = text.length > NOTE_CHARACTERS ? `${text.slice(0, NOTE_CHARACTERS - 1)}…` : text;
  // Opened, the whole of it in lines of a width, as a note is read
  const lines = whole ? noteLines(text) : [shown];
  const wide = Math.max(...lines.map((l) => l.length)) * 7 + 12;
  // How far the note's box is into the tokens' circles, 0 where it covers none
  const over = ([x, y]) => blocked.reduce((sum, b) => {
    const near = { x: Math.min(Math.max(b.x, x), x + wide), y: Math.min(Math.max(b.y, y - 11), y + 11) };
    return sum + Math.max(0, b.r - Math.hypot(near.x - b.x, near.y - b.y));
  }, 0);
  // Its right, left, above and below first, then further out, above and below
  // either side, so a crowded place still has a clear one near
  const spots = [
    [at.x + 14, at.y], [at.x - 14 - wide, at.y], [at.x - wide / 2, at.y - 30], [at.x - wide / 2, at.y + 30],
    [at.x + 14, at.y - 36], [at.x + 14, at.y + 36], [at.x - 14 - wide, at.y - 36], [at.x - 14 - wide, at.y + 36],
    [at.x - wide / 2, at.y - 54], [at.x - wide / 2, at.y + 54],
    // Further out still, where other notes take those
    ...[56, 76, 96].flatMap((d) => [[at.x + 14, at.y - d], [at.x + 14, at.y + d], [at.x - 14 - wide, at.y - d], [at.x - 14 - wide, at.y + d], [at.x - wide / 2, at.y - d - 20], [at.x - wide / 2, at.y + d + 20]]),
  ];
  // A note is askew by 2 degrees, which takes its far end this much off level
  const tilt = Math.ceil(wide * 0.035) + 2;
  const boxOf = ([x, y]) => ({ x0: x, y0: y - 11 - tilt, x1: x + wide, y1: y + (whole ? 6 + 16 * lines.length - 11 : 11) + tilt });
  const free = (c) => !taken.some((t) => meets(boxOf(c), t));
  const [x, y] = spots.find((c) => over(c) === 0 && free(c)) ?? spots.find((c) => over(c) === 0) ?? spots.reduce((a, c) => (over(c) < over(a) - 0.5 ? c : a));
  return { x, y, wide, shown, lines, box: boxOf([x, y]) };
}

// The widest a line of a note opened is, in characters
const NOTE_LINE = 40;

/** A note's words in lines of at most `NOTE_LINE` characters, broken at
 * spaces (a word longer than that is a line of its own). */
export function noteLines(text) {
  const lines = [];
  let line = "";
  for (const word of text.split(/\s+/).filter(Boolean)) {
    if (line && line.length + 1 + word.length > NOTE_LINE) {
      lines.push(line);
      line = word;
    } else {
      line = line ? `${line} ${word}` : word;
    }
  }
  return line ? [...lines, line] : lines;
}

/** The boxes the marks shown take, `{x0, y0, x1, y1}`: each one's
 * symbol, and its note, as `notePlace` puts it. */
export function markBoxes() {
  const around = ({ x, y }, r) => ({ x0: x - r, y0: y - r, x1: x + r, y1: y + r });
  const boxes = [];
  const notes = [];
  const blocked = tokenCircles();
  for (const layer of (state.map.layers ?? []).filter(layerOn)) {
    for (const mark of layer.marks ?? []) {
      const spot = mark.at ?? mark.cells?.[0];
      if (!spot) {
        continue;
      }
      const at = state.shape.centre(spot);
      boxes.push(around(at, 12));
      if (mark.text) {
        const note = notePlace(mark.text, at, blocked, false, notes);
        notes.push(note.box);
        boxes.push({ x0: note.x, y0: note.y - 11, x1: note.x + note.wide, y1: note.y + 11 });
      }
    }
  }
  return boxes;
}

const meets = (a, b) => a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;

/** A way out at the cell `at`: its mark at the foot of the cell, a third
 * of a cell across, and where it leads, `label`, under it, or over it
 * where a mark or its note is under it, as large as an area's name. */
export function wayOutPlace(at, label, marks = markBoxes(), blocked = []) {
  const { x, y } = state.shape.centre(at);
  let mark = { x, y: y + CELL * 0.16 };
  let r = Math.max(9, CELL * 0.34);
  // Where a token stands on it or by it, the mark is smaller and at the
  // cell's corner which covers none, so the token stays readable
  const covers = (m, rr) => blocked.some((b) => Math.hypot(b.x - m.x, b.y - m.y) < b.r + rr);
  if (covers(mark, r)) {
    const small = Math.max(7, CELL * 0.2);
    const corners = [[1, 1], [-1, 1], [1, -1], [-1, -1]].map(([dx, dy]) => ({ x: x + dx * CELL * 0.56, y: y + dy * CELL * 0.56 }));
    const best = corners.find((c) => !covers(c, small)) ?? corners.reduce((a, c) => (blocked.filter((b) => Math.hypot(b.x - c.x, b.y - c.y) < b.r + small).length < blocked.filter((b) => Math.hypot(b.x - a.x, b.y - a.y) < b.r + small).length ? c : a));
    mark = best;
    r = small;
  }
  const size = CELL * 0.42;
  const half = (size * 0.58 * label.length) / 2;
  const boxAt = (base) => ({ x0: x - half, y0: base - size * 0.8, x1: x + half, y1: base + size * 0.25 });
  const under = mark.y + r + CELL * 0.3;
  const over = mark.y - r - CELL * 0.12;
  // Under the mark, or over it, or further out, the first where the words
  // meet no mark and cover no token; else the one which covers the fewest
  // tokens, as a party standing at the way out would be under its name
  const covered = (b) => blocked.filter((t) => {
    const box = boxAt(b);
    return t.x > box.x0 - t.r && t.x < box.x1 + t.r && t.y > box.y0 - t.r && t.y < box.y1 + t.r;
  }).length;
  const spots = [under, over, under + CELL * 0.45, over - CELL * 0.45];
  const free = spots.filter((b) => !marks.some((m) => meets(boxAt(b), m)));
  const base = free.find((b) => covered(b) === 0) ?? [...free].sort((a, b) => covered(a) - covered(b))[0] ?? under;
  return { mark, r, size, label: { x, y: base }, box: boxAt(base) };
}

/** The cells of a region written as an area, a circle or a square, rather
 * than as cells: those whose middle is in it. A measured map has none. */
export function areaCells(area) {
  if (!area?.centre) {
    return [];
  }
  const { x, y } = state.shape.centre(area.centre);
  const unit = state.shape.unitWidth / Number(state.map.grid.scale ?? 1);
  const far = (c) => Math.hypot(c.x - x, c.y - y);
  const inIt = area.kind === "circle"
    ? (c) => far(c) <= Number(area.radius) * unit
    : area.kind === "ring"
      ? (c) => far(c) <= Number(area.outer) * unit && far(c) > Number(area.inner) * unit
      : area.kind === "square"
        ? (c) => Math.max(Math.abs(c.x - x), Math.abs(c.y - y)) <= (Number(area.side) * unit) / 2
        : () => false;
  return (state.shape.cells?.() ?? []).filter((cell) => inIt(state.shape.centre(cell)));
}

/** The boxes what is drawn on the map takes, which an area's name keeps
 * off, `{x0, y0, x1, y1}`: each mark shown, its symbol and its note; each
 * piece of scenery; the sites, with their names, and the ways out. Not
 * those who move about, or a name would move with them. */
export function propBoxes() {
  const side = state.shape.lattice ?? CELL;
  const around = ({ x, y }, r) => ({ x0: x - r, y0: y - r, x1: x + r, y1: y + r });
  const marks = markBoxes();
  const boxes = [...marks];
  for (const token of state.map.tokens.filter((t) => t.kind === "scenery" && t.cells?.length)) {
    boxes.push(around(middle(token), radius(token)));
  }
  // A site's mark and its name under it, 13 units high
  for (const site of state.map.sites ?? []) {
    const at = state.shape.centre(site.at);
    const half = Math.max(side / 2, (13 * 0.6 * (site.label ?? "").length) / 2);
    boxes.push({ x0: at.x - half, y0: at.y - side / 2, x1: at.x + half, y1: at.y + side * 0.5 + 6 });
  }
  for (const out of state.map.way_out ? state.map.way_out_at ?? [] : []) {
    const placed = wayOutPlace(out, `To ${state.map.way_out}`, marks);
    boxes.push(around(placed.mark, placed.r), placed.box);
  }
  return boxes;
}

/** The least ring, in screen pixels, round a player's own token, which is
 * to be found at a glance; and, in screen pixels, how far a seated
 * character's ring stands out from its token on the GM's map, how far a
 * name stands over it and how large the name is. */
const FIND_LEAST = 15;
const FIND_SEATED = 3;
const FIND_NAME = 12;
const FIND_PING = 20;

/** Sizes each token's find ring for the view's zoom, its strokes being the
 * same in pixels whatever the zoom (the stylesheet): a player's own is
 * never under `FIND_LEAST` pixels out from the token's middle, and the
 * GM's seated character's is just outside its body, so it never takes in a
 * neighbour. Also the pings of a find, and the names shown over the
 * tokens, each at a size of its own (see Reading a map in
 * docs/page/maps.md). */
export function sizeFinds(k = view.k) {
  const world = state.parts.world;
  for (const mark of world?.querySelectorAll(".token-find") ?? []) {
    const r = Number(mark.dataset.r);
    const ring = mark.classList.contains("token-find-seated") ? r + FIND_SEATED / k : Math.max(r + 4 / k, FIND_LEAST / k);
    for (const circle of mark.querySelectorAll("circle")) {
      circle.setAttribute("r", ring);
    }
  }
  for (const circle of world?.querySelectorAll(".map-find-ping circle") ?? []) {
    circle.setAttribute("r", FIND_PING / k);
  }
  for (const tag of world?.querySelectorAll(".find-name") ?? []) {
    const text = tag.querySelector("text");
    const back = tag.querySelector("rect");
    text.setAttribute("font-size", FIND_NAME / k);
    text.setAttribute("y", -(Number(tag.dataset.r) + (FIND_SEATED + 7) / k));
    const box = text.getBBox();
    const pad = 3 / k;
    back.setAttribute("x", box.x - pad);
    back.setAttribute("y", box.y - pad / 2);
    back.setAttribute("width", box.width + 2 * pad);
    back.setAttribute("height", box.height + pad);
    back.setAttribute("rx", pad);
  }
}
