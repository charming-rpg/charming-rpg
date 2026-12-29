// The editor, in the workshop: each kind the game system lets a scenario
// add, the game's own and the design's, and a form for each of the
// design's own, laid out by its kind's sections (see The editor and Forms
// derived from the game system in MVP44.md). A form is the structure of
// one row or block: it changes the design's files, as the Structure view
// does, through the workshop's module, so it follows the text, and the
// text it. It knows no game: every kind, field and word is the game
// system's. Text only ever goes in as text.
import { EDITOR_KINDS } from "./app.js";
import { Blocks } from "./blocks.js";
import { editedText, elementsOf, structureOf } from "./designtext.js";
import { choicesOf, drawForm, isLayer, oneOf, redrawForm, sayForm, showForm, showTheGames, takeOut } from "./editorform.js";
import { byLabel, chooseKind, drawKinds, loadKinds, openNode } from "./editorkinds.js";
import { Grants } from "./grants.js";
import { GraphView } from "./graph.js";
import { beside, csvCell, hclString, hclText, keyFrom, unquoted } from "./hcltext.js";
import { Problems } from "./problems.js";
import { Sheet } from "./sheet.js";
import { Dom, Fragment, h, hbutton, hnamed, render } from "./vdom.js";

/** Text in HCL's quotes, read as it is. */
/** An entry by its name, and whose it is where the game says, so the
 * dozens called "Bite" are told apart: "Bite (Allosaurus)". */
export const said = (e) => {
  const name = e.name ?? e.key;
  return e.of ? `${name} (${e.of})` : name;
};

/** Whether a value is what the field has when empty, as a copied row's
 * zeros and falses are, which open no fold. */
export const isDefault = (f, value) => value === "" || value === (f.default ?? "") || (f.type === "number" && Number(value) === Number(f.default ?? 0)) || (f.type === "bool" && value === (f.default ?? "false"));

/** A section the game folds (its fields all say `folded`), for what a few
 * need: closed, with how many it holds, unless one of its fields has a
 * value or a mistake, which opens it. `fields` are its drawn fields. */
export const foldedSection = (key, section, open, fields, disabled) =>
  h(
    "fieldset",
    { key, className: "ed-folded", disabled },
    h(
      "details",
      { open },
      h("summary", null, section.label, h("span", { className: "hint" }, ` (${section.fields.length} fields, ${open ? "some filled in" : "folded"})`)),
      ...fields,
    ),
  );

/** A node's children replaced, leaving out what is missing, which
 * `replaceChildren` would write as "null". */
export const put = (node, ...children) => node.replaceChildren(...children.filter((c) => c != null && c !== undefined));

export const fail = (v, e) => {
  const { said } = v;
  said.className = "said error";
  said.textContent = e.message ?? String(e);
};

export const tell = (v, text) => {
  const { said } = v;
  said.className = "said";
  said.textContent = text;
};

/** The last check's errors on the Editor, in the words Check says them
 * in: what and where, and that a design with no characters yet is not a
 * mistake in the one just made. Hidden where the check found none. */
const drawChecked = (v) => {
  const { ctx, checked } = v;
  const check = v.lastCheck;
  if (!check || check.ok) {
    render(null, checked);
    checked.hidden = true;
    return;
  }
  const errors = check.errors ?? [];
  const names = Problems.namesIn(ctx.files());
  const party = ctx.noParty?.();
  render(
    h(
      Fragment,
      null,
      h(
        "p",
        { className: "said error" },
        party
          ? "Checked: 1 error, and it is not in what you made here. The design has no characters yet, so it cannot be played. "
          : `Checked: ${errors.length || 1} error${errors.length === 1 ? "" : "s"}${errors.length > 3 ? ", the first 3 below" : ", below"}. `,
        party ? hbutton("Make a character in the Party tab", () => ctx.showTab?.("party"), "small") : null,
      ),
      party
        ? null
        : h("ul", { className: "ws-problems" }, ...errors.slice(0, 3).map((p, i) => h("li", { key: i, className: "error" }, ...Problems.say(p, { files: ctx.files(), goTo: (file, line) => ctx.goTo(file, line), show: ctx.show ?? null, guided: ctx.guided, names })))),
    ),
    checked,
  );
  checked.hidden = false;
};

/** The preview's Card and Whole sheet buttons, the one shown pressed. */
const previewSwitch = (v, key) =>
  h(
    "div",
    { className: "ed-preview-switch", role: "group", "aria-label": "Show" },
    h(
      "button",
      {
        type: "button",
        className: "small",
        "aria-pressed": String(!v.whole),
        onclick: () => {
          v.whole = false;
          showPreview(v, key);
        },
      },
      "Card",
    ),
    h(
      "button",
      {
        type: "button",
        className: "small",
        "aria-pressed": String(v.whole),
        onclick: () => {
          v.whole = true;
          showPreview(v, key);
        },
      },
      "Whole sheet",
    ),
  );

/** The preview drawn: it is a Preact root of its own, embedded in the
 * form, so it keeps what it shows while the form is drawn again. Answers
 * whether there was a card or sheet to show: nothing when another has
 * been asked for since. */
const paintPreview = (v, ...parts) => render(h(Fragment, null, ...parts), v.preview);

