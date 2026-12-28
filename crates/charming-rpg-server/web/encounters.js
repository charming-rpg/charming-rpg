// The encounter builder (see The builder in MVP44.md): a design's
// `encounter` blocks, each built as the structure of one block, as the
// editor's forms are. Each change is made to the text by the workshop's
// module, kept, and checked, so the builder, the Structure view and the
// text follow each other, and an encounter written by hand opens here.
//
// The server says what may be in one, where, and how hard it is, from a
// world made in memory from the design as last kept.

import { Blocks } from "./blocks.js";
import { structureOf } from "./designtext.js";
import { Editor } from "./editor.js";
import { drawMap, pointProblems, saveMoving, typedPoint } from "./encountermap.js";
import { addEntity, addMade, addTrigger, attr, change, copyEncounter, countOf, countSaid, creatureLabel, creaturesOf, current, edited, encounterIn, encounters, entryOf, facings, fail, make, mapOf, placeInfo, placeOf, plain, removeCreature, removeEncounter, setAttr, setFacing, setGroup, setPoints, shownEnc, startedBy, tell, triggerWords, triggersOf, worthLine, worthOf } from "./encountertext.js";
import { drawWizard, mayDrop, openWizard } from "./encounterwizard.js";
import { MapPanel } from "./map.js";
import { begin } from "./measure.js";
import { Picker } from "./picker.js";
import { Problems } from "./problems.js";
import { Rewards } from "./rewards.js";
import { Sheet } from "./sheet.js";
import { Component, Dom, Fragment, h, hbutton, hnamed, keyed, keysOf, render } from "./vdom.js";

/** Waits this long after the last change before asking how hard it is. */
const WEIGH_AFTER_MS = 400;

/** A field which keeps what is typed in it, as the builder is drawn again
 * around it, until what it shows is something else: a change is applied
 * when the field is left, so until then the file still has the old text. */
class Keeps extends Component {
  typed = null;
  seen = null;

  render({ tag, value, oninput, ...props }) {
    if (value !== this.seen) {
      this.seen = value;
      this.typed = null;
    }
    return h(tag, {
      ...props,
      value: this.typed ?? value,
      oninput: (event) => {
        this.typed = event.target.value;
        oninput?.(event);
      },
    });
  }
}

/** The box which says how hard the encounter is. It is drawn again by
 * itself when the server answers, as the map's focus is not to be lost to
 * the whole view being drawn. */
export class Weighed extends Component {
  constructor(props) {
    super(props);
    props.ui.weighedBox = this;
  }

  componentWillUnmount() {
    if (this.props.ui.weighedBox === this) {
      this.props.ui.weighedBox = null;
    }
  }

  render({ ui }) {
    return h("div", { className: "en-difficulty", role: "status" }, ...(ui.weighed ?? []));
  }
}

/** Focuses a field as it is first drawn. */
export const focusOnMount = (node) => node?.focus();

/** Escape leaves placing. False once the view has gone from the page, and
 * its listener is to go. */
function onEscape(ui, event) {
  if (ui.root.isConnected) {
    ui.attached = true;
  } else if (ui.attached) {
    return false;
  }
  if (event.key === "Escape" && ui.placing && !ui.root.hidden) {
    ui.placing = null;
    draw(ui);
  }
  return true;
}

/** The catalogue, in a picker (see Pickers in docs/page/module.md): the scenario's
 * own creatures first, then the design's, then the game's, found by name
 * and filtered by kind and by each kind's filters, sorted by what each is
 * worth where the game says, each with its card and Add. */
export function catalogue(ui) {
  // The kind of the type which takes part first, then the rest as the
  // server lists them: creatures a GM looks for, not a template's
  const first = (k) => (k.entity_type === ui.known?.from ? 0 : 1);
  const kinds = [...(ui.known?.kinds ?? [])].sort((a, b) => first(a) - first(b));
  // Each filter of the kinds which take part, once, by its label
  const facets = kinds.length > 1 ? [{ name: "kind", label: "Kind" }] : [];
  for (const k of kinds) {
    const info = ui.kindInfo.get(k.id);
    for (const f of info?.filters ?? []) {
      if (!facets.some((x) => x.name === f)) {
        facets.push({ name: f, label: info.fields.find((x) => x.name === f)?.label ?? f });
      }
    }
  }
  const howMany = () => Math.min(50, Math.max(1, Number(ui.howManyText) || 1));
  const entities = (ui.known?.entities ?? []).map((e) => ({
    id: `entity:${e.key}`,
    label: e.name,
    key: e.key,
    hint: "already in the scenario",
    verb: "Add",
    className: "en-entity",
    entity: e.key,
  }));
  const made = (k) => (ui.entriesOf.get(k.id) ?? []).map((e) => ({
    id: e.key,
    label: e.name ?? e.key,
    key: e.key,
    badge: e.own ? "yours" : null,
    end: worthOf(ui, e) || null,
    verb: "Card of",
    className: e.own ? "own" : "",
    worth: e.worth === undefined ? null : Number(e.worth),
    facets: {
      kind: k.label,
      ...Object.fromEntries((ui.kindInfo.get(k.id)?.filters ?? []).map((f) => [f, (e.filters?.[f] ?? "").split(/;\s*/).filter(Boolean)])),
    },
  }));
  const all = kinds.flatMap(made);
  const items = [...entities, ...all.filter((e) => e.badge), ...all.filter((e) => !e.badge)];
  // Presentation only: a value as written, read as a number to order by;
  // the scenario's own creatures, worth nothing said, after
  const w = ui.known?.worth;
  const worthOrder = (most) => (a, b) => {
    const [x, y] = [a.worth, b.worth];
    if (x == null || x === undefined || y == null || y === undefined) {
      return (x == null || x === undefined ? 1 : 0) - (y == null || y === undefined ? 1 : 0);
    }
    return most ? y - x : x - y;
  };
  // The catalogue of who may take part: a picker, found, filtered and
  // sorted by what each is worth, where the game system says, e.g. XP
  return h(
    "div",
    { className: "en-catalogue-box" },
    Picker.view({
      key: "catalogue",
      label: "Creatures",
      searchLabel: "Find a creature",
      placeholder: "goblin",
      keep: `encounter-catalogue:${ui.ctx.id()}`,
      className: "en-catalogue",
      searchFrom: 0,
      facets,
      sorts: w
        ? [{ label: "Yours first" }, { label: `Most ${w.label} first`, compare: worthOrder(true) }, { label: `Least ${w.label} first`, compare: worthOrder(false) }]
        : [],
      items,
      mark: false,
      extra: (item) => (item.entity ? null : hnamed(hbutton("Add", () => addMade(ui, item.id, howMany()), "small"), `Add ${item.label}`)),
      onPick: (item) => (item.entity ? addEntity(ui, item.entity) : showCard(ui, item.id)),
    }),
  );
}

