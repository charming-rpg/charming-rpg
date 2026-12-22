// A design's files in the workshop: the text, its lines marked, and the structure
// beside it, each following the other.
import { ask } from "./app.js";
import { Editor } from "./editor.js";
import { MapPictures } from "./mappictures.js";
import { openProse, shapeAt } from "./prosewindow.js";
import { Component, Fragment, h, hbutton, hnamed, keyed, opened, render } from "./vdom.js";
import { READ_AFTER_MS, ROWS_AT_FIRST } from "./workshop.js";

/** One row of the text pane, in pixels. */
function rowHeight(textArea) {
  const style = getComputedStyle(textArea);
  return parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.4;
}

/** How far down the text pane the text from `at` on stands, in pixels. Long
 * lines wrap, so a line is not one row: a copy of the text before it, set
 * in the pane's own font and width, says how many rows it takes. */
function rowsAbove(textArea, at) {
  const style = getComputedStyle(textArea);
  const copy = document.createElement("div");
  Object.assign(copy.style, {
    position: "absolute",
    visibility: "hidden",
    boxSizing: "content-box",
    width: `${textArea.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight)}px`,
    font: style.font,
    lineHeight: style.lineHeight,
    tabSize: style.tabSize,
    whiteSpace: "pre-wrap",
    overflowWrap: "break-word",
  });
  // A mark after the newline, so the row the line starts on is counted
  copy.textContent = `${textArea.value.slice(0, at)}\u200b`;
  document.body.append(copy);
  const rows = copy.getBoundingClientRect().height - rowHeight(textArea);
  copy.remove();
  return Math.max(0, rows);
}

/** Goes to a line of the text, selecting it. */
export function goTo(w, line) {
  const { textArea } = w;
  // In the Blocks without the text, to the block there, not to the text
  if ((w.view === "blocks" || w.view === "blocks-maps") && w.blocks.reveal(line)) {
    return;
  }
  const lines = textArea.value.split("\n");
  const start = lines.slice(0, line - 1).reduce((n, l) => n + l.length + 1, 0);
  const end = start + (lines[line - 1] ?? "").length;
  if (w.view === "structure" || w.view === "blocks" || w.view === "blocks-maps") {
    w.view = w.view === "structure" ? "both" : "text-blocks";
    w.paint();
  }
  textArea.focus();
  textArea.setSelectionRange(start, end);
  textArea.scrollTop = Math.max(0, rowsAbove(textArea, start) - 3 * rowHeight(textArea));
}

/** An edit made in the structure, by the module, to the text. */
export function edit(w, change) {
  const answer = w.call("edit", { path: w.path, text: w.textArea.value, edit: change });
  if (!answer) {
    w.fail(new Error("The structure cannot change the text without the workshop's module."));
    return false;
  }
  if (answer.error) {
    w.fail(new Error(answer.error));
    return false;
  }
  w.tell("");
  w.changed(answer.text);
  w.read();
  w.views.editor?.changed();
  w.views.encounters?.changed();
  return true;
}

/** The Blocks view drawn, if it is shown. */
/** The blocks drawn, if they are shown: done once they are. */
export function showBlocks(w) {
  if (w.view === "blocks-maps") {
    // The structure is read again without the page drawn again, so the
    // pictures follow the file's maps here, as another file is opened
    const keys = MapPictures.keysIn(w.structure).join(" ");
    if (keys !== w.mapKeys) {
      w.mapKeys = keys;
      w.paint();
    }
  }
  // Read for the pictures, and for the maps cells are picked on
  if (w.blocksShown()) {
    MapPictures.read(w);
  }
  if (w.blocksShown() && w.path) {
    return w.blocks.show(w.structure, w.path, w.textArea.value);
  }
  return Promise.resolve();
}

/** The structure and the Blocks marked stale, or not, as the text cannot
 * be read, or can. */
function markStale(w, stale) {
  w.structureView.classList.toggle("stale", stale);
  w.structureView.inert = stale;
  w.blocks.root.classList.toggle("stale", stale);
  w.blocks.root.inert = stale;
}

