// A game's rules in the editor: its types, actions and the like, each shown as
// fields to change.
import { elementsOf } from "./designtext.js";
import { backToFront, fail, put, tell } from "./editor.js";
import { showForm } from "./editorform.js";
import { drawKinds } from "./editorkinds.js";
import { hclString, unquoted } from "./hcltext.js";
import { Picker } from "./picker.js";
import { openProse } from "./prosewindow.js";
import { Dom, h } from "./vdom.js";

// The game's own rules, changed by patches of a Content Layer: any block
// at the top of its files, its values, the blocks inside it, and what may
// be added inside it, by its shape (see Content Layers in docs/dsl/content-layers.md)

/** The kinds of the game's blocks a layer's forms change, as the page
 * names them. */
const RULE_KINDS = [
  ["entity_type", "Kinds of thing"],
  ["definition", "Definitions"],
  ["action", "Actions"],
  ["status", "Statuses"],
  ["rule", "Rules"],
  ["roll_modifier", "Roll modifiers"],
  ["reaction", "Reactions"],
  ["command", "Commands"],
  ["procedure", "Procedures"],
  ["function", "Functions"],
  ["choice_process", "Making a character"],
];

/** The language's shapes, fetched once, for what may go inside a block. */
const shapesOf = async (v) => {
  v.shapes ??= v.api(`/designs/${v.ctx.id()}/blocks`).then((got) => got.shapes).catch(() => []);
  return v.shapes;
};

/** A patch written in the layer's `patches.charmrpg`, named from `stem`, the
 * first name free. */
const writePatch = (v, stem, target, body) => {
  const { ctx } = v;
  const file = "patches.charmrpg";
  let text = ctx.files()[file] ?? "# The house rules' patches of the game's own things\n";
  const base = stem.replace(/[^a-z0-9_]/gi, "_");
  let name = base;
  for (let n = 2; new RegExp(`^patch "${name}"`, "m").test(text); n++) {
    name = `${base}_${n}`;
  }
  text = `${text.replace(/\n*$/, "\n")}\npatch "${name}" {\n  target = ${target}\n\n${body}}\n`;
  ctx.setFile(file, text);
  tell(v, `Patch ${name} written in ${file}.`);
  return name;
};

/** The game's rules: a kind of block, and its blocks to choose from. */
export const chooseRules = async (v, kind = v.rulesKind ?? "entity_type") => {
  const { listPane, el, api, ctx, named } = v;
  v.kind = null;
  v.statuses = false;
  v.rulesKind = kind;
  drawKinds(v);
  const which = el("select", {}, ...RULE_KINDS.map(([id, label]) => el("option", { value: id }, label)));
  which.value = kind;
  which.onchange = () => chooseRules(v, which.value);
  named(which, "Which of the game's rules");
  const list = el("div", {});
  put(listPane, backToFront(v), el("label", {}, "The game's", which), list);
  try {
    const blocks = (await api(`/designs/${ctx.id()}/game/${kind}`)).blocks;
    const label = RULE_KINDS.find(([id]) => id === kind)?.[1] ?? kind;
    list.replaceChildren(Picker.picker({
      label,
      searchLabel: "Find by name",
      className: "ed-entry-picker",
      searchFrom: 0,
      verb: "Show",
      items: blocks.map((b) => ({ id: b.name, label: b.name })),
      chosen: v.rule ? [v.rule] : [],
      onPick: (item) => showRule(v, kind, item.id),
    }).node);
  } catch (e) {
    fail(v, e);
  }
};

/** One block's elements, read by the workshop's module. */
const gameElements = (v, text) => elementsOf(v.ctx, "game.charmrpg", text);

/** The names of the game's own blocks of a kind, for a picker, asked once
 * a design is shown. */
const namesOf = (v, kind) => {
  v.gameNames ??= new Map();
  if (!v.gameNames.has(kind)) {
    v.gameNames.set(
      kind,
      v.api(`/designs/${v.ctx.id()}/game/${kind}`).then((got) => got.blocks.map((b) => b.name)).catch(() => []),
    );
  }
  return v.gameNames.get(kind);
};