/** How many of a creature Add makes, and what to call it. */
export function howManyField(ui) {
  return h(
    "div",
    { className: "ed-filters" },
    h(
      "label",
      null,
      "How many",
      h("input", {
        type: "number",
        min: "1",
        max: "50",
        "aria-label": "How many",
        value: ui.howManyText,
        oninput: (event) => {
          ui.howManyText = event.target.value;
        },
      }),
    ),
    h(
      "label",
      null,
      "Name them (optional)",
      h("input", {
        type: "text",
        "aria-label": "Name them",
        placeholder: "lookouts",
        value: ui.nameText,
        oninput: (event) => {
          ui.nameText = event.target.value;
        },
      }),
    ),
  );
}

/** Reads the entries of each kind which takes part, and offers the kinds. */
export async function loadKinds(ui) {
  const { api, ctx } = ui;
  const kinds = ui.known?.kinds ?? [];
  const missing = kinds.filter((k) => !ui.entriesOf.has(k.id));
  await Promise.all(missing.map(async (k) => {
    const answer = await api(`/designs/${ctx.id()}/kinds/${encodeURIComponent(k.id)}`);
    ui.entriesOf.set(k.id, answer.entries);
    ui.kindInfo.set(k.id, answer.kind);
    for (const e of answer.entries) {
      ui.kindOf.set(e.key, k.id);
    }
  }));
}

/** Shows a creature in the card pane: its whole sheet, a monster's stat
 * block in a game which draws one, or its card, as the editor's preview
 * does, with a switch between them. */
async function showCard(ui, key) {
  const { ctx, api } = ui;
  const asked = ++ui.cardAsked;
  const kind = ui.kindOf.get(key);
  const say = (...parts) => {
    render(h(Fragment, null, ...parts), ui.cardPane);
    ui.cardPane.parentElement?.classList.remove("en-wide");
  };
  if (!kind) {
    say(h("p", { className: "hint" }, `${key} has no card here.`));
    return;
  }
  const base = `/designs/${ctx.id()}/kinds/${encodeURIComponent(kind)}/entries/${encodeURIComponent(key)}`;
  const ask = (cell) => api(`${base}/explain/${encodeURIComponent(cell.attribute ?? cell.path)}`);
  const heading = h("h3", { key: "heading" }, entryOf(ui, key)?.name ?? key);
  const switcher = () =>
    h(
      "div",
      { key: "switch", className: "ed-preview-switch", role: "group", "aria-label": "Show" },
      h("button", { type: "button", className: "small", "aria-pressed": String(!ui.whole), onclick: () => { ui.whole = false; showCard(ui, key); } }, "Card"),
      h("button", { type: "button", className: "small", "aria-pressed": String(ui.whole), onclick: () => { ui.whole = true; showCard(ui, key); } }, "Whole sheet"),
    );
  try {
    if (ui.whole) {
      try {
        const model = await api(`${base}/sheet`);
        if (asked === ui.cardAsked) {
          say(
            heading,
            switcher(),
            keyed(
              Sheet.draw(model, {
                page: (name) => api(`${base}/sheet/${encodeURIComponent(name)}`),
                why: ctx.why,
                ask,
              }),
              `sheet:${key}`,
            ),
          );
          // A sheet laid out for a page has a wider column than a card's
          ui.cardPane.parentElement?.classList.add("en-wide");
        }
        return;
      } catch {
        // A kind with no whole sheet shows its card
      }
    }
    const answer = await api(`${base}/card`);
    if (asked === ui.cardAsked) {
      say(heading, switcher(), keyed(Sheet.form(answer.card, { why: ctx.why, ask }), `card:${key}`));
    }
  } catch (e) {
    if (asked === ui.cardAsked) {
      say(h("p", { className: "hint" }, `No card: ${plain(e.message)}`));
    }
  }
}

/** Weighs the encounter once changes have stopped for a moment. */
export function weighSoon(ui) {
  clearTimeout(ui.weighTimer);
  ui.weighTimer = setTimeout(() => weigh(ui), WEIGH_AFTER_MS);
}

