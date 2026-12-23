// The GM's screen: the world as a scene, editing entities, and its lists and commands.
import { act, refresh } from "./actions.js";
import { WORLD_LINES, ask, dialog, el, session } from "./app.js";
import { askDialog, joinSelected, secretBox } from "./asks.js";
import { focusFirst, sheetContext, show } from "./dialogs.js";
import { formContext } from "./fights.js";
import { tableChanged } from "./listen.js";
import { definitionPeek } from "./cards.js";
import { Picker } from "./picker.js";
import { foldElement, plain } from "./authorplace.js";
import { Places } from "./places.js";
import { render, viewPanels } from "./play.js";
import { Sheet } from "./sheet.js";
import { attributeLines } from "./statuses.js";
import { currentMap, shownName } from "./table.js";
import { info, problem, request } from "./world.js";
import { Fragment, h, hbutton, hnamed, nodes, opened } from "./vdom.js";

/** The world as a scene: places, which hold things, each thing with what
 * it holds under it; and what is in nothing and holds nothing. Places
 * holding a seated character come first, then the rest in entity order. */
export function sceneOf(rows) {
  const under = new Map();
  for (const r of rows) {
    if (r.parent !== undefined && r.parent != null) {
      under.set(r.parent, [...(under.get(r.parent) ?? []), r]);
    }
  }
  const ids = new Set(rows.map((r) => r.id));
  const roots = rows.filter((r) => r.parent === undefined || r.parent == null || !ids.has(r.parent));
  // A character someone plays is never a place, whatever it holds: what it
  // has chosen and carries is folded under it, as for anything else
  const places = roots.filter((r) => under.has(r.id) && !r.seat);
  const seated = (p) => (under.get(p.id) ?? []).some((r) => r.seat);
  places.sort((a, b) => Number(seated(b)) - Number(seated(a)) || a.id - b.id);
  return {
    places,
    under,
    loose: roots.filter((r) => !places.includes(r)),
    placed: places.flatMap((p) => under.get(p.id)),
  };
}

export async function readEntity(row) {
  const character = row.key ?? row.id;
  const [state, list, views, forms, offered] = await Promise.all([
    request(`/entities/${row.id}`),
    request("/actions", { character }).catch(() => ({ actions: [] })),
    request(`/views?subject=${row.id}`),
    request(`/forms/chosen?entities=${row.id}`).catch(() => ({ forms: [] })),
    // The game's commands for it, such as a fifth edition game's Give an item, to run on
    // it alone (see The GM at the table in docs/page/gm-screen.md)
    request(`/commands?for=${row.id}`).catch(() => ({ commands: [] })),
  ]);
  // Its line as its heading, and its sheet, on the page last shown (see
  // The GM's table on the page in docs/page/gm-screen.md).
  const line = forms.forms[0] ?? null;
  let sheet = null;
  if (line?.sheet) {
    const at = `/entities/${row.id}/sheet/${encodeURIComponent(line.sheet)}`;
    const was = Sheet.remembered(line.sheet, row.id);
    sheet = await request(was ? `${at}/${encodeURIComponent(was)}` : at)
      .catch(() => request(at))
      .catch(() => null);
  }
  return { state, actions: list.actions, views, character, line, sheet, commands: offered.commands };
}

/** What the chosen entity's sheet can kind: open its other pages. The GM acts
 * for it by its actions below, and runs commands from it. */
export function chosenSheetContext(row, sheet) {
  return {
    ...sheetContext(),
    page: (name) => request(`/entities/${row.id}/sheet/${encodeURIComponent(sheet)}/${encodeURIComponent(name)}`),
    act: null,
  };
}

/** The values stored on an entity: those the game labels first, as its
 * sheet names them, and the rest, which are its own workings, folded under
 * them, "Other values (3)", open while the GM keeps them open. All of it is
 * folded behind "Edit values" where the entity has a sheet, open while the GM
 * keeps it open. Where the game labels none, all are shown, as before. */
export function editValues(row, detail) {
  const { state } = detail;
  const labelled = Object.keys(state.attributes).filter((name) => state.labels?.[name] !== undefined);
  const rest = Object.keys(state.attributes).length - labelled.length;
  const rows = labelled.length === 0
    ? h("table", {}, h("tbody", {}, ...attributeLines(row, state)))
    : h(
      Fragment,
      {},
      h("table", {}, h("tbody", {}, ...attributeLines(row, state, true))),
      rest === 0
        ? null
        : h(
          "details",
          {
            className: "other-values",
            key: "other",
            open: session.otherValues === true,
            ref: opened(session.otherValues === true),
            ontoggle: (event) => {
              session.otherValues = event.currentTarget.open;
            },
          },
          h("summary", {}, `Other values (${rest})`),
          h("table", {}, h("tbody", {}, ...attributeLines(row, state, false))),
        ),
    );
  if (!detail.sheet) {
    return rows;
  }
  return h(
    "details",
    {
      className: "edit-values",
      open: session.editValues === true,
      ref: opened(session.editValues === true),
      ontoggle: (event) => {
        session.editValues = event.currentTarget.open;
      },
    },
    h("summary", {}, "Edit values"),
    rows,
  );
}

/** Chooses `row`, for the GM's Chosen and what is to hand; from a list,
 * `open` shows it in the Chosen tab too, where the map, choosing a token,
 * stays (see The GM's screen in tabs in docs/page/gm-screen.md). */
export function choose(row, { open = false } = {}) {
  session.chosen = row.id;
  if (open && !session.window) {
    session.tab = "chosen";
  }
  tableChanged();
  refresh();
}

export function editing(body, said) {
  return act(async () => {
    const outcome = await request("/edits", { method: "POST", body });
    dialog.close();
    if (said && outcome.kind === "accepted") {
      info(said);
    }
    return outcome;
  });
}

/** The kinds of a value in the API's form, as a form names them. */
const VALUE_KINDS = {
  bool: "Bool",
  number: "Number",
  string: "String",
  entity: "Entity",
  list: "List",
  object: "Object",
  point: "Point",
  area: "Area",
};

/** A value's words, a list as its items with commas and an object as its names
 *  with their values, "none" when empty, never JSON. */
function valueWords(value) {
  if (value?.kind === "list") {
    return value.value.length ? value.value.map(valueWords).join(", ") : "none";
  }
  if (value?.kind === "object") {
    const named = Object.entries(value.value).map(([name, v]) => `${name}: ${valueWords(v)}`);
    return named.length ? named.join(", ") : "none";
  }
  if (value?.kind === "value") {
    return valueWords(value.value);
  }
  return valueParts(value).text;
}

/** A value, in the API's form, e.g. `{"kind": "number", "value": "40.1"}`
 *  (see Values in docs/API.md), as words for a form. The one place the page
 *  reads a value's form. */
export function valueParts(value) {
  switch (value?.kind ?? "none") {
    case "none":
      return { kind: "Nothing", text: "" };
    case "block":
      // A block, e.g. a definition, is shown by its name (see References to
      // blocks in docs/dsl/language-rules.md).
      return { kind: value.block === "definition" ? "Definition" : "Block", text: value.name };
    case "point":
      return { kind: "Point", text: `${value.at.x}, ${value.at.y}` };
    case "area":
      return { kind: "Area", text: value.area.kind };
    case "list":
    case "object":
      return { kind: VALUE_KINDS[value.kind], text: valueWords(value) };
    default:
      return { kind: VALUE_KINDS[value.kind] ?? value.kind, text: String(value.value) };
  }
}

/** A value in the API's form, from a form's kind, as `valueParts` names it,
 *  and its words: the one place the page makes one. */
export function valueOf(kind, text) {
  switch (kind) {
    case "Number":
      return { kind: "number", value: text.trim() };
    case "Bool":
      return { kind: "bool", value: text === "true" };
    case "Entity":
      return { kind: "entity", value: Number(text) };
    case "Definition":
      return { kind: "block", block: "definition", name: text.trim() };
    case "Nothing":
      return { kind: "none" };
    default:
      return { kind: "string", value: text };
  }
}

