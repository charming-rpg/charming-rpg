// Triggers made and edited on the map (see Triggers in docs/engine/maps.md).
import { button, dialog, el, session } from "./app.js";
import { show } from "./dialogs.js";
import { paramField, valueParts } from "./entities.js";
import { problem } from "./world.js";
import { fromServer } from "./mapgeometry.js";
import { pointIn } from "./mapinput.js";
import { edit } from "./mapmoving.js";
import { snapped } from "./mappaint.js";
import { same } from "./mapruler.js";
import { state } from "./mapstate.js";

/** The ending the Endings tab asked a trigger for: Add a trigger, in the
 * world made to draw the maps in, has End the scenario chosen with it
 * until a trigger is saved. */
export const aimed = { ending: null };

/** What a right-click is on: a token, a region or just a cell. */
function placesAt(point, target) {
  const node = target?.closest?.(".token, .barrier-knob");
  const id = node ? Number(node.dataset.id) : null;
  const thing = state.map.tokens.find((t) => t.id === id) ?? state.map.barriers.find((b) => b.id === id) ?? null;
  const at = pointIn(point);
  const cell = at && state.map.grid.kind === "measured" ? snapped(at) : at;
  const regions = cell
    ? state.map.regions.filter((r) => (r.cells ?? []).some((c) => same(c, cell)))
    : [];
  const options = [];
  if (thing) {
    const reach = String(state.map.grid.scale ?? state.map.grid.step);
    options.push({ label: `Around ${thing.name}`, thing, add: { around: thing.id, range: reach }, name: thing.name });
  }
  regions.forEach((r) => options.push({ label: r.label, add: { region: r.name }, name: r.label }));
  if (cell) {
    const name = `the spot at ${cell[0]}, ${cell[1]}`;
    options.push({ label: `This cell (${cell[0]}, ${cell[1]})`, add: { cells: [cell] }, name });
  }
  return options;
}

/** **Add a trigger**: where, when, who, what happens, a note and how often,
 * each with a default (see Triggers for the GM in docs/page/maps.md). It writes no
 * expressions: the page says what it chose, and the engine builds the
 * trigger from it. */
export function remindMe(point, target) {
  const places = placesAt(point, target);
  if (places.length === 0) {
    return;
  }
  return triggerDialog({ places });
}

/** Add a trigger where no world is: the workshop's drawing of a design's map
 * (see Drawing a design's maps in docs/page/gm-screen.md). The form is the
 * same; `host` says what is different, `{ map, offers, send, say }`: the map
 * as the design has it, a promise of the offers worked out from the design
 * alone, a sender of the `trigger` edit, answering what the server said of it
 * (or null), and where the GM is told what was made. */
export function addTriggerIn(host, places) {
  return triggerDialog({ places, host });
}

/** Changes a trigger: all its questions, prefilled, for one the page could
 * have made, and its name, note and stop for one written in the text. */
export function editTrigger(trigger) {
  return triggerDialog({ trigger });
}

const REPEATS = [["once", "Once"], ["each", "Every time"], ["each_entity", "Once for each"]];

/** The questions of what happens: only a reminder, or one thing the game
 * offers, with its values asked for as a command's are. `chosen` is what
 * a trigger does now. */