/** Asks the server how hard the encounter is, and says. */
async function weigh(ui) {
  const { api, ctx } = ui;
  const enc = shownEnc(ui);
  if (!enc || !ui.known?.from) {
    return;
  }
  const say = (...lines) => {
    ui.weighed = lines;
    ui.weighedBox?.forceUpdate();
  };
  if (!ui.known.difficulty && !ui.known.worth) {
    say(h("p", { className: "hint" }, "The game system gives no difficulty."));
    return;
  }
  const creatures = creaturesOf(enc.block).flatMap((c) => {
    if (c.definition) {
      return [{ definition: c.definition, count: countOf(c) }];
    }
    return c.entity ? [{ entity: c.entity }] : [];
  });
  // Nobody in it is no fight, not an easy one
  if (creatures.length === 0) {
    ++ui.weighAsked;
    say(h("p", { className: "hint" }, "Add creatures to see how hard it is."));
    return;
  }
  const asked = ++ui.weighAsked;
  // From the encounter weighed to its difficulty shown
  const done = begin("encounter");
  try {
    const answer = await api(`/designs/${ctx.id()}/difficulty`, null, { method: "POST", body: { creatures } });
    if (asked !== ui.weighAsked) {
      return;
    }
    if (answer.table) {
      say(ui.known.difficulty ? h("p", { className: "en-rating" }, "Difficulty: ", h("strong", null, across(answer))) : null, worthLine(ui, answer.worth));
    } else {
      say(
        answer.difficulty == null && answer.why
          ? h("p", { className: "hint" }, answer.why)
          : ui.known.difficulty ? h("p", { className: "en-rating" }, "Difficulty: ", h("strong", null, answer.difficulty ?? "none")) : null,
        worthLine(ui, answer.worth),
        answer.party?.length ? h("p", { className: "hint" }, `Against ${answer.party.join(", ")}.`) : null,
        ...(answer.left_out ?? []).map((why) => h("p", { className: "hint" }, `Left out: ${why}`)),
      );
    }
  } catch (e) {
    if (asked === ui.weighAsked) {
      say(h("p", { className: "hint" }, e.status === 422 ? "How hard it is can be worked out once the design has no errors." : `No difficulty: ${plain(e.message)}`));
    }
  } finally {
    done();
  }
}

/** A table across a stand-in's values, each run of the same said once:
 * "Low at 1 to 3, High at 4". */
function across({ attribute, table }) {
  const runs = [];
  for (const row of table) {
    const last = runs.at(-1);
    if (last && last.difficulty === row.difficulty) {
      last.to = row.value;
    } else {
      runs.push({ difficulty: row.difficulty, from: row.value, to: row.value });
    }
  }
  return runs.map((r) => `${r.difficulty ?? "none"} at ${attribute} ${r.from === r.to ? r.from : `${r.from} to ${r.to}`}`).join(", ");
}

/** Keeps the party the encounter is measured against, with the design. */
async function keepParty(ui, party) {
  const { api, ctx } = ui;
  try {
    await api(`/designs/${ctx.id()}/party`, null, { method: "PUT", body: party });
    ui.known.party = party;
    draw(ui);
    weighSoon(ui);
  } catch (e) {
    fail(ui, e);
  }
}

/** The form of the party the encounter is measured against. */
export function partyForm(ui) {
  if (!ui.known?.from || (!ui.known.difficulty && !ui.known.worth)) {
    return h("div", { className: "en-party" });
  }
  const party = ui.known.party ?? { kind: "design" };
  const standIn = ui.known.stand_in;
  const more = [];
  if (party.kind === "library") {
    more.push(
      ui.known.library.length
        ? h(
            "fieldset",
            { key: "library", className: "en-library" },
            h("legend", null, "Characters"),
            ...ui.known.library.map((c) =>
              h(
                "label",
                { key: c.id },
                h("input", {
                  type: "checkbox",
                  checked: party.characters.includes(c.id),
                  onchange: (event) =>
                    keepParty(ui, {
                      kind: "library",
                      characters: event.target.checked ? [...party.characters, c.id] : party.characters.filter((x) => x !== c.id),
                    }),
                }),
                ` ${c.name}`,
              ),
            ),
          )
        : h("p", { key: "library", className: "hint" }, "Your library has no characters of this game system."),
    );
  }
  if (party.kind === "stand_in") {
    // Each change keeps the party as the form now says it
    const keep = (change) => {
      const next = { kind: "stand_in", count: party.count, set: {}, ...(party.across ? { across: { ...party.across } } : {}) };
      const set = { ...(party.set ?? {}) };
      change(next, set);
      for (const v of standIn.vary) {
        if (set[v] !== undefined && set[v] !== "") {
          next.set[v] = Number(set[v]);
        }
      }
      keepParty(ui, next);
    };
    const across = party.across?.attribute ?? "";
    more.push(
      h(
        "div",
        { key: "stand-in", className: "en-stand-in" },
        h(
          "label",
          null,
          "How many",
          h(Keeps, { tag: "input", type: "number", min: "1", max: "10", "aria-label": "How many stand in", value: String(party.count), onchange: (event) => keep((next) => { next.count = Number(event.target.value) || 1; }) }),
        ),
        ...standIn.vary.map((v) =>
          h(
            "label",
            { key: v },
            v,
            h(Keeps, { tag: "input", type: "number", "aria-label": v, value: String(party.set?.[v] ?? ""), onchange: (event) => keep((_, set) => { set[v] = event.target.value; }) }),
          ),
        ),
        h(
          "label",
          null,
          "Table",
          h(
            "select",
            {
              "aria-label": "Table",
              value: across,
              onchange: (event) =>
                keep((next) => {
                  if (event.target.value) {
                    next.across = { attribute: event.target.value, from: party.across?.from ?? 1, to: party.across?.to ?? 10 };
                  } else {
                    delete next.across;
                  }
                }),
            },
            h("option", { value: "" }, "No table"),
            ...standIn.vary.map((v) => h("option", { key: v, value: v }, `A table across ${v}`)),
          ),
        ),
        across
          ? h(
              "label",
              null,
              "From",
              h(Keeps, { tag: "input", type: "number", "aria-label": "From", value: String(party.across?.from ?? 1), onchange: (event) => keep((next) => { next.across.from = Number(event.target.value); }) }),
            )
          : null,
        across
          ? h(
              "label",
              null,
              "To",
              h(Keeps, { tag: "input", type: "number", "aria-label": "To", value: String(party.across?.to ?? 10), onchange: (event) => keep((next) => { next.across.to = Number(event.target.value); }) }),
            )
          : null,
      ),
    );
  }
  return h(
    "div",
    { className: "en-party" },
    h(
      "label",
      { key: "against" },
      "Measured against",
      h(
        "select",
        {
          "aria-label": "Measured against",
          value: party.kind,
          onchange: (event) => {
            if (event.target.value === "stand_in") {
              keepParty(ui, { kind: "stand_in", count: 4 });
            } else if (event.target.value === "library") {
              keepParty(ui, { kind: "library", characters: [] });
            } else {
              keepParty(ui, { kind: "design" });
            }
          },
        },
        h("option", { value: "design" }, `The design's characters${ui.known.characters.length ? `: ${ui.known.characters.map((c) => c.name).join(", ")}` : ""}`),
        h("option", { value: "library" }, "Characters from your library"),
        standIn ? h("option", { value: "stand_in" }, `Stand-ins made from ${standIn.definition}`) : null,
      ),
    ),
    ...more,
  );
}