export function field(label, control) {
  return el("label", { className: "field" }, label, control);
}

export function select(options, chosen) {
  const picker = el("select", {}, ...options.map(([value, text]) => el("option", { value }, text)));
  picker.value = chosen ?? "";
  return picker;
}

function entityOptions(blank) {
  const rows = session.table.entities.map((e) => [String(e.id), e.name]);
  return blank ? [["", blank], ...rows] : rows;
}

/** The kinds of value the GM may give an attribute declared to hold
 * `declared` (see `kinds` in an entity's state in docs/API.md): only one
 * which fits, as the engine refuses the rest, and nothing only where it fits. */
const FITS = {
  number: ["Number"],
  text: ["String"],
  bool: ["Bool"],
  entity: ["Entity", "Nothing"],
  definition: ["Definition", "Nothing"],
};

/** One item of a list, as a control which gives its value in the API's
 * form: a number, text, yes or no, an entity or a definition. An item of any
 * other kind (a point, an area) is shown in words and kept as it is. */
function itemControl(item, label) {
  const { kind, text } = valueParts(item);
  let control;
  switch (kind) {
    case "Number":
    case "String":
    case "Definition":
      control = el("input", { value: text, ariaLabel: label, inputMode: kind === "Number" ? "decimal" : undefined });
      return { node: control, get: () => valueOf(kind, control.value) };
    case "Bool":
      control = select([["true", "Yes"], ["false", "No"]], text || "true");
      control.setAttribute("aria-label", label);
      return { node: control, get: () => valueOf("Bool", control.value) };
    case "Entity":
      control = select(entityOptions(), text);
      control.setAttribute("aria-label", label);
      return { node: control, get: () => valueOf("Entity", control.value) };
    default:
      return { node: el("span", {}, valueParts(item).text || kind), get: () => item };
  }
}

/** A list or set edited as its items, as the GM would a sheet's: each
 * changed in place, taken out, or added, and the whole set at once, with a
 * reason for the Timeline. A new item is of the kind the others are, or, in
 * an empty list, of the kind chosen. */
function editList(row, name, stored, label) {
  const entries = [];
  const list = el("ul", { className: "list-edit" });
  const kinds = [["Number", "Number"], ["String", "Text"], ["Bool", "Yes or no"], ["Entity", "Entity"], ["Definition", "Definition"]];
  const kind = select(kinds, "Number");
  kind.setAttribute("aria-label", "Kind of a new item");
  // Each control and its Remove are named by where the item is now
  const named = () => {
    entries.forEach((entry, i) => {
      entry.control.node.setAttribute?.("aria-label", `Item ${i + 1}`);
      entry.remove.setAttribute("aria-label", `Remove item ${i + 1}`);
    });
    kind.hidden = entries.length > 0;
  };
  const place = (item) => {
    const control = itemControl(item, "");
    const remove = el("button", { type: "button", className: "small" }, "Remove");
    const entry = { control, remove, node: el("li", {}, control.node, remove) };
    remove.onclick = () => {
      entries.splice(entries.indexOf(entry), 1);
      entry.node.remove();
      named();
    };
    entries.push(entry);
    list.append(entry.node);
    named();
    return entry;
  };
  stored.value.forEach(place);
  const add = el("button", { type: "button" }, "Add an item");
  add.onclick = () => {
    const k = entries.length ? valueParts(entries[0].control.get()).kind : kind.value;
    const blank = { Number: { kind: "number", value: "0" }, Bool: { kind: "bool", value: true }, Entity: { kind: "entity", value: session.table.entities[0]?.id ?? 0 } }[k] ?? valueOf(k, "");
    place(blank).control.node.focus?.();
  };
  const reason = el("input", {});
  show(
    `${row.name}: ${label}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          editing({
            kind: "set",
            entity: row.id,
            attribute: name,
            value: { kind: "list", value: entries.map((entry) => entry.control.get()) },
            reason: reason.value.trim() || null,
          });
        },
      },
      list,
      el("div", { className: "row" }, kind, add),
      field("Reason, for the Timeline", reason),
      el("button", { type: "submit", className: "main" }, "Set"),
    ),
  );
  focusFirst();
}

export function editAttribute(row, name, stored, declared, label = name) {
  if (stored?.kind === "list") {
    return editList(row, name, stored, label);
  }
  const { kind, text } = valueParts(stored);
  const fits = FITS[declared];
  const kinds = [
    ["Number", "Number"],
    ["String", "Text"],
    ["Bool", "Yes or no"],
    ["Entity", "Entity"],
    ["Definition", "Definition"],
    ["Nothing", "Nothing"],
  ].filter(([k]) => !fits || fits.includes(k));
  const type = select(kinds, fits && !fits.includes(kind) ? fits[0] : kind);
  const value = el("input", { value: text });
  const entity = select(entityOptions(), kind === "Entity" ? text : null);
  const flag = select([["true", "Yes"], ["false", "No"]], text || "true");
  const reason = el("input", {});
  const shows = () => {
    value.hidden = !["Number", "String", "Definition"].includes(type.value);
    entity.hidden = type.value !== "Entity";
    flag.hidden = type.value !== "Bool";
  };
  type.onchange = shows;
  shows();
  const stored_ = () => {
    switch (type.value) {
      case "Bool":
        return valueOf("Bool", flag.value);
      case "Entity":
        return valueOf("Entity", entity.value);
      default:
        return valueOf(type.value, value.value);
    }
  };
  show(
    `${row.name}: ${label}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          editing({
            kind: "set",
            entity: row.id,
            attribute: name,
            value: stored_(),
            reason: reason.value.trim() || null,
          });
        },
      },
      field("Kind", type),
      value,
      entity,
      flag,
      field("Reason, for the Timeline", reason),
      el("button", { type: "submit", className: "main" }, "Set"),
    ),
  );
  focusFirst();
}

/** What the GM can make, and where things can go, read as Add or Move
 * opens, as it changes only with the content; with nothing, if it cannot
 * be had, so each asks as before. */
async function catalogue() {
  return request("/catalogue").catch(() => ({ definitions: [], holders: {}, types: {} }));
}

/** A choice of the slots and containers of `to` which can take something of
 * `type`, by their labels, after Directly in it; with `container`, the
 * first container which can is chosen, as where a thing given goes. */
function holderChoice(known, to, type, { container = false } = {}) {
  const picker = select([["", "Directly in it"]]);
  const update = () => {
    const into = session.table.entities.find((e) => String(e.id) === String(to()));
    const kinds = known.types[type()] ?? [type()];
    const fits = (known.holders[into?.entity_type] ?? []).filter((h) => kinds.includes(h.holds));
    picker.replaceChildren(
      el("option", { value: "" }, "Directly in it"),
      ...fits.map((h) => el("option", { value: h.name }, h.label)),
    );
    picker.value = (container && fits.find((h) => !h.slot)?.name) || "";
    picker.disabled = fits.length === 0;
  };
  update();
  return { picker, update };
}

/** Where `row` can be moved to, by id and name: the places, which hold a
 * map, and what has a slot or container which takes something of its type,
 * not each entity there is, such as a Javelin or Chain mail (see The GM at
 * the table in docs/page/gm-screen.md). Where the game says nothing of where things go, all
 * of them, as before. */
function movePlaces(known, row) {
  return placesFor(known, row.entity_type, row.id);
}

/** The same, in the order a GM looks for them: the places, then the party,
 * who are given things, then everything else, each in a group of its own, so
 * the party is not found among eighty monsters' packs. A world which says
 * nothing of where things go is one group, as before. */
