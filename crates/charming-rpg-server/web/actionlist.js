// A player's list of actions, grouped by what they cost in a turn: one entry
// for each action, whatever its targets, sources or slot levels, with what
// cannot be done now folded away (see Playing in docs/page/playing.md).
import { session } from "./app.js";
import { usedUp } from "./actions.js";
import { countedLabel, keepWidth, sharedLabel } from "./statuses.js";
import { h } from "./vdom.js";
import { opened } from "./vdom.js";

/** Where an action sits in a turn: the first of its costs which is a budget
 * filled again as a turn starts, as the game declares it (see Actions listed
 * by what they cost in docs/engine/worlds.md), or null if it costs none of them. */
export function turnCost(option) {
  return (option.costs ?? []).find((c) => c.turn !== undefined && c.turn !== null) ?? null;
}

/** The entries which are options of one action (and one who takes it), in
 * the order the first of each came. */
function bundles(entries) {
  const byKey = new Map();
  for (const entry of entries) {
    const key = `${entry.option.action}|${entry.option.actor ?? ""}`;
    byKey.set(key, [...(byKey.get(key) ?? []), entry]);
  }
  return [...byKey.entries()].map(([key, all]) => ({ key, entries: all }));
}

/** How many options a bundle lists: those which are the same choice are one
 * entry, "Wield Javelin ×8", so the count is of what the list shows (not 10
 * for a list of three, as a play-test found). */
const howMany = (bundle) => bundle.entries.length;

/** An action with this many options or more, after those which are the same
 * choice are one, is one entry which opens them: as in the GM's To hand. */
const MANY_OPTIONS = 3;

/** One bundle which can be taken: the button of an action with few options,
 * or a closed list of the options of one with many, headed by the words
 * they share, "Sacred Flame at …", which opens them, to choose a target, a
 * source or a slot after the action. Taking one closes it. */