/** What a value's picker is, by its shape's field, where what is written
 * fits it, else by what is written: `was`, and `wasText` where that is
 * text in quotes. Anything else is an expression, as written. */
const pickerKind = (field, was, wasText) => {
  const isNumber = /^-?\d+(\.\d+)?$/.test(was);
  const isBool = was === "true" || was === "false";
  const isText = wasText != null;
  if (!field) {
    return isBool ? "bool" : isNumber ? "number" : isText ? "text" : "expression";
  }
  const { value, options } = field;
  const empty = was === "";
  if (options?.length && (empty || options.includes(value === "name" ? was : wasText))) {
    return value === "name" ? "names" : "choice";
  }
  const isName = /^[A-Za-z_][A-Za-z0-9_]*$/.test(was);
  const fits = {
    condition: ["bool", isBool],
    number: ["number", isNumber],
    text: ["text", isText],
    prose: ["prose", isText],
    definition: ["definition", isName],
    entity_type: ["entity_type", isName],
  };
  const [kind, written] = fits[value] ?? ["expression", true];
  return empty || written ? kind : "expression";
};

/**
 * A picker for one value, by what it is: by its shape's field where it
 * has one, else by what is written. A value written as more than a plain
 * value, e.g. `self.STR + 1`, is shown as written, to change as written.
 * Gives the label, and the value as the language writes it, and whether
 * it changed.
 */
const valuePicker = (v, key, written, field, labelled = key) => {
  const { el, named } = v;
  const was = (written ?? "").trim();
  const wasText = unquoted(was.trim());
  const kind = pickerKind(field, was, wasText);
  let control;
  let read;
  let offered = null;
  switch (kind) {
    case "bool":
      control = el("select", {}, el("option", { value: "" }, "—"), el("option", { value: "true" }, "yes"), el("option", { value: "false" }, "no"));
      control.value = was;
      read = () => control.value;
      break;
    case "number":
      control = el("input", { value: was, inputMode: "decimal", autocomplete: "off" });
      read = () => control.value.trim();
      break;
    case "text":
      control = el("input", { value: wasText ?? "", autocomplete: "off" });
      read = () => (control.value === "" && was === "" ? "" : hclString(control.value));
      break;
    case "prose":
      control = el("textarea", { rows: 3 }, wasText ?? "");
      read = () => (control.value === "" && was === "" ? "" : hclString(control.value));
      break;
    case "choice":
    case "names":
      control = el("select", {}, el("option", { value: "" }, "—"), ...field.options.map((o) => el("option", { value: o }, o)));
      control.value = kind === "names" ? was : wasText ?? "";
      read = () => (control.value === "" ? "" : kind === "names" ? control.value : hclString(control.value));
      break;
    case "definition":
    case "entity_type": {
      // A name of the game's own, offered as it is typed
      v.lists = (v.lists ?? 0) + 1;
      const list = el("datalist", { id: `ed-names-${v.lists}` });
      namesOf(v, kind).then((names) => list.replaceChildren(...names.map((n) => el("option", { value: n }))));
      control = el("input", { value: was, autocomplete: "off", spellcheck: false });
      control.setAttribute("list", list.id);
      read = () => control.value.trim();
      offered = list;
      break;
    }
    default:
      control = el("input", { value: was, autocomplete: "off", spellcheck: false });
      read = () => control.value.trim();
  }
  named(control, labelled);
  control.dataset.key = key;
  const help = field?.help ? el("small", { className: "hint" }, ` ${field.help}`) : null;
  const asWritten = kind === "expression" && was !== "" ? el("small", { className: "hint" }, " as the language writes it") : null;
  // Long text opens in the window the blocks open it in
  const opener =
    kind === "prose"
      ? named(
          el(
            "button",
            {
              type: "button",
              className: "blk-prose-open",
              onclick: (event) => {
                event.preventDefault();
                openProse({
                  what: labelled,
                  help: field?.help,
                  text: control.value,
                  done: (written) => {
                    control.value = written;
                    control.dispatchEvent(new Event("input", { bubbles: true }));
                  },
                });
              },
            },
            "⤢",
          ),
          `Open ${labelled} in a window`,
        )
      : null;
  const node = el("label", { className: "ed-field" }, el("span", {}, key), opener ? el("span", { className: "ed-prose" }, control, opener) : control, offered, asWritten, help);
  // Unchanged, read as it was: a number, a name or a string as written
  const changed = () => {
    const now = read();
    if (kind === "text" || kind === "prose" || kind === "choice") {
      return now !== "" && unquoted(now) !== (wasText ?? null);
    }
    return now !== was;
  };
  return { node, read, changed };
};