function movePlacesGrouped(known, row) {
  const flat = movePlaces(known, row);
  const places = new Set(session.table.place_types ?? []);
  const rows = new Map(session.table.entities.map((e) => [String(e.id), e]));
  const part = (test) => flat.filter(([id]) => rows.has(id) && test(rows.get(id)));
  const groups = [
    ["Places", part((e) => places.has(e.entity_type))],
    ["The party", part((e) => e.seat && !places.has(e.entity_type))],
    ["Everything else", part((e) => !e.seat && !places.has(e.entity_type))],
  ].filter(([, items]) => items.length > 0);
  return groups.length > 1 ? groups : [[null, flat]];
}

/** A choice with its options in groups, as `select` makes it from one list. */
function selectGrouped(groups) {
  const picker = el(
    "select",
    {},
    ...groups.flatMap(([label, items]) => {
      const options = items.map(([value, text]) => el("option", { value }, text));
      return label ? [el("optgroup", { label }, ...options)] : options;
    }),
  );
  picker.value = groups[0]?.[1][0]?.[0] ?? "";
  return picker;
}

/** The same for something of `type`, which Add to the world may not know yet,
 * when anything which holds anything goes; `[id, name]` of each. */
function placesFor(known, type, not = null) {
  const kinds = type == null ? null : known.types[type] ?? [type];
  const places = session.table.place_types ?? [];
  const goes = (e) =>
    places.includes(e.entity_type) ||
    (known.holders[e.entity_type] ?? []).some((h) => kinds == null || kinds.includes(h.holds));
  const wanted = session.table.entities.filter((e) => e.id !== not && goes(e));
  return wanted.length ? wanted.map((e) => [String(e.id), e.name]) : entityOptions().filter(([id]) => id !== String(not));
}

export async function moveEntity(row) {
  const known = await catalogue();
  const to = selectGrouped(movePlacesGrouped(known, row));
  const holder = holderChoice(known, () => to.value, () => row.entity_type);
  to.onchange = holder.update;
  const reason = el("input", {});
  show(
    `Move ${row.name}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: async (event) => {
          event.preventDefault();
          const body = {
            kind: "move",
            entity: row.id,
            to: Number(to.value),
            holder: holder.picker.value || null,
            reason: reason.value.trim() || null,
          };
          const said = `Moved ${row.name} to ${to.selectedOptions[0]?.textContent}.`;
          // A status which holds it where it is says why, and the GM can
          // move it anyway (see Held in place in docs/dsl/statuses.md).
          const answer = await request("/edits", { method: "POST", body })
            .catch((e) => ({ kind: "rejected", reason: e.message }));
          if (answer.kind === "halted" && answer.reason.includes("Move it anyway")) {
            if (await ask(answer.reason, "Move it anyway", "Do not move")) {
              editing({ ...body, anyway: true }, said);
            }
            return;
          }
          act(async () => {
            dialog.close();
            if (answer.kind === "accepted") {
              info(said);
            }
            return answer;
          });
        },
      },
      field("To", to),
      field("Slot or container", holder.picker),
      field("Reason, for the Timeline", reason),
      el("button", { type: "submit", className: "main" }, "Move"),
    ),
  );
  focusFirst();
}

/** A name of the GM's, in place of its own and any number the engine gave
 *  it (see Names told apart in docs/engine/worlds.md). */
export function renameEntity(row) {
  const name = el("input", { required: true, value: row.name });
  const reason = el("input", {});
  show(
    `Rename ${row.name}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          editing({ kind: "rename", entity: row.id, name: name.value.trim(), reason: reason.value.trim() || null });
        },
      },
      field("Name", name),
      field("Reason, for the Timeline", reason),
      el("button", { type: "submit", className: "main" }, "Rename"),
    ),
  );
  focusFirst();
}

export async function removeEntity(row) {
  if (await ask("It goes from the world for good.", "Remove for good", "Cancel", { title: `Remove ${row.name}?`, danger: true })) {
    session.chosen = null;
    tableChanged();
    editing({ kind: "remove", entity: row.id, reason: null });
  }
}

/** Adds something to the world: its name, and what it is, of the game's
 * kinds of thing and definitions, chosen from a picker, the definitions by
 * their names; and where, with the slot or container of it, the first
 * container which can take it chosen, so an item given a character is in
 * its pack, where the sheet lists it. */
const ADD_MOST = 50;

/** A key made from a name, as the workshop makes a block's (`Crypt Ghoul`
 * is `crypt_ghoul`), or `fallback` where it has no letters or digits. */
const keyFrom = (name, fallback) => {
  const made = name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
  return !made ? fallback : /^[0-9]/.test(made) ? `_${made}` : made;
};

export async function addEntity() {
  const { types } = session.table;
  const known = await catalogue();
  const name = el("input", { required: true });
  const key = el("input", {});
  // A key is made from the name, as a design's blocks are keyed from a label,
  // and the next free one if that is taken; the GM may write their own
  const keyFor = (base, n) => (n === 1 ? base : `${base}_${n}`);
  const keyMade = (many) => {
    const taken = new Set(session.table.entities.map((e) => e.key).filter(Boolean));
    const base = keyFrom(name.value.trim(), "thing");
    for (let i = 1; ; i++) {
      const tried = i === 1 ? base : `${base}_${i}`;
      if (Array.from({ length: many }, (_, k) => keyFor(tried, k + 1)).every((k) => !taken.has(k))) {
        return tried;
      }
    }
  };
  const keyShown = el("summary", {}, "Key");
  const showKey = () => {
    const many = Math.max(1, Number(count.value) || 1);
    const made = name.value.trim() ? keyMade(many) : "";
    key.placeholder = made;
    keyShown.textContent = key.value.trim() ? `Key: ${key.value.trim()}` : made ? `Key: ${made}` : "Key";
  };
  const count = el("input", { type: "number", min: 1, max: ADD_MOST, step: 1, value: "1", required: true });
  let made = null;
  let madeType = null;
  const said = el("p", { className: "said error", role: "alert" });
  const named = known.definitions.length
    ? known.definitions
    : session.table.definitions.map((d) => ({ name: d, label: d, type: null }));
  // A row's key is for the search, and is shown only where two rows would
  // otherwise read the same
  // A kind of thing says its own label, else is read in words (`kit_choice`
  // as Kit choice), by its key only where it reads as another
  const words = (t) => {
    const own = session.table.type_words?.[t]?.label;
    if (own) {
      return own;
    }
    const said = t.replace(/_/g, " ");
    return said.charAt(0).toUpperCase() + said.slice(1);
  };
  const read = new Map();
  [...types.map(words), ...named.map((d) => d.label)].forEach((l) => read.set(l.toLowerCase(), (read.get(l.toLowerCase()) ?? 0) + 1));
  const items = [
    ...types.map((t) => ({
      id: `type:${t}`,
      label: words(t),
      key: t,
      end: read.get(words(t).toLowerCase()) > 1 ? t : null,
      group: "type",
      type: t,
    })),
    ...named.map((d) => ({
      id: `definition:${d.name}`,
      label: d.label,
      key: d.name,
      end: read.get(d.label.toLowerCase()) > 1 ? d.name : null,
      group: "definition",
      type: d.type,
      facets: { kind: d.type },
    })),
  ];
  const placesNow = () => [["", "Nowhere"], ...placesFor(known, madeType)];
  const where = select(placesNow());
  const holder = holderChoice(known, () => where.value, () => madeType, { container: true });
  where.onchange = holder.update;
  // What it is decides where it can go, so the choice of where follows it
  const offerWhere = () => {
    const was = where.value;
    where.replaceChildren(...placesNow().map(([value, text]) => el("option", { value }, text)));
    where.value = [...where.options].some((o) => o.value === was) ? was : "";
  };
  const places = session.table.place_types ?? [];
  const likely = (item) =>
    item.group === "definition" && item.type != null && (places.includes(item.type) || (known.holders[item.type] ?? []).length > 0) ? 1 : 0;
  const peekCard = definitionPeek((name) => request(`/definitions/${encodeURIComponent(name)}/card`));
  const what = Picker.picker({
    label: "What it is",
    placeholder: "Find a kind or definition",
    compact: true,
    groups: [{ name: "type", label: "Kinds of thing" }, { name: "definition", label: "Definitions" }],
    facets: [{ name: "kind", label: "Kind" }],
    items,
    // What a GM most likely means first, before how well a search fits: a
    // definition of a kind which holds things (a creature, with its pack) or
    // is a place, as a language or an item is not
    sorts: [{ label: "Best match", compare: (a, b) => likely(b) - likely(a) }],
    // A definition is drawn by its game's card, where its type has one
    peek: (item) => (item.group === "definition" ? peekCard(item.key) : null),
    onPick: (item) => {
      made = item.id;
      madeType = item.type;
      offerWhere();
      holder.update();
      said.textContent = "";
      // Named for what it is, until the GM names it
      if (!name.value.trim()) {
        const words = item.label.replace(/_/g, " ");
        name.value = words.charAt(0).toUpperCase() + words.slice(1);
        showKey();
      }
    },
  });
  name.oninput = showKey;
  count.oninput = showKey;
  key.oninput = showKey;
  showKey();
  const values = el("input", { placeholder: '{"STR": {"kind": "number", "value": "1"}}' });
  show(
    "Add to the world",
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          if (!made) {
            said.textContent = "Choose what it is.";
            what.focus();
            return;
          }
          const [from, ...rest] = made.split(":");
          let given = {};
          try {
            given = values.value.trim() ? JSON.parse(values.value) : {};
          } catch {
            values.setCustomValidity("This must be JSON.");
            values.reportValidity();
            return;
          }
          // The box's own min and max have refused anything else
          const many = Number(count.value);
          const one = (n) => ({
            kind: "create",
            name: name.value.trim(),
            // The rest are told apart by a number, as the page numbers its own keys
            key: keyFor(key.value.trim() || keyMade(many), n),
            entity_type: from === "type" ? rest.join(":") : null,
            definition: from === "definition" ? rest.join(":") : null,
            location: where.value ? Number(where.value) : null,
            holder: where.value && holder.picker.value ? holder.picker.value : null,
            values: given,
          });
          const to = where.value ? ` to ${where.selectedOptions[0]?.textContent}` : "";
          // Several are one edit, all or none, so one Undo takes them back
          editing(
            many === 1
              ? one(1)
              : { kind: "batch", reason: `Added ${many} of ${name.value.trim()}`, edits: Array.from({ length: many }, (_, i) => one(i + 1)) },
            many === 1 ? `Added ${name.value.trim()}${to}.` : `Added ${many} of ${name.value.trim()}${to}.`,
          );
        },
      },
      el("div", { className: "field" }, "What it is", what.node),
      field("Name", name),
      field("How many", count),
      el("details", { className: "key-fold" }, keyShown, field("Key, to name it by", key)),
      field("Where", where),
      field("Slot or container", holder.picker),
      field("Attributes it has no default for, as stored", values),
      said,
      el("button", { type: "submit", className: "main" }, "Add"),
    ),
  );
  what.focus();
}

