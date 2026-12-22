// The GM's screen: encounters, and running the turns of a fight.
import { act } from "./actions.js";
import { ask, dialog, el, session, trying } from "./app.js";
import { sheetContext, show, showLive } from "./dialogs.js";
import { choose, fightButtons, fightCommandsFor, nameOf } from "./entities.js";
import { partyCommands } from "./panels.js";
import { render } from "./play.js";
import { Sheet } from "./sheet.js";
import { partyKnows } from "./mapfog.js";
import { state as mapState } from "./mapstate.js";
import { currentMap, onCurrentMap, onMap, shownName } from "./table.js";
import { Prose, proseNodes } from "./prose.js";
import { Fragment, h, hbutton, hnamed, nodes } from "./vdom.js";
import { info, problem, request } from "./world.js";
import { possessive } from "./words.js";

/** The table with what the game offers on a creature in a fight, read now
 * if this window has not read it. */
async function withFightCommands(table) {
  if (table.fightCommands) {
    return table;
  }
  const got = await request("/commands?fight=true").catch(() => ({ commands: [], fits: {} }));
  return { ...table, fightCommands: got.commands, fightFits: got.fits ?? {} };
}

export async function encounter(start) {
  if (!start) {
    // Ending it with creatures of the GM's still in the order is asked once,
    // as a click on the wrong button ends a fight (see The GM's table on the
    // page in docs/page/gm-screen.md)
    // Those the game says are down, as dead, are out of the fight already,
    // and the GM is not asked of them
    const down = new Set(session.summary.turns?.down ?? []);
    const standing = (session.summary.turns?.slots ?? [])
      .map((id) => session.table?.entities.find((e) => e.id === id))
      .filter((e) => e && !e.seat && !down.has(e.id));
    if (standing.length > 0) {
      const names = standing.map((e) => nameOf(session.table, e.id)).join(", ");
      const many = standing.length === 1 ? "is" : "are";
      // What the game offers on each still standing, as Yield, which asks the
      // question again once it has run
      const table = await withFightCommands(session.table);
      const each = standing.filter((e) => fightCommandsFor(table, e.id).length);
      const closeAsk = () => document.getElementById("ask-dialog").close();
      const offered = each.length
        ? [el(
          "ul",
          { className: "end-fight-commands" },
          ...each.map((e) =>
            el(
              "li",
              {},
              `${nameOf(table, e.id)} `,
              ...nodes(fightButtons(table, e, { afterwards: () => encounter(false), before: closeAsk })),
            )),
        )]
        : [];
      if (!(await ask([`End the encounter? ${names} ${many} still in the fight.`, ...offered], "End the encounter", "Keep fighting", { danger: true }))) {
        return;
      }
    }
    let ended = false;
    await act(async () => {
      const outcome = await request("/encounters/current", { method: "POST", body: { start } });
      ended = outcome.kind === "accepted";
      return outcome;
    });
    // What a fight's end calls for, experience, treasure or a rest, offered
    // as it ends, for the whole party (see The GM's commands on the page in
    // docs/page/gm-screen.md)
    // It comes back after each, so experience and treasure are given in
    // turn, until the GM closes it; but not over a request for time, as a
    // rest makes, which waits for the GM's Approve
    const offer = (again = false) => {
      if (again && session?.summary?.time_request) {
        return;
      }
      const commands = session?.table ? partyCommands(session.table, "For the party, now the fight is over", () => offer(true), "fight") : null;
      // The treasure of the prepared encounters which made it up, in one
      // press (see The fight's end in PAGE.md)
      const treasure = session?.table ? treasureOffer((session.table.prepared ?? []).filter((e) => e.last), () => offer(true)) : null;
      // Free move the GM turned off, as the fight started or at any time, is
      // said, with one press to turn it back on; never turned on by itself
      const free = session?.summary?.free_move;
      const freeBack = free && !free.on && free.set_by === "gm"
        ? h(
          "section",
          { className: "view-panel free-move-back", "aria-label": "Free move" },
          h("p", {}, "Free move is off, so players move only by the game's actions."),
          hbutton("Turn free move back on", () => act(async () => {
            const outcome = await request("/edits", { method: "POST", body: { kind: "free_move", on: true } });
            dialog.close();
            return outcome;
          }), "main"),
        )
        : null;
      if (commands || treasure || freeBack) {
        // Which it was, if prepared encounters began it (see The whole party
        // in PAGE.md)
        const which = session.summary?.last_encounter;
        show(which ? `${which} has ended` : "The encounter has ended", h(Fragment, null, freeBack, treasure, commands));
      }
    };
    if (ended) {
      offer();
    }
    return;
  }
  startEncounter();
}