/** The shape a block inside another takes: an effect's by its kind, else
 * what its parent's shape says. */
const shapeInside = (shapes, parent, b) => {
  if (b.ident === "effect") {
    return shapes.find((s) => s.ident === "effect" && s.kind === b.labels[0]);
  }
  const child = parent?.children?.find((c) => c.ident === b.ident);
  return child?.shape ? shapes.find((s) => s.id === child.shape) : undefined;
};

/** The lines of `lines` with `edits` made, each `{at, end, put}` by its
 * lines from 1, `end` below `at` to put before `at`, from the last. */
const edited_ = (lines, edits) => {
  const out = [...lines];
  for (const e of [...edits].sort((a, b) => b.at - a.at)) {
    out.splice(e.at - 1, Math.max(0, e.end - e.at + 1), ...e.put);
  }
  return out;
};

/** What adding a block puts inside `b`, whose lines are in `lines`: before
 * its last line, or, for a block on one line, the line split round it. */
const addInside = (lines, b, text) => {
  const indent = lines[b.line - 1].match(/^\s*/)[0];
  const added = text.split("\n").map((l) => `${indent}  ${l}`);
  if (b.end_line > b.line) {
    return { at: b.end_line, end: b.end_line - 1, put: added };
  }
  const line = lines[b.line - 1];
  const open = line.indexOf("{");
  const close = line.lastIndexOf("}");
  const within = line.slice(open + 1, close).trim();
  return {
    at: b.line,
    end: b.line,
    put: [`${line.slice(0, open + 1)}`, ...(within ? [`${indent}  ${within}`] : []), ...added, `${indent}}`],
  };
};

/** A new block's text, from its kind, its labels, and what its fields
 * were given. */
const blockText = (ident, labels, values) =>
  [`${[ident, ...labels].map((x, i) => (i === 0 ? x : JSON.stringify(x))).join(" ")} {`, ...values.map(([k, val]) => `  ${k} = ${val}`), "}"].join("\n");

/**
 * A form to add a block of a kind its shape takes inside another: its
 * kind, then its labels and fields, each with its picker. `done` is given
 * the block's text.
 */
const addForm = (v, shapes, shape, done, word = "Add it", into = "it") => {
  const { el, named, button } = v;
  const children = (shape?.children ?? []).filter((c) => c.shape && c.ident !== "effect");
  if (children.length === 0) {
    return null;
  }
  const kind = el("select", {}, el("option", { value: "" }, "Choose a kind of block…"), ...children.map((c) => el("option", { value: c.ident, title: c.help }, c.ident)));
  named(kind, `Add inside ${into}`);
  const form = el("div", { className: "ed-add-inside" });
  kind.onchange = () => {
    const child = children.find((c) => c.ident === kind.value);
    const childShape = child && shapes.find((s) => s.id === child.shape);
    if (!childShape) {
      put(form);
      return;
    }
    const labels = (childShape.labels ?? []).map((l) => {
      const input = named(el("input", { autocomplete: "off", required: true }), `Its ${l}`);
      return { l, input, node: el("label", { className: "ed-field" }, el("span", {}, `Its ${l}`), input) };
    });
    const pickers = childShape.fields.map((f) => [f, valuePicker(v, f.key, "", f)]);
    const add = () => {
      const given = labels.map((x) => x.input.value.trim());
      if (given.some((g) => !g)) {
        tell(v, `Give it its ${childShape.labels.join(" and ")} first.`);
        return;
      }
      const values = pickers.map(([f, p]) => [f.key, p.read()]).filter(([, val]) => val !== "");
      const missing = pickers.filter(([f, p]) => f.need === "required" && p.read() === "").map(([f]) => f.key);
      if (missing.length) {
        tell(v, `It needs ${missing.join(", ")}.`);
        return;
      }
      done(blockText(child.ident, given, values), child.ident, given);
    };
    put(form, ...labels.map((x) => x.node), ...pickers.map(([, p]) => p.node), named(button(word, add), `Add the ${child.ident}`));
  };
  return el("fieldset", {}, el("legend", {}, "Add inside it"), kind, form);
};

