// Layers, their pictures, marks and notes (see Layers in docs/engine/maps.md).
import { button, el, session } from "./app.js";
import { request } from "./world.js";
import { Media } from "./media.js";
import { cellShade } from "./mapaim.js";
import { draw } from "./mapdraw.js";
import { inRuns, numbered, outlineOf, penOn } from "./mapfog.js";
import { notePlace, svg, tokenCircles } from "./mapgeometry.js";
import { pointIn } from "./mapinput.js";
import { edit } from "./mapmoving.js";
import { snapped } from "./mappaint.js";
import { drawing, state } from "./mapstate.js";

// Layers (see Layers in docs/engine/maps.md).

function choicesKey() {
  return `charming.layers.${session?.path ?? ""}.${state.map?.id}`;
}

/** A viewer's own switches, kept in the browser. It may be empty or
 * refuse, and then they last until the page is left. */
function loadChoices() {
  const key = choicesKey();
  if (state.layerChoicesOf === key) {
    return;
  }
  state.layerChoicesOf = key;
  state.layerChoices = { off: {}, opacity: {} };
  try {
    const kept = JSON.parse(localStorage.getItem(key) ?? "null");
    state.layerChoices = { off: kept?.off ?? {}, opacity: kept?.opacity ?? {} };
  } catch {
    // Nothing kept, then.
  }
}

function saveChoices() {
  try {
    localStorage.setItem(choicesKey(), JSON.stringify(state.layerChoices));
  } catch {
    // It lasts as long as the page, then.
  }
}

export function layerOn(layer) {
  loadChoices();
  return !state.layerChoices.off[layer.name];
}

function choiceMade() {
  saveChoices();
  state.drawnText = null;
  state.drawnLayers = null;
  draw(false);
}

/** The cells a layer shows in for this viewer. */
function layerCells(layer) {
  const sight = state.map.sight;
  if (!sight) {
    return numbered();
  }
  const named = (key) => (layer.sense
    ? inRuns(sight[key][layer.sense])
    : Object.values(sight[key]).flatMap(inRuns));
  return [...named("visible"), ...named("remembered"), ...(layer.sense ? [] : inRuns(sight.own))];
}

/** A picture, fetched once for each stored picture: a layer's tiles keep
 * their paths when it is given a new one. Fetched rather than linked, as it
 * needs the viewer's token. One which fails is fetched again next time. */
const pictures = new Map();

function pictureAt(path, asset) {
  const key = `${asset}:${path}`;
  if (!pictures.has(key)) {
    const fetching = request(path, { binary: true }).then((picture) => createImageBitmap(new Blob([picture])));
    pictures.set(key, fetching);
    fetching.catch(() => {
      if (pictures.get(key) === fetching) {
        pictures.delete(key);
      }
    });
  }
  return pictures.get(key);
}

/** Lets go of every picture held: a bitmap is memory the browser keeps until
 * it is closed, so a map left behind gives its pictures up, and one shown
 * again fetches them again. A paint under way meets a closed one as an image
 * with no width, and leaves it out. */
export function closePictures() {
  for (const fetching of pictures.values()) {
    fetching.then((image) => image.close(), () => {});
  }
  pictures.clear();
}

/** Draws what this viewer has of a layer's picture, each tile where it goes
 * (see Pictures on layers in docs/server/api-server.md), then cuts it to the cells it shows in. */
async function paintPicture(layer, canvas, stale) {
  const { asset, across, down, tiles, whole } = layer.picture;
  const place = whole
    ? [[`/assets/${asset}`, 0, 0, state.shape.width, state.shape.height]]
    : tiles.flatMap(([start, length]) => Array.from({ length }, (_, i) => {
      const n = start + i;
      const [x, y] = [n % across, Math.floor(n / across)];
      const [wide, high] = [state.shape.width / across, state.shape.height / down];
      return [`/maps/${state.map.id}/layers/${encodeURIComponent(layer.name)}/tiles/${n}`, x * wide, y * high, wide, high];
    }));
  const drawn = await Promise.all(place.map(([path]) => pictureAt(path, asset).catch(() => null)));
  if (stale()) {
    return;
  }
  const pen = penOn(canvas);
  pen.filter = layer.filter ? "grayscale(1)" : "none";
  drawn.forEach((image, i) => {
    if (image?.width) {
      pen.drawImage(image, ...place[i].slice(1));
    }
  });
  pen.filter = "none";
  if (layer.tint) {
    pen.globalCompositeOperation = "source-atop";
    pen.globalAlpha = 0.45;
    pen.fillStyle = layer.tint;
    pen.fillRect(0, 0, state.shape.width, state.shape.height);
    pen.globalAlpha = 1;
  }
  pen.globalCompositeOperation = "destination-in";
  pen.fill(outlineOf(layerCells(layer)));
}