export const showPreview = async (v, key) => {
  const { ctx, api, preview } = v;
  const asked = ++v.previewAsked;
  const base = `/designs/${ctx.id()}/kinds/${encodeURIComponent(v.kind.id)}/entries/${encodeURIComponent(key)}`;
  const ask = (cell) => api(`${base}/explain/${encodeURIComponent(cell.attribute ?? cell.path)}`);
  try {
    if (v.whole) {
      const model = await api(`${base}/sheet`);
      if (asked !== v.previewAsked) {
        return;
      }
      paintPreview(
        v,
        h("h3", null, "Preview"),
        previewSwitch(v, key),
        Sheet.draw(model, {
          page: (name) => api(`${base}/sheet/${encodeURIComponent(name)}`),
          why: ctx.why,
          ask,
          // The form's heading names it already
          titled: false,
        }),
        v.kind.sheet ? null : h("p", { className: "hint" }, `Drawn from its sections, as the game gives no sheet of its own for a ${v.kind.label.toLowerCase()}.`),
      );
      preview.classList.add("whole");
      return true;
    }
    preview.classList.remove("whole");
    const answer = await api(`${base}/card`);
    if (asked !== v.previewAsked) {
      return;
    }
    paintPreview(
      v,
      h("h3", null, "Preview"),
      previewSwitch(v, key),
      Sheet.form(answer.card, { why: ctx.why, ask }),
      answer.made
        ? h(
            "p",
            { className: "hint" },
            `Drawn from its sections, as the game gives no card of its own for a ${v.kind.label.toLowerCase()}.`,
          )
        : null,
    );
    return true;
  } catch (e) {
    if (asked === v.previewAsked) {
      // One just made, or just changed, is not in the game the server
      // has until it is kept, which shows it again
      const message = e.message ?? "";
      const why = /is no longer in this game/.test(message)
        ? "The preview shows once your change is kept, in a moment."
        : /there is no sheet/.test(message)
        ? `No preview: the game has no sheet to show a ${v.kind.label.toLowerCase()} on.`
        : `No preview: ${message}`;
      paintPreview(v, h("h3", null, "Preview"), previewSwitch(v, key), h("p", { className: "hint" }, why));
      return false;
    }
  }
};

const structure = (v, path) => structureOf(v.ctx, path);

export const edited = (v, path, edit, text = v.ctx.files()[path] ?? "") =>
  editedText(v.ctx, path, edit, text, "The editor needs the workshop's module, which this server does not have.");

/** A file set anew, unless it is as it was. */
export const setFile = (v, path, text) => {
  const { ctx } = v;
  if (ctx.files()[path] !== text) {
    ctx.setFile(path, text);
  }
};

/** The toggle which draws the graph around an entry beside its form, and
 * the graph: worked out only when asked for, as the game may have
 * thousands. `again` draws the form anew. */
const graphPart = (v, name, again, node) => {
  const { ctx } = v;
  return [
    node && ctx.dialog
      ? hnamed(
          h(
            "button",
            { type: "button", className: v.graphShown ? "chosen" : "", "aria-pressed": String(Boolean(v.graphShown)), title: "What reads it, what it changes and what gives it, drawn around it", onclick: () => {
              v.graphShown = !v.graphShown;
              again();
            } },
            "Around it",
          ),
          `Show what is around ${name} in the graph`,
        )
      : null,
    node && ctx.dialog && v.graphShown
      ? h(
          "div",
          { key: `graph:${node}`, className: "ed-local-graph" },
          h(GraphView.Local, {
            key: node,
            focus: node,
            api: v.api,
            show: ctx.dialog,
            design: ctx.id(),
            inDesign: ctx.inDesign,
            openBlocks: ctx.openBlocks,
            openEditor: (id) => openNode(v, id),
          }),
        )
      : null,
  ];
};

/**
 * Blocks or Form, the two ways to any one the Editor shows, the
 * design's own or the game's, and, for one written as a block in the
 * design's files, Open in the blocks (see The editor in PAGE.md).
 * `where` is where the design's own is, or null for the game's; `again`
 * draws it anew, as it is now; `chose` is told one of the two is pressed,
 * to open values which are folded away.
 */
export const waysTo = (v, where, name, again, node = null, chose = null) => {
  const { ctx } = v;
  const choice = (way, text, help) =>
    h(
      "button",
      {
        type: "button",
        className: v.shownAs === way ? "chosen" : "",
        "aria-pressed": v.shownAs === way ? "true" : "false",
        title: help,
        onclick: () => {
          v.shownAs = way;
          again();
          chose?.();
        },
      },
      text,
    );
  return h(
    "div",
    { key: "shown", className: "en-shown" },
    h(
      "div",
      { className: "en-shown-choice", role: "group", "aria-label": `Show ${name} as` },
      choice("form", "Form", "By the game's fields, each by its label"),
      choice("blocks", "Blocks", "As a block, each value it has in a socket"),
    ),
    ctx.openBlocks && where?.block ? hnamed(hbutton("Open in the blocks", () => ctx.openBlocks(where.path, where.block.line), "small"), `Open ${name} in the blocks`) : null,
    ...graphPart(v, name, again, node),
  );
};

/** The workshop's blocks, one view for the Editor, which writes and
 * goes to text where `v.blocksAt` says, for what it shows now. */
const blockView = (v) => {
  const { ctx } = v;
  v.blocks ??= Blocks.view({
    api: v.api,
    id: ctx.id,
    edit: (made) => {
      try {
        return v.blocksAt.edit(made);
      } catch (e) {
        fail(v, e);
        return false;
      }
    },
    goTo: (line) => v.blocksAt.goTo(line),
  });
  return v.blocks;
};

