// Blocks, in the workshop: an HCL file's rules and encounters drawn as
// blocks a designer snaps together, in the manner of Scratch, a prototype
// for the block editor study (see docs/STUDY_BLOCK_EDITOR.md). Each block is
// drawn from the shape the language declares for it
// (`charming_rpg_dsl::shapes`), which the loader reads by, so a block offers
// exactly what the loader takes.
//
// A block reads as a sentence, from its shape's `say`, its fields as
// sockets in it: "change (self.LIF) by (-1)". A rule is a hat over a mouth
// which holds its effects, stacked, each notched into the next; an
// encounter holds its creatures the same way. A comment above a block is a
// note at its top, under its title.
//
// The text stays the source: a block is the file's structure, as the
// Structure view reads it, and every change is one of its edits, made by
// the workshop's module, so comments and layout are kept and the blocks
// follow the text. Expressions stay text, in sockets shaped by what they
// give, with what the design names to pick from. What a block has no shape
// for is drawn as its text, to change in the text.
//
// The colours are the graph's, made strong enough for white words, by what
// a block is or changes, and beside each block is what the graph says it
// touches. It knows no game: every name is the design's. Text only ever
// goes in as text.
import { ask } from "./app.js";
import { show } from "./dialogs.js";
import { Editor } from "./editor.js";
import { GraphView } from "./graph.js";
import { MapCells, MapCorners } from "./mapcells.js";
import { Problems } from "./problems.js";
import { openProse } from "./prosewindow.js";
import { listWords } from "./words.js";
import { Dom, Fragment, cloneElement, h, hbutton, hnamed, keyed, keysOf as uniqueKeys, opened, render } from "./vdom.js";

