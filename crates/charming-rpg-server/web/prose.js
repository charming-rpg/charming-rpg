// Prose on the page (see Prose on the page in PAGE.md): text which is read,
// laid out by a few marks, and no others. One reader of them, which follows
// `charming_rpg_dsl::prose` and is held to it by one file of cases,
// `crates/charming-rpg-dsl/tests/prose_cases.json`. What it draws is built one
// element at a time, with text as text, and never as markup, so a game's
// text cannot put script on the page.
//
// The marks: a blank line parts paragraphs (a single line break is a
// space); `**strong**`; `*emphasis*`; lines starting `- ` are a list; lines
// starting `|` are a table, with a row of `---` under its header; and `\*`,
// `\|`, `\-` and `\\` are the character itself. Anything else is text.
import { Component, Fragment, h, nodes } from "./vdom.js";

/** Prose which has more than one block, or is longer than this many
 * characters, is folded where it is drawn with `fold`: about four lines at a
 * card's width. */
const LONG = 320;

const ESCAPES = "*|-\\";

/** A line's cells of a table, split at the bars which are not escaped,
 * without the bar at either end. */
function cellsOf(line) {
  let text = line.trim();
  if (text.startsWith("|")) {
    text = text.slice(1);
  }
  const cells = [];
  let cell = "";
  let barred = false;
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    barred = false;
    if (c === "\\" && i + 1 < text.length) {
      cell += c + text[i + 1];
      i++;
    } else if (c === "|") {
      cells.push(cell);
      cell = "";
      barred = true;
    } else {
      cell += c;
    }
  }
  // A line which ends with its bar has no cell after it
  if (!barred) {
    cells.push(cell);
  }
  return cells.map((c) => c.trim());
}

/** A table's row of `---`: each cell dashes with a colon at either end. */
function alignOf(line) {
  if (!line.trim().startsWith("|")) {
    return null;
  }
  const cells = cellsOf(line);
  if (!cells.length || !cells.every((c) => /^:?-+:?$/.test(c))) {
    return null;
  }
  return cells.map((c) => (c.startsWith(":") && c.endsWith(":") ? "center" : c.endsWith(":") ? "right" : "left"));
}

/** Where the mark opened at `from` closes: a `**` (`double`) or a `*`
 * with no space before it, or null. A mark followed by a space opens
 * nothing, so `2 * 3 * 4` is text. In a run of three, `***`, the last two
 * close a `**`, the first an emphasis inside it. As `closer` in
 * `charming_rpg_dsl::prose`. */
function closer(chars, from, double) {
  if (from >= chars.length || /\s/.test(chars[from])) {
    return null;
  }
  let j = from;
  while (j < chars.length) {
    const c = chars[j];
    if (c === "\\" && j + 1 < chars.length && ESCAPES.includes(chars[j + 1])) {
      j += 2;
    } else if (c === "*" && chars[j + 1] === "*") {
      if (double && j > from && !/\s/.test(chars[j - 1])) {
        return chars[j + 2] === "*" ? j + 1 : j;
      }
      j += 2;
    } else if (c === "*") {
      if (!double && j > from && !/\s/.test(chars[j - 1])) {
        return j;
      }
      j += 1;
    } else {
      j += 1;
    }
  }
  return null;
}

/** The spans of `chars`, within marks already open, onto `out`. As
 * `spans` in `charming_rpg_dsl::prose`. */
function spansInto(chars, strong, em, out) {
  const push = (text) => out.push({ text, strong, em });
  let i = 0;
  while (i < chars.length) {
    const c = chars[i];
    if (c === "\\" && i + 1 < chars.length && ESCAPES.includes(chars[i + 1])) {
      push(chars[i + 1]);
      i += 2;
    } else if (c === "*" && chars[i + 1] === "*") {
      const j = closer(chars, i + 2, true);
      if (j !== null && !strong) {
        spansInto(chars.slice(i + 2, j), true, em, out);
        i = j + 2;
      } else {
        push("**");
        i += 2;
      }
    } else if (c === "*") {
      const j = closer(chars, i + 1, false);
      if (j !== null && !em) {
        spansInto(chars.slice(i + 1, j), strong, true, out);
        i = j + 1;
      } else {
        push("*");
        i += 1;
      }
    } else {
      push(c);
      i += 1;
    }
  }
}

/** Spans of a text: strong and emphasis where a mark has its pair in the
 * text, an escaped character as itself, and every other character as it
 * is; next to each other with the same marks, one. */
function spansOf(text) {
  const out = [];
  spansInto(Array.from(text), false, false, out);
  const spans = [];
  for (const s of out) {
    const last = spans[spans.length - 1];
    if (last && !!last.strong === s.strong && !!last.em === s.em) {
      last.text += s.text;
    } else {
      spans.push({ text: s.text, ...(s.strong ? { strong: true } : {}), ...(s.em ? { em: true } : {}) });
    }
  }
  return spans;
}

/** The blocks of a prose text: `{ p: spans }`, `{ ul: [spans] }` and
 * `{ table: { align, head, rows } }`. */