/** One of the design's own as its block, drawn alone by the workshop's
 * blocks, each change made to its file as the form's are. */
export const blocksPart = (v, where, again) => {
  const { ctx } = v;
  const view = blockView(v);
  v.blocksAt = {
    edit: (made) => {
      setFile(v, where.path, edited(v, where.path, made));
      again();
      return true;
    },
    goTo: (line) => ctx.goTo(where.path, line),
  };
  if (v.lastCheck) {
    view.checked(v.lastCheck);
  }
  view.show(structure(v, where.path), where.path, ctx.files()[where.path] ?? "", [where.at]);
  return h(Dom, { key: "blocks", node: view.root });
};

/** The shape a row of the kind's table is drawn by as a block: each
 * column but its key a field, by its label, a number's socket for a
 * number and a text's for the rest, with its values to choose from. A
 * column is written in capitals, which a shape's sentence cannot name,
 * so each is a line of its own, and those not written are offered by
 * the block's ⋯. */
const rowShape = (v) => ({
  id: `row:${v.kind.id}`,
  ident: "definition",
  top: true,
  free: false,
  group: "definition",
  help: v.kind.label,
  say: "",
  children: [],
  choices: [],
  fields: v.kind.fields
    .filter((f) => !f.key)
    .map((f) => ({
      key: f.name,
      label: f.label,
      value: f.type === "number" ? "number" : "text",
      need: "optional",
      help: f.help ?? f.label,
      options: oneOf(f).length ? oneOf(f) : f.type === "bool" ? ["true", "false"] : [],
      placeholder: f.default != null && f.default !== "" ? `${f.default} if left empty` : undefined,
      place: { kind: "anywhere" },
    })),
});

/** A value as a GM reads it: a flag as Yes or No, the rest as it is. */
export const saidValue = (f, text) => (f.type === "bool" ? (text.trim() === "true" ? "Yes" : text.trim() === "false" ? "No" : text) : text);

/** A row of the kind's table as a block of the shape above, by its
 * cells, by column, at its line: one value for each cell written, a
 * number as it is and the rest as text. */
const rowStructure = (v, cells, line, key, inWords = false) => ({
  kind: "hcl",
  elements: [
    {
      kind: "block",
      ident: "definition",
      labels: [key],
      shape: `row:${v.kind.id}`,
      line,
      end_line: line,
      body: v.kind.fields
        .filter((f) => !f.key && (cells.get(f.name) ?? "").trim() !== "")
        .map((f) => ({
          kind: "attribute",
          key: f.name,
          line,
          value: f.type === "number" ? cells.get(f.name).trim() : hclString(inWords ? saidValue(f, cells.get(f.name)) : cells.get(f.name)),
        })),
    },
  ],
});

/** The cells of a row, by column. */
const cellsOf = (where) =>
  new Map(where.grid.columns.map((c, i) => [c, where.grid.rows[where.row].cells[i] ?? ""]));

/** A change made in a row's block, made to its cell: a value set,
 * added or emptied, or the row taken out with the block's ×. A row
 * holds values alone, so anything else is refused, saying so. */
const rowEdit = (v, where, body, made, again) => {
  const columnOf = (name) => where.grid.columns.indexOf(name);
  const cell = (value) => unquoted(value) ?? value.trim();
  const one = made.at?.length === 2 ? body[made.at[1]] : null;
  let column;
  let value;
  if (made.edit === "remove" && made.at?.length === 1) {
    // The block's × has asked
    takeOut(v, where);
    return true;
  } else if (made.edit === "set_value" && one) {
    [column, value] = [columnOf(one.key), cell(made.value)];
  } else if (made.edit === "add_attribute" && made.at?.length === 1) {
    [column, value] = [columnOf(made.key), cell(made.value)];
  } else if (made.edit === "remove" && one) {
    [column, value] = [columnOf(one.key), ""];
  } else {
    throw new Error("A row of a table holds its values alone: change the rest in the text.");
  }
  if (column < 0) {
    throw new Error(`${where.path} has no column ${made.key ?? one?.key}: add it in the text first.`);
  }
  setFile(v, where.path, edited(v, where.path, { edit: "set_cell", row: where.row, column, value }));
  again();
  return true;
};

/** One of the design's own which is a row of a table, as a block, each
 * change made to its cell. */
export const rowPart = (v, where, again) => {
  const { ctx } = v;
  const view = blockView(v);
  const drawn = rowStructure(v, cellsOf(where), where.grid.rows[where.row].line, v.chosen);
  v.blocksAt = {
    edit: (made) => rowEdit(v, where, drawn.elements[0].body, made, again),
    goTo: (line) => ctx.goTo(where.path, line),
  };
  if (v.lastCheck) {
    view.checked(v.lastCheck);
  }
  view.show(drawn, where.path, ctx.files()[where.path] ?? "", [0], { shapes: [rowShape(v)] });
  return h(Dom, { key: "blocks", node: view.root });
};

/** The game's own as a block, to read alone: a row of its table by its
 * values, or its block from its text. Copy makes one of the design's
 * own to change. */