/** The structure read again from the text. */
export function read(w) {
  clearTimeout(w.readTimer);
  if (!w.mod) {
    render(h("p", { className: "hint" }, "The structure needs the workshop's module, which this server does not have. The text works as ever."), w.structureView);
    return;
  }
  const answer = w.call("structure", { path: w.path, text: w.textArea.value });
  if (answer?.unreadable) {
    const u = answer.unreadable;
    const said = `Line ${u.line}, column ${u.column}: ${u.message}. The structure is as it last was until the text can be read.`;
    if (w.unreadableText !== said) {
      w.unreadableText = said;
      w.paint();
    }
    markStale(w, true);
    return;
  }
  if (w.unreadableText !== null) {
    w.unreadableText = null;
    w.paint();
  }
  markStale(w, false);
  w.structure = answer?.structure ?? null;
  w.draw();
}

/** A form of a few fields and a button, as one line, described: its
 * fields are emptied once what it does is done. */
function hinline(label, fields, act, className) {
  return h(
    "form",
    {
      className: `ws-add ${className ?? ""}`,
      onsubmit: (event) => {
        event.preventDefault();
        const form = event.currentTarget;
        if (act(form.elements) !== false) {
          form.reset();
        }
      },
    },
    ...fields,
    h("button", { type: "submit" }, label),
  );
}

/** A line of a form, which keeps what is typed in it, as the structure is
 * drawn again around it, until what it shows is something else. */
class Typed extends Component {
  typed = null;
  seen = null;

  render({ value, oninput, ...props }) {
    if (value !== this.seen) {
      this.seen = value;
      this.typed = null;
    }
    return h("input", {
      ...props,
      value: this.typed ?? value,
      oninput: (event) => {
        this.typed = event.target.value;
        oninput?.(event);
      },
    });
  }
}

/** What can be done to one element: go to its text at hand, and the rest
 * folded into a menu of their own, so each has two buttons, not five. */
function elementTools(w, e, here, what, canUp, canDown) {
  const moreTools = [
    e.kind === "block"
      ? hnamed(
          hbutton("Copy", () => w.edit({ edit: "copy", at: here, label: `${e.labels[0] ?? "copy"}_copy` })),
          `Copy ${what}`,
        )
      : null,
    canUp ? hnamed(hbutton("Up", () => w.edit({ edit: "move", at: here, by: -1 })), `Move ${what} up`) : null,
    canDown ? hnamed(hbutton("Down", () => w.edit({ edit: "move", at: here, by: 1 })), `Move ${what} down`) : null,
    hnamed(
      hbutton("Remove", async () => {
        if (await ask(`It goes from ${w.path}.`, "Take it out", "Cancel", { title: `Take ${what} out?`, danger: true })) {
          w.edit({ edit: "remove", at: here });
        }
      }),
      `Remove ${what}`,
    ),
  ];
  return [
    hnamed(hbutton("Go to text", () => w.goTo(e.line)), `Go to ${what} in the text`),
    // Shut as it is drawn, as it was when it was made anew each time
    h("details", { className: "ws-menu", ref: opened(false) }, hnamed(h("summary", null, "⋯"), `More for ${what}`), h("span", { className: "ws-menu-list" }, ...moreTools)),
  ];
}