function whatHappens(offers, chosen, fresh = false) {
  const kinds = [{ value: "remind", label: "Only remind me" }];
  const sections = new Map();
  const values = el("div", { className: "map-trigger-values" });
  let reads = [];
  for (const event of offers.events) {
    kinds.push({ value: `event:${event.name}`, label: event.label });
    sections.set(`event:${event.name}`, () => {
      const args = chosen?.kind === "event" && chosen.event === event.name ? chosen.args : {};
      const made = event.params.map((p) => paramField(null, { ...p, default: args[p.name] ?? p.default }));
      reads = event.params.map((p, i) => [p.name, made[i].read]);
      // Said where the values are, so a GM does not take it for more than it is
      const only = el("p", { className: "hint" }, "Sent to whoever sets it off, as it is. It is not hidden, so it cannot be found or disarmed.");
      return [...made.map((m) => m.control), only];
    });
  }
  const aside = new Map();
  if (offers.places.length) {
    const place = el("select", { ariaLabel: "Destination" },
      ...offers.places.map((p) => el("option", { value: String(p.id) }, p.name)));
    if (chosen?.kind === "move") {
      place.value = String(chosen.to);
    }
    kinds.push({ value: "move", label: "Move them to" });
    aside.set("move", place);
  }
  // Offered always, so a GM knows it is there: with none made, it says so
  const fight = el("select", { ariaLabel: "Encounter to start", disabled: offers.encounters.length === 0 },
    ...offers.encounters.map((e) => el("option", { value: e.name }, e.label)));
  if (chosen?.kind === "encounter") {
    fight.value = chosen.encounter;
  }
  kinds.push({ value: "encounter", label: "Start an encounter", disabled: offers.encounters.length === 0 });
  aside.set("encounter", offers.encounters.length ? fight : el("span", { className: "hint" }, "None yet: make one in the workshop's Encounters."));
  // The scenario's endings: what a trap or a door ends it with
  const endings = offers.endings ?? [];
  const ending = el("select", { ariaLabel: "Ending", disabled: endings.length === 0 },
    ...endings.map((e) => el("option", { value: e.name }, e.label)));
  const aim = fresh ? aimed.ending : null;
  const wanted = chosen?.kind === "end_scenario" ? chosen.ending : aim;
  if (wanted && endings.some((e) => e.name === wanted)) {
    ending.value = wanted;
  }
  kinds.push({ value: "end_scenario", label: "End the scenario with", disabled: endings.length === 0 });
  aside.set("end_scenario", endings.length ? ending : el("span", { className: "hint" }, "None yet: make one in the workshop's Endings."));
  const now = chosen?.kind === "event" ? `event:${chosen.event}`
    : chosen?.kind === "move" || chosen?.kind === "encounter" || chosen?.kind === "end_scenario" ? chosen.kind
    : aim && !chosen?.kind && endings.some((e) => e.name === aim) ? "end_scenario"
    : "remind";
  const radios = kinds.map((k) => el("input", { type: "radio", name: "does", value: k.value, checked: k.value === now, disabled: Boolean(k.disabled) }));
  const picked = () => radios.find((r) => r.checked).value;
  const fill = () => {
    reads = [];
    values.replaceChildren(...(sections.get(picked())?.() ?? []));
  };
  radios.forEach((r) => { r.onchange = fill; });
  fill();
  const rows = kinds.map((k, i) =>
    el("div", { className: "map-option" }, el("label", { className: "choice" }, radios[i], ` ${k.label}`), aside.get(k.value) ?? null));
  return {
    /** What happens, in the dialog's words, e.g. "A trap". */
    label: () => kinds.find((k) => k.value === picked())?.label ?? "",
    /** What was made, said as a noun, e.g. "a move to The steps". */
    said: () => {
      const now = picked();
      if (now === "remind") {
        return "a reminder";
      }
      if (now === "move") {
        const to = aside.get("move").selectedOptions[0]?.textContent;
        return to ? `a move to ${to}` : "a move";
      }
      if (now === "end_scenario") {
        const ended = ending.selectedOptions[0]?.textContent;
        return ended ? `the end of the scenario with ${ended}` : "an end of the scenario";
      }
      if (now === "encounter") {
        const fought = fight.selectedOptions[0]?.textContent;
        return fought ? `the start of ${fought}` : "an encounter's start";
      }
      return (kinds.find((k) => k.value === now)?.label ?? "").toLowerCase() || "a trigger";
    },
    none: kinds.every((k) => k.value === "remind" || k.disabled),
    nodes: [
      el("fieldset", { className: "map-trigger-what" }, el("legend", {}, "What happens"), ...rows),
      values,
    ],
    /** Where a trap or a door is made, which a trigger cannot make as the game's rules do. */
    hint: offers.recipes?.length
      ? el("p", { className: "hint map-trigger-recipes" }, `A trigger only sends what the game offers. ${offers.recipes.join(", ")} are made in the workshop, from Recipes, which know the game's own rules for them.`)
      : null,
    /** What is wrong with the values given, in words, or null: one the game
     * needs and has no default for, left empty, or a number which is not. */
    wrong: () => {
      const params = offers.events.find((e) => `event:${e.name}` === picked())?.params ?? [];
      for (const [i, p] of params.entries()) {
        const text = reads[i] ? valueParts(reads[i][1]()).text.trim() : "";
        const name = p.label ?? p.name;
        if (p.kind !== "bool" && p.default == null && text === "") {
          return `${name} is needed.`;
        }
        if (p.kind === "number" && text !== "" && !/^-?\d+(\.\d+)?$/.test(text)) {
          return `${name} must be a number.`;
        }
      }
      return null;
    },
    /** What to send as `does`, or null for none. */
    read: () => {
      const kind = picked();
      if (kind.startsWith("event:")) {
        return { kind: "event", event: kind.slice(6), args: Object.fromEntries(reads.map(([name, read]) => [name, read()])) };
      }
      if (kind === "move") {
        return { kind: "move", to: Number(aside.get("move").value) };
      }
      if (kind === "end_scenario") {
        return { kind: "end_scenario", ending: aside.get("end_scenario").value };
      }
      return kind === "encounter" ? { kind: "encounter", encounter: aside.get("encounter").value } : null;
    },
  };
}

