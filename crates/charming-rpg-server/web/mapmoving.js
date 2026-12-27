// Taking a token somewhere: the path, the route shown, and the moves the rules or a free move make.
import { act } from "./actions.js";
import { dialog, el, session } from "./app.js";
import { closeThen, show } from "./dialogs.js";
import { h, hbutton } from "./vdom.js";
import { render } from "./play.js";
import { info, problem, request } from "./world.js";
import { draw, placeToken } from "./mapdraw.js";
import { yourId } from "./mapdrawings.js";
import { engine } from "./mapengine.js";
import { distanceWords, fromServer, middle, middleAt, offsetOf, sendable, svg } from "./mapgeometry.js";
import { whyNot } from "./mapinput.js";
import { gap, sum } from "./mapdoors.js";
import { groupDropped, groupFollows } from "./mappicked.js";
import { many, state, tokens, UNDO_LIMIT, undos, view } from "./mapstate.js";
import { sharedLabel } from "./statuses.js";
import { toolHint } from "./maptoolbar.js";
import { opposite } from "./mapundo.js";

// Taking a token somewhere. The token moves at once, and goes back if the
// server refuses (see Drawing the map in docs/page/maps.md).

/** The available `path` actions of the token being moved: the player's
 * own character's, or those of what their seat commands (see Zones in docs/dsl/maps.md). */
export function pathOptions(token) {
  const actions = session.play.panels.find((c) => c.kind === "actions")?.actions ?? [];
  const takes = (a) => !token || (a.actor ?? yourId()) === token.id;
  return actions.filter((a) => takes(a) && Object.values(a.wants ?? {}).some((w) => w.kind === "path"));
}

const wantedInput = (option) => Object.entries(option.wants).find(([, w]) => w.kind === "path")[0];

/** The module's answer about an action, if it can give one. The GM is not
 * told what stops a token, so always asks the server. */
export function worked(name, token, option, extra) {
  const plan = Object.values(option.wants)[0]?.plan;
  if (!plan || session.gm) {
    return null;
  }
  return engine.ask(name, { entity: token.id, action: option.action, plan, at: null, ...extra });
}

/** The inputs chosen before the map's, for the server to read: an area's
 * `shape` and `range`, and a point's `from`, `range` and `where`, may read
 * them (see Inputs from a client in docs/dsl/actions.md). */
export const earlier = (option) => (Object.keys(option.inputs ?? {}).length ? option.inputs : undefined);

export const asking = (token, option) =>
  `entity=${token.id}&action=${encodeURIComponent(option.action)}${
    earlier(option) ? `&inputs=${encodeURIComponent(JSON.stringify(sendable(option.inputs)))}` : ""
  }`;

export async function reachOf(token, option) {
  const reach = await (worked("reach", token, option)
    ?? fromServer(`/maps/${state.map.id}/reach?${asking(token, option)}`));
  // What its cost counts, time or a distance, for its words
  const counts = option?.wants?.[wantedInput(option)]?.counts;
  return reach && counts ? { ...reach, counts } : reach;
}

/** The route to a cell of a `reach`: its `route`, or else by `previous`. */
export function routeIn(reach, at) {
  const key = ([x, y]) => `${x},${y}`;
  const cells = new Map(reach.cells.map((c) => [key(c.at), c]));
  const last = cells.get(key(at));
  if (!last || !last.can_stop || last.previous == null) {
    return null;
  }
  if (last.route) {
    return { path: last.route, cost: last.cost, counts: reach.counts };
  }
  const path = [last.at];
  for (let cell = cells.get(key(last.previous)); cell && cell.previous != null; cell = cells.get(key(cell.previous))) {
    path.unshift(cell.at);
  }
  return { path, cost: last.cost, counts: reach.counts };
}