function available(bundle, button) {
  if (bundle.entries.length < MANY_OPTIONS) {
    return bundle.entries.map((e) => button(e));
  }
  const key = bundle.key;
  const open = session.actionGroupOpen === key;
  return [h(
    "details",
    {
      className: "choose-group",
      key: `choose:${key}`,
      "data-group": key,
      open,
      ref: (node) => {
        opened(open)(node);
        keepWidth(node, key);
      },
      ontoggle: (event) => {
        if (event.currentTarget.open) {
          session.actionGroupOpen = key;
        } else if (session.actionGroupOpen === key) {
          session.actionGroupOpen = null;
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
    h("summary", {}, countedLabel(sharedLabel(bundle.entries.map((e) => e.option.label), bundle.entries[0].option.action), howMany(bundle))),
    h(
      "div",
      {
        className: "choose-group-list",
        onclick: (event) => {
          if (event.target.closest("button")) {
            session.actionGroupOpen = null;
            event.currentTarget.parentElement.open = false;
          }
        },
      },
      ...bundle.entries.map((e) => button(e)),
    ),
  )];
}

/** One bundle which cannot be taken, as one greyed button with why, not a
 * button for each of its options. */
function greyed(bundle, button) {
  if (bundle.entries.length < MANY_OPTIONS) {
    return bundle.entries.map((e) => button(e));
  }
  const first = bundle.entries[0];
  const label = sharedLabel(bundle.entries.map((e) => e.option.label), bundle.entries[0].option.action);
  return [button({ ...first, option: { ...first.option, label, note: null } }, countedLabel(label, howMany(bundle)))];
}

/** What an action is called in a line of reasons: its label up to what says
 * on whom, from where or at which level, "Cast Sanctuary" of "Cast
 * Sanctuary, from Cleric". */
function shortName(label) {
  return label.split(/,| on | at | from /)[0];
}

/** A reason in words for a line: a short budget, "Actions: needs 1, has 0",
 * is "no actions left". */
function reasonWords(why) {
  const short = /^(.+): needs (\d+), has (\d+)$/.exec(why);
  if (!short) {
    return why;
  }
  return Number(short[3]) === 0 ? `no ${short[1].toLowerCase()} left` : `needs ${short[2]} ${short[1].toLowerCase()}, has ${short[3]}`;
}

/** The actions which cost part of the turn and cannot be done now, one
 * line for each reason, where they are seen: "Dash, Dodge and 6 more: no
 * actions left". `null` when there are none. The housekeeping which costs
 * none of the turn stays in the fold (see Playing in docs/page/playing.md). */
function notNow(bundles) {
  const byReason = new Map();
  for (const b of bundles.filter((b) => turnCost(b.entries[0].option))) {
    const why = reasonWords(b.entries[0].option.unavailable);
    byReason.set(why, [...(byReason.get(why) ?? []), shortName(b.entries[0].option.label)]);
  }
  if (byReason.size === 0) {
    return null;
  }
  const SHOWN = 3;
  return h(
    "section",
    { className: "not-now", key: "not-now", "aria-label": "Not now" },
    h("h4", {}, "Not now"),
    ...[...byReason.entries()].map(([why, names]) => {
      const unique = [...new Set(names)];
      const more = unique.length - SHOWN;
      const listed = more > 0 ? `${unique.slice(0, SHOWN).join(", ")} and ${more} more` : unique.length > 1 ? `${unique.slice(0, -1).join(", ")} and ${unique[unique.length - 1]}` : unique[0];
      return h("p", { key: why }, h("strong", {}, listed), `: ${why}`);
    }),
  );
}

/** What a fight leaves out of its list: housekeeping, said to be for out of
 * a fight, still there to take. `null` when there is none. */
function housekeepingFold(bundles, button) {
  if (bundles.length === 0) {
    return null;
  }
  return h(
    "details",
    { className: "housekeeping", key: "housekeeping" },
    h("summary", {}, `Housekeeping, for out of a fight (${bundles.length})`),
    ...bundles.flatMap((b) => available(b, button)),
  );
}

/** A fold of what cannot be done now, with how many actions it holds. */
function fold(bundles, button, className, summary, key) {
  return h(
    "details",
    { className: `cannot-act ${className}`, key },
    h("summary", {}, summary),
    ...bundles.flatMap((b) => greyed(b, button)),
  );
}

/** The actions of the list, `entries` (see `sameActions`), `button` drawing
 * one: those which can be done now first, under what they cost in a turn
 * as the game says, "Actions", "Bonus actions", then those which cost none
 * of it, folded away when there are others, then those which cannot be done
 * now, folded away with how many. One who cannot act at all is said once.
 * In a fight, the actions the game calls housekeeping, wielding, preparing
 * a spell or sharing out treasure, are folded under Other, which they make
 * if nothing else does, so the fight's own are not lost among them.
 *
 * `turn` says whose turn it is, for a player in it, and `keep` is what is
 * remembered of it: the actions seen to be done in it, and the places in the
 * turn, "Actions", "Bonus actions", of the budgets which an action taken has
 * spent. What was offered and is now spent in one of those keeps its place
 * under its budget, greyed, so no button under the pointer comes to be
 * another as an action is taken (see Playing in docs/page/playing.md). */
export function groupedActions(entries, button, { fight = false, turn = null, keep = { who: null, keys: new Set(), places: new Set() } } = {}) {
  const out = [];
  // Where every action of one who acts is unavailable for one reason, that
  // they cannot act, it is said once, with the actions folded under it
  const byActor = new Map();
  for (const e of entries) {
    const key = e.option.actor ?? "";
    byActor.set(key, [...(byActor.get(key) ?? []), e]);
  }
  const rest = [];
  const cannot = [];
  for (const group of byActor.values()) {
    const why = group[0].option.unavailable;
    if (/ cannot act now(: |$)/.test(why ?? "") && group.every((e) => e.option.unavailable === why)) {
      cannot.push(h("details", { className: "cannot-act", key: `cannot:${why}` }, h("summary", {}, why), ...group.map((e) => button(e))));
    } else {
      rest.push(...group);
    }
  }
  // The game's order, as listed, though the actors were gathered
  rest.sort((a, b) => entries.indexOf(a) - entries.indexOf(b));
  const able = bundles(rest.filter((e) => e.option.unavailable == null));
  const kept = (b) => fight && b.entries.every((e) => e.option.housekeeping);
  const can = able.filter((b) => !kept(b));
  const housekeeping = able.filter(kept);
  // Out of a fight what is housekeeping is shown as it is, but does not make
  // an "Actions" section of its own, which would fold the rest under Other
  const tidy = (b) => !fight && b.entries.every((e) => e.option.housekeeping);
  const later = bundles(rest.filter((e) => e.option.unavailable != null));
  if (keep.who !== turn) {
    keep.who = turn;
    keep.keys = new Set();
    keep.places = new Set();
  }
  const seen = new Set(can.map((b) => b.key));
  for (const b of can) {
    if (turn !== null && turnCost(b.entries[0].option)) {
      keep.keys.add(b.key);
    }
  }
  // Spent in this turn, by an action taken, after being offered in it: still
  // where it was
  const spent = turn === null
    ? []
    : later.filter((b) => !seen.has(b.key) && keep.keys.has(b.key) && keep.places.has(turnCost(b.entries[0].option)?.turn));
  const cannotNow = later.filter((b) => !spent.includes(b));
  const placed = (b) => rest.indexOf(b.entries[0]);
  const costed = [...can.filter((b) => turnCost(b.entries[0].option) && !tidy(b)), ...spent].sort((a, b) => placed(a) - placed(b));
  if (costed.length === 0) {
    out.push(...can.flatMap((b) => available(b, button)));
  } else {
    const places = [...new Set(costed.map((b) => turnCost(b.entries[0].option).turn))].sort((a, b) => a - b);
    for (const place of places) {
      const those = costed.filter((b) => turnCost(b.entries[0].option).turn === place);
      const label = turnCost(those[0].entries[0].option).label;
      out.push(
        h(
          "section",
          { className: "cost-group", key: `cost:${place}`, "aria-label": label },
          h("h4", {}, label),
          ...those.flatMap((b) => (spent.includes(b) ? greyed(b, button) : available(b, button))),
        ),
      );
    }
    // What the game keeps in sight (`in_sight`) is listed after the headings,
    // above the fold, never in it
    const sighted = (b) => b.entries.every((e) => e.option.in_sight);
    const free = can.filter((b) => (!turnCost(b.entries[0].option) || tidy(b)) && !sighted(b));
    out.push(...can.filter((b) => !turnCost(b.entries[0].option) && sighted(b)).flatMap((b) => available(b, button)));
    if (free.length || housekeeping.length) {
      out.push(
        h(
          "details",
          { className: "cost-group other", key: "cost:other" },
          h("summary", {}, `Other, costing no part of the turn (${free.length + housekeeping.length})`),
          ...free.flatMap((b) => available(b, button)),
          housekeepingFold(housekeeping, button),
        ),
      );
    }
  }
  if (housekeeping.length && costed.length === 0) {
    out.push(
      h(
        "details",
        { className: "cost-group other", key: "cost:other" },
        h("summary", {}, `Other (${housekeeping.length})`),
        housekeepingFold(housekeeping, button),
      ),
    );
  }
  if (cannotNow.length >= 3) {
    out.push(notNow(cannotNow));
    const used = cannotNow.every((b) => b.entries.every((e) => usedUp(e.option)));
    out.push(fold(cannotNow, button, "used-up", `${cannotNow.length} ${used ? "used up" : "not available now"}`, "unavailable:actions"));
  } else {
    out.push(...cannotNow.flatMap((b) => greyed(b, button)));
  }
  return [...out, ...cannot];
}
