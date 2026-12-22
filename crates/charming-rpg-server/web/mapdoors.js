// Doors, drawn, dragged and turned with the Doors tool (see Doors are entities in docs/engine/maps.md).
import { button, el, joinEntities, session } from "./app.js";
import { Picker } from "./picker.js";
import { stretches } from "./mapdraw.js";
import { fromServer, svg } from "./mapgeometry.js";
import { requestAll } from "./world.js";
import { pointIn } from "./mapinput.js";
import { edit } from "./mapmoving.js";
import { same } from "./mapruler.js";
import { drawing, state } from "./mapstate.js";
import { drawOptions } from "./maptoolbar.js";
import { possessive } from "./words.js";

// Doors (see Doors are entities in docs/engine/maps.md).

// The kinds of thing the game can make along a line, from the world's
// catalogue, fetched once, as the Doors tool is first shown.
const doorKinds = { list: null, asked: false, types: {}, entities: [], read: 0 };

/** The world's things, read again when the Doors tool is shown (not more
 * than every few seconds), for an ask which holds entities, such as a
 * door's keys, to choose from. */
function loadDoorEntities() {
  if (Date.now() - doorKinds.read < 5000) {
    return;
  }
  doorKinds.read = Date.now();
  requestAll("/entities", joinEntities)
    .then((all) => {
      const now = (all?.entities ?? []).map((e) => ({ id: e.id, name: e.name, entity_type: e.entity_type, whereabouts: e.whereabouts }));
      if (JSON.stringify(now) !== JSON.stringify(doorKinds.entities)) {
        doorKinds.entities = now;
        if (state.tool === "doors" && doorKinds.list?.some((k) => k.asks?.some((a) => a.of))) {
          drawOptions();
        }
      }
    })
    .catch(() => {});
}

function loadDoorKinds() {
  if (doorKinds.asked) {
    return;
  }
  doorKinds.asked = true;
  fromServer("/catalogue")
    .then((known) => {
      doorKinds.types = known?.types ?? {};
      doorKinds.list = known?.barriers ?? [];
    })
    .catch(() => {
      doorKinds.list = [];
    })
    .finally(() => {
      if (state.tool === "doors") {
        drawOptions();
      }
    });
}

/** What a choice of the Doors tool's names: a new one of a kind, by its
 * type or definition, or one waiting in the tray. */
const kindValue = (k) => (k.definition ? `new:definition:${k.definition}` : `new:type:${k.type}`);

/** The Doors tool: what to put, a new one of the game's kinds by its label
 * or one waiting in the tray, its name, and what is placed. */
export function doorOptions(field) {
  loadDoorKinds();
  loadDoorEntities();
  const kinds = doorKinds.list ?? [];
  const waiting = (state.map?.tray ?? []).filter((i) => i.barrier);
  const values = [...kinds.map(kindValue), ...waiting.map((i) => `tray:${i.id}`)];
  // One taken up is chosen once the tray has it
  if (values.includes(drawing.doorNext)) {
    drawing.door = drawing.doorNext;
    drawing.doorNext = "";
  }
  if (!values.includes(drawing.door)) {
    drawing.door = values[0] ?? "";
  }
  const labelOf = (value) => kinds.find((k) => kindValue(k) === value)?.label ?? "";
  const name = el("input", {
    value: drawing.doorName,
    placeholder: labelOf(drawing.door),
    oninput: () => {
      drawing.doorName = name.value;
    },
  });
  name.ariaLabel = "Its name";
  // A door waiting in the tray has its name already
  const naming = field("Its name", name);
  const which = el(
    "select",
    {
      onchange: () => {
        drawing.door = which.value;
        name.placeholder = labelOf(which.value);
        naming.hidden = which.value.startsWith("tray:");
        asking.replaceChildren(...doorAsks(kinds.find((k) => kindValue(k) === which.value), field));
      },
    },
    ...(kinds.length ? [el("optgroup", { label: "New" }, ...kinds.map((k) => el("option", { value: kindValue(k) }, k.label)))] : []),
    ...(waiting.length ? [el("optgroup", { label: "Waiting in the tray" }, ...waiting.map((i) => el("option", { value: `tray:${i.id}` }, i.name)))] : []),
  );
  which.ariaLabel = "Door to put";
  which.value = drawing.door;
  naming.hidden = drawing.door.startsWith("tray:");
  const asking = el("div", { className: "map-door-asks" }, ...doorAsks(kinds.find((k) => kindValue(k) === drawing.door), field));
  // One taken up is the one to put next
  const placed = (state.map?.barriers ?? []).map((b) => button(`Take up ${b.name}`, () => {
    drawing.doorNext = `tray:${b.id}`;
    return edit({ kind: "unplace", entity: b.id });
  }));
  if (!values.length) {
    const none = doorKinds.list === null ? "Finding what the game can put along a wall..." : "The game has nothing to put along a wall, and no door is waiting in the tray.";
    return [el("p", { className: "map-empty" }, none), ...placed];
  }
  return [field("Door to put", which), naming, asking, ...placed];
}

