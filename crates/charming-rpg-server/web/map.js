// The map on the page (see Drawing the map in docs/page/maps.md). It knows no game: it draws
// what `GET /maps/{map}` sends, and every move goes to the server, as an action
// or the GM's edit. Numbers become floating point here for drawing alone, and
// nothing worked out here is sent back but a cell or a point the viewer chose.
// Text from a world is only ever set as text.
import { refresh, take } from "./actions.js";
import { el, session } from "./app.js";
import { lookAt } from "./dialogs.js";
import { holdOrBegin } from "./measure.js";
import { actionKey, render } from "./play.js";
import { commandsFor } from "./entities.js";
import { Sheet } from "./sheet.js";
import { h, hbutton, nodes } from "./vdom.js";
import { problem, request } from "./world.js";
import { aim } from "./mapaim.js";
import { build, draw, marks, placeToken } from "./mapdraw.js";
import { engine } from "./mapengine.js";
import { findSeated } from "./mapfind.js";
import { lookingAs } from "./mapfog.js";
import { CELL, fromServer, middleAt, points, sendable, shapeOf, STEP_MS, WALK_MS } from "./mapgeometry.js";
import { closePictures } from "./maplayers.js";
import { finish } from "./mapmoving.js";
import { noteNewcomers, showMarks } from "./mapnewcomers.js";
import { pinged } from "./mapruler.js";
import { openMaps } from "./mapsettings.js";
import { pointerInHand } from "./maptoolbar.js";
import { cancelled } from "./mapinput.js";
import { HOLD_MS, overlaySwitches, state, tokens, view } from "./mapstate.js";
import { clearOfSheet, fit, keepOwnInSight, showView } from "./mapview.js";
import { leaverCards } from "./wentaway.js";

// Other people's moves walk along their steps.

function animate(held, spots) {
  const each = Math.min(STEP_MS, WALK_MS / spots.length);
  return new Promise((done) => {
    const start = performance.now();
    const from = { x: Number(held.dataset.x), y: Number(held.dataset.y) };
    const tick = (now) => {
      // A frame's time can be a little before the moment this began.
      const along = Math.max(0, now - start) / each;
      const index = Math.min(Math.floor(along), spots.length - 1);
      const a = index === 0 ? from : spots[index - 1];
      const b = spots[index];
      const part = Math.min(1, along - index);
      placeToken(held, a.x + (b.x - a.x) * part, a.y + (b.y - a.y) * part);
      if (along >= spots.length) {
        placeToken(held, b.x, b.y);
        done();
      } else {
        requestAnimationFrame(tick);
      }
    };
    requestAnimationFrame(tick);
  });
}

/** A notice of moves. A redraw waits until they have played. */
function moved(notice) {
  notice = points(notice);
  if (!state.map || !notice.moved || matchMedia("(prefers-reduced-motion: reduce)").matches) {
    return;
  }
  const walks = notice.moved.filter((m) => m.map === state.map.id && m.steps.length > 0 && tokens.has(m.entity));
  if (walks.length === 0) {
    return;
  }
  state.moving = Promise.all([state.moving, ...walks.map((walk) => {
    const token = state.map.tokens.find((t) => t.id === walk.entity);
    const { node } = tokens.get(walk.entity);
    // While a Prompt waited it was shown part way, so go on from there.
    const here = token?.at;
    const reached = walk.steps.findIndex((s) => here && s[0] === here[0] && s[1] === here[1]);
    const left = walk.steps.slice(reached + 1);
    if (left.length === 0 || !token) {
      return null;
    }
    return animate(node, left.map((step) => middleAt(token, step)));
  })]);
}

// How the rest of the page uses this.

/** The drawing, for the middle of the page. It is the same element every
 * time, so pan, zoom and the canvases last through a redraw. */
function element() {
  if (!state.pane) {
    build();
  }
  return state.pane;
}