export function startDrag(token) {
  const options = session.gm ? [] : pathOptions(token).filter((o) => o.unavailable == null);
  state.press.options = options;
  // Several chosen on this map move together, unless the GM holds Alt or has
  // chosen to drag one alone (see Select many in docs/page/maps.md)
  const chosen = state.map.tokens.filter((t) => many.has(t.id));
  if (session.gm && many.has(token.id) && chosen.length > 1 && !state.dragAlone && !state.press.alone) {
    state.press.group = chosen;
  }
  state.press.reach = options[0] ? reachOf(token, options[0]).catch(() => null) : null;
  state.press.reach?.then((reach) => {
    if (state.press?.dragging && reach) {
      state.press.reached = reach;
      tint(reach);
      showRoute(state.press.goal);
    }
  });
  state.parts.stage.classList.add("is-dragging");
  tokens.get(token.id)?.node.classList.add("is-held");
}

export function dragTo(point) {
  const { token } = state.press;
  const node = tokens.get(token.id)?.node;
  if (!node) {
    return;
  }
  placeToken(node, point.x, point.y);
  if (state.press.group) {
    groupFollows(state.press.group, token, point);
  }
  const off = offsetOf(token);
  state.press.goal = state.shape.at(point.x - off.x, point.y - off.y);
  showRoute(state.press.goal);
}

export function clearTools() {
  state.parts.reach.replaceChildren();
  state.parts.tools.replaceChildren();
}

/** Lights where it can go. */
export function tint(reach) {
  const shades = reach.cells.filter((c) => c.previous != null).map((cell) =>
    svg("polygon", {
      class: cell.can_stop ? "map-reach" : "map-reach map-pass",
      points: state.shape.outline(cell.at).map((p) => p.join(",")).join(" "),
    })
  );
  const measured = [];
  if (reach.step && reach.limit) {
    const { x, y } = state.shape.centre(reach.start);
    measured.push(svg("circle", { class: "map-reach", cx: x, cy: y, r: Number(reach.limit) * state.shape.pace }));
  }
  state.parts.reach.replaceChildren(...shades, ...measured);
  state.parts.tools.replaceChildren(svg("g", { class: "map-route" }));
}

/** The route to a cell, and what it costs. */
export function showRoute(goal) {
  const line = state.parts.tools.querySelector(".map-route");
  if (!line) {
    return;
  }
  line.replaceChildren();
  const reach = state.press?.reached ?? state.stepping?.reached ?? state.aiming?.reach;
  if (!goal || !reach) {
    return;
  }
  const start = state.shape.centre(reach.start);
  const route = reach.step ? { path: [goal], cost: null } : routeIn(reach, goal);
  if (!route) {
    // Where it cannot go, said, rather than the hover drawing nothing: on the
    // token's own cell there is nothing to say (see Actions on the map in PAGE.md)
    const [sx, sy] = reach.start;
    if (reach.cells.length > 0 && (goal[0] !== sx || goal[1] !== sy)) {
      const passing = reach.cells.some((c) => c.at[0] === goal[0] && c.at[1] === goal[1] && c.previous != null && !c.can_stop);
      line.append(routeLabel(state.shape.centre(goal), passing ? "Cannot stop there" : "Out of reach"));
    }
    return;
  }
  const spots = [start, ...route.path.map(state.shape.centre)];
  const end = spots[spots.length - 1];
  line.append(svg("polyline", { points: spots.map((p) => `${p.x},${p.y}`).join(" ") }));
  if (route.cost != null) {
    line.append(routeLabel(end, costWords(route)));
  }
}

/** A label stays the same size on the screen, however far out the map is. */
export function routeLabel(at, text) {
  const wide = text.length * 7.5 + 12;
  const k = 1 / view.k;
  return svg(
    "g",
    { transform: `translate(${at.x} ${at.y - 24 * k}) scale(${k})` },
    svg("rect", { x: -wide / 2, y: -10, width: wide, height: 20, rx: 4 }),
    svg("text", { "text-anchor": "middle", y: 5 }, text),
  );
}

function dropClean(token) {
  state.parts.stage.classList.remove("is-dragging");
  tokens.get(token.id)?.node.classList.remove("is-held");
  clearTools();
}