/** What the game asks of a new one of a kind, beside its name, each by
 * its label, starting at what it is if not changed: true or false, a
 * number, text or one of a list (see `barriers` in the catalogue, in
 * docs/API.md). What is chosen is kept for the kind, so a second door is
 * made as the first was. */
function doorAsks(kind, field) {
  if (!kind?.asks?.length) {
    return [];
  }
  const kept = (drawing.doorValues[kindValue(kind)] ??= {});
  // The ticks first, each with its own label, then what is chosen or typed
  const ordered = [...kind.asks].sort((a, b) => Number(b.kind === "bool") - Number(a.kind === "bool"));
  return ordered.map((ask) => {
    const now = ask.name in kept ? kept[ask.name] : ask.default;
    const keep = (value) => {
      kept[ask.name] = value;
    };
    let control;
    if (ask.kind === "entity" || ask.kind === "entities") {
      // From the world's things of the type it holds
      const items = doorKinds.entities
        .filter((e) => (doorKinds.types[e.entity_type] ?? [e.entity_type]).includes(ask.of))
        .map((e) => ({ id: String(e.id), label: e.name, hint: e.whereabouts }));
      const chosen = [].concat(now ?? []).map(String);
      const picked = Picker.picker({
        label: ask.label,
        items,
        compact: ask.kind === "entity",
        choose: ask.kind === "entity" ? "one" : { min: 0, max: Infinity },
        chosen,
        searchFrom: 6,
        empty: `Nothing of the world is a ${ask.of} yet.`,
        onPick: (item) => keep(item.id),
        onChange: (ids) => keep(ids),
      });
      return el("div", { className: "map-option" }, el("span", {}, ask.label), picked.node);
    }
    if (ask.kind === "bool") {
      // The box before its own words, as the page's other ticks are, so one
      // is never read as the next one's
      control = el("input", { type: "checkbox", checked: now === true, onchange: () => keep(control.checked) });
      control.ariaLabel = ask.label;
      return el("label", { className: "map-option" }, control, ask.label);
    } else if (ask.kind === "enum") {
      control = el("select", { onchange: () => keep(control.value) }, ...(ask.values ?? []).map((v) => el("option", { value: v }, v)));
      control.value = now ?? "";
    } else {
      const number = ask.kind === "number";
      control = el("input", {
        value: now ?? "",
        inputMode: number ? "numeric" : "text",
        ...(number ? { pattern: "-?[0-9]+(\\.[0-9]+)?" } : {}),
        oninput: () => keep(control.value),
      });
    }
    control.ariaLabel = ask.label;
    return field(ask.label, control);
  });
}

/** The values a new one of a kind is made with: each asked which is not
 * what it would be if not changed, in the API's form. */
function doorValues(kind) {
  const kept = drawing.doorValues[kindValue(kind)] ?? {};
  const values = {};
  for (const ask of kind?.asks ?? []) {
    if (!(ask.name in kept) || kept[ask.name] === ask.default) {
      continue;
    }
    const value = kept[ask.name];
    if (ask.kind === "bool") {
      values[ask.name] = { kind: "bool", value: value === true };
    } else if (ask.kind === "entity") {
      if (value) {
        values[ask.name] = { kind: "entity", value: Number(value) };
      }
    } else if (ask.kind === "entities") {
      if (value?.length) {
        values[ask.name] = { kind: "list", value: value.map((id) => ({ kind: "entity", value: Number(id) })) };
      }
    } else if (ask.kind === "number") {
      if (String(value).trim() === "") {
        continue;
      }
      values[ask.name] = { kind: "number", value: String(value).trim() };
    } else {
      values[ask.name] = { kind: "string", value: String(value) };
    }
  }
  return values;
}

/** The line a door put at a point runs along: the side of the cell
 * nearest it, as the Walls tool finds an edge. */