/** An attribute of an HCL body: its key and an input for its value. */
function drawAttribute(w, e, here, comment, tools, prose) {
  // Text is shown as its text, without its quotes, and written back
  // in them; anything else as it is written
  const text = Editor.unquoted(e.value);
  const what = `${e.key} of ${prose?.owner}`;
  // Prose, which the language says is long text, opens in the window the
  // blocks open it in, written back as the blocks write it
  const opener = prose
    ? hnamed(
        h(
          "button",
          {
            type: "button",
            className: "blk-prose-open",
            onclick: (event) => {
              event.preventDefault();
              openProse({
                what,
                raw: text == null,
                help: prose.help,
                text: text ?? e.value,
                done: (written) => {
                  const value = text == null ? written.trim() : Editor.hclText(written, e.value);
                  if (value !== e.value && written.trim() !== "") {
                    w.edit({ edit: "set_value", at: here, value });
                  }
                },
              });
            },
          },
          "⤢",
        ),
        `Open ${what} in a window`,
      )
    : null;
  const input = h(Typed, {
        value: text ?? e.value,
        spellcheck: text != null,
        autocomplete: "off",
        className: text != null ? "ws-text-value" : "",
        title: text != null ? "Text, written in quotes" : "As written: a number, a name or an expression",
        onchange: (event) => {
          const written = text != null ? Editor.hclString(event.target.value) : event.target.value;
          if (written !== e.value && !w.edit({ edit: "set_value", at: here, value: written })) {
            event.target.focus();
          }
        },
      });
  return h(
    "div",
    { className: "ws-attribute" },
    comment,
    h("label", null, h("span", { className: "ws-key" }, e.key), opener ? h("span", { className: "ws-prose" }, input, opener) : input),
    h("span", { className: "ws-tools" }, ...tools(`\`${e.key}\``)),
  );
}

/** A block of an HCL body, folded or open, with its elements and the
 * forms to add to it. */
function drawBlock(w, e, here, key, comment, tools, path) {
  const what = [e.ident, ...e.labels.map((l) => `"${l}"`)].join(" ");
  return h(
    "details",
    {
      className: "ws-block",
      // Open or shut as the designer left it, as it is drawn
      ref: opened(!w.closed.has(key)),
      ontoggle: (event) => (event.target.open ? w.closed.delete(key) : w.closed.add(key)),
    },
    h(
      "summary",
      null,
      h("span", { className: "ws-ident" }, e.ident),
      ...e.labels.map((l, i) => h("span", { key: i, className: "ws-label" }, ` "${l}"`)),
      h("span", { className: "hint" }, ` line ${e.line}`),
    ),
    comment,
    h("div", { className: "ws-tools" }, ...tools(what)),
    h("div", { className: "ws-body" }, ...drawElements(w, e.body, here, path)),
    hinline(
      "Add attribute",
      [
        h("label", null, "Name ", h("input", { autocomplete: "off", spellcheck: false, size: 10, required: true, "aria-label": `Name of a new attribute in ${what}` })),
        h("span", null, "="),
        h("label", null, "Value ", h("input", { autocomplete: "off", spellcheck: false, size: 14, required: true, "aria-label": `Value of a new attribute in ${what}` })),
      ],
      ([newKey, newValue]) =>
        w.edit({ edit: "add_attribute", at: here, key: newKey.value.trim(), value: newValue.value }),
    ),
    hinline(
      "Add block",
      [
        h("label", null, "Type ", h("input", { autocomplete: "off", spellcheck: false, size: 10, required: true, "aria-label": `Type of a new block in ${what}` })),
        h("label", null, "Label ", h("input", { autocomplete: "off", spellcheck: false, size: 12, "aria-label": `Label of a new block in ${what}` })),
      ],
      ([newType, newLabel]) =>
        w.edit({ edit: "add_block", at: here, ident: newType.value.trim(), labels: newLabel.value.trim() ? [newLabel.value.trim()] : [] }),
    ),
  );
}

/** What an attribute of a block says of its prose, if its shape's field is
 * one: `{owner, help}`. */
function proseOf(shape, e, owner) {
  const field = shape?.fields?.find((f) => f.key === e.key);
  return field?.value === "prose" ? { owner, help: field.help } : null;
}

/** Elements of an HCL body, each with what can be done to it, and each
 * kept by what it is, so what is typed in one stays with it as another is
 * added, moved or taken away. */
