// The editor's form for one entry: a field for each value, and what is wrong with
// it.
import { ask } from "./app.js";
import { asked, blocksPart, edited, fail, find, foldedSection, gamesPart, helpers, isDefault, makeIn, rowPart, said, saidValue, setFile, showPreview, tell, waysTo } from "./editor.js";
import { drawKinds } from "./editorkinds.js";
import { showRule } from "./editorrules.js";
import { Grants } from "./grants.js";
import { cellAt, hclString, hclText, nodeWords, unquoted } from "./hcltext.js";
import { openProse } from "./prosewindow.js";
import { Component, Dom, Fragment, h, hbutton, hnamed, keyed, keysOf, render } from "./vdom.js";

/** Whether the design is a Content Layer of house rules: one of its files
 * has a `layer` block (see Content Layers in docs/dsl/content-layers.md). */
export const isLayer = (v) =>
  Object.entries(v.ctx.files()).some(([path, text]) => path.endsWith(".charmrpg") && /^layer "/m.test(text));

/** A value of a field, as HCL, as a patch's `set` writes it. */
const hclValue = (f, text) => {
  const many = f.type.startsWith("set(") || f.type.startsWith("list(");
  if (many) {
    const items = text.split(";").map((s) => s.trim()).filter(Boolean);
    return `[${items.map((s) => (f.refers_to?.length ? s : hclString(s))).join(", ")}]`;
  }
  if (text.trim() === "") {
    return "null";
  }
  return f.type === "string" || f.values?.length || f.name === "name" || f.name === "description" ? hclString(text) : text.trim();
};

/** A patch of the game's own, in the layer's `patches.charmrpg`: the fields
 * changed, or the whole entry removed (see Content Layers in docs/dsl/content-layers.md). */
const patchTheGames = (v, entry, written, changed) => {
  const { ctx } = v;
  const target = v.kind.table ? `table.${v.kind.table}[${hclString(entry.key)}]` : `definition.${entry.key}`;
  const file = "patches.charmrpg";
  let text = ctx.files()[file] ?? "# The house rules' patches of the game's own things\n";
  const stem = `${changed ? "change" : "remove"}_${entry.key}`.replace(/[^a-z0-9_]/gi, "_");
  let name = stem;
  for (let n = 2; new RegExp(`^patch "${name}"`, "m").test(text); n++) {
    name = `${stem}_${n}`;
  }
  const body = changed
    ? `  set {\n${changed.map(([f, value]) => `    ${f.name} = ${hclValue(f, value)}`).join("\n")}\n  }\n`
    : "  remove = true\n";
  text = `${text.replace(/\n*$/, "\n")}\npatch "${name}" {\n  target = ${target}\n\n${body}}\n`;
  ctx.setFile(file, text);
  tell(v, changed ? `Patch ${name} written in ${file}.` : `${entry.name ?? entry.key} is removed by patch ${name}, in ${file}.`);
};

/** The game system's name, as it is called where a GM chooses it, for
 * "Part of a fifth edition game"; read once. */
const systemName = async (v) => {
  if (v.systemLabel === undefined) {
    try {
      const id = v.ctx.system?.();
      const found = (await v.api("/content")).systems?.find((g) => g.id === id);
      v.systemLabel = found?.name ?? found?.id ?? "the game";
    } catch {
      return "the game";
    }
  }
  return v.systemLabel;
};

/** The game's own values of a table's entry, to read: each section's
 * values as a list of label and value, those it has alone, flags as Yes
 * and No, a folded section folded. Nothing in a box, as nothing can be
 * changed there: Copy makes one to change. */
const readValues = (v, values) =>
  h(
    Fragment,
    { key: "fields" },
    ...v.kind.sections.map((section) => {
      const given = section.fields
        .map((name) => [v.kind.fields.find((x) => x.name === name), values.get(name) ?? ""])
        .filter(([f, text]) => f && !f.key && text.trim() !== "");
      if (given.length === 0) {
        return null;
      }
      const list = h(
        "dl",
        { className: "ed-read" },
        ...given.flatMap(([f, text]) => [h("dt", { key: `${f.name}-t` }, f.label ?? f.name), h("dd", { key: `${f.name}-d` }, saidValue(f, text))]),
      );
      return section.folded
        ? h("details", { key: section.label, className: "ed-read-folded" }, h("summary", null, section.label, h("span", { className: "hint" }, ` (${given.length} filled in)`)), list)
        : h("section", { key: section.label, className: "ed-read-section" }, h("h3", null, section.label), list);
    }),
  );

/** The game's own, as it is written, read only, to copy; in a layer, to
 * change or remove by a patch. */
export const showTheGames = async (v, entry) => {
  const { api, ctx, formPane, preview } = v;
  try {
    const written = await api(`/designs/${ctx.id()}/kinds/${encodeURIComponent(v.kind.id)}/entries/${encodeURIComponent(entry.key)}`);
    const values = new Map(written.fields ?? []);
    const layer = isLayer(v);
    const system = await systemName(v);
    // In a layer, one written as a block is changed as any of the game's
    // rules is, value by value and the blocks inside it
    if (layer && !v.kind.table) {
      return showRule(v, "definition", entry.key);
    }
    // In a layer, a table's entry is changed field by field
    const changing = layer && v.kind.table && written.fields?.length;
    const change = () => {
      const changed = [...formPane.querySelectorAll("[data-field]")]
        .filter((input) => input.value !== (values.get(input.dataset.field) ?? ""))
        .map((input) => [v.kind.fields.find((f) => f.name === input.dataset.field), input.value])
        .filter(([f]) => f && !f.key);
      if (changed.length === 0) {
        tell(v, "Nothing is changed: change a value first.");
        return;
      }
      patchTheGames(v, entry, written, changed);
    };
    const buttons = layer
      ? [
          changing ? hnamed(hbutton("Change", change, "main"), `Change ${entry.name ?? entry.key}`) : null,
          hnamed(hbutton("Remove", () => patchTheGames(v, entry, written, null)), `Remove ${entry.name ?? entry.key}`),
        ]
      : [hnamed(hbutton("Copy", () => asked(v, entry), "main"), `Copy ${entry.name ?? entry.key}`)];
    // Where the game gives a card or sheet for it, it opens on that, where
    // the GM is looking, its values folded away; a layer changes values,
    // so has them out, and one with neither shows them, the preview aside
    const carded = !layer && Boolean(v.kind.sheet);
    preview.classList.toggle("in-place", carded);
    // Closed for each one chosen, whatever was opened on the last
    let valuesOpen = false;
    const openValues = (open = true) => {
      valuesOpen = open;
      redrawForm(v);
    };
    // In a design, Blocks or Form, to read; a layer's changes are the
    // form's, each a patch
    const shownName = entry.name ?? entry.key;
    const describe = () => {
      const asBlocks = !layer && v.shownAs === "blocks";
      const ways = layer ? null : waysTo(v, null, shownName, () => showForm(v, describe), `definition:${entry.key}`, carded ? () => openValues() : null);
      return describeGames(asBlocks, ways);
    };
    // Keyed by the entry, so what is typed in one is not carried to the
    // next: its fields are not controlled, as the page never changes them
    const describeGames = (asBlocks, ways) =>
      h(
        Fragment,
        { key: `game:${entry.key}` },
        carded ? null : h(Dom, { key: "preview", node: preview }),
        ...(carded ? openedOnCard(asBlocks, ways) : withValues(asBlocks, ways)),
        // What the game's own gives, to read and learn from
        v.kind.gives && (!carded || drawn) ? keyed(Grants.given(v, helpers(), entry.key), "given") : null,
      );
    const partOf = () =>
      h(
        "p",
        { key: "said", className: "hint ed-part-of" },
        layer
          ? `Part of ${system}. ${changing ? "Change its values and press Change, or Remove it: each is a patch of the house rules." : "Remove it with a patch of the house rules."}`
          : `Part of ${system}. Copy it to make one of your own from it, and change any value of the copy.`,
      );
    // Where it is written, for a designer, not a GM at first sight
    const whereWritten = () =>
      h("details", { key: "where", className: "ed-designers" }, h("summary", null, "For designers"), h("p", { className: "hint" }, `Written in ${written.file}, line ${written.line}.`));
    // With no card, or in a layer: the values out, the preview aside
    const withValues = (asBlocks, ways) => [
      h(Dom, { key: "preview", node: preview }),
      h("h2", { key: "name" }, shownName),
      keyed(ways, "ways"),
      partOf(),
      whereWritten(),
      h("div", { key: "buttons", className: "buttons" }, ...buttons),
      keyed(copyHere(v), "copy"),
      valuesPart(asBlocks),
    ];
    // On its card, in as few lines as will do, so the card starts high:
    // all that acts on it beside its name, and its values, when asked
    // for, above the card, where they were asked for
    const openedOnCard = (asBlocks, ways) => [
      h(
        "div",
        { key: "head", className: "ed-own-head" },
        h("h2", null, shownName),
        ...buttons,
        ways,
        h("button", { type: "button", className: valuesOpen ? "chosen" : "", "aria-expanded": String(valuesOpen), onclick: () => openValues(!valuesOpen) }, "Its values"),
      ),
      keyed(copyHere(v), "copy"),
      h("div", { key: "about", className: "ed-own-about" }, partOf(), whereWritten()),
      valuesOpen ? h("div", { key: "values", className: "ed-values" }, valuesPart(asBlocks)) : null,
      h(Dom, { key: "preview", node: preview }),
    ];
    // The values as they are read, or changed
    const valuesPart = (asBlocks) =>
      asBlocks
        ? gamesPart(v, entry, written, values)
        : written.fields?.length && !changing
        ? readValues(v, values)
        : written.fields?.length
        ? h(
            Fragment,
            { key: "fields" },
            ...v.kind.sections.map((section) => {
              const fields = section.fields.map((name) => {
                const f = v.kind.fields.find((x) => x.name === name);
                // As the design's own are drawn: the label beside its box
                return h(
                  "div",
                  { key: name, className: "ed-field" },
                  h("label", null, h("span", null, f?.label ?? name), h("input", { defaultValue: values.get(name) ?? "", readOnly: !changing, "data-field": name })),
                );
              });
              return section.folded
                ? foldedSection(section.label, section, section.fields.some((name) => (values.get(name) ?? "") !== ""), fields, !changing)
                : h("fieldset", { key: section.label, disabled: !changing }, h("legend", null, section.label), ...fields);
            }),
          )
        : h("pre", { key: "text", className: "graph-source" }, written.text);
    let drawn = false;
    showForm(v, describe);
    const shown = await showPreview(v, entry.key);
    if (carded && v.describeForm === describe) {
      drawn = true;
      redrawForm(v);
      // With no card after all, its values are what there is to see
      if (shown === false) {
        openValues();
      }
    }
  } catch (e) {
    fail(v, e);
  }
};

/** Where the naming form is asked for a copy of what the form shows,
 * beside its buttons: the form's own, or, when it is the list's, none. */
const copyHere = (v) => {
  v.slotShown = true;
  return h("div", { className: "ed-copy-here" }, v.namingHere ? h(Dom, { node: v.naming }) : null);
};

/** The form pane drawn: `describe` makes what it shows, and is kept, to
 * draw again as the naming form moves in or out. The pane is a Preact
 * root, so it keeps the field someone is in, what they typed and how far
 * it is scrolled. */
export const showForm = (v, describe) => {
  v.onFront = false;
  v.describeForm = describe;
  redrawForm(v);
};

export const redrawForm = (v) => {
  v.slotShown = false;
  if (v.describeForm) {
    render(v.describeForm(), v.formPane);
  }
};

/** A line said in the form pane, alone. */
export const sayForm = (v, text, role) => {
  v.namingHere = false;
  v.onFront = false;
  showForm(v, () => h("p", { className: "hint", role }, text));
};

/** The form drawn again. A field taken away with the focus in it, as
 * another kind is chosen, blurs, keeping its value and asking for the
 * form again, inside the drawing: that one waits for this to finish, so
 * neither is lost. */
export const drawForm = (v) => {
  if (v.drawing) {
    v.drawAgain = true;
    return;
  }
  v.drawing = true;
  try {
    showForm(v, () => formOf(v));
  } finally {
    v.drawing = false;
  }
  if (v.drawAgain) {
    v.drawAgain = false;
    drawForm(v);
  }
};

/** The form of the design's own, by the kind's sections. */
const formOf = (v) => {
  const { preview, ctx } = v;
  const where = find(v, v.chosen);
  if (!where) {
    return h("p", { className: "hint" }, `${v.chosen} is not in the design's files as they are now.`);
  }
  const problems = mistakes(v, where);
  const sections =
    v.kind.table || v.kind.sections[0]?.label === "Basics"
      ? v.kind.sections
      : [{ label: "Basics", fields: ["name", "description"] }, ...v.kind.sections];
  const fieldOf = (name) =>
    v.kind.fields.find((x) => x.name === name) ?? { name, label: name === "name" ? "Name" : name === "description" ? "Description" : name, type: "string", values: [] };
  const sectionKeys = keysOf(sections.map((section) => section.label));
  const loose = problems.get(null) ?? [];
  const shownName = valueOf(where, "name");
  // Blocks or Form, a row of a table as a block of its own
  const ways = waysTo(v, where, shownName || v.chosen, () => drawForm(v), `definition:${v.chosen}`);
  const head = [
    h(Dom, { key: "preview", node: preview }),
    h("h2", { key: "name" }, shownName || v.chosen),
    keyed(ways, "ways"),
    h(
      "p",
      { key: "where", className: "hint" },
      `In ${where.path}. `,
      hbutton("Go to text", () => ctx.goTo(where.path, v.kind.table ? where.grid.rows[where.row].line : where.block.line)),
      " ",
      hnamed(hbutton("Copy", () => asked(v, { key: v.chosen, name: shownName || null })), `Copy ${shownName || v.chosen}`),
      " ",
      hbutton("Remove", () => remove(v, where)),
    ),
    keyed(copyHere(v), "copy"),
    loose.length ? h("ul", { key: "loose", className: "ws-problems" }, ...loose.map((p, i) => h("li", { key: i, className: "error" }, p))) : null,
  ];
  const gives = v.kind.gives ? keyed(Grants.section(v, helpers(), v.chosen, shownName || v.chosen), "gives") : null;
  if (v.shownAs === "blocks") {
    return h(Fragment, null, ...head, where.grid ? rowPart(v, where, () => drawForm(v)) : blocksPart(v, where, () => drawForm(v)), gives);
  }
  return h(
    Fragment,
    null,
    ...head,
    // Each section by its label and each field by its name, so what is
    // in a field stays with it as the form is drawn again
    h(
      Fragment,
      null,
      ...sections.map((section, i) => {
        const fields = section.fields.map((name) => h(Field, { key: name, v, where, f: fieldOf(name), problems: problems.get(name) }));
        return section.folded
          ? foldedSection(sectionKeys[i], section, section.fields.some((name) => problems.has(name) || !isDefault(fieldOf(name), valueOf(where, name))), fields, false)
          : h("fieldset", { key: sectionKeys[i] }, h("legend", null, section.label), ...fields);
      }),
    ),
    gives,
  );
};

export const choicesOf = (v, types) => {
  const { choices, api, ctx } = v;
  const type = [types].flat().join(" ");
  if (!choices.has(type)) {
    // A kind within a kind holds some of its parent's, offered there
    const of = v.kinds.filter((k) => !k.kind.parent && [types].flat().includes(k.kind.entity_type));
    choices.set(
      type,
      Promise.all(
        of.map((k) => api(`/designs/${ctx.id()}/kinds/${encodeURIComponent(k.kind.id)}`).then((a) => a.entries).catch(() => [])),
      ).then((lists) => lists.flat().sort((a, b) => said(a).localeCompare(said(b)))),
    );
  }
  return choices.get(type);
};

/** Whether a field holds several, a `set(...)` or `list(...)`. */
const holdsMany = (f) => f.type.startsWith("set(") || f.type.startsWith("list(");

/** Whether a field is a set or list of any text, which a row writes
 * between `;`: chips, one typed and added on Enter, as one of fixed
 * values is, with nothing to choose from. */
const freeText = (f) => /^(set|list)\(string\)$/.test(f.type) && !f.values?.length && !f.refers_to?.length;

/** What a field is one of: an enum's values. A set or list of text with
 * `values` holds several of them, so it is no choice of one. */
export const oneOf = (f) => (holdsMany(f) ? [] : (f.values ?? []));

/** The nearest of `values` to `typed`, if one is near: by the check's
 * rule, a few letters wrong, case apart. */
const nearest = (typed, values) => {
  const a = typed.toLowerCase();
  const distance = (b) => {
    let row = Array.from({ length: b.length + 1 }, (_, j) => j);
    for (let i = 1; i <= a.length; i++) {
      const next = [i];
      for (let j = 1; j <= b.length; j++) {
        next[j] = Math.min(row[j] + 1, next[j - 1] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
      }
      row = next;
    }
    return row[b.length];
  };
  const limit = a.length <= 3 ? 1 : Math.max(2, Math.floor(a.length / 3));
  let best = null;
  for (const value of values) {
    const d = distance(value.toLowerCase());
    if (d <= limit && (best === null || d < best.d)) {
      best = { d, value };
    }
  }
  return best?.value ?? null;
};

/** Why `item` is not among a field's `values`, as the check says it. */
const notAmong = (f, item) => {
  const near = nearest(item, f.values);
  return `"${item}" is not one of the values of ${f.label}${near ? `; did you mean "${near}"?` : "."}`;
};

/** The keys a list of definitions names: a row's between `;`, or a
 * block's `[definition.a, definition.b]`. */
const itemsOf = (where, current) => where.grid
    ? current.split(";").map((k) => k.trim()).filter(Boolean)
    : [...current.replace(/^\[|\]$/g, "").matchAll(/(?:definition\.)?([A-Za-z_][A-Za-z0-9_]*)/g)].map((m) => m[1]);

/** Keys written back as the row or block writes a list. */
const writtenItems = (where, keys) => where.grid ? keys.join(";") : keys.length ? `[${keys.map((k) => `definition.${k}`).join(", ")}]` : "";

/** The check's errors in this row or block: by field, or by null for
 * those which are no field's. */
const mistakes = (v, where) => {
  const { ctx } = v;
  const out = new Map();
  const add = (field, text) => out.set(field, [...(out.get(field) ?? []), text]);
  for (const p of v.lastCheck?.errors ?? []) {
    if (p.file !== where.path || !p.line) {
      continue;
    }
    const text = p.help ? `${p.message}. ${p.help}` : p.message;
    if (where.grid) {
      const row = where.grid.rows[where.row];
      if (p.line !== row.line) {
        continue;
      }
      const line = ctx.files()[where.path].split("\n")[p.line - 1] ?? "";
      add(where.grid.columns[cellAt(line, p.column ?? 1)] ?? null, text);
    } else {
      const b = where.block;
      if (p.line < b.line || p.line > b.end_line) {
        continue;
      }
      const a = b.body.find((x) => x.kind === "attribute" && x.line === p.line);
      add(a ? a.key : null, text);
    }
  }
  return out;
};

/** A field's value in the row or block, as text, or "" if it has none. */
const valueOf = (where, name) => {
  if (where.grid) {
    const at = where.grid.columns.indexOf(name);
    return at >= 0 ? (where.grid.rows[where.row].cells[at] ?? "") : "";
  }
  const a = where.block.body.find((x) => x.kind === "attribute" && x.key === name);
  return a ? (unquoted(a.value) ?? a.value) : "";
};

/** A number a field's `max` or `min` says, as written: a number, or
 * another field of this one, `self.HP_MAX`, or its default. */
const limitOf = (v, where, written) => {
  if (written === undefined || written == null) {
    return null;
  }
  const other = /^self\.([A-Za-z_][A-Za-z0-9_]*)$/.exec(written);
  const text = other ? valueOf(where, other[1]) || v.kind.fields.find((x) => x.name === other[1])?.default : written;
  const limit = Number(text);
  if (text === undefined || text === "" || !Number.isFinite(limit)) {
    return null;
  }
  const label = other ? (v.kind.fields.find((x) => x.name === other[1])?.label ?? other[1]) : null;
  return { limit, said: label ? `${label} (${limit})` : String(limit) };
};

/** One field: its label, its value, its help, and its mistakes. It keeps
 * what is typed in it until the file says something else, and whether
 * its Why is open, as the form is drawn again around it. */
class Field extends Component {
  state = { why: false, offered: [], adding: "", newKind: null, newName: "" };

  // What is typed and not yet kept, and the value of the file it was
  // typed over: a different one clears it
  typed = null;
  seen = null;

  componentWillUnmount() {
    this.gone = true;
  }

  /** The definitions this field may name, asked once until the design is
   * kept again. */
  ask({ v, f }) {
    const asked = choicesOf(v, f.refers_to);
    if (asked !== this.asked) {
      this.asked = asked;
      asked.then((offered) => {
        if (!this.gone && this.asked === asked) {
          this.setState({ offered });
        }
      });
    }
  }

  /** What is in the field, if it differs from the file, kept. */
  keep = (text, disabled) => {
    const { v, where, f } = this.props;
    if (!disabled && text !== valueOf(where, f.name)) {
      setField(v, f, text);
    }
  };

  /** A list of definitions as chips, each named and removed by its ×, and
   * an input offering the rest, added on Enter. */
  chips({ v, where, f }, current, list, disabled) {
    const { offered, adding } = this.state;
    const keys = itemsOf(where, current);
    const name = (k) => {
      const c = offered.find((x) => x.key === k);
      return c ? said(c) : k;
    };
    const set = (next) => setField(v, f, writtenItems(where, next));
    const add = async (event) => {
      if (event.key !== "Enter") {
        return;
      }
      event.preventDefault();
      const typed = event.currentTarget.value.trim();
      if (!typed) {
        return;
      }
      const offeredNow = await choicesOf(v, f.refers_to);
      const found = offeredNow.find((c) => c.key === typed) ?? offeredNow.find((c) => (c.name ?? "").toLowerCase() === typed.toLowerCase() || said(c).toLowerCase() === typed.toLowerCase());
      if (!found) {
        fail(v, new Error(`${f.label}: there is no ${f.refers_to.join(" or ").replace(/_/g, " ")} \`${typed}\`.`));
        return;
      }
      tell(v, "");
      this.setState({ adding: "" });
      set([...keys, found.key]);
    };
    const chipKeys = keysOf(keys);
    // The kinds of what it names which a row can be made of from here,
    // when each of its columns has a default and nothing else goes with
    // it in other tables (as a spell is cast by rows of its own): e.g. a
    // monster's attacks, so they need not be made apart, then found
    const makeable = v.kinds.filter(
      (k) =>
        !k.kind.parent &&
        k.kind.table &&
        k.kind.parts.every((part) => part.table === k.kind.table) &&
        f.refers_to?.includes(k.kind.entity_type) &&
        k.kind.fields.every((x) => x.key || x.own_key || x.name === "name" || x.name === "description" || x.default !== undefined),
    );
    const make = async (entry) => {
      const name = this.state.newName.trim();
      if (!name) {
        return;
      }
      try {
        const key = await makeIn(v, entry, name);
        this.setState({ newKind: null, newName: "" });
        const now = find(v, v.chosen);
        setField(v, f, writtenItems(now, [...itemsOf(now, valueOf(now, f.name)), key]));
        tell(v, `Made ${name} and added it. Give it its to hit, reach and damage under ${entry.kind.label}.`);
      } catch (e) {
        fail(v, e);
      }
    };
    const makers = makeable.map((entry) => {
      const label = entry.kind.label.toLowerCase();
      return this.state.newKind === entry.kind.id
        ? h(
            "span",
            { key: `new:${entry.kind.id}`, className: "ed-new" },
            h("input", {
              autocomplete: "off",
              placeholder: `Its name, e.g. My ${label}`,
              "aria-label": `Name of the new ${label}`,
              value: this.state.newName,
              oninput: (event) => this.setState({ newName: event.target.value }),
              onkeydown: (event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  make(entry);
                }
              },
            }),
            hbutton("Make it", () => make(entry), "main"),
            hbutton("Cancel", () => this.setState({ newKind: null, newName: "" })),
          )
        : hnamed(hbutton(`New ${label}…`, () => this.setState({ newKind: entry.kind.id, newName: "" })), `New ${label} for ${f.label}`);
    });
    return h(
      "span",
      { className: "ed-chips" },
      ...keys.map((k, i) =>
        h(
          "span",
          { key: chipKeys[i], className: "ed-chip" },
          name(k),
          hnamed(hbutton("×", () => set(keys.filter((_, j) => j !== i)), "small"), `Take ${name(k)} out of ${f.label}`),
        ),
      ),
      h("input", {
        autocomplete: "off",
        spellcheck: false,
        placeholder: "Add one: its name or key",
        list: list.props.id,
        "aria-label": `Add to ${f.label}`,
        disabled,
        value: adding,
        oninput: (event) => this.setState({ adding: event.target.value }),
        onkeydown: add,
      }),
      ...makers,
    );
  }

  /** A set or list of text with fixed `values` as chips, each removed by
   * its ×, and an input offering the values left, one added on Enter.
   * One which is not among them, already in the row, is a chip marked
   * wrong, with the check's message if it has said, and can be removed. */
  valueChips({ v, where, f }, current, disabled, problems) {
    const { adding } = this.state;
    const items = itemsOf(where, current);
    const set = (next) => setField(v, f, writtenItems(where, next));
    const free = freeText(f);
    const left = (f.values ?? []).filter((x) => !items.includes(x));
    const id = `ed-values-${f.name}`;
    const add = (event) => {
      if (event.key !== "Enter") {
        return;
      }
      event.preventDefault();
      const typed = event.currentTarget.value.trim();
      if (!typed) {
        return;
      }
      // Exactly one of them, as the check holds it; case apart is the same one
      const found = free ? typed : (f.values.find((x) => x === typed) ?? f.values.find((x) => x.toLowerCase() === typed.toLowerCase()));
      if (free && typed.includes(";")) {
        fail(v, new Error(`${f.label}: add one at a time, as a ; would make it two.`));
        return;
      }
      if (!found) {
        fail(v, new Error(`${f.label}: ${notAmong(f, typed)}`));
        return;
      }
      tell(v, "");
      this.setState({ adding: "" });
      if (!items.includes(found)) {
        set([...items, found]);
      }
    };
    const chipKeys = keysOf(items);
    return h(
      "span",
      { className: "ed-chips" },
      ...items.map((k, i) => {
        const wrong = !free && !f.values.includes(k);
        // The check's own words, once it has said them
        const said = (problems ?? []).find((p) => p.includes(`\`${k}\``));
        return h(
          "span",
          { key: chipKeys[i], className: `ed-chip ${wrong ? "wrong" : ""}`, title: wrong ? (said ?? notAmong(f, k)) : undefined },
          k,
          wrong ? h("span", { className: "ed-chip-why" }, " — not one of its values") : null,
          hnamed(hbutton("×", () => set(items.filter((_, j) => j !== i)), "small"), `Take ${k} out of ${f.label}`),
        );
      }),
      h("input", {
        autocomplete: "off",
        spellcheck: false,
        placeholder: "Add one",
        list: free ? undefined : id,
        "aria-label": `Add to ${f.label}`,
        disabled,
        value: adding,
        oninput: (event) => this.setState({ adding: event.target.value }),
        onkeydown: add,
      }),
      free ? null : h("datalist", { id }, ...left.map((x) => h("option", { key: x, value: x }))),
    );
  }

  /** The control for a field, by its kind: a choice of its values, a box
   * for text, or a line. */
  control({ f }, current, disabled, list) {
    const shown = this.typed ?? current;
    const common = {
      "data-field": f.name,
      disabled,
      oninput: (event) => {
        this.typed = event.target.value;
      },
      // Kept when it changes, and on leaving it, as a form drawn again
      // under the cursor can lose a change
      onchange: (event) => this.keep(event.target.value, disabled),
      onblur: (event) => this.keep(event.target.value, disabled),
    };
    if (oneOf(f).length || f.type === "bool") {
      // A flag offers its two values once, in words, the default marked as
      // the default and kept as "" (not written), never also as a third choice
      const flag = !oneOf(f).length;
      const values = flag ? ["true", "false"] : oneOf(f);
      const said = (x) => (flag ? (x === "true" ? "Yes" : "No") : x);
      const byDefault = values.includes(f.default) ? f.default : null;
      const shownNow = byDefault != null && shown === byDefault ? "" : shown;
      return h(
        "select",
        { ...common, value: shownNow },
        h("option", { value: "" }, byDefault != null ? `${said(byDefault)} (the default)` : f.default ? `(${f.default})` : "—"),
        ...values.filter((x) => x !== byDefault).map((x) => h("option", { key: x, value: x }, said(x))),
        current && !values.includes(current) ? h("option", { value: current }, current) : null,
      );
    }
    if (f.name === "description" || f.template) {
      // Long text, so it opens in the window the blocks open it in; text
      // worked out is written as the language writes it there
      const area = h("textarea", { ...common, rows: 2, value: shown, spellcheck: !f.template });
      return h(
        "span",
        { className: "ed-prose" },
        area,
        hnamed(
          h(
            "button",
            {
              type: "button",
              className: "blk-prose-open",
              disabled,
              onclick: (event) => {
                event.preventDefault();
                openProse({
                  what: f.label,
                  help: f.help,
                  raw: f.template,
                  text: shown,
                  done: (written) => {
                    this.typed = written;
                    this.keep(written, disabled);
                    this.setState({});
                  },
                });
              },
            },
            "⤢",
          ),
          `Open ${f.label} in a window`,
        ),
      );
    }
    return h("input", {
      ...common,
      value: shown,
      autocomplete: "off",
      spellcheck: false,
      inputMode: f.type === "number" ? "decimal" : undefined,
      // A hint says it is one: what an empty field means, not a value in it
      placeholder: f.default ? `${f.default} if left empty` : undefined,
      list: list?.props.id,
    });
  }

  render({ v, where, f, problems }, { why }) {
    // Several of fixed values, in a row: chosen from them, as chips
    const valued = holdsMany(f) && (Boolean(f.values?.length) || freeText(f)) && Boolean(where.grid);
    const present = !where.grid || where.grid.columns.includes(f.name);
    const current = valueOf(where, f.name);
    if (current !== this.seen) {
      this.seen = current;
      this.typed = null;
    }
    const disabled = !present || Boolean(f.key && !where.grid);
    // How the game uses it: what reads it, and what changes it in play
    // Said as sentences: each block in words, and where it is written
    const listed = (ids) => {
      const said = ids.map((id) => (f.uses_at?.[id] ? `${nodeWords(id)} (${f.uses_at[id]})` : nodeWords(id)));
      return said.length > 1 ? `${said.slice(0, -1).join(", ")} and ${said[said.length - 1]}` : said[0];
    };
    const capital = (text) => text.charAt(0).toUpperCase() + text.slice(1);
    const uses = [
      f.read_by?.length ? `${capital(listed(f.read_by))} ${f.read_by.length > 1 ? "read" : "reads"} it.` : null,
      f.changed_by?.length ? `${capital(listed(f.changed_by))} ${f.changed_by.length > 1 ? "change" : "changes"} it in play.` : null,
    ].filter(Boolean);
    const hints = [
      f.help,
      holdsMany(f) && !f.refers_to?.length && !valued ? "Several, each after a semicolon, e.g. a; b." : null,
      valued ? (freeText(f) ? "Type one and press Enter." : "Pick from the list, or type one and press Enter.") : null,
      !present ? `Not a column of ${where.path}: add it there to give it.` : null,
    ].filter(Boolean);
    // Beyond the attribute's limits, which play would hold it to
    const number = Number(current);
    const max = current !== "" && Number.isFinite(number) ? limitOf(v, where, f.max) : null;
    const min = current !== "" && Number.isFinite(number) ? limitOf(v, where, f.min) : null;
    const beyond =
      max && number > max.limit
        ? `More than its most, ${max.said}: play holds it to that.`
        : min && number < min.limit
          ? `Less than its least, ${min.said}: play holds it to that.`
          : null;
    // A definition is chosen from those of the types it may name, the
    // game's and the design's
    const naming = f.refers_to?.length && !f.values?.length && f.type !== "bool" && f.name !== "description" && !f.template;
    let list = null;
    if (naming) {
      this.ask(this.props);
      list = h(
        "datalist",
        { id: `ed-choices-${f.name}` },
        ...this.state.offered.map((c) => h("option", { key: c.key, value: c.key }, c.name ? `${said(c)}${c.own ? " (yours)" : ""}` : c.key)),
      );
    }
    // A list of them is chips, each removed by its ×, and one added by
    // its key or name
    const many = list && holdsMany(f);
    return h(
      "div",
      { className: `ed-field ${problems ? "wrong" : ""}` },
      // Several controls are no one label's: their own names say them
      many
        ? h("div", { className: "ed-many" }, h("span", null, f.label), this.chips(this.props, current, list, disabled))
        : valued
          ? h("div", { className: "ed-many" }, h("span", null, f.label), this.valueChips(this.props, current, disabled, problems))
          : h("label", null, h("span", null, f.label), this.control(this.props, current, disabled, list)),
      // Beside the field, at the end of its row, not a line of its own
      f.key
        ? null
        : hnamed(
            h("button", { type: "button", className: "ed-why-button", "aria-expanded": String(why), onclick: () => this.setState({ why: !why }) }, "?"),
            `Why ${f.label}?`,
          ),
      list,
      // A plain sentence first, then what reads it, for a designer, folded
      why &&
      h(
        "div",
        { className: "ed-why" },
        h("p", { className: "hint" }, f.help ?? "The game says nothing more of it."),
        h(
          "details",
          { className: "ed-designers" },
          h("summary", null, "For designers"),
          h("p", { className: "hint" }, uses.length ? uses.join(" ") : "Nothing in the game reads it by name: it may be shown, or read by its column."),
        ),
        // The graph, at the attribute this field sets, with what reads and
        // changes it around it
        f.node && (f.read_by?.length || f.changed_by?.length) && v.ctx.showGraph
          ? hnamed(hbutton("Show it in the graph", () => v.ctx.showGraph(f.node), "small"), `Show ${f.label} in the graph`)
          : null,
      ),
      hints.length ? h("p", { className: "hint" }, hints.join(" ")) : null,
      beyond ? h("p", { className: "said warning" }, beyond) : null,
      ...(problems ?? []).map((p, i) => h("p", { key: i, className: "said error" }, p)),
    );
  }
}

/** A field set, in the row's cell or the block's attribute. */
const setField = (v, f, value) => {
  const where = find(v, v.chosen);
  if (!where) {
    return;
  }
  try {
    if (where.grid) {
      const column = where.grid.columns.indexOf(f.name);
      setFile(v, where.path, edited(v, where.path, { edit: "set_cell", row: where.row, column, value }));
      if (f.key) {
        const old = v.chosen;
        v.chosen = value;
        v.entries = v.entries.map((e) => (e.key === old ? { ...e, key: value } : e));
      }
    } else {
      const at = where.block.body.findIndex((x) => x.kind === "attribute" && x.key === f.name);
      // Text as the language writes it, a heredoc kept one
      const literal =
        f.type === "string" || oneOf(f).length || f.name === "name" || f.name === "description" ? hclText(value, where.block.body[at]?.value) : value;
      let edit;
      if (value === "" && at >= 0) {
        edit = { edit: "remove", at: [where.at, at] };
      } else if (value === "") {
        return;
      } else if (at >= 0) {
        edit = { edit: "set_value", at: [where.at, at], value: literal };
      } else {
        edit = { edit: "add_attribute", at: [where.at], key: f.name, value: literal };
      }
      setFile(v, where.path, edited(v, where.path, edit));
    }
    tell(v, "");
    drawForm(v);
  } catch (e) {
    fail(v, e);
  }
};

const remove = async (v, where) => {
  if (await ask(`It goes from ${where.path}.`, "Take it out", "Cancel", { title: `Take ${v.chosen} out?`, danger: true })) {
    takeOut(v, where);
  }
};

/** The one shown taken out of its file, asked already. */
export const takeOut = (v, where) => {
  try {
    const edit = where.grid ? { edit: "remove_row", row: where.row } : { edit: "remove", at: [where.at] };
    setFile(v, where.path, edited(v, where.path, edit));
    v.entries = v.entries.filter((e) => e.key !== v.chosen);
    v.chosen = null;
    drawKinds(v);
    sayForm(v, "Removed.");
  } catch (e) {
    fail(v, e);
  }
};