export function goBack(token) {
  dropClean(token);
  for (const held of [token, ...(state.press?.group ?? [])]) {
    const node = tokens.get(held.id)?.node;
    if (node) {
      const { x, y } = middle(held);
      placeToken(node, x, y);
    }
  }
}

export function cancelDrag() {
  const { token, moves } = state.press ?? {};
  if (moves) {
    goBack(token);
  }
  state.press = null;
  later();
}

export function trayZone(event) {
  const under = document.elementFromPoint(event.clientX, event.clientY);
  return under?.closest?.(".map-zone")?.dataset.zone ?? null;
}

/** Puts a token where it was dropped, and asks for that. */
export function finishDrag(done, event) {
  const { token } = done;
  const zone = session.gm ? trayZone(event) : null;
  const goal = done.goal;
  settle(token, goal);
  if (zone) {
    return edit(zone === "off_map"
      ? { kind: "move", entity: token.id, to: "off_map" }
      : { kind: "unplace", entity: token.id });
  }
  if (!goal) {
    return goBack(token);
  }
  if (done.group) {
    return gmGroupDropped(done.group, token, goal);
  }
  if (session.gm) {
    return gmDropped(token, goal);
  }
  return walkTo(token, goal, done.options, done.reach);
}

export function later() {
  if (session?.redrawLater) {
    session.redrawLater = false;
    render();
  }
}

function settle(token, goal) {
  dropClean(token);
  const node = tokens.get(token.id)?.node;
  if (node && goal) {
    const { x, y } = middleAt(token, goal);
    placeToken(node, x, y);
  }
}

/** Whatever comes of this, the map is drawn again from what the server
 * says, which is how a refused token goes back. Its wait is measured as
 * `kind`, an action or a move. */
export async function finish(send, kind = "action") {
  let outcome = null;
  await act(async () => (outcome = await send()), kind);
  state.drawnText = null;
  draw(false);
  return outcome;
}

/** Sends an edit. Unless it is itself putting one right, what would put
 * it right is kept, once the server has accepted it. */
export function edit(body, undoing = false) {
  const back = undoing ? null : opposite(body);
  return inTurn(async () => ({ body, back }), body.kind === "place" ? "move" : "action", undoing);
}

/** Sends an edit made from what the map holds, as an area's is from the cells
 * it has: `make` is given the map as the server has it once the edits before
 * are done, not the one drawn, which has not heard of them yet, and gives the
 * edit, or `null` for none. */
export function editFrom(make) {
  const { id } = state.map;
  return inTurn(async () => {
    const map = await fromServer(`/maps/${id}`);
    const body = make(map);
    return body && { body, back: opposite(body, map) };
  }, "action");
}

function inTurn(making, kind, undoing = false) {
  // What Undo said is old news once something else is done
  if (!undoing && state.parts && ["Undone.", "Nothing to undo."].includes(state.parts.status.textContent)) {
    state.parts.status.textContent = toolHint(state.tool);
  }
  // One after another, in the order they were made, so the Log, which is the
  // server's order, and what the map says of the last, which is the order of
  // the replies, tell of the same one
  const sent = state.editing.then(() => finish(async () => {
    const made = await making();
    if (!made) {
      return { kind: "none" };
    }
    const { body, back } = made;
    const outcome = await fromServer("/edits", { method: "POST", body });
    if (back && outcome?.kind === "accepted") {
      undos.push(back);
      undos.splice(0, Math.max(0, undos.length - UNDO_LIMIT));
    }
    return outcome;
  }, kind));
  state.editing = sent.catch(() => {});
  return sent;
}

/** Why the GM's drop is worth asking about: a fight is on, so a drag
 * spends no movement, or the cell has a trigger which does something,
 * which a drag would not set off (see A GM dragging a token in ENGINE.md).
 * `null` for any other drop, which is placed with no question. */
