// Tile sets, and the grounds and terrain drawn with them (see Tile sets in docs/dsl/maps.md).
import { draw, stretches } from "./mapdraw.js";
import { penOn } from "./mapfog.js";
import { CELL } from "./mapgeometry.js";
import { MASK_PIXELS, MASK_SCALE, state, tiles } from "./mapstate.js";
import { drawOptions } from "./maptoolbar.js";

/** The tile sets the server has, fetched once; empty until they come. */
export function tileSets() {
  if (!tiles.asked) {
    tiles.asked = fetch("api/v1/tilesets")
      .then((answer) => (answer.ok ? answer.json() : { tilesets: [] }))
      .catch(() => ({ tilesets: [] }))
      .then((listing) => {
        tiles.sets = listing.tilesets ?? [];
        tiles.ready += 1;
        if (state.map && state.shape) {
          draw();
          if (state.tool === "land" || state.tool === "walls") {
            drawOptions();
          }
        }
        return tiles.sets;
      });
  }
  return tiles.sets ?? [];
}

/** The map drawn again as pictures come: once a frame, however many came
 * in it, as a map's pictures come together. */
let drawing = false;
function drawSoon() {
  if (drawing) {
    return;
  }
  drawing = true;
  requestAnimationFrame(() => {
    drawing = false;
    if (state.map && state.shape) {
      draw();
    }
  });
}

/** Whether tile sets or their pictures are still on their way, which the
 * map is drawn again for as they come. A picture which could not be loaded
 * is not waited for. */
export function picturesComing() {
  return (tiles.asked != null && tiles.sets == null) || [...tiles.pictures.values()].some((held) => !held.ok && !held.image.complete);
}

/** A picture of a set, once it has loaded; `null` until then. */
export function tilePicture(url) {
  let held = tiles.pictures.get(url);
  if (!held) {
    held = { image: new Image(), ok: false };
    held.image.onload = () => {
      held.ok = true;
      tiles.ready += 1;
      drawSoon();
    };
    // Drawn without it, so a map being opened is not waited on for ever
    held.image.onerror = () => drawSoon();
    held.image.src = url;
    tiles.pictures.set(url, held);
  }
  return held.ok ? held.image : null;
}

/** A cell's side on the drawing: on a measured map, its hidden lattice's. */
export function cellSide() {
  return state.shape.lattice ?? CELL;
}

/** The grounds of a map's sets, lowest first: each set's in its order, the
 * first set's lowest, and a name the first set's which has it. */
export function groundsOf(of) {
  const out = [];
  for (const name of of?.tilesets ?? []) {
    const set = tileSets().find((s) => s.name === name);
    for (const ground of set?.grounds ?? []) {
      if (!out.some((g) => g.name === ground.name)) {
        out.push(ground);
      }
    }
  }
  return out;
}

/** The walls' looks of a map's sets. */
export function looksOf(of) {
  const out = [];
  for (const name of of?.tilesets ?? []) {
    const set = tileSets().find((s) => s.name === name);
    for (const look of set?.walls ?? []) {
      if (!out.some((l) => l.name === look.name)) {
        out.push(look);
      }
    }
  }
  return out;
}

/** How a ground is filled: its picture repeated across the map, one to
 * `span` cells, from the map's corner; or its colour while there is no
 * picture; or nothing. */
function groundFill(pen, ground) {
  const picture = ground.images?.[0] ? tilePicture(ground.images[0]) : null;
  if (!picture) {
    return ground.color ?? null;
  }
  const pattern = pen.createPattern(picture, "repeat");
  const k = (Number(ground.span) * cellSide()) / (picture.naturalWidth || 1);
  pattern.setTransform(new DOMMatrix([k, 0, 0, k, 0, 0]));
  return pattern;
}

/** A path of cells, and areas, at `k` pixels to a unit of the drawing. */
function shapesOn(pen, cells, areas, k) {
  pen.beginPath();
  for (const cell of cells) {
    const [first, ...rest] = state.shape.outline(cell);
    if (first) {
      pen.moveTo(first[0] * k, first[1] * k);
      rest.forEach(([x, y]) => pen.lineTo(x * k, y * k));
      pen.closePath();
    }
  }
  pen.fill();
  const across = state.shape.unitWidth / Number(state.map.grid.scale ?? 1);
  for (const area of areas) {
    if (area?.kind === "circle") {
      const { x, y } = state.shape.centre(area.centre);
      pen.beginPath();
      pen.arc(x * k, y * k, Number(area.radius) * across * k, 0, Math.PI * 2);
      pen.fill();
    } else if (area?.kind === "square") {
      const { x, y } = state.shape.centre(area.centre);
      const side = Number(area.side) * across * k;
      pen.fillRect(x * k - side / 2, y * k - side / 2, side, side);
    }
  }
}