/** Shows what the server last said, once anything moving has finished. */
function update(model) {
  model = points(model);
  cards.clear();
  state.carded = null;
  if (state.cardBox) {
    state.cardBox.hidden = true;
  }
  if (!model || model.grid.kind === "none") {
    closePictures();
    // Nothing more to draw for what opened it
    state.opening?.();
    state.opening = null;
    state.map = null;
    state.shape = null;
    state.drawnText = null;
    return;
  }
  if (state.press) {
    return;
  }
  if (state.stepping) {
    // What the server says is kept for whatever reads the model, and drawn
    // when the step is given up, as drawing now would move the token being
    // stepped from where the keys have put it
    if (state.map?.id === model.id) {
      state.map = model;
      state.shape = shapeOf(model.grid);
      engine.give(model);
      state.behind = true;
    }
    return;
  }
  state.behind = false;
  // Another world's map is a new map, though its entity has the same id, and
  // what the status line said of the last (a token's distance, a measure) is
  // not said of this one
  const newWorld = state.world != null && state.world !== session?.path;
  state.world = session?.path;
  const newMap = state.map?.id !== model.id || newWorld;
  if (newWorld && state.parts) {
    state.parts.status.textContent = "";
    state.focused = null;
  }
  if (newMap) {
    // What opened it, as a click, ends once it is drawn with its pictures;
    // else it is measured from the map read
    state.opening?.();
    state.opening = holdOrBegin("map");
    closePictures();
    tokens.clear();
    state.parts?.scenery.replaceChildren();
    state.parts?.standing.replaceChildren();
    state.drawnText = null;
    view.adjusted = false;
  }
  const was = state.shape;
  state.map = model;
  state.shape = shapeOf(model.grid);
  // Fitted as it opens, or changes size; what moves on it moves nothing
  // else, so a click aimed at a cell still lands there (see Drawing the map
  // in docs/page/maps.md)
  if (newMap || !was || was.width !== state.shape.width || was.height !== state.shape.height) {
    state.fitDue = true;
  }
  element();
  engine.give(model);
  engine.load();
  state.moving.then(() => {
    // Not once the world has been left while the map was loading
    if (state.map === model && session) {
      draw(false);
      if (state.fitDue && !view.adjusted) {
        fit(false);
      } else if (!view.adjusted) {
        keepOwnInSight();
      }
      state.fitDue = false;
      state.onView = showMarks;
      noteNewcomers();
      findSeated();
      // A reminder's place asked for, on a map not yet open, is shown now
      if (state.showing?.map === model.id) {
        pinged({ ...state.showing, view: true });
        state.showing = null;
      }
    }
  });
}

/** Reads the map to show: the `map` panel's for a player, and for the GM
 * the one they chose, or a table display's character is on (see Windows
 * in docs/page/gm-screen.md). It reads which maps there are, and what is on this one,
 * for the GM, from `table`, the GM's table as just read. Nothing is kept
 * until `keep`, as a later read may overtake this one. */
async function read(world, play, table) {
  let id = play.panels.find((c) => c.kind === "map")?.map ?? null;
  const gm = {};
  let follow = null;
  if (world.gm) {
    const { maps } = await fromServer("/maps");
    gm.allMaps = maps;
    gm.maps = maps.filter((m) => m.grid !== "none");
    let followed = displayed(world) ? mapOf(table, world.display, gm.maps) : null;
    if (!displayed(world)) {
      follow = followChosen(world, table, gm.maps);
      followed = follow.to;
    }
    const chosen = gm.maps.find((m) => m.id === (followed ?? world.mapId)) ?? gm.maps[0];
    id = chosen?.id ?? null;
    gm.mapId = id;
    gm.reminders = (await fromServer("/reminders")).reminders;
    if (id != null) {
      const read = await fromServer(`/maps/${id}/triggers`);
      gm.triggers = read.triggers;
      gm.zoneTriggers = read.zone_triggers ?? [];
      const senses = overlaySwitches.senses && world.overlayCharacter
        ? `?senses=${world.overlayCharacter}`
        : "";
      gm.overlay = await fromServer(`/maps/${id}/overlay${senses}`).catch(() => null);
    }
  }
  if (id == null) {
    return { model: null, gm, follow };
  }
  const looking = world.gm ? state.seeAs : null;
  const mapAs = (as) => fromServer(`/maps/${id}${as == null ? "" : `?as=${as}`}`).catch((e) => {
    if (e.status === 404) {
      return null;
    }
    throw e;
  });
  let model = await mapAs(looking);
  // The GM seeing as a character who does not know this map, as one who
  // has gone down a stair: the GM's own map again, which `keep` says.
  // A table display never shows the GM's.
  let lost = null;
  if (!model && looking != null && !displayed(world)) {
    lost = looking;
    model = await mapAs(null);
  }
  if (model) {
    await badgesOn(model, lost == null ? looking : null);
  }
  return { model, gm, lost, follow };
}