/**
 * A block inside one of the game's, to change: its values, the blocks
 * inside it, each removed or changed in turn, to any depth, and blocks
 * added inside it. Gives the node, and its changes as line edits of the
 * whole block's `lines`.
 */
const innerPanel = (v, shapes, shape, b, lines) => {
  const { el, named, button } = v;
  const values = b.body.filter((x) => x.kind === "attribute").map((a) => {
    const picker = valuePicker(v, a.key, a.value, shape?.fields?.find((f) => f.key === a.key), `${a.key} of ${b.ident} ${b.labels.join(" ")}`.trim());
    return { a, picker };
  });
  const inner = b.body.filter((x) => x.kind === "block").map((c) => {
    const cShape = shapeInside(shapes, shape, c);
    const name = `${c.ident} ${c.labels.join(" ")}`.trim();
    const gone = named(el("input", { type: "checkbox" }), `Remove ${name}`);
    const panel = innerPanel(v, shapes, cShape, c, lines);
    panel.node.hidden = true;
    return {
      node: el(
        "li",
        {},
        el("code", {}, `${c.ident} ${c.labels.map((l) => JSON.stringify(l)).join(" ")}`),
        " ",
        named(button("Change…", () => {
          panel.node.hidden = !panel.node.hidden;
        }), `Change ${name}`),
        " ",
        el("label", {}, gone, " remove it"),
        panel.node,
      ),
      edits: () => (gone.checked ? [{ at: c.line, end: c.end_line, put: [] }] : panel.edits()),
    };
  });
  const added = [];
  const addedList = el("ul", { className: "ed-added" });
  const adding = addForm(v, shapes, shape, (text, ident, labels) => {
    added.push(text);
    addedList.append(el("li", {}, `To add: ${ident} ${labels.join(" ")}`));
  }, "Add it here", `${b.ident} ${b.labels.join(" ")}`.trim());
  const node = el(
    "div",
    { className: "ed-inner" },
    ...values.map((x) => x.picker.node),
    inner.length ? el("ul", { className: "ed-inside" }, ...inner.map((x) => x.node)) : null,
    adding,
    addedList,
  );
  const edits = () => [
    ...values
      .filter((x) => x.picker.changed())
      .map(({ a, picker }) => ({
        at: a.line,
        end: a.end_line,
        put: [`${lines[a.line - 1].match(/^\s*/)[0]}${a.key} = ${picker.read()}`],
      })),
    ...inner.flatMap((x) => x.edits()),
    ...added.map((text) => addInside(lines, b, text)),
  ];
  return { node, edits };
};

/** One of the game's blocks: its values to change, the blocks inside it,
 * to any depth, and what may be added inside it, each with its picker. */