export function lineAt(point) {
  if (state.map.grid.kind === "hex") {
    const edge = state.shape.edgeNear(point.x, point.y);
    return edge ? { edges: [edge] } : null;
  }
  const side = state.shape.sideNear?.(point.x, point.y);
  return side ? { points: side } : null;
}

/** A click with the Doors tool puts the door chosen on the side of the
 * cell nearest it, taking any wall there out from under it. */
export function doorAt(point) {
  const line = lineAt(point);
  if (!line || !drawing.door) {
    return null;
  }
  const [from, how, which] = drawing.door.split(":");
  if (from === "tray") {
    return edit({ kind: "barrier", entity: Number(how), map: state.map.id, ...line, clear_walls: true });
  }
  const kind = (doorKinds.list ?? []).find((k) => kindValue(k) === drawing.door);
  const name = drawing.doorName.trim() || kind?.label || which;
  const made = how === "definition" ? { definition: which } : { entity_type: which };
  const values = doorValues(kind);
  return edit({ kind: "barrier", new: { name, ...made, ...(Object.keys(values).length ? { values } : {}) }, map: state.map.id, ...line, clear_walls: true });
}

/** Moves a door by how far its circle was dragged, keeping its shape:
 * with the Doors tool, taking any wall there out from under it. */
export function doorDropped(done, point) {
  const { token: barrier, from } = done;
  const [a, b] = [pointIn(from), pointIn(point)];
  const start = barrier.points?.[0] ?? barrier.edges?.[0]?.slice(0, 2).map(String);
  doorsHome(barrier);
  if (!a || !b || !start) {
    return null;
  }
  if (state.tool === "doors") {
    const moved = barrier.edges
      ? { edges: barrier.edges.map(([q, r, side]) => [q + Number(b[0]) - Number(a[0]), r + Number(b[1]) - Number(a[1]), side]) }
      : { points: barrier.points.map((p) => p.map((n, i) => sum(n, gap(a[i], b[i])))) };
    return edit({ kind: "barrier", entity: barrier.id, ...moved, clear_walls: true });
  }
  const at = start.map((n, i) => sum(n, gap(a[i], b[i])));
  return edit({ kind: "place", entity: barrier.id, at });
}

/** The two ends of a door, each where its line ends on the drawing: on a
 * hex map, the corner of its first or last edge which no other edge of it
 * has. */
function doorEnds(barrier) {
  const near = (p, q) => Math.hypot(p.x - q.x, p.y - q.y) < 1;
  if (barrier.edges) {
    const sides = barrier.edges.map((e) => state.shape.edge(e));
    const free = (i, other) => {
      const [p, q] = sides[i];
      if (other === undefined) {
        return i === 0 ? p : q;
      }
      return sides[other].some((c) => near(c, p)) ? q : p;
    };
    const last = sides.length - 1;
    // One edge has the two corners of it
    if (last === 0) {
      return [sides[0][0], sides[0][1]];
    }
    return [free(0, last > 0 ? 1 : undefined), free(last, last > 0 ? last - 1 : undefined)];
  }
  const corners = barrier.points.map(state.shape.corner);
  return [corners[0], corners[corners.length - 1]];
}

/** A handle at each end of a door, dragged with the Doors tool to turn
 * or lengthen it. */
export function doorEndParts(barrier) {
  if (state.tool !== "doors" || !session.gm) {
    return [];
  }
  return doorEnds(barrier).map((at, end) =>
    svg(
      "rect",
      {
        class: "barrier-end",
        x: at.x - 6,
        y: at.y - 6,
        width: 12,
        height: 12,
        tabindex: -1,
        "aria-label": `${possessive(barrier.name)} ${end === 0 ? "first" : "last"} end`,
        "data-id": barrier.id,
        "data-end": end,
        "data-of": barrier.id,
      },
      svg("title", {}, `Drag to turn or lengthen ${barrier.name}`),
    )
  );
}

/** Where a door runs with one end dragged to a point: on a square or
 * measured map, the end goes to the corner nearest it, straight across
 * or down from the corner beside it, so a door turns about its other
 * end and lengthens along the wall; on a hex map, an edge which meets
 * the end is added there, or the edge at that end is taken off as the
 * one beside it is dragged onto; a door of one edge turns, an edge which
 * meets its other end, the one it turns about, taking its place. Nothing,
 * if it would not change. */
