// Drawings, table talk off the Timeline (see Drawings and pings in docs/engine/maps.md).
import { button, el, session } from "./app.js";
import { fromServer, svg } from "./mapgeometry.js";
import { pointIn } from "./mapinput.js";
import { finish } from "./mapmoving.js";
import { same } from "./mapruler.js";
import { drawing, state } from "./mapstate.js";
import { drawOptions } from "./maptoolbar.js";

// Drawings (see Drawings and pings in docs/engine/maps.md): table talk, off the
// Timeline, which an author or the GM can take away.

/** Draw's choices, and what this viewer can rub out. */
export function drawOptionsList(field) {
  const pen = drawing.pen;
  const kind = el(
    "select",
    {
      onchange: () => {
        pen.kind = kind.value;
        drawOptions();
      },
    },
    ...[["line", "Line"], ["arrow", "Arrow"], ["box", "Box"], ["circle", "Circle"], ["text", "Text"]]
      .map(([value, label]) => el("option", { value }, label)),
  );
  kind.value = pen.kind;
  const colour = el("input", {
    type: "color",
    value: pen.color,
    oninput: () => {
      pen.color = colour.value;
    },
  });
  const words = el("input", {
    type: "text",
    value: pen.text,
    ariaLabel: "Text to draw",
    oninput: () => {
      pen.text = words.value;
    },
  });
  const secret = el("input", {
    type: "checkbox",
    checked: pen.secret,
    onchange: () => {
      pen.secret = secret.checked;
    },
  });
  const mine = (state.map?.drawings ?? []).filter((d) => session.gm || d.author === yourId());
  const rubOut = (d) => button(`Remove ${d.text ?? d.kind}`, () => finish(() => fromServer(`/maps/${state.map.id}/drawings/${d.id}`, { method: "DELETE" })));
  return [
    field("Draw", kind),
    field("Colour", colour),
    ...(pen.kind === "text" ? [field("Text", words)] : []),
    ...(session.gm ? [field("GM only", secret)] : []),
    ...mine.map(rubOut),
  ];
}

export function yourId() {
  return state.map?.tokens.find((t) => t.yours)?.id ?? null;
}

/** One drawing, in its own colour, on the drawing's own part of the map. */
function drawingParts(d, kind = "") {
  const spots = d.points.map(state.shape.centre);
  const [a, b] = [spots[0], spots[spots.length - 1]];
  const colour = d.color ?? "#b5482c";
  const common = { class: `map-drawing${d.secret ? " is-secret" : ""} ${kind}`, stroke: colour, "data-drawing": d.id ?? "" };
  switch (d.kind) {
    case "text":
      return [svg("text", { ...common, x: a.x, y: a.y, fill: colour, stroke: "none" }, d.text ?? "")];
    case "box":
      return [svg("rect", {
        ...common,
        x: Math.min(a.x, b.x),
        y: Math.min(a.y, b.y),
        width: Math.abs(a.x - b.x),
        height: Math.abs(a.y - b.y),
      })];
    case "circle":
      return [svg("circle", { ...common, cx: a.x, cy: a.y, r: Math.hypot(a.x - b.x, a.y - b.y) })];
    case "arrow": {
      const angle = Math.atan2(b.y - a.y, b.x - a.x);
      const barb = (turn) => `${b.x - 14 * Math.cos(angle + turn)},${b.y - 14 * Math.sin(angle + turn)}`;
      return [
        svg("polyline", { ...common, points: spots.map((p) => `${p.x},${p.y}`).join(" ") }),
        svg("polyline", { ...common, points: `${barb(0.5)} ${b.x},${b.y} ${barb(-0.5)}` }),
      ];
    }
    default:
      return [svg("polyline", { ...common, points: spots.map((p) => `${p.x},${p.y}`).join(" ") })];
  }
}

export function drawDrawings() {
  state.parts.drawings.replaceChildren(...(state.map.drawings ?? []).flatMap((d) => drawingParts(d)));
}

export function penDown(point) {
  const at = pointIn(point);
  if (!at) {
    return;
  }
  state.press.points = [at];
  penMoved(point);
}

export function penMoved(point) {
  const at = pointIn(point);
  const held = state.press?.points;
  if (!held || !at) {
    return;
  }
  state.press.points = [held[0], at];
  const { kind, color } = drawing.pen;
  if (kind !== "text") {
    state.parts.tools.replaceChildren(...drawingParts({ kind, color, points: state.press.points }, "is-held"));
  }
}

export async function penUp(done) {
  state.parts.tools.replaceChildren();
  const { kind, color, text, secret } = drawing.pen;
  const points = done.points;
  if (!points) {
    return null;
  }
  if (kind === "text" && !text.trim()) {
    state.parts.status.textContent = "Type the text first, then click the map.";
    return null;
  }
  if (kind !== "text" && same(points[0], points[1])) {
    return null;
  }
  const body = { kind, points: kind === "text" ? [points[0]] : points, color, secret: session.gm && secret };
  if (kind === "text") {
    body.text = text;
  }
  return finish(() => fromServer(`/maps/${state.map.id}/drawings`, { method: "POST", body }));
}
