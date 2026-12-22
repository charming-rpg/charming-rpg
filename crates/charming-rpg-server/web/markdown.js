// Markdown on the page (see Markdown in notes in docs/page/module.md): what a player
// writes in a note, read as paragraphs, headings, emphasis, lists, quotes,
// code and links, and nothing else. It is built one element at a time, with
// text as text, so raw HTML is only ever text, never markup, and no script
// can come of it. Links are `https:` or `mailto:` alone, with
// `rel="noopener noreferrer"`; a picture is `![words](asset:ID)`, one of the
// world's own assets, drawn from the address the server signed for it, and
// no other address is fetched. What is refused is shown as it was written.
import { Fragment, h } from "./vdom.js";

/** A line longer than this is not read for emphasis, links or code, so a
 * note of 20,000 characters cannot make the reader slow. */
const LONGEST_MARKED_LINE = 2000;

/** How deeply emphasis may nest. */
const MOST_NESTING = 4;

const ESCAPABLE = "\\`*_[]()<>#!-+.>|{}~&";

let pictureAddress = () => null;

/** Tells the reader where the world's assets are: a function from an asset's
 * id to the address of its picture, or null. */
export function setPictures(find) {
  pictureAddress = find;
}

/** A link's address if it may be drawn as a link: `https:` or `mailto:`. */
export function safeLink(address) {
  if (/[\u0000- \u007f]/.test(address) || address.length > 2000) {
    return null;
  }
  let url;
  try {
    url = new URL(address);
  } catch {
    return null;
  }
  return url.protocol === "https:" || url.protocol === "mailto:" ? url.href : null;
}

/** The end of the bracket or parenthesis opened just before `from`, or -1. */
function closer(text, from, open, close) {
  let depth = 1;
  for (let i = from; i < text.length; i++) {
    const c = text[i];
    if (c === "\\") {
      i++;
    } else if (c === open) {
      depth++;
    } else if (c === close && --depth === 0) {
      return i;
    }
  }
  return -1;
}

/** One line (or several joined) as inline descriptions. */
function inline(text, depth = 0) {
  if (text.length > LONGEST_MARKED_LINE || depth > MOST_NESTING) {
    return [text];
  }
  const out = [];
  let plain = "";
  const flush = () => {
    if (plain) {
      out.push(plain);
      plain = "";
    }
  };
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === "\\" && i + 1 < text.length && ESCAPABLE.includes(text[i + 1])) {
      plain += text[i + 1];
      i += 2;
      continue;
    }
    if (c === "`") {
      const end = text.indexOf("`", i + 1);
      if (end > i + 1) {
        flush();
        out.push(h("code", null, text.slice(i + 1, end)));
        i = end + 1;
        continue;
      }
    }
    if ((c === "*" || c === "_") && text[i + 1] === c) {
      const end = text.indexOf(c + c, i + 2);
      if (end > i + 2 && !/\s/.test(text[i + 2]) && !/\s/.test(text[end - 1])) {
        flush();
        out.push(h("strong", null, ...inline(text.slice(i + 2, end), depth + 1)));
        i = end + 2;
        continue;
      }
    }
    if (c === "*" || c === "_") {
      const end = text.indexOf(c, i + 1);
      const inWord = c === "_" && i > 0 && /\w/.test(text[i - 1]);
      if (!inWord && end > i + 1 && !/\s/.test(text[i + 1]) && !/\s/.test(text[end - 1]) && text[end + 1] !== c) {
        flush();
        out.push(h("em", null, ...inline(text.slice(i + 1, end), depth + 1)));
        i = end + 1;
        continue;
      }
    }
    const picture = c === "!" && text[i + 1] === "[";
    if (c === "[" || picture) {
      const open = picture ? i + 2 : i + 1;
      const middle = closer(text, open, "[", "]");
      if (middle > 0 && text[middle + 1] === "(") {
        const end = closer(text, middle + 2, "(", ")");
        if (end > 0) {
          const words = text.slice(open, middle);
          const address = text.slice(middle + 2, end).trim();
          const made = picture ? drawnPicture(words, address) : drawnLink(words, address, depth);
          flush();
          // What is refused stays as it was written, so a reader sees it
          out.push(made ?? text.slice(i, end + 1));
          i = end + 1;
          continue;
        }
      }
    }
    plain += c;
    i++;
  }
  flush();
  return out;
}

