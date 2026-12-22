// The GM's screen: a chosen entity's attributes, statuses and detail.
import { act, sure, take, unavailableFold, usedUp } from "./actions.js";
import { askDialog } from "./asks.js";
import { ask, dialog, el, session } from "./app.js";
import { focusFirst, show } from "./dialogs.js";
import { choose, chooseCommand, chosenSheetContext, commandsFor, editAttribute, editValues, editing, field, fightButtons, moveEntity, nameOf, otherView, removeEntity, renameEntity, select, valueParts } from "./entities.js";
import { whyBoxView, whyButton } from "./explain.js";
import { formContext, handOver, turnDo } from "./fights.js";
import { statusLine } from "./lists.js";
import { MapPanel } from "./map.js";
import { Media } from "./media.js";
import { Picker } from "./picker.js";
import { tableChanged } from "./listen.js";
import { actionKey, render, sameActions, timeUnits } from "./play.js";
import { Sheet } from "./sheet.js";
import { mapHolding, showOnMap, shownName } from "./table.js";
import { Whereabouts } from "./whereabouts.js";
import { request } from "./world.js";
import { Prose, plainProse } from "./prose.js";
import { Dom, Fragment, h, hbutton, opened } from "./vdom.js";

/** The rows of an entity's stored values, each by the game's label where it
 * has one; `only` keeps the labelled ones (`true`) or the rest (`false`). */
export function attributeLines(row, state, only) {
  const entries = Object.entries(state.attributes).filter(([name]) => only === undefined || (state.labels?.[name] !== undefined) === only);
  return entries.map(([name, stored]) => {
    const { kind, text } = valueParts(stored);
    const editable = kind !== "Object" && kind !== "Block";
    const shown = kind === "Entity"
      ? session.table.entities.find((e) => e.id === Number(text))?.name ?? `#${text}`
      : kind === "Nothing" ? "nothing" : text;
    const ask = () => request(`/entities/${row.id}/explain/${encodeURIComponent(name)}`);
    // As the game labels it, e.g. Force DC, where it does
    const label = state.labels?.[name] ?? name;
    return h(
      Fragment,
      { key: name },
      h(
        "tr",
        {},
        h("th", { scope: "row", title: label === name ? "" : name }, label),
        h("td", {}, kind === "Number" ? whyButton({ attribute: name, label, value: shown }, row.id, ask) : shown),
        h("td", {}, editable ? hbutton("Change", () => editAttribute(row, name, stored, state.kinds?.[name], label)) : null),
      ),
      h("tr", {}, h("td", { colSpan: 3 }, whyBoxView(row.id, name, state))),
    );
  });
}

/** Starting a status: a picker, the game's conditions first, the rest
 * folded under them, each asking how long it lasts as it starts (see The
 * GM's table on the page in docs/page/gm-screen.md). */
function statusPicker(row, free) {
  if (free.length === 0) {
    return null;
  }
  // The game's conditions to hand; the rest folded under them, as a game
  // may have seventy, each in the order the game declares them. A search
  // finds in both, and opens the fold for what it finds there. With no
  // conditions, nothing is folded.
  const conditions = free.some((o) => o.condition === true);
  const others = free.filter((o) => o.condition !== true).length > 0;
  return Picker.view({
    key: `statuses:${row.id}`,
    label: "Statuses",
    searchLabel: "Find a status",
    placeholder: "Find a status",
    verb: "Start",
    mark: false,
    keep: `statuses:${row.id}`,
    searchFrom: 0,
    className: "status-picker",
    groups: conditions && others
      ? [{ name: "condition", label: "Conditions" }, { name: "other", label: "Other statuses", folded: true }]
      : [],
    items: free.map((o) => ({
      id: o.status,
      label: o.label,
      title: plainProse(o.description ?? ""),
      group: conditions && others ? (o.condition === true ? "condition" : "other") : undefined,
      className: o.condition === true ? "condition" : "",
    })),
    onPick: (item) => startStatus(row, free.find((o) => o.status === item.id)),
  });
}

/** Who a status may be from: the party, then the creatures beside its target,
 * itself among them, as what is cast on oneself is. */
function statusSources(row) {
  const table = session.table;
  const beside = (r) => r.parent === row.parent && (r.id === row.id || table.lineForms.get(r.id)?.drawn);
  const seats = table.entities.filter((r) => r.seat);
  const others = table.entities.filter((r) => !r.seat && beside(r));
  return [["", "Nobody"], ...[...seats, ...others].map((r) => [String(r.id), shownName(table, r)])];
}