/** A line for each of `encounters` which has treasure to give through the
 * rules and has not given it: one button, "Give the treasure: 110 gold, a
 * jade fish", and nothing where there is none (see The fight's end in
 * PAGE.md). `then` is called once it is given and the world is read again. */
export function treasureOffer(encounters, then = null) {
  const owing = encounters.filter((e) => e.started && e.gives && !e.given);
  if (!owing.length) {
    return null;
  }
  return h(
    "section",
    { className: "view-panel treasure-offer", "aria-label": "Treasure" },
    h("h3", {}, "Treasure"),
    ...owing.map((e) =>
      h(
        "div",
        { className: "buttons", key: e.name },
        owing.length > 1 ? h("span", {}, `${e.label}: `) : null,
        hbutton(e.rewards ? `Give the treasure: ${e.rewards}` : "Give the treasure", () => giveTreasure(e, then), "main"),
      )
    ),
    h("p", { className: "hint" }, "It goes to the party, through the game's rules. Give each thing by its own command instead to choose."),
  );
}

/** The GM gives a prepared encounter's treasure in one press, and is told
 * what it gave, in the words of its Log lines. */
async function giveTreasure(prepared, then) {
  let went = false;
  await act(async () => {
    const ran = await request(`/encounters/${encodeURIComponent(prepared.name)}/treasure`, { method: "POST", body: {} });
    if (ran.kind === "accepted") {
      went = true;
      dialog.close();
      if (ran.said?.length) {
        info(`${prepared.label}: ${ran.said.join(" ")}`);
      }
    }
    return ran;
  });
  if (went) {
    then?.();
  }
}

/** What the Start dialogs say when free move is on: it stays on into the
 * fight, so moving there does not use the rules, with a tick to turn it off as
 * the fight starts (see Free move in docs/engine/maps.md). `off()` is true if ticked. */
function freeMoveNote() {
  // As the map shown says (see Free move in docs/engine/maps.md)
  const free = session.summary.free_move;
  if (!(free?.maps?.[mapState.map?.id] ?? free?.on)) {
    return { note: null, off: () => false };
  }
  const box = el("input", { type: "checkbox" });
  const note = el(
    "div",
    { className: "free-move-note hint" },
    el("p", {}, "Free move is on, so moving in the fight will not use the rules: no opportunity attacks, no movement spent."),
    el("label", { className: "pick" }, box, "Turn free move off as it starts"),
  );
  return { note, off: () => box.checked };
}

/** Turns free move off, as the GM's choice, if the dialog asked to. */
async function freeMoveOff(off) {
  if (off) {
    await request("/edits", { method: "POST", body: { kind: "free_move", on: false } });
  }
}

/** Of those the game ticks to take part, those on the map the GM is looking
 * at, and on it, those the party knows of: a seat's character on another
 * map, and a creature two rooms away which nobody of the party has seen, are
 * not in the fight the GM is starting (they may be ticked by hand). Where
 * that leaves nobody, as when the GM looks at a map the party is not on, it
 * is the game's own list. */
function ticksOnThisMap(ticked) {
  const here = ticked.filter((id) => onMap(session.table, id, session.mapId));
  const tokens = mapState.map?.id === session.mapId ? mapState.map.tokens : [];
  const seen = here.filter((id) => partyKnows(tokens.find((t) => t.id === id)?.at) !== false);
  return seen.length > 0 ? seen : here.length > 0 ? here : ticked;
}

/** The GM ticks who takes part, those near the players' characters first.
 * `chosen`, those chosen on the map, if any, are ticked instead. */