export function readProse(text) {
  const lines = String(text ?? "").split(/\r?\n/).map((l) => l.trim());
  const blocks = [];
  let para = [];
  const endPara = () => {
    if (para.length) {
      blocks.push({ p: spansOf(para.join(" ")) });
      para = [];
    }
  };
  const isItem = (line) => line.startsWith("- ");
  const startsTable = (n) => lines[n].trim().startsWith("|") && n + 1 < lines.length && alignOf(lines[n + 1]);
  let n = 0;
  while (n < lines.length) {
    const line = lines[n];
    if (line.trim() === "") {
      endPara();
      n++;
    } else if (isItem(line)) {
      endPara();
      const items = [];
      while (n < lines.length && isItem(lines[n])) {
        items.push(spansOf(lines[n].slice(2).trim()));
        n++;
      }
      blocks.push({ ul: items });
    } else if (startsTable(n)) {
      endPara();
      const head = cellsOf(line).map(spansOf);
      const align = alignOf(lines[n + 1]);
      n += 2;
      const rows = [];
      while (n < lines.length && lines[n].trim().startsWith("|")) {
        const cells = cellsOf(lines[n]).slice(0, head.length).map(spansOf);
        while (cells.length < head.length) {
          cells.push([]);
        }
        rows.push(cells);
        n++;
      }
      const aligned = head.map((_, i) => align[i] ?? "left");
      blocks.push({ table: { align: aligned, head, rows } });
    } else {
      para.push(line.trim());
      n++;
    }
  }
  endPara();
  return blocks;
}

const spanText = (spans) => spans.map((s) => s.text).join("");

/** A text with its marks taken out, as `charming_rpg_dsl::prose::plain` reads
 * it: for a tooltip or a search. */
export function plainProse(text) {
  return readProse(text)
    .map((b) => {
      if (b.p) {
        return spanText(b.p);
      }
      if (b.ul) {
        return b.ul.map((i) => `- ${spanText(i)}`).join("\n");
      }
      return [b.table.head, ...b.table.rows].map((row) => row.map(spanText).join(" | ")).join("\n");
    })
    .join("\n\n");
}

/** A value written into prose as text: its marks escaped. */
export function escapeProse(value) {
  const text = String(value ?? "")
    .replace(/\\/g, "\\\\")
    .replace(/\*/g, "\\*")
    .replace(/\|/g, "\\|");
  return text.startsWith("-") ? `\\${text}` : text;
}

/** Spans as a description. */
function drawSpans(spans) {
  return spans.map((s) => {
    let node = s.text;
    if (s.em) {
      node = h("em", null, node);
    }
    if (s.strong) {
      node = h("strong", null, node);
    }
    return node;
  });
}

/** A block as a description. */
function drawBlock(b) {
  if (b.p) {
    return h("p", null, ...drawSpans(b.p));
  }
  if (b.ul) {
    return h("ul", null, ...b.ul.map((item) => h("li", null, ...drawSpans(item))));
  }
  const { align, head, rows } = b.table;
  const cell = (tag, spans, i) => h(tag, { className: `prose-${align[i]}` }, ...drawSpans(spans));
  return h(
    "div",
    { className: "prose-table", tabIndex: 0, role: "region", "aria-label": "Table" },
    h(
      "table",
      null,
      h("thead", null, h("tr", null, ...head.map((c, i) => cell("th", c, i)))),
      h("tbody", null, ...rows.map((r) => h("tr", null, ...r.map((c, i) => cell("td", c, i))))),
    ),
  );
}

/** Whether prose is long enough to fold: more than one block, or more than
 * about four lines. */
function isLong(blocks, text) {
  return blocks.length > 1 || plainProse(text).length > LONG;
}

/** Whether prose is long enough to fold: more than one block, or one
 * paragraph longer than about four lines. */
export function proseIsLong(text) {
  return isLong(readProse(text), text);
}

let folds = 0;

/** Prose, drawn. With `fold`, long prose shows its first paragraph and a
 * button, More, which opens the rest in place and becomes Less. With
 * `brief`, it shows its first paragraph, or one long paragraph cut at four
 * lines, and no button: for a place which holds no button, such as an
 * option's card, which chooses it, where something else opens the rest. */
export class Prose extends Component {
  constructor(props) {
    super(props);
    this.state = { open: false };
    this.id = `prose-${++folds}`;
  }

  render({ text, fold, brief, className, id }, { open }) {
    const blocks = readProse(text);
    if (!blocks.length) {
      return null;
    }
    const classes = `prose${className ? ` ${className}` : ""}`;
    if (brief && isLong(blocks, text)) {
      const several = blocks.length > 1;
      return h(
        "div",
        { id, className: `${classes} prose-folded prose-brief${several ? "" : " prose-cut"}` },
        h("div", { className: "prose-body" }, ...(several ? [drawBlock(blocks[0])] : blocks.map(drawBlock))),
      );
    }
    if (!fold || !isLong(blocks, text)) {
      return h("div", { className: classes, id }, ...blocks.map(drawBlock));
    }
    // One long paragraph is cut at four lines; several blocks fold at the first
    const several = blocks.length > 1;
    const toggle = h(
      "button",
      {
        type: "button",
        className: "prose-more",
        "aria-expanded": open ? "true" : "false",
        "aria-controls": this.id,
        onclick: () => this.setState({ open: !open }),
      },
      open ? "Less" : "More",
    );
    return h(
      "div",
      { id, className: `${classes} prose-folded${open ? " open" : ""}${several ? "" : " prose-cut"}` },
      h(
        "div",
        { id: this.id, className: "prose-body" },
        ...(several && !open ? [drawBlock(blocks[0])] : blocks.map(drawBlock)),
      ),
      toggle,
    );
  }
}

/** Prose as elements, for a part of the page still drawn by `el`. */
export function proseNodes(text, { fold = false, className = "" } = {}) {
  return nodes(h(Fragment, null, h(Prose, { text, fold, className })));
}