export const gamesPart = (v, entry, written, values) => {
  const { ctx } = v;
  const view = blockView(v);
  v.blocksAt = { edit: () => false, goTo: () => {} };
  // Its own place, apart from any file of the design's of the same name
  const path = `game:${written.file}`;
  if (v.kind.table) {
    view.show(rowStructure(v, values, written.line ?? 1, entry.key, true), path, "", [0], { shapes: [rowShape(v)], readOnly: true });
  } else {
    const s = ctx.call("structure", { path: written.file, text: written.text })?.structure;
    const at = (s?.elements ?? []).findIndex((b) => b.kind === "block" && b.ident === "definition" && b.labels[0] === entry.key);
    if (at < 0) {
      return h("pre", { key: "blocks", className: "graph-source" }, written.text);
    }
    view.show(s, path, written.text, [at], { readOnly: true });
  }
  return h(Dom, { key: "blocks", node: view.root });
};

/** What the forms of what a definition gives, and of a status, use of
 * the editor's own (see grants.js). */
export const helpers = () => ({
  waysTo,
  graphPart,
  blocksPart,
  structure,
  edited,
  setFile,
  tell,
  fail,
  put,
  show: showForm,
  say: sayForm,
  hclString,
  hclText,
  unquoted,
  keyFrom,
  drawKinds,
  back: backToFront,
  redraw: (v) => drawForm(v),
});

// The narrowest the kinds are dragged to, in pixels, and the widest, a
// share of the Editor's width, so the list and the form keep room
const KINDS_LEAST = 160;
const KINDS_SHARE = 0.5;

/** The bar at the kinds' side, dragged, or moved by the arrow keys, to
 * make them wider or narrower, kept in this browser; double-clicked, or
 * Home, the kinds take their own width again, their longest line (see
 * The Editor in PAGE.md). */
const splitter = (v, layout, nav) => {
  const { el } = v;
  const bar = el("div", { className: "ed-splitter", role: "separator", tabIndex: 0 });
  bar.setAttribute("aria-orientation", "vertical");
  bar.setAttribute("aria-label", "Width of the kinds");
  bar.title = "Drag to make the kinds wider or narrower; double-click for their own width";
  const most = () => Math.max(KINDS_LEAST, Math.round(layout.clientWidth * KINDS_SHARE));
  const width = () => Math.round(nav.getBoundingClientRect().width);
  const say = () => {
    bar.setAttribute("aria-valuemin", String(KINDS_LEAST));
    bar.setAttribute("aria-valuemax", String(most()));
    bar.setAttribute("aria-valuenow", String(width()));
  };
  const track = (px) => layout.style.setProperty("--ed-kinds-track", `min(${px}px, ${KINDS_SHARE * 100}%)`);
  const set = (px) => {
    if (px == null) {
      layout.style.removeProperty("--ed-kinds-track");
      localStorage.removeItem(EDITOR_KINDS);
    } else {
      const w = Math.min(most(), Math.max(KINDS_LEAST, Math.round(px)));
      track(w);
      localStorage.setItem(EDITOR_KINDS, String(w));
    }
    say();
  };
  bar.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) {
      return;
    }
    e.preventDefault();
    bar.setPointerCapture(e.pointerId);
    const start = e.clientX;
    const from = width();
    bar.classList.add("dragging");
    const move = (m) => set(from + m.clientX - start);
    const done = () => {
      bar.classList.remove("dragging");
      bar.removeEventListener("pointermove", move);
      bar.removeEventListener("pointerup", done);
      bar.removeEventListener("pointercancel", done);
    };
    bar.addEventListener("pointermove", move);
    bar.addEventListener("pointerup", done);
    bar.addEventListener("pointercancel", done);
  });
  bar.addEventListener("dblclick", () => set(null));
  bar.addEventListener("focus", say);
  bar.addEventListener("keydown", (e) => {
    const step = e.shiftKey ? 64 : 16;
    if (e.key === "ArrowLeft") {
      set(width() - step);
    } else if (e.key === "ArrowRight") {
      set(width() + step);
    } else if (e.key === "Home") {
      set(null);
    } else {
      return;
    }
    e.preventDefault();
  });
  const kept = Number(localStorage.getItem(EDITOR_KINDS));
  if (Number.isInteger(kept) && kept >= KINDS_LEAST) {
    track(kept);
  }
  return bar;
};

/** The way back to the first page, above a chosen kind's heading, where
 * the eye is, as What to make at the head of the kinds is easily missed. */
export const backToFront = (v) => {
  const { el, button, named } = v;
  return el("p", { className: "ed-back" }, named(button("← What to make", () => showFront(v), "small"), "Back to What to make"));
};

/** A recipe of the game's asked for from the Editor, in the dialog the
 * guide and the blocks use. Once made, the Editor stays where it was and
 * says what was made, with a way to it: a recipe makes places' things and
 * triggers, which the tree does not hold. */
export const runRecipe = (v, name) =>
  v.ctx.recipe(name, (words, { file, line }) => {
    tell(v, `${words} `);
    v.said.append(v.button("Open it", () => v.ctx.openBlocks(file, line), "small"));
    v.said.scrollIntoView({ block: "nearest" });
  });

// The recipes the first page shows before it is asked for the rest
const FRONT_RECIPES = 8;

/** The game's recipes on the first page, a card beside the kinds', each
 * with its help, the first few of many and the rest when asked for. None
 * for a game with none. */