export async function startEncounter(chosen = []) {
  const table = session.table;
  let part;
  try {
    part = await request("/encounters/current");
  } catch (e) {
    problem(e.message);
    return render();
  }
  // How hard it looks, as the game system says, again as the ticks change
  // (see Turns and Encounters in docs/engine/turns.md).
  const hard = el("p", { className: "difficulty" }, part.difficulty ? `Difficulty: ${part.difficulty}` : "");
  const ticked = () =>
    boxes.map((b) => b.querySelector("input")).filter((b) => b.checked).map((b) => Number(b.value));
  const rework = async () => {
    if (part.difficulty == null) {
      return;
    }
    await trying(hard, async () => {
      const now = await request(`/encounters/current?with=${ticked().join(",")}`);
      hard.textContent = `Difficulty: ${now.difficulty}`;
    });
  };
  const free = freeMoveNote();
  const ticks = ticksOnThisMap(part.ticked);
  const boxes = part.could.map((id) => {
    const on = chosen.some((c) => part.could.includes(c)) ? chosen.includes(id) : ticks.includes(id);
    const box = el("input", { type: "checkbox", checked: on, value: String(id), onchange: rework });
    return el("label", { className: "pick" }, box, nameOf(table, id));
  });
  if (chosen.some((c) => part.could.includes(c)) || ticks.length !== part.ticked.length) {
    rework();
  }
  show(
    "Start an Encounter",
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const with_ = ticked();
          // Focus then not on Start encounter, now End encounter
          act(async () => {
            await freeMoveOff(free.off());
            const started = await request("/encounters/current", { method: "POST", body: { start: true, with: with_ } });
            dialog.close();
            return started;
          }).then(focusUp);
        },
      },
      el("p", {}, "Who takes part:"),
      ...boxes,
      hard,
      free.note,
      el("button", { type: "submit", className: "main" }, "Start"),
    ),
  );
}

/** A prepared encounter's creatures in words, those of the same kind counted
 * together, e.g. two groups of two goblins as "4 × Goblin warrior", in the
 * order they first come. A creature of the scenario's own is named apart from
 * its kind by a number, "Goblin warrior 2": counted with the kind when the
 * kind is there, or when several share it. One whose number is rolled as it
 * starts says its dice, "1d4 × Goblin warrior". */
export function creaturesInWords(creatures) {
  const labels = creatures.map((c) => c.label);
  const kindOf = (c) => {
    const base = c.label.replace(/ \d+$/, "");
    const same = labels.filter((l) => l === base || l.replace(/ \d+$/, "") === base).length;
    return c.entity && base !== c.label && same > 1 ? base : c.label;
  };
  const counts = new Map();
  for (const c of creatures) {
    if (c.dice) {
      counts.set(`${c.dice} × ${c.label}`, null);
    } else {
      counts.set(kindOf(c), (counts.get(kindOf(c)) ?? 0) + c.count);
    }
  }
  return [...counts].map(([label, n]) => (n > 1 ? `${n} × ${label}` : label)).join(", ");
}

/** The scenario's prepared encounters, each with Start, or, while one
 * runs, with Add to the fight, which brings its creatures into it (see The
 * `encounter` block in MVP44.md). */
export function preparedList(table, running) {
  if (!table.prepared?.length) {
    return null;
  }
  const what = (e) => creaturesInWords(e.creatures);
  // Once started, adding it again is offered as that, and asks first
  const start = (e) => {
    if (running) {
      return e.started
        ? hnamed(hbutton("Add again", () => startPrepared(e, true), "small"), `Add ${e.label} to the fight again`)
        : hnamed(hbutton("Add to the fight", () => startPrepared(e, true), "small main"), `Add ${e.label} to the fight`);
    }
    return e.started
      ? hnamed(hbutton("Start again", () => startPrepared(e), "small"), `Start ${e.label} again`)
      : hnamed(hbutton("Start", () => startPrepared(e), "small main"), `Start ${e.label}`);
  };
  const item = (e) => h(
    "li",
    { key: e.name },
    h("strong", {}, e.label),
    e.place != null ? ` in ${nameOf(table, e.place)}` : "",
    e.started ? " (started)" : "",
    h("br"),
    what(e),
    h("p", { className: "prepared-starts" }, startsWords(table, e)),
    e.notes ? h(Prose, { text: e.notes, className: "hint" }) : " ",
    // Once it has started, what there is to find
    e.started && e.treasure ? h("div", { className: "hint prepared-treasure" }, "Treasure: ", h(Prose, { text: e.treasure, className: "prose-run" })) : null,
    e.started && e.gives
      ? e.given
        ? h("div", { className: "hint prepared-treasure-given" }, "Its treasure is given.")
        : hbutton(e.rewards ? `Give the treasure: ${e.rewards}` : "Give the treasure", () => giveTreasure(e), "small")
      : null,
    start(e),
  );
  // Those on the map shown first; the rest folded, by their maps
  const map = currentMap();
  const here = map == null ? table.prepared : table.prepared.filter((e) => onCurrentMap(table, e.place));
  const elsewhere = map == null ? [] : table.prepared.filter((e) => !onCurrentMap(table, e.place));
  return h(
    "div",
    { className: "prepared" },
    h("h4", {}, map == null ? "Prepared encounters" : `Prepared encounters on ${nameOf(table, map)}`),
    here.length ? h("ul", {}, ...here.map(item)) : h("p", { className: "hint" }, "None on this map."),
    elsewhere.length
      ? h(
        "details",
        { className: "prepared-elsewhere" },
        h("summary", {}, `On other maps (${elsewhere.length})`),
        h("ul", {}, ...elsewhere.map(item)),
      )
      : null,
  );
}