/** Whether this window is a table display (see Windows in docs/page/gm-screen.md). */
const displayed = (world) => world.display != null && world.display !== undefined;

/** The map with positions a character is on, by what holds it, from the
 * GM's table; `null` if none is. */
function mapOf(table, character, maps) {
  const rows = new Map((table?.entities ?? []).map((r) => [r.id, r]));
  let at = rows.get(character)?.parent;
  for (let depth = 0; at !== undefined && at != null && depth < 16; depth++) {
    if (maps.some((m) => m.id === at)) {
      return at;
    }
    at = rows.get(at)?.parent;
  }
  return null;
}

/** The map the GM's chosen character has gone to, if they were on the map
 * shown at the last read: the map follows them, as a player's does. A
 * GM looking at another map, or at one with another character chosen,
 * is left where they are. `to` is `null` if the map is to stay, and `on` and
 * `table` are for `keep`: kept here, a read which another overtook, or which
 * failed, would use up the move, and the next leave the map behind. */
function followChosen(world, table, maps) {
  const chosen = session.chosen ?? null;
  const now = chosen == null ? null : mapOf(table, chosen, maps);
  // One just chosen is judged by the table read before this one, as a read
  // which came after they moved would else see them only on the new map
  const before = state.tableThen;
  let last = state.chosenOn;
  if (chosen != null && before && (!last || last.who !== chosen)) {
    last = { who: chosen, map: mapOf(before, chosen, maps) };
  }
  const on = chosen == null ? null : { who: chosen, map: now };
  const gone = last?.who === chosen && last?.map != null && now != null && now !== last.map;
  const shown = world.mapId ?? maps[0]?.id;
  return { to: gone && shown === last.map ? now : null, on, table };
}

/** Keeps what a read found, once no later read has overtaken it, and
 * gives the map. */
function keep(world, found) {
  const { reminders, ...rest } = found.gm;
  Object.assign(world, rest);
  if (found.follow) {
    state.chosenOn = found.follow.on;
    state.tableThen = found.follow.table;
    if (found.follow.to != null) {
      view.adjusted = false;
    }
  }
  if (reminders) {
    flashNew(world, reminders);
  }
  if (found.lost != null && found.lost !== undefined && state.seeAs === found.lost) {
    const who = state.characters.find((t) => t.id === found.lost)?.name ?? "That character";
    state.seeAs = null;
    state.drawnFog = null;
    if (state.parts) {
      state.parts.status.textContent = `${who} is not on this map, so it is shown as the GM sees it.`;
    }
  }
  return found.model;
}

/** Each token's `badge`, where its sheet has one, in place of the bars and
 * marks of its `token` block: its track as a bar, its chips as marks, a
 * letter each, the whole of it on pointing (see Forms in docs/dsl/sheets.md). Seen
 * as `looking`, a character, for the GM, or as the reader. */
async function badgesOn(read_, looking) {
  const ids = read_.tokens.map((t) => t.id);
  const as = looking == null ? "" : `&as=${looking}`;
  for (let i = 0; i < ids.length; i += 200) {
    const some = ids.slice(i, i + 200).join(",");
    const got = await fromServer(`/forms/token?entities=${some}${as}`).catch(() => ({ forms: [] }));
    for (const form of got.forms) {
      const token = read_.tokens.find((t) => t.id === form.subject);
      if (!token || form.drawn !== "badge") {
        continue;
      }
      token.bars = form.parts
        .filter((p) => p.kind === "track" && Number.isInteger(p.value.number) && Number.isInteger(p.max.number))
        .map((p) => ({ name: p.label, value: p.value.text, max: p.max.text }));
      token.badges = form.parts
        .filter((p) => p.kind === "chips")
        .flatMap((p) => p.chips.map((c) => ({ name: p.label, text: c.text.slice(0, 1).toUpperCase(), title: c.text })));
    }
  }
  tellMarksApart(read_.tokens);
}

/** Gives each mark which shares its first letter with another kind of mark
 * on the map the fewest letters which tell it from the rest, "Blo" and
 * "Bli" for Bloodied and Blinded, so no two marks look alike on the tokens
 * or in the legend. A mark whose letter is its own stays one letter. The
 * page knows no game's names: it works from the marks' own words. */