/** A noise the same for everyone who sees this map, from its id: values
 * on a coarse lattice, read between them, roughly from -1 to 1. */
function noiseOf(id, width, height, spacing) {
  let seed = (Number(id) * 2654435761) >>> 0;
  const random = () => {
    seed = (seed + 0x6d2b79f5) >>> 0;
    let t = seed;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const columns = Math.ceil(width / spacing) + 2;
  const rows = Math.ceil(height / spacing) + 2;
  const values = Float32Array.from({ length: columns * rows }, () => (random() - 0.5) * 3.4);
  return (x, y) => {
    const [fx, fy] = [x / spacing, y / spacing];
    const [cx, cy] = [Math.floor(fx), Math.floor(fy)];
    const [tx, ty] = [fx - cx, fy - cy];
    const at = (c, r) => values[r * columns + c];
    const top = at(cx, cy) * (1 - tx) + at(cx + 1, cy) * tx;
    const bottom = at(cx, cy + 1) * (1 - tx) + at(cx + 1, cy + 1) * tx;
    return top * (1 - ty) + bottom * ty;
  };
}

/** Each ground's mask, by its name, kept while what shapes them is the
 * same: on a fen of 44 by 36 they take a second to work out, and a
 * picture coming or a door opening changes none of them. */
const masks = { key: null, byName: new Map() };

/** The grounds drawn, kept as a picture the size of the ground's canvas,
 * while neither their masks nor their pictures change: the grid shown or
 * hidden, or a door opening, draws the ground again, and each ground drawn
 * through its mask at that size took tens of milliseconds. */
const painted = { key: null, canvas: null };

/** What the masks of the grounds in `order`, at `k`, are worked out from. */
function masksKey(order, k) {
  const [wide, high] = [Math.ceil(state.shape.width * k), Math.ceil(state.shape.height * k)];
  return JSON.stringify([
    state.map.id, state.map.grid, state.shape.width, state.shape.height, wide, high,
    // Only where walls and doors are: a door opening moves none
    [...state.map.walls, ...state.map.barriers].map((line) => line.edges ?? line.points),
    order.map((g) => [g.name, g.cells, g.areas]),
  ]);
}

/** The mask of each ground in `order`, at `k` pixels to a unit of the
 * drawing: its cells and those of every ground drawn over it, with an edge
 * blurred and pushed about by a noise, near an edge only, but never across
 * a wall. Kept, and worked out again only when what shapes them changes. */
function groundMasks(order, k) {
  const [wide, high] = [Math.ceil(state.shape.width * k), Math.ceil(state.shape.height * k)];
  const key = masksKey(order, k);
  if (masks.key === key) {
    return masks.byName;
  }
  const canvas = () => {
    const c = document.createElement("canvas");
    c.width = wide;
    c.height = high;
    return c;
  };
  // Within a little of a wall or a door, an edge is the cells' own
  // Each is read back once for each ground
  const readable = (c) => c.getContext("2d", { willReadFrequently: true });
  const band = canvas();
  const banding = readable(band);
  banding.strokeStyle = "#fff";
  banding.lineWidth = 0.6 * cellSide() * k;
  banding.lineCap = "round";
  for (const line of [...state.map.walls, ...state.map.barriers]) {
    for (const [from, to] of stretches(line)) {
      banding.beginPath();
      banding.moveTo(from.x * k, from.y * k);
      banding.lineTo(to.x * k, to.y * k);
      banding.stroke();
    }
  }
  const nearWall = banding.getImageData(0, 0, wide, high).data;
  const noise = noiseOf(state.map.id, wide, high, (cellSide() * k) / 3);
  const blur = (cellSide() / 5) * k;
  const hard = canvas();
  const soft = canvas();
  const hardPen = readable(hard);
  const softPen = readable(soft);
  const made = new Map();
  order.forEach((ground, i) => {
    // A ground lies under every ground drawn over it, so an edge pulled
    // back shows it, not what is under all
    const above = order.slice(i);
    hardPen.clearRect(0, 0, wide, high);
    hardPen.fillStyle = "#fff";
    shapesOn(hardPen, above.flatMap((g) => g.cells), above.flatMap((g) => g.areas), k);
    const sharp = hardPen.getImageData(0, 0, wide, high).data;
    softPen.clearRect(0, 0, wide, high);
    if ("filter" in softPen) {
      softPen.filter = `blur(${blur}px)`;
      softPen.drawImage(hard, 0, 0);
      softPen.filter = "none";
    } else {
      // Drawn small and large again, which every browser can do
      const small = Math.max(1, Math.round(blur));
      softPen.imageSmoothingEnabled = true;
      softPen.drawImage(hard, 0, 0, wide / small, high / small);
      softPen.drawImage(soft, 0, 0, wide / small, high / small, 0, 0, wide, high);
    }
    const blurred = softPen.getImageData(0, 0, wide, high).data;
    const mask = canvas();
    const maskPen = mask.getContext("2d");
    const out = maskPen.createImageData(wide, high);
    // The box its mask shows anything in, so only that is drawn
    let [left, top, right, bottom] = [wide, high, -1, -1];
    for (let y = 0, at = 3; y < high; y++) {
      for (let x = 0; x < wide; x++, at += 4) {
        let alpha;
        if (nearWall[at] > 0) {
          alpha = sharp[at];
        } else {
          const s = blurred[at] / 255;
          const near = Math.min(1, Math.max(0, 4 * s * (1 - s)));
          alpha = 255 * Math.min(1, Math.max(0, (s - 0.5 + 0.25 * noise(x, y) * near) * 4 + 0.5));
        }
        out.data[at - 3] = 255;
        out.data[at - 2] = 255;
        out.data[at - 1] = 255;
        out.data[at] = alpha;
        if (alpha >= 1) {
          left = Math.min(left, x);
          right = Math.max(right, x);
          top = Math.min(top, y);
          bottom = Math.max(bottom, y);
        }
      }
    }
    maskPen.putImageData(out, 0, 0);
    // In the drawing's units, with a pixel of the mask to spare
    const box = right < 0 ? null : {
      x: (left - 1) / k, y: (top - 1) / k, right: (right + 2) / k, bottom: (bottom + 2) / k,
    };
    made.set(ground.name, { mask, box });
  });
  masks.key = key;
  masks.byName = made;
  return made;
}

/** The grounds painted on the map, from its tile sets, under its terrain
 * and grid (see Drawing the map in docs/page/maps.md): the base, then each ground, a
 * fill across the map through its mask (see `groundMasks`). Kept as a
 * picture, and drawn again only when what it shows changes. */
function drawGrounds(pen, outlined) {
  if (!state.map.tilesets?.length) {
    return;
  }
  const grounds = groundsOf(state.map);
  const rank = new Map(grounds.map((g, i) => [g.name, i]));
  // A cell has one ground: painted, or else its terrain's
  const key = (c) => c.join(",");
  const paintedCells = new Set((state.map.grounds ?? []).flatMap((g) => (g.cells ?? []).map(key)));
  const found = new Map();
  const put = (name, cells, area) => {
    if (!rank.has(name)) {
      return;
    }
    if (!found.has(name)) {
      found.set(name, { name, cells: [], areas: [] });
    }
    found.get(name).cells.push(...cells);
    if (area) {
      found.get(name).areas.push(area);
    }
  };
  for (const land of state.map.terrain) {
    if (land.ground) {
      put(land.ground, (land.cells ?? []).filter((c) => !paintedCells.has(key(c))), land.area);
    }
  }
  for (const ground of state.map.grounds ?? []) {
    put(ground.name, ground.cells ?? [], ground.area);
  }
  const order = [...found.values()].sort((a, b) => rank.get(a.name) - rank.get(b.name));
  // Coarser on a big map, so its edges take no longer than a small one's
  const k = Math.min(MASK_SCALE, Math.sqrt(MASK_PIXELS / (state.shape.width * state.shape.height)));
  const drawnKey = JSON.stringify([
    masksKey(order, k), state.map.base, grounds.map((g) => g.name), tiles.ready,
    pen.canvas.width, pen.canvas.height,
  ]);
  if (painted.key !== drawnKey) {
    const canvas = document.createElement("canvas");
    canvas.width = pen.canvas.width;
    canvas.height = pen.canvas.height;
    const into = canvas.getContext("2d");
    into.setTransform(pen.getTransform());
    paintGrounds(into, outlined, grounds, rank, order, k);
    painted.key = drawnKey;
    painted.canvas = canvas;
  }
  pen.save();
  pen.setTransform(1, 0, 0, 1, 0, 0);
  pen.drawImage(painted.canvas, 0, 0);
  pen.restore();
}

/** The base, and each ground in `order` through its mask, drawn by `pen`. */
function paintGrounds(pen, outlined, grounds, rank, order, k) {
  const base = grounds.find((g) => g.name === state.map.base);
  if (base) {
    const fill = groundFill(pen, base);
    if (fill) {
      pen.fillStyle = fill;
      if (state.map.grid.kind === "hex") {
        pen.fill(outlined);
      } else {
        pen.fillRect(0, 0, state.shape.width, state.shape.height);
      }
    }
  }
  if (order.length === 0) {
    return;
  }
  const made = groundMasks(order, k);
  const scale = pen.canvas.width / state.shape.width;
  for (const ground of order) {
    const { mask, box } = made.get(ground.name);
    const fill = groundFill(pen, grounds[rank.get(ground.name)]);
    if (!fill || !box) {
      continue;
    }
    // Drawn only within its box, on whole pixels of the canvas, so the
    // pictures are not moved by a part of one: most grounds are small
    const left = Math.max(0, Math.floor(box.x * scale));
    const top = Math.max(0, Math.floor(box.y * scale));
    const right = Math.min(pen.canvas.width, Math.ceil(box.right * scale));
    const bottom = Math.min(pen.canvas.height, Math.ceil(box.bottom * scale));
    if (right <= left || bottom <= top) {
      continue;
    }
    const layer = document.createElement("canvas");
    layer.width = right - left;
    layer.height = bottom - top;
    const layerPen = layer.getContext("2d");
    layerPen.setTransform(scale, 0, 0, scale, -left, -top);
    layerPen.fillStyle = typeof fill === "string" ? fill : groundFill(layerPen, grounds[rank.get(ground.name)]);
    layerPen.fillRect(0, 0, state.shape.width, state.shape.height);
    layerPen.globalCompositeOperation = "destination-in";
    layerPen.imageSmoothingEnabled = true;
    layerPen.drawImage(mask, 0, 0, state.shape.width, state.shape.height);
    pen.save();
    if (state.map.grid.kind === "hex") {
      pen.clip(outlined);
    }
    pen.setTransform(1, 0, 0, 1, 0, 0);
    pen.drawImage(layer, left, top);
    pen.restore();
  }
}

export function themeColour(name) {
  return getComputedStyle(state.pane).getPropertyValue(name).trim();
}

export function drawGround() {
  const pen = penOn(state.parts.ground);
  pen.fillStyle = themeColour("--map-ground");
  if (state.map.grid.kind !== "hex") {
    pen.fillRect(0, 0, state.shape.width, state.shape.height);
  }
  const outlined = new Path2D();
  for (const cell of state.shape.cells()) {
    const [first, ...rest] = state.shape.outline(cell);
    if (first) {
      outlined.moveTo(...first);
      rest.forEach((point) => outlined.lineTo(...point));
      outlined.closePath();
    }
  }
  if (state.map.grid.kind === "hex") {
    pen.fill(outlined);
  }
  drawGrounds(pen, outlined);
  drawTerrain(pen);
  if (!state.gridOn) {
    return;
  }
  pen.strokeStyle = themeColour("--map-grid");
  pen.lineWidth = 1;
  pen.stroke(outlined);
  if (state.map.grid.kind === "measured") {
    pen.beginPath();
    for (let x = state.shape.lattice; x < state.shape.width; x += state.shape.lattice) {
      pen.moveTo(x, 0);
      pen.lineTo(x, state.shape.height);
    }
    for (let y = state.shape.lattice; y < state.shape.height; y += state.shape.lattice) {
      pen.moveTo(0, y);
      pen.lineTo(state.shape.width, y);
    }
    pen.setLineDash([2, 6]);
    pen.stroke();
  }
}

/** Each terrain, in its own colour, under the grid. Terrain drawn as a
 * ground is not coloured, and the rest is fainter over grounds, which the
 * GM's Terrain overlay still shows whole. */
function drawTerrain(pen) {
  const grounds = state.map.tilesets?.length ? groundsOf(state.map) : [];
  for (const land of state.map.terrain) {
    if (land.ground && grounds.some((g) => g.name === land.ground)) {
      continue;
    }
    pen.fillStyle = land.color ?? themeColour("--map-land");
    pen.globalAlpha = grounds.length ? 0.2 : 0.45;
    for (const cell of land.cells ?? []) {
      const [first, ...rest] = state.shape.outline(cell);
      pen.beginPath();
      pen.moveTo(...first);
      rest.forEach((point) => pen.lineTo(...point));
      pen.closePath();
      pen.fill();
    }
    drawArea(pen, land.area);
    pen.globalAlpha = 1;
  }
}

/** An area an author wrote: only the page's own picture of it. */
function drawArea(pen, area) {
  if (area?.kind === "circle") {
    const { x, y } = state.shape.centre(area.centre);
    pen.beginPath();
    pen.arc(x, y, Number(area.radius) * state.shape.unitWidth / Number(state.map.grid.scale ?? 1), 0, Math.PI * 2);
    pen.fill();
  } else if (area?.kind === "square") {
    const { x, y } = state.shape.centre(area.centre);
    const side = Number(area.side) * state.shape.unitWidth / Number(state.map.grid.scale ?? 1);
    pen.fillRect(x - side / 2, y - side / 2, side, side);
  }
}