const MARK_GLYPHS = { pin: "•", note: "✎", danger: "!", door: "▯", stairs: "≡", treasure: "◆" };

function markOf(mark) {
  const spot_ = mark.at ?? mark.cells?.[0] ?? (mark.area ? null : undefined);
  if (!spot_) {
    return null;
  }
  const { x, y } = state.shape.centre(spot_);
  const shades = (mark.cells ?? []).map((cell) => cellShade(cell, "map-mark-area"));
  const glyph = MARK_GLYPHS[mark.icon] ?? MARK_GLYPHS.pin;
  return svg(
    "g",
    { class: `map-mark map-mark-${mark.icon ?? "pin"}`, "data-mark": mark.id },
    ...shades,
    svg("circle", { cx: x, cy: y, r: 9 }),
    svg("text", { x, y: y + 4, "text-anchor": "middle" }, glyph),
  );
}

/** A mark's words as a note stuck beside it, a little askew, on paper of
 * its own over the map, so it reads whatever is under it: cut short past
 * a line's worth, the whole on pointing. The paper fits the words once
 * they are drawn. It is put at the first of the mark's right, left, top
 * and bottom which covers no token, or on its right if none is clear.
 * `blocked` are the circles of the tokens, `taken` the boxes of the notes put
 * before it, which it keeps off where it can. */
function noteOf(text, at, blocked, taken) {
  if (!text) {
    return null;
  }
  // Opened by a click on it, the whole of the words, in lines, until it is
  // clicked again; a note which is whole already opens to the same
  const whole = state.openNotes.has(text);
  const { x, y, wide, shown, lines, box } = notePlace(text, at, blocked, whole, taken);
  taken.push(box);
  const paper = svg("rect", { class: "map-note-paper", x, y: y - 11, width: wide, height: whole ? 6 + 16 * lines.length : 22, rx: 2 });
  const words = svg(
    "text",
    { class: "map-mark-text", x: x + 6, y: y + 4 },
    ...(whole ? lines.map((line, i) => svg("tspan", { x: x + 6, dy: i === 0 ? 0 : 16 }, line)) : [shown]),
  );
  requestAnimationFrame(() => {
    if (words.isConnected) {
      paper.setAttribute("width", String(words.getBBox().width + 12));
    }
  });
  const flip = () => {
    if (!state.openNotes.delete(text)) {
      state.openNotes.add(text);
    }
    state.drawnNotes = null;
    drawNotes();
  };
  const note = svg("g", {
    class: "map-note",
    transform: `rotate(-2 ${x} ${y})`,
    role: "button",
    tabindex: "0",
    "aria-expanded": String(whole),
    "aria-label": text,
  }, paper, words, svg("title", {}, text));
  // Pressed on the map, a click on it is not a click on the ground under it;
  // but with a tool in hand, as Fog or the walls, a drag may start on a note
  const reading = () => state.tool === "select" || state.tool === "layers";
  note.addEventListener("pointerdown", (event) => {
    if (reading()) {
      event.stopPropagation();
    }
  });
  note.addEventListener("click", () => {
    if (reading()) {
      flip();
    }
  });
  note.addEventListener("keydown", (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      flip();
    }
  });
  return note;
}