/** Starts a status, for as long as the GM says, in units of Game Time, or
 * until a turn of its target, in a game with turns, or until it is ended, and
 * from whoever the GM says, whose save DC and the like it then reads. */
function startStatus(row, o) {
  const lasts = el("input", { type: "number", min: 1, step: 1, placeholder: "Until it is ended" });
  const until = session.table?.turns
    ? select([
      ["", "Not at a turn"],
      ["turn_start", "At the start of its next turn"],
      ["turn_end", "At the end of its turn"],
      ["next_turn_end", "At the end of its next turn"],
    ])
    : null;
  const from = select(statusSources(row));
  show(
    `Start ${o.label}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: async (event) => {
          event.preventDefault();
          const n = lasts.value.trim();
          const body = { kind: "start_status", entity: row.id, status: o.status, lasts: n === "" ? null : Number(n), reason: null };
          if (until?.value) {
            body.until = until.value;
          }
          if (from.value) {
            body.source = Number(from.value);
          }
          // A creature which would refuse it says why, and the GM can start
          // it anyway (see Immunity in docs/dsl/statuses.md).
          const answer = await request("/edits", { method: "POST", body })
            .catch((e) => ({ kind: "rejected", reason: e.message }));
          if (answer.kind === "halted" && answer.reason.includes("Start it anyway")) {
            if (await ask(answer.reason, "Start it anyway", "Do not start")) {
              editing({ ...body, anyway: true });
            }
            return;
          }
          act(async () => {
            dialog.close();
            return answer;
          });
        },
      },
      field(`How long, in ${timeUnits()}`, lasts),
      until ? field("Or until", until) : null,
      field("From", from),
      el("button", { type: "submit", className: "main" }, "Start"),
    ),
  );
  focusFirst();
}

/** The GM sees what is on an entity, and what it keeps up, and can start and
 *  end statuses. As an edit sets nothing off, neither runs what the status
 *  says happens then. */
function statusLines(row, state) {
  const running = state.effects;
  const kept = state.sustaining ?? [];
  const free = state.can_have.filter((o) => !running.some((r) => r.status === o.status));
  if (running.length === 0 && free.length === 0 && kept.length === 0) {
    return [];
  }
  const held = (o) =>
    Object.entries(o.stored).map(([name, value]) => `${name} ${valueParts(value).text}`).join(", ");
  return [
    h("h3", {}, "Statuses"),
    ...running.map((o) =>
      h(Fragment, { key: `status:${o.status}` }, statusLine(
        o,
        held(o) ? ` (holds ${held(o)}) ` : " ",
        // What an item gives is ended by taking the item, not here (see
        // What a definition gives in docs/dsl/abilities.md)
        o.given_by
          ? h("span", { className: "hint" }, `given by ${o.given_by}, so it lasts while that gives it`)
          : hbutton(`End ${o.label}`, () =>
            editing({ kind: "end_status", entity: row.id, status: o.status, reason: null })),
      ))
    ),
    ...kept.map((u) =>
      h(
        "p",
        { className: "sustaining", key: `sustain:${u.instance}` },
        `${u.text} `,
        hbutton("End", () => editing({ kind: "end_sustain", instance: u.instance, reason: null })),
      )
    ),
    statusPicker(row, free),
    h("p", { className: "list-label" }, "Starting or ending one here sets nothing off, so nothing carries over."),
  ];
}

/** What an item gives, grant by grant, for the GM: each with whether it
 *  gives now, a hidden one marked so, and Reveal on one its player has not
 *  been told of (see What a definition gives in docs/dsl/abilities.md). */
function givesLines(row, state) {
  const gives = state.gives ?? [];
  if (gives.length === 0) {
    return [];
  }
  return [
    h("h3", {}, "What it gives"),
    h(
      "ul",
      { className: "gives" },
      ...gives.map((g) =>
        h(
          "li",
          { key: g.name },
          `${g.label} `,
          h("span", { className: "hint" }, g.holds ? "(gives it now)" : "(not now)"),
          g.hidden ? h("span", { className: "hint" }, g.shown ? " Hidden, told to its player." : " Hidden from its player.") : null,
          g.hidden && !g.shown
            ? h("span", {}, " ", hbutton(`Reveal ${g.label}`, () => editing({ kind: "reveal", entity: row.id, grant: g.name, reason: null })))
            : null,
        )
      ),
    ),
  ];
}

/** What a chosen one with no sheet holds, as a party's treasure holds its
 *  items beside its gold: each by its name, choosing it. A sheet shows what
 *  its own holds (a pack, its slots), so only one without says it here. */
function holdsLines(table, row, detail) {
  const held = detail.sheet ? [] : table.scene?.under.get(row.id) ?? [];
  if (held.length === 0) {
    return [];
  }
  return [
    h("h3", {}, "Holds"),
    h(
      "ul",
      { className: "held-list" },
      ...held.map((r) => h("li", { key: r.id }, hbutton(shownName(table, r), () => choose(r, { open: true })))),
    ),
  ];
}

/** What a chosen thing is, in its own text, where it has no sheet to say
 *  so: an item's, read beside what it gives (see Items in PAGE.md). */
function aboutLines(detail) {
  const text = detail.sheet ? "" : detail.state.description ?? "";
  return text ? [h("div", { className: "about-it", key: "about" }, h(Prose, { text }))] : [];
}

/** Whether a chosen thing acts or is played, so what is for those who do is
 *  offered: it has a seat or actions, or it was handed to the rules. An item
 *  has none, and is read, moved and given, not played. */
function acts(row, detail) {
  return Boolean(row.seat) || detail.actions.length > 0 || session.summary.rules_play.includes(row.id);
}

export function entityDetail(table) {
  const { chosen: row, detail } = table;
  if (!row || !detail) {
    return h(
      "section",
      { className: "view-panel" },
      h("h3", {}, "Nothing chosen"),
      h("p", {}, "Nothing is chosen. Click a token on the map, a name in The world, or Open sheet on a card in Party, to see it here, change it, or act for it."),
    );
  }
  return h(
    "section",
    // Kept by what is chosen, so what one holds is never taken for another's
    { className: "view-panel detail", key: row.id },
    h("h3", {}, shownName(table, row)),
    Media.portraitOf(row.id, "portrait-large"),
    detail.line ? Sheet.form(detail.line, formContext()) : null,
    ...aboutLines(detail),
    // A party's treasure, held by no place, is not said to be in "nowhere"
    h("p", { className: "list-label" }, row.whereabouts === "nowhere" ? `${typeWords(row.entity_type)}, in no place` : `${typeWords(row.entity_type)}, in ${row.whereabouts}`),
    // Where it stands, in words and a small map (see Where it is on the map in PAGE.md),
    // with the thumbnail beside the words and buttons, so the sheet starts higher
    h(
      "div",
      { className: "chosen-head" },
      h(Dom, { node: Whereabouts.draw({ row, held: mapHolding(table, row.id), maps: session.maps ?? [] }) }),
      h(
        "div",
        { className: "buttons" },
        // Where it stands, in the first window's Map tab
        !session.window && mapHolding(table, row.id) != null ? hbutton("Show on the map", () => showOnMap(table, row)) : null,
        hbutton("Move", () => moveEntity(row)),
        hbutton("Rename", () => renameEntity(row)),
        hbutton("Portrait...", () => Media.choosePortrait(row.id, shownName(table, row))),
        row.seat ? null : hbutton("Remove", () => removeEntity(row)),
        ...giveLine(table, row),
        !acts(row, detail)
          ? null
          : session.summary.rules_play.includes(row.id)
          ? hbutton("Play them yourself", () => handOver({ kind: "rules_play", entity: row.id, on: false }))
          : hbutton("Let the rules play them", () => handOver({ kind: "rules_play", entity: row.id, on: true })),
      ),
    ),
    commandLine(table, row, detail),
    togetherLine(table, row),
    detail.sheet ? Sheet.draw(detail.sheet, chosenSheetContext(row, detail.sheet.sheet)) : null,
    editValues(row, detail),
    ...holdsLines(table, row, detail),
    ...statusLines(row, detail.state),
    ...givesLines(row, detail.state),
    // What a thing which acts offers: its actions, however few, and its
    // views; a thing with neither says nothing of them
    ...(acts(row, detail)
      ? [
        h("h3", {}, "Act for them"),
        ...(detail.actions.length ? actButtons(detail, detail.actions) : [h("p", {}, "none")]),
      ]
      : []),
    ...(detail.views.length
      ? [
        h("h3", {}, "Views"),
        h("div", { className: "buttons" }, ...detail.views.map((v) => hbutton(v.label, () => otherView(row, v)))),
      ]
      : []),
  );
}

/** A chosen one with more commands than this has one button for them,
 *  which opens them in a picker, so a fifth edition game's thirty do not push the rest
 *  down (see The GM at the table in docs/page/gm-screen.md). */
const FEW_COMMANDS = 4;

/** The game's commands for the chosen one, each of which asks for its
 *  values and runs it on that one alone, e.g. a fifth edition game's Give an item and
 *  Give gold (see The GM at the table in docs/page/gm-screen.md): a button each, or past
 *  a few, one button which opens them, found by name. */
function commandLine(table, row, detail) {
  const commands = detail.commands ?? [];
  if (commands.length === 0) {
    return null;
  }
  // What the game offers on one in a fight, as Yield, is in sight on its
  // card, and the rest as before
  const fought = fightButtons(table, row);
  const name = shownName(table, row);
  const one = (c) =>
    h(
      "button",
      {
        type: "button",
        key: c.command,
        onclick: () => commandsFor(table, { command: c, on: [row.id] }),
        title: `${c.label}, for ${name}`,
      },
      `${c.label}…`,
    );
  return h(
    "div",
    { className: "buttons chosen-commands", role: "group", "aria-label": "The game's commands" },
    fought,
    ...(commands.length > FEW_COMMANDS
      ? [hbutton(`Commands for ${name} (${commands.length})…`, () => chooseCommand(table, row, commands))]
      : commands.map(one)),
  );
}

/** The others ticked with the one shown, as a drag of a group left them, and
 * what is done with them all at once: Chosen shows one, and a table which
 * moved four asked where Ask and Commands for the four were (the table of
 * 2026-12-20). */
function togetherLine(table, row) {
  const others = [...(session.selected ?? [])].filter((id) => id !== row.id && table.entities.some((e) => e.id === id));
  if (others.length === 0) {
    return null;
  }
  const all = [row.id, ...others];
  const names = others.map((id) => nameOf(table, id));
  return h(
    "div",
    { className: "buttons chosen-together", role: "group", "aria-label": "Ticked with it" },
    h("span", {}, `Ticked with ${shownName(table, row)}: ${names.join(", ")}.`),
    table.asks.length ? hbutton(`Ask all ${all.length}...`, () => askDialog("Ask for a roll", table.asks, all, table)) : null,
    table.commands.length ? hbutton(`Commands for all ${all.length}...`, () => commandsFor(table, { on: all })) : null,
    hbutton("Clear", () => {
      session.selected.clear();
      tableChanged();
      render();
    }),
  );
}

/** Giving a character an action out of turn, or taking it back (see
 *  Accommodating players in docs/engine/gm.md). */
function giveLine(table, row) {
  if (!session.summary.turns || !row.seat) {
    return [];
  }
  return table.help.given.includes(row.id)
    ? [hbutton("Take back the action", () => turnDo({ kind: "take_back", from: row.id }))]
    : [hbutton("Give an action", () => turnDo({ kind: "give", to: row.id }))];
}

/** One of the GM's buttons for what one can do, kept by what it does, so a
 * button pressed as the list changes takes what it said it would. */
function actFor(detail, option, count = 1) {
  return h(
    "button",
    {
      key: actionKey(option),
      // So focus comes back to it after it is taken, while it is there (see
      // `returnTo` in actions.js)
      "data-action": actionKey(option),
      type: "button",
      onclick: async () => {
        // What the game asks before this option is taken (see `option_ask`)
        if (option.ask && !option.wants && !(await sure(option))) {
          return;
        }
        return option.wants ? take(option, detail.character) : act(() =>
          request("/actions", {
            method: "POST",
            character: detail.character,
            body: { action: option.action, inputs: option.inputs },
          }));
      },
      disabled: session.busy || option.unavailable != null,
      ...MapPanel.pointing(option),
    },
    count > 1 ? `${option.label} ×${count}` : option.label,
    option.note ? [" ", h("span", { className: "option-note" }, option.note)] : null,
  );
}

/** An action with this many options or more, after those which are the
 * same choice are one, is one button which opens them. */
const MANY_OPTIONS = 3;

/** The GM's buttons for what one can kind: the same choice once, with how
 * many (see Actions which are the same choice in docs/engine/worlds.md), and an action
 * with many options, such as wielding each weapon carried or putting each
 * in the party's treasure, one button which opens them over what is below,
 * so a creature with a full pack does not push the map off the screen (see
 * The GM's screen in tabs in docs/page/gm-screen.md). */
export function actButtons(detail, options, onlyAvailable = false) {
  // `same_as` is a place in the whole list, so the same choices are found
  // before any are left out
  const listed = sameActions(options).filter((e) => !onlyAvailable || e.option.unavailable == null);
  // What cannot be taken now, as an action used up, folds behind a count
  const greyed = listed.filter((e) => usedUp(e.option));
  return [
    ...actEntries(detail, listed.filter((e) => !usedUp(e.option))).map((e) => e.node),
    ...unavailableFold(greyed.map((e) => actFor(detail, e.option, e.count)), `${detail.character}`),
  ];
}

/** Each button of what can be done, with its key and its words: the same
 * choice once, and an action of many options one button which opens them. */
function actEntries(detail, entries) {
  const key = ({ option }) => `${option.action}|${option.actor ?? ""}`;
  const byAction = new Map();
  for (const entry of entries) {
    byAction.set(key(entry), [...(byAction.get(key(entry)) ?? []), entry]);
  }
  const shown = [];
  const done = new Set();
  for (const entry of entries) {
    const k = key(entry);
    if (done.has(k)) {
      continue;
    }
    done.add(k);
    const all = byAction.get(k);
    if (all.length < MANY_OPTIONS) {
      shown.push(...all.map((e) => ({
        key: actionKey(e.option),
        label: e.count > 1 ? `${e.option.label} ×${e.count}` : e.option.label,
        node: actFor(detail, e.option, e.count),
      })));
    } else {
      const count = all.length;
      const label = countedLabel(sharedLabel(all.map((e) => e.option.label), all[0].option.action), count);
      shown.push({ key: `group:${k}`, label, node: actGroup(detail, k, all) });
    }
  }
  return shown;
}

/** The chosen one's buttons to hand, in a fight each where it was while the
 * same one is chosen in the same turn: one which goes, as an attack taken,
 * stays in its place, greyed, and one which comes is put after the rest, so
 * nothing takes the place of a button just pressed (see To hand in PAGE.md).
 * `keep` holds them between drawings, `{ who, list }`, `who` saying whose
 * they are and in which turn, or `null` out of a fight. */
export function steadyActs(detail, who, keep) {
  // Housekeeping after the rest, each in the game's order, so a list does not
  // open on an attack on a friend, as the game's files come in their order
  const open = sameActions(detail.actions).filter((e) => e.option.unavailable == null);
  const now = actEntries(detail, [...open.filter((e) => !e.option.housekeeping), ...open.filter((e) => e.option.housekeeping)]);
  const was = who !== null && keep.who === who ? keep.list : [];
  const byKey = new Map(now.map((e) => [e.key, e]));
  const list = was.map((e) => byKey.get(e.key) ?? { key: e.key, label: e.label, gone: true });
  const placed = new Set(list.map((e) => e.key));
  list.push(...now.filter((e) => !placed.has(e.key)));
  keep.who = who;
  keep.list = list.map(({ key, label }) => ({ key, label }));
  return list.map((e) =>
    e.gone
      ? h("button", { key: e.key, type: "button", className: "act-gone", disabled: true, title: `${e.label}: not open to them now` }, e.label)
      : e.node
  );
}

/** The words the labels share, before and after what differs, e.g. "Put …
 * in the party's treasure" for each thing which can be put there. Where they
 * share only their end, the action's name (its key, in words) leads it. */
export function sharedLabel(labels, action = null) {
  // A comma after a word is not part of it: "Bless, from Cleric" and "Bless
  // at 2nd level, from Cleric" share "Bless"
  const bare = (word) => word.replace(/[,;:]$/, "");
  const words = labels.map((l) => l.split(" "));
  const first = words[0];
  const shortest = Math.min(...words.map((w) => w.length));
  let head = 0;
  while (head < shortest && words.every((w) => bare(w[head]) === bare(first[head]))) {
    head += 1;
  }
  let tail = 0;
  while (
    head + tail < shortest &&
    words.every((w) => w[w.length - 1 - tail] === first[first.length - 1 - tail])
  ) {
    tail += 1;
  }
  if (head === 0 && tail === 0) {
    return `${bare(first[0])} …`;
  }
  // Nothing shared at the start, only the end, "Search (a Turn)" and "Force
  // something (a Turn)": the action's own name leads, so the verb is not lost
  if (head === 0 && action) {
    const name = String(action).replace(/_/g, " ");
    return [`${name.charAt(0).toUpperCase()}${name.slice(1)}`, ...first.slice(first.length - tail)].join(" ");
  }
  return [...first.slice(0, head).map((w, i) => (i === head - 1 ? bare(w) : w)), "…", ...first.slice(first.length - tail)].join(" ");
}

/** A group's words with how many options it has, in words: "Lunge at …,
 * 3 options", and after a bracket, "Fire Bolt at … (+5), 4 options", where
 * a bare number would read as part of it; one way is "1 option". */
export function countedLabel(label, count) {
  return `${label}, ${count} ${count === 1 ? "option" : "options"}`;
}

/** The widest a group's button has been, by its key, so a button which
 * relabels itself as an attack is spent, "(+5, 2 attacks left)", never
 * narrows, and the ones after it do not move back and forth under a hand
 * (a play-test missed its click at the old centre). Called with the
 * `details` it holds as it is drawn. It is kept no wider than its column
 * (`min(…, 100%)`), which a width measured before the column's scrollbar came
 * would overflow, so the side panel scrolled sideways in a fight (see
 * Playing in docs/page/playing.md). */
export function keepWidth(group, key) {
  const summary = group?.querySelector?.("summary");
  if (!summary) {
    return;
  }
  session.groupWidths ??= new Map();
  // Never wider than the room to the right of it in what holds it, as a width
  // kept from a wider moment, before a scrollbar came to the column, must not
  // make the column scroll sideways. Measured, not `100%`, which the group's
  // own width would answer, undoing the width kept
  const holder = group.parentElement;
  let room = Infinity;
  if (holder) {
    const style = getComputedStyle(holder);
    const right = holder.getBoundingClientRect().right - parseFloat(style.paddingRight) - parseFloat(style.borderRightWidth);
    const space = Math.floor(right - summary.getBoundingClientRect().left);
    if (space > 0) {
      room = space;
    }
  }
  const kept = (px) => `${Math.min(px, room)}px`;
  summary.style.minWidth = kept(session.groupWidths.get(key) ?? 0);
  const wide = Math.ceil(summary.getBoundingClientRect().width);
  if (wide > (session.groupWidths.get(key) ?? 0)) {
    session.groupWidths.set(key, wide);
    summary.style.minWidth = kept(wide);
  }
}

/** One button for an action's many options, which opens them in a list
 * over what is below; kept open as the screen is drawn again. */
function actGroup(detail, key, entries) {
  // Of what the list shows: the same choice is one entry, "Wield Javelin ×8"
  const count = entries.length;
  return h(
    "details",
    {
      className: "act-group",
      key: `group:${key}`,
      "data-group": key,
      open: session.actGroupOpen === key,
      ref: (node) => {
        opened(session.actGroupOpen === key)(node);
        keepWidth(node, key);
      },
      ontoggle: (event) => {
        const group = event.currentTarget;
        // In To hand the list opens above it, over its button
        if (group.open && group.closest(".to-hand")) {
          group.style.setProperty("--group-left", `${group.querySelector("summary").offsetLeft}px`);
        }
        if (group.open) {
          session.actGroupOpen = key;
        } else if (session.actGroupOpen === key) {
          session.actGroupOpen = null;
        }
      },
      onkeydown: (event) => {
        const group = event.currentTarget;
        if (event.key === "Escape" && group.open) {
          group.open = false;
          group.querySelector("summary")?.focus();
        }
      },
    },
    h("summary", {}, countedLabel(sharedLabel(entries.map((e) => e.option.label), entries[0].option.action), count)),
    // Taking one closes the list
    h(
      "div",
      {
        className: "act-group-list",
        onclick: (event) => {
          session.actGroupOpen = null;
          event.currentTarget.parentElement.open = false;
        },
      },
      ...entries.map((e) => actFor(detail, e.option, e.count)),
    ),
  );
}

/** An entity type as words, "magic item" for `magic_item`, never as the game keys it. */
function typeWords(type) {
  return String(type).replace(/_/g, " ");
}
