// Small pictures of a design's maps, drawn beside a file's blocks (see Blocks
// and maps in MVP44.md): each map as `GET /designs/{design}/maps` gives it,
// the same as `GET /maps/{map}` in a world, read only. Grounds are drawn
// with their tile sets' pictures, each shrunk once to the size it is drawn
// at and kept, or in their colours while a picture has not come; numbers
// become floating point here for drawing alone.
import { MapPanel } from "./map.js";
import { wallKind } from "./mapkey.js";
import { CELL } from "./mapgeometry.js";
import { SITE_ICONS } from "./mapsites.js";
import { tilePicture, tileSets } from "./maptiles.js";
import { tiles } from "./mapstate.js";
import { Dom, h, hbutton } from "./vdom.js";

// The widest a picture is drawn, in CSS pixels, before the screen's own
// density: wider than the pane, so it stays sharp as the pane grows.
const WIDEST = 520;

/** The tile sets, once they have come: their grounds' colours. */
function setsCame() {
  tileSets();
  return tiles.asked ?? Promise.resolve([]);
}

/** A colour of the page's theme, as the map's drawing uses it. */
export function themed(name, otherwise) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || otherwise;
}

/** Each ground a map's sets have, by its name: the first set's where two
 * have one of that name, as the map's own drawing takes it. */
function groundsOf(map) {
  const grounds = new Map();
  for (const name of map.tilesets ?? []) {
    const set = (tiles.sets ?? []).find((s) => s.name === name);
    for (const ground of set?.grounds ?? []) {
      if (!grounds.has(ground.name)) {
        grounds.set(ground.name, ground);
      }
    }
  }
  return grounds;
}

// The longest the pictures are waited for before the maps are drawn in
// colours where they have not come, in milliseconds
const PICTURES_WAIT = 5000;

// The pixels a side of a picture's small copy (see Tile sets in docs/dsl/maps.md)
const SMALL = 256;

/** The address of the picture a ground is drawn with at `side` pixels a
 * picture: its small copy where that is large enough, or the picture. */
function pictureFor(ground, side) {
  const small = ground?.small?.[0];
  return small && side <= SMALL ? small : ground?.images?.[0];
}

/** The pictures of the grounds `maps` are drawn with, at the size each is
 * drawn, loaded, or as many as come in time: a picture which cannot be
 * loaded is drawn as its colour. */
function picturesFor(maps) {
  const urls = new Set();
  const density = window.devicePixelRatio || 1;
  for (const map of maps) {
    const shape = MapPanel.shapeOf(map.grid);
    if (!shape) {
      continue;
    }
    // As `drawn` draws it
    const pixels = Math.min(1, WIDEST / shape.width) * density;
    const grounds = groundsOf(map);
    const named = [map.base, ...(map.grounds ?? []).map((g) => g.name), ...(map.terrain ?? []).map((t) => t.ground)];
    for (const name of named) {
      const ground = grounds.get(name);
      const url = pictureFor(ground, Number(ground?.span ?? 4) * (shape.lattice ?? CELL) * pixels);
      if (url) {
        urls.add(url);
      }
    }
  }
  const loads = [...urls].map((url) => {
    tilePicture(url);
    return tiles.pictures.get(url).image.decode().catch(() => null);
  });
  return Promise.race([Promise.all(loads), new Promise((done) => setTimeout(done, PICTURES_WAIT))]);
}

/** Each picture shrunk to the pixels it is drawn at, by its address and
 * size: shrunk once, smoothly, as a pattern of the whole picture shrunk at
 * each fill would be grainy, and drawing again is then a copy. */
const shrunk = new Map();

/** A ground's picture, loaded, `side` pixels square, or null. */
function pictureAt(url, side) {
  const image = tiles.pictures.get(url)?.image;
  if (!image?.complete || !image.naturalWidth) {
    return null;
  }
  const pixels = Math.max(4, Math.min(image.naturalWidth, Math.round(side)));
  const key = `${url}@${pixels}`;
  if (!shrunk.has(key)) {
    const canvas = document.createElement("canvas");
    canvas.width = pixels;
    canvas.height = pixels;
    const pen = canvas.getContext("2d");
    if (!pen) {
      return null;
    }
    pen.imageSmoothingQuality = "high";
    pen.drawImage(image, 0, 0, pixels, pixels);
    shrunk.set(key, canvas);
  }
  return shrunk.get(key);
}

