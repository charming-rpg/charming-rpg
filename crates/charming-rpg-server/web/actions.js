// A world's actions and asks: reading it again, acting, choosing inputs, answering,
// time, turns, restarting and the next chapter.
import { api, app, ask, button, dialog, el, noted, session, withdrawAsk } from "./app.js";
import { closeThen, focusFirst, lines, readSheet, rereadDialog, show } from "./dialogs.js";
import { field, select } from "./entities.js";
import { focusUp } from "./fights.js";
import { decidedFirst, hearMissed } from "./listen.js";
import { MapPanel } from "./map.js";
import { begin } from "./measure.js";
import { Media } from "./media.js";
import { Picker } from "./picker.js";
import { render } from "./play.js";
import { account } from "./signin.js";
import { notesList } from "./safety.js";
import { needed, noteLeavers, readTable } from "./table.js";
import { viewOf } from "./windows.js";
import { info, problem, request, shutOut } from "./world.js";
import { proseNodes } from "./prose.js";
import { h, hbutton } from "./vdom.js";
import { possessive } from "./words.js";

/** Whether an action is greyed as used up: its cost is short ("Actions: needs
 * 1, has 0"), or it has no uses left. Others, as one of a character who
 * cannot act, are said as they are. */
export function usedUp(option) {
  const why = option.unavailable;
  return why != null && (/^(Needs .*|.+: needs \d+), has \d+$/.test(why) || why.endsWith(" has no uses left"));
}

/** Actions used up fold into one line with their count when there are this
 * many, so the ones to hand are not lost among them. */
export const MANY_UNAVAILABLE = 3;

/** The buttons of the actions which are used up, `unavailable`, as a fold
 * with their count, or as they are when there are few. `key` tells this
 * list's fold from another's. */
export function unavailableFold(unavailable, key) {
  if (unavailable.length < MANY_UNAVAILABLE) {
    return unavailable;
  }
  return [
    h(
      "details",
      { className: "cannot-act used-up", key: `unavailable:${key}` },
      h("summary", {}, `${unavailable.length} used up`),
      ...unavailable,
    ),
  ];
}

/** Whether a player signed in has sent the level due to their seat to the
 * GM, which waits for it: one of their drafts is an edit in this world, sent. */
async function levelWaiting(reading, summary) {
  if (reading.gm || reading.token || !account || !(summary.levels_due ?? []).includes(summary.player)) {
    return false;
  }
  const { drafts } = await api("/drafts", null).catch(() => ({ drafts: [] }));
  return drafts.some((d) => d.requested && d.world === reading.world);
}

/** Reads the world again: the summary first, so a change made between the
 * two requests is newer than what has been seen, and is shown when its
 * notice comes. */
export async function refresh() {
  // A notice which comes after the player has left the world, e.g. for a
  // level's steps, has nothing to refresh
  if (!session) {
    return;
  }
  // Nothing to show until a character is chosen (see `people`), but the
  // answer to an offer, or a seat given, is read as it is told: a player with
  // no seat has the world's stream open, and a notice which comes is read.
  if (session.summary.player == null) {
    const waiting = session;
    try {
      const summary = await request("");
      if (waiting !== session) {
        return;
      }
      waiting.summary = summary;
    } catch {
      // As it was: the next notice reads again.
    }
    if (waiting.summary.player == null) {
      return render();
    }
  }
  const reading = session;
  const turn = ++reading.refreshes;
  try {
    const summary = await request("");
    // The seat given up since, as a character taken back, or freed by the
    // GM, says so on the Timeline: nothing to read as a character.
    if (!reading.gm && summary.player == null) {
      if (turn !== reading.refreshes || reading !== session) {
        return;
      }
      reading.summary = summary;
      withdrawPassedEnd(reading, summary);
      // What the seat showed goes with it
      reading.play = { panels: [], errors: [] };
      reading.changed = null;
      return render();
    }
    // As the turn passes to a creature, the GM's chosen one is it, so its
    // actions are to hand, and as the turns start, whoever was chosen
    // before (see The GM's table on the page in docs/page/gm-screen.md); not as the world
    // is first read, which says nothing of what the GM chose. `null` is a
    // slot hidden from the order, `undefined` no turns.
    const up = reading.gm && summary.turns ? summary.turns.slots[summary.turns.current] ?? null : undefined;
    if (up !== undefined && up != null && reading.upRead && up !== reading.upWas) {
      reading.chosen = up;
      reading.followed = up;
    }
    // When the round ends nobody is up, so the creature chosen as the turn
    // passed to it is let go, with its actions, unless the GM chose another
    // since (see To hand in PAGE.md)
    if (summary.turns && summary.turns.current >= summary.turns.order.length && reading.followed != null) {
      if (reading.chosen === reading.followed) {
        reading.chosen = null;
      }
      reading.followed = null;
    }
    reading.upWas = up;
    reading.upRead = true;
    // The rest is read together, as none waits on another but the map, which
    // is drawn from the play and the table. What is shown is set once all are
    // read, so it does not depend on which came first.
    // A GM has the whole table, not one character's screen.
    const playing = reading.gm ? reading.play : request("/views/play");
    const tabling = reading.gm ? readTable(reading) : null;
    // A GM's window without the map, or time, which shows its reminders,
    // reads none. A read which fails keeps the map shown, `undefined`, so
    // the map does not leave the page until it can be read again.
    const mapping = (reading.gm ? needed(reading, "map") : reading.panels.includes("map"))
      ? Promise.all([playing, tabling]).then(([p, t]) => MapPanel.read(reading, p, t)).catch(() => undefined)
      : null;
    // The action modifiers the player can choose, and their actions as
    // those chosen change them (see Action modifiers in docs/dsl/actions.md).
    const chosen = reading.with ?? [];
    const [play, table, , asksRead, requestsRead, map, sheetRead, changing, turnFormsRead, levelSent, ownRead, remindersRead] = await Promise.all([
      playing,
      tabling,
      // Pictures, portraits and sound, read with the rest (see Assets in a world in docs/server/api-server.md)
      Media.read(reading),
      // What is asked of the player, or everything asked, for the GM (see
      // Asks in docs/dsl/asks.md).
      summary.asks ? request("/asks") : { open: [] },
      // What players have asked the GM to ask them (see Asks a player may ask for in PAGE.md)
      summary.ask_requests ? request("/asks/requests").catch(() => ({ requests: [] })) : { requests: [] },
      mapping,
      // The sheet, in a player's window of its own (see A player's windows
      // in docs/page/playing.md); kept as it was if it cannot be read now.
      !reading.gm && reading.panels.includes("sheet") ? readSheet().catch(() => undefined) : null,
      reading.gm || summary.watching
        ? null
        : request(chosen.length ? `/actions?with=${chosen.map(encodeURIComponent).join(",")}` : "/actions")
          .catch(() => null),
      // A player's tracker: each slot by its entity's line, as they may see
      // it (see Turns for players in docs/page/playing.md); the names alone without
      !reading.gm && summary.turns ? request("/forms/turns").catch(() => ({ forms: [] })) : { forms: [] },
      // Whether the player's level is sent to the GM, and waiting, so the
      // banner stops offering it (see Levels on the page in docs/page/editing-a-character.md)
      levelWaiting(reading, summary),
      // A player's own characters, as their sheet draws a line, where there
      // is no fight to give it (see Their own line in Turns for players in docs/page/playing.md)
      ownLinesRead(reading, summary),
      // The GM's reminders, in every window of theirs: a window with no map
      // reads them itself (the map's read has them, with the rest of what the
      // map shows)
      reading.gm && !mapping ? request("/reminders").catch(() => undefined) : undefined,
    ]);
    const asks = asksRead.open;
    const turnForms = turnFormsRead.forms;
    // A later read has overtaken this one, or the player has left.
    if (turn !== reading.refreshes || reading !== session) {
      return;
    }
    reading.summary = summary;
    withdrawPassedEnd(reading, summary);
    // Time this player asked for is answered once none waits: one the GM
    // holds still waits, held (see `heard` in listen.js)
    if (!summary.time_request) {
      reading.askedTime = false;
    }
    // Only a reading begun after the choice can say no throw waits for it:
    // one begun before, for a notice, is of the world before the action
    if (!summary.prompt?.dice?.length && turn > reading.doingFrom) {
      reading.doing = null;
    }
    reading.turnForms = turnForms;
    reading.ownForms = ownRead;
    reading.levelSent = levelSent;
    reading.shown = Math.max(reading.shown, summary.last_entry);
    reading.play = play;
    reading.table = table;
    if (table) {
      reading.chosen = table.chosen?.id ?? null;
      // The selection is the page's own, and keeps only what is still there.
      const there = new Set(table.entities.map((e) => e.id));
      reading.selected = new Set([...(reading.selected ?? [])].filter((id) => there.has(id)));
    }
    reading.asks = asks;
    reading.askRequests = requestsRead.requests;
    reading.askOffers = changing?.ask_offers ?? [];
    reading.modifiers = changing?.modifiers ?? [];
    reading.with = chosen.filter((w) => reading.modifiers.some((m) => m.name === w));
    reading.changed = reading.with.length ? changing?.actions ?? [] : null;
    if (map !== undefined) {
      reading.map = map ? MapPanel.keep(reading, map) : null;
    }
    if (remindersRead) {
      reading.reminders = remindersRead.reminders;
    }
    if (reading.gm && map !== undefined) {
      noteLeavers(reading, table);
    }
    if (sheetRead !== undefined) {
      reading.sheet = sheetRead;
    }
    // A window of its own says which map it shows, to be kept.
    if (reading.window && reading.followed && reading.toldMap !== reading.mapId) {
      reading.toldMap = reading.mapId;
      reading.followed.shows(viewOf(reading));
    }
  } catch (e) {
    if (reading !== session) {
      return;
    }
    if (e.status === 401 || e.status === 403 || e.status === 404) {
      return shutOut(e);
    }
    problem(e.message);
  }
  // What another's notice or the GM changes may take the action which has
  // focus from the list too, and the focus with it: it is kept as after an
  // action of one's own, though the panel is left where it is
  const held = reading.gm ? null : inHand();
  render();
  if (held) {
    keepFocus(held);
  }
  await rereadDialog();
}