/** A labelled input, or text area, whose changes are applied. */
export function field(ui, name, value, apply, attributes = {}) {
  return h(
    "label",
    { key: name },
    name,
    h(Keeps, {
      tag: attributes.multiline ? "textarea" : "input",
      value: value ?? "",
      autocomplete: "off",
      spellcheck: !!attributes.multiline,
      placeholder: attributes.placeholder ?? "",
      "aria-label": name,
      onchange: (event) => apply(event.target.value),
      oninput: attributes.live ? (event) => apply(event.target.value) : undefined,
    }),
  );
}

/** A select of the way a creature faces. */
function facingOf(ui, c, name, map) {
  const ways = facings(map);
  return h(
    "select",
    { "aria-label": `Facing of ${name}`, value: c.facing, onchange: (event) => setFacing(ui, c, event.target.value) },
    h("option", { value: "" }, "Facing: any way"),
    ...ways.map(([v, said]) => h("option", { key: v, value: v }, said)),
    // One written in the text which the list has no word for is kept as it is
    c.facing && !ways.some(([v]) => v === c.facing) ? h("option", { key: c.facing, value: c.facing }, `${c.facing}°`) : null,
  );
}

/** The creatures as a numbered list, each with its card, how many, where
 * it stands, and what may be done to it: in the builder, and in the
 * wizard's draft. */
export function creatureList(ui, enc, map) {
  const creatures = creaturesOf(enc.block);
  if (!creatures.length) {
    return h("p", { className: "hint" }, "None yet: add them from the list below.");
  }
  const keys = keysOf(creatures.map((c) => c.name));
  return h(
    "div",
    null,
    h(
      "ol",
      { className: map ? "en-creatures mapped" : "en-creatures" },
      ...creatures.map((c, n) => {
        const name = creatureLabel(ui, c);
        const worth = c.definition ? worthOf(ui, entryOf(ui, c.definition)) : "";
        // One cell to a column, the same in every row, so the rows line up
        // whatever a creature's name, worth or count (see The encounter
        // wizard in PAGE.md)
        return h(
          "li",
          { key: keys[n], className: ui.placing === c.name ? "placing" : "" },
          h("span", { className: "en-c-name" }, c.definition ? hnamed(hbutton(name, () => showCard(ui, c.definition)), `Card of ${name}`) : h("span", null, name)),
          h("span", { className: "hint en-c-count" }, c.entity ? " (already in the scenario)" : ` × ${countSaid(c)}`),
          h("span", { className: "hint en-creature-worth en-c-worth" }, worth ? ` ${worth}` : ""),
          map
            ? h(
                "span",
                { className: "en-c-place" },
                hnamed(
                  hbutton(
                    ui.placing === c.name ? "Click the map, or Escape" : c.entity ? "Place" : "Add one on the map",
                    () => {
                      ui.placing = ui.placing === c.name ? null : c.name;
                      draw(ui);
                    },
                    "small",
                  ),
                  c.entity ? `Place ${name}` : `Add one ${name} on the map`,
                ),
                ui.placing === c.name ? typedPoint(ui, c, name, map) : null,
              )
            : null,
          map ? h("span", { className: "en-c-facing" }, facingOf(ui, c, name, map)) : null,
          h(
            "span",
            { className: "en-c-roll" },
            c.definition
              ? h(
                  "label",
                  { className: "en-group" },
                  h("input", {
                    type: "checkbox",
                    checked: c.group,
                    // Kept in its place, so the map does not move as a second is added
                    disabled: countOf(c) < 2,
                    "aria-label": `${name} share one roll`,
                    onchange: (event) => setGroup(ui, c, event.target.checked),
                  }),
                  " One roll",
                )
              : null,
          ),
          h("span", { className: "en-c-remove" }, hnamed(hbutton("Remove", () => removeCreature(ui, c.name), "small"), `Remove ${name}`)),
          c.points.length
            ? h(
                "span",
                { className: "en-points" },
                ...c.points.map((p, i) =>
                  keyed(
                  hnamed(
                    hbutton(`${p[0]}, ${p[1]} ×`, () => setPoints(ui, c, c.points.filter((_, j) => j !== i)), "small"),
                    c.entity ? `Take ${name} off the map` : `Remove the ${name} at ${p[0]}, ${p[1]}`,
                  ),
                  keysOf(c.points.map((q) => `${q[0]},${q[1]}`))[i],
                  ),
                ),
              )
            : null,
        );
      }),
    ),
    creatures.some((c) => countOf(c) > 1)
      ? h("p", { className: "hint en-roll-hint" }, "One roll: the creatures of one kind take one turn in the order. The game system may already do that for a kind (a fifth edition game shares the roll of monsters of one definition), so unticked they may still roll together.")
      : null,
  );
}

/** Draws the whole view: the list, then the wizard or the chosen encounter. */
export function draw(ui) {
  const { ctx } = ui;
  if (ui.root.hidden) {
    return;
  }
  // Whoever holds the view, e.g. the guide, hears whether the wizard
  // is open, with steps of its own
  ctx.wizarding?.(ui.wizard != null);
  // A mark which has the focus keeps it as the map is drawn anew, as it is
  // each time the design is read again
  const held = document.activeElement?.closest?.(".en-point");
  if (held && !ui.focusPoint && ui.root.contains(held)) {
    ui.focusPoint = { creature: held.dataset.creature, point: Number(held.dataset.point) };
  }
  render(drawList(ui, encounters(ui)), ui.listPane);
  render(drawBuild(ui), ui.buildPane);
}