/** When a prepared encounter starts, in words: each trigger which starts
 * it, where it is and whether it has fired, each rule, and the GM, e.g.
 * "Starts when someone enters The far wall, on The Cellar, or when you start
 * it". */
function startsWords(table, e) {
  const moment = {
    enter: "when someone enters",
    leave: "when someone leaves",
    stop: "when someone stops on",
    step: "when someone steps on",
    turn: "when a turn starts on",
    turn_end: "when a turn ends on",
    sees: "when someone sees",
    action: "when someone acts on",
  };
  const map = currentMap();
  const said = (e.starts ?? []).map((s) => {
    if (s.kind === "rule") {
      return `by the rule ${s.name.replaceAll("_", " ")}`;
    }
    const where = s.place ? `${moment[s.on] ?? "by the trigger at"} ${s.place}` : `by the trigger ${s.label}`;
    const on = s.map === map ? "" : `, on ${nameOf(table, s.map)}`;
    const state = s.spent ? " (it has fired)" : s.enabled ? "" : " (it is off)";
    return `${where}${on}${state}`;
  });
  return `Starts ${[...said, "when you start it"].join(", or ")}.`;
}

/** Opens the Start dialog of the prepared encounter named, as its Start on
 * the Turns tab does, e.g. for one a roll on a table of wandering creatures
 * chose (see Random tables in docs/dsl/tables.md). */
export async function startPreparedNamed(name) {
  const prepared = session.table?.prepared?.find((e) => e.name === name);
  if (!prepared) {
    problem(`There is no prepared encounter ${name.replaceAll("_", " ")} to start.`);
    return;
  }
  await startPrepared(prepared, Boolean(session.summary?.turns));
}

/** The GM starts a prepared encounter: its creatures ticked, beside those
 * who could take part as for any Encounter. Nothing is made until they
 * start it. */