export function drawNotes() {
  const blocked = tokenCircles();
  const layers = (state.map.layers ?? []).filter(layerOn);
  const drawn = JSON.stringify([state.map.grid, layers.map((l) => [l.name, l.marks, state.layerChoices.opacity[l.name] ?? l.opacity]), blocked, [...state.openNotes]]);
  if (drawn === state.drawnNotes) {
    return;
  }
  state.drawnNotes = drawn;
  // The boxes of the notes put so far, which the next keeps off
  const taken = [];
  const boxes = layers.map((layer) => {
    const notes_ = (layer.marks ?? []).map((mark) => {
      const spot_ = mark.at ?? mark.cells?.[0];
      return spot_ ? noteOf(mark.text, state.shape.centre(spot_), blocked, taken) : null;
    }).filter(Boolean);
    const drawing_ = svg("svg", { class: "map-layer-marks", width: state.shape.width, height: state.shape.height }, ...notes_);
    const box = el("div", { className: "map-layer map-layer-notes" }, drawing_);
    box.dataset.notesOf = layer.name;
    box.style.opacity = String(Number(state.layerChoices.opacity[layer.name] ?? layer.opacity));
    return box;
  });
  state.parts.notes.replaceChildren(...boxes);
}

/** Each layer in the order written, clipped to the cells it can be seen in:
 * its picture, or with none, its tint or filter, and its marks. */
export function drawLayers() {
  loadChoices();
  const drawn = JSON.stringify([state.map.grid, state.map.layers, state.map.sight, state.layerChoices]);
  if (drawn === state.drawnLayers) {
    return;
  }
  state.drawnLayers = drawn;
  const place = { lower: [], upper: [] };
  for (const layer of state.map.layers ?? []) {
    if (!layerOn(layer)) {
      continue;
    }
    const opacity = state.layerChoices.opacity[layer.name] ?? layer.opacity;
    const canvas = el("canvas", {});
    const painted = layer.tint || layer.filter || layer.picture;
    if (layer.picture) {
      paintPicture(layer, canvas, () => drawn !== state.drawnLayers);
    } else if (painted) {
      const pen = penOn(canvas);
      pen.fillStyle = layer.tint ?? "#808080";
      pen.fill(outlineOf(layerCells(layer)));
    }
    const marks_ = (layer.marks ?? []).map(markOf).filter(Boolean);
    const drawing_ = svg("svg", { class: "map-layer-marks", width: state.shape.width, height: state.shape.height }, ...marks_);
    const filtered = layer.filter && !layer.tint && !layer.picture ? " map-layer-grey" : "";
    const box = el("div", { className: `map-layer${filtered}` }, ...(painted ? [canvas] : []), drawing_);
    box.dataset.layer = layer.name;
    box.style.opacity = String(Number(opacity));
    place[layer.above ? "upper" : "lower"].push(box);
  }
  state.parts.lower.replaceChildren(...place.lower);
  state.parts.upper.replaceChildren(...place.upper);
}

/** The **Layers** tool: a switch for each, and for the GM, what can be done
 * to them. */