export function otherView(row, view) {
  const shown = view.subject_type ? `?subject=${row.id}` : "";
  request(`/views/${encodeURIComponent(view.name)}${shown}`, { character: row.key ?? row.id })
    .then((model) => show(view.name, ...nodes(...viewPanels(model))))
    .catch((e) => {
      problem(e.message);
      render();
    });
}

export function everythingList(table) {
  const selected = session.selected;
  const { scene } = table;
  // Each thing's `line`, its bars and quick buttons, for the one chosen, or
  // for all with Lines: the party has them already (see The GM's table on
  // the page in docs/page/gm-screen.md)
  const withLines = worldLinesShown();
  // What a search finds: what is called by the text, and what holds it,
  // which is opened (see The GM's table on the page in docs/page/gm-screen.md)
  const wanted = (session.worldSearch ?? "").trim().toLowerCase();
  const called = (row) => wanted === "" || shownName(table, row).toLowerCase().includes(wanted);
  const insides = new Map();
  const inside = (row) => {
    if (!insides.has(row.id)) {
      insides.set(row.id, (scene.under.get(row.id) ?? []).some((r) => called(r) || inside(r)));
    }
    return insides.get(row.id);
  };
  const found = (row) => called(row) || (wanted !== "" && inside(row));
  // Who has what was found, in a few lines above the list (see The GM's
  // table on the page in docs/page/gm-screen.md)
  const whoHas = wanted === "" ? null : foundLine(table, scene, called, choose);
  const line = (row, deep) => {
    const form = !deep && (withLines || row.id === session.chosen) && table.lineForms?.get(row.id);
    const held = scene.under.get(row.id) ?? [];
    return h(
      "li",
      { className: "pick", key: row.id, hidden: !found(row) },
      h(
        "div",
        { className: "pick-head" },
        h("input", {
          type: "checkbox",
          checked: selected.has(row.id),
          "aria-label": `Select ${shownName(table, row)}`,
          title: "Select for Commands, Ask and Bring into turns",
          onchange: (event) => {
            if (event.currentTarget.checked) {
              selected.add(row.id);
            } else {
              selected.delete(row.id);
            }
            tableChanged();
            render();
          },
        }),
        h(
          "button",
          {
            type: "button",
            onclick: () => choose(row, { open: true }),
            title: "Open in Chosen",
            "aria-current": row.id === session.chosen ? "true" : null,
          },
          row.seat ? `${shownName(table, row)} (character)` : shownName(table, row),
        ),
        // What it takes of its holder: a size, and the other slots it fills
        row.holder?.size !== undefined && row.holder.size !== 1
          ? h("span", { className: "hint held-size" }, ` size ${row.holder.size}`)
          : null,
        row.holder?.also?.length
          ? h("span", { className: "hint held-also" }, ` also fills ${row.holder.also.join(", ")}`)
          : null,
      ),
      form && form.drawn ? Sheet.form(form, formContext()) : null,
      held.length ? folded(row, held) : null,
    );
  };
  // What a thing holds, has learnt or has chosen, by its slot or container,
  // or else by its kind of ability, as its sheet groups them; closed until
  // opened, and open again after a redraw while the GM keeps it so.
  const folded = (row, held) => {
    const opening = wanted !== "" ? inside(row) : session.unfolded?.has(row.id) ?? false;
    return h(
      "details",
      {
        className: "holds",
        open: opening,
        ref: opened(opening),
        ontoggle: (event) => {
          session.unfolded ??= new Set();
          if (event.currentTarget.open) {
            session.unfolded.add(row.id);
          } else {
            session.unfolded.delete(row.id);
          }
        },
      },
      h("summary", {}, `What ${shownName(table, row)} has (${held.length})`),
      ...heldGroups(held).flatMap((group) => [
        h(
          "p",
          { className: `holds-label${isOver(group) ? " over" : ""}`, key: `${group.key}:label` },
          groupLabel(group),
        ),
        h("ul", { key: `${group.key}:list` }, ...group.rows.map((r) => line(r, true))),
      ]),
    );
  };
  const all = (rows) =>
    hbutton("Select all here", () => {
      rows.forEach((r) => selected.add(r.id));
      tableChanged();
      render();
    }, "small");
  // A place is a thing too, as a party's treasure is, with values and what it
  // holds: Open shows it in Chosen
  const opener = (place, label) =>
    place ? hnamed(hbutton("Open", () => choose(place, { open: true }), "small"), `Open ${label}`) : null;
  const search = h("input", {
    type: "search",
    className: "world-search",
    placeholder: "Find by name",
    "aria-label": "Find in the world",
    value: session.worldSearch ?? "",
    oninput: (event) => {
      session.worldSearch = event.currentTarget.value;
      render();
    },
  });
  // The map shown first, as the GM is looking at it
  const map = currentMap();
  const places = [...scene.places.filter((p) => p.id === map), ...scene.places.filter((p) => p.id !== map)];
  // The current map's place open, as the GM is looking at it; every other,
  // and Elsewhere, folded by its name and how much is in it, open again
  // after a redraw while the GM keeps it so, and while a search finds
  // something in it. With no map, all are open.
  const placeOf = (key, label, rows, place = null) => {
    if (map == null || key === map) {
      return h(
        Fragment,
        { key },
        h("p", { className: "list-label" }, label, " ", all(rows), " ", opener(place, label)),
        h("ul", {}, ...rows.map((r) => line(r, false))),
      );
    }
    const opening = (wanted !== "" && rows.some(found)) || (session.placesOpen?.has(key) ?? false);
    return h(
      "details",
      {
        className: "world-place",
        key,
        "data-place": String(key),
        open: opening,
        ref: opened(opening),
      },
      // The GM's choice is kept as they make it, on the click, not on the
      // toggle which follows, so a redraw between the two cannot undo it; a
      // search opening it is no choice of theirs
      h("summary", {
        className: "list-label",
        onclick: (event) => {
          session.placesOpen ??= new Set();
          if (event.currentTarget.parentElement.open) {
            session.placesOpen.delete(key);
          } else {
            session.placesOpen.add(key);
          }
        },
      }, `${label} (${rows.length})`),
      all(rows),
      opener(place, label),
      h("ul", {}, ...rows.map((r) => line(r, false))),
    );
  };
  const list = h(
    "div",
    { className: "world-places" },
    ...places.map((place) => placeOf(place.id, shownName(table, place), scene.under.get(place.id), place)),
    ...(scene.loose.length ? [placeOf("elsewhere", "Elsewhere", scene.loose)] : []),
  );
  return h(
    "section",
    { className: "view-panel table-list" },
    h("h3", {}, "The world"),
    selectionBar(table),
    h(
      "div",
      { className: "world-tools" },
      search,
      h("button", {
        type: "button",
        className: "small",
        onclick: toggleWorldLines,
        "aria-pressed": String(withLines),
        title: withLines
          ? "Show each thing on one line, and the chosen one's bars and buttons"
          : "Show every thing's bars and buttons, as the party shows them",
      }, "Lines"),
    ),
    whoHas,
    list,
    h(
      "div",
      { className: "buttons" },
      session.table.place_types?.length ? hbutton("Add a map...", addMap) : null,
      hbutton("Add to the world", addEntity),
    ),
  );
}