/** Sends something which changes the world, and shows what came of it. A
 * refused one changes nothing, and says why. Its wait is measured as
 * `kind`, an action or a move (see `measure.js`). */
export async function act(send, kind = "action", held = inHand()) {
  const done = begin(kind);
  session.busy = true;
  session.message = null;
  const before = logLines();
  const waitedBefore = session.summary?.time_request?.text ?? null;
  // What the player had in hand, to be in hand again: a button disabled as
  // the world is read loses it, and the page is then left at the top. An
  // action which asked in a box first (`chooseInputs`) says what was in hand
  // when it was taken, as the box's own button is not what to go back to
  render();
  let accepted = false;
  try {
    const outcome = await send();
    if (outcome.kind === "rejected" || outcome.kind === "halted") {
      problem(outcome.reason);
    } else {
      // Accepted, with a long stretch of time passing after it, which the
      // banner tells as it goes (see Time passing in docs/engine/time.md)
      accepted = outcome.kind === "accepted" || outcome.kind === "passing";
    }
  } catch (e) {
    problem(e.message);
  }
  const acting = session;
  if (acting) {
    // Readings begun before the answer may be of the world before it
    acting.doingFrom = acting.refreshes;
    await refresh();
    // What it did is said as its own result, so a notice of it is not news
    acting.told = Math.max(acting.told ?? 0, acting.shown);
    // A player's own result, said where they acted as well as in the Log,
    // which a phone keeps folded away (see Playing in docs/page/playing.md)
    // Time asked for by this player's own action is theirs to hear the answer
    // to, as is another's which their action added to (`yours`: the request
    // names their character among those who asked); another's alone is not
    // (see Playing in docs/page/playing.md)
    const waitingNow = acting.summary?.time_request?.text ?? null;
    const added = acting.summary?.time_request?.yours === true;
    if (accepted && !acting.gm && waitingNow !== null && (waitingNow !== waitedBefore || added)) {
      acting.askedTime = true;
    }
    if (accepted && !acting.gm && acting === session && !session.message) {
      // Whose turn it is now says nothing of what the action did, and is
      // untrue as soon as the turn passes, while this stays: the Turns panel
      // has it, and each turn the Log's lines say it as it comes
      const said = newLines(before, logLines()).filter((l) => !/'s? turn\.$/.test(l));
      if (said.length) {
        // What it decided before how it was worked out, as two lines show only
        // the first of it
        info(decidedFirst(said).join(" "));
        // Kept, with what comes meanwhile after it, until put away
        session.message.own = session.message.text;
      }
    }
    acting.busy = false;
    render();
    returnTo(held);
    done();
    hearMissed(acting);
  }
}

/** What has focus, if it is an action's button, where it is in the side
 * panel and how far the panel is scrolled, to put them back after the action
 * (see Playing in docs/page/playing.md). */
function inHand() {
  const now = document.activeElement;
  const panel = scroller();
  const action = now?.dataset?.action ?? null;
  return {
    action,
    // The GM's actions to hand, which take focus where the button has gone
    frame: now?.closest?.(".to-hand-acts") ?? null,
    scrolling: panel,
    panel: panel.scrollTop,
    // How far below the panel's top the button was, to keep it there
    below: action !== null ? now.getBoundingClientRect().top - topOf(panel) : null,
  };
}

/** What scrolls the actions: a phone's sheet of them, the side panel where
 * it has a height of its own, else the page. */
function scroller() {
  const sheet = app.querySelector(".actions-sheet.open");
  if (sheet) {
    return sheet;
  }
  const panel = app.querySelector(".map-side");
  return panel && panel.scrollHeight > panel.clientHeight ? panel : document.scrollingElement;
}

/** Where a scroller's view begins on the screen. */
function topOf(scrolling) {
  return scrolling === document.scrollingElement ? 0 : scrolling.getBoundingClientRect().top;
}

/** Whether focus is lost, or on another action than the one held: a button
 * kept as the list changes may be a different action at the same place. */
function strayed(held) {
  const now = document.activeElement;
  if (now === document.body || now === null) {
    return true;
  }
  const action = now.dataset?.action;
  return action !== undefined && action !== held.action;
}

/** Where focus goes when the action it was on is no longer where it was:
 * back on the same action, if it is still offered, else on the Actions list
 * as a whole, which does nothing on Enter, and never on another action's
 * button, whatever has come to be where the one used was. Only where focus
 * was on an action, and is lost or is on another (a button kept as the list
 * changes may be a different action at the same place). */
function keepFocus(held) {
  if (held.action === null || !strayed(held)) {
    return;
  }
  const same = [...app.querySelectorAll("[data-action]")].find((n) => n.dataset.action === held.action && !n.disabled);
  const heading = app.querySelector("section.actions") ?? (held.frame?.isConnected ? held.frame : null);
  same?.focus({ preventScroll: true });
  // Not there, or folded away where it cannot take focus
  if (document.activeElement !== same && heading) {
    heading.tabIndex = -1;
    heading.focus({ preventScroll: true });
  }
}

/** Puts back what `inHand` found: focus (see `keepFocus`), and the side
 * panel as far scrolled as it was, or, with the button still there, as far
 * as keeps it where it was, as actions which came above it moved it. */
function returnTo(held) {
  // The one which scrolled before, if it is still drawn, as the new list may be taller
  const panel = held.scrolling.isConnected ? held.scrolling : scroller();
  keepFocus(held);
  const kept = document.activeElement;
  const list = app.querySelector("section.actions");
  if (held.below !== null && kept?.dataset?.action === held.action) {
    panel.scrollTop += kept.getBoundingClientRect().top - topOf(panel) - held.below;
  } else if (held.action !== null && kept === list && list.getBoundingClientRect().top < topOf(panel)) {
    // The button used has gone, and what was above it, as a budget spent
    // takes its heading: the list from its top, where what can be done now
    // begins, not whatever has come to where the button was. A line held at
    // the top of the panel, a phone's own line or the turn order's card, is
    // left above it
    const stuck = panel.querySelector(":scope > .own-lines, :scope > .play-panel[data-panel='turns']")?.offsetHeight ?? 0;
    panel.scrollTop += list.getBoundingClientRect().top - topOf(panel) - stuck;
  } else if (panel.scrollTop !== held.panel) {
    panel.scrollTop = held.panel;
  }
  // On their own turn, the card saying so, with End turn, stays in sight
  showTurnCard();
}

/** On a player's own turn, scrolls what holds the Turn order card, if it is
 * above the top of its view, to bring the card's top to it: the card says it
 * is their turn, with their hit points and End turn (see Turns for players
 * in docs/page/playing.md). Kept to the turn coming and the player's own actions: what
 * arrives meanwhile never moves the column. */
export function showTurnCard(arriving = false) {
  const card = app.querySelector(".turn-order.theirs");
  if (!card || session?.gm) {
    return;
  }
  const panel = scroller();
  // As the turn comes, the column is left where it was read, and the card
  // held at its top would have the actions above it, out of sight: they are
  // brought to just under the card (Turns for players in docs/page/playing.md)
  const list = arriving ? app.querySelector("section.actions") : null;
  if (list?.checkVisibility() && !app.querySelector(".actions-sheet.open")) {
    const stuck = panel.querySelector(":scope > .play-panel[data-panel='turns']")?.offsetHeight ?? 0;
    const off = list.getBoundingClientRect().top - topOf(panel) - stuck;
    if (off < 0 || off > stuck) {
      panel.scrollTop += off;
    }
    return;
  }
  const gap = card.getBoundingClientRect().top - topOf(panel);
  if (gap < 0) {
    panel.scrollTop += gap;
  }
}

/** Focus, lost as the button which had it went, as End turn goes as the turn
 * does, is put on the player's actions, to go on from there: the list, or
 * on a phone with the sheet of them shut, the dock's Actions. */
export function focusActions() {
  if (!session || session.gm || (document.activeElement !== document.body && document.activeElement !== null)) {
    return;
  }
  const list = app.querySelector("section.actions");
  if (list?.checkVisibility()) {
    list.tabIndex = -1;
    list.focus({ preventScroll: true });
  } else {
    app.querySelector(".turn-dock .dock-actions")?.focus({ preventScroll: true });
  }
}

/** The forms, in the line the sheet draws, of the characters a player has in
 * the world, for their own line on screen outside a fight; in one, the turn
 * order's forms give it. Nothing for the GM, or a player with none, and
 * what it cannot read is left out. */
async function ownLinesRead(reading, summary) {
  const own = [summary.player, ...(summary.commands ?? [])].filter((id) => id != null);
  if (reading.gm || summary.turns || own.length === 0) {
    return [];
  }
  const read = await request(`/forms/chosen?entities=${own.join(",")}`).catch(() => ({ forms: [] }));
  // In the order they are listed, as the turn order's is the order of the slots
  return own.flatMap((id) => read.forms.filter((f) => f.subject === id));
}

/** The Log's lines as the page holds them, for a player. */
function logLines() {
  return session?.play?.panels.find((c) => c.kind === "log")?.lines ?? [];
}

/** The lines of `after` which came after `before`'s last, or all of them if
 * it is not there, as the log panel shows only its newest. */
function newLines(before, after) {
  const last = before[before.length - 1];
  const at = last === undefined ? -1 : after.lastIndexOf(last);
  return at === -1 && last !== undefined ? after.slice(-3) : after.slice(at + 1);
}

/** What the player is doing, which a throw of their own dice it stops at
 * says it is for, kept until a reading begun after it shows no throw
 * waiting (see `refresh`). */
export function nowDoing(text) {
  session.doing = text;
  session.doingFrom = session.refreshes;
}

/** Asks the question the game puts before options are taken, one for each
 * option which has one (see `option_ask` in DSL.md), in a box of its own. No
 * if any is answered no, and nothing is taken. */
export async function sure(...options) {
  for (const o of options) {
    if (o.ask && !(await ask(o.ask, "Yes", "Cancel", { title: "Are you sure?" }))) {
      return false;
    }
  }
  return true;
}

export async function take(option, character) {
  if (session.summary.ended) {
    problem("The scenario has ended.");
    return render();
  }
  if (option.ask && !(await sure(option))) {
    return;
  }
  unchange(option);
  // What it spends of the turn, so the list keeps those actions in place
  // as they are spent (see `groupedActions`)
  for (const cost of option.costs ?? []) {
    if (cost.turn !== undefined && cost.turn !== null) {
      (session.actionsKept ??= { who: null, keys: new Set(), places: new Set() }).places.add(cost.turn);
    }
  }
  nowDoing(`For: ${option.label}`);
  // Chosen from lists, one after another (see Several inputs in docs/dsl/actions.md), as
  // are two places, such as a wall's start and end, in the order written
  const wants = Object.values(option.wants ?? {});
  if (wants.some((w) => w.kind === "choose") || wants.length > 1) {
    return chooseInputs(option, character);
  }
  // Those come from the map (see Actions on the map in docs/page/maps.md).
  const wanted = Object.values(option.wants ?? {})[0]?.kind;
  if (wanted) {
    if (!MapPanel.aim(option, character)) {
      info(`${option.label} asks for a ${wanted} on the map, and there is none here.`);
      render();
    }
    return;
  }
  act(() =>
    request("/actions", {
      method: "POST",
      body: { action: option.action, inputs: option.inputs, ...actorOf(option) },
    })
  );
}

/** Taking an action changed by modifiers turns them off (see Action
 *  modifiers on the page in docs/page/playing.md). */
function unchange(option) {
  if (option.inputs?.with) {
    session.with = [];
  }
}

/** The action modifiers a player can choose, a row of switches for each
 *  group, e.g. "Metamagic: Distant Spell · Quickened Spell". Turning one on
 *  lists the actions it changes, and turns off another of its group (see
 *  Action modifiers on the page in docs/page/playing.md). */
export function modifierRows() {
  const modifiers = session.modifiers ?? [];
  const groups = [...new Set(modifiers.map((m) => m.group))];
  return groups.map((group) =>
    h(
      "div",
      { className: "modifiers", role: "group", "aria-label": group },
      h("span", {}, `${group}:`),
      ...modifiers.filter((m) => m.group === group).map((m) => {
        const on = (session.with ?? []).includes(m.name);
        return h(
          "button",
          {
            key: m.name,
            type: "button",
            className: on ? "modifier on" : "modifier",
            "aria-pressed": String(on),
            disabled: session.busy,
            onclick: () => {
              const others = (session.with ?? []).filter((w) => modifiers.find((o) => o.name === w)?.group !== group);
              session.with = on ? others : [...others, m.name];
              refresh();
            },
          },
          m.label,
        );
      }),
    )
  );
}

/** Who takes an action, if not the seat's own character: what it commands
 *  (see Commanded entities in docs/dsl/maps.md). */
function actorOf(option) {
  return option.actor ? { actor: option.actor } : {};
}

/** Asks for an action's inputs one after another, as the server gives the
 *  next and its options, then takes it (see Several inputs in docs/dsl/actions.md). */
async function chooseInputs(option, character) {
  const inputs = { ...option.inputs };
  // The button taken, before the box takes the focus: its group of options
  // is shut as it is taken, so the box closing gives the focus back to
  // nothing, and what follows is found by where it was
  const held = inHand();
  const ask = async () => {
    let choosing;
    try {
      choosing = await request("/actions/choices", {
        method: "POST",
        character,
        body: { action: option.action, inputs, ...actorOf(option) },
      });
    } catch (e) {
      problem(e.message);
      return render();
    }
    const next = choosing.next;
    if (!next) {
      dialog.close();
      return act(() =>
        request("/actions", { method: "POST", character, body: { action: option.action, inputs, ...actorOf(option) } }), "action", held);
    }
    if (next.kind !== "choose") {
      // A place on the map is asked for on the map, with what is chosen so
      // far, and then the next, if there is one
      dialog.close();
      const aimed = {
        ...option,
        inputs: { ...inputs },
        wants: { [next.name]: { kind: next.kind, asks: next.asks } },
        chosen: (given) => {
          inputs[next.name] = given;
          return ask();
        },
      };
      if (!MapPanel.aim(aimed, character)) {
        info(`${choosing.label} asks for a ${next.kind} on the map, and there is none here.`);
        render();
      }
      return;
    }
    const pick = (input) => {
      inputs[next.name] = input;
      ask();
    };
    nowDoing(`For: ${choosing.label}`);
    show(choosing.label, ...inputStep(next, choosing.unavailable, pick));
    focusFirst();
  };
  await ask();
}

/** One input's question and options: a button for each, or with several, a
 *  box or a number beside each and a button to go on when enough are chosen.
 *  More than eight are a picker, to find one by its name (see Pickers in
 *  docs/page/module.md). */
export function inputStep(next, unavailable, pick) {
  const why = unavailable ? el("p", { className: "said error", role: "alert" }, unavailable) : null;
  const cancel = button("Cancel", () => dialog.close());
  const several = next.count != null || next.min != null || next.max != null;
  const long = next.options.length > 8;
  const items = () => next.options.map((o, i) => ({ id: String(i), label: o.label, note: o.note }));
  // An option the game asks about is asked before it is taken
  const pickOne = async (o) => {
    if (await sure(o)) {
      pick(o.input);
    }
  };
  if (!several) {
    const choices = long
      ? Picker.picker({ label: "Choices", items: items(), onPick: (item) => pickOne(next.options[Number(item.id)]) }).node
      : el("div", { className: "buttons choices" }, ...next.options.map((o) => noted(button(o.label, () => pickOne(o)), o)));
    return [
      el("p", {}, next.label),
      why,
      choices,
      el("div", { className: "buttons" }, cancel),
    ];
  }
  const [min, max] = next.count != null ? [next.count, next.count] : [next.min ?? 1, next.max ?? Infinity];
  const wanted = next.count != null ? `${next.count}` : max === Infinity ? `at least ${min}` : `${min} to ${max}`;
  const counted = el("p", { className: "list-label" });
  const go = el("button", { type: "submit", className: "main" }, "Choose");
  let chosen;
  let shown;
  const update = () => {
    const n = chosen().length;
    counted.textContent = `${n} of ${wanted} chosen`;
    go.disabled = n < min || n > max;
  };
  if (long) {
    const picker = Picker.picker({
      label: "Choices",
      items: items(),
      choose: { min, max, repeat: Boolean(next.repeat) },
      onChange: update,
    });
    chosen = () => picker.chosen().map((i) => next.options[Number(i)]);
    shown = [picker.node];
  } else {
    const controls = next.options.map(() =>
      next.repeat
        ? el("input", { type: "number", min: 0, value: 0, step: 1, inputMode: "numeric" })
        : el("input", { type: "checkbox" }));
    chosen = () => controls.flatMap((c, i) => {
      const times = next.repeat ? Math.max(0, Math.floor(Number(c.value) || 0)) : (c.checked ? 1 : 0);
      return Array(times).fill(next.options[i]);
    });
    controls.forEach((c) => c.addEventListener("input", update));
    shown = next.options.map((o, i) => noted(el("label", { className: "choice" }, controls[i], ` ${o.label}`), o));
  }
  update();
  return [
    el(
      "form",
      {
        className: "edit",
        onsubmit: async (event) => {
          event.preventDefault();
          const picked = chosen();
          if (!(await sure(...new Map(picked.map((o) => [o.ask, o])).values()))) {
            return;
          }
          // Several options of one input are a list (see Values and inputs
          // in docs/API.md)
          pick({ kind: "list", value: picked.map((o) => o.input) });
        },
      },
      el("p", {}, next.label),
      why,
      ...shown,
      long ? null : counted,
      el("div", { className: "buttons" }, go, cancel),
    ),
  ];
}

export function answer(yes) {
  const { id, inputs: wanted = [] } = session.summary.prompt;
  // A yes chooses for the reaction's inputs, each asked in turn as an
  // action's are (see A choice in a reaction in docs/engine/rolls.md)
  if (yes && wanted.length) {
    const inputs = {};
    const ask = (i) => {
      if (i === wanted.length) {
        dialog.close();
        return act(() => request("/prompt", { method: "POST", body: { prompt: id, yes, inputs } }));
      }
      show(session.summary.prompt.question, ...inputStep(wanted[i], null, (input) => {
        inputs[wanted[i].name] = input;
        ask(i + 1);
      }));
      focusFirst();
    };
    return ask(0);
  }
  act(() => request("/prompt", { method: "POST", body: { prompt: id, yes } }));
}

export function cancelPrompt() {
  const id = session.summary.prompt.id;
  act(() => request(`/prompt?prompt=${id}`, { method: "DELETE" }));
}

/** Answers a request for time, or passes time. More than a GM passes without
 *  being sure is asked about first, and sent again once the GM says so (see
 *  Time passing in docs/engine/time.md). */
export async function time(body) {
  await act(async () => {
    try {
      return await request("/time", { method: "POST", body });
    } catch (e) {
      const more = e.status === 409 && e.body?.not_sure;
      if (!more) {
        throw e;
      }
      if (!(await ask(`${more.text} would pass, which is more than the ${more.limit_text ?? more.limit} which pass at once without asking. Are you sure?`, "Pass the time", "Not yet"))) {
        return { kind: "declined" };
      }
      return request("/time", { method: "POST", body: { ...body, confirm: true } });
    }
  });
  // The GM's Approve or Hold goes with what it answered: focus is not lost
  if (session?.gm && document.activeElement === document.body) {
    focusUp();
  }
}

/** Withdraws an End turn question left open as the turn passed, the GM
 * ending it or time passing, as End turn would then end another's (see
 * `endTurn`). Read wherever a summary is taken in, a seated player's above
 * all: once, it was read only as a seat was given up. */
function withdrawPassedEnd(reading, summary) {
  if (reading.endAsked && (!summary.turns || `${summary.turns.current}:${summary.turns.who.join()}` !== reading.endAsked)) {
    reading.endAsked = null;
    withdrawAsk();
  }
}

/** Ends the player's turn. A turn of which nothing is used, every budget the
 * game fills as a turn starts still full, is asked about first, as a tap
 * meant for something else would lose it whole (see Turns for players in
 * docs/page/playing.md). */
export async function endTurn() {
  const unused = untouchedTurn();
  if (unused) {
    // The question is of this turn: once the turn has passed (the GM ended
    // it, or time did) it is no longer asked, as End turn then says it is not
    // their turn (see `refresh`)
    const asked = session;
    asked.endAsked = unused.turn;
    const yes = await ask(`Nothing of ${unused.whose} turn is used: ${unused.left}.`, "End turn", "Keep the turn", { title: `End ${unused.whose} turn?` });
    if (asked.endAsked === unused.turn) {
      asked.endAsked = null;
    }
    if (!yes) {
      return;
    }
  }
  await act(() => request("/turn", { method: "POST", body: { kind: "end" } }));
  focusActions();
}

/** The player's turn whose budgets are all as full as they fill: whose it
 * is, "Tamsin's", and the budgets in words, "Actions 1 of 1, Movement left
 * 30 of 30"; nothing if any is used, or the game counts none. */
function untouchedTurn() {
  const turns = session.summary?.turns;
  if (session.gm || !turns) {
    return null;
  }
  const now = (turns.left ?? []).filter((l) => turns.who.includes(l.entity));
  const counted = now.flatMap((l) => l.budgets.filter((b) => b.most !== undefined));
  if (counted.length === 0 || counted.some((b) => b.left !== b.most)) {
    return null;
  }
  const name = turns.order[turns.current];
  return {
    turn: `${turns.current}:${turns.who.join()}`,
    whose: name ? possessive(name) : "this",
    left: counted.map((b) => `${b.label} ${b.left} of ${b.most}`).join(", "),
  };
}

/** In a game whose turns are handed on, end the turn and choose who goes
 * next, of those yet to act this round: on your turn, or the GM's (see
 * Turns handed on in MVP36.md). */
export function handOnButton() {
  const { turns, player, watching } = session.summary;
  if (!turns?.handed_on || watching || (!session.gm && !turns.who.includes(player))) {
    return null;
  }
  const later = turns.slots
    .map((id, i) => [id, turns.order[i], i])
    .filter(([id, , i]) => id != null && i > turns.current);
  if (later.length === 0) {
    return null;
  }
  return hbutton("Hand on...", () => {
    const next = select(later.map(([id, name]) => [String(id), name]), String(later[0][0]));
    show(
      "Hand on your turn",
      el(
        "form",
        {
          className: "edit",
          onsubmit: (event) => {
            event.preventDefault();
            act(async () => {
              const ended = await request("/turn", { method: "POST", body: { kind: "end", next: Number(next.value) } });
              dialog.close();
              return ended;
            });
          },
        },
        field("Next", next),
        el("button", { type: "submit", className: "main" }, "Hand on"),
      ),
    );
    focusFirst();
  });
}

/** On your turn, go after a later slot instead (see The order of turns in docs/engine/turns.md). */
export function delayButton() {
  const { turns, player, watching } = session.summary;
  if (!turns || session.gm || watching || !turns.who.includes(player)) {
    return null;
  }
  const later = turns.slots
    .map((id, i) => [id, turns.order[i], i])
    .filter(([id, , i]) => id != null && i > turns.current);
  if (later.length === 0) {
    return null;
  }
  return hbutton("Delay...", () => {
    const after = select(later.map(([id, name]) => [String(id), name]), String(later[0][0]));
    show(
      "Delay your turn",
      el(
        "form",
        {
          className: "edit",
          onsubmit: (event) => {
            event.preventDefault();
            act(async () => {
              const delayed = await request("/turn", { method: "POST", body: { kind: "delay", after: Number(after.value) } });
              dialog.close();
              return delayed;
            });
          },
        },
        field("Go after", after),
        el("button", { type: "submit", className: "main" }, "Delay"),
      ),
    );
    focusFirst();
  });
}

/** On your turn, hold an action for something the game system lets you wait
 *  for (see Readied actions in docs/engine/turns.md). */
export function readyButton() {
  const { turns, player, watching } = session.summary;
  if (!turns || session.gm || watching || !turns.who.includes(player)) {
    return null;
  }
  // Opening the dialog changes nothing, so it is not an `act`: only taking
  // the action readied is
  return hbutton("Ready...", async () => {
    try {
      const [help, list] = await Promise.all([request("/turn"), request("/actions")]);
      const options = list.actions.filter((o) => o.unavailable == null && Object.keys(o.wants ?? {}).length === 0);
      if (help.ready.length === 0 || options.length === 0) {
        info("There is nothing to hold an action for.");
        return;
      }
      const action = select(options.map((o, i) => [String(i), o.note ? `${o.label} (${o.note})` : o.label]), "0");
      const ready = select(help.ready.map((r) => [r.ready, r.label]), help.ready[0].ready);
      show(
        "Ready an action",
        el(
          "form",
          {
            className: "edit",
            onsubmit: (event) => {
              event.preventDefault();
              const chosen = options[Number(action.value)];
              act(async () => {
                const held = await request("/turn", {
                  method: "POST",
                  body: { kind: "ready", action: chosen.action, inputs: chosen.inputs, ready: ready.value },
                });
                dialog.close();
                return held;
              });
            },
          },
          field("Action", action),
          field("Take it", ready),
          el("button", { type: "submit", className: "main" }, "Ready"),
        ),
      );
      focusFirst();
    } catch (e) {
      problem(e.message);
    }
  });
}

/** Ending the scenario, in the bar beside Next chapter while it has not
 * ended (see Endings in docs/dsl/scenarios.md). */
export function endScenarioButton() {
  if (!session.keeper || session.summary.ended) {
    return null;
  }
  return hbutton("End the scenario...", endScenario);
}

/** Starting or ending a session, in the GM's bar: Start session 1 in a
 * world in none, then End session 1..., Start session 2 and so on (see
 * Sessions in docs/engine/seats.md). */
export function sessionButton() {
  if (!session.keeper) {
    return null;
  }
  const now = session.summary.session;
  if (now?.open) {
    return hbutton(`End session ${now.number}...`, endSession);
  }
  // Once the scenario has ended nothing more is played in it: Next chapter
  // goes on, and there is no session to start (see Ending the scenario on
  // the page in docs/page/gm-screen.md)
  if (session.summary.ended) {
    return null;
  }
  const next = (now?.number ?? 0) + 1;
  return hbutton(`Start session ${next}`, () => startSession(next));
}

/** The GM starts the next session. Where the game or scenario asks something
 * as one starts, "Did the party rest since last time?", it is asked first,
 * each question with its answers and No, which is chosen to begin with, and
 * the party ticked: the session starts, then the command of each answer
 * chosen runs for those ticked, as the GM's own would. Nothing runs
 * unasked, and with nothing to ask the session starts at once (see Session
 * questions in DSL.md, and Sessions in docs/engine/seats.md). */
export async function startSession(next) {
  let read;
  try {
    read = await request("/session");
  } catch (e) {
    problem(e.message);
    return render();
  }
  // Who is here, from who has the world open now, for the GM to change in
  // Who is here... (see Attendance in docs/engine/seats.md)
  const attendance = (read.members ?? []).map((m) => ({ member: m.member, here: m.online ? "present" : "away" }));
  const starting = () => request("/session", { method: "POST", body: { kind: "start", attendance } });
  const questions = read.questions ?? [];
  if (questions.length === 0) {
    return act(starting);
  }
  const players = read.players ?? [];
  const asked = questions.map((q) => el(
    "fieldset",
    { className: "session-question" },
    el("legend", {}, q.text),
    ...q.answers.map((a) => el(
      "label",
      { className: "pick" },
      el("input", { type: "radio", name: `question-${q.question}`, value: a.answer }),
      " ",
      a.label,
    )),
    el("label", { className: "pick" }, el("input", { type: "radio", name: `question-${q.question}`, value: "", checked: true }), " No"),
  ));
  const party = el(
    "fieldset",
    { className: "session-question" },
    el("legend", {}, "For"),
    ...players.map((p) => el(
      "label",
      { className: "pick session-player" },
      el("input", { type: "checkbox", name: "party", value: String(p.character), checked: true }),
      " ",
      p.name,
    )),
    players.length ? null : el("p", { className: "hint" }, "No one is in a seat."),
  );
  show(
    `Start session ${next}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const form = event.target;
          const on = [...form.querySelectorAll("input[name=party]:checked")].map((i) => Number(i.value));
          act(async () => {
            let outcome = await starting();
            // Each answer chosen runs once the session has started, for those ticked
            for (const q of questions) {
              if (outcome.kind !== "accepted" || on.length === 0) {
                break;
              }
              const chosen = form.querySelector(`input[name="question-${q.question}"]:checked`)?.value;
              const answer = q.answers.find((a) => a.answer === chosen);
              if (answer) {
                outcome = await request("/commands", {
                  method: "POST",
                  body: { command: answer.command, on, values: {}, secret: false },
                });
              }
            }
            dialog.close();
            return outcome;
          });
        },
      },
      el("p", {}, "Nothing is run unless you answer. You can skip them all."),
      ...asked,
      party,
      el("button", { type: "submit", className: "main" }, `Start session ${next}`),
    ),
  );
}

/** A session's number and the day it started, "Session 12, 14 November
 * 2026", in the browser's own words for a date. */
export function sessionTitle(number, started) {
  if (!started) {
    return `Session ${number}`;
  }
  const day = new Date(started).toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" });
  return `Session ${number}, ${day}`;
}

/** Who is here, in one place, as the GM says: each player present, late
 * or away, with the seat they hold, and an away player's character played
 * by the GM, by another player who is here, or sitting the session out,
 * set aside until they come back; and the players with no seat yet, who
 * are given one in People. Taken from who had the world open as the
 * session started (see Attendance in docs/engine/seats.md). */
export async function whoIsHere() {
  let read;
  try {
    read = await request("/session");
  } catch (e) {
    problem(e.message);
    return render();
  }
  const kept = read.attendance;
  const number = kept?.session ?? read.session?.number ?? 0;
  const members = read.members ?? [];
  const said = (m) => kept?.people?.find((p) => p.member === m.member);
  const covered = (m) => {
    const c = said(m)?.covered;
    return c?.kind === "member" ? `member:${c.member}` : c?.kind ?? "";
  };
  const rows = members.map((m) => {
    const here = said(m)?.here ?? (m.online ? "present" : "away");
    const choice = (value, label) => el(
      "label",
      { className: "pick" },
      el("input", { type: "radio", name: `here-${m.member}`, value, checked: here === value }),
      " ",
      label,
    );
    const others = members.filter((o) => o.member !== m.member);
    const cover = m.seat
      ? el(
        "label",
        { className: "attend-cover" },
        `${m.character ?? m.seat}, while they are away: `,
        el(
          "select",
          { name: `cover-${m.member}` },
          el("option", { value: "", selected: covered(m) === "" }, "not said"),
          el("option", { value: "gm", selected: covered(m) === "gm" }, "played by the GM"),
          ...others.map((o) => el("option", { value: `member:${o.member}`, selected: covered(m) === `member:${o.member}` }, `played by ${o.name}`)),
          el("option", { value: "sat_out", selected: covered(m) === "sat_out" || m.aside }, "sits out, set aside"),
        ),
      )
      : el("p", { className: "hint" }, "No seat yet: add one for them in People, and they take it there.");
    return el(
      "fieldset",
      { className: "attend-member" },
      el("legend", {}, m.seat ? `${m.name}, playing ${m.character ?? m.seat}` : m.name),
      choice("present", "Here"),
      choice("late", "Late"),
      choice("away", "Away"),
      cover,
    );
  });
  // Who ran it, said where there is more than one GM to say it of
  const gms = read.gms ?? [];
  const ranBy = (g) => (kept?.ran ?? []).some((r) => r.member === g.member);
  const running = gms.length > 1
    ? el(
      "fieldset",
      { className: "attend-member attend-gms" },
      el("legend", {}, "Run by"),
      ...gms.map((g) => el(
        "label",
        { className: "pick" },
        el("input", { type: "checkbox", name: "ran", value: g.member, checked: ranBy(g) }),
        ` ${g.name}`,
      )),
    )
    : null;
  show(
    sessionTitle(number, kept?.started),
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const form = event.target;
          const ran = gms.length > 1 ? [...form.querySelectorAll('input[name="ran"]:checked')].map((i) => i.value) : undefined;
          const attendance = members.map((m) => {
            const here = form.querySelector(`input[name="here-${m.member}"]:checked`)?.value ?? "away";
            const chosen = form.querySelector(`select[name="cover-${m.member}"]`)?.value ?? "";
            const cover = chosen === "" ? undefined : chosen.startsWith("member:") ? { kind: "member", member: chosen.slice(7) } : { kind: chosen };
            return here === "away" && cover ? { member: m.member, here, covered: cover } : { member: m.member, here };
          });
          act(async () => {
            let outcome = await request("/session", { method: "POST", body: { kind: "attendance", session: number, attendance, ran } });
            // A seat sitting the session out is set aside, and one whose
            // player is here again is brought back (see A seat set aside
            // in docs/engine/seats.md)
            for (const m of members.filter((m) => m.seat)) {
              const entry = attendance.find((a) => a.member === m.member);
              const out = entry.here === "away" && entry.covered?.kind === "sat_out";
              const change = out && !m.aside ? "aside" : !out && m.aside && entry.here !== "away" ? "back" : null;
              if (outcome.kind === "accepted" && change) {
                outcome = await request("/edits", { method: "POST", body: { kind: "seat", entity: m.seat, change } });
              }
            }
            dialog.close();
            return outcome;
          });
        },
      },
      el("p", {}, "Who came to this session, and who plays the seat of each player away. It is kept with the world, for the record and for the game's rules."),
      members.length ? null : el("p", { className: "hint" }, "Nobody but the GM is a member of this world."),
      ...rows,
      running,
      el("button", { type: "submit", className: "main" }, "Save who is here"),
    ),
  );
}

/** The GM records a session played away from Charming, for the record and
 * the count: its date, who came, which character played, and which GM ran
 * it where there is more than one. It is the next number, already ended,
 * and runs nothing (see A session played away in ENGINE.md). */
export async function awaySession() {
  let read;
  try {
    read = await request("/session");
  } catch (e) {
    problem(e.message);
    return render();
  }
  if (read.session?.open) {
    return problem(`Session ${read.session.number} is being played: end it first.`);
  }
  const number = (read.session?.number ?? 0) + 1;
  const members = read.members ?? [];
  const players = read.players ?? [];
  const gms = read.gms ?? [];
  const today = new Date().toISOString().slice(0, 10);
  const date = el("input", { type: "date", name: "date", required: true, max: today, value: today });
  const tick = (name, value, checked, ...label) => el(
    "label",
    { className: "pick" },
    el("input", { type: "checkbox", name, value, checked }),
    " ",
    ...label,
  );
  show(
    `A session played away: session ${number}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const form = event.target;
          const picked = (name) => [...form.querySelectorAll(`input[name="${name}"]:checked`)].map((i) => i.value);
          const came = picked("came");
          const attendance = members.map((m) => ({ member: m.member, here: came.includes(m.member) ? "present" : "away" }));
          const played = picked("played").map(Number);
          const ran = gms.length > 1 ? picked("ran") : undefined;
          // Noon, so the day is the same wherever it is read
          const started = Date.parse(`${form.elements.date.value}T12:00:00Z`);
          act(async () => {
            const outcome = await request("/session", { method: "POST", body: { kind: "away", started, attendance, played, ran } });
            dialog.close();
            return outcome;
          });
        },
      },
      el("p", {}, "A session played away from Charming, which you record after it. It is kept with the world as the next session, ended, and counted for each character ticked. Nothing runs: no rule hears of it."),
      el("label", {}, "Played on ", date),
      members.length ? el("h4", {}, "Who came") : null,
      ...members.map((m) => tick("came", m.member, true, el("strong", {}, m.name), m.character ? ` (${m.character})` : "")),
      el("h4", {}, "Who played"),
      players.length ? null : el("p", { className: "hint" }, "No one is in a seat."),
      ...players.map((p) => tick("played", String(p.character), true, el("strong", {}, p.name), el("span", { className: "hint" }, ` ${p.sessions} played before`))),
      gms.length > 1 ? el("h4", {}, "Run by") : null,
      ...(gms.length > 1 ? gms.map((g) => tick("ran", g.member, false, g.name)) : []),
      el("button", { type: "submit", className: "main" }, `Record session ${number}`),
    ),
  );
}