export function tellMarksApart(tokens) {
  const titles = new Set();
  for (const token of tokens) {
    for (const badge of token.badges ?? []) {
      if (badge.title) {
        titles.add(badge.title);
      }
    }
  }
  const all = [...titles];
  const short = new Map();
  for (const title of all) {
    const first = title.slice(0, 1).toUpperCase();
    const others = all.filter((t) => t !== title && t.slice(0, 1).toUpperCase() === first);
    if (others.length === 0) {
      continue;
    }
    // The fewest letters no other title starts with, or all of its words
    let n = 2;
    while (n < title.length && others.some((t) => t.toLowerCase().startsWith(title.slice(0, n).toLowerCase()))) {
      n += 1;
    }
    const prefix = title.slice(0, n).trim();
    short.set(title, prefix.slice(0, 1).toUpperCase() + prefix.slice(1).toLowerCase());
  }
  // A word which is the start of another's has no shorter form than itself
  const marks = [...short.values()];
  for (const [title, mark] of short) {
    if (marks.filter((m) => m === mark).length > 1) {
      short.set(title, title);
    }
  }
  for (const token of tokens) {
    for (const badge of token.badges ?? []) {
      if (short.has(badge.title)) {
        badge.text = short.get(badge.title);
      }
    }
  }
}

// The card of the token under the pointer, by query, until the map is
// read again.
const cards = new Map();

/** Where a token's card is held beside the pointer: the first of below right,
 * above right, below left and above left which is wholly in the map's view,
 * above To hand and the window's foot, and covers none of the zoom buttons
 * (see Badges and cards on the map in docs/page/maps.md). Where none is clear, the one
 * which covers the buttons least, pulled into the view. */
export function keepCardInView(card, x, y) {
  const gap = 16;
  // Measured at the corner, where it is not squeezed by the window's edge
  card.style.left = "0px";
  card.style.top = "0px";
  const { width, height } = card.getBoundingClientRect();
  const stage = state.parts?.stage?.getBoundingClientRect();
  const hand = document.querySelector(".to-hand")?.getBoundingClientRect().top ?? innerHeight;
  const view = {
    left: Math.max(stage?.left ?? 0, 0),
    top: Math.max(stage?.top ?? 0, 0),
    right: Math.min(stage?.right ?? innerWidth, innerWidth),
    bottom: Math.min(stage?.bottom ?? innerHeight, innerHeight, hand),
  };
  const buttons = document.querySelector(".map-view-buttons")?.getBoundingClientRect();
  const over = (c) => buttons && buttons.width > 0 && c.left < buttons.right && c.left + width > buttons.left && c.top < buttons.bottom && c.top + height > buttons.top;
  const inside = (c) => c.left >= view.left && c.top >= view.top && c.left + width <= view.right && c.top + height <= view.bottom;
  const tries = [
    { left: x + gap, top: y + gap },
    { left: x + gap, top: y - gap - height },
    { left: x - gap - width, top: y + gap },
    { left: x - gap - width, top: y - gap - height },
  ];
  const pulled = (c) => ({
    left: Math.max(view.left, Math.min(c.left, view.right - width)),
    top: Math.max(view.top, Math.min(c.top, view.bottom - height)),
  });
  const best = tries.find((c) => inside(c) && !over(c)) ?? tries.map(pulled).find((c) => !over(c)) ?? pulled(tries[0]);
  card.style.left = `${Math.round(best.left)}px`;
  card.style.top = `${Math.round(best.top)}px`;
}

/** A token's card while the pointer is over it: in the `hover` place, or
 * the `target` place while an action is aimed, which knows who acts and
 * what they do (see Forms in docs/dsl/sheets.md). Nothing for one with no card,
 * line or summary. */
export async function cardFor(node, event) {
  const id = node ? Number(node.dataset.id) : null;
  if (!event) {
    // The pointer has left the map.
    state.carded = null;
    if (state.cardBox) {
      state.cardBox.hidden = true;
    }
    return;
  }
  if (!state.cardBox) {
    state.cardBox = el("div", { className: "map-card", hidden: true, role: "tooltip" });
    document.body.append(state.cardBox);
  }
  const place = () => keepCardInView(state.cardBox, event.clientX, event.clientY);
  if (id === state.carded) {
    place();
    return;
  }
  state.carded = id;
  state.cardBox.hidden = true;
  if (id == null || !state.map || state.press) {
    return;
  }
  const query = (state.aiming
    ? `target?entities=${id}&actor=${state.aiming.token.id}&action=${encodeURIComponent(state.aiming.option.action)}`
    : `hover?entities=${id}`) + lookingAs();
  if (!cards.has(query)) {
    const got = await fromServer(`/forms/${query}`).catch(() => ({ forms: [] }));
    cards.set(query, got.forms[0] ?? null);
  }
  const form = cards.get(query);
  if (state.carded !== id || !form || (!form.drawn && !form.summary)) {
    return;
  }
  state.cardBox.replaceChildren(...nodes(Sheet.form(form, {})));
  state.cardBox.hidden = false;
  place();
}