function drawElements(w, elements, at, path = []) {
  // What the language says of the block these are in, for its fields
  const shape = shapeAt(w.shapes ?? [], path);
  const owner = path.length ? [path.at(-1).ident, ...path.at(-1).labels].join(" ") : "";
  return elements.map((e, i) => {
    const here = [...at, i];
    const key = here.join(".");
    const tools = (what) => elementTools(w, e, here, what, i > 0, i < elements.length - 1);
    const comment = e.comment ? h("p", { className: "ws-comment" }, e.comment) : null;
    return e.kind === "attribute"
      ? keyed(drawAttribute(w, e, here, comment, tools, proseOf(shape, e, owner)), `${key}:attribute:${e.key}`)
      : keyed(drawBlock(w, e, here, key, comment, tools, [...path, { ident: e.ident, labels: e.labels }]), `${key}:${e.ident}:${e.labels.join("/")}`);
  });
}

/** One row of a CSV grid: an input for each cell, and Copy and Remove. */
function gridRow(w, grid, row, r) {
  const rowName = row.cells[0] || `row ${r + 1}`;
  return h(
    "tr",
    null,
    ...grid.columns.map((column, c) =>
      h(
        "td",
        { key: `${c}:${column}` },
        h(Typed, {
          value: row.cells[c] ?? "",
          spellcheck: false,
          autocomplete: "off",
          "aria-label": `${column} of ${rowName}`,
          onchange: (event) => w.edit({ edit: "set_cell", row: r, column: c, value: event.target.value }),
        }),
      )
    ),
    h(
      "td",
      { className: "ws-tools" },
      hnamed(hbutton("Copy", () => w.edit({ edit: "copy_row", row: r, key: `${row.cells[0] ?? "row"}_copy` })), `Copy ${rowName}`),
      hnamed(
        hbutton("Remove", async () => {
          if (await ask(`It goes from ${w.path}.`, "Take it out", "Cancel", { title: `Take ${rowName} out?`, danger: true })) {
            w.edit({ edit: "remove_row", row: r });
          }
        }),
        `Remove ${rowName}`,
      ),
    ),
  );
}

/** A CSV file as a grid of its rows, the first few until Show all. */
function drawGrid(w, grid) {
  const rows = w.allRows ? grid.rows : grid.rows.slice(0, ROWS_AT_FIRST);
  return [
    h(
      "div",
      { key: "grid", className: "ws-grid-scroll" },
      h(
        "table",
        { className: "ws-grid" },
        h("thead", null, h("tr", null, ...grid.columns.map((c, i) => h("th", { key: `${i}:${c}`, scope: "col" }, c)), h("th", null, ""))),
        // Each row by its place in the file: every cell follows the file,
        // so a row taken away or added moves the rest up or down
        h("tbody", null, ...rows.map((row, r) => keyed(gridRow(w, grid, row, r), r))),
      ),
    ),
    rows.length < grid.rows.length
      ? hbutton(`Show all ${grid.rows.length} rows`, () => {
          w.allRows = true;
          paintStructure(w);
        })
      : null,
    hbutton("Add row", () => w.edit({ edit: "add_row", cells: [] })),
  ];
}

/** The structure as it is described, for the file's kind. */
function describeStructure(w) {
  const { structure } = w;
  if (!structure) {
    return null;
  }
  if (structure.kind === "hcl") {
    return h(
      Fragment,
      null,
      structure.elements.length ? h("div", { className: "ws-body ws-root" }, ...drawElements(w, structure.elements, [])) : h("p", { className: "hint" }, "This file has no blocks yet."),
      hinline(
        "Add block",
        [
          h("label", null, "Type ", h("input", { autocomplete: "off", spellcheck: false, size: 10, required: true, "aria-label": "Type of a new block" })),
          h("label", null, "Label ", h("input", { autocomplete: "off", spellcheck: false, size: 12, "aria-label": "Label of a new block" })),
        ],
        ([newType, newLabel]) =>
          w.edit({ edit: "add_block", at: [], ident: newType.value.trim(), labels: newLabel.value.trim() ? [newLabel.value.trim()] : [] }),
        "ws-add-top",
      ),
    );
  }
  return structure.kind === "csv"
    ? h(Fragment, null, ...drawGrid(w, structure))
    : h("p", { className: "hint" }, "This file is text alone: change it in the text.");
}