export const showRule = async (v, kind, name) => {
  const { api, ctx, el, button, named } = v;
  v.rule = name;
  let written;
  try {
    written = await api(`/designs/${ctx.id()}/game/${kind}/${encodeURIComponent(name)}`);
  } catch (e) {
    fail(v, e);
    return;
  }
  const top = gameElements(v, written.text).find((x) => x.kind === "block");
  if (!top) {
    showForm(v, () => h("pre", { className: "graph-source" }, written.text));
    return;
  }
  const lines = written.text.split("\n");
  const target = `${kind}.${name}`;
  const shapes = await shapesOf(v);
  const shape = shapes.find((s) => s.top && s.ident === kind);
  // Its values, each with its picker
  const values = top.body
    .filter((x) => x.kind === "attribute")
    .map((a) => ({ a, picker: valuePicker(v, a.key, a.value, shape?.fields?.find((f) => f.key === a.key)) }));
  const change = () => {
    const changed = values.filter((x) => x.picker.changed());
    if (changed.length === 0) {
      tell(v, "Nothing is changed: change a value first.");
      return;
    }
    writePatch(v, `change_${name}`, target, `  set {\n${changed.map((x) => `    ${x.a.key} = ${x.picker.read()}`).join("\n")}\n  }\n`);
  };
  // The blocks inside it: each removed, or changed to any depth and put
  // in its place whole
  const pathOf = (b) => (b.labels.length ? `${b.ident}.${b.labels.at(-1)}` : b.ident);
  const labelsOf = (b) => [b.ident, ...b.labels].map((l) => JSON.stringify(l)).join(" ");
  const innerRows = top.body
    .filter((x) => x.kind === "block")
    .map((b) => {
      const panel = innerPanel(v, shapes, shapeInside(shapes, shape, b), b, lines);
      const open = el("div", { className: "ed-inner-open", hidden: true }, panel.node);
      const replace = () => {
        const edits = panel.edits();
        if (edits.length === 0) {
          tell(v, "Nothing is changed: change something inside it first.");
          return;
        }
        const grown = edits.reduce((n, e) => n + e.put.length - Math.max(0, e.end - e.at + 1), 0);
        const text = edited_(lines, edits).slice(b.line - 1, b.end_line + grown);
        const body = text.length > 1 ? text.slice(1, -1).map((l) => `  ${l}`).join("\n") : "";
        writePatch(v, `change_${b.ident}_${b.labels.at(-1) ?? ""}_of_${name}`, target, `  replace_block ${labelsOf(b)} {\n${body}\n  }\n`);
      };
      open.append(named(button("Put it in its place", replace), `Replace ${pathOf(b)}`));
      return el(
        "li",
        {},
        el("code", {}, `${b.ident} ${b.labels.map((l) => JSON.stringify(l)).join(" ")}`),
        " ",
        named(button("Change…", () => {
          open.hidden = !open.hidden;
        }), `Change ${pathOf(b)}`),
        " ",
        named(button("Remove", () => writePatch(v, `remove_${b.ident}_${b.labels.at(-1) ?? ""}_from_${name}`, target, `  remove_block = [${JSON.stringify(pathOf(b))}]\n`)), `Remove ${pathOf(b)}`),
        open,
      );
    });
  const adding = addForm(v, shapes, shape, (text, ident, given) => {
    const [head, ...rest] = text.split("\n");
    const labels = [ident, ...given].map((x) => JSON.stringify(x)).join(" ");
    const inner = rest.slice(0, -1).map((l) => `  ${l}`).join("\n");
    writePatch(v, `add_${ident}_${given.at(-1) ?? ""}_to_${name}`, target, `  add_block ${labels} {\n${inner}\n  }\n`);
    return head;
  }, "Add it", name);
  // Built once, as the layer's forms are, and given to the form pane whole
  const form = el(
    "div",
    {},
    el("h2", {}, `${kind.replace(/_/g, " ")} ${name}`),
    el("p", { className: "hint" }, `The game's own, in ${written.file}:${written.line}. Each change is a patch of the house rules, in patches.charmrpg. A value written as more than a plain value is changed as the language writes it.`),
    values.length ? el("fieldset", {}, el("legend", {}, "Its values"), ...values.map((x) => x.picker.node), named(button("Change", change, "main"), `Change ${name}`)) : null,
    innerRows.length ? el("fieldset", {}, el("legend", {}, "Inside it"), el("ul", { className: "ed-inside" }, ...innerRows)) : null,
    adding,
    el("details", {}, el("summary", {}, "As written"), el("pre", { className: "graph-source" }, written.text)),
  );
  showForm(v, () => h(Dom, { node: form }));
};