/** Its place flashes for the GM alone, for each note which has just come. */
function flashNew(world, reminders) {
  const known = world.reminders ? new Set(world.reminders.map((r) => r.id)) : null;
  world.reminders = reminders;
  for (const note of reminders) {
    if (known && !known.has(note.id) && note.at && note.map === state.map?.id) {
      pinged({ map: note.map, at: note.at, view: false });
    }
  }
}

/** The things an action has chosen to act on: its inputs which are
 * entities, `{"kind": "entity", "value": 3}`, alone or in a list (see
 * Inputs in docs/API.md). An input still to be given, such as an area,
 * has none yet. */
function targetsOf(option) {
  const entities = (input) =>
    input?.kind === "entity" ? [input.value] : input?.kind === "list" ? input.value.flatMap(entities) : [];
  return Object.values(option?.inputs ?? {}).flatMap(entities);
}

/** Marks on the map what `option` would act on, from `from`, the button
 * pointed at; none clears it (see Actions on the map in docs/page/maps.md). */
function pointAt(option, from) {
  state.targeted = option ? { ids: new Set(targetsOf(option)), from } : { ids: new Set(), from: null };
  if (state.map) {
    marks();
  }
}

/** What a button for an action which marks its targets on the map while it
 * is pointed at or has the keyboard's focus is given. */
function pointing(option) {
  if (targetsOf(option).length === 0) {
    return {};
  }
  const on = (event) => pointAt(option, event.currentTarget);
  const off = (event) => {
    if (state.targeted.from === event.currentTarget) {
      pointAt(null);
    }
  };
  return { onpointerenter: on, onfocus: on, onpointerleave: off, onblur: off };
}

/** For the side panel: what is chosen, its actions, and what is on the map. */
function sidePanels(actions) {
  if (!state.map) {
    return [];
  }
  const token = state.map.tokens.find((t) => t.id === session.mapChosen)
    ?? state.map.barriers.find((b) => b.id === session.mapChosen);
  const onIt = actions.filter((a) =>
    Object.values(a.inputs).some((i) => i?.kind === "entity" && i.value === session.mapChosen)
  );
  const chosenPanel = token
    ? h(
      "section",
      { className: "view-panel map-chosen", key: "chosen" },
      h("h3", {}, token.name),
      ...(token.bars ?? []).map((bar) => h("p", { key: bar.name }, `${bar.name}: ${bar.value} of ${bar.max}`)),
      h(
        "div",
        { className: "buttons" },
        hbutton("Look", () => lookAt(token)),
        ...onIt.map((option) =>
          h(
            "button",
            { key: actionKey(option), type: "button", onclick: () => take(option), ...pointing(option) },
            option.label,
            option.note ? [" ", h("span", { className: "option-note" }, option.note)] : null,
          )
        ),
      ),
    )
    : null;
  return [
    chosenPanel,
    h(
      "section",
      { className: "view-panel map-list", key: "list" },
      h("h3", {}, "On the map"),
      h(
        "ul",
        {},
        ...[...state.map.tokens, ...state.map.barriers].map((t) =>
          h(
            "li",
            { key: t.id },
            // Pointed at, it is marked on the map, as an action's target is
            h(
              "button",
              {
                type: "button",
                onclick: () => {
                  session.mapChosen = t.id;
                  state.focused = t.id;
                  render();
                },
                ...pointing({ inputs: { named: { kind: "entity", value: t.id } } }),
              },
              t.name,
            ),
          )
        ),
      ),
    ),
  ];
}

/** A ping heard. One for the GM's own windows is Show on map, pressed in a
 * window with no map, in this browser or another: each window of theirs with
 * one shows the place. */
function heardPing(ping) {
  if (!ping.gm) {
    pinged(ping);
  } else if (state.map && !displayed(session)) {
    showPlace(ping);
  }
}