async function startPrepared(prepared, running) {
  if (prepared.started && !(await ask(`${prepared.label} has been started before. Start it again?`, "Start it again", "Do not start"))) {
    return;
  }
  const table = session.table;
  const at = (query) => `/encounters/current?prepared=${encodeURIComponent(prepared.name)}${query}`;
  let part;
  try {
    part = await request(at(""));
  } catch (e) {
    problem(e.message);
    return render();
  }
  const hard = el("p", { className: "difficulty" }, part.difficulty ? `Difficulty: ${part.difficulty}` : "");
  // What its creatures are worth, against the budget of those beside them
  // (see What a creature is worth in MVP44.md)
  const worthText = (worth) => {
    if (!worth) {
      return "";
    }
    const budget = (worth.budget ?? []).map((t) => (t.label ? `${t.label} ${t.value}` : t.value)).join(", ");
    return `${worth.label} ${worth.total}${budget ? `, of a budget of ${budget}` : ""}${worth.error ? ` (no budget: ${worth.error})` : ""}`;
  };
  const worth = el("p", { className: "worth" }, worthText(part.worth));
  const free = freeMoveNote();
  // Each made from a definition says how many come, which the GM may
  // change: a number written, or empty for its dice, rolled as it starts
  const howMany = new Map();
  const creatures = prepared.creatures.map((c) => {
    const box = el("input", { type: "checkbox", checked: true, value: c.name, onchange: () => rework() });
    const said = c.dice ? `${c.dice} × ${c.label}` : c.count > 1 ? `${c.count} × ${c.label}` : c.label;
    if (c.entity != null) {
      return el("label", { className: "pick" }, box, said);
    }
    const number = el("input", {
      type: "number",
      min: 0,
      max: 100,
      step: 1,
      className: "how-many",
      value: c.dice ? "" : String(c.count),
      placeholder: c.dice ?? "",
      onchange: () => rework(),
    });
    number.setAttribute("aria-label", `How many ${c.label}${c.dice ? `, or empty to roll ${c.dice}` : ""}`);
    howMany.set(c.name, { number, written: c.dice ? "" : String(c.count) });
    return el("div", { className: "pick how-many-line" }, el("label", {}, box, said), el("label", {}, "How many ", number));
  });
  // The numbers the GM changed, by creature, e.g. `{ skeletons: 3 }`
  const counts = () =>
    Object.fromEntries(
      [...howMany]
        .filter(([, h]) => h.number.value.trim() !== "" && h.number.value !== h.written)
        .map(([name, h]) => [name, Math.max(0, Math.min(100, Math.round(Number(h.number.value))))]),
    );
  // Those already in the world, but a scenario entity among the creatures
  const others = part.could.filter((id) => !prepared.creatures.some((c) => c.entity === id));
  const boxes = others.map((id) => {
    const box = el("input", { type: "checkbox", checked: part.ticked.includes(id), value: String(id), onchange: () => rework() });
    return el("label", { className: "pick" }, box, nameOf(table, id));
  });
  const values = (labels, checked) =>
    labels.map((l) => l.querySelector("input")).filter((b) => b.checked === checked).map((b) => b.value);
  const rework = async () => {
    if (part.difficulty == null && !part.worth) {
      return;
    }
    await trying(hard, async () => {
      const leaveOut = values(creatures, false);
      const chosen = Object.entries(counts()).map(([name, n]) => `${encodeURIComponent(name)}:${n}`);
      const now = await request(
        at(`&with=${values(boxes, true).join(",")}&leave_out=${leaveOut.map(encodeURIComponent).join(",")}&counts=${chosen.join(",")}`),
      );
      hard.textContent = now.difficulty == null ? "" : `Difficulty: ${now.difficulty}`;
      worth.textContent = worthText(now.worth);
    });
  };
  show(
    running ? `Add ${prepared.label} to the fight` : `Start ${prepared.label}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const body = {
            start: true,
            prepared: prepared.name,
            with: values(boxes, true).map(Number),
            leave_out: values(creatures, false),
            counts: counts(),
          };
          // Focus then not on its Start, now Add again, which would add it twice
          act(async () => {
            await freeMoveOff(free.off());
            const started = await request("/encounters/current", { method: "POST", body });
            dialog.close();
            return started;
          }).then(focusUp);
        },
      },
      prepared.notes ? el("div", { className: "hint" }, ...proseNodes(prepared.notes)) : null,
      // What the GM reads out as it starts, set apart, and what there is
      // to find
      prepared.read_aloud
        ? el("figure", { className: "read-aloud" }, el("figcaption", {}, "Read aloud"), el("blockquote", {}, ...proseNodes(prepared.read_aloud)))
        : null,
      prepared.treasure ? el("div", { className: "hint" }, "Treasure: ", ...proseNodes(prepared.treasure, { className: "prose-run" })) : null,
      prepared.problems?.length ? el("p", { className: "hint prepared-problems", role: "alert" }, `Some of these words could not be worked out: ${prepared.problems.join("; ")}`) : null,
      el("p", {}, "Made as it starts:"),
      ...creatures,
      el("p", {}, "Also taking part:"),
      ...boxes,
      hard,
      worth,
      free.note,
      el("button", { type: "submit", className: "main" }, running ? "Add to the fight" : "Start"),
    ),
  );
}

export function turnDo(body) {
  act(() => request("/turn", { method: "POST", body }));
}

/** One slot of the order, with the GM's controls for it: its Initiative,
 * its name, which chooses it, whether it is up or on deck, and its line (see
 * The GM's table on the page in docs/page/gm-screen.md). */
export function slotLine(table, turns, i) {
  const id = turns.slots[i];
  const controls = id == null
    ? []
    : [
      // Their turn now, as one hidden opens a fight; who was up goes next
      i !== turns.current
        ? hnamed(hbutton("Now", () => turnDo({ kind: "now", slot: id }), "small"), `Give the turn now to ${nameOf(table, id)}`)
        : null,
      // Earlier and Later, as "Up" is whose turn it is
      i > 0
        ? hnamed(hbutton("Earlier", () => turnDo({ kind: "move", slot: id, before: turns.slots[i - 1] }), "small"), `Move ${nameOf(table, id)} earlier in the order`)
        : null,
      i < turns.slots.length - 1
        ? hnamed(hbutton("Later", () => turnDo({ kind: "move", slot: id, after: turns.slots[i + 1] }), "small"), `Move ${nameOf(table, id)} later in the order`)
        : null,
      hbutton("Remove", () =>
        act(() => request("/encounters/current", { method: "POST", body: { leave: id } })), "small"),
      // What the game offers on one in the fight, as Yield
      fightButtons(table, { id, name: nameOf(table, id) }),
    ];
  const held = id == null ? null : (turns.held ?? []).find((w) => w.who === id);
  const form = (table.turnForms ?? []).find((f) => f.place.slot === i);
  const up = i === turns.current;
  const next = !up && form?.place.next === true;
  // Those the game says are down, as the dead are, marked as such where the
  // GM reads the order, not told only by being listed (see `token`'s `down`)
  const down = id != null && (turns.down ?? []).includes(id);
  const name = id == null
    ? h("span", { className: "slot-name" }, turns.order[i])
    : h("button", {
      type: "button",
      className: "slot-name",
      "data-find": id,
      onclick: () => choose({ id }),
      "aria-current": table.chosen?.id === id ? "true" : null,
    }, nameOf(table, id));
  return h(
    "li",
    // Kept by whose slot it is, so a button pressed as the order changes
    // takes the one it said
    { key: `${id ?? ""}:${turns.order[i]}`, className: `${up ? "now" : next ? "on-deck" : ""}${down ? " is-down" : ""}`.trim() },
    h("div", { className: "slot-head" },
      h("span", { className: "slot-initiative", title: "Initiative" }, form?.place.initiative ?? ""),
      name,
      form?.place.ranked ? h("span", { className: "why" }, ` (${form.place.ranked})`) : null,
      up ? h("span", { className: "slot-mark up" }, "Up") : next ? h("span", { className: "slot-mark deck" }, "On deck") : null,
      down ? h("span", { className: "slot-mark down", title: "Down: out of the fight" }, "Down") : null,
      id != null && session.summary.rules_play.includes(id) ? h("span", { className: "why" }, " (the rules)") : null,
      ...controls,
    ),
    // Its own Attack is by its name, so its strip does not offer it again
    form ? Sheet.form(form, { ...formContext(), covered: new Set(id == null ? [] : fightCommandsFor(table, id).map((c) => c.command)) }) : null,
    held
      ? h(
        "div",
        { className: "held" },
        `Ready: ${held.label}. ${held.waits_for}. `,
        hbutton("Fire", () => turnDo({ kind: "fire", who: id }), "small"),
      )
      : null,
  );
}

/** What a form on the page can kind: explain its values as drawn in its
 * place. Its name is drawn by the place, which chooses it. */
export function formContext() {
  const ctx = sheetContext();
  return {
    ...ctx,
    title: false,
    act: null,
    ask: (cell, m) => {
      if (cell.attribute) {
        return request(`/entities/${cell.entity}/explain/${encodeURIComponent(cell.attribute)}`);
      }
      const root = `/entities/${m.subject}/sheet/${encodeURIComponent(m.sheet)}`;
      const path = cell.path.split("/").map(encodeURIComponent).join("/");
      return request(`${root}/explain/${path}?place=${encodeURIComponent(m.place.name)}`);
    },
  };
}

/** The last few ticks, which the GM can undo back to. The list follows the
 * world, as others' actions come, and each button says which last entry it
 * was drawn at, so one pressed before the list is drawn again undoes nothing
 * (see Undo in docs/API.md). */
export async function undoList() {
  let empty = false;
  try {
    await showLive("Undo", async () => {
      const list = await request("/undo");
      empty = list.undo.length === 0;
      if (empty) {
        return [h("p", {}, "There is nothing to undo.")];
      }
      return [
        h("p", {}, "Undoing one undoes everything after it too. The dice go back with it."),
        h(
          "ol",
          { className: "undo" },
          ...list.undo.map((u, i) =>
            h(
              "li",
              { key: u.tick },
              hbutton(i === 0 ? `Undo ${u.what}` : `Undo back to ${u.what}`, () =>
                act(async () => {
                  const undone = await request("/undo", {
                    method: "POST",
                    body: { to: u.tick, expect: list.last_entry },
                  });
                  dialog.close();
                  return undone;
                })),
              i > 0 ? h("span", { className: "why" }, ` and the ${i} after it`) : null,
            )
          ),
        ),
      ];
    });
  } catch (e) {
    problem(e.message);
    return render();
  }
  if (empty) {
    dialog.close();
    info("There is nothing to undo.");
    render();
  }
}

/** Switches who plays: the GM's mode, or a character the rules play. */
export function handOver(body) {
  act(() => request("/edits", { method: "POST", body }));
}

/** While the GM is automatic, said beside the turn's buttons, as the rules
 * then take every turn nobody plays the moment it comes, with the switch to
 * manual there (see The GM's hands free in docs/engine/gm.md). */
export function autoGmNote() {
  if (session.summary.gm !== "auto") {
    return null;
  }
  return h(
    "p",
    { className: "auto-gm" },
    h("strong", {}, "Automatic GM: "),
    "the rules take every turn no player has, as soon as it comes. ",
    hnamed(hbutton("Run them myself", () => handOver({ kind: "gm", mode: "manual" }), "small"), "Run them myself: switch to a manual GM"),
  );
}

export async function runTurn(what) {
  const pressed = document.activeElement;
  await act(() => request("/turn", { method: "POST", body: { kind: what } }));
  if (what === "rules") {
    await saidWhenNothing();
  }
  // The button pressed now ends the next one's turn, so a second press
  // would do that by surprise
  if (document.activeElement === pressed || document.activeElement === document.body) {
    focusUp();
  }
}

/** What the rules did on the turn just taken, if nothing, said where the GM
 * is looking, as the Turns tab says it under What the rules did: a turn the
 * rules take for a character they have nothing for ends with no word of it
 * elsewhere, and looks as though the button did nothing. */
async function saidWhenNothing() {
  if (session.message?.error) {
    return;
  }
  const did = await request("/turn").catch(() => null);
  const last = did?.by_rules?.at(-1);
  if (last && last.lines.length === 0 && last.nothing) {
    info(last.nothing);
    render();
  }
}

/** Puts focus somewhere safe after a command of the GM's whose button now
 * does the next thing, or has gone: the words saying who is up, or else the
 * tab shown (see Focus after the GM acts in PAGE.md). */
export function focusUp() {
  const up = document.querySelector(".to-hand-up, .turns-up") ?? document.querySelector('.gm-tabs [role="tab"][aria-selected="true"]');
  up?.focus({ preventScroll: true });
}

/** What the rules did in the turns they took since someone else last ended
 * one: each turn's Event Log lines, with Undo beside it while its tick can
 * be undone (see What the rules did, said in docs/engine/gm.md). */
export function rulesDidPanel(table) {
  const did = table.help?.by_rules ?? [];
  if (did.length === 0) {
    return null;
  }
  const name = (id) => {
    const row = table.entities.find((e) => e.id === id);
    return row ? shownName(table, row) : `#${id}`;
  };
  return h(
    "section",
    { className: "view-panel rules-did", "aria-label": "What the rules did" },
    h("h3", {}, "What the rules did"),
    ...did.map((turn, i) =>
      h(
        "div",
        { className: "rules-turn", key: `${turn.tick}:${i}` },
        h(
          "div",
          { className: "rules-turn-head" },
          h("strong", {}, name(turn.who)),
          turn.undo ? undoButton(turn, name(turn.who)) : null,
        ),
        turn.lines.length
          ? h("div", { className: "lines" }, ...turn.lines.map((l) => h("p", {}, l)))
          : h("p", { className: "why" }, turn.nothing ?? "Nothing to say."),
      )
    ),
  );
}

/** Undo beside a turn the rules took, named for whose turn it was. */
function undoButton(turn, who) {
  return h(
    "button",
    {
      type: "button",
      onclick: () => undoRulesTurn(turn, who),
      "aria-label": `Undo ${possessive(who)} turn`,
      title: `Undo ${turn.undo}, and everything after it`,
    },
    "Undo",
  );
}

/** Undoes the tick a turn the rules took was in, and every tick after it. */
async function undoRulesTurn(turn, who) {
  if (!(await ask(`Undo ${possessive(who)} turn? This undoes ${turn.undo}, and everything after it.`, "Undo the turn", "Keep it", { danger: true }))) {
    return;
  }
  act(() => request("/undo", { method: "POST", body: { to: turn.tick } }));
}