function stretched(barrier, end, point) {
  if (barrier.edges) {
    const edge = state.shape.edgeNear(point.x, point.y);
    if (!edge) {
      return null;
    }
    const here = doorEnds(barrier)[end];
    const at = (s) => s.some((c) => Math.hypot(c.x - here.x, c.y - here.y) < 1);
    const sameEdge = (a, b) => {
      const [p, q] = [state.shape.edge(a), state.shape.edge(b)];
      const near = (u, v) => Math.hypot(u.x - v.x, u.y - v.y) < 1;
      return (near(p[0], q[0]) && near(p[1], q[1])) || (near(p[0], q[1]) && near(p[1], q[0]));
    };
    const edges = [...barrier.edges];
    if (edges.length === 1 && !sameEdge(edge, edges[0])) {
      const pivot = doorEnds(barrier)[1 - end];
      const meets = state.shape.edge(edge).some((c) => Math.hypot(c.x - pivot.x, c.y - pivot.y) < 1);
      if (meets && !at(state.shape.edge(edge))) {
        return [edge];
      }
    }
    const inner = end === 0 ? 1 : edges.length - 2;
    if (edges.length > 1 && sameEdge(edge, edges[inner])) {
      return end === 0 ? edges.slice(1) : edges.slice(0, -1);
    }
    if (edges.some((e) => sameEdge(e, edge)) || !at(state.shape.edge(edge))) {
      return null;
    }
    return end === 0 ? [edge, ...edges] : [...edges, edge];
  }
  const points = barrier.points.map((p) => [...p]);
  const beside = points.length > 1 ? points[end === 0 ? 1 : points.length - 2] : points[0];
  const corner = state.shape.cornerNear(point.x, point.y);
  const across = Math.abs(Number(corner[0]) - Number(beside[0])) >= Math.abs(Number(corner[1]) - Number(beside[1]));
  const to = across ? [corner[0], beside[1]] : [beside[0], corner[1]];
  if (same(to, beside) || same(to, points[end === 0 ? 0 : points.length - 1])) {
    return null;
  }
  points[end === 0 ? 0 : points.length - 1] = to;
  return points;
}

/** Shows where a door would run with its end dragged here. */
export function showStretch(press_, point) {
  const line = stretched(press_.token, press_.end, point);
  if (!line) {
    state.parts.tools.replaceChildren();
    return;
  }
  const drawn = stretches(press_.token.edges ? { edges: line } : { points: line });
  state.parts.tools.replaceChildren(...drawn.map(([a, b]) => svg("line", { x1: a.x, y1: a.y, x2: b.x, y2: b.y, class: "barrier map-run" })));
}

/** A door's end let go: it runs along its new line, taking any wall there
 * out from under it. */
export function doorStretched(done, point) {
  state.parts.tools.replaceChildren();
  const line = stretched(done.token, done.end, point);
  if (!line) {
    return null;
  }
  const along = done.token.edges ? { edges: line } : { points: line };
  return edit({ kind: "barrier", entity: done.token.id, ...along, clear_walls: true });
}

/** A decimal as whole thousandths, read from its digits, so no float is
 * added up: a position is stored as the server counts it (see Random
 * numbers in docs/engine/randomness.md). More than three decimals are rounded half away
 * from zero. */
const thousandths = (text) => {
  const read = /^([+-]?)(\d*)(?:\.(\d*))?$/.exec(String(text).trim());
  if (!read || (!read[2] && !read[3])) {
    return 0;
  }
  const [, sign, whole, fraction = ""] = read;
  const [kept, next = "0"] = [fraction.slice(0, 3).padEnd(3, "0"), fraction[3]];
  const size = Number(whole || "0") * 1000 + Number(kept) + (next >= "5" ? 1 : 0);
  return sign === "-" ? -size : size;
};

/** Whole thousandths as a decimal, with no trailing zeros. */
const decimal = (n) => {
  const [whole, fraction] = [Math.floor(Math.abs(n) / 1000), String(Math.abs(n) % 1000).padStart(3, "0")];
  return `${n < 0 ? "-" : ""}${whole}${fraction === "000" ? "" : `.${fraction.replace(/0+$/, "")}`}`;
};

/** `n`, a decimal, moved by `by`, in whole thousandths. */
export const sum = (n, by) => decimal(thousandths(n) + by);

/** How far it is from `from` to `to`, two decimals, in whole thousandths. */
export const gap = (from, to) => thousandths(to) - thousandths(from);

export function doorParts(id) {
  return state.parts.barriers.querySelectorAll(`[data-of="${id}"], .barrier-knob[data-id="${id}"]`);
}

export function doorsHome(barrier) {
  for (const node of doorParts(barrier.id)) {
    node.style.translate = "";
  }
}