function askedBecause(goal, token) {
  // Others on its cell, as a party travelling together is: walking by the
  // rules takes them with it, where the game's action does, and placing
  // moves it alone
  const same = (c) => c && token?.at && String(c[0]) === String(token.at[0]) && String(c[1]) === String(token.at[1]);
  const with_ = (state.map.tokens ?? []).filter((t) => t.id !== token?.id && t.kind === "character" && same(t.at));
  if (with_.length) {
    const names = with_.map((t) => t.name);
    const listed = names.length > 1 ? `${names.slice(0, -1).join(", ")} and ${names.at(-1)}` : names[0];
    return {
      words: `${token.name} stands with ${listed}. Placing moves ${token.name} alone, and ${listed} stay where they are. Walking by the rules is the game's own walk: it takes what that takes, and asks for its time.`,
      placed: `placed alone, not walked: ${listed} stayed where they were.`,
    };
  }
  const turns = session.summary.turns;
  if (turns && turns.current < turns.order.length) {
    return {
      words: "A fight is on. Walking spends their movement, and sets off what is in the way. Placing them spends none.",
      placed: "placed, not walked: a drag spends no movement.",
    };
  }
  const there = triggerAt(goal);
  return there
    ? {
      words: `Walking there sets off ${there.label}${there.does ? `: ${there.does}` : ""}. Placing them sets nothing off.`,
      placed: `placed, not walked: a drag sets off nothing, so ${there.label} has not happened.`,
    }
    : null;
}

/** The trigger on a cell which does something or stops, which a drag would
 * not set off: a map's, or one of a zone's, e.g. a trap's, which goes off
 * on whoever walks onto its cells. A cell is `[x, y]` on the page, as the
 * server's are read (`points` in mapgeometry.js). */
function triggerAt(goal) {
  const at = (c) => String(c[0]) === String(goal[0]) && String(c[1]) === String(goal[1]);
  const map = (session.triggers ?? []).find((t) => t.enabled && !t.spent && (t.does || t.stop) && t.cells.some(at));
  return map ?? (session.zoneTriggers ?? []).find((t) => (t.does || t.stop) && t.cells.some(at));
}

/** A creature's walking actions as the GM could take them for it, as Act
 * for them lists them. */
async function walkingFor(token) {
  const { actions } = await request("/actions", { character: token.id }).catch(() => ({ actions: [] }));
  return actions.filter((a) => a.unavailable == null && Object.values(a.wants ?? {}).some((w) => w.kind === "path"));
}

const DROP_KEY = "charming.drops.";

/** What the GM chose for this world's drops where it matters (see
 * `askedBecause`): `"ask"`, the way it began, `"walk"`, or `"place"`. Kept in
 * the browser, for the world, so a GM who always walks is asked once. */
export function dropChoice() {
  try {
    const kept = localStorage.getItem(DROP_KEY + (session?.path ?? ""));
    return kept === "walk" || kept === "place" ? kept : "ask";
  } catch {
    return "ask";
  }
}

export function keepDropChoice(choice) {
  try {
    if (choice === "ask") {
      localStorage.removeItem(DROP_KEY + (session?.path ?? ""));
    } else {
      localStorage.setItem(DROP_KEY + (session?.path ?? ""), choice);
    }
  } catch {
    // It is asked again, then.
  }
}

/** Says, in the map's own status line, what a drop did not do, so a drag is
 * never taken for a walk. */
export function saidOnMap(text) {
  if (state.parts?.status) {
    state.parts.status.textContent = text;
  }
}

/** The GM drops a token. Placing it is an edit, which sets nothing off.
 * Where that matters, in a fight or on something a walk would set off, and
 * the creature has a walking action which can get there, the GM is asked
 * whether to walk it by the rules or place it, and may keep the choice for
 * the world (see Actions on the map in PAGE.md). A drop elsewhere is
 * placed with no question, and the map's status says it was placed. */