/** Show on map, in any window of the GM's: a window with a map shows the
 * note's place on it, opening the note's map first if it is another; one
 * with no map, such as a window of the Log alone, asks the GM's windows
 * which have one to, by the server, as one may be in another browser (see
 * Reminders in docs/page/maps.md). */
async function showReminder(note) {
  if (state.map && !displayed(session)) {
    showPlace(note);
    return;
  }
  try {
    await fromServer(`/maps/${note.map}/pings`, { method: "POST", body: { at: note.at, view: true, gm: true } });
  } catch (error) {
    problem(error.message);
  }
}

/** Centres the map shown on a place of its own, or opens the map it is on
 * and centres that as it is drawn. */
function showPlace({ map, at }) {
  if (state.map.id === map) {
    pinged({ map, at, view: true });
    return;
  }
  state.showing = { map, at };
  session.mapId = map;
  view.adjusted = false;
  refresh();
}

/** The command a note offers (see `remind` in docs/dsl/effects.md), opened as a
 * table's Roll opens its own: on those the note names, for the GM to answer.
 * It is the GM's to decide on first, as an omen is, so Secret is ticked to
 * begin with, which the GM may untick, and it is titled as the note's button
 * is, not by the command's label and the one it is run on. */
async function runReminded(command) {
  try {
    const offered = (await request("/commands")).commands.find((c) => c.command === command.name);
    if (!offered) {
      problem(`${command.label} is not offered now.`);
      return;
    }
    commandsFor(session.table, { command: offered, on: command.on, secret: true, title: command.label });
  } catch (error) {
    problem(error.message);
  }
}

/** The GM's notes, oldest first (see Reminders change nothing in
 * docs/engine/maps.md). */
function remindersPanel() {
  const notes = session.reminders ?? [];
  const away = leaverCards();
  if (notes.length === 0 && away.length === 0) {
    return null;
  }
  return h(
    "section",
    { className: "view-panel map-reminders" },
    h("h3", {}, `Reminders (${notes.length + away.length})`),
    ...away,
    ...notes.map((note) => h(
      "div",
      { className: "map-reminder", key: note.id },
      note.title
        ? h("p", { className: "map-reminder-title" }, [note.title, note.when && `${note.when}.`].filter(Boolean).join(" "))
        : null,
      h("p", {}, note.note),
      h(
        "div",
        { className: "buttons" },
        note.command
          ? hbutton(note.command.label, () => runReminded(note.command), "small")
          : null,
        note.at ? hbutton("Show on map", () => showReminder(note)) : null,
        hbutton("Done", () => finish(() => fromServer(`/reminders/${note.id}`, {
          method: "POST",
          body: { kind: "done" },
        }))),
        note.trigger
          ? hbutton("Remind me again", () => finish(() => fromServer(`/reminders/${note.id}`, {
            method: "POST",
            body: { kind: "again" },
          })))
          : null,
      ),
    )),
  );
}

/** Pans the GM's map, as little as it takes, so each of `ids` which stands
 * on it is in sight: within the stage, the window, and above `foot`, the top
 * of To hand, held over the map's foot. The first is kept in sight before the
 * rest, where not all can be. Only as who they are, where they stand or the
 * foot changes, so the GM's own panning is not undone; and only with Select
 * in hand, nothing held, as a design tool works at a place on the map which
 * must not move under it (see To hand in PAGE.md). */
function keepInSight(ids, foot) {
  // Not before a map just opened is fitted: panning the old view first would
  // count as the GM's own, and the fit would never come
  if (!state.map || !state.parts || !state.shape || state.tool !== "select" || state.press || state.fitDue) {
    return;
  }
  const standing = ids.map((id) => state.map.tokens.find((t) => t.id === id && t.at)).filter(Boolean);
  const key = JSON.stringify([state.map.id, Math.round(foot), standing.map((t) => [t.id, t.at])]);
  if (key === state.sightKey) {
    return;
  }
  state.sightKey = key;
  const stage = state.parts.stage.getBoundingClientRect();
  const top = Math.max(stage.top, 0);
  const bottom = Math.min(stage.bottom, window.innerHeight, foot);
  // Half a cell and a little more around the token's middle
  const room = ((state.shape.unitWidth ?? CELL) / 2) * view.k + 8;
  if (bottom - top < 4 * room || stage.width < 4 * room) {
    return;
  }
  let dx = 0;
  let dy = 0;
  for (const token of [...standing].reverse()) {
    const { x, y } = state.shape.centre(token.at);
    const sx = stage.left + view.x + x * view.k + dx;
    const sy = stage.top + view.y + y * view.k + dy;
    if (sy + room > bottom) {
      dy -= sy + room - bottom;
    } else if (sy - room < top) {
      dy += top - (sy - room);
    }
    if (sx + room > stage.right) {
      dx -= sx + room - stage.right;
    } else if (sx - room < stage.left) {
      dx += stage.left - (sx - room);
    }
  }
  if (dx !== 0 || dy !== 0) {
    view.x += dx;
    view.y += dy;
    view.adjusted = true;
    showView();
  }
}

