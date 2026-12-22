// Choosing several tokens, and moving them together.
import { button, dialog, el, session } from "./app.js";
import { show } from "./dialogs.js";
import { tableChanged } from "./listen.js";
import { info } from "./world.js";
import { render } from "./play.js";
import { showAsks } from "./mapaim.js";
import { gap, sum } from "./mapdoors.js";
import { marks, placeToken } from "./mapdraw.js";
import { middle, svg } from "./mapgeometry.js";
import { edit } from "./mapmoving.js";
import { many, state, tokens } from "./mapstate.js";
import { drawOptions } from "./maptoolbar.js";

// Choosing several, and moving them together.

function setPicked(ids) {
  many.clear();
  ids.forEach((id) => many.add(id));
  if (ids.length < 2) {
    state.dragAlone = false;
  }
  if (session?.selected) {
    tableChanged();
    render();
  }
  marks();
  showAsks();
  if (state.tool === "many") {
    drawOptions();
  }
}

/** Chooses no one, as the world list's Clear does. */
export function clearPicked() {
  setPicked([]);
}

/** Takes some out of what is chosen, as a command which used them is done. */
export function unpick(ids) {
  if (ids.some((id) => many.has(id))) {
    setPicked([...many].filter((id) => !ids.includes(id)));
  }
}

export function togglePicked(token) {
  if (many.has(token.id)) {
    many.delete(token.id);
  } else {
    many.add(token.id);
  }
  setPicked([...many]);
}

/** What is chosen which stands on this map. */
export function pickedHere() {
  return state.map?.tokens.filter((t) => many.has(t.id)) ?? [];
}

export function manyOptions() {
  const chosen = pickedHere();
  if (chosen.length === 0) {
    return [];
  }
  return [
    el("span", {}, `Chosen: ${chosen.map((t) => t.name).join(", ")}`),
    button("Clear", () => setPicked([])),
  ];
}

export function boxTo(done, point) {
  const { from } = done;
  state.parts.tools.replaceChildren(svg("rect", {
    class: "map-box",
    x: Math.min(from.x, point.x),
    y: Math.min(from.y, point.y),
    width: Math.abs(from.x - point.x),
    height: Math.abs(from.y - point.y),
  }));
}

export function boxDone(done, point, adding) {
  state.parts.tools.replaceChildren();
  const inside = (p) => p.x >= Math.min(done.from.x, point.x) && p.x <= Math.max(done.from.x, point.x)
    && p.y >= Math.min(done.from.y, point.y) && p.y <= Math.max(done.from.y, point.y);
  const found = state.map.tokens.filter((t) => inside(middle(t))).map((t) => t.id);
  setPicked(adding ? [...many, ...found] : found);
}

/** The others of a group, following one by how far it has gone. */
export function groupFollows(group, leader, point) {
  const start = middle(leader);
  for (const token of group) {
    const node = tokens.get(token.id)?.node;
    if (node && token.id !== leader.id) {
      const { x, y } = middle(token);
      placeToken(node, x + point.x - start.x, y + point.y - start.y);
    }
  }
}

/** All of them, by what the leader moved, in one edit. */
export function groupDropped(group, leader, goal) {
  const by = [0, 1].map((i) => gap(leader.at[i], goal[i]));
  const edits = group.map((t) => ({ kind: "place", entity: t.id, at: t.at.map((n, i) => sum(n, by[i])) }));
  return edit({ kind: "batch", edits });
}

export function moveToMap() {
  const others = (session.allMaps ?? []).filter((m) => m.id !== state.map.id);
  const picker = el("select", { ariaLabel: "To which map" }, ...others.map((m) => el("option", { value: String(m.id) }, m.name)));
  const go = async () => {
    const moved = pickedHere();
    const edits = moved.map((t) => ({ kind: "move", entity: t.id, to: Number(picker.value) }));
    const where = others.find((m) => String(m.id) === picker.value)?.name ?? "that map";
    dialog.close();
    setPicked([]);
    const outcome = await edit({ kind: "batch", edits });
    // They are on the map but on no cell: said where the GM is looking, as
    // only the tray's count said it (the table of 2026-12-20)
    if (outcome?.kind === "accepted") {
      info(`${moved.length === 1 ? moved[0].name : `${moved.length} creatures`} moved to ${where}, and wait in Not placed there: open it and drag ${moved.length === 1 ? "them" : "each"} onto the map.`);
      render();
    }
  };
  show(
    "Move to map",
    others.length ? el("label", { className: "map-option" }, "To", picker) : el("p", {}, "There is no other map in this world."),
    others.length ? el("p", { className: "hint" }, "They are put in Not placed on that map, not on a cell: drag each onto it there.") : null,
    el("div", { className: "buttons" }, others.length ? button("Move them", go) : null, button("Cancel", () => dialog.close())),
  );
}