const recipesCard = (v) => {
  const all = v.recipes;
  if (!all.length) {
    return null;
  }
  // Not folded for one alone, which the button would take the place of
  const whole = v.branches.get("all:front-recipes") || all.length <= FRONT_RECIPES + 1;
  return h(
    "li",
    { className: "ed-front-recipes", key: "recipes" },
    h("h3", {}, "Recipes"),
    h(
      "ul",
      {},
      ...(whole ? all : all.slice(0, FRONT_RECIPES)).map((r) => h("li", { key: r.name }, hbutton(`${r.label}…`, () => runRecipe(v, r.name), "small"), r.help ? h("span", null, r.help) : null)),
    ),
    whole
      ? null
      : hbutton(`All ${all.length} recipes`, () => {
          v.branches.set("all:front-recipes", true);
          drawFront(v);
        }, "small"),
  );
};

/** The Editor's first page, with no kind chosen: what a GM makes most
 * often, each with its sentence and New, Statuses, the game's recipes,
 * and what the design has made so far, the rest a click away on the left. */
export const showFront = (v) => {
  const { listPane } = v;
  v.kind = null;
  v.chosen = null;
  v.statuses = false;
  v.rulesKind = null;
  tell(v, "");
  put(listPane);
  drawKinds(v);
  drawFront(v);
};

export const drawFront = (v) => {
  v.namingHere = false;
  showForm(v, () => frontOf(v));
  v.onFront = true;
};

const frontOf = (v) => {
  const byId = new Map(v.kinds.map((k) => [k.kind.id, k]));
  const inOrder = [...v.groups.flatMap((g) => g.kinds.map((id) => byId.get(id)).filter(Boolean)), ...[...v.kinds].sort(byLabel)];
  const often = [...new Set(inOrder.filter((k) => k.kind.often))];
  // A kind within a kind holds some of its parent's, counted there
  const made = [...new Set(inOrder.filter((k) => k.own && !k.kind.parent))];
  const card = (title, help, ...buttons) => h("li", { className: "ed-front-card", key: title }, h("h3", {}, title), help ? h("p", {}, help) : null, h("div", { className: "buttons" }, ...buttons));
  const open = async (k, making) => {
    await chooseKind(v, k.kind.id);
    if (making && v.kind?.id === k.kind.id) {
      asked(v, null);
    }
  };
  return h(
    "div",
    { className: "ed-front" },
    h("h2", {}, often.length ? "What will you make?" : "Your own things for the game"),
    h(
      "p",
      { className: "hint" },
      often.length
        ? "What a GM makes most often, each from nothing or from a copy of one of the game's own. Everything else the game has is on the left."
        : "Choose a kind on the left, such as a monster or an item, to see the game's own and make your own from them.",
    ),
    often.length || v.recipes.length
      ? h(
          "ul",
          { className: "ed-front-cards" },
          ...often.map((k) =>
            card(
              k.kind.label,
              k.kind.help,
              hbutton(`New ${k.kind.label.toLowerCase()}`, () => open(k, true), "main"),
              hnamed(hbutton(`The game's own (${k.kind.count})`, () => open(k, false)), `The game's own: ${k.kind.label}, ${k.kind.count}`),
            ),
          ),
          often.length ? card("Status", "Something lasting on a creature, such as blessed or poisoned, which a spell, an item or a rule gives.", hbutton("Statuses", () => Grants.chooseStatuses(v, helpers()), "main")) : null,
          recipesCard(v),
        )
      : null,
    made.length
      ? h(
          "section",
          { className: "ed-front-made" },
          h("h3", {}, "Made so far"),
          h("ul", {}, ...made.map((k) => h("li", { key: k.kind.id }, hbutton(`${k.kind.label}: ${k.own}`, () => open(k, false))))),
        )
      : null,
  );
};

/** The design's table which adds rows to the kind's table, and its CSV
 * file, made if it has none. */
const tableFor = (v) => {
  const { ctx } = v;
  const files = ctx.files();
  for (const path of Object.keys(files).filter((p) => p.endsWith(".charmrpg"))) {
    const s = structure(v, path);
    for (const b of s?.elements ?? []) {
      if (b.kind !== "block" || b.ident !== "table") {
        continue;
      }
      const adds = b.body.find((a) => a.kind === "attribute" && a.key === "adds_to")?.value;
      const source = b.body.find((a) => a.kind === "attribute" && a.key === "source")?.value;
      if (adds === `table.${v.kind.table}` && source && unquoted(source)) {
        return beside(path, unquoted(source));
      }
    }
  }
  // A table of the design's own, in added.charmrpg, reading a new file
  const hcl = "added.charmrpg";
  let csv = `${v.kind.table}.csv`;
  for (let n = 2; files[csv] !== undefined; n++) {
    csv = `${v.kind.table}_${n}.csv`;
  }
  let text = files[hcl] ?? (isLayer(v)
    ? "# What these house rules add to the game's tables\n"
    : "# What this scenario adds to its game system's tables\n");
  const at = structure(v, hcl)?.elements?.length ?? 0;
  text = edited(v, hcl, { edit: "add_block", at: [], ident: "table", labels: [`${v.kind.table}_added`] }, text);
  text = edited(v, hcl, { edit: "add_attribute", at: [at], key: "adds_to", value: `table.${v.kind.table}` }, text);
  text = edited(v, hcl, { edit: "add_attribute", at: [at], key: "source", value: hclString(csv) }, text);
  ctx.setFile(hcl, text);
  ctx.setFile(csv, `${v.kind.fields.map((f) => csvCell(f.name)).join(",")}\n`);
  return csv;
};

/** A new row of another kind's table than the one chosen, named `name`,
 * for a field of definitions to name: made empty but for its key and
 * name, so each other column takes its default. Its key is made from the
 * name. */