/** The build pane: the wizard, or the chosen encounter, or why there is none. */
function drawBuild(ui) {
  if (ui.known && !ui.known.from) {
    return h("p", { className: "hint" }, ui.known.why);
  }
  if (ui.wizard) {
    return h(Fragment, null, ...drawWizard(ui));
  }
  const enc = current(ui);
  if (!enc) {
    return h("p", { className: "hint" }, ui.knownError ?? "Choose an encounter to build, or make a new one.");
  }
  return drawEncounter(ui, enc);
}

/** The list of encounters, and the form which makes a new one. */
function drawList(ui, all) {
  return h(
    Fragment,
    null,
    h("h2", { key: "title" }, "Encounters"),
    all.length
      ? h(
          "ul",
          { key: "list", className: "en-encounters" },
          ...all.map((e) => {
            const title = Editor.unquoted(attr(e.block, "label")?.value ?? "") || e.name;
            return keyed(
              h(
                "li",
                { className: ui.chosen === e.name ? "chosen" : "" },
                h(
                  "button",
                  {
                    type: "button",
                    "aria-label": `Build ${title}`,
                    "aria-current": ui.chosen === e.name ? "true" : "false",
                    onclick: async () => {
                      if (!(await mayDrop(ui))) {
                        return;
                      }
                      ui.chosen = e.name;
                      ui.placing = null;
                      ui.wizard = null;
                      draw(ui);
                      weighSoon(ui);
                    },
                  },
                  title,
                ),
              ),
              e.name,
            );
          }),
        )
      : h("p", { key: "list", className: "hint" }, "None yet."),
    ui.known && !ui.known.from
      ? null
      : h(
          "form",
          {
            key: "new",
            className: "ws-add",
            onsubmit: async (event) => {
              event.preventDefault();
              if (!(await mayDrop(ui))) {
                return;
              }
              openWizard(ui, ui.newText);
            },
          },
          h("input", {
            autocomplete: "off",
            placeholder: "e.g. The Hall of Bones",
            "aria-label": "Name of a new encounter",
            value: ui.newText,
            oninput: (event) => {
              ui.newText = event.target.value;
            },
          }),
          h("button", { type: "submit" }, "New encounter"),
          hnamed(hbutton("Add an empty one", () => make(ui), "small"), "Add an empty encounter, to build here"),
        ),
  );
}

/**
 * The workshop's blocks for a file, drawing a few of its blocks alone
 * (see The Encounters tab in PAGE.md), one for each part of the tab and
 * each file, by `key`: each change is made to its file as the builder's
 * are, and Text goes to it in the Files tab.
 */
function blocksFor(ui, key, path) {
  const { ctx } = ui;
  ui.blockViews ??= new Map();
  const id = `${key}:${path}`;
  if (!ui.blockViews.has(id)) {
    const view = Blocks.view({
      api: ctx.api,
      id: ctx.id,
      edit: (made) => change(ui, path, [() => made]),
      goTo: (line) => ctx.goTo?.(path, line),
    });
    if (ui.lastCheck) {
      view.checked(ui.lastCheck);
    }
    ui.blockViews.set(id, view);
  }
  return ui.blockViews.get(id);
}

/** Blocks of a file drawn alone, `only` as `Blocks.view` takes it. */
function blocksDrawn(ui, key, path, only) {
  const { ctx } = ui;
  const view = blocksFor(ui, key, path);
  view.show(structureOf(ui.ctx, path), path, ctx.files()[path] ?? "", only);
  return h(Dom, { key: `${key}:${path}`, node: view.root });
}

/**
 * The encounter as its blocks: its own block, and beside it how it
 * starts, each trigger which starts it drawn alone from its map's block,
 * with Open in the blocks, and Add a trigger.
 */
function encounterAsBlocks(ui, enc) {
  const { ctx } = ui;
  const triggers = triggersOf(ui, enc);
  const files = [...new Set(triggers.map((t) => t.path))];
  // How else it starts, by a rule, in words, or by the GM alone where
  // nothing does
  const listed = ui.known?.encounters?.find((e) => e.name === enc.name)?.started_by ?? [];
  const others = startedBy(ui, enc).filter((_, i) => (listed.length ? listed[i]?.kind !== "trigger" : !triggers.length));
  return h(
    "div",
    { key: "blocks", className: "en-as-blocks" },
    h("div", { key: "own", className: "en-column" }, blocksDrawn(ui, "encounter", enc.path, [enc.index])),
    h(
      "div",
      { key: "starts", className: "en-column en-starts" },
      h("h3", { key: "heading" }, "Starting it in play"),
      ...files.map((path) => blocksDrawn(ui, "trigger", path, triggers.filter((t) => t.path === path).map((t) => t.at))),
      triggers.length
        ? h(
            "ul",
            { key: "links", className: "en-trigger-links" },
            ...triggers.map((t) =>
              h(
                "li",
                { key: `${t.path}:${t.name}` },
                hnamed(hbutton("Open in the blocks", () => ctx.openBlocks?.(t.path, t.line), "small"), `Open trigger ${t.name} in the blocks`),
                // By the name it is given, the key a hover away
                h("span", { className: "hint", title: `Written as trigger ${t.name}` }, ` ${triggerWords(t)}, on ${t.on}`),
              ),
            ),
          )
        : null,
      others.length ? h("ul", { key: "started", className: "en-started" }, ...others) : null,
      triggerForm(ui, enc),
    ),
  );
}

/** Blocks or Builder, the two ways to an encounter, and the way to it
 * in the Files tab's blocks. */