/** A place and its map in one step, by the form the guide's Add a place
 * asks with (see Adding a place in docs/page/gm-screen.md): the place made, given its
 * grid, and shown on the Map tab. Either refused, the form says why and
 * keeps what was typed. */
export function addMap() {
  const { place_types: types, type_words: words, sees, units, entities } = session.table;
  const scale = session.allMaps?.find((m) => m.scale)?.scale ?? "5";
  const taken = new Set(entities.map((e) => e.key).filter(Boolean));
  const keyOf = (text) => {
    const key = text.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
    return /^[0-9]/.test(key) ? `place_${key}` : key || "place";
  };
  const sent = async (body) => {
    const outcome = await request("/edits", { method: "POST", body });
    if (outcome.kind === "rejected" || outcome.kind === "halted") {
      throw new Error(outcome.reason);
    }
  };
  const made = Places.form({
    types,
    words,
    sees,
    units,
    scale,
    submit: "Add the map",
    main: true,
    onSubmit: async (place) => {
      let key = keyOf(place.name);
      for (let n = 2; taken.has(key); n++) {
        key = `${keyOf(place.name)}_${n}`;
      }
      await sent({ kind: "create", name: place.name, key, entity_type: place.type, values: {}, ...(place.description ? { description: place.description } : {}) });
      taken.add(key);
      if (place.grid !== "none") {
        const set = { grid: place.grid, columns: place.columns, rows: place.rows, scale: place.scale };
        if (place.orientation) {
          set.orientation = place.orientation;
        }
        if (place.fog) {
          set.fog = "sight";
        }
        await sent({ kind: "map", map: key, set, reason: `${place.name} made` });
      }
      dialog.close();
      // Shown on the Map tab, by its id, which the server says by its key
      // whatever the page has read since, as Show on map does
      if (place.grid !== "none") {
        const made = await request(`/maps/${encodeURIComponent(key)}`).catch(() => null);
        if (made) {
          session.mapId = made.id;
          session.tab = "map";
        }
      }
      await refresh();
    },
  });
  show("Add a map", made.node);
  made.focus();
}

/** A group's heading: its label, how many it holds, or how full it is, where
 * its container has a capacity, "Pack: 7 of 6", and marked over when it is. */
function groupLabel(group) {
  if (group.capacity !== undefined) {
    return `${group.label}: ${group.used} of ${group.capacity}${isOver(group) ? " (over)" : ""}`;
  }
  return group.rows.length > 1 ? `${group.label} (${group.rows.length})` : group.label;
}

const isOver = (group) => group.capacity !== undefined && group.used > group.capacity;

/** What something holds, in groups: those in a slot or container by it, in
 * the order the game declares them, then abilities by their kind, then the
 * rest, each in entity order. */
function heldGroups(held) {
  const groups = new Map();
  for (const r of held) {
    const [key, label, order] = r.holder
      ? [`holder:${r.holder.name}`, r.holder.label, r.holder.order]
      : r.ability
      ? [`ability:${r.ability}`, r.ability, Number.MAX_SAFE_INTEGER - 1]
      : ["other", "Other", Number.MAX_SAFE_INTEGER];
    if (!groups.has(key)) {
      groups.set(key, { key, label, order, first: groups.size, rows: [], used: r.holder?.used, capacity: r.holder?.capacity });
    }
    groups.get(key).rows.push(r);
  }
  return [...groups.values()].sort((a, b) => a.order - b.order || a.first - b.first);
}

/** Where each thing a search finds is, outer holder first: "Wren (Pack)",
 * "Wren, Pouch (Belt)" for one in a pouch worn on a belt, "in The Crypt" for one which lies
 * in a place, and "Chest in The Crypt" for one in a chest which lies there.
 * A thing in no place says "nowhere". */
function whereIs(table, scene, row, byId) {
  const chain = [];
  for (let at = byId.get(row.parent); at; at = byId.get(at.parent)) {
    chain.unshift(at);
  }
  const place = chain.length && scene.places.includes(chain[0]) ? chain.shift() : null;
  const via = chain.map((r) => shownName(table, r)).join(", ");
  // One in a container says where that container is carried, as "Wren,
  // Pouch (Belt)"; one held directly, its own slot
  const slotOf = (chain.length > 1 ? chain[chain.length - 1] : row).holder?.label;
  const slot = slotOf ? ` (${slotOf})` : "";
  if (!chain.length) {
    return place ? `in ${shownName(table, place)}` : "nowhere";
  }
  // The outer holder is a seated character or what lies in a place
  const inPlace = place && !chain[0].seat ? ` in ${shownName(table, place)}` : "";
  return `${via}${slot}${inPlace}`;
}

/** What a search of the world finds, and who has it, a line for each name,
 * "Rope: Wren (Pack), Brannoc (Belt)", each holder opening that thing in
 * Chosen: up to three names, and up to four holders to a name, and "and N
 * more" for the rest. Seated characters and places are not listed: the
 * question is who carries a thing. */
