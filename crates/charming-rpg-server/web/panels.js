// The GM's screen: the party, turns, time and Log panels.
import { handOnButton } from "./actions.js";
import { herePhrase, session } from "./app.js";
import { choose, chooseForParty, commandsFor, fightButtons, nameOf } from "./entities.js";
import { autoGmNote, encounter, formContext, handOver, preparedList, rulesDidPanel, runTurn, slotLine, undoList } from "./fights.js";
import { MapPanel } from "./map.js";
import { Media } from "./media.js";
import { advance, turnLeft } from "./play.js";
import { Sheet } from "./sheet.js";
import { currentMap, onCurrentMap, shownName, slotPlace } from "./table.js";
import { h, hbutton, hnamed } from "./vdom.js";
import { keepWindows, openDisplay, openKept } from "./windows.js";
import { possessive } from "./words.js";

/** What the GM does for the whole party at once, such as a rest or
 * experience for everyone: each run on every seated character, as one tick
 * (see The GM at the table in docs/page/gm-screen.md). Nothing where there is none. `then`
 * is called once one has run and the world is read again. */
export function partyCommands(table, heading = "The whole party", then = null, place = "party") {
  const on = table.entities.filter((r) => r.seat).map((r) => r.id);
  const offered = on.length ? table.partyCommands ?? [] : [];
  const stored = storeButtons(table, then);
  if (offered.length === 0 && stored.length === 0) {
    return null;
  }
  const names = on.map((id) => shownName(table, table.entities.find((e) => e.id === id))).join(", ");
  // Those the game marks for the party, a button each, in sight; then every
  // other which runs on each of them, found by name, as "More…" (both ways
  // were played, and GMs chose this, see The whole party in PAGE.md)
  // Those the game says come first here, as a rest does on the Time tab and
  // experience as a fight ends, then the rest in the order written
  const first = (c) => (c.party_at ?? []).includes(place) ? 0 : 1;
  const marked = offered.filter((c) => c.party).sort((a, b) => first(a) - first(b));
  const pick = () => chooseForParty(table, on, offered, then);
  const more = offered.length <= marked.length
    ? null
    : marked.length
    ? hnamed(hbutton("More…", pick), `More… commands for the whole party (${offered.length})`)
    : hbutton(`Commands for the whole party (${offered.length})…`, pick);
  const buttons = [...marked.map((c) => hbutton(`${c.label}…`, () => commandsFor(table, { command: c, on, afterwards: then }))), more];
  return h(
    "section",
    { className: "view-panel party-commands", "aria-label": heading },
    h("h3", {}, heading),
    offered.length ? h("p", { className: "hint" }, `For everyone in a seat at once: ${names}.`) : null,
    offered.length ? h("div", { className: "buttons" }, ...buttons) : null,
    ...stored,
  );
}

/** What the GM gives to what the party holds together, its treasure, as to a
 * character: a line for each store and the commands the game marks for the
 * party which run on it (see The whole party in PAGE.md). */
function storeButtons(table, then) {
  return table.entities.filter((r) => r.party_store && (table.storeCommands?.get(r.id) ?? []).length).map((store) => {
    const name = shownName(table, store);
    return h(
      "div",
      { className: "party-store-commands", role: "group", "aria-label": `Give to ${name}`, key: store.id },
      h("p", { className: "hint" }, `To ${name}:`),
      h(
        "div",
        { className: "buttons" },
        ...table.storeCommands.get(store.id).map((c) =>
          hnamed(hbutton(`${c.label}…`, () => commandsFor(table, { command: c, on: [store.id], afterwards: then })), `${c.label}, to ${name}`)
        ),
      ),
    );
  });
}

/** What the party holds together, each by its card: its name, which opens it
 * in Chosen, and what it holds (see The whole party in PAGE.md). */
function storePanels(table) {
  return table.entities.filter((r) => r.party_store).map((store) => {
    const name = shownName(table, store);
    const open = () => choose(store, { open: true });
    const form = table.cards.get(store.id);
    return h(
      "section",
      { className: "view-panel party-panel party-store", "aria-label": name, key: store.id },
      h("h3", {}, hbutton(name, open, "slot-name")),
      form ? Sheet.form(form, formContext()) : null,
    );
  });
}

/** The seat a seated character is in, from People's list, or a free one. */
function seatOf(table, row) {
  return (table.seats ?? []).find((s) => s.id === row.id) ?? { taken: false };
}