/** One map drawn on a canvas, or `null` for one with no grid to draw. It is
 * drawn at most `widest` CSS pixels across, and no more than `most` times
 * its own size (the workshop's map tools draw it larger than a picture is). */
export function drawn(map, widest = WIDEST, most = 1) {
  const shape = MapPanel.shapeOf(map.grid);
  if (!shape) {
    return null;
  }
  const scale = Math.min(most, widest / shape.width);
  const density = window.devicePixelRatio || 1;
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(shape.width * scale * density));
  canvas.height = Math.max(1, Math.round(shape.height * scale * density));
  canvas.className = "ws-map-canvas";
  // Its size on the page, where it is more than its own, or less
  canvas.dataset.width = String(Math.round(shape.width * scale));
  const pen = canvas.getContext("2d");
  if (!pen) {
    return null;
  }
  pen.scale(scale * density, scale * density);
  paintMap(pen, shape, map, scale);
  return canvas;
}

/** A map painted with `pen`, already scaled to the map's own drawing by
 * `scale`: its grounds with their pictures, terrain and zones in their
 * colours, the grid, its areas, walls, doors, who stands there, and its
 * sites and ways out. */
export function paintMap(pen, shape, map, scale) {
  const outline = (at) => {
    shape.outline(at).forEach(([x, y], i) => (i ? pen.lineTo(x, y) : pen.moveTo(x, y)));
    pen.closePath();
  };
  const cell = (at) => {
    pen.beginPath();
    outline(at);
  };
  // All the cells as one shape, so no seam shows between two of one ground
  const fill = (cells, style, alpha = 1) => {
    if (!cells?.length) {
      return;
    }
    pen.globalAlpha = alpha;
    pen.fillStyle = style;
    pen.beginPath();
    cells.forEach(outline);
    pen.fill();
    pen.globalAlpha = 1;
  };
  // A measured map has no cells: its ground is the whole of it
  const all = shape.cells?.() ?? [];
  const grounds = groundsOf(map);
  // Pixels of the canvas to a unit of the drawing, the screen's density too
  const pixels = pen.getTransform().a;
  /** A ground's picture repeated, one to `span` cells from the map's
   * corner, as the map's own drawing has it; or its colour while there
   * is no picture. */
  const look = (name) => {
    const ground = grounds.get(name);
    const side = Number(ground?.span ?? 4) * (shape.lattice ?? CELL);
    // The one wanted at this size, or else the other, if it has come, as
    // the cells' larger picker draws with what the pictures fetched
    const wanted = pictureFor(ground, side * pixels);
    const other = wanted === ground?.images?.[0] ? ground?.small?.[0] : ground?.images?.[0];
    const picture = (wanted && pictureAt(wanted, side * pixels)) || (other && pictureAt(other, side * pixels)) || null;
    if (!picture) {
      return ground?.color ?? null;
    }
    const pattern = pen.createPattern(picture, "repeat");
    const k = side / picture.width;
    pattern?.setTransform(new DOMMatrix([k, 0, 0, k, 0, 0]));
    return pattern ?? ground.color ?? null;
  };
  // The map's own ground under all, then what is painted on it
  const base = look(map.base) ?? themed("--map-ground", "#ece5d3");
  if (all.length) {
    fill(all, base);
  } else {
    pen.fillStyle = base;
    pen.fillRect(0, 0, shape.width, shape.height);
  }
  for (const ground of map.grounds ?? []) {
    fill(ground.cells, look(ground.name) ?? themed("--map-land", "#8c7a55"));
  }
  for (const t of map.terrain ?? []) {
    const style = (t.ground && look(t.ground)) ?? t.color;
    if (style) {
      fill(t.cells, style, t.ground ? 1 : 0.55);
    }
  }
  for (const z of map.zones ?? []) {
    fill(z.cells, /^#[0-9a-fA-F]{6}$/.test(z.color ?? "") ? z.color : themed("--map-zone", "#6b5a8c"), 0.3);
  }
  // The grid, faint, where it is not too fine to see
  if (shape.unitWidth * scale >= 6) {
    pen.strokeStyle = themed("--map-grid", "#c9bfa9");
    pen.lineWidth = 1 / scale;
    for (const at of all) {
      cell(at);
      pen.stroke();
    }
  }
  for (const r of map.regions ?? []) {
    fill(r.cells, themed("--map-region", "rgba(32, 95, 116, 0.2)"));
    // An area the players cannot see has a dashed edge, as the GM's map has
    if (r.visible === false && r.cells?.length) {
      pen.strokeStyle = themed("--accent", "#8a3b12");
      pen.lineWidth = 1.5 / scale;
      pen.setLineDash([4 / scale, 3 / scale]);
      r.cells.forEach((at) => {
        cell(at);
        pen.stroke();
      });
      pen.setLineDash([]);
    }
  }
  // Walls, then doors and other barriers, which a rule opens, in their own colour
  const line = (stretch, colour, width, dash = []) => {
    pen.setLineDash(dash.map((n) => n / scale));
    pen.strokeStyle = colour;
    pen.lineWidth = width / scale;
    pen.lineCap = "round";
    // As the map's own drawing takes them (`stretches` in mapdraw.js)
    const corners = (stretch.points ?? []).map(shape.corner);
    const ends = stretch.edges ? stretch.edges.map((edge) => shape.edge(edge)) : corners.slice(1).map((to, i) => [corners[i], to]);
    for (const [from, to] of ends) {
      pen.beginPath();
      pen.moveTo(from.x, from.y);
      pen.lineTo(to.x, to.y);
      pen.stroke();
    }
    pen.setLineDash([]);
  };
  // Solid stops both, dashed movement only, dotted sight only, as the map's own
  const DASHES = { both: [], move: [8, 4], sight: [1, 5] };
  for (const w of map.walls ?? []) {
    line(w, themed("--map-wall", "#3f372b"), 3, DASHES[wallKind(w.stops)]);
  }
  for (const b of map.barriers ?? []) {
    line(b, themed("--accent", "#8a3b12"), 4);
  }
  // Who and what stands there, as dots in their own colours, ringed so
  // they stand out from the ground under them
  pen.strokeStyle = themed("--panel", "#fffdf8");
  pen.lineWidth = 1.5 / scale;
  for (const t of map.tokens ?? []) {
    if (!t.at) {
      continue;
    }
    const { x, y } = shape.centre(t.at);
    pen.fillStyle = t.color ?? themed("--ink", "#2b2620");
    pen.beginPath();
    pen.arc(x, y, Math.max(shape.unitWidth * 0.3, 3 / scale), 0, Math.PI * 2);
    pen.fill();
    pen.stroke();
  }
  // Each site as the map draws it (`drawSites` in mapsites.js): its mark at
  // the top of its cell, faint where the party has not found it and dashed
  // where it is hidden from players; and each way out, where Come out is
  const unit = shape.unitWidth;
  const r = Math.max(unit * 0.18, 4 / scale);
  const mark = (x, y, glyph, faint, dashed) => {
    pen.globalAlpha = faint ? 0.55 : 1;
    pen.fillStyle = themed("--panel", "#fffdf8");
    pen.strokeStyle = themed("--ink", "#2b2620");
    pen.lineWidth = 1.5 / scale;
    pen.setLineDash(dashed ? [3 / scale, 2 / scale] : []);
    pen.beginPath();
    pen.arc(x, y, r, 0, Math.PI * 2);
    pen.fill();
    pen.stroke();
    pen.setLineDash([]);
    pen.fillStyle = themed("--ink", "#2b2620");
    pen.font = `${r * 1.2}px system-ui, sans-serif`;
    pen.textAlign = "center";
    pen.textBaseline = "middle";
    pen.fillText(glyph, x, y);
    pen.globalAlpha = 1;
  };
  for (const site of map.sites ?? []) {
    const { x, y } = shape.centre(site.at);
    mark(x, y - unit * 0.3, (SITE_ICONS[site.icon] ?? SITE_ICONS.pin)[0], site.known === false, site.visible === false);
  }
  for (const at of map.way_out ? map.way_out_at ?? [] : []) {
    const { x, y } = shape.centre(at);
    mark(x, y + unit * 0.3, "⇱", false, false);
  }
  // Each region named, where its first cell is, and each site at the foot
  // of its cell, if the picture is large enough to read them
  const words = 11 / scale;
  if (shape.unitWidth * scale >= 4) {
    pen.font = `${words}px system-ui, sans-serif`;
    pen.textAlign = "center";
    pen.textBaseline = "middle";
    pen.lineWidth = 3 / scale;
    pen.strokeStyle = themed("--panel", "#fff");
    pen.fillStyle = themed("--ink", "#222");
    // Each word kept on the picture, and off the ones put before it
    const wanted = [];
    for (const r of map.regions ?? []) {
      if (r.cells?.length) {
        const { x, y } = shape.centre(r.cells[0]);
        wanted.push({ text: r.label ?? r.name, x, y });
      }
    }
    for (const site of map.sites ?? []) {
      const { x, y } = shape.centre(site.at);
      wanted.push({ text: site.label, x, y: y + unit * 0.3, site });
    }
    const halo = pen.lineWidth;
    const spots = labelSpots(
      wanted.map((w) => ({ ...w, wide: pen.measureText(w.text).width + halo, high: words + halo })),
      shape.width,
      shape.height,
    );
    wanted.forEach((w, i) => {
      pen.globalAlpha = w.site?.known === false ? 0.7 : 1;
      pen.strokeText(w.text, spots[i].x, spots[i].y);
      pen.fillText(w.text, spots[i].x, spots[i].y);
      pen.globalAlpha = 1;
    });
  }
}

/**
 * Where each of `labels`, `{x, y, wide, high}` centred on a point, is drawn
 * on a picture `width` by `height`: its own point, but moved along so the
 * whole of it is on the picture (it was cut at the left edge, "old
 * workbench"), and, where it would cover one put before it, up or down by
 * its height a few times, to the first place which covers none, else its
 * own. A label wider than the picture is centred on it.
 */
export function labelSpots(labels, width, height) {
  const put = [];
  return labels.map((label) => {
    const half = label.wide / 2;
    const x = label.wide >= width ? width / 2 : Math.min(Math.max(label.x, half), width - half);
    const boxAt = (y) => ({ x0: x - half, x1: x + half, y0: y - label.high / 2, y1: y + label.high / 2 });
    const free = (y) => {
      const b = boxAt(y);
      return b.y0 >= 0 && b.y1 <= height && !put.some((p) => b.x0 < p.x1 && p.x0 < b.x1 && b.y0 < p.y1 && p.y0 < b.y1);
    };
    const y = [0, 1, -1, 2, -2, 3, -3].map((k) => label.y + k * label.high).find(free) ?? label.y;
    put.push(boxAt(y));
    return { x, y };
  });
}

/** What a map's picture says to a screen reader: its name, and what is on
 * it, as the picture says it to the eye. */
function described(entry) {
  const map = entry.map;
  const regions = (map.regions ?? []).map((r) => r.label ?? r.name);
  const parts = [`Map of ${entry.name}`];
  if (regions.length) {
    parts.push(`areas: ${regions.join(", ")}`);
  }
  const sites = (map.sites ?? []).map((s) => s.label);
  if (sites.length) {
    parts.push(`places: ${sites.join(", ")}`);
  }
  const doors = (map.barriers ?? []).length;
  if (doors) {
    parts.push(`${doors} ${doors === 1 ? "door" : "doors"}`);
  }
  return parts.join("; ");
}

/**
 * The pictures of a file's maps. `w` is the workshop's state; its `maps`,
 * `{ revision, list, error }`, are what the server last gave, and `keys`
 * the maps written in the file shown, in their order there. A picture is
 * kept until the design's revision or the page's colours change, as the
 * workshop is drawn again at each key typed.
 */
export const MapPictures = {
  /** Reads the design's maps again, if it has changed since: done when
   * they are read, whoever asked first. */
  read(w) {
    const design = w.design;
    if (!design || w.maps?.revision === design.revision) {
      return Promise.resolve();
    }
    if (w.maps?.asking === design.revision) {
      return w.mapsReading;
    }
    const asking = design.revision;
    w.maps = { ...(w.maps ?? { list: [] }), asking };
    w.mapsReading = (async () => {
      try {
        const [answer] = await Promise.all([w.api(`/designs/${design.id}/maps`), setsCame()]);
        const read = MapPanel.points(answer);
        await picturesFor((read.maps ?? []).map((entry) => entry.map));
        w.maps = { revision: read.revision, list: read.maps ?? [], error: null, pictures: new Map() };
      } catch (e) {
        // The last read kept, said to be as it was
        w.maps = { ...(w.maps ?? {}), revision: asking, asking: null, list: w.maps?.list ?? [], error: e.message };
      }
      w.paint();
    })();
    return w.mapsReading;
  },

  /** Whether the pictures are as last read, the design having errors. */
  stale(w) {
    return Boolean(w.maps?.error);
  },

  /**
   * One map's picture, as a figure with its name and Open in the map
   * tools, or null for one not read, or with no grid to draw. `where`
   * keeps each part of the page's pictures apart, as a canvas is in one
   * place at a time.
   */
  one({ w, key, open, where = "file" }) {
    const entry = (w.maps?.list ?? []).find((m) => m.key === key);
    return entry && MapPanel.shapeOf(entry.map.grid) ? figure(w, entry, open, where) : null;
  },

  /** The maps written in `structure`, a file's blocks, by their keys. */
  keysIn(structure) {
    return (structure?.elements ?? [])
      .filter((x) => x.kind === "block" && (x.ident === "map" || x.ident === "entity") && x.labels?.[0])
      .map((x) => x.labels[0]);
  },

  /** The other files of the design which write a map, by their paths: the
   * ones a file with no map says have them. */
  filesWithMaps(w) {
    const keys = (w.maps?.list ?? []).filter((m) => MapPanel.shapeOf(m.map.grid)).map((m) => m.key);
    return Object.entries(w.design?.files ?? {})
      .filter(([path, text]) => path !== w.path && !path.endsWith(".csv") && keys.some((k) => new RegExp(`^(map|entity)\\s+"${k}"`, "m").test(text)))
      .map(([path]) => path);
  },

  /** The pane, drawn by Preact. `open(key)` opens a map in the map tools,
   * `files` are the other files with maps, and `goTo(path)` opens one. */
  view({ w, keys, open, files = [], goTo = null }) {
    const list = w.maps?.list ?? [];
    // A place with no grid, such as a burrow its creatures are in, has
    // nothing to draw
    const here = keys.map((k) => list.find((m) => m.key === k)).filter((m) => m && MapPanel.shapeOf(m.map.grid));
    if (!here.length) {
      return w.maps?.revision != null
        ? h(
            "p",
            { className: "hint ws-maps-none" },
            "No map is written in this file. A place's map is drawn here, beside its blocks, in the file which has it",
            ...(files.length && goTo ? [": ", ...files.flatMap((f, i) => [i ? ", " : null, fileLink(f, goTo)]), "."] : ["."]),
          )
        : h("p", { className: "hint loading", role: "status" }, "Drawing the maps…");
    }
    return h(
      "div",
      { className: "ws-maps-list" },
      w.maps.error
        ? h("p", { className: "hint", role: "status" }, "As last read: the design has errors, so its maps cannot be read again until it has none.")
        : null,
      ...here.map((entry) => figure(w, entry, open, "file")),
    );
  },
};

/** A file's path, as a link which opens it. */
const fileLink = (path, goTo) =>
  h(
    "a",
    {
      href: "#",
      className: "ws-maps-file",
      onclick: (event) => {
        event.preventDefault();
        goTo(path);
      },
    },
    path,
  );

/** A map's picture with its name, kept by where it is shown, its key and
 * the page's colours. */
function figure(w, entry, open, where) {
  const dark = matchMedia("(prefers-color-scheme: dark)").matches;
  w.maps.pictures ??= new Map();
  const id = `${where}:${entry.key}:${dark}`;
  if (!w.maps.pictures.has(id)) {
    w.maps.pictures.set(id, drawn(entry.map));
  }
  const canvas = w.maps.pictures.get(id);
  const name = described(entry);
  if (canvas) {
    canvas.setAttribute("role", "img");
    canvas.setAttribute("aria-label", name);
  }
  return h(
    "figure",
    { className: "ws-map", key: entry.key },
    canvas
      ? h(
          "button",
          { type: "button", className: "ws-map-open", title: `Open ${entry.name} in the map tools`, onclick: () => open(entry.key) },
          h(Dom, { node: canvas }),
        )
      : h("p", { className: "hint" }, `${entry.name} cannot be drawn here.`),
    h(
      "figcaption",
      null,
      h("strong", null, entry.name),
      canvas ? hbutton("Open in the map tools", () => open(entry.key), "small") : null,
    ),
  );
}