export const makeIn = async (v, entry, name) => {
  const vk = Object.create(v);
  vk.kind = entry.kind;
  const taken = new Set((await choicesOf(v, entry.kind.entity_type)).map((e) => e.key));
  const start = keyFrom(name, `new_${entry.kind.entity_type}`);
  let key = start;
  for (let n = 2; taken.has(key) || find(vk, key); n++) {
    key = `${start}_${n}`;
  }
  const csv = tableFor(vk);
  const header = structure(vk, csv)?.columns ?? entry.kind.fields.map((f) => f.name);
  const cells = header.map((column) => (column === entry.kind.key ? key : column === "name" ? name : ""));
  v.ctx.setFile(csv, edited(vk, csv, { edit: "add_row", cells }));
  v.choices.clear();
  return key;
};

/** A key no one of the kind has. */
const freeKey = (v, start) => {
  const taken = new Set(v.entries.map((e) => e.key));
  let key = start;
  for (let n = 2; taken.has(key); n++) {
    key = `${start}_${n}`;
  }
  return key;
};

/** The kinds a new one of the chosen kind may be made as instead: those
 * of its `workshop` group which the game marks `often`, which are not
 * within another kind, and whose entity type comes from the same root as
 * its own, by what the game says each type extends, e.g. a plain magic
 * item or a weapon with a bonus, which are both items. None, but for
 * those, so a kind alone in its family asks nothing. */
const likeKinds = async (v) => {
  const kind = v.kind;
  if (!kind?.group || kind.parent) {
    return [];
  }
  const rootOf = async (type) => (await Grants.chainOf(v, type)).at(-1);
  const root = await rootOf(kind.entity_type);
  const alike = [];
  for (const k of v.kinds) {
    if (k.kind.id !== kind.id && k.kind.group === kind.group && k.kind.often && !k.kind.parent && (await rootOf(k.kind.entity_type)) === root) {
      alike.push(k.kind);
    }
  }
  return alike;
};

/** Which kind a new one is, as radio buttons above its name: the chosen
 * kind, and its likes (see `likeKinds`), choosing another makes it the
 * chosen kind and asks its name, the name typed kept. */
const whichKind = async (v) => {
  const { el, naming, nameIt } = v;
  const kind = v.kind;
  const alike = await likeKinds(v).catch(() => []);
  // Another kind chosen, or the form closed, while the game's types were read
  if (!alike.length || v.kind !== kind || v.namingFrom || naming.hidden) {
    return;
  }
  const choose = async (id) => {
    const typed = nameIt.value;
    await chooseKind(v, id);
    asked(v, null);
    nameIt.value = typed;
  };
  const radio = (k) => {
    const input = el("input", { type: "radio", name: "ed-which", value: k.id, checked: k.id === kind.id, onchange: () => k.id !== kind.id && choose(k.id) });
    return el("label", { className: "ed-which-choice", title: k.help ?? "" }, input, ` ${k.label}`, k.help ? el("span", { className: "hint" }, ` ${k.help}`) : null);
  };
  naming.prepend(
    el("fieldset", { className: "ed-which" }, el("legend", {}, "Which kind is it?"), radio(kind), ...alike.map(radio)),
  );
};

/** The form asking a name for a new one, or a copy of `from`. */
export const asked = (v, from) => {
  const { named, nameIt, naming, el, button, listPane } = v;
  v.namingFrom = from;
  const what = from ? `the copy of ${from.name ?? from.key}` : `the new ${v.kind.label.toLowerCase()}`;
  named(nameIt, `Name of ${what}`);
  nameIt.value = "";
  nameIt.placeholder = from ? `e.g. Crypt ${from.name ?? from.key}` : `e.g. My ${v.kind.label.toLowerCase()}`;
  put(
    naming,
    el("label", {}, `Name ${what}`, nameIt),
    button(from ? "Make the copy" : "Make it", null, "main"),
    " ",
    button("Cancel", () => {
      naming.hidden = true;
    }),
  );
  naming.querySelector("button.main").type = "submit";
  // Beside what asked for it: the kind's heading's, or the form's, whose
  // slot the form draws it in
  v.namingHere = Boolean(from && v.slotShown);
  redrawForm(v);
  if (!v.namingHere && naming.parentNode !== listPane) {
    listPane.append(naming);
  }
  naming.hidden = false;
  nameIt.focus();
  if (!from) {
    whichKind(v);
  }
};

/** A value a kind within a kind narrows by, as the language writes it
 * for its field: a number or yes or no as it is, text in quotes, and in
 * a list for a set or list. */