/** The structure drawn: a Preact root of its own, so it keeps the field
 * the designer is in, what is typed in it, and how far it is scrolled. */
function paintStructure(w) {
  // The language's shapes, fetched once, say which fields are prose
  if (w.shapes === undefined && w.design?.id && w.structure?.kind === "hcl") {
    w.shapes = null;
    w.api(`/designs/${w.design.id}/blocks`)
      .then((got) => {
        w.shapes = got.shapes ?? [];
        paintStructure(w);
      })
      .catch(() => {
        w.shapes = [];
      });
  }
  render(describeStructure(w), w.structureView);
}

/** The structure drawn, and the Blocks with it. */
export function draw(w) {
  paintStructure(w);
  w.showBlocks();
}

export function undo(w, by) {
  const h = w.history(w.path);
  const at = h.at + by;
  if (at < 0 || at >= h.texts.length) {
    return;
  }
  const was = h.texts[h.at];
  h.at = at;
  w.changed(h.texts[at], { remember: false });
  w.read();
  // Where the designer was, not the top: the first line the undo changed
  if (w.blocksShown() && w.path) {
    w.blocks.near(firstChange(was, h.texts[at]));
  }
}

/** A file other than the one open taken a step back or forward in its own
 * history, as the map tools' Undo does for the files a stroke changed (see
 * Drawing a design's maps in docs/page/gm-screen.md). Whether there was a
 * step to take. */
export function undoFile(w, p, by) {
  const h = w.history(p);
  const at = h.at + by;
  if (at < 0 || at >= h.texts.length) {
    return false;
  }
  h.at = at;
  w.design.files[p] = h.texts[at];
  w.unkept.add(p);
  w.keepSoon();
  if (p === w.path) {
    w.setText(h.texts[at]);
    w.read();
  }
  return true;
}

/** The line, from 1, where two texts first differ. */
function firstChange(a, b) {
  const [x, y] = [a.split("\n"), b.split("\n")];
  let n = 0;
  while (n < x.length && n < y.length && x[n] === y[n]) {
    n += 1;
  }
  return n + 1;
}

export function undoKeys(w, event) {
  const held = event.ctrlKey || event.metaKey;
  const inField = event.target.tagName === "INPUT";
  if (!held || inField) {
    return;
  }
  const k = event.key.toLowerCase();
  if (k === "z" || k === "y") {
    event.preventDefault();
    w.undo(k === "y" || event.shiftKey ? 1 : -1);
  }
}

/** Typing in the text: kept soon, and the structure read when it rests. */
export function typed(w) {
  w.changed(w.textArea.value, { fromText: true, remember: false });
  clearTimeout(w.readTimer);
  w.readTimer = setTimeout(() => {
    w.record(w.path, w.textArea.value);
    w.read();
    w.views.editor?.changed();
    w.views.encounters?.changed();
  }, READ_AFTER_MS);
}

/** Shows one file, at a line if given. */
export function choose(w, p, line) {
  if (w.path && w.readTimer) {
    clearTimeout(w.readTimer);
    w.record(w.path, w.textArea.value);
  }
  w.path = p;
  w.closed.clear();
  w.allRows = false;
  w.history(p);
  // The file's pane, list and heading follow the path, and the text
  // pane its text
  w.paint();
  // The structure's own element, a root of its own, is named here
  w.structureView.setAttribute("aria-label", `Structure of ${p}`);
  w.read();
  w.address();
  if (line) {
    w.goTo(line);
  }
}

/** The files, each opening it, the one shown marked. */
export function fileList(w) {
  return h(
    "ul",
    { className: "ws-files" },
    ...Object.keys(w.design?.files ?? {}).map((p) =>
      h(
        "li",
        { key: p, className: p === w.path ? "chosen" : "", "data-path": p },
        hnamed(h("button", { type: "button", "aria-current": p === w.path ? "true" : "false", onclick: () => w.choose(p) }, p), `Open ${p}`),
      ),
    ),
  );
}