function foundLine(table, scene, called, choose) {
  const byId = new Map();
  for (const r of [...scene.places, ...scene.loose, ...[...scene.under.values()].flat()]) {
    byId.set(r.id, r);
  }
  const names = new Map();
  for (const r of [...byId.values()].sort((a, b) => a.id - b.id)) {
    if (!r.seat && !scene.places.includes(r) && called(r) && r.parent != null) {
      const name = shownName(table, r);
      names.set(name, [...(names.get(name) ?? []), r]);
    }
  }
  if (!names.size) {
    return null;
  }
  const shown = [...names].slice(0, 3);
  const more = names.size - shown.length;
  return h(
    "div",
    { className: "world-found", role: "region", "aria-label": "Who has what was found" },
    ...shown.map(([name, rows]) =>
      h(
        "p",
        { key: name },
        h("strong", {}, `${name}: `),
        ...rows.slice(0, 4).flatMap((r, i) => [
          i ? ", " : null,
          h(
            "button",
            {
              type: "button",
              className: "link-like",
              title: `Open ${name} in Chosen`,
              onclick: () => choose(r, { open: true }),
            },
            whereIs(table, scene, r, byId),
          ),
        ]),
        rows.length > 4 ? ` and ${rows.length - 4} more` : null,
      )),
    more > 0 ? h("p", { className: "hint" }, `and ${more} more name${more === 1 ? "" : "s"}`) : null,
  );
}

/** Whether the world list shows every thing's line, for this browser. */
function worldLinesShown() {
  try {
    return localStorage.getItem(WORLD_LINES) === "shown";
  } catch {
    return false;
  }
}

function toggleWorldLines() {
  try {
    if (worldLinesShown()) {
      localStorage.removeItem(WORLD_LINES);
    } else {
      localStorage.setItem(WORLD_LINES, "shown");
    }
  } catch {
    // Remembering is a convenience: without it, the list stays as it is.
  }
  render();
}

/** What is selected, and what can be done with it (see The GM in docs/engine/gm.md). */
function selectionBar(table) {
  const selected = [...session.selected];
  if (selected.length === 0) {
    return h(
      "p",
      { className: "hint world-purpose" },
      "Everything in the world, by place. Open one to see it in Chosen; tick several to act on them together.",
    );
  }
  const turns = session.summary.turns;
  return h(
    "div",
    { className: "buttons selection" },
    h("span", {}, `${selected.length} selected`),
    table.commands.length ? hbutton("Commands...", () => commandsFor(table)) : null,
    table.asks.length ? hbutton("Ask...", () => askDialog("Ask for a roll", table.asks, selected, table)) : null,
    turns ? hbutton("Bring into turns", () => joinSelected(table)) : null,
    hbutton("Clear", () => {
      session.selected.clear();
      tableChanged();
      render();
    }),
  );
}

export function nameOf(table, id) {
  const row = table.entities.find((e) => e.id === id);
  return row ? shownName(table, row) : `#${id}`;
}

/** A definition's card in the world, for a picker of the GM's. */
const worldCard = (name) => request(`/definitions/${encodeURIComponent(name)}/card`);

/** A choice with more options than this is a picker, as an action's input
 * is (see Choosing an action's inputs in docs/page/playing.md). */
const LONG_CHOICE = 8;

/** What an option of a parameter is called: the game's label, or, for an
 *  entity, its name on the screen, or the value as it reads. */
function optionLabel(table, param, value, i) {
  if (table && value?.kind === "entity") {
    return nameOf(table, value.value);
  }
  return param.labels?.[i] ?? valueParts(value).text;
}

/** A field asking for one of a command's values, by its kind, and how to
 *  read what was given. */
export function paramField(table, param, cardOf = table ? worldCard : null, nothing = null) {
  const stored = (kind, text) => valueOf(VALUE_KINDS[kind] ?? "String", text);
  if (param.waits) {
    // Its options read `self`, and are being worked out for those it runs on
    // (see Commands in docs/dsl/commands.md)
    return {
      control: field(param.label, select([["", "Working out the choices..."]], "")),
      read: () => undefined,
      missing: () => `Wait for the choices of ${param.label.toLowerCase()}.`,
    };
  }
  if (param.options && param.options.length === 0) {
    return {
      control: field(param.label, select([["", "Nothing to choose from"]], "")),
      read: () => undefined,
      missing: () => `There is nothing for ${param.label.toLowerCase()}: leave out those it is not for.`,
    };
  }
  if (param.options && param.options.length > LONG_CHOICE) {
    // A long choice, such as a fifth edition game's items, is found by name in a picker,
    // nothing chosen until one is (see Pickers in docs/page/module.md); where it is of
    // definitions, each is drawn by its game's card
    let chosen = param.default ? JSON.stringify(param.default) : null;
    const peekCard = cardOf ? definitionPeek(cardOf) : null;
    const picker = Picker.picker({
      // Its list and the card side by side, where there are cards to draw
      className: peekCard && param.options.some((v) => v.kind === "block") ? "picker-beside" : undefined,
      peek: peekCard ? (item) => (item.name ? peekCard(item.name, item.label) : null) : null,
      label: param.label,
      compact: true,
      nothing,
      placeholder: `Find ${param.label.toLowerCase()}`,
      chosen: chosen ? [chosen] : [],
      items: param.options.map((v, i) => ({
        id: JSON.stringify(v),
        label: optionLabel(table, param, v, i),
        key: valueParts(v).text,
        name: v.kind === "block" ? v.name : null,
      })),
      onPick: (item) => {
        chosen = item.id;
      },
    });
    // Asked for before it is sent, until one is chosen
    return {
      control: el("div", { className: "field" }, param.label, picker.node),
      read: () => (chosen == null ? undefined : JSON.parse(chosen)),
      missing: () => (chosen == null ? `Choose ${param.label.toLowerCase()}.` : null),
      focus: () => picker.focus(),
    };
  }
  if (param.options) {
    // A definition is shown by what it makes is called, which the engine
    // gives as labels (see Commands in docs/dsl/commands.md).
    const options = param.options.map((v, i) => [JSON.stringify(v), optionLabel(table, param, v, i)]);
    // Nothing is chosen until the GM chooses, where the game's default says
    // so (`blank`), as the first of them may be one to think twice of
    const blank = Boolean(param.blank && !param.default);
    if (blank) {
      options.unshift(["", "Choose..."]);
    }
    const picker = select(options, param.default ? JSON.stringify(param.default) : options[0]?.[0]);
    return {
      control: field(param.label, picker),
      read: () => (picker.value === "" ? undefined : JSON.parse(picker.value)),
      missing: () => (blank && picker.value === "" ? `Choose ${param.label.toLowerCase()}.` : null),
      focus: () => picker.focus(),
    };
  }
  if (param.kind === "bool") {
    const picker = select([["true", "Yes"], ["false", "No"]], valueParts(param.default ?? valueOf("Bool", "true")).text);
    return { control: field(param.label, picker), read: () => stored("bool", picker.value) };
  }
  if (param.kind === "entity") {
    const rows = entityOptions();
    const picker = select(rows, rows[0]?.[0]);
    return { control: field(param.label, picker), read: () => stored("entity", picker.value) };
  }
  const input = el("input", {
    value: param.default ? valueParts(param.default).text : "",
    required: !param.default,
    inputMode: param.kind === "number" ? "decimal" : "text",
  });
  return {
    control: field(param.label, input),
    read: () => (input.value.trim() === "" && param.default ? param.default : stored(param.kind, input.value)),
    // Said in words before it is sent, as a program's complaint of it would be in its own
    missing: () => {
      const text = input.value.trim();
      if (text === "") {
        return param.default ? null : `${param.label} needs a value.`;
      }
      return param.kind === "number" && !/^[+-]?\d+(\.\d+)?$/.test(text) ? `${param.label} needs a number.` : null;
    },
    focus: () => input.focus(),
  };
}

/** Whether one of `made`, the fields `paramField` made, is still to be
 *  chosen: it is said where `said` goes after `after`, with the field
 *  focused, and nothing is sent. */
export function wanting(made, said, after) {
  const missing = made.find((m) => m.missing?.());
  if (!missing) {
    return false;
  }
  // Said in the form only when it is needed, so a closed dialog leaves no
  // empty line behind
  if (!said.isConnected) {
    after.after(said);
  }
  said.textContent = missing.missing();
  missing.focus();
  return true;
}

