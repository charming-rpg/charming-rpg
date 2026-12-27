// Undo: the opposite of the GM's own edits, so that nothing leaves the Timeline.
import { session } from "./app.js";
import { edit } from "./mapmoving.js";
import { groundsAt } from "./mappaint.js";
import { same } from "./mapruler.js";
import { state, undos } from "./mapstate.js";

// Undo: the opposite edit, so that nothing leaves the Timeline.

function holdingOf(id) {
  const token = state.map.tokens.find((t) => t.id === id);
  if (token) {
    return { kind: "place", entity: id, at: token.at };
  }
  const barrier = state.map.barriers.find((b) => b.id === id);
  if (barrier) {
    const start = barrier.points?.[0] ?? barrier.edges?.[0]?.slice(0, 2).map(String);
    return { kind: "place", entity: id, at: start };
  }
  const waiting = state.map.tray.find((i) => i.id === id);
  if (waiting?.place === "map") {
    return { kind: "unplace", entity: id };
  }
  return waiting?.place === "off_map" ? { kind: "move", entity: id, to: "off_map" } : null;
}

/** What was added next: the one with a number not there now. */
const newestOf = (list, key = "id") => {
  const had = new Set(list.map((item) => item[key]));
  return (now) => now.find((item) => !had.has(item[key]))?.[key];
};

/** The edit which puts this right, or a function giving it once the map has
 * come back, as a new thing's number is the server's. `null` if nothing
 * does. An area is put back as it is on `map`, the map drawn unless a newer
 * one is given. */