function shownSwitch(ui, enc) {
  const { ctx } = ui;
  const choice = (shown, label, help) =>
    h(
      "button",
      {
        type: "button",
        className: ui.shown === shown ? "chosen" : "",
        "aria-pressed": ui.shown === shown ? "true" : "false",
        title: help,
        onclick: () => {
          ui.shown = shown;
          shownKept(ui.ctx, shown);
          draw(ui);
          if (shown === "builder") {
            weighSoon(ui);
          }
        },
      },
      label,
    );
  return h(
    "div",
    { key: "shown", className: "en-shown" },
    h(
      "div",
      { className: "en-shown-choice", role: "group", "aria-label": "Show the encounter as" },
      choice("blocks", "Blocks", "As the blocks of its file, every field of it"),
      choice("builder", "Builder", "Its creatures on the map and how hard it is, by a form"),
    ),
    ctx.openBlocks ? hnamed(hbutton("Open in the blocks", () => ctx.openBlocks(enc.path, enc.block.line), "small"), `Open ${enc.name} in the blocks`) : null,
  );
}

/** One encounter: as its blocks, or built, its errors, then two columns. */
function drawEncounter(ui, enc) {
  const { ctx } = ui;
  const title = Editor.unquoted(attr(enc.block, "label")?.value ?? "") || enc.name;
  // The last check's errors in this encounter's lines
  const own = (ui.lastCheck?.errors ?? []).filter((e) => e.file === enc.path && e.line >= enc.block.line && e.line <= enc.block.end_line);
  const others = (ui.lastCheck?.errors ?? []).length - own.length;
  // A button to them, not words (a review found "see Files" no link)
  const elsewhere =
    others > 0
      ? h(
          "p",
          { key: "others", className: "hint" },
          `The design has ${others} error${others === 1 ? "" : "s"} elsewhere. `,
          ctx.showFiles ? hbutton("See them in Files", () => ctx.showFiles(), "small") : null,
        )
      : null;
  // Its own errors the blocks say at the block which made them
  if (ui.shown === "blocks") {
    return h(Fragment, null, h("h2", { key: "title" }, title), shownSwitch(ui, enc), elsewhere, encounterAsBlocks(ui, enc), ...encounterButtons(ui, enc, title));
  }
  const map = mapOf(ui, enc.block);
  const problems = map ? pointProblems(ui, enc, map) : [];
  // Two columns where there is room: what it is and who, then where
  // they stand, how hard it is and how it starts
  return h(
    Fragment,
    null,
    h("h2", { key: "title" }, title),
    shownSwitch(ui, enc),
    own.length
      ? h(
          "ul",
          { key: "errors", className: "ws-problems en-errors" },
          ...own.map((e, i) => h("li", { key: i, className: "error" }, ...Problems.say(e, { files: {}, place: false, names: Problems.namesIn(ctx.files()) }))),
        )
      : null,
    elsewhere,
    h(
      "div",
      { key: "columns", className: "en-columns" },
      h("div", { className: "en-column" }, ...encounterColumnA(ui, enc, map)),
      h("div", { className: "en-column" }, ...encounterColumnB(ui, enc, map, problems, title)),
    ),
  );
}

/** The left column: what it is, who is in it, and who may be added. */
function encounterColumnA(ui, enc, map) {
  const text = (key) => Editor.unquoted(attr(enc.block, key)?.value ?? "");
  const set = (key) => (v) => change(ui, enc.path, [setAttr(ui, null, key, v ? Editor.hclString(v) : "")]);
  return [
    h(
      "div",
      { key: "fields", className: "en-fields" },
      field(ui, "Label", text("label"), set("label")),
      h(
        "label",
        { key: "place" },
        "Place",
        h(
          "select",
          {
            "aria-label": "Place",
            value: placeOf(enc.block) ?? "",
            onchange: (event) => change(ui, enc.path, [setAttr(ui, null, "place", event.target.value ? `entity.${event.target.value}` : "")]),
          },
          h("option", { value: "" }, "None"),
          ...(ui.known?.places ?? []).map((p) => h("option", { key: p.key, value: p.key }, p.name)),
        ),
      ),
      field(ui, "Notes", text("notes"), set("notes"), { multiline: true }),
      field(ui, "Read aloud", text("read_aloud"), set("read_aloud"), { multiline: true, placeholder: "What the players hear as it starts" }),
      field(ui, "Treasure", text("treasure"), set("treasure"), { multiline: true, placeholder: "What there is to find once it is over" }),
    ),
    h("h3", { key: "creatures" }, "Creatures"),
    keyed(creatureList(ui, enc, map), "list"),
    // Last below 1,500 pixels, after the map, how hard it is and Play it
    h("div", { key: "add", className: "en-add" }, h("h3", null, "Add creatures"), keyed(howManyField(ui), "many"), keyed(catalogue(ui), "catalogue")),
  ];
}

/** The right column: where they stand, how hard it is, and how it starts. */
function encounterColumnB(ui, enc, map, problems, title) {
  return [
    map ? keyed(drawMap(ui, enc, map), "map") : h("p", { key: "map", className: "hint" }, placeOf(enc.block) ? "This place has no map, so its creatures stand nowhere in particular." : "Choose its place."),
    problems.length ? h("ul", { key: "problems", className: "ws-problems en-placed" }, ...problems.map((p, i) => h("li", { key: i, className: "warning" }, p))) : null,
    h("h3", { key: "hard" }, "How hard it is"),
    keyed(partyForm(ui), "party"),
    h(Weighed, { key: "weighed", ui }),
    h("h3", { key: "starting" }, "Starting it in play"),
    h("ul", { key: "started", className: "en-started" }, ...startedBy(ui, enc)),
    triggerForm(ui, enc),
    treasureForm(ui, enc),
    ...encounterButtons(ui, enc, title),
  ];
}

// The treasure given in one press (see The builder's treasure in
// docs/page/gm-screen.md): the encounter's effects, chosen as an ending's rewards are,
// by the part both forms use, and its `rewards`, the words its button says