async function gmDropped(token, goal) {
  const place = () => edit({ kind: "place", entity: token.id, at: goal });
  const because = askedBecause(goal, token);
  if (!because) {
    const sent = place();
    sent.then(() => saidOnMap(`${token.name} was placed, not walked: a drag spends no movement and sets nothing off.`));
    return sent;
  }
  const options = await walkingFor(token);
  const reaches = await Promise.all(options.map((o) => reachOf(token, o).catch(() => null)));
  const canGo = options
    .map((option, i) => ({ option, reach: reaches[i] }))
    .filter(({ reach }) => reach && (reach.step || routeIn(reach, goal)));
  const placedAndSaid = (kept) => {
    // Nothing to offer, or the GM's choice: placed, and said what that did
    const sent = place();
    sent.then(() => {
      info(`${token.name} was ${because.placed}${kept ? " You chose this for the world's drops: Maps changes it." : ""}`);
      render();
    });
    return sent;
  };
  if (canGo.length === 0) {
    return placedAndSaid(false);
  }
  const kept = dropChoice();
  if (kept === "place") {
    return placedAndSaid(true);
  }
  if (kept === "walk") {
    const walked = takePath(token, goal, canGo[0].option, canGo[0].reach);
    Promise.resolve(walked).then(() => {
      if (!session.message?.error) {
        info(`${token.name} was walked by the rules. You chose this for the world's drops: Maps changes it.`);
        render();
      }
    });
    return walked;
  }
  let chosen = false;
  const remember = el("input", { type: "checkbox" });
  const close = (choice, then) => () => {
    chosen = true;
    if (remember.checked) {
      keepDropChoice(choice);
    }
    closeThen(then);
  };
  const buttons = canGo.map(({ option, reach }) => {
    const route = reach.step ? null : routeIn(reach, goal);
    return hbutton(`Walk by the rules: ${option.label}${route ? ` (${costWords(route)})` : ""}`, close("walk", () => takePath(token, goal, option, reach)));
  });
  buttons.push(hbutton("Place them there", close("place", () => place().then(() => {
    info(`${token.name} was ${because.placed}`);
    render();
  }))));
  dialog.addEventListener("close", () => {
    if (!chosen) {
      goBack(token);
    }
  }, { once: true });
  show(
    `Move ${token.name}`,
    h("p", {}, because.words),
    h("div", { className: "choices" }, ...buttons),
    el("label", { className: "map-option" }, remember, " Do this every time in this world (Maps changes it)"),
  );
}

/** The GM drops a group chosen together. Where a single drop would ask (a
 * fight is on, or a cell one lands on has a trigger which does something),
 * so does this: each is walked by the rules, the leader first and then the
 * rest in the order the map lists them, each along its own path, or all are
 * placed together. A drop which asks nothing, or where none of them can walk
 * there, is placed together and says so (see Actions on the map in docs/page/maps.md). */