export function opposite(body, map = state.map) {
  switch (body.kind) {
    case "place":
    case "unplace":
      return holdingOf(body.entity);
    case "move":
      return body.to === "off_map" ? holdingOf(body.entity) : null;
    case "batch": {
      const back = body.edits.map((b) => opposite(b, map)).reverse();
      return back.every((b) => b && typeof b !== "function") ? { kind: "batch", edits: back } : null;
    }
    case "barrier": {
      // Undone, the door goes back as it was, or goes, and the walls it
      // cut are as they were
      const was = body.entity != null ? state.map.barriers.find((b) => b.id === body.entity) : null;
      const before = state.map.walls.map((w) => ({ ...w }));
      const madeNow = body.new ? newestOf(state.map.barriers) : null;
      return () => {
        const had = new Set(before.map((w) => w.id));
        const has = new Set(state.map.walls.map((w) => w.id));
        const back = [];
        if (madeNow) {
          const made = madeNow(state.map.barriers);
          if (made != null) {
            back.push({ kind: "remove", entity: made });
          }
        } else if (was) {
          back.push({ kind: "barrier", entity: was.id, ...(was.edges ? { edges: was.edges } : { points: was.points }) });
        } else if (body.entity != null) {
          back.push({ kind: "unplace", entity: body.entity });
        }
        for (const w of state.map.walls.filter((w) => !had.has(w.id))) {
          back.push({ kind: "wall", map: state.map.id, remove: w.id });
        }
        for (const w of before.filter((w) => !has.has(w.id))) {
          const { points, edges, stops, look } = w;
          back.push({ kind: "wall", map: state.map.id, add: edges?.length ? { edges, stops, look } : { points, stops, look } });
        }
        return { kind: "batch", edits: back };
      };
    }
    case "site": {
      // Undone, the site is as it was, or goes, or comes back
      const was = (state.map.sites ?? []).find((s) => s.name === body.site);
      if (body.add) {
        return { kind: "site", map: body.map, site: body.site, remove: true };
      }
      if (!was) {
        return null;
      }
      const { at, to, icon, label, note, found, visible } = was;
      const whole = { at, to, icon, label, found, visible, ...(note ? { note } : {}) };
      return body.remove
        ? { kind: "site", map: body.map, site: body.site, add: whole }
        : { kind: "site", map: body.map, site: body.site, set: whole };
    }
    case "wall": {
      if (body.remove !== undefined) {
        const { points, edges, stops, look } = state.map.walls.find((w) => w.id === body.remove) ?? {};
        return stops ? { kind: "wall", map: state.map.id, add: edges?.length ? { edges, stops, look } : { points, stops, look } } : null;
      }
      const next = newestOf(state.map.walls);
      return () => ({ kind: "wall", map: state.map.id, remove: next(state.map.walls) });
    }
    case "paint": {
      const had = state.map.terrain.find((t) => t.name === body.terrain)?.cells ?? [];
      const has = (c) => had.some((d) => same(c, d));
      const cells = body.cells.filter((c) => has(c) !== body.on);
      return cells.length ? { ...body, cells, on: !body.on } : null;
    }
    case "ground": {
      // A cell has one ground, so painting one took any other off
      const had = groundsAt(body.cells);
      if (!body.on) {
        const cells = had.get(body.ground) ?? [];
        return cells.length ? { ...body, cells, on: true } : null;
      }
      const bare = body.cells.filter((c) => ![...had.values()].some((on) => on.some((d) => same(c, d))));
      const back = [...had].filter(([name]) => name !== body.ground)
        .map(([ground, cells]) => ({ kind: "ground", map: state.map.id, ground, cells, on: true }));
      if (bare.length) {
        back.unshift({ kind: "ground", map: state.map.id, ground: body.ground, cells: bare, on: false });
      }
      return back.length === 0 ? null : back.length === 1 ? back[0] : { kind: "batch", edits: back };
    }
    case "region": {
      const was = map.regions.find((r) => r.name === body.name);
      return was
        ? { kind: "region", map: map.id, name: was.name, label: was.label, visible: was.visible, cells: was.cells ?? [] }
        : { kind: "region", map: map.id, name: body.name, remove: true };
    }
    case "fog":
      return body.cells ? { ...body, revealed: !body.revealed } : null;
    case "mark": {
      if (body.remove !== undefined) {
        const was = state.map.layers.find((l) => l.name === body.layer)?.marks.find((m) => m.id === body.remove);
        return was ? { kind: "mark", map: state.map.id, layer: body.layer, add: { at: was.at, text: was.text, icon: was.icon } } : null;
      }
      const marksNow = () => state.map.layers.find((l) => l.name === body.layer)?.marks ?? [];
      const next = newestOf(marksNow());
      return () => ({ kind: "mark", map: state.map.id, layer: body.layer, remove: next(marksNow()) });
    }
    case "layer":
      if (body.set?.visible !== undefined) {
        return { kind: "layer", map: state.map.id, name: body.name, set: { visible: !body.set.visible } };
      }
      return body.add ? { kind: "layer", map: state.map.id, name: body.name, remove: true } : null;
    case "trigger": {
      if (body.add) {
        const next = newestOf(session.triggers ?? []);
        return () => ({ kind: "trigger", map: state.map.id, id: next(session.triggers ?? []), remove: true });
      }
      const was = (session.triggers ?? []).find((t) => t.id === body.id);
      if (!was || !body.set) {
        return null;
      }
      const set = Object.fromEntries(Object.keys(body.set).map((key) =>
        [key, key === "remind" ? was.note : key === "who" ? was.chosen?.who : key === "does" ? was.chosen?.does ?? { kind: "nothing" } : was[key]]));
      return { kind: "trigger", map: state.map.id, id: body.id, set };
    }
    case "free_move": {
      const asIs = session.summary.free_move;
      return { kind: "free_move", on: asIs.set_by === "gm" ? asIs.on : null };
    }
    default:
      return null;
  }
}

export async function undo() {
  await state.editing;
  const last = undos.pop();
  if (!last) {
    state.parts.status.textContent = "Nothing to undo.";
    return null;
  }
  const body = typeof last === "function" ? last() : last;
  state.parts.status.textContent = "Undone.";
  return edit(body, true);
}