/** What the server last read of an encounter's treasure: its rewards
 * chosen, or why the form cannot show them. */
function treasureKnown(ui, name) {
  return (ui.known?.encounters ?? []).find((e) => e.name === name) ?? null;
}

/** The treasure's draft for the chosen encounter: made from its effects
 * as last read, and made again when they change, by Save the treasure or
 * in the blocks or the text, so what is chosen and not yet saved stays
 * while anything else of the encounter changes. */
function treasureDraft(ui, enc) {
  const read = treasureKnown(ui, enc.name);
  const from = JSON.stringify(read?.chosen ?? null);
  if (!ui.treasure || ui.treasure.name !== enc.name || ui.treasure.from !== from) {
    ui.treasure = { name: enc.name, from, items: ui.rewards.itemsOf(read?.chosen ?? []) };
  }
  return ui.treasure;
}

/** The encounter's rewards written as its effects, in place of those it
 * has, and its words, filled from them if it has none. */
async function saveTreasure(ui, enc) {
  const { ctx } = ui;
  try {
    const rewards = ui.rewards.rewardsOf(ui.treasure.items);
    // Its words, for the button, where none are written yet
    const words = !attr(enc.block, "rewards") && rewards.length ? await ui.rewards.wordsOf(ui.treasure.items).catch(() => "") : "";
    const text = ctx.files()[enc.path] ?? "";
    const { index } = encounterIn(ui, enc.path, text);
    let next = ui.rewards.writeInto(enc.path, text, [index], rewards);
    if (words) {
      next = edited(ui, enc.path, setAttr(ui, null, "rewards", Editor.hclString(words))(next), next);
    }
    if (next !== text) {
      ctx.setFile(enc.path, next);
    }
    tell(ui, "");
    ctx.told?.(rewards.length ? "Saved: Give the treasure gives it, as the fight ends." : "Saved: it gives no treasure in one press.");
    draw(ui);
  } catch (e) {
    fail(ui, e);
  }
}

/** The treasure's words from its rewards, by the server, written at once. */
async function treasureWords(ui, enc) {
  try {
    const words = await ui.rewards.wordsOf(ui.treasure.items);
    change(ui, enc.path, [setAttr(ui, null, "rewards", words ? Editor.hclString(words) : "")]);
  } catch (e) {
    fail(ui, e);
  }
}

/** Give the treasure, in the builder: what one press gives as the fight
 * ends, its words, and Save the treasure. */
function treasureForm(ui, enc) {
  const { ctx } = ui;
  const read = treasureKnown(ui, enc.name);
  const words = Editor.unquoted(attr(enc.block, "rewards")?.value ?? "");
  const said = h("p", { className: "hint" }, "What Give the treasure gives, through the game's rules, in one press as the fight ends. With none, the GM gives it by hand.");
  if (read && read.why) {
    return h(
      "div",
      { key: "treasure", className: "en-treasure" },
      h("h3", null, "Give the treasure"),
      h("p", { className: "hint" }, `The form cannot show this encounter's treasure: ${plain(read.why)}.`),
      h("p", { className: "hint" }, "It is written in the blocks."),
      ctx.openBlocks ? hnamed(hbutton("Open in the blocks", () => ctx.openBlocks(enc.path, enc.block.line)), "Open in the blocks") : null,
    );
  }
  const draft = treasureDraft(ui, enc);
  return h(
    "div",
    { key: "treasure", className: "en-treasure" },
    h("h3", null, "Give the treasure"),
    said,
    ...ui.rewards.view(draft.items),
    h("div", { className: "en-treasure-words" }, field(ui, "In words", words, (v) => change(ui, enc.path, [setAttr(ui, null, "rewards", v ? Editor.hclString(v) : "")]), { placeholder: "e.g. 40 gold, a lucky charm" })),
    h(
      "div",
      { className: "buttons" },
      hnamed(hbutton("Save the treasure", () => saveTreasure(ui, enc)), "Save the treasure"),
      draft.items.length ? hnamed(hbutton("Write it from the rewards", () => treasureWords(ui, enc)), "Write it from the rewards") : null,
    ),
  );
}

/** Add a trigger, which starts the encounter when someone enters one of
 * its place's regions, in the builder and beside the blocks. */
function triggerForm(ui, enc) {
  const regions = placeInfo(ui, placeOf(enc.block))?.regions ?? [];
  return regions.length
    ? h(
        "form",
        {
          key: "trigger",
          className: "ws-add",
          onsubmit: (event) => {
            event.preventDefault();
            addTrigger(ui, enc, event.target.querySelector("select").value);
          },
        },
        h(
          "label",
          null,
          "When someone enters",
          // Uncontrolled: it stays as it was set between one drawing and the next
          h("select", { "aria-label": "Region" }, ...regions.map((r) => h("option", { key: r.name, value: r.name }, r.label))),
        ),
        h("button", { type: "submit" }, "Add a trigger"),
      )
    : null;
}

/** Play it, Copy and Remove, under the builder's map or the blocks. */
function encounterButtons(ui, enc, title) {
  const { ctx } = ui;
  return [
    h(
      "div",
      { key: "buttons", className: "buttons" },
      hnamed(hbutton("Play it", () => ctx.play(enc.name), "main"), `Play ${title}`),
      hnamed(hbutton("Copy encounter", () => copyEncounter(ui, enc, title)), `Copy ${title}`),
      hnamed(hbutton("Remove encounter", () => removeEncounter(ui, enc, title)), `Remove ${title}`),
    ),
    h("p", { key: "play", className: "hint" }, "Play it makes a test world with this fight started and the party in it, brought to its map. Play again, at the top, starts the scenario from its beginning instead."),
  ];
}