/** The host of a world's map: what the page already has open. */
function worldHost() {
  return {
    map: () => state.map,
    offers: async () => (await fromServer(`/maps/${state.map.id}/triggers`)).offers,
    send: (body) => edit({ kind: "trigger", map: state.map.id, ...body }),
    problem,
    say: (text) => {
      if (state.parts) {
        state.parts.status.textContent = text;
      }
    },
  };
}

/** Add (with `places`) or Edit (with `trigger`) a trigger. */
async function triggerDialog({ places, trigger, host = worldHost() }) {
  let offers;
  try {
    offers = await host.offers();
  } catch (e) {
    return host.problem(e.message);
  }
  // What the page could have made is asked again; one written in the text
  // keeps its name, note and stop.
  const chosen = trigger ? trigger.chosen : {};
  const asked = Boolean(chosen);
  const where = el(
    "select",
    { ariaLabel: "Where" },
    ...(places ?? []).map((p, i) => el("option", { value: String(i) }, p.label)),
  );
  const when = el("select", { ariaLabel: "When" });
  const whenOptions = (list) =>
    when.replaceChildren(...list.map(([value, label]) => el("option", { value }, label)));
  const fillWhen = () => {
    const onToken = Boolean(places[Number(where.value)].thing);
    whenOptions([
      ["enter", "Someone arrives here"],
      ["leave", "Someone leaves here"],
      ...(onToken ? [] : [["stop", "Someone stops here"]]),
      ...(onToken && host.map().fog === "sight" ? [["sees", "Someone sees this"]] : []),
      ...(onToken ? [["action", "Someone does something to this"]] : []),
    ]);
  };
  if (places) {
    where.onchange = fillWhen;
    fillWhen();
  } else if (asked && ["enter", "leave", "stop"].includes(trigger.on)) {
    whenOptions([["enter", "Someone arrives here"], ["leave", "Someone leaves here"], ["stop", "Someone stops here"]]);
    when.value = trigger.on;
  }
  const kinds = offers.kinds;
  // Anyone who steps there, whatever side, first when one type covers them
  const anyone = kinds.find((k) => k.entity_type === offers.anyone);
  const who = el(
    "select",
    { ariaLabel: "Who" },
    ...(anyone ? [el("option", { value: `type:${anyone.entity_type}` }, anyone.label)] : []),
    el("option", { value: "seats" }, "Any character"),
    ...kinds.filter((k) => k !== anyone).map((k) => el("option", { value: `type:${k.entity_type}` }, k.label)),
    ...(host.map().tokens ?? []).filter((t) => t.kind === "character").map((t) => el("option", { value: String(t.id) }, t.name)),
  );
  if (trigger && asked && chosen.who) {
    const wanted = chosen.who.kind === "entity_type" ? `type:${chosen.who.entity_type}`
      : chosen.who.kind === "entity" ? String(chosen.who.entity) : "seats";
    if (![...who.options].some((o) => o.value === wanted)) {
      who.append(el("option", { value: wanted }, trigger.who));
    }
    who.value = wanted;
  }
  const whoSent = () =>
    who.value === "seats" ? { kind: "seats" }
      : who.value.startsWith("type:") ? { kind: "entity_type", entity_type: who.value.slice(5) }
      : { kind: "entity", entity: Number(who.value) };
  const what = asked ? whatHappens(offers, chosen.does ?? {}, !trigger) : null;
  const note = el("textarea", { ariaLabel: "Note", rows: 3, placeholder: "What to remind you of", value: trigger?.note ?? "" });
  const stop = el("input", { type: "checkbox", checked: Boolean(trigger?.stop) });
  const often = el("select", { ariaLabel: "How often" }, ...REPEATS.map(([value, text]) => el("option", { value }, text)));
  often.value = trigger?.repeat ?? "once";
  const label = el("input", { type: "text", ariaLabel: "Name", value: trigger?.label ?? "" });
  const said = el("p", { className: "said error", role: "alert", hidden: true });
  const problemWith = (text) => {
    said.hidden = false;
    said.textContent = text;
  };
  const save = async () => {
    const wrong = what?.wrong();
    if (wrong) {
      return problemWith(wrong);
    }
    const does = what?.read() ?? null;
    if (!note.value.trim() && !stop.checked && !does) {
      return problemWith("Choose what happens, or type the note, or tick Stop them there.");
    }
    let body;
    if (trigger) {
      body = { id: trigger.id, set: { remind: note.value, label: label.value, stop: stop.checked } };
      if (asked) {
        Object.assign(body.set, { who: whoSent(), repeat: often.value, does: does ?? { kind: "nothing" } });
        if (when.options.length) {
          body.set.on = when.value;
        }
      }
    } else {
      const place = places[Number(where.value)];
      const on = when.value;
      const add = { on, label: place.name, who: whoSent(), repeat: often.value, remind: note.value, stop: stop.checked };
      if (does) {
        add.does = does;
      }
      if (on === "sees" || on === "action") {
        add.target = place.thing.id;
      } else {
        Object.assign(add, place.add);
      }
      body = { add };
    }
    const outcome = await host.send(body);
    if (outcome?.kind === "halted" || outcome?.kind === "rejected") {
      return problemWith(outcome.reason);
    }
    if (!outcome) {
      return problemWith(session.message?.text ?? "It could not be done.");
    }
    aimed.ending = null;
    dialog.close();
    // Said where the GM is looking, as the dialog closes on the map
    const happens = what?.said() ?? "a trigger";
    const at = trigger ? trigger.label : places[Number(where.value)].name ?? places[Number(where.value)].label;
    host.say(trigger ? `Changed ${at}.` : `Added ${happens} at ${at}.`);
  };
  const line = (text, control) => el("label", { className: "map-option" }, text, control);
  show(
    trigger ? `Edit ${trigger.label}` : "Add a trigger",
    el(
      "div",
      { className: "map-trigger-form" },
      ...(trigger ? [line("Name", label)] : []),
      ...(places && places.length > 1 ? [line("Where", where)] : []),
      ...(when.options.length ? [line("When", when)] : []),
      ...(asked ? [line("Who", who)] : []),
      ...(what && !what.none ? what.nodes : []),
      ...(what?.hint ? [what.hint] : []),
      line("Note", note),
      line("Stop them there", stop),
      ...(asked ? [line("How often", often)] : []),
      said,
      // Kept in sight however long the questions (a review found Save
      // scrolled away at a laptop's size)
      el("div", { className: "buttons" }, button("Save", save), button("Cancel", () => dialog.close())),
    ),
  );
  note.focus();
}