async function gmGroupDropped(group, leader, goal) {
  const by = [0, 1].map((i) => gap(leader.at[i], goal[i]));
  const ordered = [leader, ...group.filter((t) => t.id !== leader.id)];
  const members = ordered.map((token) => ({ token, to: token.at.map((n, i) => sum(n, by[i])) }));
  const count = members.length;
  const turns = session.summary.turns;
  const fighting = turns && turns.current < turns.order.length;
  const trigger = members.map((m) => triggerAt(m.to)).find(Boolean);
  const placeAll = () => groupDropped(group, leader, goal);
  if (!fighting && !trigger) {
    const sent = placeAll();
    sent.then(() => saidOnMap(`${count} were placed together, not walked: a drag spends no movement and sets nothing off.`));
    return sent;
  }
  const words = fighting
    ? "A fight is on. Walking spends each one's movement, and sets off what is in the way. Placing them spends none."
    : `Walking there sets off ${trigger.label}${trigger.does ? `: ${trigger.does}` : ""}. Placing them sets nothing off.`;
  const placed = fighting
    ? `${count} were placed together, not walked: a drag spends no movement.`
    : `${count} were placed together, not walked: a drag sets off nothing, so ${trigger.label} has not happened.`;
  const placedAndSaid = (kept) => {
    const sent = placeAll();
    sent.then(() => {
      info(`${placed}${kept ? " You chose this for the world's drops: Maps changes it." : ""}`);
      render();
    });
    return sent;
  };
  // Each one's way of walking to where the drag takes it, if it has one
  const ways = await Promise.all(members.map((m) => walkingFrom(m.token, m.to)));
  const walkers = ways.filter(Boolean).length;
  if (walkers === 0) {
    return placedAndSaid(false);
  }
  const kept = dropChoice();
  if (kept === "place") {
    return placedAndSaid(true);
  }
  if (kept === "walk") {
    return walkGroup(members, true);
  }
  let chosen = false;
  const remember = el("input", { type: "checkbox" });
  const close = (choice, then) => () => {
    chosen = true;
    if (remember.checked) {
      keepDropChoice(choice);
    }
    closeThen(then);
  };
  dialog.addEventListener("close", () => {
    if (!chosen) {
      goBack(leader);
    }
  }, { once: true });
  show(
    `Move ${leader.name} and ${count - 1} more`,
    h("p", {}, words),
    h("div", { className: "choices" },
      hbutton(`Walk each by the rules (${walkers} of ${count} can walk there)`, close("walk", () => walkGroup(members, false))),
      hbutton("Place them there", close("place", () => placedAndSaid(false)))),
    el("label", { className: "map-option" }, remember, " Do this every time in this world (Maps changes it)"),
  );
}

/** A creature's first walking action which can get it to a cell, and what
 * it reaches, or `null`. */
async function walkingFrom(token, to) {
  const options = await walkingFor(token);
  const reaches = await Promise.all(options.map((o) => reachOf(token, o).catch(() => null)));
  const found = options.map((option, i) => ({ option, reach: reaches[i] })).find(({ reach }) => reach && (reach.step || routeIn(reach, to)));
  return found ?? null;
}

/** Walks each of a group by the rules, one after another: each from where
 * it is then, as the party's Travel takes those with it, so one already
 * where it is going is left. One with no way to walk there is placed, and
 * one the rules refuse stays where it is, which is said. */
async function walkGroup(members, kept) {
  const walked = [];
  const placedAlone = [];
  const refused = [];
  const here = (a, b) => a.length === b.length && a.every((n, i) => Number(n) === Number(b[i]));
  for (const { token, to } of members) {
    const now = state.map.tokens.find((t) => t.id === token.id);
    if (!now || here(now.at, to)) {
      continue;
    }
    const way = await walkingFrom(now, to);
    if (!way) {
      await edit({ kind: "place", entity: token.id, at: to });
      placedAlone.push(token.name);
      continue;
    }
    const outcome = await takePath(now, to, way.option, way.reach);
    if (session.message?.error || !["accepted", "passing"].includes(outcome?.kind)) {
      refused.push(`${token.name}${session.message?.error ? ` (${session.message.text})` : ""}`);
    } else {
      walked.push(token.name);
    }
  }
  const said = [
    walked.length ? `${walked.join(", ")} walked by the rules, one after another.` : null,
    placedAlone.length ? `${placedAlone.join(", ")} had no way to walk there, so ${placedAlone.length > 1 ? "were" : "was"} placed.` : null,
    refused.length ? `Not moved: ${refused.join("; ")}.` : null,
    kept ? "You chose this for the world's drops: Maps changes it." : null,
  ].filter(Boolean).join(" ");
  (refused.length ? problem : info)(said);
  render();
}

/** The actions the token's actor can take now which move it where the map
 * says it goes, those the game keeps in sight (Travel, Move: see `in_sight`
 * in docs/dsl/actions.md), by name, one for each action. */