export const Blocks = (() => {
  // A shape's group, as the kind of graph node whose colour it takes, or
  // one of the blocks' own where the graph has none (see `group` in
  // `charming_rpg_dsl::shapes`)
  const COLOUR = {
    trigger: "rule",
    watcher: "watcher",
    reaction: "reaction",
    action: "action",
    command: "command",
    ask: "ask",
    change: "attribute",
    status: "status",
    event: "event",
    flow: "command",
    value: "function",
    procedure: "procedure",
    function: "function",
    type: "derived",
    roll: "roll_modifier",
    outcome: "outcome",
    map: "map",
    sheet: "sheet",
    system: "system",
    encounter: "encounter",
    // Who takes part in an encounter, apart from the encounter which holds them
    creature: "creature",
  };
  // What each kind of socket takes, for its title and its check
  const SOCKET = {
    event: "An event, by its name",
    condition: "True or false",
    number: "A number",
    entity: "An entity",
    entities: "A list of entities",
    attribute: "An attribute, in full, e.g. self.LIF",
    status: "A status, by its name",
    text: "Text",
    names: "A list of names, e.g. [READY, OUT]",
    sustain: "A sustain, by its name",
    ending: "An ending, e.g. ending.escaped",
    point: "A place on a map, e.g. [3, 4]",
    definition: "A definition, e.g. definition.goblin",
    entity_type: "An entity type, by its name",
    dice: "A roll, in quotes, e.g. \"2d6\", or a number",
    name: "A name",
    list: "A list, in [ ]",
    cells: "Cells of the map: points, and rect(from, to) for each rectangle",
    corners: "A wall's corners, in order, or on a hex map its edges",
    any: "A value",
  };
  // How many blocks a file may have before they are drawn folded
  const FOLD_AFTER = 12;
  // How long a block gone to, e.g. what a recipe made, is marked
  const FOUND_MS = 2500;
  // Who a rule's expressions can name, whatever the game
  const ENTITIES = ["self", "trigger.target", "trigger.source", "each"];

  /**
   * Why a value written in a socket cannot be what the socket takes, from
   * what is written alone, or null. The check is the server's; this says
   * only what can be seen at once, e.g. a number where a condition goes.
   */
  function misfit(kind, value) {
    const v = value.trim();
    const quoted = /^"/.test(v);
    const number = /^-?\d+(\.\d+)?$/.test(v);
    const list = /^\[/.test(v);
    if (kind === "condition" && (quoted || number || list)) {
      return "A condition goes here: something true or false, e.g. self.LIF <= 0";
    }
    if (kind === "number" && (quoted || list || v === "true" || v === "false")) {
      return "A number goes here, or what works one out, e.g. self.LIF - 1";
    }
    if ((kind === "entities" || kind === "names") && (quoted || number)) {
      return "A list goes here, in [ ], or what gives one";
    }
    // Dice are notation in quotes, but a number, and what works one out,
    // e.g. a roll modifier's `add = -2` or `add = roller.PROF`, are rolls too
    if (kind === "dice" && (list || v === "true" || v === "false")) {
      return 'A roll goes here, in quotes, e.g. "2d6", or a number';
    }
    if ((kind === "list" || kind === "cells" || kind === "corners") && v && !list && (quoted || number)) {
      return "A list goes here, in [ ]";
    }
    if ((kind === "event" || kind === "status" || kind === "attribute" || kind === "entity" || kind === "entity_type" || kind === "name") && (quoted || number)) {
      return `${SOCKET[kind]} goes here, by its name, not ${quoted ? "text" : "a number"}`;
    }
    // Words side by side, with nothing to work out between them, are no
    // value: most often text without its quotes. Said, not quoted for the
    // author, as one word alone may be meant as a name
    if (kind === "any" && !quoted && !/^[[{]/.test(v) && /[\p{L}\d]\s+[\p{L}\d]/u.test(v) && !/[=<>+*/%&|?:"$]/.test(v)) {
      return `Text goes in quotes, e.g. "${v}"`;
    }
    return null;
  }

  const problemsHere = (v) => {
    const at = (list, kind) => (list ?? []).filter((p) => p.file === v.path && p.line).map((p) => ({ ...p, kind }));
    return v.lastCheck ? [...at(v.lastCheck.errors, "error"), ...at(v.lastCheck.warnings, "warning")] : [];
  };

  /**
   * What is typed in a field and not yet written, by the field's place. It
   * is kept with what the file said when it was typed, so a change to the
   * file puts it by, and a block drawn again as the file is checked or
   * fetched keeps what is typed, as the field keeps its focus.
   */
  const typedOf = (v, key, base, fallback = base) => {
    v.used.add(key);
    const typed = v.typed.get(key);
    return typed && typed.base === base ? typed.value : fallback;
  };

  /** What is typed, kept, and the blocks drawn again with it. */
  const typeIn = (v, key, base, value) => {
    v.typed.set(key, { base, value });
    draw(v);
  };

  /**
   * Writes what is typed in some fields: it is put by first, so the blocks
   * the edit draws show the file, and put back if the edit is refused. Gives
   * whether it was; `write` gives false for a refusal.
   */
  const writing = (v, keys, write, refocus = null) => {
    const held = keys.map((k) => [k, v.typed.get(k)]);
    keys.forEach((k) => v.typed.delete(k));
    const ok = write() !== false;
    if (!ok) {
      held.forEach(([k, typed]) => typed && v.typed.set(k, typed));
      v.focus = refocus;
    }
    // As the file says, where nothing was written
    draw(v);
    return ok;
  };

  /**
   * A `ref` which gives the focus to what was asked for, by its place,
   * when it is drawn: a block gone to on purpose, such as one just added or
   * moved. Where nothing was asked, no ref.
   */
  const focusRef = (v, key) =>
    v.focus === key
      ? (node) => {
          if (node && v.focus === key) {
            v.focus = null;
            v.focusNode = node;
          }
        }
      : undefined;

  /** Two refs as one. */
  const both = (a, b) => (a && b ? (node) => (a(node), b(node)) : a ?? b);

  const hasClass = (vnode, name) => String(vnode?.props?.className ?? "").split(" ").includes(name);

  /** What a line's words are drawn as: its label, if they come before its first socket. */
  const WORDS = ["blk-words", "blk-name", "blk-key-tag", "blk-unknown"];

  /**
   * One line of a block's fields: its label, the words before its first
   * socket, then the rest, so that the block's CSS grid puts the labels of
   * every line of a block in one column and its sockets in the next (see
   * `.blk-grid` in 17-blocks.css). A line with no socket, or none of its
   * own words, is not given a column of its own.
   */
  const fieldLine = (nodes, key, className = "blk-line") => {
    const drawn = nodes.filter(Boolean);
    const at = drawn.findIndex((n) => !WORDS.some((c) => hasClass(n, c)));
    if (at < 0) {
      return h("div", { className: `${className} blk-free`, key }, ...drawn);
    }
    return h(
      "div",
      { className: `${className} blk-field`, key },
      h("span", { className: "blk-label", key: "label" }, ...drawn.slice(0, at)),
      h("span", { className: "blk-rest", key: "rest" }, ...drawn.slice(at)),
    );
  };

  /** What the design's graph knows, fetched again when it is kept. Kept while
   * a fetch is on its way, it is fetched once more after, as the answer coming
   * may be from before. */
  const fetchKnown = (v) => {
    const { api, id, root } = v;
    v.stale = v.fetching !== null;
    v.fetching ??= (async () => {
      try {
        const got = await api(`/designs/${id()}/blocks`);
        v.shapes = got.shapes;
        // A design which does not load has only its game system's graph:
        // what its rules touch is kept from when it last loaded, as it is
        // most wanted while a mistake is being put right
        v.known = got.loads || !v.fetched ? got : { ...got, touches: v.known.touches, events: [...new Set([...got.events, ...v.known.events])], definitions: [...new Set([...got.definitions, ...v.known.definitions])] };
        v.fetched = true;
        v.error = null;
        // How many times it has been fetched, for whoever waits on it
        root.dataset.fetched = String(Number(root.dataset.fetched ?? 0) + 1);
        // And whether the design loaded, as it was then
        root.dataset.loads = String(got.loads);
        draw(v);
      } catch (e) {
        v.error = `The blocks cannot be drawn: ${e.message}`;
        draw(v);
      } finally {
        v.fetching = null;
      }
      if (v.stale) {
        await fetchKnown(v);
      }
    })();
    return v.fetching;
  };

  const byId = (v, id) => v.shapes.find((s) => s.id === id);

  const effectShape = (v, e) => v.shapes.find((s) => s.ident === "effect" && s.kind === e.labels[0]);

  /**
   * A block's shape: an effect's by its kind; at the top of a file, the
   * shape of its type there; inside another, the one its parent's shape
   * says it takes, as one type may be different things in different
   * blocks.
   */
  const shapeOf = (v, e, parent) => {
    // One its caller drew it by, e.g. a table's row as a block (see `show`)
    if (!parent && e.shape) {
      return v.given.find((s) => s.id === e.shape);
    }
    if (e.ident === "effect") {
      return effectShape(v, e);
    }
    if (!parent) {
      return v.shapes.find((s) => s.top && s.ident === e.ident);
    }
    const child = parent.children.find((c) => c.ident === e.ident);
    return child?.shape ? byId(v, child.shape) : undefined;
  };

  const fieldsWhere = (shape, parent) => shape.fields.filter((f) => f.place.kind === "anywhere" || (f.place.kind === "only" ? f.place.parent === parent : f.place.parent !== parent));

  const listOf = (v, kind) =>
    ({
      event: v.known.events,
      status: v.known.statuses,
      // Each attribute the game has, of `self`, as a rule most often names
      attribute: [...new Set(v.known.attributes.map((a) => `self.${a.split(".").pop()}`))],
      entity: ENTITIES,
      definition: v.known.definitions,
      entity_type: v.known.entity_types ?? [],
    })[kind] ?? [];

  /** The id of the pick list for a kind of socket, made once a draw. */
  const datalist = (v, kind) => {
    const options = listOf(v, kind);
    if (!options.length) {
      return null;
    }
    const listId = `blk-list-${kind}`;
    v.lists.set(listId, options);
    return listId;
  };

  /** The id of a pick list of a field's own names, e.g. an attribute's types. */
  const optionList = (v, options) => {
    const listId = `blk-opt-${options.join("-").replace(/[^A-Za-z0-9_-]/g, "")}`;
    v.lists.set(listId, options);
    return listId;
  };

  /** The pick lists of a draw, each once, for the sockets which name them.
   * Made anew at each draw, not patched: Chromium crashed when the blocks
   * were hidden while an input's pick list had been changed in place. */
  const pickLists = (v) =>
    h(
      "div",
      { hidden: true, key: `lists${v.drawn}` },
      ...[...v.lists].map(([listId, options]) => h("datalist", { id: listId, key: listId }, ...uniqueKeys(options).map((key, n) => h("option", { key, value: options[n] })))),
    );

  /** The line's problems, as a note under what made them. */
  const problemsAt = (v, e, inner) => {
    const own = v.problems.filter((p) => p.line >= e.line && p.line <= e.end_line && !inner.some((i) => p.line >= i.line && p.line <= i.end_line));
    return own.length
      ? h("ul", { className: "blk-problems" }, ...own.map((p, n) => h("li", { className: p.kind, key: n }, ...Problems.say(p, { files: { [v.path]: v.text }, goTo: v.goTo, show: v.showFault, place: false, names: v.names ?? new Map() }))))
      : null;
  };

  // What a field is called where its sentence does not name it
  const LEFT_OVER = { when: "only if", for_each: "for each of" };

  /**
   * How wide a field is, in characters: as wide as what it holds, or its
   * placeholder, growing as it is typed in every browser, as CSS's
   * `field-sizing: content` is Chromium's alone. The line it is in wraps
   * past the canvas's width, as the CSS caps it there.
   */
  const sizeOf = (text, placeholder = "", least = 3) => Math.max(text.length, placeholder.length, least);

  /**
   * A field of a slot, e.g. a new block's name, growing as it is typed,
   * its text kept by `id` until it is written.
   */
  const slotField = (v, id, attributes) => {
    const text = typedOf(v, id, "");
    return h("input", {
      autocomplete: "off",
      spellcheck: false,
      className: "blk-socket",
      ...attributes,
      value: text,
      size: sizeOf(text, attributes.placeholder),
      oninput: (event) => typeIn(v, id, "", event.target.value),
    });
  };

  // Prose longer than this, in characters or lines, is shown by its first
  // line and opened in a window to read and write
  const PROSE_INLINE_CHARS = 300;

  const PROSE_INLINE_LINES = 4;

  // A line of text is shown at most this wide, in characters (the CSS's
  // `60ch`); one longer opens in a window as well
  const TEXT_WIDE = 60;

  /** Writes a text field, or takes it out if emptied and not needed. */
  const writeText = (v, e, at, blockAt, key, needed, text, raw) => {
    const { edit } = v;
    const value = raw ? text.trim() : Editor.hclText(text, e?.value);
    if (e) {
      if (text.trim() === "" && !needed) {
        return edit({ edit: "remove", at });
      }
      return text.trim() === "" || value === e.value ? true : edit({ edit: "set_value", at, value });
    }
    return text.trim() === "" ? true : edit({ edit: "add_attribute", at: blockAt, key, value });
  };

  /** A textarea as tall as what it holds, in every browser: its `ref`. */
  const tallEnough = (area) => {
    if (area) {
      area.style.height = "auto";
      area.style.height = `${area.scrollHeight}px`;
    }
  };

  /**
   * Prose, e.g. an encounter's `read_aloud` or `notes`: a few lines in a
   * box which grows to hold them, Enter a new line; more, by its first
   * line and how much there is, to open. Either opens in a window of its
   * own, wide, with the field's label and help; Done writes it as one
   * edit, and Cancel or Escape leaves it as it was. Text with `${...}`,
   * or not simply quoted, is shown and written as it is.
   */
  const proseSocket = (v, owner, field, e, at, blockAt) => {
    const key = field?.key ?? e.key;
    const needed = field?.need === "required";
    const plain = e ? Editor.unquoted(e.value) : "";
    // Not simply quoted, e.g. with `${...}` working a value out
    const raw = Boolean(e) && plain == null;
    const base = raw ? e.value : plain ?? "";
    const id = e ? at.join(".") : `${owner}.${key}`;
    const text = typedOf(v, id, base);
    const lines = text.split("\n");
    const long = text.length > PROSE_INLINE_CHARS || lines.length > PROSE_INLINE_LINES;
    const what = `${key} of ${owner}`;
    const openWindow = () =>
      openProse({
        what,
        raw,
        help: field?.help,
        text,
        done: (written) => writing(v, [id], () => writeText(v, e, at, blockAt, key, needed, written, raw)),
      });
    const opener = hnamed(h("button", { type: "button", className: "blk-prose-open", hidden: long, onclick: openWindow }, "⤢"), `Open ${key} in a window, for ${owner}`);
    let shown;
    if (long) {
      // Its first line, and how much more there is, to open
      const first = lines[0].length > 60 ? `${lines[0].slice(0, 60)}…` : `${lines[0]}…`;
      shown = hnamed(hbutton(`${first} (${lines.length > 1 ? `${lines.length} lines` : `${text.length} characters`})`, openWindow, "blk-prose-long"), what);
    } else {
      const placeholder = e ? "" : needed ? "needed" : key;
      shown = hnamed(
        h("textarea", {
          className: "blk-socket blk-prose",
          rows: 1,
          spellcheck: !raw,
          value: text,
          placeholder,
          title: `Text, read out or kept as notes${field?.help ? `: ${field.help}` : ""}${needed ? "" : ". Empty it to take it out"}`,
          "data-blk": id,
          ref: (area) => {
            tallEnough(area);
            focusRef(v, id)?.(area);
          },
          oninput: (event) => typeIn(v, id, base, event.target.value),
          onchange: (event) => {
            writing(v, [id], () => writeText(v, e, at, blockAt, key, needed, event.target.value, raw), id);
          },
        }),
        what,
      );
    }
    const wrap = h("span", { className: `sock s-prose${!e && needed ? " needed" : ""}` }, shown, opener);
    return { wrap, why: h("span", { className: "blk-misfit", role: "status" }) };
  };

  /** The items of a list written simply, `[a, b, entity.c]`, or null. */
  const simpleList = (value) => {
    const m = value.trim().match(/^\[([\s\S]*)\]$/);
    if (!m) {
      return null;
    }
    const items = m[1].split(",").map((x) => x.trim());
    if (items.at(-1) === "") {
      items.pop();
    }
    return items.every((x) => /^[A-Za-z_][A-Za-z0-9_.]*$/.test(x)) ? items : null;
  };

  /**
   * A list written as the formatter lays it out: on one line, `[a, b]`, or,
   * where it was written over several lines, one item to a line, each as
   * far in as the first of those it was, the `]` where it was, and a comma
   * after the last where it had one. `was` is what it was.
   */
  const listText = (was, items) => {
    const lines = was.trim().split("\n");
    if (lines.length < 2 || lines[0].trim() !== "[") {
      return `[${items.join(", ")}]`;
    }
    const indent = (line) => line.match(/^\s*/)[0];
    const inner = lines.length > 2 ? indent(lines[1]) : `${indent(lines.at(-1))}  `;
    const comma = lines.length > 2 && lines.at(-2).trim().endsWith(",") ? "," : "";
    return `[\n${items.map((x, k) => `${inner}${x}${k < items.length - 1 ? "," : comma}`).join("\n")}\n${indent(lines.at(-1))}]`;
  };

  /**
   * A list of names or entities, e.g. a scenario's `players`, as a row of
   * sockets, each with its × to take it out and a + to add another,
   * moved by Alt with ← and →. The brackets and commas are the page's to
   * write, and what is written stays the language's. A list worked out,
   * e.g. `[for c in ...]`, is a socket of its own, as written.
   */
  const listSocket = (v, owner, field, e, at, blockAt, items) => {
    const { edit } = v;
    const key = field.key;
    const kind = field.value;
    const needed = field.need === "required";
    const what = `${key} of ${owner}`;
    // The file's own entities, for a list of them, beside who a rule names
    // and those of every file of the design, not this one's alone
    const own = v.structure.elements.filter((x) => x.kind === "block" && x.ident === "entity").map((x) => x.labels[0]);
    const entities = kind === "entities" ? [...new Set([...own, ...v.entities().filter(Boolean), ...ENTITIES])] : [];
    const listId = entities.length ? optionList(v, entities) : null;
    // Its items as typed and not yet written, by the list's own place
    const id = `list:${owner}.${key}`;
    const base = JSON.stringify(items);
    const rows = typedOf(v, id, base, items.length ? items : [""]);
    const write = (values) => {
      const kept = values.map((x) => x.trim()).filter(Boolean);
      if (kept.length === 0) {
        return e && !needed ? edit({ edit: "remove", at }) : true;
      }
      if (e) {
        // Unchanged, whatever its layout
        const was = simpleList(e.value);
        if (was && was.length === kept.length && was.every((x, k) => x === kept[k])) {
          return true;
        }
        return edit({ edit: "set_value", at, value: listText(e.value, kept) });
      }
      const value = `[${kept.join(", ")}]`;
      return edit({ edit: "add_attribute", at: blockAt, key, value });
    };
    // Moves an item by the pointer: where it is let go, among the others
    // by their middles, shown by a mark on the item it goes before
    const dragItem = (event, n) => {
      if (event.button !== 0) {
        return;
      }
      event.preventDefault();
      const grip = event.currentTarget;
      const row = grip.closest(".blk-list");
      const nodes = [...row.querySelectorAll(".blk-list-item")].slice(0, items.length);
      // A row may wrap: an item is before the pointer if it is on a row above, or on its row and left of it
      const target = (x, y) =>
        nodes.filter((node, k) => {
          const r = node.getBoundingClientRect();
          return k !== n && (y > r.bottom || (y >= r.top && x > r.left + r.width / 2));
        }).length;
      const mark = (to) => nodes.forEach((node, k) => node.classList.toggle("blk-list-before", k !== n && to === nodes.filter((_, j) => j !== n).indexOf(node)));
      grip.setPointerCapture(event.pointerId);
      nodes[n].classList.add("blk-list-dragged");
      let to = n;
      const move = (e) => {
        to = target(e.clientX, e.clientY);
        mark(to);
        row.classList.toggle("blk-list-moving", to !== n);
      };
      const end = (e) => {
        grip.removeEventListener("pointermove", move);
        grip.removeEventListener("pointerup", end);
        grip.removeEventListener("pointercancel", end);
        nodes.forEach((node) => node.classList.remove("blk-list-dragged", "blk-list-before"));
        row.classList.remove("blk-list-moving");
        if (e.type === "pointerup") {
          to = target(e.clientX, e.clientY);
        }
        if (e.type === "pointerup" && to !== n) {
          const values = [...rows];
          const [moved] = values.splice(n, 1);
          values.splice(to, 0, moved);
          v.focus = `${owner}.${key}.${to}`;
          writing(v, [id], () => write(values));
        }
      };
      grip.addEventListener("pointermove", move);
      grip.addEventListener("pointerup", end);
      grip.addEventListener("pointercancel", end);
    };
    const itemAt = (value, n) => {
      const placeholder = n === 0 && !e ? (needed ? "needed" : key) : "name";
      const place = `${owner}.${key}.${n}`;
      const input = hnamed(
        h("input", {
          autocomplete: "off",
          spellcheck: false,
          className: "blk-socket",
          placeholder,
          pattern: "[A-Za-z_][A-Za-z0-9_.]*",
          value,
          size: sizeOf(value, placeholder),
          list: listId ?? undefined,
          "data-blk": place,
          ref: focusRef(v, place),
          oninput: (event) => typeIn(v, id, base, rows.map((x, k) => (k === n ? event.target.value : x))),
          onchange: () => writing(v, [id], () => write(rows), place),
          onkeydown: (event) => {
            const by = event.altKey ? { ArrowLeft: -1, ArrowRight: 1 }[event.key] : undefined;
            if (by === undefined || n + by < 0 || n + by >= rows.length) {
              return;
            }
            event.preventDefault();
            const values = [...rows];
            [values[n], values[n + by]] = [values[n + by], values[n]];
            // The focus kept on it, where it went
            v.focus = `${owner}.${key}.${n + by}`;
            writing(v, [id], () => write(values));
          },
        }),
        `${key} ${n + 1} of ${owner}`,
      );
      const out = items[n]
        ? hnamed(
            hbutton(
              "×",
              () => {
                // The focus stays in the row, on the item beside it, so it stays open
                if (rows.length > 1) {
                  v.focus = `${owner}.${key}.${Math.min(n, rows.length - 2)}`;
                }
                writing(v, [id], () => write(rows.filter((_, k) => k !== n)));
              },
              "blk-list-out",
            ),
            `Take ${value || "it"} out of ${what}`,
          )
        : null;
      // Dragged by its grip to a new place in the row, written as the
      // keyboard's move writes it, the focus going with it
      const grip =
        items[n] && items.length > 1
          ? hnamed(
              h("span", {
                role: "button",
                tabIndex: -1,
                className: "blk-list-grip",
                title: "Drag to move it in the list",
                onpointerdown: (event) => dragItem(event, n),
              }, "⋮⋮"),
              `Drag ${value} in ${what}`,
            )
          : null;
      return h("span", { className: "sock s-name blk-list-item", key: n }, grip, input, out);
    };
    const more = hnamed(
      hbutton(
        "+",
        () => {
          v.focus = `${owner}.${key}.${rows.length}`;
          typeIn(v, id, base, [...rows, ""]);
        },
        "blk-plus blk-list-more",
      ),
      `Add to ${what}`,
    );
    // Said by names until it is focused or changed: "Brannoc, Wren and Ilse",
    // each by its entity's name where it has one. The sockets stay in the
    // row, out of sight but reached by the keyboard, and shown by focus
    const names = { ...v.entityNames() };
    for (const x of v.structure.elements.filter((x) => x.kind === "block" && x.ident === "entity")) {
      const name = textOf(x, "name");
      if (name) {
        names[x.labels[0]] = name;
      }
    }
    const said = items.length > 0 && JSON.stringify(rows) === base;
    const row = h(
      "span",
      {
        className: `blk-list${said ? " blk-list-said-by" : ""}`,
        title: `${SOCKET[kind]}${field.help ? `: ${field.help}` : ""}. Alt with ← and → moves one, or drag it by its grip`,
      },
      said
        ? h(
            "span",
            {
              className: "blk-list-said",
              "aria-hidden": "true",
              onclick: (event) => event.currentTarget.parentNode.querySelector("input")?.focus(),
            },
            listWords(items.map((x) => names[x] ?? x)),
          )
        : null,
      ...rows.map(itemAt),
      keyed(more, "more"),
    );
    return { wrap: row, why: h("span", { className: "blk-misfit", role: "status" }) };
  };

  const socket = (v, owner, field, e, at, blockAt, wrapClass = "") => {
    const { edit } = v;
    const kind = field?.value ?? "any";
    if (kind === "prose") {
      return proseSocket(v, owner, field, e, at, blockAt);
    }
    // Cells written as points and rectangles, said by how many, and a
    // wall's corners or edges, said as where it goes, each picked on the
    // map, unless asked for as text; anything else as written
    if ((kind === "cells" || kind === "corners") && !v.asText.has(e ? at.join(".") : `${owner}.${field.key}`)) {
      const map = MapCells.mapOf(v.structure, blockAt);
      const hex = map?.grid.kind === "hex";
      const read = kind === "cells" ? (e ? MapCells.read(e.value) : { cells: [], rects: 0, points: 0 }) : e ? MapCorners.read(e.value, hex) : hex ? { edges: [] } : { corners: [] };
      if (read) {
        return pickedSocket(v, owner, field, e, at, blockAt, map, kind === "cells" ? CELLS : CORNERS, read);
      }
    }
    // A list of names or entities written simply, as a row of sockets;
    // one with fixed options keeps its pick list
    if ((kind === "entities" || kind === "names") && !field.options?.length) {
      const items = e ? simpleList(e.value) : [];
      if (items) {
        return listSocket(v, owner, field, e, at, blockAt, items);
      }
    }
    const key = field?.key ?? e.key;
    // Text is shown as its text, in a socket for text or for anything;
    // quotes in any other socket are shown, and said not to fit
    const asText = kind === "text" || (kind === "any" && e && Editor.unquoted(e.value) != null);
    const base = e ? (asText ? Editor.unquoted(e.value) ?? e.value : e.value) : "";
    const id = e ? at.join(".") : `${owner}.${key}`;
    const text = typedOf(v, id, base);
    const needed = field?.need === "required";
    // Said under the block, with the others, so it says whose it is
    const wrong = asText ? null : misfit(kind, text);
    const placeholder = e ? "" : field?.placeholder ?? (needed ? "needed" : key);
    const list = field?.options?.length ? optionList(v, field.options) : datalist(v, kind);
    const written = (typed) => (asText ? Editor.hclText(typed, e?.value) : typed.trim());
    const input = hnamed(
      h("input", {
        spellcheck: asText,
        autocomplete: "off",
        className: `blk-socket${wrong != null ? " misfit" : ""}`,
        title: `${SOCKET[kind]}${field?.help ? `: ${field.help}` : ""}${needed ? "" : ". Empty it to take it out"}`,
        value: text,
        placeholder,
        size: sizeOf(text, placeholder),
        list: list ?? undefined,
        "data-blk": id,
        ref: focusRef(v, id),
        oninput: (event) => typeIn(v, id, base, event.target.value),
        onchange: (event) => {
          const typed = event.target.value;
          const empty = typed.trim() === "";
          // Cells or corners asked for as text go back to words, once written
          v.asText.delete(id);
          writing(
            v,
            [id],
            () => {
              if (e) {
                if (empty && !needed) {
                  edit({ edit: "remove", at });
                } else if (!empty && written(typed) !== e.value) {
                  return edit({ edit: "set_value", at, value: written(typed) });
                }
              } else if (!empty) {
                edit({ edit: "add_attribute", at: blockAt, key, value: written(typed) });
              }
              return true;
            },
            id,
          );
        },
      }),
      `${key} of ${owner}`,
    );
    // Text of one line, however long: the line is at most 60 characters wide,
    // and a long one opens in the window prose uses, to read and write whole
    const opener =
      kind === "text" && e && text.length > TEXT_WIDE
        ? hnamed(
            h(
              "button",
              {
                type: "button",
                className: "blk-prose-open",
                onclick: () =>
                  openProse({
                    what: `${key} of ${owner}`,
                    help: field?.help,
                    text,
                    done: (written) => writing(v, [id], () => writeText(v, e, at, blockAt, key, needed, written.replace(/\s*\n\s*/g, " "), false)),
                  }),
              },
              "⤢",
            ),
            `Open ${key} in a window, for ${owner}`,
          )
        : null;
    const wrap = h("span", { className: `sock s-${kind}${!e && needed ? " needed" : ""}${wrong != null ? " misfit" : ""}${wrapClass}` }, input, opener);
    const why = h("span", { className: "blk-misfit", role: "status" }, wrong == null ? null : `${key} of ${owner}: ${wrong}`);
    return { wrap, why };
  };

  // What a socket picked on the map reads, writes and picks with: cells,
  // as a ground, terrain or region lists them, and a wall's corners
  const CELLS = {
    title: (owner) => `The cells of ${owner}`,
    said: (read) => MapCells.said(read),
    window: MapCells.Window,
    props: (read) => ({ cells: read.cells }),
    same: (read, cells) => {
      const before = new Set(read.cells.map(([x, y]) => `${x},${y}`));
      return cells.length === before.size && cells.every(([x, y]) => before.has(`${x},${y}`));
    },
    empty: (cells) => cells.length === 0,
    write: (cells, map) => MapCells.write(cells, map.grid.kind === "square"),
  };
  const CORNERS = {
    title: (owner) => `Where ${owner} goes`,
    said: (read) => MapCorners.said(read),
    window: MapCorners.Window,
    props: (read) => ({ read }),
    same: (read, picked) => MapCorners.same(read, picked),
    empty: (picked) => (picked.edges ?? picked.corners).length === 0,
    write: (picked) => MapCorners.write(picked),
  };

  /**
   * Where something is on a map, as its block lists it, said in words
   * where the language writes a line of numbers (see Cells in the blocks,
   * and Walls in the blocks, in MVP44.md): a ground's, terrain's or
   * region's cells by how many, "48 cells, 0, 0 to 5, 7", and a wall's
   * corners as where it goes, "6, 0 to 6, 3". On the map… picks them on the
   * map's grid, with the design's last drawing of it under them, and
   * writes them as one edit; Text shows them as written, to change there.
   */
  const pickedSocket = (v, owner, field, e, at, blockAt, map, kind, read) => {
    const { edit } = v;
    const key = field.key;
    const id = e ? at.join(".") : `${owner}.${key}`;
    const what = `${key} of ${owner}`;
    const said = kind.said(read);
    // Picked on a grid: a measured map's corners are typed
    const pickable = map && (kind === CELLS || map.grid.kind === "square" || map.grid.kind === "hex");
    const pick = () => {
      const dialog = document.getElementById("dialog");
      show(
        kind.title(owner),
        h(kind.window, {
          what: owner,
          help: field.help,
          grid: map.grid,
          ...kind.props(read),
          backdrop: map.key ? v.mapOf(map.key) : null,
          done: (picked) => {
            dialog.close();
            if (kind.same(read, picked)) {
              return;
            }
            writing(v, [id], () => {
              if (kind.empty(picked) && field.need !== "required") {
                return e ? edit({ edit: "remove", at }) : true;
              }
              const value = kind.write(picked, map);
              return e ? edit({ edit: "set_value", at, value }) : edit({ edit: "add_attribute", at: blockAt, key, value });
            });
          },
        }),
      );
    };
    const asText = () => {
      v.asText.add(id);
      v.focus = id;
      draw(v);
    };
    const wrap = h(
      "span",
      { className: `sock s-${field.value} blk-cells`, title: e ? e.value : field.help ?? "" },
      h("span", { className: "blk-cells-said", "data-blk": id }, said),
      pickable ? hnamed(hbutton("On the map…", pick, "blk-cells-pick"), `Pick ${what} on the map: ${said}`) : null,
      hnamed(hbutton("Text", asText, "blk-cells-text"), `${what} as text`),
    );
    const why = h("span", { className: "blk-misfit", role: "status" });
    return { wrap, why };
  };

  /**
   * Who sets a map's trigger off, as Add a trigger chooses it: the
   * characters in seats (no `who`), anyone of a kind, `is_a(each,
   * entity_type.<kind>)`, one entity, `each == entity.<key>`, or a
   * condition written, for anything else.
   */
  const whoOf = (v, x) => {
    if (!x) {
      return { mode: "seats" };
    }
    const value = x.value.trim();
    const kind = /^is_a\(\s*each\s*,\s*entity_type\.([A-Za-z_][A-Za-z0-9_]*)\s*\)$/.exec(value);
    if (kind && (v.known.entity_types ?? []).includes(kind[1])) {
      return { mode: `type:${kind[1]}` };
    }
    const one = /^each\s*==\s*entity\.([A-Za-z_][A-Za-z0-9_]*)$/.exec(value);
    return one ? { mode: "entity", text: one[1] } : { mode: "written", text: x.value };
  };

  // A kind of thing as said in "Any ...": its own label where it says one,
  // in lower case unless it is written with capitals (an acronym), else its
  // key in words
  const kindWords = (v, t) => {
    const label = v.known.types?.[t]?.words?.label;
    if (!label) {
      return t.replace(/_/g, " ");
    }
    const first = label.split(" ")[0];
    return first.slice(1).match(/[A-Z]/) ? label : label.charAt(0).toLowerCase() + label.slice(1);
  };

  const whoChoice = (v, owner, x, at, blockAt) => {
    const { edit } = v;
    const written = whoOf(v, x);
    // What is chosen and typed, until written, by the block
    const id = `who:${owner}`;
    const base = JSON.stringify(written);
    const now = typedOf(v, id, base, written);
    const modes = [
      ["seats", "Any character"],
      ...(v.known.who_types ?? v.known.entity_types ?? []).map((t) => [`type:${t}`, `Any ${kindWords(v, t)}`]),
      ["entity", "One entity"],
      ["written", "Written"],
    ];
    // One written already is always shown, whether or not it is offered
    if (now.mode.startsWith("type:") && !modes.some(([value]) => value === now.mode)) {
      modes.splice(-2, 0, [now.mode, `Any ${kindWords(v, now.mode.slice(5))}`]);
    }
    const write = (value) => (x ? edit({ edit: "set_value", at, value }) : edit({ edit: "add_attribute", at: blockAt, key: "who", value }));
    const pick = hnamed(
      h(
        "select",
        {
          className: "blk-slot",
          value: now.mode,
          onchange: (event) => {
            const mode = event.target.value;
            typeIn(v, id, base, { ...now, mode });
            if (mode === "seats") {
              if (x) {
                writing(v, [id], () => edit({ edit: "remove", at }));
              }
            } else if (mode.startsWith("type:")) {
              writing(v, [id], () => write(`is_a(each, entity_type.${mode.slice(5)})`));
            }
          },
        },
        ...modes.map(([value, label]) => h("option", { key: value, value }, label)),
      ),
      `who of ${owner}`,
    );
    const typed = now.text ?? "";
    const text = hnamed(
      h("input", {
        size: Math.max(typed.length, 8),
        value: typed,
        autocomplete: "off",
        spellcheck: false,
        className: "blk-socket",
        placeholder: now.mode === "entity" ? "its key, e.g. ovin" : "a condition on each",
        oninput: (event) => typeIn(v, id, base, { ...now, text: event.target.value }),
        onchange: (event) => {
          const value = event.target.value.trim();
          if (value) {
            writing(v, [id], () => write(now.mode === "entity" ? `each == entity.${value}` : value));
          }
        },
      }),
      `Who, written, of ${owner}`,
    );
    const wrap = h("span", { className: "sock s-any", hidden: !["entity", "written"].includes(now.mode) }, text);
    return { wrap: h("span", { className: "blk-who" }, pick, wrap), why: h("span", { className: "blk-misfit" }) };
  };

  /** An entity's or definition's type, by its `type`, or the type its `definition` makes. */
  const entityTypeOf = (v, e) => {
    const written = (k) => e.body.find((x) => x.kind === "attribute" && x.key === k)?.value;
    const type = written("type");
    if (type) {
      return type.replace(/^entity_type\./, "");
    }
    const made = written("definition");
    return made ? v.known.definition_types?.[made.replace(/^definition\./, "")] ?? null : null;
  };

  /** The colour of entities of a type: by the sheet the game draws them by (see `types` in Blocks in docs/API.md). */
  const LOOKS = 8;

  const lookOf = (v, typeName) => {
    const colour = v.known.types?.[typeName]?.colour;
    return colour === undefined ? null : `look-${colour % LOOKS}`;
  };

  /** What a field's words say when pointed at: its help, as the form's "?"
   * says it, then its key, e.g. "How much more it can take (LIF)". */
  const fieldTitle = (help, key, label) => (help && help !== label ? `${help} (${key})` : key);

  /** An attribute's name as the game labels it, e.g. "Strength", with its key beside it, e.g. STR_BASE. */
  const attributeName = (v, typeName, key) => {
    const type = v.known.types?.[typeName];
    const label = type?.labels?.[key];
    const title = fieldTitle(type?.helps?.[key], key, label);
    // Its key too, unless the label only says it again, "Side" beside SIDE
    return label && label.toLowerCase() !== key.toLowerCase()
      ? [h("span", { className: "blk-words blk-name", title, key: "name" }, `${label} `), h("span", { className: "blk-key-tag", key: "tag" }, key)]
      : [h("span", { className: "blk-words blk-name", title: title === key ? undefined : title, key: "name" }, `${label ?? key} `)];
  };

  /** The text a written attribute holds, e.g. a `name`, if it is simply text. */
  const textOf = (e, key) => {
    const value = e.body.find((x) => x.kind === "attribute" && x.key === key)?.value;
    return value ? Editor.unquoted(value) ?? null : null;
  };

  /**
   * A line which may be the head of a block in a stack (see `stackHead`):
   * the first line of its block, with the head's props and tools.
   */
  const lineOf = (head, className, children, key = "first") =>
    h("div", { ...head?.props, key, className: `${className}${head ? ` ${head.props.className}` : ""}` }, ...children, head?.after);

  /**
   * A block's title, where its shape has a `name`: the name first, then
   * what it is and its id, e.g. "Foo Bar, character:foo_bar", the name
   * and what it is each in a socket of its own. Gives the keys it says.
   */
  const titleLine = (v, shape, owner, e, at, parent, extra, head, lead = []) => {
    const fields = fieldsWhere(shape, parent);
    const field = (k) => fields.find((f) => f.key === k);
    const written = (k) => {
      const j = e.body.findIndex((x) => x.kind === "attribute" && x.key === k);
      return j < 0 ? [null, null] : [e.body[j], j];
    };
    const sock = (k) => {
      const [x, j] = written(k);
      return socket(v, owner, field(k), x, x ? [...at, j] : null, at, k === "name" ? " blk-title-name" : "");
    };
    const name = sock("name");
    // With no name written, it is titled by its id, read as a name is,
    // with an empty socket after it to give it one
    const byItsId = !written("name")[0] && e.labels[0];
    // What it is: its type, or the definition it is made from
    const kind = written("definition")[0] && field("definition") ? "definition" : field("type") ? "type" : field("definition") ? "definition" : null;
    const what = kind ? sock(kind) : null;
    const line = lineOf(head, "blk-line blk-first blk-title", [
      ...lead,
      byItsId ? h("span", { className: "blk-words blk-title-text blk-title-id", key: "id" }, e.labels[0]) : null,
      keyed(ofField(name.wrap, "name"), "name"),
      what ? h("span", { className: "blk-words", key: "comma" }, ", ") : null,
      what ? keyed(ofField(what.wrap, kind), "what") : null,
      e.labels[0] && !byItsId ? h("span", { className: "blk-words", key: "colon" }, ":") : null,
      e.labels[0] && !byItsId ? h("span", { className: "blk-name-tag", key: "tag" }, e.labels[0]) : null,
      ...(extra ?? []),
    ], "title");
    return { line, whys: [name.why, what?.why].filter(Boolean).map((w, n) => keyed(w, `why:${n}`)), skip: ["name", kind].filter(Boolean) };
  };

  /**
   * A sentence template read into its pieces: words, `{key}`s, and `[...]`
   * groups said only if a field in them is written (see `say` in
   * `charming_rpg_dsl::shapes`).
   */
  const pieces = (line) => {
    const out = [];
    const re = /\[([^\]]*)\]|\{([a-z_]+)\}|([^[{]+)/g;
    for (const m of line.matchAll(re)) {
      if (m[1] !== undefined) {
        out.push({ group: pieces(m[1]) });
      } else if (m[2] !== undefined) {
        out.push({ key: m[2] });
      } else {
        out.push({ words: m[3] });
      }
    }
    return out;
  };

  const keysIn = (ps) => ps.flatMap((p) => (p.key ? [p.key] : p.group ? keysIn(p.group) : []));

  /** A socket marked with its field's key, for Show me to find it. */
  const ofField = (wrap, key) => wrap && cloneElement(wrap, { "data-field": key });

  /**
   * A block's sentence, line by line, with its sockets in place; then a
   * line for each field written which its sentence does not name, and
   * for any the shape does not know. `lead` goes at the start of its first
   * line, `extra` at its end, and `head` makes it the head of a block in a
   * stack.
   */
  const sentence = (v, shape, owner, e, at, parent, extra, { skip = [], typeName = null, titled = false, lead = [], head = null } = {}) => {
    const attrs = new Map();
    e.body.forEach((x, j) => x.kind === "attribute" && attrs.set(x.key, [x, j]));
    // Fields said in the block's title, e.g. its name, are not said again
    const fields = fieldsWhere(shape, parent).filter((f) => !skip.includes(f.key));
    const field = (k) => fields.find((f) => f.key === k);
    // A map trigger always says who sets it off, as a choice
    const whoChosen = (k) => shape.id === "map.trigger" && k === "who";
    const wanted = (k) => attrs.has(k) || whoChosen(k) || field(k)?.need === "required" || v.adding.has(`${at.join(".")}:${k}`);
    const misfits = [];
    const socketFor = (k) => {
      const f = field(k);
      if (!f) {
        return null;
      }
      const [x, j] = attrs.get(k) ?? [null, null];
      const { wrap, why } = whoChosen(k) ? whoChoice(v, owner, x, x ? [...at, j] : null, at) : socket(v, owner, f, x, x ? [...at, j] : null, at);
      misfits.push(keyed(why, `why:${k}`));
      return keyed(ofField(wrap, k), `s:${k}`);
    };
    let words = 0;
    const drawPieces = (ps) =>
      ps.flatMap((p) => {
        if (p.words) {
          return [h("span", { className: "blk-words", key: `w${words++}` }, p.words)];
        }
        if (p.key) {
          const s = socketFor(p.key);
          return s ? [s] : [];
        }
        return keysIn(p.group).some((k) => field(k) && wanted(k)) ? drawPieces(p.group) : [];
      });
    const said = keysIn(pieces(shape.say));
    const lines = shape.say
      .split("\n")
      .map((line) => {
        words = 0;
        const ps = pieces(line);
        const shown = drawPieces(ps);
        const hasOwn = ps.some((p) => p.words?.trim() || p.key);
        const sockets = shown.some((n) => hasClass(n, "sock") || hasClass(n, "blk-list"));
        // Under a title, words with no socket left, e.g. "entity", say nothing
        if (titled && !sockets) {
          return null;
        }
        return shown.length && (hasOwn || sockets) ? shown : null;
      })
      .filter(Boolean);
    // Fields written which the sentence does not name, e.g. an effect's
    // `when`, each a line of its own; and any the shape does not know
    for (const f of fields) {
      if (!said.includes(f.key) && wanted(f.key)) {
        lines.push([h("span", { className: "blk-words", key: "w", title: f.label ? fieldTitle(f.help, f.key, f.label) : f.help }, `${f.label ?? LEFT_OVER[f.key] ?? f.key} `), socketFor(f.key)]);
      }
    }
    for (const [k, [x, j]] of attrs) {
      if (!fields.some((f) => f.key === k) && !skip.includes(k)) {
        const { wrap, why } = socket(v, owner, null, x, [...at, j], at);
        misfits.push(keyed(why, `why:${k}`));
        // A block of attributes of any name, such as an entity, has them
        // as its own; any other does not take them
        lines.push(
          shape.free
            ? [...attributeName(v, typeName, k), keyed(wrap, `s:${k}`)]
            : [h("span", { className: "blk-words blk-unknown", title: `${owner} takes no \`${k}\` here`, key: "w" }, `${k}? `), keyed(wrap, `s:${k}`)],
        );
      }
    }
    // A block of attributes of any name takes another by its name
    if (shape.free) {
      lines.push([newAttribute(v, owner, at)]);
    }
    if (!lines.length) {
      lines.push([]);
    }
    // What else it may say, from its ⋯, at the end of its last line
    const offered = fields.filter((f) => !wanted(f.key));
    if (offered.length) {
      lines.at(-1).push(more(v, owner, offered, at));
    }
    return [
      ...lines.map((l, i) => {
        if (i > 0) {
          return fieldLine(l, `l${i}`);
        }
        // A first line with a tag at its start, or the tools of a block in a stack, is the block's head, free of the columns
        return head || lead.length ? lineOf(head, "blk-line blk-first", [...lead, ...l, ...(extra ?? [])]) : fieldLine([...l, ...(extra ?? [])], "first", "blk-line blk-first");
      }),
      ...misfits,
    ];
  };

  /** A new attribute of a block which takes any, e.g. an entity's `LIF = 5`. */
  const newAttribute = (v, owner, at) => {
    const { edit } = v;
    const keyId = `new:${at.join(".")}:key`;
    const valueId = `new:${at.join(".")}:value`;
    const key = typedOf(v, keyId, "");
    const value = typedOf(v, valueId, "");
    return h(
      "form",
      {
        className: "blk-add",
        key: "new",
        onsubmit: (event) => {
          event.preventDefault();
          if (key.trim() && value.trim()) {
            writing(v, [keyId, valueId], () => edit({ edit: "add_attribute", at, key: key.trim(), value }));
          }
        },
      },
      h("span", { className: "sock s-any" }, hnamed(slotField(v, keyId, { placeholder: "name", pattern: "[A-Za-z_][A-Za-z0-9_]*" }), `Name of a new attribute of ${owner}`)),
      h("span", { className: "blk-words" }, " = "),
      h("span", { className: "sock s-any" }, hnamed(slotField(v, valueId, { placeholder: "value" }), `Value of a new attribute of ${owner}`)),
      hnamed(h("button", { type: "submit", className: "blk-plus" }, "+"), `Add the attribute to ${owner}`),
    );
  };

  /** A block's ⋯: what else it may say, each added as an empty socket. */
  const more = (v, owner, offered, at) =>
    keyed(
      hnamed(
        h(
          "select",
          {
            className: "blk-more",
            title: "Say more",
            value: "",
            onchange: (event) => {
              const f = offered.find((x) => x.key === event.target.value);
              event.target.value = "";
              if (f) {
                v.adding.add(`${at.join(".")}:${f.key}`);
                v.focus = `${owner}.${f.key}`;
                draw(v);
              }
            },
          },
          h("option", { value: "", key: "" }, "⋯"),
          ...offered.map((f) => h("option", { value: f.key, title: f.help, key: f.key }, f.label ?? `${f.key}: ${f.help}`)),
        ),
        `Add to ${owner}`,
      ),
      "more",
    );

  /** What a choice of fields or blocks lacks, or has too many of. */
  const choiceProblems = (shape, has) =>
    shape.choices
      .map((c) => {
        const written = c.of.filter((k) => has(k));
        if (written.length === 0) {
          return `It needs ${c.of.map((k) => `\`${k}\``).join(" or ")}.`;
        }
        if (c.at_most_one && written.length > 1) {
          return `It takes ${c.of.map((k) => `\`${k}\``).join(" or ")}, not both.`;
        }
        return null;
      })
      .filter(Boolean);

  const choiceNote = (shape, e) => {
    const has = (k) => e.body.some((x) => (x.kind === "block" ? x.ident : x.key) === k);
    const said = choiceProblems(shape, has);
    return said.length ? h("p", { className: "blk-choice", key: "choice" }, ...said) : null;
  };

  /**
   * The head of a block in a stack, such as an effect or a creature: its
   * first line takes the focus, and moves it with Alt+↑ and Alt+↓, or takes
   * it out with Delete; its tools show on hover and focus. Gives what
   * `lineOf` adds to the line.
   */
  const stackHead = (v, what, at, i, count, words = what) => {
    const { edit } = v;
    const id = `head.${at.join(".")}`;
    const tools = h(
      "span",
      { className: "blk-tools", key: "tools" },
      i > 0 ? hnamed(hbutton("↑", () => edit({ edit: "move", at, by: -1 })), `Move ${what} up`) : null,
      i < count - 1 ? hnamed(hbutton("↓", () => edit({ edit: "move", at, by: 1 })), `Move ${what} down`) : null,
      hnamed(hbutton("×", () => remove(v, what, at, words)), `Remove ${what}`),
    );
    return {
      props: {
        className: "blk-head",
        tabIndex: 0,
        "data-blk": id,
        ref: focusRef(v, id),
        onkeydown: (event) => {
          if (event.target !== event.currentTarget) {
            return;
          }
          if (event.key === "Delete") {
            event.preventDefault();
            remove(v, what, at, words);
            return;
          }
          if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) {
            return;
          }
          const by = event.key === "ArrowUp" ? -1 : 1;
          if (i + by < 0 || i + by >= count) {
            return;
          }
          event.preventDefault();
          // Keep the focus on the block, now at its new place
          v.focus = `head.${[...at.slice(0, -1), at.at(-1) + by].join(".")}`;
          if (!edit({ edit: "move", at, by })) {
            v.focus = null;
          }
        },
      },
      after: tools,
    };
  };

  /** What a block is called to its reader: its name or its label where it has one, else what it is (the key is for the program). */
  const wordsOf = (e, what) => textOf(e, "name") ?? textOf(e, "label") ?? what;

  const remove = async (v, what, at, words = what) => {
    const { edit } = v;
    if (await ask("It goes from the file. Undo brings it back.", "Take it out", "Cancel", { title: `Take ${words} out?`, danger: true })) {
      edit({ edit: "remove", at });
    }
  };

  /** The × at the end of a top-level block's head row, always shown, quietly:
   * it asks as a nested block's does, and Undo brings the block back, with
   * its comment. */
  const topRemove = (v, what, at, words = what) => hnamed(hbutton("×", () => remove(v, what, at, words), "blk-x"), `Remove ${what}`);

  /** What a block touches, from the graph: tags, each by its wire. */
  const touchTags = (touches) =>
    uniqueKeys(touches.map((t) => `${t.wire} ${t.name}`)).map((key, n) => {
      const t = touches[n];
      return h("span", { className: `blk-touch k-${t.kind}`, title: `${t.out ? "It" : "It is"} ${t.wire} ${t.name}`, key: `touch:${key}` }, `${t.wire} ${t.name.split(".").pop()}`);
    });

  /** A comment written above a block, as a note at its top, under its title. */
  const note = (e) => (e.comment ? h("p", { className: "blk-note", key: "note" }, e.comment) : null);

  /** A top-level block's lines, its first its title, with its note under that. */
  const noted = (e, [title, ...rest]) => [title, note(e), ...rest];

  /** What a block in a file is, by its place and what it is, to key it by. */
  const bkey = (x, at) => `${at.join(".")}:${x.ident ?? x.key}:${(x.labels ?? []).join("/")}`;

  /** A `let`, or a block of values by name: a line for each, `name = value`. */
  const freeBlock = (v, owner, e, at, i, count) => {
    const { edit } = v;
    const what = `${e.ident} of ${owner}`;
    const lines = e.body.map((a, j) => {
      if (a.kind !== "attribute") {
        return keyed(textBlock(v, a, [...at, j]), bkey(a, [...at, j]));
      }
      const { wrap, why } = socket(v, what, null, a, [...at, j], at);
      return h(
        "div",
        { className: "blk-line blk-field", key: bkey(a, [...at, j]) },
        h("span", { className: "blk-label" }, h("span", { className: "blk-words blk-name" }, a.key)),
        h("span", { className: "blk-rest" }, h("span", { className: "blk-words" }, " = "), wrap, why),
      );
    });
    const keyId = `new:${at.join(".")}:key`;
    const valueId = `new:${at.join(".")}:value`;
    const newKey = typedOf(v, keyId, "");
    const newValue = typedOf(v, valueId, "");
    const first = lineOf(stackHead(v, what, at, i, count), "blk-line blk-first", [h("span", { className: "blk-words", key: "ident" }, e.ident)]);
    const add = h(
      "form",
      {
        className: "blk-line blk-add",
        key: "add",
        onsubmit: (event) => {
          event.preventDefault();
          if (newKey.trim() && newValue.trim()) {
            writing(v, [keyId, valueId], () => edit({ edit: "add_attribute", at, key: newKey.trim(), value: newValue }));
          }
        },
      },
      h("span", { className: "sock s-any" }, hnamed(slotField(v, keyId, { placeholder: "name" }), `Name of a new value in ${what}`)),
      h("span", { className: "blk-words" }, " = "),
      h("span", { className: "sock s-any" }, hnamed(slotField(v, valueId, { placeholder: "value" }), `New value in ${what}`)),
      hnamed(h("button", { type: "submit", className: "blk-plus" }, "+"), `Add the value to ${what}`),
    );
    return h("div", { className: "blk k-function blk-stack blk-grid" }, first, ...lines, add);
  };

  /**
   * An `emit`'s `args`, with a slot for each value the event takes, by
   * its label, its options to choose from and its default shown: no
   * value is typed from the game's file. Any other value written is
   * kept as it is, by its name.
   */
  const argsBlock = (v, owner, e, at, i, count, event) => {
    const info = v.known.event_params?.[event.replace(/^event\./, "")];
    if (!info) {
      return freeBlock(v, owner, e, at, i, count);
    }
    const what = `args of ${owner}`;
    const row = (name, label, x, j, field) => {
      const { wrap, why } = socket(v, what, field, x, x ? [...at, j] : null, at);
      return h(
        "div",
        { className: "blk-line blk-field", key: `arg:${name}` },
        h("span", { className: "blk-label" }, h("span", { className: "blk-words blk-name", title: name }, `${label} `)),
        h("span", { className: "blk-rest" }, h("span", { className: "blk-words" }, " = "), wrap, why),
      );
    };
    const slots = info.params.map((p) => {
      const j = e.body.findIndex((x) => x.kind === "attribute" && x.key === p.name);
      const text = [p.default, ...(p.options ?? [])].some((x) => x?.startsWith('"'));
      const unquoted = (x) => (text ? Editor.unquoted(x) ?? x : x);
      const field = {
        key: p.name,
        value: text ? "text" : "any",
        need: p.default == null ? "required" : "optional",
        options: p.options?.map(unquoted),
        help: p.default == null ? "" : `Left out, it is ${unquoted(p.default)}`,
        // Its default, where it is left out
        placeholder: p.default == null ? undefined : `default ${unquoted(p.default)}`,
      };
      return row(p.name, p.label ?? p.name, e.body[j], j, field);
    });
    const others = e.body.flatMap((x, j) => (x.kind === "attribute" && !info.params.some((p) => p.name === x.key) ? [row(x.key, x.key, x, j, null)] : []));
    const first = lineOf(stackHead(v, what, at, i, count), "blk-line blk-first", [h("span", { className: "blk-words", key: "args" }, "args")]);
    return h("div", { className: "blk k-function blk-stack blk-grid" }, first, ...slots, ...others);
  };

  /** An effect: by its sentence, or a call or effect with no shape, by its attributes. */
  const effectBlock = (v, owner, e, at, i, count, ruleTouches) => {
    const kind = e.labels[0] ?? "?";
    const shape = effectShape(v, e);
    const what = `effect ${kind} of ${owner}`;
    const head = stackHead(v, what, at, i, count);
    // The wires this effect wrote, by its line
    const touches = ruleTouches.filter((t) => t.lines.includes(e.line));
    const inner = e.body.filter((x) => x.kind === "block");
    let body;
    if (shape) {
      body = sentence(v, shape, what, e, at, "rule", touchTags(touches), { head });
    } else {
      // A procedure's call: its name, then each value it is given
      const first = lineOf(head, "blk-line blk-first", [h("span", { className: "blk-words", key: "kind" }, kind), e.labels[1] ? h("span", { className: "blk-words blk-name", key: "label" }, ` ${e.labels[1]}`) : null, ...touchTags(touches)]);
      body = [
        first,
        ...e.body.flatMap((x, j) => {
          if (x.kind !== "attribute") {
            return [];
          }
          const { wrap, why } = socket(v, what, null, x, [...at, j], at);
          return [fieldLine([h("span", { className: "blk-words" }, `${x.key} `), wrap, why], bkey(x, [...at, j]))];
        }),
      ];
    }
    const event = kind === "emit" ? e.body.find((x) => x.kind === "attribute" && x.key === "event")?.value : null;
    const nested = e.body.map((x, j) => {
      if (x.kind !== "block") {
        return null;
      }
      const here = [...at, j];
      if (!shape) {
        return keyed(textBlock(v, x, here), bkey(x, here));
      }
      return keyed(event && x.ident === "args" ? argsBlock(v, what, x, here, j, e.body.length, event) : freeBlock(v, what, x, here, j, e.body.length), bkey(x, here));
    });
    const adders = shape ? childAdders(v, shape, what, at, (k) => e.body.some((x) => x.kind === "block" && x.ident === k)) : [];
    return hnamed(
      h(
        "div",
        { className: `blk k-${shape ? COLOUR[shape.group] : "procedure"} blk-stack blk-grid`, title: shape?.help ?? `A call to the procedure ${kind}`, role: "group" },
        ...body,
        ...nested,
        ...adders,
        shape ? choiceNote(shape, e) : null,
        problemsAt(v, e, inner),
      ),
      what,
    );
  };

  /** The empty slot at the foot of a stack, to add an effect to: each shape, or a call by its name. */
  const effectSlot = (v, owner, at) => {
    const { edit } = v;
    return hnamed(
      h(
        "select",
        {
          className: "blk-slot",
          value: "",
          key: "effect-slot",
          onchange: (event) => {
            let kind = event.target.value;
            event.target.value = "";
            if (kind === "*") {
              kind = (prompt("The procedure's name, e.g. deal") ?? "").trim();
            }
            if (kind) {
              edit({ edit: "add_block", at, ident: "effect", labels: [kind] });
            }
          },
        },
        h("option", { value: "", key: "" }, "+ effect"),
        ...v.shapes.filter((s) => s.ident === "effect").map((s) => h("option", { value: s.kind, title: s.help, key: s.kind }, `${s.say.replace(/\[[^\]]*\]/g, "").replace(/\{([a-z_]+)\}/g, "( )").trim()}`)),
        h("option", { value: "*", key: "*" }, "a procedure, by its name…"),
      ),
      `Add an effect to ${owner}`,
    );
  };

  /**
   * Ways to add the blocks a shape may hold, but a rule's lets and
   * effects, which it adds itself: one which is named, such as a
   * creature, by a name, as many as it may have; one which is not, such
   * as `args`, by a button, while it has none, or always if it may have many, as a map's walls.
   */
  const childAdders = (v, shape, owner, at, has) => {
    const { edit } = v;
    return shape.children
      .filter((c) => c.ident !== "effect" && c.ident !== "let")
      .map((c) => {
        const labelled = c.shape && c.shape !== "effect" && byId(v, c.shape)?.labels.length;
        // What is added is in sight, if it goes in a fold
        const adding = () => AREA_KINDS[c.ident] && v.unfolded.add(areasKey(c.ident, owner));
        if (!labelled) {
          const add = () => {
            adding();
            return edit({ edit: "add_block", at, ident: c.ident, labels: [] });
          };
          return has(c.ident) && !c.many ? null : keyed(hnamed(hbutton(`+ ${c.ident}`, add, "blk-slot in-block"), `Add ${c.ident} to ${owner}`), `add:${c.ident}`);
        }
        if (has(c.ident) && !c.many) {
          return null;
        }
        const id = `new:${at.join(".")}:${c.ident}`;
        const typed = typedOf(v, id, "");
        return h(
          "form",
          {
            className: "blk-slot blk-slot-named",
            title: c.help,
            key: `add:${c.ident}`,
            onsubmit: (event) => {
              event.preventDefault();
              adding();
              writing(v, [id], () => edit({ edit: "add_block", at, ident: c.ident, labels: [typed.trim()] }));
            },
          },
          // The dashed slot says it adds; the + at its end is the one to press
          h("span", { className: "blk-words" }, `${c.ident} `),
          h("span", { className: "sock s-any" }, hnamed(slotField(v, id, { required: true, pattern: "[A-Za-z_][A-Za-z0-9_]*", placeholder: "name" }), `Name of a new ${c.ident} in ${owner}`)),
          hnamed(h("button", { type: "submit", className: "blk-plus" }, "+"), `Add the ${c.ident} to ${owner}`),
        );
      });
  };

  // The blocks of a map folded by kind, as they say where they are and
  // little else (see Grounds and terrain folded in MVP44.md)
  const AREA_KINDS = { ground: "Grounds", terrain: "Terrain", region: "Regions", wall: "Walls", entry: "Entries", trigger: "Ways on" };
  // What a block may hold and still be folded, by its kind: where it is,
  // and its name; every ground, terrain and entry is
  const FOLDS_HOLDING = {
    region: ["label", "cells", "area"],
    wall: ["points", "look"],
    trigger: ["label", "where", "on", "who", "repeat"],
  };
  const MOVE_HOLDS = ["entity", "to", "at"];
  const only = (x, keys) => x.body.every((y) => y.kind === "attribute" && keys.includes(y.key));

  /**
   * Whether a map's block goes in its kind's fold: every ground, terrain
   * and entry; a region which says only where it is, not one which says
   * who sees it; a wall which says only where it is and how it looks, not
   * one which stops only some things; and a trigger which is a way on, as
   * A way on makes one: those who stop there moved to another place, and
   * nothing else, no reminder, message or condition.
   */
  const folds = (x) => {
    if (!AREA_KINDS[x.ident]) {
      return false;
    }
    if (x.ident !== "trigger") {
      return !FOLDS_HOLDING[x.ident] || only(x, FOLDS_HOLDING[x.ident]);
    }
    const attributes = x.body.filter((y) => y.kind === "attribute");
    const effects = x.body.filter((y) => y.kind === "block");
    return (
      attributes.every((y) => FOLDS_HOLDING.trigger.includes(y.key)) &&
      effects.length > 0 &&
      effects.every((y) => y.ident === "effect" && y.labels[0] === "move" && only(y, MOVE_HOLDS) && y.body.some((z) => z.key === "to"))
    );
  };
  const areasKey = (ident, owner) => `areas ${ident} of ${owner}`;
  // How many of a fold's names its line says
  const AREA_NAMES = 4;

  /** What a block is called in its fold's line: its label, else its name
   * in words; an entry by where it is from, else where it is; a wall by
   * nothing, as it has no name. */
  const areaName = (x) => {
    const value = (key) => x.body.find((y) => y.kind === "attribute" && y.key === key)?.value.trim();
    if (x.ident === "wall") {
      return null;
    }
    if (x.ident === "entry") {
      const from = value("from");
      const at = value("at");
      const point = at && /^point\(\s*(\d+)\s*,\s*(\d+)\s*\)$/.exec(at);
      return from ? `from ${from.replace(/^entity\./, "").replace(/_/g, " ")}` : point ? `at ${point[1]}, ${point[2]}` : `at ${at ?? "?"}`;
    }
    const label = value("label");
    const text = label ? Editor.unquoted(label) : null;
    return text ?? (x.labels[0] ?? x.ident).replace(/_/g, " ");
  };

  /**
   * A map's blocks which say where things are, each kind folded into one
   * line, closed, "Grounds (8): murky water, earth, dug earth, reeds, …",
   * "Walls (19)", "Ways on (2): into the culvert, up to the temple", where the
   * first of the kind was, opening to its blocks; the rest as they are.
   * A fold says how many problems its blocks have, as they are hidden.
   * `rest` are the map's blocks, and `blocks` each drawn.
   */
  const foldAreas = (v, owner, rest, blocks) => {
    const shown = [];
    const kinds = new Map();
    rest.forEach(([x], k) => {
      if (!folds(x)) {
        shown.push(blocks[k]);
        return;
      }
      if (!kinds.has(x.ident)) {
        const kind = { ident: x.ident, items: [] };
        kinds.set(x.ident, kind);
        shown.push(kind);
      }
      kinds.get(x.ident).items.push([x, blocks[k]]);
    });
    const problems = problemsHere(v);
    return shown.map((n) => {
      if (!n?.items) {
        return n;
      }
      const { ident, items } = n;
      const what = areasKey(ident, owner);
      const names = items.map(([x]) => areaName(x)).filter((n) => n != null);
      const listed = names.length ? `: ${names.slice(0, AREA_NAMES).join(", ")}${names.length > AREA_NAMES ? ", …" : ""}` : "";
      const said = `${AREA_KINDS[ident]} (${items.length})${listed}`;
      const troubles = problems.filter((p) => items.some(([x]) => x.line <= p.line && p.line <= (x.end_line ?? x.line))).length;
      return h(
        "details",
        {
          className: "blk-areas",
          key: `areas:${ident}`,
          ref: opened(v.unfolded.has(what)),
          ontoggle: (event) => (event.target.open ? v.unfolded.add(what) : v.unfolded.delete(what)),
        },
        h(
          "summary",
          null,
          h("span", { className: "blk-words" }, said),
          troubles ? h("span", { className: "blk-areas-trouble" }, troubles === 1 ? " 1 problem" : ` ${troubles} problems`) : null,
        ),
        ...items.map(([, block]) => block),
      );
    });
  };

  /** A rule: a hat with its sentence, a mouth holding its lets and effects, and a foot. */
  const ruleBlock = (v, e, at, parent) => {
    const { goTo, edit } = v;
    const shape = byId(v, "rule");
    const name = parent ? `${parent.labels[0]}.${e.labels[0]}` : e.labels[0];
    const owner = `rule ${e.labels[0]}`;
    const touches = v.known.touches[`rule:${name}`] ?? [];
    const lets = [];
    const effects = [];
    e.body.forEach((x, j) => {
      if (x.kind === "block" && x.ident === "let") {
        lets.push([x, j]);
      } else if (x.kind === "block" && x.ident === "effect") {
        effects.push([x, j]);
      }
    });
    const others = e.body.map((x, j) => [x, j]).filter(([x]) => x.kind === "block" && x.ident !== "let" && x.ident !== "effect");
    const ruleWide = touches.filter((t) => !effects.some(([x]) => t.lines.includes(x.line)));
    const stack = [...lets, ...effects];
    const hat = sentence(v, shape, owner, e, at, parent?.ident ?? null, [keyed(hnamed(hbutton("Text", () => goTo(e.line), "blk-text-link"), `Go to ${owner} in the text`), "text"), parent ? null : keyed(topRemove(v, owner, at), "x")].filter(Boolean), {
      lead: [h("span", { className: "blk-name-tag", key: "tag" }, e.labels[0])],
    });
    return hnamed(
      h(
        "section",
        { className: "blk blk-c blk-rule k-rule", title: shape.help },
        h("div", { className: "blk-hat blk-grid", key: "hat" }, ...(parent ? hat : noted(e, hat))),
        h(
          "div",
          { className: "blk-mouth", key: "mouth" },
          ...lets.map(([x, j]) => keyed(freeBlock(v, owner, x, [...at, j], stack.findIndex(([y]) => y === x), stack.length), bkey(x, [...at, j]))),
          ...effects.map(([x, j], k) => keyed(effectBlock(v, owner, x, [...at, j], k, effects.length, touches), bkey(x, [...at, j]))),
          h("div", { className: "blk-slots", key: "slots" }, effectSlot(v, owner, at), hnamed(hbutton("+ let", () => edit({ edit: "add_block", at, ident: "let", labels: [] }), "blk-slot"), `Add a let to ${owner}`)),
        ),
        h("div", { className: "blk-foot", key: "foot" }, ...touchTags(ruleWide), choiceNote(shape, e)),
        ...others.map(([x, j]) => keyed(textBlock(v, x, [...at, j]), bkey(x, [...at, j]))),
        problemsAt(v, e, e.body.filter((x) => x.kind === "block" && x.ident === "effect")),
      ),
      owner,
    );
  };

  /**
   * A block drawn by its shape, which is not a rule: its sentence, then
   * the blocks it holds in its mouth, each by its own shape if it has
   * one, e.g. an encounter and its creatures. `parent` gives the touches
   * of the block it is in, of which it has those its lines wrote; at the
   * top, it has its own node's. `inside`, for one held by another entity,
   * gives what goes at the head of its line.
   */
  const shapedBlock = (v, e, at, parent, i, count, held = null, inside = null) => {
    const { goTo, edit } = v;
    const shape = shapeOf(v, e, parent?.shape ?? null);
    const label = e.labels[0] ?? "";
    const owner = `${[e.ident, label].filter(Boolean).join(" ")}${parent ? ` of ${parent.owner}` : ""}`;
    const all = parent ? parent.touches.filter((t) => t.lines.includes(e.line)) : v.known.touches[`${e.ident}:${label}`] ?? [];
    const inner = e.body.map((x, j) => [x, j]).filter(([x]) => x.kind === "block");
    // Its tags are those none of the blocks it holds wrote
    const own = all.filter((t) => !inner.some(([x]) => t.lines.includes(x.line)));
    const takes = (x) => shape.children.find((c) => c.ident === x.ident);
    // Lets and effects, stacked as a rule's are
    const lets = inner.filter(([x]) => takes(x)?.shape === "let");
    const effects = inner.filter(([x]) => takes(x)?.shape === "effect");
    const stack = [...lets, ...effects];
    const unstacked = inner.filter(([x]) => !stack.some(([y]) => y === x));
    const drawn = unstacked
      .map(([x, j], k, rest) => {
        const here = [...at, j];
        const child = takes(x);
        let block;
        if (child?.shape === "rule") {
          block = ruleBlock(v, x, here, e);
        } else if (x.ident === "choices" && e.ident === "entity" && !parent && shapeOf(v, x, shape)) {
          block = choicesBlock(v, x, here, e, { owner, ident: e.ident, touches: all, shape }, k, rest.length);
        } else if (shapeOf(v, x, shape)) {
          block = shapedBlock(v, x, here, { owner, ident: e.ident, touches: all, shape }, k, rest.length);
        } else {
          block = child ? freeBlock(v, owner, x, here, k, rest.length) : textBlock(v, x, here);
        }
        return keyed(block, bkey(x, here));
      });
    const nested = e.ident === "map" && !parent ? foldAreas(v, owner, unstacked, drawn) : drawn;
    const has = (k) => e.body.some((x) => (x.kind === "block" ? x.ident : x.key) === k);
    const extra = [...touchTags(own), parent ? null : keyed(hnamed(hbutton("Text", () => goTo(e.line), "blk-text-link"), `Go to ${owner} in the text`), "text"), parent ? null : keyed(topRemove(v, owner, at, wordsOf(e, owner)), "x")].filter(Boolean);
    const typeName = entityTypeOf(v, e);
    const head = parent ? stackHead(v, owner, at, i, count, wordsOf(e, owner)) : null;
    const lead = inside?.lead ?? [];
    // With a name, it is the block's title, with what it is and its id
    const title = shape.fields.some((f) => f.key === "name") ? titleLine(v, shape, owner, e, at, parent ? parent.ident : null, extra, head, lead) : null;
    const lines = title
      ? [title.line, ...title.whys, ...sentence(v, shape, owner, e, at, parent ? parent.ident : null, [], { skip: title.skip, typeName, titled: true })]
      : sentence(v, shape, owner, e, at, parent ? parent.ident : null, extra, {
          typeName,
          head,
          lead: [...lead, ...(label ? [h("span", { className: "blk-name-tag", key: "label" }, label)] : [])],
        });
    // A thing of a type, an entity or what makes one, in the colour of
    // its sort; not what only names one, such as an encounter's creature
    const look = typeName && shape.fields.some((f) => f.key === "type") ? lookOf(v, typeName) : null;
    const holdsEffects = shape.children.some((c) => c.shape === "effect");
    const holdsLets = shape.children.some((c) => c.shape === "let");
    const mouth = shape.children.length;
    const stacked = Boolean(parent || inside);
    return hnamed(
      h(
        parent ? "div" : "section",
        { className: `blk k-${look ?? COLOUR[shape.group] ?? "definition"}${mouth || held ? " blk-c" : ""}${stacked ? " blk-stack" : ""}`, title: shape.help, role: parent ? "group" : undefined, "data-line": parent ? String(e.line) : undefined },
        h("div", { className: parent ? "blk-top blk-grid" : "blk-top blk-cap blk-grid", key: "top" }, ...(parent ? lines : noted(e, lines))),
        mouth
          ? h(
              "div",
              { className: "blk-mouth", key: "mouth" },
              ...nested,
              ...lets.map(([x, j]) => keyed(freeBlock(v, owner, x, [...at, j], stack.findIndex(([y]) => y === x), stack.length), bkey(x, [...at, j]))),
              ...effects.map(([x, j], k) => keyed(effectBlock(v, owner, x, [...at, j], k, effects.length, all), bkey(x, [...at, j]))),
              h(
                "div",
                { className: "blk-slots", key: "slots" },
                holdsEffects ? effectSlot(v, owner, at) : null,
                holdsLets ? hnamed(hbutton("+ let", () => edit({ edit: "add_block", at, ident: "let", labels: [] }), "blk-slot"), `Add a let to ${owner}`) : null,
                ...childAdders(v, shape, owner, at, has),
              ),
            )
          : null,
        held,
        mouth || held ? h("div", { className: "blk-foot", key: "foot" }, choiceNote(shape, e)) : choiceNote(shape, e),
        problemsAt(v, e, inner.map(([x]) => x)),
      ),
      owner,
    );
  };

  /** The design's characters made by choices, by key, each with its name
   * and what it is in a line, from its party: read once for each text of
   * the file, and drawn again when it comes. */
  const madeSummaries = (v) => {
    if (v.made.text === v.text || v.made.fetching) {
      return v.made.lines;
    }
    v.made.fetching = v
      .api(`/designs/${v.id()}/characters`)
      .then((party) => {
        v.made.lines = new Map((party.party ?? []).filter((m) => m.made).map((m) => [m.entity, { name: m.name, summary: m.summary }]));
      })
      .catch(() => {
        v.made.lines = new Map();
      })
      .finally(() => {
        v.made.text = v.text;
        v.made.fetching = null;
        draw(v);
      });
    return v.made.lines;
  };

  /** A character's `choices`, folded to what it is (see Characters made by choices in docs/dsl/scenarios.md): "Made by the character maker:
   * Fighter 3, human soldier", with Edit in the character maker; its steps
   * open as blocks below. */
  const choicesBlock = (v, x, at, entity, parent, k, count) => {
    const { unfolded, editCharacter } = v;
    const key = entity.labels[0] ?? "";
    const what = `choices of entity ${key}`;
    const made = madeSummaries(v).get(key);
    const line = made?.summary ?? made?.name;
    const name = made?.name ?? key;
    return h(
      "div",
      { className: "blk-choices-fold" },
      h(
        "details",
        { className: "blk-choices", key: "choices", ref: opened(unfolded.has(what)), ontoggle: (event) => (event.target.open ? unfolded.add(what) : unfolded.delete(what)) },
        h(
          "summary",
          null,
          h("span", { className: "blk-words" }, line ? `Made by the character maker: ${line}` : "Made by the character maker"),
          h("span", { className: "blk-hint" }, " its steps"),
        ),
        shapedBlock(v, x, at, parent, k, count),
      ),
      editCharacter ? hnamed(hbutton("Edit in the character maker", () => editCharacter(key), "blk-slot"), `Edit ${name} in the character maker`) : null,
    );
  };

  /** The text of a block, highlighted as the graph shows it, in a `pre`
   * the graph fills, kept while the text is the same, so it is not made
   * again each time the blocks are drawn. */
  const sourceOf = (v, at, lines) => {
    const id = `source:${at.join(".")}:${lines}`;
    v.used.add(id);
    let pre = v.sources.get(id);
    if (!pre) {
      pre = document.createElement("pre");
      pre.className = "graph-source blk-source";
      pre.append(GraphView.highlight(lines));
      v.sources.set(id, pre);
    }
    return pre;
  };

  /** A block with no shape: grey, folded, its text highlighted as the graph shows it. */
  const textBlock = (v, e, at) => {
    const { goTo } = v;
    const lines = v.text.split("\n").slice(e.line - 1, e.end_line).join("\n");
    const what = e.kind === "block" ? [e.ident, ...e.labels.map((l) => `"${l}"`)].join(" ") : e.key;
    return h(
      "details",
      { className: "blk blk-text k-definition", "data-at": at.join(".") },
      h("summary", null, h("span", { className: "blk-words" }, what), h("span", { className: "blk-hint" }, ` line ${e.line}, as text`)),
      h(Dom, { node: sourceOf(v, at, lines) }),
      hnamed(hbutton("Change it in the text", () => goTo(e.line), "blk-text-link"), `Go to ${what} in the text`),
      at.length === 1 ? topRemove(v, what, at, wordsOf(e, what)) : null,
      problemsAt(v, e, []),
    );
  };

  /** A status, framing its own rules; the rest of it as text. */
  const statusFrame = (v, e, at) => {
    const { goTo } = v;
    const rules = e.body.map((x, j) => [x, j]).filter(([x]) => x.kind === "block" && x.ident === "rule");
    if (!rules.length) {
      return textBlock(v, e, at);
    }
    return hnamed(
      h(
        "section",
        { className: "blk blk-c k-status" },
        h(
          "div",
          { className: "blk-top blk-cap" },
          h(
            "div",
            { className: "blk-line blk-first" },
            h("span", { className: "blk-words" }, "status"),
            h("span", { className: "blk-name-tag" }, e.labels[0]),
            hnamed(hbutton("Text", () => goTo(e.line), "blk-text-link"), `Go to status ${e.labels[0]} in the text`),
            topRemove(v, `status ${e.labels[0]}`, at),
          ),
          note(e),
        ),
        h("div", { className: "blk-mouth" }, ...rules.map(([x, j]) => keyed(ruleBlock(v, x, [...at, j], e), bkey(x, [...at, j])))),
        h("div", { className: "blk-foot" }),
      ),
      `status ${e.labels[0]}`,
    );
  };

  /**
   * The kinds of block a file may have at its top, from the shapes, e.g.
   * a rule or an encounter. A kind with no shape yet is added in the
   * text.
   */
  const topKinds = (v) => v.shapes.filter((s) => s.top);

  /** The slot at the foot of the canvas: a new block of a kind, by its name. */
  const newBlock = (v) => {
    const { recipe, recipes, encounterWizard, edit } = v;
    const kinds = topKinds(v);
    // The game's recipes after the kinds, each a feature made by a few
    // questions, e.g. "A trap…" (see Recipes in the workshop in docs/page/gm-screen.md)
    const offered = recipe ? recipes() : [];
    // The game's recipes first, as a GM thinks in features; then the kinds
    // a scenario most often has; the rest of the language's under More
    const common = ["entity", "encounter", "map", "rule", "ending"];
    const kindOption = (s) => h("option", { value: s.ident, title: s.help, key: s.ident }, s.ident);
    const firstKinds = common.map((c) => kinds.find((s) => s.ident === c)).filter(Boolean);
    const moreKinds = kinds.filter((s) => !common.includes(s.ident));
    // As chosen at first, a recipe where the game has one; as it was
    // chosen, while it is still offered
    const values = [...offered.map((r) => `recipe:${r.name}`), ...firstKinds.map((s) => s.ident), ...moreKinds.map((s) => s.ident)];
    const chosen = values.includes(v.newKind) ? v.newKind : values[0];
    const r = chosen?.startsWith("recipe:") ? offered.find((x) => `recipe:${x.name}` === chosen) : null;
    const help = r ? r.help ?? "" : kinds.find((s) => s.ident === chosen)?.help ?? "";
    // A recipe's name is words, and may be given in its questions
    const id = "new:block";
    const typed = typedOf(v, id, "");
    return h(
      "form",
      {
        className: "blk-slot blk-slot-named blk-new-block",
        key: "new-block",
        title: "A new block of the kind chosen, or a feature of the game's made by a recipe",
        onsubmit: (event) => {
          event.preventDefault();
          const name = typed.trim();
          v.newKind = null;
          v.typed.delete(id);
          // An encounter is made by its wizard, which writes nothing until it is done
          if (chosen === "encounter" && encounterWizard) {
            encounterWizard(name);
          } else if (r) {
            recipe(r.name, name, v.path);
          } else {
            edit({ edit: "add_block", at: [], ident: chosen, labels: [name] });
          }
          draw(v);
        },
      },
      h("span", { className: "blk-words" }, "New "),
      // A choice which looks like one, with its arrow, not the ⋯ bubble
      hnamed(
        h(
          "select",
          {
            className: "blk-kind",
            value: chosen,
            onchange: (event) => {
              v.newKind = event.target.value;
              draw(v);
            },
          },
          offered.length ? h("optgroup", { label: "Recipes", key: "recipes" }, ...offered.map((x) => h("option", { value: `recipe:${x.name}`, title: x.help ?? "", key: x.name }, `${x.label}…`))) : null,
          h("optgroup", { label: "Blocks", key: "blocks" }, ...firstKinds.map(kindOption)),
          moreKinds.length ? h("optgroup", { label: "More kinds", key: "more" }, ...moreKinds.map(kindOption)) : null,
        ),
        "Kind of a new block",
      ),
      h("span", { className: "blk-words" }, " called "),
      h(
        "span",
        { className: "sock s-any" },
        hnamed(slotField(v, id, { required: !r, pattern: r ? ".*" : "[A-Za-z_][A-Za-z0-9_]*", placeholder: r ? "its name" : "name" }), "Name of a new block"),
      ),
      hnamed(h("button", { type: "submit", className: "blk-plus" }, "Add"), "Add the block"),
      h("span", { className: "blk-hint" }, help),
    );
  };

  /**
   * What a block is, for its tab: an entity, or what makes one, by its
   * sort, as its colour is, e.g. "Monster"; any other by its type, e.g.
   * "Rule". Each with the colour of its blocks. The name is not made plural
   * (the language has no plural for a kind, and a machine one says "Mouses"):
   * the tab says it with its count, "Mouse 3".
   */
  const groupOf = (v, e) => {
    if (e.kind !== "block") {
      return { key: "other", label: "Other", colour: "definition" };
    }
    const shape = e.ident === "rule" ? byId(v, "rule") : shapeOf(v, e, null);
    const typeName = entityTypeOf(v, e);
    const sort = typeName && shape?.fields.some((f) => f.key === "type") ? v.known.types?.[typeName] : null;
    if (sort) {
      return { key: `sort.${sort.looks_like}`, label: words(sort.looks_like), colour: lookOf(v, typeName) };
    }
    return { key: `type.${e.ident}`, label: words(e.ident), colour: COLOUR[shape?.group] ?? "definition" };
  };

  const words = (name) => {
    const said = name.replace(/_/g, " ");
    return said.charAt(0).toUpperCase() + said.slice(1);
  };

  /** The tabs of a long file: All, then each sort of block in the order they first come, with how many. */
  const groupsOf = (v, elements) => {
    const groups = [];
    for (const e of elements) {
      const g = groupOf(v, e);
      const had = groups.find((x) => x.key === g.key);
      if (had) {
        had.count += 1;
      } else {
        groups.push({ ...g, count: 1 });
      }
    }
    // With too many tabs, the sorts of entity there is only one of go
    // together, so the bar is short; the rest of a file's kinds keep theirs
    const few = groups.length + 1 > TABS_AT_MOST ? groups.filter((g) => g.count === 1 && g.key.startsWith("sort.")) : [];
    const kept = groups.filter((g) => !few.includes(g));
    if (few.length) {
      kept.push({ key: OTHER_SORTS, label: "Other things", colour: null, count: few.length, holds: few.map((g) => g.key) });
    }
    return [{ key: "all", label: "All", colour: null, count: elements.length }, ...kept];
  };

  const OTHER_SORTS = "sort.*";

  // How many tabs a long file's bar may have before sorts of one go together
  const TABS_AT_MOST = 9;

  /** The tab a block is under: its own sort's, or Other things. */
  const tabOf = (v, e, groups) => {
    const key = groupOf(v, e).key;
    return groups.some((g) => g.key === key) ? key : OTHER_SORTS;
  };

  /** The tabs, as a tab list: chosen by a press, or by the arrow keys, Home and End. */
  const tabBar = (v, groups, chosen) => {
    const { tabs } = v;
    const choose = (key) => {
      tabs.set(v.path, key);
      // The one chosen has the focus, as the arrow keys move it
      v.focus = `tab.${key}`;
      draw(v);
    };
    return hnamed(
      h(
        "div",
        { className: "blk-tabs", role: "tablist", key: "tabs" },
        ...groups.map((g, n) =>
          h(
            "button",
            {
              type: "button",
              key: g.key,
              className: `blk-tab ${g.colour ? `k-${g.colour}` : "blk-tab-plain"}`,
              role: "tab",
              "aria-selected": String(g.key === chosen),
              tabIndex: g.key === chosen ? 0 : -1,
              "data-blk": `tab.${g.key}`,
              ref: focusRef(v, `tab.${g.key}`),
              onclick: () => choose(g.key),
              onkeydown: (event) => {
                const to = { ArrowRight: n + 1, ArrowLeft: n - 1, Home: 0, End: groups.length - 1 }[event.key];
                if (to === undefined) {
                  return;
                }
                event.preventDefault();
                choose(groups[(to + groups.length) % groups.length].key);
              },
            },
            `${g.label} ${g.count}`,
          ),
        ),
      ),
      `Blocks of ${v.path}`,
    );
  };

  /** Find, by name or id, among the blocks of the tab chosen. */
  const findBox = (v) => {
    const { finds } = v;
    return hnamed(
      h("input", {
        type: "search",
        key: "find",
        value: finds.get(v.path) ?? "",
        autocomplete: "off",
        spellcheck: false,
        placeholder: "Find by name",
        className: "blk-find",
        "data-blk": "find",
        oninput: (event) => {
          finds.set(v.path, event.target.value);
          draw(v);
        },
      }),
      `Find blocks of ${v.path} by name`,
    );
  };

  const foldKey = (e) => [e.ident, ...e.labels].join(" ");

  /**
   * What a block at the top of the canvas takes, to be found there: its
   * place in the file, marked a moment if gone to, and scrolled to if just
   * gone to. `className` is what it already has, `ref` the ref it has.
   */
  const onTop = (top, className, ref) => ({
    ...top?.props,
    // Marked still, though drawn again as the design is kept and checked
    className: `${className}${top?.found ? " blk-found" : ""}`,
    ref: both(ref, top?.props.ref),
  });

  /** A block folded to one line in a long file: its type and name, to open. */
  const folded = (v, e, holds, inside, top) => {
    const { unfolded } = v;
    const shape = e.ident === "rule" ? byId(v, "rule") : shapeOf(v, e, null);
    const what = foldKey(e);
    // By its name, if it has one, or else what it is made from, e.g. a
    // class's "Fighter"; then what it is and its id
    const made = e.body.find((x) => x.kind === "attribute" && x.key === "definition")?.value?.trim().replace(/^definition\./, "");
    const name = textOf(e, "name") ?? (made && /^\w+$/.test(made) ? words(made) : null);
    const typeName = entityTypeOf(v, e);
    const sort = typeName && lookOf(v, typeName) && shape?.fields.some((f) => f.key === "type") ? lookOf(v, typeName) : null;
    const id = `folded.${what}`;
    return hnamed(
      h(
        "button",
        {
          type: "button",
          // Stacked in its holder, as an encounter's creatures are
          ...onTop(top, `blk blk-folded k-${sort ?? COLOUR[shape?.group] ?? "definition"}${inside ? " blk-stack" : ""}`, focusRef(v, id)),
          "aria-expanded": "false",
          "data-blk": id,
          onclick: () => {
            unfolded.add(what);
            v.focus = `fold.${what}`;
            draw(v);
          },
        },
        ...(inside ? [inside.tag] : []),
        name ? h("span", { className: "blk-words blk-title-text", key: "name" }, `${name}, `) : h("span", { className: "blk-words", key: "ident" }, `${e.ident} `),
        name && typeName ? h("span", { className: "blk-words", key: "type" }, `${typeName}:`) : null,
        e.labels[0] ? h("span", { className: "blk-name-tag", key: "tag" }, e.labels[0]) : null,
        holds ? h("span", { className: "blk-words", key: "holds" }, `, and ${holds} ${holds === 1 ? "thing" : "things"}`) : null,
        h("span", { className: "blk-hint", key: "line" }, ` line ${e.line} ▸`),
      ),
      `Open ${what}`,
    );
  };

  /**
   * Who holds each entity of the file, by their places in it: an entity
   * whose `location` is another of the file's entities, by its name,
   * e.g. Brannoc's sword, `location = brannoc`. One in a loop of holders
   * is held by none, as is one whose `location` is worked out.
   */
  const holdersOf = (elements) => {
    const entityAt = new Map();
    for (const [i, e] of elements.entries()) {
      if (e.kind === "block" && e.ident === "entity" && e.labels[0]) {
        entityAt.set(e.labels[0], i);
      }
    }
    const holderOf = new Map();
    for (const [name, i] of entityAt) {
      const where = elements[i].body.find((x) => x.kind === "attribute" && x.key === "location")?.value?.trim().replace(/^entity\./, "");
      if (where && where !== name && entityAt.has(where)) {
        holderOf.set(i, entityAt.get(where));
      }
    }
    for (const i of [...holderOf.keys()]) {
      const seen = new Set([i]);
      for (let j = holderOf.get(i); j !== undefined; j = holderOf.get(j)) {
        if (seen.has(j)) {
          holderOf.delete(i);
          break;
        }
        seen.add(j);
      }
    }
    return holderOf;
  };

  // How many things an entity may hold before they are drawn folded in it
  const HELD_FOLD_AFTER = 6;

  /**
   * What an entity holds, in a mouth of its block, under each `holder`
   * it is held by, e.g. Brannoc's "classes" and "pack", in the order
   * they are written; folded, if there are many.
   */
  const heldBlocks = (v, holder, held, script) => {
    const fold = held.length > HELD_FOLD_AFTER;
    const slots = new Map();
    for (const i of held) {
      const slot = textOf(v.structure.elements[i], "holder") ?? "";
      slots.set(slot, [...(slots.get(slot) ?? []), i]);
    }
    return hnamed(
      h(
        "div",
        { className: "blk-mouth blk-holds", role: "group", key: "holds" },
        ...[...slots].flatMap(([slot, all]) =>
          all.map((i) => keyed(script(v.structure.elements[i], i, fold, { tag: h("span", { className: "blk-holds-slot", title: `Held as ${slot || "nothing in particular"}`, key: "slot" }, slot ? words(slot) : "Held") }), bkey(v.structure.elements[i], [i]))),
        ),
      ),
      `What ${textOf(holder, "name") ?? holder.labels[0]} holds`,
    );
  };

  /** What a view of a file says where there are no blocks to draw. */
  const sayInstead = (v) => {
    if (v.error) {
      return h("p", { className: "said error" }, v.error);
    }
    if (!v.structure || v.structure.kind !== "hcl") {
      return h("p", { className: "hint" }, "Blocks show an HCL file's rules and encounters. This file is changed in the text or the structure.");
    }
    return v.fetched ? null : h("p", { className: "hint" }, "Loading what blocks are made of…");
  };

  /**
   * A block inside a top-level one, drawn alone as its holder draws it,
   * e.g. a map's trigger in the Encounters tab: `[i, j]`, the `j`th of
   * what the `i`th top-level block holds.
   */
  const heldAlone = (v, [i, j]) => {
    const top = v.structure.elements[i];
    const x = top?.kind === "block" ? top.body[j] : null;
    const shape = top ? shapeOf(v, top, null) : null;
    if (!x || x.kind !== "block" || !shape || !shapeOf(v, x, shape)) {
      return null;
    }
    const label = top.labels[0] ?? "";
    const parent = { owner: [top.ident, label].filter(Boolean).join(" "), ident: top.ident, touches: v.known.touches[`${top.ident}:${label}`] ?? [], shape };
    return keyed(h("div", { className: "blk-script" }, shapedBlock(v, x, [i, j], parent, 0, 1)), bkey(x, [i, j]));
  };

  /** The file as blocks on their canvas, described. */
  const canvas = (v) => {
    const { tabs, finds, unfolded } = v;
    // Blocks held by others, drawn alone
    if (v.only?.some(Array.isArray)) {
      return [pickLists(v), ...v.only.map((at) => (Array.isArray(at) ? heldAlone(v, at) : null)).filter(Boolean)];
    }
    // A long file is in tabs, by what each block is, and found by name;
    // not where a few of its blocks alone are shown, e.g. an encounter's
    const long = !v.only && v.structure.elements.length > FOLD_AFTER;
    const groups = long ? groupsOf(v, v.structure.elements) : [];
    if (!groups.some((g) => g.key === tabs.get(v.path))) {
      tabs.set(v.path, "all");
    }
    const tab = tabs.get(v.path);
    const find = (finds.get(v.path) ?? "").trim().toLowerCase();
    const shown = v.structure.elements
      .map((e, i) => [e, i])
      .filter(([, i]) => !v.only || v.only.includes(i))
      .filter(([e]) => !long || tab === "all" || tabOf(v, e, groups) === tab)
      .filter(([e]) => !find || [e.ident, ...(e.labels ?? []), e.key ?? "", textOf(e, "name") ?? ""].some((t) => t.toLowerCase().includes(find)));
    // An entity held by another is drawn inside its holder's block,
    // wherever its holder is drawn, whatever the tab or find; at the top,
    // marked as whose it is, only where its holder is not
    const holderOf = holdersOf(v.structure.elements);
    const passes = new Set(shown.map(([, i]) => i));
    const drawnAt = new Map();
    const atTop = (i) => passes.has(i) && !(holderOf.has(i) && isDrawn(holderOf.get(i)));
    const isDrawn = (i) => {
      if (!drawnAt.has(i)) {
        drawnAt.set(i, atTop(i) || (holderOf.has(i) && isDrawn(holderOf.get(i))));
      }
      return drawnAt.get(i);
    };
    const holds = new Map();
    for (const [i, j] of holderOf) {
      holds.set(j, [...(holds.get(j) ?? []), i]);
    }
    const top = shown.filter(([, i]) => atTop(i));
    // What is shown is drawn folded, each block to one line, but for
    // those opened, if there is still a lot of it, so it is quick to
    // draw and to scan
    const folding = !v.only && top.length > FOLD_AFTER;
    const script = (e, i, fold, inside = null, atTopOf = null) => {
      const mine = holds.get(i) ?? [];
      // Held by an entity not drawn here, e.g. a sword among Items: whose
      const by = !inside && holderOf.has(i) ? v.structure.elements[holderOf.get(i)] : null;
      const whose = by ? h("p", { className: "blk-held-by", key: "whose" }, `In ${textOf(by, "name") ?? by.labels[0]}${textOf(e, "holder") ? `'s ${textOf(e, "holder").replace(/_/g, " ")}` : ""}`) : null;
      if (fold && e.kind === "block" && !unfolded.has(foldKey(e)) && (e.ident === "rule" || shapeOf(v, e, null))) {
        const line = folded(v, e, mine.length, inside, whose ? null : atTopOf);
        return whose ? h("div", { ...onTop(atTopOf, "blk-script") }, whose, line) : line;
      }
      // A script on the canvas; in a long file, with a way to fold it again
      const foldId = `fold.${foldKey(e)}`;
      const unfold = fold
        ? hnamed(
            h(
              "button",
              {
                type: "button",
                key: "unfold",
                className: "blk-fold",
                "aria-expanded": "true",
                "data-blk": foldId,
                ref: focusRef(v, foldId),
                onclick: () => {
                  unfolded.delete(foldKey(e));
                  v.focus = `folded.${foldKey(e)}`;
                  draw(v);
                },
              },
              "▾",
            ),
            `Fold ${foldKey(e)}`,
          )
        : null;
      let block;
      if (e.kind === "block" && e.ident === "rule") {
        block = ruleBlock(v, e, [i], null);
      } else if (e.kind === "block" && shapeOf(v, e, null)) {
        // Stacked in its holder, its slot and its fold at its head
        block = shapedBlock(v, e, [i], null, i, v.structure.elements.length, mine.length ? heldBlocks(v, e, mine, script) : null, inside ? { lead: [unfold, inside.tag].filter(Boolean) } : null);
      } else if (e.kind === "block" && e.ident === "status") {
        block = statusFrame(v, e, [i]);
      } else {
        return textBlock(v, e, [i], atTopOf);
      }
      if (inside) {
        return block;
      }
      return h("div", { ...onTop(atTopOf, "blk-script") }, unfold, whose, keyed(block, "block"));
    };
    const drawn = top.map(([e, i]) => {
      const marked = { props: { "data-top": String(i), ref: v.scroll === i ? (node) => node?.scrollIntoView({ block: "center" }) : undefined }, found: v.found === i };
      return keyed(script(e, i, folding, null, marked), bkey(e, [i]));
    });
    const slot = v.only ? null : newBlock(v);
    return [
      pickLists(v),
      ...(long ? [tabBar(v, groups, tab), findBox(v)] : []),
      ...(shown.length ? drawn : [h("p", { className: "hint", key: "nothing" }, find ? `Nothing here is called "${finds.get(v.path).trim()}".` : "Nothing here.")]),
      slot,
    ];
  };

  /** The blocks which hold a line, the outermost first, each with its
   * place among its holder's. */
  const holding = (v, line) => {
    const out = [];
    let list = v.structure?.elements ?? [];
    for (;;) {
      const i = list.findIndex((x) => x.kind === "block" && x.line <= line && line <= (x.end_line ?? x.line));
      if (i < 0) {
        return out;
      }
      out.push([i, list[i]]);
      list = list[i].body;
    }
  };

  /** What Show me came for, marked: the field of the block at fault, or
   * the block where it draws no such field. It is scrolled to and focused
   * once, when the game's shapes are there to draw it by. */
  const markFault = (v) => {
    for (const marked of v.root.querySelectorAll(".blk-fault")) {
      marked.classList.remove("blk-fault");
    }
    const { fault } = v;
    if (!fault || fault.path !== v.path) {
      return;
    }
    const held = holding(v, fault.line);
    let block = held.length ? v.root.querySelector(`[data-top="${held[0][0]}"]`) : null;
    for (const [, e] of held.slice(1)) {
      block = block?.querySelector(`[data-line="${e.line}"]`) ?? block;
    }
    if (!block) {
      return;
    }
    const field = fault.field ? block.querySelector(`[data-field="${fault.field}"]`) : null;
    const at = field ?? block;
    at.classList.add("blk-fault");
    if (fault.scroll) {
      at.scrollIntoView({ block: "center" });
      field?.querySelector("input, textarea, select, button")?.focus({ preventScroll: true });
      fault.scroll = !v.fetched;
    }
  };

  /** The file drawn as blocks on their canvas: Preact keeps the field the designer is in, and what is typed. */
  const draw = (v) => {
    v.problems = problemsHere(v);
    v.names = v.problems.length ? Problems.namesIn({ [v.path]: v.text }) : new Map();
    v.drawn += 1;
    v.lists = new Map();
    v.used = new Set();
    const instead = sayInstead(v);
    const drawn = instead ? [instead] : canvas(v);
    // To read alone, e.g. the game's own: every socket and button shut, and
    // what adds or takes away not drawn (see `.blk-readonly`)
    render(
      v.readOnly
        ? h("fieldset", { className: "blk-readonly", disabled: true }, ...drawn)
        : h(Fragment, null, ...drawn),
      v.root,
    );
    if (!instead) {
      // What was typed in a field no longer there goes with it
      for (const map of [v.typed, v.sources]) {
        for (const key of [...map.keys()]) {
          if (!v.used.has(key)) {
            map.delete(key);
          }
        }
      }
    }
    // Asked for once, for what was drawn: given once it is all in the page
    v.focus = null;
    v.focusNode?.focus();
    v.focusNode = null;
    v.scroll = null;
    // A block held by the one revealed, e.g. a map's trigger, in sight
    if (v.scrollLine != null) {
      v.root.querySelector(`[data-line="${v.scrollLine}"]`)?.scrollIntoView({ block: "center" });
      v.scrollLine = null;
    }
    markFault(v);
  };

  /**
   * The Blocks view of one file. `edit` makes a structure edit, as the
   * Structure view's are, and says whether it was made; `encounterWizard`, if given, makes an encounter a step at a time (see The encounter wizard in docs/page/gm-screen.md); `goTo` goes to a
   * line of the text.
   */
  function view({ api, id, edit, goTo, show: showFault = null, encounterWizard = null, recipes = () => [], recipe = null, editCharacter = null, mapOf = () => null, entities = () => [], entityNames = () => ({}) }) {
    const root = document.createElement("div");
    root.className = "blk-view";
    root.setAttribute("role", "region");
    // Everything the parts of the view share, passed to each of them
    const v = {
      api,
      id,
      edit,
      goTo,
      // Show me, on a problem said under its block
      showFault,
      encounterWizard,
      recipes,
      recipe,
      editCharacter,
      // A map of the design, by its key, as last drawn, for picking cells on
      mapOf,
      // The design's entities, of every file, for a list of them to pick from
      entities,
      entityNames,
      // Cells or corners asked for as text, by their socket, until written
      asText: new Set(),
      // What the file's characters made by choices are, from the design's
      // party, for their folded `choices`
      made: { text: null, lines: new Map(), fetching: null },
      root,
      shapes: [],
      known: { events: [], attributes: [], statuses: [], definitions: [], touches: {} },
      fetched: false,
      fetching: null,
      // Whether the design was kept since the fetch on its way began
      stale: false,
      error: null,
      structure: null,
      path: null,
      text: "",
      // The places of the top-level blocks drawn alone, or null for all
      only: null,
      // Shapes the caller gives, for blocks which name one (see `show`)
      given: [],
      // Whether it is to be read alone, nothing changed
      readOnly: false,
      // The last check, whose problems in this file are shown at their blocks
      lastCheck: null,
      problems: [],
      // Pick lists, one per kind of socket, shared by every socket, made
      // as each draw goes
      lists: new Map(),
      drawn: 0,
      // What is typed and not yet written, by its place, and the places a
      // draw drew (see `typedOf`)
      typed: new Map(),
      used: new Set(),
      // The graph's highlighted text of blocks with no shape, by place
      sources: new Map(),
      // Fields chosen from a block's ⋯ and not yet written, by block and key
      adding: new Set(),
      // The kind chosen in the slot for a new block
      newKind: null,
      // In a long file, the tab chosen and what is to be found, by file,
      // kept as the file is drawn again
      tabs: new Map(),
      finds: new Map(),
      // Blocks opened in a long file, by their type and name, kept as the
      // file is drawn again
      unfolded: new Set(),
      // What is to have the focus, or be scrolled to, when next drawn: a
      // block gone to on purpose
      focus: null,
      focusNode: null,
      scroll: null,
      // The block gone to, by its place in the file, marked a moment
      found: null,
      foundTimer: null,
      // What Show me came for: `{path, line, field, message, scroll}`,
      // marked till the check no longer finds it
      fault: null,
    };

    return {
      root,
      /** The file's structure, read again from its text; done once the
       * blocks are drawn, the game's shapes for them fetched if they were
       * not yet. `only`, the places of a few of its top-level blocks, draws
       * those alone, with no tabs or new block, e.g. an encounter's in the
       * Encounters tab; or of blocks held by them, `[i, j]`, each drawn
       * alone, e.g. a map's trigger. `shapes` are the caller's own, for
       * a top-level block which names one by its `shape`, e.g. the Editor's
       * row of a table drawn as a block, each of its columns a field; and
       * `readOnly` draws it to be read alone, e.g. the game's own. */
      show(next, p, t, only = null, { shapes = [], readOnly = false } = {}) {
        v.given = shapes;
        v.readOnly = readOnly;
        if (p !== v.path) {
          v.adding.clear();
          v.asText.clear();
          v.unfolded.clear();
          v.typed.clear();
          v.newKind = null;
          v.found = null;
        }
        [v.structure, v.path, v.text, v.only] = [next, p, t, only];
        const fetching = v.fetched ? null : (v.fetching ?? fetchKnown(v));
        draw(v);
        return fetching ?? Promise.resolve();
      },
      /** Shows the block at a line of the text, unfolded, with the tab
       * and find of a long file let go, and marks it a moment; false if
       * no block of the file is there. */
      reveal(line) {
        const elements = v.structure?.elements ?? [];
        const i = elements.findIndex((e) => e.line <= line && line <= (e.end_line ?? e.line));
        if (i < 0) {
          return false;
        }
        const e = elements[i];
        if (e.kind === "block") {
          v.unfolded.add(foldKey(e));
          // A map's ground or terrain there, in its fold
          const area = e.ident === "map" ? e.body.find((x) => x.kind === "block" && folds(x) && x.line <= line && line <= (x.end_line ?? x.line)) : null;
          if (area) {
            v.unfolded.add(areasKey(area.ident, `map ${e.labels[0] ?? ""}`));
          }
          const held = e.body.find((x) => x.kind === "block" && x.line <= line && line <= (x.end_line ?? x.line));
          v.scrollLine = held ? held.line : null;
        }
        v.tabs.set(v.path, "all");
        v.finds.set(v.path, "");
        v.found = i;
        clearTimeout(v.foundTimer);
        v.foundTimer = setTimeout(() => {
          v.found = null;
          draw(v);
        }, FOUND_MS);
        v.scroll = i;
        v.fault = null;
        draw(v);
        return true;
      },
      /** Marks what a problem is about, once its block has been revealed:
       * its `field`, drawn if it was not written, or the block itself. */
      mark({ file, line, field = null, message }) {
        const at = holding(v, line).map(([i]) => i);
        if (field && at.length) {
          v.adding.add(`${at.join(".")}:${field}`);
        }
        v.fault = { path: file, line, field, message, scroll: true };
        draw(v);
      },
      /** Shows the block at a line of the text, or the one nearest before
       * it, scrolled to and marked a moment, but not opened: where an Undo
       * or Redo changed the file, so the designer keeps their place. */
      near(line) {
        const elements = v.structure?.elements ?? [];
        const blocks = elements.map((e, i) => [e, i]).filter(([e]) => e.kind === "block");
        const at = blocks.find(([e]) => e.line <= line && line <= (e.end_line ?? e.line)) ?? [...blocks].reverse().find(([e]) => (e.end_line ?? e.line) < line) ?? blocks[0];
        if (!at) {
          return false;
        }
        const i = at[1];
        v.tabs.set(v.path, "all");
        v.finds.set(v.path, "");
        v.found = i;
        clearTimeout(v.foundTimer);
        v.foundTimer = setTimeout(() => {
          v.found = null;
          draw(v);
        }, FOUND_MS);
        v.scroll = i;
        draw(v);
        return true;
      },
      /** The design kept: the graph may say more. */
      kept: () => fetchKnown(v),
      /** The check's problems, for the blocks which made them. */
      checked(check) {
        v.lastCheck = check;
        const { fault } = v;
        if (fault && check && ![...(check.errors ?? []), ...(check.warnings ?? [])].some((p) => p.file === fault.path && p.line === fault.line && p.message === fault.message)) {
          v.fault = null;
        }
        draw(v);
      },
    };
  }

  return { view, misfit };
})();