const narrowed = (v, field, value) => {
  const type = v.kind.fields.find((f) => f.name === field)?.type ?? "string";
  const inner = type.replace(/^(set|list)\((.*)\)$/, "$2");
  const one = inner === "number" || inner === "bool" ? value : hclString(value);
  return /^(set|list)\(/.test(type) ? `[${one}]` : one;
};

/** A new one, or a copy of `from`, the game's or the design's, named
 * `name`, with its key made from it. */
const make = async (v, from, name) => {
  const { ctx, api } = v;
  tell(v, "");
  try {
    // What is copied is read as the server has it, so it is kept first
    if (from) {
      await ctx.keep();
    }
    const copied = from ? await api(`/designs/${ctx.id()}/kinds/${encodeURIComponent(v.kind.id)}/entries/${encodeURIComponent(from.key)}`) : null;
    const key = freeKey(v, keyFrom(name, from ? `${from.key}_copy` : `new_${v.kind.entity_type}`));
    if (v.kind.table) {
      const csv = tableFor(v);
      const header = structure(v, csv)?.columns ?? v.kind.fields.map((f) => f.name);
      const given = new Map(copied?.fields ?? []);
      const own = new Set(v.kind.fields.filter((f) => f.own_key || (copied && f.not_copied)).map((f) => f.name));
      const cells = header.map((column) => {
        if (column === v.kind.key) {
          return key;
        }
        if (column === "name") {
          return name;
        }
        // A column which is the row's own key by default is left for the
        // key to fill, and one the game writes from the others when empty
        // (`not_copied`) for it to write again, not copied from what it was
        if (own.has(column)) {
          return "";
        }
        // A new one within a kind has the values which narrow to it
        return given.get(column) ?? (copied ? "" : v.kind.narrows?.[column] ?? "");
      });
      ctx.setFile(csv, edited(v, csv, { edit: "add_row", cells }));
    } else {
      const file = "definitions.charmrpg";
      let text = ctx.files()[file] ?? "# The scenario's own definitions\n";
      const at = structure(v, file)?.elements?.length ?? 0;
      if (copied) {
        const block = copied.text.replace(/(definition\s+)"[^"]*"/, `$1${hclString(key)}`);
        text = `${text.trimEnd()}\n\n${block.trimEnd()}\n`;
      } else {
        text = edited(v, file, { edit: "add_block", at: [], ident: "definition", labels: [key] }, text);
        text = edited(v, file, { edit: "add_attribute", at: [at], key: "type", value: v.kind.entity_type }, text);
        // A new one within a kind has the values which narrow to it
        for (const [field, value] of Object.entries(v.kind.narrows ?? {})) {
          text = edited(v, file, { edit: "add_attribute", at: [at], key: field, value: narrowed(v, field, value) }, text);
        }
      }
      // Its name, set or added, as the form sets a field
      const blocks = elementsOf(ctx, file, text);
      const made = blocks.findIndex((b) => b.kind === "block" && b.ident === "definition" && b.labels[0] === key);
      if (made >= 0) {
        const a = blocks[made].body.findIndex((x) => x.kind === "attribute" && x.key === "name");
        text = edited(v,
          file,
          a >= 0
            ? { edit: "set_value", at: [made, a], value: hclString(name) }
            : { edit: "add_attribute", at: [made], key: "name", value: hclString(name) },
          text,
        );
      }
      ctx.setFile(file, text);
    }
    v.entries = [...v.entries, { key, own: true, file: null, line: 0, name }];
    tell(v, from ? `Copied ${from.name ?? from.key} as ${name}. It is yours now: change any of its values.` : `Made ${name}: give it the rest.`);
    chooseEntry(v, key);
  } catch (e) {
    fail(v, e);
  }
};

/** Whether the one chosen is the design's own, by its files, which the
 * editor has as they are now, not by the server's list. */
const ownChosen = (v) => Boolean(v.chosen && v.kind && find(v, v.chosen));

/** The server's list: a design which does not load has its own rows
 * listed as written, besides the game's, and what it could not read said
 * in `unread` (see The Editor in docs/page/editor.md). */
export const withOwn = (v, answer) => {
  v.unread = answer.unread ?? [];
  return answer.entries;
};

/** Where the design's own is: its file, and its row or block, found by
 * its key, as lines move as the files change. */
export const find = (v, key) => {
  const { ctx } = v;
  const files = ctx.files();
  if (v.kind.table) {
    for (const path of Object.keys(files).filter((p) => p.endsWith(".csv"))) {
      const s = structure(v, path);
      if (s?.kind !== "csv") {
        continue;
      }
      const keyAt = s.columns.indexOf(v.kind.key);
      const row = s.rows.findIndex((r) => r.cells[keyAt] === key);
      if (keyAt >= 0 && row >= 0 && isOurs(v, path, s.columns)) {
        return { path, grid: s, row, keyAt };
      }
    }
    return null;
  }
  for (const path of Object.keys(files).filter((p) => p.endsWith(".charmrpg"))) {
    const s = structure(v, path);
    const at = (s?.elements ?? []).findIndex(
      (b) => b.kind === "block" && b.ident === "definition" && b.labels[0] === key,
    );
    if (at >= 0) {
      return { path, block: s.elements[at], at };
    }
  }
  return null;
};

// A CSV file of the design's which adds to this kind's table
const isOurs = (v, path, columns) => columns.includes(v.kind.key);

export const chooseEntry = async (v, key) => {
  const { preview } = v;
  v.chosen = key;
  v.namingHere = false;
  render(null, preview);
  preview.classList.remove("in-place");
  // Marked in the tree, its kind open
  drawKinds(v);
  const entry = v.entries.find((e) => e.key === key);
  v.theGames = Boolean(entry && !entry.own);
  if (v.theGames) {
    return showTheGames(v, entry);
  }
  drawForm(v);
  showPreview(v, key);
};

/**
 * The editor's view. `ctx` is the workshop's: its elements and requests,
 * the design's files, `setFile` to change one, the module's `call`, and
 * `onKept` and `onCheck` to hear of each file kept and each check.
 */
function view(ctx) {
  const { el, api, button, named } = ctx;
  // Everything the parts of the view share, passed to each of them
  const v = {
    ctx,
    el,
    api,
    button,
    named,
    said: el("p", { className: "said", role: "status" }),
    // What the last check found, said here too, so a design with no
    // characters yet is not taken for a mistake in what was just made
    checked: el("div", { className: "ed-checked", role: "status", hidden: true }),
    kindsList: el("ul", { className: "ed-kinds-list" }),
    findKind: el("input", { type: "search", autocomplete: "off", placeholder: "monster, goblin" }),
    listPane: el("section", { className: "ed-list" }),
    loadsNote: el("div", { className: "ed-loads-note" }),
    // Drawn by Preact, said until a kind is chosen, not left empty
    formPane: el("section", { className: "ed-form" }),
    // The preview: one as its sheet's card shows it, from the design as
    // last kept, with Why on its values
    preview: el("aside", { className: "ed-preview" }),
    previewAsked: 0,
    // The whole sheet, every page, as a stat block, first, or the card;
    // kept as chosen from one to the next
    whole: true,
    kinds: [],
    // The game's groups of kinds, in order, and which branches of the
    // kinds' tree the GM opened or closed, by key
    groups: [],
    // The design's own, each with the kind holding it, for Yours
    yours: [],
    // The game's recipes, none for house rules
    recipes: [],
    branches: new Map(),
    // Each kind's entries as fetched for the tree, by its id
    treeEntries: new Map(),
    loads: true,
    // What of the design's own files could not be listed as written, as
    // the server says it, while the design does not load
    unread: [],
    kind: null,
    entries: [],
    chosen: null,
    // Whether the one chosen is the game's own, not the design's
    theGames: false,
    lastCheck: null,
    // How one of the design's own written as a block is shown: by its
    // form, first, as the game's fields by their labels, or as its block;
    // the blocks made when first shown, and the file they are of
    // Blocks first, as the Files tab opens on them, the form a click
    // away; kept from one shown to the next
    shownAs: "blocks",
    blocks: null,
    blocksAt: null,
    // A new one or a copy is named as it is made: its name, and its key
    // made from it
    naming: el("form", { className: "ed-naming", hidden: true }),
    nameIt: el("input", { autocomplete: "off", required: true }),
    namingFrom: null,
    // The entries of each kind of an entity type, for a field which names
    // one, asked once a design is shown
    choices: new Map(),
  };
  sayForm(v, "Reading what the game has…", "status");
  named(v.findKind, "Find a kind, or one by name");
  named(v.formPane, "Form");
  named(v.preview, "Preview");
  v.findKind.oninput = () => drawKinds(v);
  v.naming.onsubmit = (event) => {
    event.preventDefault();
    const name = v.nameIt.value.trim();
    if (!name) {
      return;
    }
    v.naming.hidden = true;
    make(v, v.namingFrom, name);
  };

  // A check shows its mistakes at their fields; a file kept brings the
  // lists up to date, as the server knows the design anew
  ctx.onCheck((check) => {
    v.lastCheck = check;
    drawChecked(v);
    // The rows the check found mistakes in are marked in the tree
    if (v.kinds.length) {
      drawKinds(v);
    }
    if (ownChosen(v)) {
      drawForm(v);
    }
  });
  ctx.onKept(async () => {
    // What the blocks say of what the design's rules touch
    v.blocks?.kept();
    v.choices.clear();
    Grants.forget(v);
    if (!v.root.isConnected || v.root.hidden) {
      return;
    }
    if (ownChosen(v)) {
      // Drawn again, so a field naming a definition offers the design's
      // own as now kept
      drawForm(v);
      showPreview(v, v.chosen);
    }
    // The tree's entries are fetched again, as they are drawn
    v.treeEntries.clear();
    await loadKinds(v);
    if (v.kind) {
      const answer = await api(`/designs/${ctx.id()}/kinds/${encodeURIComponent(v.kind.id)}`).catch(() => null);
      if (answer) {
        v.entries = withOwn(v, answer);
        v.loads = answer.loads;
        drawKinds(v);
      }
    }
  });

  const nav = named(el("nav", { className: "ed-kinds" }, el("h2", {}, "Kinds"), el("label", {}, "Find a kind, or one by name", v.findKind), v.kindsList), "Kinds");
  const layout = el("div", { className: "ed-layout" }, nav, v.listPane, v.formPane);
  v.layout = layout;
  // At the kinds' side, in the gap, to make them wider or narrower
  nav.append(splitter(v, layout, nav));
  v.root = el("div", { className: "ed" }, v.said, v.checked, layout);
  return {
    root: v.root,
    /** Shown: the kinds fetched, the first time and after; and, with
     * `step`, one of a kind chosen, `{ kind, key }`, as the GM page opens
     * one of the design's own (see The GM page in docs/page/playing.md). */
    async shown(step = null) {
      const loading = loadKinds(v);
      // The guide's way in: the first page, not the last kind used
      if (step?.front) {
        await loading;
        showFront(v);
        return;
      }
      if (step?.node) {
        await loading;
        await openNode(v, step.node);
        return;
      }
      if (step?.kind) {
        await loading;
        await chooseKind(v, step.kind);
        if (step.key) {
          await chooseEntry(v, step.key);
        }
        return;
      }
      // One of the design's own drawn again, its files perhaps changed
      // meanwhile. The game's own is still in the pane, as it was left, and
      // the design's form would not find it
      if (v.chosen && !v.theGames) {
        drawForm(v);
      }
    },
    /** A file changed in the text or structure: the form follows it. */
    changed() {
      if (!v.root.hidden && ownChosen(v)) {
        drawForm(v);
      }
    },
  };
}

export const Editor = { view, hclString, hclText, unquoted };