/** Reads what the server says of the design, once at a time. */
async function read(ui) {
  const { api, ctx } = ui;
  if (ui.reading) {
    // A file kept while it reads: read once more after, for what it kept
    ui.readAgain = true;
    await ui.reading;
    if (ui.readAgain) {
      ui.readAgain = false;
      return read(ui);
    }
    return;
  }
  ui.reading = (async () => {
    try {
      ui.known = MapPanel.points(await api(`/designs/${ctx.id()}/encounters`));
      ui.knownError = null;
      await loadKinds(ui);
    } catch (e) {
      ui.knownError = e.status === 422 ? "The design has errors: the builder shows what it last read until it has none." : plain(e.message);
    } finally {
      ui.reading = null;
    }
  })();
  return ui.reading;
}

/** How the GM last left an encounter, Blocks or Builder, in this design:
 * kept for the session, so coming back from a test world finds it so. */
function shownLast(ctx) {
  try {
    const said = sessionStorage.getItem(`charming.encounter-shown.${ctx.id()}`);
    return said === "blocks" || said === "builder" ? said : null;
  } catch {
    return null;
  }
}

export function shownKept(ctx, shown) {
  try {
    sessionStorage.setItem(`charming.encounter-shown.${ctx.id()}`, shown);
  } catch {
    // Not kept, and Blocks is first again
  }
}

/** The view's state, which the functions above are given: what it keeps
 * between one drawing and the next. Its page is made by `makeParts`. */
function newState(ctx) {
  const { api } = ctx;
  return {
    ctx,
    api,
    label: ctx.named,
    // What the server says of the design: kept as last read, so a design
    // with errors keeps what it had
    known: null,
    knownError: null,
    // Each kind which takes part, with its entries, and each entry's kind
    entriesOf: new Map(),
    kindOf: new Map(),
    // Each kind's filters and fields, for the catalogue's
    kindInfo: new Map(),
    chosen: null,
    // How the chosen encounter is shown: as its blocks, first, or by the
    // builder's form, as the GM last left it in this design
    shown: shownLast(ctx) ?? "blocks",
    // The blocks it is shown in, by part and file, made when first shown
    blockViews: null,
    placing: null,
    // The chosen encounter's treasure, chosen and not yet saved
    treasure: null,
    rewards: null,
    // The encounter wizard's draft, while it is open (see The encounter
    // wizard in docs/page/gm-screen.md): nothing of it is in the design until Done
    wizard: null,
    lastCheck: null,
    // On the page, as pressing a button draws the list again, taking focus.
    // It goes once the view has been taken out of the page, as it holds the
    // view's whole tree
    attached: false,
    // A creature's card, as the editor's preview shows it
    cardAsked: 0,
    // A creature's whole sheet is shown first: its stat block, not only its card
    whole: true,
    // A point to focus again once the map is drawn anew
    focusPoint: null,
    // A creature's point moved by the keys and not yet saved
    moving: null,
    // The name of a new encounter, and how many of a creature Add makes,
    // as typed
    newText: "",
    howManyText: "1",
    // The name the next creature added is written under, as typed
    nameText: "",
    // How hard it is, as the server last said, in the box which shows it
    weighed: null,
    weighedBox: null,
    weighTimer: null,
    weighAsked: 0,
    // What the server says of the design, as last kept
    reading: null,
    readAgain: false,
  };
}

/** The view's page: its panes. */
function makeParts(ui) {
  const { label } = ui;
  const { el } = ui.ctx;
  ui.said = el("p", { className: "said", role: "status" });
  ui.listPane = label(el("section", { className: "en-list" }), "Encounters");
  ui.buildPane = label(el("section", { className: "en-build" }), "Encounter");
  ui.cardPane = label(el("aside", { className: "en-card" }), "Card");
  ui.root = el("div", { className: "en-view" }, ui.said, el("div", { className: "en-layout" }, ui.listPane, ui.buildPane, ui.cardPane));
  ui.root.hidden = true;
}

/** The builder's view: made once, and drawn as the design changes. */
function view(ctx) {
  const ui = newState(ctx);
  ctx.onCheck((check) => {
    ui.lastCheck = check;
    if (!ui.root.hidden) {
      draw(ui);
    }
  });
  // A move by the keys, waiting for them to stop, is saved if the page goes
  const leaving = () => saveMoving(ui);
  const escape = (event) => {
    if (!onEscape(ui, event)) {
      document.removeEventListener("keydown", escape);
      window.removeEventListener("pagehide", leaving);
    }
  };
  document.addEventListener("keydown", escape);
  window.addEventListener("pagehide", leaving);

  makeParts(ui);
  // Give the treasure: the rewards part the Endings tab uses
  ui.rewards = Rewards.part({
    ctx,
    api: ctx.api,
    known: () => ui.known?.rewards ?? { offers: [], to: [], definitions: [] },
    read: () => read(ui),
    draw: () => draw(ui),
    tell: (text) => tell(ui, text),
    fail: (e) => fail(ui, e),
  });

  ctx.onKept(async () => {
    // What the blocks say of what the design's rules touch
    ui.blockViews?.forEach((view) => view.kept());
    if (!ui.root.hidden) {
      await read(ui);
      draw(ui);
      weighSoon(ui);
    }
  });

  return {
    root: ui.root,
    async shown() {
      ui.root.hidden = false;
      await read(ui);
      if (!ui.chosen) {
        ui.chosen = encounters(ui)[0]?.name ?? null;
      }
      draw(ui);
      weighSoon(ui);
    },
    /** A new encounter by the wizard, from the blocks' new block line: a name as typed there. */
    async wizard(typed) {
      ui.root.hidden = false;
      await read(ui);
      if (!(await mayDrop(ui))) {
        return;
      }
      const said = /^[a-z0-9_]+$/.test(typed) ? typed.replace(/_/g, " ") : typed;
      openWizard(ui, said.charAt(0).toUpperCase() + said.slice(1));
    },
    /** The text changed in another view. */
    changed() {
      if (!ui.root.hidden) {
        draw(ui);
      }
    },
  };
}

export const Encounters = { view };