/** What a request answers, or, if it fails, its error as a refusal, so
 *  `stays` keeps the dialog open and says why in it. */
export async function sent(promise) {
  try {
    return await promise;
  } catch (e) {
    return { kind: "rejected", reason: e.message };
  }
}

/** Whether a command or ask was refused or halted, so its dialog stays
 *  open, with what was typed, and says why where `said` is put after
 *  `after`: the dialog is closed only for what was done. */
export function stays(ran, said, after) {
  if (ran.kind !== "rejected" && ran.kind !== "halted") {
    return false;
  }
  if (!said.isConnected) {
    after.after(said);
  }
  // The sentence, and for the GM the place of a rule which failed, in a fold
  const sentence = plain(ran.reason);
  said.replaceChildren(sentence, ...[foldElement(sentence, el)].filter(Boolean));
  return true;
}

/** The chosen one's commands, found by name in a picker; choosing one asks
 *  for its values, in the same dialog, and runs it on that one alone. */
export function chooseCommand(table, row, commands) {
  const picker = Picker.picker({
    label: "Commands",
    searchFrom: 0,
    mark: false,
    placeholder: "Find a command, e.g. give",
    items: commands.map((c) => ({ id: c.command, label: c.label })),
    onPick: (item) => commandsFor(table, { command: commands.find((c) => c.command === item.id), on: [row.id] }),
  });
  show(`Commands for ${shownName(table, row)}`, picker.node);
  picker.focus();
}

/** The commands the game offers on a creature in a fight which are for
 *  `id`, as a fifth edition game's Yield: none where it is not taking part (see `fight` in
 *  Commands in docs/dsl/commands.md). */
export function fightCommandsFor(table, id) {
  return (table.fightCommands ?? []).filter((c) => (table.fightFits?.[c.command] ?? []).includes(id));
}

/** Their buttons, each running it on `row` alone, asking for its values:
 *  small, and named for whom, in a group a test or a screen reader finds by
 *  its name. `null` where there are none. */
export function fightButtons(table, row, { then = null, afterwards = null, before = null } = {}) {
  const commands = fightCommandsFor(table, row.id);
  if (commands.length === 0) {
    return null;
  }
  const name = shownName(table, row);
  return h(
    "span",
    { className: "fight-commands", role: "group", "aria-label": `In the fight: ${name}` },
    ...commands.map((c) =>
      hnamed(hbutton(c.label, () => {
        before?.();
        commandsFor(table, { command: c, on: [row.id], then, afterwards });
      }, "small"), `${c.label}, ${name}`)
    ),
  );
}

/** The commands which run on the whole party, found by name in a picker;
 *  choosing one asks for its values and runs it on every seated character
 *  `on`, as one tick (see The GM at the table in docs/page/gm-screen.md), and `then` once
 *  it has run and the world is read again. */
export function chooseForParty(table, on, commands, then = null) {
  const picker = Picker.picker({
    label: "Commands",
    searchFrom: 0,
    mark: false,
    placeholder: "Find a command, e.g. rest",
    items: commands.map((c) => ({ id: c.command, label: c.label })),
    onPick: (item) => commandsFor(table, { command: commands.find((c) => c.command === item.id), on, afterwards: then }),
  });
  show("Commands for the whole party", picker.node);
  picker.focus();
}

/** For a command run on several, with a choice of definitions among its
 * values, a switch to give each a choice of its own, "A different Item for
 * each": a row for each of them, and a button beside it for another for the
 * same one. Each row is run on its own, so each is a give of its own. `null`
 * where the command has no such choice. */
function differentForEach(table, command, made, on) {
  const at = command.params.findIndex((p) => p.options?.some((v) => v.kind === "block"));
  if (at < 0) {
    return null;
  }
  const param = command.params[at];
  const rows = [];
  const list = el("div", { className: "each-rows", hidden: true });
  const addRow = (id, after = null) => {
    const name = nameOf(table, id);
    const made = paramField(table, { ...param, label: `${param.label} for ${name}` });
    const row = { id, made };
    const more = el("button", { type: "button", className: "small", ariaLabel: `Another for ${name}` }, "Another");
    const gone = el("button", { type: "button", className: "small", ariaLabel: `Take away this one for ${name}` }, "Take away");
    const node = el("div", { className: "each-row" }, made.control, more, gone);
    gone.hidden = !after;
    more.onclick = () => addRow(id, row);
    gone.onclick = () => {
      rows.splice(rows.indexOf(row), 1);
      node.remove();
    };
    row.node = node;
    if (after) {
      rows.splice(rows.indexOf(after) + 1, 0, row);
      after.node.after(node);
    } else {
      rows.push(row);
      list.append(node);
    }
  };
  on.forEach((id) => addRow(id));
  const box = el("input", { type: "checkbox" });
  const shared = made[at];
  box.onchange = () => {
    list.hidden = !box.checked;
    shared.control.hidden = box.checked;
  };
  return {
    param: param.name,
    shared,
    on: () => box.checked,
    rows: () => rows.map((r) => r.made),
    control: el("div", {}, el("label", { className: "map-option" }, box, ` A different ${param.label.toLowerCase()} for each`), list),
    async runEach(run) {
      const done = [];
      const told = { kind: "accepted", left_out: [], skipped: [], said: [] };
      for (const r of rows) {
        const ran = await run([r.id], { [param.name]: r.made.read() });
        if (ran.kind === "rejected" || ran.kind === "halted") {
          return done.length ? { ...ran, reason: `${ran.reason} Already done: ${done.join(", ")}.` } : ran;
        }
        done.push(nameOf(table, r.id));
        told.left_out.push(...(ran.left_out ?? []));
        told.skipped.push(...(ran.skipped ?? []));
        told.said.push(...(ran.said ?? []));
      }
      return told;
    },
  };
}

/** The GM picks a command, gives its values once, and runs it on everything
 *  selected, as one tick; or, from Chosen, runs `command` on `on` alone.
 *  `then`, once it has run, e.g. the dialog it was chosen from again;
 *  `afterwards`, once it has run and the world is read again; `secret`, the
 *  dialog's Secret ticked to begin with; `title`, the dialog's own title in
 *  place of the command's label and those it is for. */