function movingActions(token) {
  const actions = session.play.panels.find((c) => c.kind === "actions")?.actions ?? [];
  const byAction = new Map();
  for (const a of actions) {
    if (a.in_sight && a.unavailable == null && (a.actor ?? yourId()) === token.id) {
      byAction.set(a.action, [...(byAction.get(a.action) ?? []), a.label]);
    }
  }
  return [...byAction.values()].map((labels) => (labels.length > 1 ? sharedLabel(labels) : labels[0]));
}

/** Why a drag finds nothing to take, in the game's terms, and whether it
 * is a hint and no error. It has no action which moves along a path, so a
 * drag takes nothing, and free move, which lets a token be dragged with no
 * action, is off (see Free move in docs/page/maps.md). Where the seat has an
 * action which moves it, it is named; where the map's own designer turned
 * free move off, the GM's switch is the GM's to use, and a player is not
 * told to ask for what the map was made without. */
export function noWay(token) {
  const gm = session.gm;
  const own = session.summary.free_move?.maps?.[state.map?.id] === false;
  const names = movingActions(token);
  const said = names.length
    ? `${token.name} is moved by ${names.join(" or ")}, not by a drag.`
    : `${token.name} cannot be dragged: this game has no action which moves along a path, and free move, which lets a token be dragged with no action, is off.`;
  const how = gm
    ? " Turn free move on beside the map's name to let the table move."
    : names.length || own ? "" : " Ask the GM to turn free move on.";
  return { text: said + how, plain: names.length > 0 || own };
}

export const noWayWords = (token) => noWay(token).text;

/** Whether free move is on for the map shown: the GM's switch, then what the
 * map says of itself, a map whose distances pass time walking by the rules,
 * then the scenario and the game (see Free move in docs/engine/maps.md). */
export function freeMoveOn() {
  const free = session.summary.free_move;
  return free?.maps?.[state.map?.id] ?? !!free?.on;
}

/** Takes the only `path` action, or asks which (see Actions on the map in
 * docs/page/maps.md). */
export async function walkTo(token, goal, options, firstReach) {
  if (freeMoveOn()) {
    return moveFreely(token, goal, options);
  }
  if (options.length === 0) {
    const none = pathOptions(token);
    const way = noWay(token);
    (none[0]?.unavailable || !way.plain ? problem : info)(none[0]?.unavailable ?? way.text);
    goBack(token);
    return render();
  }
  if (options.length === 1) {
    return takePath(token, goal, options[0], await firstReach);
  }
  const reaches = await Promise.all(options.map((o) => reachOf(token, o).catch(() => null)));
  const buttons = options.map((option, i) => {
    const route = reaches[i] && !reaches[i].step ? routeIn(reaches[i], goal) : null;
    const cost = route ? ` (${costWords(route)})` : "";
    return hbutton(`${option.label}${cost}`, () => {
      chosen = true;
      closeThen(() => takePath(token, goal, option, reaches[i]));
    });
  });
  let chosen = false;
  dialog.addEventListener("close", () => {
    if (!chosen) {
      goBack(token);
    }
  }, { once: true });
  show("Move how?", h("div", { className: "choices" }, ...buttons));
}

/** What a way of moving costs, in the map's own unit, "20 feet", or as
 * time where its action says it counts time, "3 hours and 30 minutes". */
function costWords(route) {
  if (route.counts === "time") {
    return timeWords(route.cost);
  }
  return distanceWords(state.map, route.cost);
}

/** An amount of Game Time as the game says it: its largest unit which is
 * not nought and the next which is not, "3 hours and 30 minutes", as the
 * engine says a status's time left (`time_amount`), from the summary's
 * units. Whole units alone are counted, so nothing is rounded. */
export function timeWords(amount) {
  const time = session.summary.time ?? {};
  const unit = time.unit || "unit";
  const n = Number(amount);
  const plural = (k, name) => `${k} ${name}${k === 1 ? "" : "s"}`;
  if (!Number.isInteger(n) || !time.larger?.length) {
    return plural(n, unit);
  }
  const sizes = [[unit, 1], ...time.larger.map((u) => [u.unit, u.of])].reverse();
  let left = n;
  const said = [];
  for (const [name, size] of sizes) {
    const k = Math.floor(left / size);
    left %= size;
    if (k > 0 && said.length < 2) {
      said.push(plural(k, name));
    }
  }
  return said.length ? said.join(" and ") : plural(0, unit);
}