/** Who plays a seat, in the words People uses. */
function playedBy(seat) {
  const here = herePhrase(seat);
  const by = seat.yours ? "You play it" : seat.taken ? (seat.held_by ? `Played by ${seat.held_by}` : "Played") : "Free to play";
  return here ? `${by}, ${here}` : by;
}

/** The commands the game marks for the party, each for this character alone,
 * on its card: where a GM looks to hand out a share, such as a fifth edition game's Give
 * an item and Give gold, with no game named here (see The GM at the table in
 * docs/page/gm-screen.md). */
function cardCommands(table, row) {
  // Only those offered on this character: a rest is broken off where one
  // rests (see `when` in Commands in docs/dsl/commands.md)
  const fits = (c) => table.partyFits?.[c.command]?.includes(row.id) ?? true;
  const marked = (table.partyCommands ?? []).filter((c) => c.party && fits(c));
  if (marked.length === 0) {
    return null;
  }
  const name = shownName(table, row);
  return h(
    "div",
    { className: "buttons party-card-commands", role: "group", "aria-label": `Commands for ${name}` },
    ...marked.map((c) =>
      hnamed(hbutton(`${c.label}…`, () => commandsFor(table, { command: c, on: [row.id] }), "small"), `${c.label}, for ${name}`)
    ),
  );
}

/** What goes with a character, each by its game's line, e.g. a hireling's
 * wage, with Open sheet (see Companions in docs/page/gm-screen.md). */
function companions(table, row) {
  const mine = table.entities.filter((r) => r.companion_of === row.id);
  if (mine.length === 0) {
    return null;
  }
  const open = (c) => () => choose(c, { open: true });
  return h(
    "ul",
    { className: "party-companions", "aria-label": `${shownName(table, row)}'s companions` },
    ...mine.map((c) =>
      h(
        "li",
        { className: "party-companion", key: c.id },
        hbutton(shownName(table, c), open(c), "slot-name"),
        table.lineForms.get(c.id) ? Sheet.form(table.lineForms.get(c.id), formContext()) : null,
      )),
  );
}

/** The party: each seated character by its card, then what else in their
 * places has a line, the GM's creatures in the scene (see The GM's table on the page in docs/page/gm-screen.md). Where there are no turns, it is the GM's hub. */
export function partyPanel(table) {
  const seated = table.entities.filter((r) => r.seat);
  if (seated.length === 0) {
    return null;
  }
  // The GM's creatures on the map shown, or else in the party's places
  const map = currentMap();
  const where = new Set(seated.map((r) => r.parent));
  // What goes with a character is shown in its card, not beside the party
  const others = table.scene.placed.filter((r) =>
    !r.seat && !r.companion_of && (map == null ? where.has(r.parent) : onCurrentMap(table, r.id)) && table.lineForms.get(r.id)?.drawn);
  // A card each: its name and Open sheet, which opens it in Chosen with its
  // whole sheet, over its card or line
  const entry = (row, form, seat = null) => {
    const open = () => choose(row, { open: true });
    const sheet = hnamed(hbutton("Open sheet", open, "small"), `Open ${possessive(shownName(table, row))} sheet`);
    return h(
      "li",
      { className: "party-card", key: row.id },
      h("div", { className: "party-card-head" }, Media.portraitOf(row.id), h("button", { type: "button", className: "slot-name", "data-find": row.id, onclick: open }, shownName(table, row)), sheet),
      // What it is, as its game's sheet says in a line, e.g. its class
      form?.summary ? h("p", { className: "party-card-kind" }, form.summary) : null,
      // Who plays it, as People says (see Who plays which seat in docs/server/roles.md)
      seat ? h("p", { className: "party-card-player" }, playedBy(seat)) : null,
      seat ? cardCommands(table, row) : null,
      // What the game offers on a creature in a fight, as Yield
      seat ? null : fightButtons(table, row),
      form ? Sheet.form(form, formContext()) : null,
      companions(table, row),
    );
  };
  // The party, then the creatures beside it, each a region of its own, so
  // the creatures are not read as part of the party
  const alsoOn = map == null ? "Also here" : `Also on ${nameOf(table, map)}`;
  return [
    partyCommands(table),
    h(
      "section",
      { className: "view-panel party-panel", "aria-label": "The party" },
      h("h3", {}, "The party"),
      h("ul", { className: "party-cards" }, ...seated.map((r) => entry(r, table.cards.get(r.id), seatOf(table, r)))),
    ),
    ...storePanels(table),
    others.length
      ? h(
        "section",
        { className: "view-panel party-panel party-beside", "aria-label": alsoOn },
        h("h3", {}, alsoOn),
        h("ul", { className: "party-others" }, ...others.map((r) => entry(r, table.lineForms.get(r.id)))),
      )
      : null,
  ];
}