export function layerOptions(field) {
  const layers = state.map?.layers ?? [];
  // Short to see, and in full to a screen reader.
  const named = (text, label, onclick) => {
    const b = button(text, onclick);
    b.ariaLabel = label;
    return b;
  };
  const rows = layers.map((layer) => {
    const on = el("input", {
      type: "checkbox",
      checked: layerOn(layer),
      onchange: () => {
        state.layerChoices.off[layer.name] = !on.checked;
        choiceMade();
      },
    });
    const parts_ = [field(layer.label, on)];
    if (session.gm) {
      const strength = el("input", {
        type: "range",
        min: "0",
        max: "1",
        step: "0.05",
        value: String(state.layerChoices.opacity[layer.name] ?? layer.opacity),
        ariaLabel: `Opacity of ${layer.label}`,
        oninput: () => {
          state.layerChoices.opacity[layer.name] = strength.value;
          choiceMade();
        },
      });
      const show = (visible) => edit({ kind: "layer", map: state.map.id, name: layer.name, set: { visible } });
      const choose = named(
        layer.image ? "Change picture..." : "Choose a picture...",
        `Picture for ${layer.label}`,
        () => Media.choosePicture(`A picture for ${layer.label}`, (image) =>
          edit({ kind: "layer", map: state.map.id, name: layer.name, set: { image } }), { has: !!layer.image }),
      );
      parts_.push(
        field("Opacity", strength),
        choose,
        layer.image ? named("No picture", `Take the picture off ${layer.label}`, () =>
          edit({ kind: "layer", map: state.map.id, name: layer.name, set: { image: 0 } })) : null,
        layer.secret
          ? named("Show", `Show ${layer.label} to players`, () => show(true))
          : named("Hide", `Hide ${layer.label} from players`, () => show(false)),
        named("Remove", `Remove ${layer.label}`, () => edit({ kind: "layer", map: state.map.id, name: layer.name, remove: true })),
      );
    }
    return el("div", { className: "map-layer-row" }, ...parts_.filter(Boolean));
  });
  if (!session.gm) {
    return rows;
  }
  const text = (held, key, label) => {
    const box = el("input", {
      type: "text",
      value: held[key],
      ariaLabel: label,
      oninput: () => {
        held[key] = box.value;
      },
    });
    return box;
  };
  const senses = el(
    "select",
    {
      onchange: () => {
        drawing.layer.sense = senses.value;
      },
    },
    el("option", { value: "" }, "Every known cell"),
    ...(session.overlay?.senses_known ?? []).map((s) => el("option", { value: s.name }, s.label)),
  );
  senses.value = drawing.layer.sense;
  const above = el("input", {
    type: "checkbox",
    checked: drawing.layer.above,
    onchange: () => {
      drawing.layer.above = above.checked;
    },
  });
  const addLayer = () => {
    const name = drawing.layer.name.trim();
    if (!name) {
      state.parts.status.textContent = "Give the layer a name first.";
      return null;
    }
    const add = { label: name, visible: false, above: drawing.layer.above };
    if (drawing.layer.sense) {
      add.sense = drawing.layer.sense;
    }
    drawing.layer.name = "";
    return edit({ kind: "layer", map: state.map.id, name: name.toLowerCase().replace(/[^a-z0-9]+/g, "_"), add });
  };
  if (!layers.some((l) => l.name === drawing.mark.layer)) {
    drawing.mark.layer = layers.at(-1)?.name ?? "";
  }
  const onto = el(
    "select",
    {
      onchange: () => {
        drawing.mark.layer = onto.value;
      },
    },
    ...layers.map((l) => el("option", { value: l.name }, l.label)),
  );
  onto.value = drawing.mark.layer;
  const icon = el(
    "select",
    {
      onchange: () => {
        drawing.mark.icon = icon.value;
      },
    },
    ...Object.keys(MARK_GLYPHS).map((name) => el("option", { value: name }, name)),
  );
  icon.value = drawing.mark.icon;
  // The button says Remove, with the mark's sentence beside it; the whole
  // is its name.
  const removals = layers.flatMap((layer) => (layer.marks ?? []).map((mark) =>
    el(
      "span",
      { className: "map-mark-removal" },
      named("Remove", `Remove the mark ${mark.text}`, () =>
        edit({ kind: "mark", map: state.map.id, layer: layer.name, remove: mark.id })),
      ` ${mark.text}`,
    )
  ));
  return [
    ...rows,
    el(
      "div",
      { className: "map-layer-row" },
      field("New layer", text(drawing.layer, "name", "New layer")),
      field("Shows in", senses),
      field("Over tokens", above),
      button("Add layer", addLayer),
    ),
    el(
      "div",
      { className: "map-layer-row" },
      field("Mark on", onto),
      field("Mark text", text(drawing.mark, "text", "Mark text")),
      field("Icon", icon),
      ...removals,
    ),
  ];
}

/** Adds a mark where the GM clicked. */
export function markAt(point) {
  const at = pointIn(point);
  const text = drawing.mark.text.trim();
  if (!at || !text || !drawing.mark.layer) {
    state.parts.status.textContent = "Choose a layer and give the mark some text, then click the map.";
    return null;
  }
  const cell = state.map.grid.kind === "measured" ? snapped(at) : at;
  const add = { at: cell, text, icon: drawing.mark.icon };
  return edit({ kind: "mark", map: state.map.id, layer: drawing.mark.layer, add });
}