export const MapPanel = {
  element,
  /** An answer's points as pairs, as the panel and the encounter builder
   * draw them, and a body's as the API takes them. */
  points,
  sendable,
  /** How a grid is drawn, as this panel draws it, for the encounter
   * builder's map (see The builder in MVP44.md). */
  shapeOf,
  update,
  read,
  keep,
  moved,
  pinged: heardPing,
  aim,
  pointing,
  sidePanels,
  remindersPanel,
  openMaps,
  pointerInHand,
  /** Whether a redraw of the page must wait, as taking the map out of the
   * page even for a moment would drop the pointer: only for a press really
   * dragging, which has been heard of lately (see `HOLD_MS`). */
  dragging: () => state.press?.dragging === true && Date.now() - (state.heardAt ?? 0) < HOLD_MS,
  /** Lets go of a press whose release was never heard, as one cancelled. */
  letGo: () => cancelled({ letGo: true }),
  /** Whether a press which is a drag is in hand, however long it has been. */
  pressing: () => state.press?.dragging === true,
  HOLD_MS,
  shown: () => state.map != null,
  /** How many are in the tray, Off Map or not placed, for the GM. */
  trayCount: () => (session?.gm ? (state.map?.tray ?? []).length : 0),
  /** Brings the tray into sight above To hand, and its first chip has the
   * focus, to be dragged onto the map; whether there was a tray to show. */
  showTray() {
    const tray = state.parts?.tray;
    if (!tray || tray.hidden) {
      return false;
    }
    // The page has the room for it to scroll to only while it is asked for:
    // at rest it is as long as the window, and never scrolls (see The map's
    // frame in docs/page/gm-screen.md)
    document.body.classList.add("tray-asked");
    tray.scrollIntoView({ block: "end" });
    tray.querySelector(".map-chip")?.focus({ preventScroll: true });
    const done = () => {
      if (window.scrollY < 1 || tray.hidden || !tray.isConnected) {
        document.body.classList.remove("tray-asked");
        removeEventListener("scroll", done);
      }
    };
    addEventListener("scroll", done, { passive: true });
    return true;
  },
  keepInSight,
  /** The ids of those the map shown says are down, e.g. at 0 hit points. */
  downIds: () => (state.map?.tokens ?? []).filter((t) => t.down).map((t) => t.id),
  /** Shows or hides the numbers which tell things of one name apart:
   * `numbered` is the summary's, each name with its plain form. */
  numbers(hidden, numbered) {
    const plain = new Map((numbered ?? []).map((n) => [n.name, n.plain]));
    const same = hidden === state.numbers.hidden
      && plain.size === state.numbers.plain.size
      && [...plain].every(([name, p]) => state.numbers.plain.get(name) === p);
    state.numbers = { hidden, plain };
    if (!same && state.map) {
      state.drawnText = null;
      draw(false);
    }
  },
  /** Centres the map on entity `id` and pings it, if it stands on the map
   * shown; whether it did. */
  locate(id) {
    const token = state.map?.tokens.find((t) => t.id === id && t.at);
    if (!token) {
      return false;
    }
    pinged({ map: state.map.id, at: token.at, view: true });
    return true;
  },
  /** Puts `node` in the map's heading, or nothing there. */
  out(node) {
    state.parts?.outBox.replaceChildren(...(node ? [node] : []));
  },
  /** Sees the map as a character, as a table display does, or as the GM. */
  lookAs(id) {
    state.seeAs = id;
    state.drawnFog = null;
  },
  folded: () => !state.foldedOpen,
  /** The sheet of actions has come over a phone's map: see `clearOfSheet`. */
  sheetCame: clearOfSheet,
};