/** The GM ends the session, ticking who played it: each character in a
 * seat, ticked where its player acted in it, for the GM to change, as the
 * table knows who came (see Sessions in docs/engine/seats.md). */
export async function endSession() {
  let read;
  try {
    read = await request("/session");
  } catch (e) {
    problem(e.message);
    return render();
  }
  const number = read.session?.number ?? 0;
  const players = read.players ?? [];
  const ticks = players.map((p) => el(
    "label",
    { className: "pick session-player" },
    el("input", { type: "checkbox", name: "played", value: String(p.character), checked: p.acted }),
    " ",
    el("strong", {}, p.name),
    el("span", { className: "hint" }, ` ${p.acted ? "acted this session" : "did not act"}; ${p.sessions} played before`),
  ));
  show(
    `End session ${number}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const played = [...event.target.querySelectorAll("input[name=played]:checked")].map((i) => Number(i.value));
          act(async () => {
            const ended = await request("/session", { method: "POST", body: { kind: "end", played } });
            dialog.close();
            return ended;
          });
        },
      },
      el("p", {}, "Who played this session? It is counted for each one ticked. Until the next starts, players may take only downtime; you can still change anything."),
      players.length ? null : el("p", { className: "hint" }, "No one is in a seat."),
      ...ticks,
      el("button", { type: "submit", className: "main" }, `End session ${number}`),
    ),
  );
}

/** The GM ends the scenario with one of its endings, those the world
 * points to first and marked, each with what it gives, or with none (see
 * Endings in docs/dsl/scenarios.md). `preferred` is one chosen already, as when the
 * workshop's Play it opens the dialog in a test world. */
export async function endScenario(preferred = null) {
  let listed;
  try {
    listed = await request("/endings");
  } catch (e) {
    problem(e.message);
    return render();
  }
  const endings = [...listed.endings.filter((e) => e.likely), ...listed.endings.filter((e) => !e.likely)];
  const choice = (value, checked, ...about) => el(
    "label",
    { className: "pick ending" },
    el("input", { type: "radio", name: "ending", value, checked, required: true }),
    ...about,
  );
  const choices = [
    // Chosen for the GM only where the world points to one: an ending with
    // no `likely`, as the form makes, is the GM's to choose, as its rewards
    // go on to the next chapter
    ...endings.map((e, i) => choice(
      e.name,
      preferred ? e.name === preferred : i === 0 && Boolean(e.likely),
      el("strong", {}, e.label),
      e.likely ? " (likely)" : "",
      e.rewards ? el("p", { className: "hint" }, `Rewards: ${e.rewards}`) : null,
      e.notes ? el("div", { className: "hint" }, ...proseNodes(e.notes)) : null,
      e.read_aloud
        ? el("figure", { className: "read-aloud" }, el("figcaption", {}, "Read aloud"), el("blockquote", {}, ...proseNodes(e.read_aloud)))
        : null,
      // Words which could not be worked out read ERROR, and say why
      e.problems?.length ? el("p", { className: "hint ending-problems", role: "alert" }, `Some of these words could not be worked out: ${e.problems.join("; ")}`) : null,
    )),
    choice("", !preferred && endings.length === 0, el("strong", {}, "No ending"), el("p", { className: "hint" }, "For a story left unfinished: nothing is given.")),
  ];
  show(
    "End the scenario",
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const chosen = event.target.querySelector("input[name=ending]:checked")?.value ?? "";
          act(async () => {
            const ended = await request("/end", { method: "POST", body: chosen ? { ending: chosen } : {} });
            dialog.close();
            return ended;
          });
        },
      },
      el("p", {}, "Its rewards are given through the game's rules as it ends. Nothing more can be done after."),
      endings.length && !endings[0].likely
        ? el("p", { className: "hint ending-choose" }, "Choose the ending the table reached.")
        : null,
      // A fight still running is left as it is, mid-round
      session.summary.turns
        ? el("p", { className: "hint ending-fight" }, "A fight is still running. Ending the scenario leaves it where it is, mid-round: no one can act in it after.")
        : null,
      ...choices,
      el("button", { type: "submit", className: "main" }, "End the scenario"),
    ),
  );
}

export function restart() {
  // Asks even after an ending, which a restart wipes with what it gave
  const chapter = session.summary.chapter > 1;
  show(
    chapter ? "Start this chapter again?" : "Start again from the beginning?",
    h(
      "p",
      null,
      session.summary.ended
        ? "This game has ended, and starting again wipes the ending the table reached, and the experience and treasure the characters were given for it. The world goes back to " + (chapter ? "where the chapter began." : "its beginning.")
        : chapter
          ? "What happened in this chapter will be lost: the world goes back to where the chapter began."
          : "This game will be lost: the world goes back to its beginning, and what the characters gained goes with it.",
    ),
    h(
      "div",
      { className: "buttons" },
      hbutton("Start again", () => closeThen(startAgain), "main danger"),
      hbutton("Keep playing", () => dialog.close()),
    ),
  );
}

function startAgain() {
  act(async () => {
    await request("/restart", { method: "POST", body: {} });
    info("The scenario started again.");
    return {};
  });
}

export function runChapterEvent() {
  act(() => request("/chapters/current/begin", { method: "POST", body: {} }));
}

/** What a chapter would do, in words, one heading and list for each kind. */
function chapterReport(report) {
  // Keys by the names the report gives them, as the rest of the page calls them
  const named = (keys) => keys.map((key) => report.names?.[key] ?? key);
  const parts = [
    ["Stopping it", report.problems],
    ["Carried over", named(report.carried)],
    ["New", named(report.new)],
    ["Left as they are", named(report.unmentioned)],
    ["Moved", report.moved],
    ["House rules kept", report.layers_kept ?? []],
    ["House rules dropped", report.layers_dropped ?? []],
    ["Values which follow the house rules", report.changed ?? []],
    // Nothing a player chose is taken: what each may now choose, what it was
    // never asked, and what it keeps which the rules no longer allow
    ["Characters it reaches", (report.characters ?? []).flatMap((c) => c.lines.map((line) => `${c.name}: ${line}`))],
    ["Values added", report.added],
    ["Values dropped", report.dropped],
    ["Seats freed", report.seats_gone],
    ["Scheduled events dropped", report.events_dropped],
    ["Statuses ending first, which may change these", report.statuses_ended ?? []],
    ["Definitions kept", report.definitions_kept],
    ["Ending with this scenario", report.gone],
  ];
  const drawn = parts
    .filter(([, list]) => list.length > 0)
    .flatMap(([title, list]) => [el("h4", {}, title), lines(list)]);
  // A creator who is a player is told nothing which may be secret.
  if (report.withheld) {
    drawn.push(el("p", { className: "hint" }, "What it does to the world is the GM's to see, and kept from players."));
  }
  if (report.turns_end) {
    drawn.push(el("p", {}, "The Encounter ends."));
  }
  if (report.event_waits) {
    drawn.push(el("p", {}, "It has something to run as it begins, which waits for the GM."));
  }
  return drawn;
}

/** Choose a scenario, read what it would do, and start it. */
export async function nextChapter() {
  let offered;
  try {
    offered = (await request("/scenarios")).scenarios;
  } catch (e) {
    problem(e.message);
    return render();
  }
  const said = el("div", { role: "status" });
  const chosen = el(
    "select",
    { ariaLabel: "Scenario", onchange: () => {
      showNotes();
      read();
    } },
    ...offered.map((s) => el("option", { value: s.id }, `${s.name ?? s.id}${s.notes?.some((n) => n.meets) ? " (meets this world's lines or veils)" : ""}`)),
  );
  // What the one chosen holds, each note marked where it meets a line or
  // veil of the world, as its Safety setting marks them
  const holds = el("div", { className: "safety-notes" });
  const showNotes = () => {
    const next = offered.find((s) => s.id === chosen.value);
    const notes = next?.notes ?? [];
    // Its least age beside the world's, for the GM to keep or change in
    // Safety (see Age in MVP62.md)
    const world = session.safety?.age?.world;
    const ages = next?.min_age || world
      ? el("p", { className: "hint" }, `For: ${next?.min_age ? `${next.min_age} and older` : "no age given"}, by this scenario. This world is for ${world ? `${world} and older` : "anyone"} now; change it in Safety.`)
      : null;
    holds.replaceChildren(...(notes.length ? [el("p", { className: "hint" }, "Content notes:"), notesList(notes)] : []), ...(ages ? [ages] : []));
  };
  // Starting on the world's own scenario, as a campaign goes on most often
  // with a later version of it, not on the first in the list (a play-test,
  // 2026-11-30)
  if (offered.some((s) => s.id === session.summary?.scenario)) {
    chosen.value = session.summary.scenario;
  }
  // House rules over the scenario, which the GM may keep for the next; those
  // under it go on (see Content Layers in docs/dsl/content-layers.md)
  let over = [];
  try {
    const now = await request("/layers");
    const forAny = new Set((now.available ?? []).filter((l) => !l.scenario).map((l) => l.id));
    over = now.layers.filter((l) => l.over && forAny.has(l.id));
  } catch {
    over = [];
  }
  const keep = over.map((l) =>
    el("label", {}, el("input", { type: "checkbox", value: l.id, checked: true, onchange: () => read() }), ` Keep ${l.name} over the next scenario`),
  );
  const kept = () => keep.map((k) => k.querySelector("input")).filter((i) => i.checked).map((i) => i.value);
  // Which ending the next chapter follows, as it reads `previous_ending()`:
  // the one reached, or another the GM chooses, or none (see Endings in
  // DSL.md). Shown once a report says there are endings to follow
  const follows = el("select", { ariaLabel: "Follows the ending" });
  const followsHint = el("p", { className: "hint" });
  const following = el("div", { className: "follows", hidden: true }, el("label", {}, "Follows the ending ", follows), followsHint);
  const showFollows = (report) => {
    const reached = report.reached;
    const offered = report.endings?.length ? report.endings : reached ? [reached] : [];
    following.hidden = offered.length === 0;
    if (following.hidden) {
      return;
    }
    const was = follows.options.length ? follows.value : null;
    follows.replaceChildren(
      ...offered.map((e) => el("option", { value: e.name }, e.name === reached?.name ? `${e.label} (reached)` : e.label)),
      el("option", { value: "" }, "No ending"),
    );
    follows.value = was !== null && offered.some((e) => e.name === was) ? was : (report.follows ?? "");
    // Not ended yet, the chapter ends it with none, so its rewards are not
    // given by choosing one here
    followsHint.textContent = session.summary?.ended
      ? "The next scenario starts as this ending says. Choose another, or none, to start it otherwise."
      : "This scenario has not ended: starting the chapter ends it with no ending, and gives none of its rewards. End the scenario... first to give them; the ending chosen here says only how the next one starts.";
  };
  const start = button("Start chapter", async () => {
    const scenario = chosen.value;
    const body = { scenario, over: kept() };
    if (!following.hidden) {
      body.follows = { ending: follows.value || null };
    }
    dialog.close();
    await act(async () => {
      const report = await request("/chapters", { method: "POST", body });
      info(`Chapter ${report.chapter} has started.`);
      return report.event_ran ?? {};
    });
  });
  const read = async () => {
    start.disabled = true;
    try {
      const body = { scenario: chosen.value, over: kept() };
      const report = await request("/chapters/check", { method: "POST", body });
      showFollows(report);
      said.replaceChildren(...chapterReport(report));
      start.disabled = report.problems.length > 0;
    } catch (e) {
      said.replaceChildren(el("p", { className: "said error" }, e.message));
    }
  };
  show("Next chapter", chosen, holds, ...keep, following, said, start);
  showNotes();
  await read();
}

/** The world's house rules: its Content Layers, which the GM changes in
 * play after reading what the change would do, and what each patch changed
 * (see Content Layers in docs/dsl/content-layers.md). */
export async function houseRules() {
  let now;
  try {
    now = await request("/layers");
  } catch (e) {
    problem(e.message);
    return render();
  }
  const said = el("div", { role: "status" });
  const has = new Map(now.layers.map((l) => [l.id, l]));
  // The world's own are offered too, if the server no longer lists them,
  // e.g. another GM's, so they can be kept or dropped
  const offered = [...(now.available ?? [])];
  for (const l of now.layers) {
    if (!offered.some((a) => a.id === l.id)) {
      offered.push(l);
    }
  }
  const rows = offered.map((l) => {
    const use = el("input", { type: "checkbox", value: l.id, checked: has.has(l.id), onchange: () => read() });
    const where = el(
      "select",
      { ariaLabel: `Where ${l.name ?? l.id} goes`, onchange: () => read() },
      el("option", { value: "under" }, "under the scenario"),
      el("option", { value: "over" }, "over the scenario"),
    );
    where.value = l.scenario || has.get(l.id)?.over ? "over" : "under";
    where.disabled = Boolean(l.scenario);
    return el(
      "div",
      { className: "house-rule" },
      el("label", {}, use, ` ${l.name ?? l.id}${l.version ? ` ${l.version}` : ""}`),
      where,
      l.description ? el("div", { className: "hint" }, ...proseNodes(l.description)) : null,
    );
  });
  const wanted = () => {
    const body = { under: [], over: [] };
    for (const row of rows) {
      const use = row.querySelector("input");
      if (use.checked) {
        body[row.querySelector("select").value].push(use.value);
      }
    }
    return body;
  };
  // What each patch did, and what each layer added, for the GM
  const did = {
    set: "sets",
    add: "adds to",
    take: "takes from",
    add_block: "adds",
    replace_block: "replaces",
    remove_block: "removes",
    replace: "replaces",
    remove: "removes",
  };
  const changes = (now.patched ?? []).map((p) => {
    const what = p.key ? `${p.key} of ${p.target}` : p.target;
    const was = p.was !== undefined && p.now !== undefined ? `: ${p.was} → ${p.now}` : "";
    const who = p.layer ? (has.get(p.layer)?.name ?? p.layer) : "the scenario";
    return `${who}, ${p.patch}: ${did[p.did] ?? p.did} ${what}${was}`;
  });
  const adds = (now.added ?? []).map((a) => `${a.layer} adds ${a.name}`);
  const apply = button("Change house rules", async () => {
    const body = wanted();
    dialog.close();
    await act(async () => {
      await request("/layers", { method: "PUT", body });
      info("The house rules have changed.");
      return {};
    });
  });
  const read = async () => {
    apply.disabled = true;
    try {
      const report = await request("/layers/check", { method: "POST", body: wanted() });
      // Everything is carried, as no chapter starts, so that is not said
      said.replaceChildren(...chapterReport({ ...report, carried: [], unmentioned: [] }));
      apply.disabled = report.problems.length > 0;
    } catch (e) {
      said.replaceChildren(el("p", { className: "said error" }, e.message));
    }
  };
  const parts = [
    rows.length > 0
      ? el("div", { className: "house-rules" }, ...rows)
      : el("p", {}, "No house rules for this game yet. Make some in the Workshop, with New design and Start from: House rules for the game."),
    changes.length + adds.length > 0
      ? el("details", { open: true }, el("summary", {}, "What they change now"), lines([...adds, ...changes]))
      : null,
    said,
    apply,
  ];
  show("House rules", ...parts.filter(Boolean));
  await read();
}