export function commandsFor(table, { command: only = null, on: given = null, then = null, afterwards = null, secret: secretly = false, title: titled = null } = {}) {
  const all = given ?? [...session.selected];
  // Those it runs on: all of them, but those the GM leaves out where it is
  // run on several, as everyone but one of the party gets experience
  let on = all.slice();
  const commands = only ? [only] : table.commands;
  // The command, from a drop-down of a few, or a picker found by name where
  // there are many, as a fifth edition game's fifty (see Pickers in docs/page/module.md)
  let current = commands[0].command;
  const select_ = select(commands.map((c) => [c.command, c.label]), current);
  const found = !only && commands.length > LONG_CHOICE
    ? Picker.picker({
        label: "Command",
        compact: true,
        placeholder: "Find a command, e.g. give",
        chosen: [current],
        items: commands.map((c) => ({ id: c.command, label: c.label })),
        onPick: (item) => {
          current = item.id;
          ask();
        },
      })
    : null;
  select_.onchange = () => {
    current = select_.value;
    ask();
  };
  const labelled = () => commands.find((c) => c.command === current)?.label ?? current;
  const fields = el("div", {});
  const forLine = el("p", { className: "list-label" });
  const said = el("p", { className: "said error", role: "alert" });
  let reads = [];
  let made = [];
  // Who it runs on, beside the values: for several, a box for each to leave
  // one out, so the line above the values and the run follow; for a command
  // for one (`one`), a radio for each to choose the one, none until chosen
  const leaving = el("div", { hidden: true });
  const whom = (command) => {
    leaving.replaceChildren();
    leaving.hidden = all.length < 2;
    leaving.className = command.one ? "pick-one" : "leave-out";
    leaving.setAttribute("role", command.one ? "radiogroup" : "group");
    leaving.setAttribute("aria-label", command.one ? "Run on one" : "Leave out");
    if (all.length < 2) {
      on = all.slice();
      return;
    }
    leaving.append(el("span", { className: "list-label" }, command.one ? "Run on one:" : "Leave out:"));
    if (command.one) {
      on = [];
      all.forEach((id) => {
        const radio = el("input", { type: "radio", name: "run-on-one", ariaLabel: `Run on ${nameOf(table, id)}` });
        radio.onchange = () => {
          on = [id];
          refresh();
        };
        leaving.append(el("label", { className: "pick" }, radio, nameOf(table, id)));
      });
      return;
    }
    on = all.slice();
    all.forEach((id) => {
      const box = el("input", { type: "checkbox", ariaLabel: `Leave out ${nameOf(table, id)}` });
      box.onchange = () => {
        const left = new Set([...leaving.querySelectorAll("input")].filter((b) => b.checked).map((b) => b.dataset.id));
        on = all.filter((x) => !left.has(String(x)));
        refresh();
      };
      box.dataset.id = String(id);
      leaving.append(el("label", { className: "pick" }, box, nameOf(table, id)));
    });
  };
  // "A different one for each", where a choice of definitions is asked of
  // several: its rows, each a character and what they are given, in place of
  // the one choice (see The GM at the table in docs/page/gm-screen.md)
  let eachFor = null;
  // What a parameter which reads `self` offers each of those it runs on, said
  // where they differ, as the dialog offers only what holds for all of them
  const eachSaid = (params) =>
    params
      .filter((p) => p.reads_self && p.each?.length > 1 && p.each.some((e) => JSON.stringify(e.options) !== JSON.stringify(p.options)))
      .map((p) =>
        el(
          "div",
          { className: "hint each-own" },
          `${p.label}: only what is open to every one of them is offered.`,
          el(
            "ul",
            {},
            ...p.each.map((e) => el("li", {}, `${nameOf(table, e.entity)}: ${(e.options ?? []).map((v, i) => optionLabel(table, p, v, i)).join(", ") || "none"}`)),
          ),
        ),
      );
  let asking = 0;
  const build = (command, params) => {
    made = params.map((p) => paramField(table, p));
    reads = command.params.map((p, i) => [p.name, made[i].read]);
    eachFor = on.length > 1 ? differentForEach(table, command, made, on) : null;
    said.remove();
    // From Chosen it is for that one alone, so says nothing of whom it is
    // for (replaceChildren would write a null as "null"); for several, that
    // each is given what is asked, not a share of it, unless the game says it
    // is shared (see `share` in Commands in docs/dsl/commands.md)
    const sharing = command.params.some((p) => p.share);
    forLine.textContent = command.one
      ? `For: ${on.length ? nameOf(table, on[0]) : "none chosen yet"}.`
      : `For each of: ${on.map((id) => nameOf(table, id)).join(", ")}.${command.params.length ? (sharing ? " What is below is shared between them, not given to each." : " Each is given what is below, not a share of it.") : ""}`;
    fields.replaceChildren(
      ...(only && all.length < 2 ? [] : [forLine]),
      ...made.map((m) => m.control),
      ...eachSaid(params),
      ...(eachFor ? [eachFor.control] : []),
    );
  };
  // The values for those it runs on, again as they change
  const refresh = () => {
    const command = commands.find((c) => c.command === current);
    const mine = ++asking;
    // A parameter whose options read `self` is worked out for those it runs on
    // by the server, so it waits for them (see Commands in docs/dsl/commands.md)
    if (!command.params.some((p) => p.reads_self)) {
      build(command, command.params);
      return;
    }
    build(command, command.params.map((p) => (p.reads_self ? { ...p, waits: true } : p)));
    // A command for one waits for the GM to choose it
    if (on.length === 0) {
      return;
    }
    request(`/commands?on=${on.join(",")}`)
      .then((got) => {
        const fresh = got.commands.find((c) => c.command === command.command);
        if (mine === asking && fresh) {
          build(command, fresh.params);
        }
      })
      .catch(() => {});
  };
  // Another command: who it runs on is asked afresh, then its values
  const ask = () => {
    whom(commands.find((c) => c.command === current));
    refresh();
  };
  ask();
  // What the game says of the command, what it does and takes, and a line
  // for each it runs on (see `help` and `note` in Commands in docs/dsl/commands.md)
  const about = only?.help ? el("div", { className: "command-about" }, el("p", { className: "hint" }, only.help)) : null;
  if (about) {
    request(`/commands?on=${on.join(",")}`).catch(() => ({ commands: [] })).then((got) => {
      const notes = (got.commands.find((c) => c.command === only.command)?.notes ?? []).filter((n) => n.text !== "");
      if (notes.length) {
        about.append(el("ul", { className: "command-notes" }, ...notes.map((n) => el("li", {}, `${nameOf(table, n.entity)}: ${n.text}`))));
      }
    });
  }
  const secret = el("input", { type: "checkbox" });
  secret.checked = secretly;
  show(
    titled ?? (only ? `${only.label}: ${all.map((id) => nameOf(table, id)).join(", ")}` : "Run a command"),
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          if (commands.find((c) => c.command === current)?.one && on.length !== 1) {
            said.textContent = "Choose the one it is for.";
            fields.append(said);
            return;
          }
          if (on.length === 0) {
            said.textContent = "Leave out fewer: no one is left for it to run on.";
            fields.append(said);
            return;
          }
          if (wanting(eachFor?.on() ? [...made.filter((m) => m !== eachFor.shared), ...eachFor.rows()] : made, said, fields)) {
            return;
          }
          const values = Object.fromEntries(
            reads.filter(([name]) => !(eachFor?.on() && name === eachFor.param)).map(([name, read]) => [name, read()]).filter(([, v]) => v !== undefined),
          );
          const label = labelled();
          let went = false;
          act(async () => {
            const run = (who, extra = {}) =>
              sent(request("/commands", {
                method: "POST",
                body: { command: current, on: who, values: { ...values, ...extra }, secret: secret.checked },
              }));
            // Each its own run, one after another, so each is a give of its
            // own on the Timeline, and a refusal stops the rest
            const ran = eachFor?.on() ? await eachFor.runEach(run) : await run(on);
            if (stays(ran, said, fields)) {
              return ran;
            }
            dialog.close();
            went = true;
            then?.();
            // Those it was not for, and why a requirement skipped any, e.g.
            // "Give gold: Brannoc has 3 gp.", as nothing else would say so
            const told = [
              ...(ran.left_out.length ? [`left out ${ran.left_out.map((id) => nameOf(table, id)).join(", ")}, which it is not for.`] : []),
              ...ran.skipped.map((s) => s.reason),
            ];
            if (ran.kind === "accepted" && (told.length || ran.said?.length)) {
              // What it did, of each it was run on, then what was left out
              info(`${label}: ${[...(ran.said ?? []), ...told].join(" ")}`);
            }
            return ran;
          }).then(() => went && afterwards?.());
        },
      },
      only ? null : found ? el("div", { className: "field" }, "Command", found.node) : field("Command", select_),
      about,
      leaving,
      fields,
      secretBox(secret),
      el("button", { type: "submit", className: "main" }, only ? only.label : "Run"),
    ),
  );
  // A command chosen already has its first value asked for at once, so what
  // is typed goes into it, as Choose a command's search is
  if (only) {
    const first = made[0];
    if (first?.focus) {
      first.focus();
    } else {
      first?.control.querySelector("input, select, textarea")?.focus();
    }
  } else if (found) {
    // Run a command opens on the choice of command
    found.focus();
  } else {
    focusFirst();
  }
}