function drawnLink(words, address, depth) {
  const href = safeLink(address);
  if (!href || !words) {
    return null;
  }
  return h("a", { href, target: "_blank", rel: "noopener noreferrer" }, ...inline(words, depth + 1));
}

function drawnPicture(words, address) {
  const id = address.startsWith("asset:") ? address.slice(6) : null;
  const src = id ? pictureAddress(id) : null;
  if (!src) {
    return null;
  }
  return h("img", { className: "md-picture", src, alt: words, loading: "lazy", decoding: "async" });
}

const BULLET = /^\s{0,3}[-*+]\s+(.*)$/;
const NUMBERED = /^\s{0,3}\d{1,9}[.)]\s+(.*)$/;
const HEADING = /^\s{0,3}(#{1,6})\s+(.*?)\s*#*\s*$/;
const QUOTE = /^\s{0,3}>\s?(.*)$/;
const FENCE = /^\s{0,3}```/;

/** The blocks of a text: `{ kind, ... }`. */
export function readMarkdown(text) {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  const blocks = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      i++;
    } else if (FENCE.test(line)) {
      const code = [];
      i++;
      while (i < lines.length && !FENCE.test(lines[i])) {
        code.push(lines[i++]);
      }
      i++;
      blocks.push({ kind: "code", text: code.join("\n") });
    } else if (HEADING.test(line)) {
      const [, marks, words] = line.match(HEADING);
      blocks.push({ kind: "heading", level: marks.length, text: words });
      i++;
    } else if (BULLET.test(line) || NUMBERED.test(line)) {
      const ordered = NUMBERED.test(line) && !BULLET.test(line);
      const pattern = ordered ? NUMBERED : BULLET;
      const items = [];
      while (i < lines.length && pattern.test(lines[i])) {
        let item = lines[i].match(pattern)[1];
        i++;
        // A line indented under an item goes on with it
        while (i < lines.length && /^\s{2,}\S/.test(lines[i]) && !BULLET.test(lines[i]) && !NUMBERED.test(lines[i])) {
          item += ` ${lines[i++].trim()}`;
        }
        items.push(item);
      }
      blocks.push({ kind: ordered ? "ordered" : "list", items });
    } else if (QUOTE.test(line)) {
      const quoted = [];
      while (i < lines.length && QUOTE.test(lines[i])) {
        quoted.push(lines[i++].match(QUOTE)[1]);
      }
      blocks.push({ kind: "quote", text: quoted.join("\n") });
    } else {
      const para = [];
      while (
        i < lines.length &&
        lines[i].trim() &&
        !FENCE.test(lines[i]) &&
        !HEADING.test(lines[i]) &&
        !BULLET.test(lines[i]) &&
        !NUMBERED.test(lines[i]) &&
        !QUOTE.test(lines[i])
      ) {
        para.push(lines[i++]);
      }
      blocks.push({ kind: "paragraph", text: para.join("\n") });
    }
  }
  return blocks;
}

/** Lines of a paragraph, a new line kept as a break. */
function withBreaks(text) {
  const out = [];
  text.split("\n").forEach((line, n) => {
    if (n) {
      out.push(h("br", null));
    }
    out.push(...inline(line));
  });
  return out;
}

function drawBlock(b) {
  switch (b.kind) {
    case "heading":
      return h(`h${Math.min(6, b.level + 3)}`, { className: "md-heading" }, ...inline(b.text));
    case "list":
      return h("ul", null, ...b.items.map((t) => h("li", null, ...inline(t))));
    case "ordered":
      return h("ol", null, ...b.items.map((t) => h("li", null, ...inline(t))));
    case "quote":
      return h("blockquote", null, ...withBreaks(b.text));
    case "code":
      return h("pre", null, h("code", null, b.text));
    default:
      return h("p", null, ...withBreaks(b.text));
  }
}

/** Markdown drawn: a box of what the text reads as, or nothing for none. */
export function Markdown({ text, className }) {
  const blocks = readMarkdown(text ?? "");
  if (!blocks.length) {
    return null;
  }
  return h("div", { className: `markdown${className ? ` ${className}` : ""}` }, h(Fragment, null, ...blocks.map(drawBlock)));
}