/** The turn order as a tracker, pinned at the top of the GM's column, so
 * choosing something never pushes it off the screen (see The GM's table on the page in docs/page/gm-screen.md). */
export function turnsPanel(table) {
  if (!table.turns) {
    return null;
  }
  const turns = session.summary.turns;
  const names = (ids) =>
    ids.map((id) => table.entities.find((e) => e.id === id)?.name ?? `#${id}`).join(", ");
  const order = turns ? h("ol", { className: "order" }, ...turns.order.map((_, i) => slotLine(table, turns, i))) : null;
  return h(
    "section",
    { className: "view-panel turns-panel", "aria-label": "Turns" },
    h("h3", {}, "Turns"),
    // Whose turn and its buttons above the order, which may be long
    turns ? autoGmNote() : null,
    turns ? h("p", { className: "turns-up", tabIndex: -1 }, turns.who.length ? `Up: ${names(turns.who)}${slotPlace(turns, turns.current)}` : "The round is over.") : null,
    turns ? turnLeft(turns, (id) => names([id])) : null,
    h(
      "div",
      { className: "buttons" },
      turns && turns.current < turns.order.length ? hbutton("End turn", () => runTurn("end"), "main") : null,
      turns && turns.current < turns.order.length ? handOnButton() : null,
      turns && turns.current < turns.order.length ? hbutton("Rules take it", () => runTurn("rules")) : null,
      hbutton(turns ? "End encounter" : "Start encounter", () => encounter(!turns)),
    ),
    order,
    preparedList(table, Boolean(turns)),
  );
}

/** Who plays, time, reminders, and the maps when none is shown. */
export function timePanel(table) {
  const { summary } = session;
  return [
    h(
      "section",
      { className: "view-panel" },
      h("h3", {}, "Who plays"),
      // The GM's mode, switched at the table (see The GM's hands free in docs/engine/gm.md).
      hbutton(summary.gm === "auto" ? "GM: automatic" : "GM: manual", () =>
        handOver({ kind: "gm", mode: summary.gm === "auto" ? "manual" : "auto" })),
      h(
        "p",
        { className: "hint" },
        summary.gm === "auto"
          ? "The rules answer for you, and take every turn no player has, as soon as it comes."
          : "You answer what is asked of the GM, and run every turn no player has, unless you let the rules play it.",
      ),
      // Whether the GM accepts each throw a player enters (see Own dice in
      // docs/engine/randomness.md).
      hbutton(summary.accept_dice ? "Accept dice: on" : "Accept dice: off", () =>
        handOver({ kind: "accept_dice", on: !summary.accept_dice })),
    ),
    summary.time
      ? h(
        "section",
        { className: "view-panel" },
        h("h3", {}, "Time"),
        // With a manual GM, time outside a fight passing as it is asked, so
        // exploring needs no Approve for each round (see The GM's hands
        // free in docs/engine/gm.md)
        summary.gm === "manual"
          ? hbutton(summary.time_runs ? "Exploring: time runs" : "Exploring: time waits for me", () =>
            handOver({ kind: "time_runs", on: !summary.time_runs }))
          : null,
        advance(),
      )
      : null,
    // A rest is time passing, so the GM looks for it here too
    partyCommands(table, "The whole party", null, "time"),
    // The GM's windows, kept and opened again, and a table display (see
    // Windows in docs/page/gm-screen.md).
    session.window
      ? null
      : h(
        "section",
        { className: "view-panel" },
        h("h3", {}, "Windows"),
        h(
          "div",
          { className: "buttons" },
          hbutton("Table display", openDisplay),
          hbutton("Keep my windows", keepWindows),
          session.kept?.windows.length > 1 ? hbutton("Open my windows", openKept) : null,
        ),
      ),
    !MapPanel.shown() && session.allMaps?.length ? hbutton("Maps...", MapPanel.openMaps) : null,
  ];
}

/** What the rules did, undo, and the Event Log. */
export function logPanel(table) {
  return [
    rulesDidPanel(table),
    h("section", { className: "view-panel" }, h("h3", {}, "Mistakes"), hbutton("Undo...", undoList)),
    h(
      "section",
      { className: "view-panel log", tabIndex: 0, "aria-label": "Event Log" },
      h("h3", {}, "Log"),
      ...(table.lines.length > 0
        ? table.lines.slice(-20).map((l) => h("p", {}, l))
        : [h("p", { className: "hint" }, "Nothing yet. What happens at the table is written here.")]),
    ),
  ];
}