/** With free move on, dropping takes an action which can get there, as the
 * page asks, or makes a free move, which first says what it breaks. */
async function moveFreely(token, goal, options) {
  const reaches = await Promise.all(options.map((o) => reachOf(token, o).catch(() => null)));
  // A measured map has no cells, so what the rules say of it decides.
  const allowed = state.shape.cells().length > 0 || (await freeMoveWarnings(token, goal).catch(() => [""])).length === 0;
  const canGo = options
    .map((option, i) => ({ option, reach: reaches[i] }))
    .filter(({ reach }) => allowed && reach && (reach.step || routeIn(reach, goal)));
  if (canGo.length === 0) {
    return warnThenMove(token, goal);
  }
  let chosen = false;
  const close = (then) => () => {
    chosen = true;
    closeThen(then);
  };
  const buttons = canGo.map(({ option, reach }) => {
    const route = reach.step ? null : routeIn(reach, goal);
    return hbutton(`${option.label}${route ? ` (${costWords(route)})` : ""}`, close(() => takePath(token, goal, option, reach)));
  });
  buttons.push(hbutton("Free move (no rules, no movement used)", close(() => warnThenMove(token, goal))));
  dialog.addEventListener("close", () => {
    if (!chosen) {
      goBack(token);
    }
  }, { once: true });
  show("Move how?", h("div", { className: "choices" }, ...buttons));
}

/** What the rules would have said of a free move, in words. */
async function freeMoveWarnings(token, goal) {
  const paths = pathOptions(token);
  const option = paths.find((o) => o.unavailable == null) ?? paths[0];
  const said = option ? worked("warnings", token, option, { at: goal }) : null;
  if (said) {
    return [...(option.unavailable ? [option.unavailable] : []), ...said];
  }
  const { refused, warnings } = await fromServer(`/maps/${state.map.id}/free-move`, {
    method: "POST",
    body: { entity: token.id, at: goal, check: true },
  });
  if (refused) {
    throw new Error(refused);
  }
  return warnings;
}

async function warnThenMove(token, goal) {
  let warnings;
  try {
    warnings = await freeMoveWarnings(token, goal);
  } catch (e) {
    problem(e.message);
    goBack(token);
    return render();
  }
  const go = () => finish(() => fromServer(`/maps/${state.map.id}/free-move`, {
    method: "POST",
    body: { entity: token.id, at: goal },
  }), "move");
  if (warnings.length === 0) {
    return go();
  }
  let chosen = false;
  dialog.addEventListener("close", () => {
    if (!chosen) {
      goBack(token);
    }
  }, { once: true });
  show(
    "The rules would not allow that",
    ...warnings.map((text, i) => h("p", { key: i }, text)),
    h(
      "div",
      { className: "buttons" },
      hbutton("Go on", () => {
        chosen = true;
        dialog.close();
        go();
      }),
      hbutton("Cancel", () => dialog.close()),
    ),
  );
}

function takePath(token, goal, option, reach) {
  let path = null;
  if (reach?.step) {
    path = [goal];
  } else if (reach) {
    path = routeIn(reach, goal)?.path ?? null;
  }
  if (!path) {
    problem(whyNot(token, reach, goal));
    goBack(token);
    return render();
  }
  const inputs = { [wantedInput(option)]: { kind: "path", points: path } };
  const actor = option.actor ? { actor: option.actor } : {};
  // The GM walks a creature as Act for them does, as that character
  const as = session.gm ? { character: token.id } : {};
  return finish(() => fromServer("/actions", { method: "POST", body: { action: option.action, inputs, ...actor }, ...as }), "move");
}
