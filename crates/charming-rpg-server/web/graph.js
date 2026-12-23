// The Graph view: a game system and scenario as blocks and wires, and the
// questions a designer asks of it (see The graph in MVP44.md), on the first
// screen for an installed scenario, and in the workshop for a design. The server
// lays it out; this only draws it, and asks again as a node is chosen. It
// knows no game: every name and word is the content's. Text is only ever
// set as text. It is drawn by Preact (see Drawing with Preact in docs/page/module.md).
import { Component, Fragment, h, keysOf, nodes, render } from "./vdom.js";

export const GraphView = (() => {
  // The most nodes drawn as a first picture, before a block is chosen
  const WHOLE_AT_MOST = 120;
  const KINDS_WITH_ROLLS = ["action", "procedure", "definition", "reaction", "command", "ask", "rule"];
  const KINDS_WITH_STATES = ["attribute", "status"];
  // The kinds of node which have a form in the Editor, a definition (a
  // monster, an item, a spell) and a status
  const KINDS_WITH_FORMS = ["definition", "status"];
  const LOOKS = {
    both: "Both ways",
    up: "Up: what leads to it",
    down: "Down: what follows from it",
  };

  // What each kind of card is, and each kind of wire says, for the key
  const CARDS = {
    attribute: "An attribute: a value an entity keeps",
    derived: "A derived value, worked out from others",
    definition: "A definition: what things, creatures and abilities are made from",
    action: "An action a character takes",
    command: "A command the GM runs",
    ask: "What the GM asks a player",
    rule: "A rule, which runs on an event or when something becomes so",
    watcher: "A watcher, which sends an event when something becomes so",
    reaction: "A reaction, taken out of turn on an event",
    procedure: "A procedure: effects used by others",
    function: "A function: a value worked out for others",
    event: "An event",
    status: "A status, which lasts on an entity",
    roll_modifier: "A roll modifier",
    roll_tag: "A roll tag, which rolls and modifiers meet at",
    outcome: "An outcome, which grades a roll",
  };
  // Each wire's two ends: it leaves one card's right side and comes into
  // another's left, the way things flow, even where it loops back
  const WIRES = {
    reads: "from what is read, to what reads it",
    changes: "from what changes it, to what is changed",
    emits: "from what sends it, to the event",
    hears: "from the event, to what it sets off",
    calls: "from what uses it, to the procedure",
    grants: "from what gives it, to the ability",
    holds: "from what holds it, to what is held",
    offers: "from the ability, to the action it offers",
    makes: "from what makes an entity, to what it is made from",
    starts: "from what starts it, to the status",
    ends: "from what ends it, to the status",
    has: "from the status, to what is its own",
    modifies: "from what can change rolls, to the tag or roll",
    rolls: "from the tag, to what rolls with it",
    grades: "from the outcome, to what rolls with it",
  };

  const HCL_KEYWORDS = new Set(["true", "false", "null", "for", "in", "if", "else", "endif", "endfor"]);

  /** Where a heredoc which starts at `i`, with its first line `opener`,
   * ends: at the line which is its name alone. */
  function heredocEnd(text, i, opener) {
    const close = new RegExp(`\\n[ \\t]*${opener[1]}[ \\t]*(?=\\n|$)`).exec(text.slice(i + opener[0].length - 1));
    return close ? i + opener[0].length - 1 + close.index + close[0].length : text.length;
  }

  /** Text in quotes which starts at `i`, with what is worked out in it,
   * `${...}` or `%{...}`: its pieces, each `[kind, text]`, and where it ends. */
  function quotedPieces(text, i) {
    let j = i + 1;
    let piece = '"';
    const parts = [];
    while (j < text.length && text[j] !== '"' && text[j] !== "\n") {
      if (text[j] === "\\") {
        piece += text.slice(j, j + 2);
        j += 2;
      } else if ((text[j] === "$" || text[j] === "%") && text[j + 1] === "{") {
        parts.push(["string", piece]);
        piece = "";
        let depth = 0;
        let k = j + 1;
        for (; k < text.length; k++) {
          if (text[k] === "{") depth++;
          if (text[k] === "}" && --depth === 0) break;
        }
        parts.push(["interp", text.slice(j, k + 1)]);
        j = k + 1;
      } else {
        piece += text[j++];
      }
    }
    if (text[j] === '"') {
      piece += '"';
      j++;
    }
    parts.push(["string", piece]);
    return { parts, end: j };
  }

  /** What kind a word at `i` is: a keyword, or at the start of a line a
   * block name or an argument name; `null` where it is plain. */
  function wordKind(text, i, word) {
    const after = text.slice(i + word.length);
    // Whether only spaces are before `i` on its line
    const lineStart = /^[ \t]*$/.test(text.slice(text.lastIndexOf("\n", i - 1) + 1, i));
    if (HCL_KEYWORDS.has(word)) {
      return "keyword";
    }
    if (lineStart && /^[ \t]*("|\{|[A-Za-z_][A-Za-z0-9_-]*[ \t]*[{"])/.test(after)) {
      return "block";
    }
    if (lineStart && /^[ \t]*=(?!=)/.test(after)) {
      return "attr";
    }
    return null;
  }

  /**
   * HCL as pieces, each `{ kind, text }`, where `kind` is a piece's kind
   * and `null` for plain text: comments, text in quotes and what is worked
   * out in it, heredocs, numbers, keywords, block names and argument names.
   * A little reader, not a parser: what it does not know is left plain.
   */
  function highlightPieces(text) {
    const out = [];
    let plain = "";
    const flush = () => {
      if (plain) {
        out.push({ kind: null, text: plain });
        plain = "";
      }
    };
    const span = (kind, piece) => {
      flush();
      out.push({ kind, text: piece });
    };
    let i = 0;
    while (i < text.length) {
      const rest = text.slice(i);
      let m;
      if ((m = rest.match(/^(#|\/\/)[^\n]*/))) {
        span("comment", m[0]);
      } else if (rest.startsWith("/*")) {
        const end = text.indexOf("*/", i + 2);
        m = [text.slice(i, end < 0 ? text.length : end + 2)];
        span("comment", m[0]);
      } else if ((m = rest.match(/^<<-?([A-Za-z_][A-Za-z0-9_]*)[^\n]*\n/))) {
        // A heredoc, to the line which is its name alone
        m = [text.slice(i, heredocEnd(text, i, m))];
        span("string", m[0]);
      } else if (rest[0] === '"') {
        const { parts, end } = quotedPieces(text, i);
        for (const [kind, p] of parts) {
          if (p) span(kind, p);
        }
        m = [text.slice(i, end)];
      } else if ((m = rest.match(/^-?\d+(\.\d+)?/)) && !/[A-Za-z0-9_]/.test(text[i - 1] ?? "")) {
        span("number", m[0]);
      } else if ((m = rest.match(/^[A-Za-z_][A-Za-z0-9_-]*/))) {
        const kind = wordKind(text, i, m[0]);
        if (kind) {
          span(kind, m[0]);
        } else {
          plain += m[0];
        }
      } else {
        m = [rest[0]];
        plain += m[0];
      }
      i += m[0].length;
    }
    flush();
    return out;
  }

  /** HCL as elements, for a part drawn by `el`, as the workshop's blocks
   * are: each piece a span with its kind. Text only ever goes in as text. */
  function highlight(text) {
    const out = document.createDocumentFragment();
    for (const { kind, text: piece } of highlightPieces(text)) {
      if (kind) {
        const node = document.createElement("span");
        node.className = `hcl-${kind}`;
        node.textContent = piece;
        out.append(node);
      } else {
        out.append(document.createTextNode(piece));
      }
    }
    return out;
  }

  /** HCL as a description, drawn by Preact. */
  function highlighted(text) {
    return highlightPieces(text).map(({ kind, text: piece }) => (kind ? h("span", { className: `hcl-${kind}` }, piece) : piece));
  }

  const cap = (word) => `${word[0].toUpperCase()}${word.slice(1)}`;
  /** "1 block, 0 wires": a count and its noun, in the singular for one. */
  const counted = (n, noun) => `${n} ${noun}${n === 1 ? "" : "s"}`;
  const countsOf = (answer) => `${counted(answer.nodes.length, "block")}, ${counted(answer.wires.length, "wire")}`;

  /** What the file a block is in holds, as its header comment says, if it
   *  says, as text. */
  function FileHeader({ header }) {
    return header
      ? h("p", { className: "graph-file-header" }, h("strong", null, "In this file: "), header)
      : null;
  }

  /** A block's text, highlighted, in a `pre`, with one of its lines
   *  marked, from 0, if `mark` is given, and scrolled to once shown. It is
   *  drawn again only for other text or another line, so what its reader
   *  has scrolled to stays. */
  class Source extends Component {
    shouldComponentUpdate(next) {
      return next.text !== this.props.text || next.mark !== this.props.mark;
    }

    componentDidMount() {
      this.scroll();
    }

    componentDidUpdate() {
      this.scroll();
    }

    scroll() {
      const { mark } = this.props;
      if (Number.isInteger(mark) && mark >= 0) {
        requestAnimationFrame(() => {
          const pre = this.pre;
          if (pre) {
            const line = parseFloat(getComputedStyle(pre).lineHeight) || 16;
            pre.scrollTop = Math.max(0, mark * line - 2 * line);
          }
        });
      }
    }

    render({ text, mark }) {
      const marked = Number.isInteger(mark) && mark >= 0;
      return h(
        "pre",
        {
          className: `graph-source${marked ? " marked" : ""}`,
          style: marked ? { "--mark": String(mark) } : undefined,
          ref: (pre) => (this.pre = pre),
        },
        h("code", null, highlighted(text)),
      );
    }
  }

  /** A block's whole text in the page's dialog, wide, at full height. */
  function popOut(show, title, text, header, mark) {
    const dialog = document.getElementById("dialog");
    show(title, ...nodes(h(FileHeader, { header }), h(Source, { text, mark })));
    dialog.classList.add("with-source");
    dialog.addEventListener("close", () => dialog.classList.remove("with-source"), { once: true });
  }

  /** A curve through each point, leaving its first to the right and
   *  arriving at its last from the left, as the server's SVG draws it. */
  function curve(points) {
    if (points.length === 0) {
      return "";
    }
    const last = points.length - 1;
    const heading = (k) =>
      k === 0 || k === last ? 1 : points[k + 1].x < points[k - 1].x ? -1 : 1;
    let d = `M${points[0].x} ${points[0].y}`;
    for (let k = 0; k < last; k++) {
      const [a, b] = [points[k], points[k + 1]];
      const pull = Math.max(Math.trunc(Math.abs(b.x - a.x) / 2), 40);
      d += ` C${a.x + heading(k) * pull} ${a.y} ${b.x - heading(k + 1) * pull} ${b.y} ${b.x} ${b.y}`;
    }
    return d;
  }

  function label(node) {
    return node.count > 1 ? `${node.name} ×${node.count}` : node.name;
  }

  /** Where to ask `what` of the graph, with a query or none. */
  function graphUrl(where, what, q = "") {
    const content = `system=${encodeURIComponent(where.system)}&scenario=${encodeURIComponent(where.scenario)}`;
    return where.design
      ? `/designs/${encodeURIComponent(where.design)}/${what}${q ? `?${q}` : ""}`
      : `/content/${what}?${content}${q ? `&${q}` : ""}`;
  }

  function blockUrl(where, id) {
    return graphUrl(where, "graph/block", `node=${encodeURIComponent(id)}`);
  }

  /** Go to the text, for a place in the design's own files. */
  function toText({ openBlocks, inDesign }, file, line) {
    return openBlocks && inDesign?.(file)
      ? h("button", { type: "button", onclick: () => openBlocks(file, line) }, "Open in the blocks")
      : null;
  }

  /** The question's query, from the form and the kinds left out. */
  function question(form, hidden) {
    const q = new URLSearchParams();
    switch (form.kind) {
      case "around":
        q.set("focus", form.focus.trim());
        q.set("look", form.look);
        q.set("steps", form.steps || "1");
        break;
      case "roll":
        q.set("roll", form.focus.trim());
        break;
      case "own":
        q.set("own", "true");
        q.set("steps", "1");
        break;
      case "path":
        q.set("from", form.from.trim());
        q.set("to", form.to.trim());
        break;
    }
    if (hidden.size) {
      q.set("hide", [...hidden].sort().join(","));
    }
    return q.toString();
  }

  /** The sample of a kind of card, for the key. */
  function cardSwatch(kind) {
    return h(
      "svg",
      { width: 34, height: 18, "aria-hidden": "true" },
      h("g", { class: `graph-node k-${kind}` }, h("rect", { x: 1, y: 1, width: 32, height: 16, rx: 3 })),
    );
  }

  /** The sample of a kind of wire, for the key. */
  function wireSample(kind) {
    return h(
      "svg",
      { width: 46, height: 18, "aria-hidden": "true" },
      h("path", { class: `graph-wire ${kind}`, d: "M2 9 C16 9 30 9 44 9" }),
    );
  }

  /** The key's notes on what else is drawn: stacks, the design's own
   * blocks and those made from a table. */
  function keyNotes(answer) {
    const notes = [];
    if (answer.nodes.some((n) => (n.stack ?? []).length > 0)) {
      const sample = h(
        "svg",
        { width: 34, height: 24, "aria-hidden": "true" },
        h(
          "g",
          { class: "graph-node" },
          [8, 4, 0].map((back) =>
            h("rect", { key: back, class: back ? "behind" : "", x: 1 + back, y: 7 - back, width: 24, height: 16, rx: 3 }),
          ),
        ),
      );
      notes.push(h("li", { key: "stack" }, sample, " A stack: blocks of one kind with the same wires here. Choose it to see them"));
    }
    if (answer.nodes.some((n) => n.own)) {
      const sample = h(
        "svg",
        { width: 34, height: 18, "aria-hidden": "true" },
        h("g", { class: "graph-node own" }, h("rect", { x: 2, y: 2, width: 30, height: 14, rx: 3 })),
      );
      notes.push(h("li", { key: "own" }, sample, " A heavy edge: the design's own, not its game system's"));
    }
    if (answer.nodes.some((n) => n.count > 1 && (n.stack ?? []).length === 0)) {
      notes.push(
        h("li", { key: "times" }, h("span", { className: "graph-key-times" }, "×N"), " Blocks made from a table, one for each row"),
      );
    }
    return notes;
  }

  /** A key's entry, which leaves its kind out, or puts it back. */
  function KeyToggle({ off, onToggle, children }) {
    return h(
      "li",
      null,
      h(
        "button",
        {
          type: "button",
          className: `graph-key-item${off ? " off" : ""}`,
          title: off ? "Show these again" : "Leave these out",
          "aria-pressed": String(!off),
          onclick: onToggle,
        },
        children,
      ),
    );
  }

  /** The key to what is drawn, for the answer: each kind of card and wire
   * in it, each a button which leaves its kind out. Open or shut as its
   * reader leaves it. */
  function Key({ answer, hidden, onToggle, onShowAll }) {
    const isCard = (w) => w in CARDS;
    const kinds = answer
      ? [...new Set([...answer.nodes.map((n) => n.kind), ...[...hidden].filter(isCard)])].sort()
      : [];
    const wires = answer
      ? [...new Set([...answer.wires.map((w) => w.kind), ...[...hidden].filter((w) => !isCard(w))])].sort()
      : [];
    const notes = answer ? keyNotes(answer) : [];
    return h(
      "details",
      { className: "graph-key", open: true },
      h(
        "summary",
        null,
        "Key",
        h(
          "span",
          { className: "graph-key-how" },
          answer ? " Press an entry to leave its kind out" : null,
          answer && hidden.size
            ? h(
                "button",
                {
                  type: "button",
                  className: "graph-key-all",
                  onclick: (event) => {
                    event.preventDefault();
                    onShowAll();
                  },
                },
                "Show everything",
              )
            : null,
        ),
      ),
      h(
        "div",
        { className: "graph-key-body" },
        answer
          ? [
              h(
                "div",
                { key: "cards" },
                h("h4", null, "Cards"),
                h(
                  "ul",
                  null,
                  kinds.map((k) =>
                    h(KeyToggle, { key: k, off: hidden.has(k), onToggle: () => onToggle(k) }, cardSwatch(k), ` ${CARDS[k] ?? k}`),
                  ),
                ),
                notes.length ? h("ul", null, notes) : null,
              ),
              wires.length
                ? h(
                    "div",
                    { key: "wires" },
                    h("h4", null, "Wires: out of one card's right side, into another's left"),
                    h(
                      "ul",
                      null,
                      wires.map((w) =>
                        h(
                          KeyToggle,
                          { key: w, off: hidden.has(w), onToggle: () => onToggle(w) },
                          wireSample(w),
                          ` ${cap(w)}: ${WIRES[w] ?? w}`,
                        ),
                      ),
                    ),
                  )
                : null,
            ]
          : null,
      ),
    );
  }

  /** What is drawn of an answer: its wires, each thin and pointed at by a
   * wider line over it, to be chosen, and its cards, where the server laid
   * them. Drawn again only for another answer or another choice, so
   * zooming and moving, which change only the box it is seen through, cost
   * nothing. */
  class Shapes extends Component {
    shouldComponentUpdate(next) {
      return next.answer !== this.props.answer || next.chosen !== this.props.chosen;
    }

    render({ answer, chosen, onNode, onWire }) {
      const byId = new Map(answer.nodes.map((n) => [n.id, n]));
      const made = new Map(answer.wires.map((w) => [`${w.from} ${w.kind} ${w.to}`, w.made_by ?? []]));
      const press = (pick) => ({
        onclick: pick,
        onkeydown: (event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            pick();
          }
        },
      });
      const wireKeys = keysOf(answer.layout.wires.map((r) => `${r.from} ${r.kind} ${r.to}`));
      const wires = answer.layout.wires.map((route, i) => {
        const id = `${route.from} ${route.kind} ${route.to}`;
        const places = made.get(id) ?? [];
        const d = curve(route.points);
        return h(
          "g",
          {
            key: wireKeys[i],
            class: `graph-wire-at${chosen === id ? " chosen" : ""}`,
            tabindex: 0,
            role: "button",
            "aria-label": id,
            ...press(() => onWire(route, places)),
          },
          h(
            "title",
            null,
            [
              id,
              ...places.slice(0, 5).map((p) => `from ${p.block}, ${p.file}:${p.line}`),
              places.length > 5 ? `and ${places.length - 5} more` : null,
            ]
              .filter(Boolean)
              .join("\n"),
          ),
          h("path", { class: `graph-wire ${route.kind}`, d }),
          h("path", { class: "graph-wire-hit", d }),
        );
      });
      const cards = answer.layout.nodes.flatMap((placed) => {
        const node = byId.get(placed.id);
        if (!node) {
          return [];
        }
        const { x, y, width, height } = placed;
        return [
          h(
            // A design's own blocks are drawn apart from its game system's
            "g",
            {
              key: node.id,
              class: `graph-node k-${node.kind}${node.own ? " own" : ""}${chosen === node.id ? " chosen" : ""}`,
              tabindex: 0,
              role: "button",
              "data-id": node.id,
              "aria-label": `${node.kind} ${label(node)}${node.own ? ", the design's own" : ""}`,
              ...press(() => onNode(node)),
            },
            h("title", null, node.at ? `${node.id} (${node.at})` : node.id),
            // A stack is cards behind it, up and to the right
            (node.stack ?? []).length === 0
              ? null
              : [8, 4].map((back) =>
                  h("rect", { key: back, class: "behind", x: x + back, y: y - back, width, height, rx: 5 }),
                ),
            h("rect", { x, y, width, height, rx: 5 }),
            h("text", { class: "kind", x: x + 14, y: y + 15 }, node.kind.replace("_", " ")),
            h("text", { x: x + 14, y: y + 31 }, label(node)),
          ),
        ];
      });
      return h(Fragment, null, h("g", { class: "graph-wires" }, wires), h("g", { class: "graph-nodes" }, cards));
    }
  }

  /** The block of a node as written, or its row, read as it is chosen. */
  class Written extends Component {
    state = { status: "reading" };

    componentDidMount() {
      const { api, where, node } = this.props;
      api(blockUrl(where, node.id)).then(
        (block) => !this.gone && this.setState({ status: "read", block }),
        (e) => !this.gone && this.setState({ status: "failed", e }),
      );
    }

    componentWillUnmount() {
      this.gone = true;
    }

    render({ node, where, api, show, inDesign, openBlocks }, { status, block, e }) {
      if (status === "reading") {
        return h("section", { className: "graph-written" }, h("p", { className: "hint" }, "Reading it…"));
      }
      if (status === "failed") {
        return h(
          "section",
          { className: "graph-written" },
          h("p", { className: "hint" }, e.status === 404 ? "It is not written as a block of its own." : e.message),
        );
      }
      const fields = block.fields ?? [];
      return h(
        "section",
        { className: "graph-written" },
        h("h4", null, fields.length ? "Its row" : "As written"),
        h("p", { className: "hint" }, h("code", null, `${block.file}:${block.line}`)),
        toText({ inDesign, openBlocks }, block.file, block.line),
        h(FileHeader, { header: block.header }),
        fields.length
          ? null
          : h(
              "button",
              {
                type: "button",
                className: "graph-pop",
                onclick: () => popOut(show, `${label(node)} · ${block.file}:${block.line}`, block.text, block.header),
              },
              "Open in a window",
            ),
        fields.length
          ? h(
              "table",
              { className: "graph-row" },
              h(
                "tbody",
                null,
                fields.map(([column, value]) =>
                  h("tr", { key: column }, h("th", { scope: "row" }, column), h("td", null, value)),
                ),
              ),
            )
          : h(Source, { text: block.text }),
        block.made_from ? h(MadeFrom, { block, where, api, show }) : null,
      );
    }
  }

  /** The button which shows the block a row was made from, and then the
   * block. */
  class MadeFrom extends Component {
    state = { status: "idle" };

    componentWillUnmount() {
      this.gone = true;
    }

    async read() {
      const { api, where, block } = this.props;
      this.setState({ status: "busy" });
      try {
        const made = await api(blockUrl(where, block.made_from));
        if (!this.gone) {
          this.setState({ status: "read", made });
        }
      } catch (e) {
        if (!this.gone) {
          this.setState({ status: "failed", e });
        }
      }
    }

    render({ block, show }, { status, made, e }) {
      if (status === "failed") {
        return h("p", { className: "said error" }, e.message);
      }
      if (status === "read") {
        return h(
          Fragment,
          null,
          h("p", { className: "hint" }, "Made by ", h("code", null, `${made.file}:${made.line}`)),
          h(FileHeader, { header: made.header }),
          h(
            "button",
            {
              type: "button",
              className: "graph-pop",
              onclick: () => popOut(show, `${block.made_from} · ${made.file}:${made.line}`, made.text, made.header),
            },
            "Open in a window",
          ),
          h(Source, { text: made.text }),
        );
      }
      return h(
        "button",
        { type: "button", disabled: status === "busy", onclick: () => this.read() },
        "The block it is made from",
      );
    }
  }

  /** The questions a chosen node offers. */
  function nodeOffers(node, onAsk, onStates, openEditor) {
    const asking = (kind, look) => () => onAsk({ kind, focus: node.id, ...(look ? { look } : {}) });
    const offers = [];
    // A monster, an item, a spell or a status has its form in the Editor
    if (openEditor && KINDS_WITH_FORMS.includes(node.kind)) {
      offers.push(h("button", { key: "editor", type: "button", className: "main", onclick: () => openEditor(node.id) }, "Open in the Editor"));
    }
    offers.push(
      h("button", { key: "up", type: "button", onclick: asking("around", "up") }, "What leads to it"),
      h("button", { key: "down", type: "button", onclick: asking("around", "down") }, "What follows from it"),
      h("button", { key: "both", type: "button", onclick: asking("around", "both") }, "Around it"),
    );
    if (KINDS_WITH_ROLLS.includes(node.kind)) {
      offers.push(h("button", { key: "roll", type: "button", onclick: asking("roll") }, "What can affect its rolls"));
    }
    if (KINDS_WITH_STATES.includes(node.kind)) {
      offers.push(h("button", { key: "states", type: "button", onclick: () => onStates(node.id) }, "As states"));
    }
    return offers;
  }

  /** A chosen node: what it is, the questions it offers and its block as
   * written. Keyed by the node, so another choice starts afresh. */
  function NodePane({ node, onAsk, onStates, openEditor, ...rest }) {
    return h(
      Fragment,
      null,
      h("h3", null, label(node)),
      h(
        "dl",
        null,
        h("dt", null, "What"),
        h("dd", null, node.kind.replace("_", " ")),
        h("dt", null, "Id"),
        h("dd", null, h("code", null, node.id)),
        node.at ? h("dt", null, "Written at") : null,
        node.at ? h("dd", null, h("code", null, node.at)) : null,
        node.count > 1 ? h("dt", null, "Made from a table") : null,
        node.count > 1 ? h("dd", null, `${node.count} blocks, one for each row`) : null,
      ),
      h("div", { className: "graph-offers" }, nodeOffers(node, onAsk, onStates, openEditor)),
      h(Written, { node, ...rest }),
    );
  }

  /** A stack's members, each a question of its own. */
  function StackPane({ node, onAsk }) {
    return h(
      Fragment,
      null,
      h("h3", null, label(node)),
      h(
        "p",
        null,
        `A stack of ${node.stack.length} ${node.kind.replace("_", " ")} blocks with the same wires in and out` +
          (node.count > node.stack.length ? `, standing for ${node.count} blocks in all.` : "."),
      ),
      h(
        "ul",
        { className: "graph-stack" },
        node.stack.map((id) =>
          h("li", { key: id }, h("button", { type: "button", onclick: () => onAsk({ kind: "around", focus: id, look: "both" }) }, id)),
        ),
      ),
    );
  }

  /** A wire, and where in the content it comes from: each place, the first
   * shown as written, with its line marked. Keyed by the wire. */
  class WirePane extends Component {
    state = { at: -1, shown: null };

    componentDidMount() {
      if (this.props.places.length) {
        this.showPlace(0);
      }
    }

    componentWillUnmount() {
      this.gone = true;
    }

    /** One place a wire is made, read, unless another was chosen meanwhile. */
    async showPlace(i) {
      const { api, where, places } = this.props;
      const place = places[i];
      this.at = i;
      this.setState({ at: i, shown: { status: "reading" } });
      try {
        let block = await api(blockUrl(where, place.block));
        // A row's copy is written in the block it was made from, which
        // is where the place is
        const row = block.fields?.length && block.made_from && block.file !== place.file ? place.block : null;
        if (row) {
          block = await api(blockUrl(where, block.made_from));
        }
        if (this.gone || this.at !== i) {
          return;
        }
        this.setState({ shown: { status: "read", block, row, place, mark: block.fields?.length ? undefined : place.line - block.line } });
      } catch (e) {
        if (!this.gone && this.at === i) {
          this.setState({ shown: { status: "failed", e } });
        }
      }
    }

    written() {
      const { show, inDesign, openBlocks } = this.props;
      const shown = this.state.shown;
      if (!shown) {
        return null;
      }
      if (shown.status === "reading") {
        return h("p", { className: "hint" }, "Reading it…");
      }
      if (shown.status === "failed") {
        return h("p", { className: "said error" }, shown.e.message);
      }
      const { block, row, place, mark } = shown;
      return h(
        Fragment,
        null,
        h("h4", null, row ? `In the block ${row} is made from` : `In ${place.block}`),
        h("p", { className: "hint" }, h("code", null, `${place.file}:${place.line}`)),
        toText({ inDesign, openBlocks }, place.file, place.line),
        h(
          "button",
          {
            type: "button",
            className: "graph-pop",
            onclick: () => popOut(show, `${place.block} · ${place.file}:${place.line}`, block.text, block.header, mark),
          },
          "Open in a window",
        ),
        h(Source, { key: `${place.block} ${place.file}:${place.line}`, text: block.text, mark }),
      );
    }

    render({ route, places }, { at }) {
      return h(
        Fragment,
        null,
        h("h3", null, cap(route.kind)),
        h("p", null, h("code", null, route.from), " → ", h("code", null, route.to)),
        h("p", { className: "hint" }, WIRES[route.kind] ?? ""),
        places.length
          ? h(
              "div",
              null,
              h("h4", null, places.length === 1 ? "Made by" : `Made by ${places.length} places`),
              h(
                "ul",
                { className: "graph-places" },
                places.map((p, i) =>
                  h(
                    "li",
                    { key: i },
                    h(
                      "button",
                      {
                        type: "button",
                        className: "graph-place",
                        "aria-pressed": String(at === i),
                        onclick: () => this.showPlace(i),
                      },
                      `${p.block} · ${p.file}:${p.line}`,
                    ),
                  ),
                ),
              ),
            )
          : h("p", { className: "hint" }, "Where it is written is not known."),
        h("section", { className: "graph-written" }, this.written()),
      );
    }
  }

  /** One state machine, as the States list shows it. */
  function Machine({ m }) {
    const moves = m.moves.map((mv, i) =>
      h("li", { key: i }, `${mv.from ?? "any other"} → ${mv.to}: `, h("code", null, mv.by)),
    );
    return h(
      "section",
      { className: "graph-machine" },
      h("h3", null, h("code", null, m.id)),
      h(
        "p",
        null,
        "States: ",
        m.states.flatMap((s, i) => [
          i > 0 ? ", " : null,
          h(
            "span",
            { key: s, className: m.no_way_out.includes(s) ? "no-way-out" : "" },
            s,
            s === m.initial ? " (at first)" : "",
            m.no_way_out.includes(s) ? " (no way out)" : "",
          ),
        ]),
      ),
      moves.length ? h("ul", null, moves) : h("p", { className: "hint" }, "Nothing in the game moves it."),
      m.note ? h("p", { className: "hint" }, m.note) : null,
    );
  }

  /** The three tabs, Graph, Findings and States. */
  function Tabs({ tab, onTab, onFindings, onStates }) {
    const pressed = (name) => ({ "aria-pressed": String(tab === name) });
    return h(
      "nav",
      { className: "graph-tabs", "aria-label": "Views" },
      h("button", { type: "button", onclick: () => onTab("graph"), ...pressed("graph") }, "Graph"),
      h("button", { type: "button", onclick: onFindings, ...pressed("findings") }, "Findings"),
      h("button", { type: "button", onclick: () => onStates(), ...pressed("states") }, "States"),
    );
  }

  /** The question's form: its kind, and the fields of each which shows
   * for it. */
  function AskForm({ form, blocks, ownOffered, onField, onSubmit }) {
    const { kind } = form;
    const showFocus = kind === "around" || kind === "roll";
    const field = (name) => ({ value: form[name], oninput: (event) => onField({ [name]: event.target.value }) });
    const blockInput = (name, shown) =>
      h("input", { autocomplete: "off", spellcheck: false, required: shown, size: 28, list: "graph-blocks", ...field(name) });
    return h(
      "form",
      {
        className: "graph-ask",
        onsubmit: (event) => {
          event.preventDefault();
          onSubmit();
        },
      },
      h(
        "label",
        null,
        "Question",
        // Named by its label alone, not by every option in it
        h(
          "select",
          { "aria-label": "Question", value: kind, onchange: (event) => onField({ kind: event.target.value }) },
          ownOffered ? h("option", { value: "own" }, "The design's own, one step out") : null,
          h("option", { value: "around" }, "Around a block"),
          h("option", { value: "roll" }, "What can affect its rolls"),
          h("option", { value: "path" }, "From one block to another"),
          h("option", { value: "whole" }, "Everything"),
        ),
      ),
      h("label", { hidden: !showFocus }, "Block", blockInput("focus", showFocus)),
      h(
        "label",
        { hidden: kind !== "around" },
        "Look",
        h(
          "select",
          { "aria-label": "Look", value: form.look, onchange: (event) => onField({ look: event.target.value }) },
          Object.entries(LOOKS).map(([value, text]) => h("option", { key: value, value }, text)),
        ),
      ),
      h(
        "label",
        { hidden: kind !== "around" },
        "Steps",
        h("input", { type: "number", min: 1, max: 8, ...field("steps") }),
      ),
      h("label", { hidden: kind !== "path" }, "From", blockInput("from", kind === "path")),
      h("label", { hidden: kind !== "path" }, "To", blockInput("to", kind === "path")),
      h("button", { type: "submit", className: "main" }, "Show"),
      h("datalist", { id: "graph-blocks" }, blocks.map((id) => h("option", { key: id, value: id }))),
    );
  }

  /** The whole view: the question, the drawing with its key, what is
   * chosen, and the Findings and States. What is asked, drawn, chosen and
   * seen through (the box of the drawing) is its state. */
  class Graph extends Component {
    state = {
      form: { kind: "around", focus: "", from: "", to: "", look: "both", steps: "1" },
      said: { text: "", error: false },
      tab: "graph",
      // Kinds of card and wire left out, kept from one question to the next
      hidden: new Set(),
      answer: null,
      // What of the drawing is seen, and its whole
      box: { x: 0, y: 0, w: 1, h: 1 },
      whole: { w: 1, h: 1 },
      // The node or wire chosen: `{ node }` or `{ route, places }`, by `id`
      chosen: null,
      // A design's own blocks, each a way in, once the whole graph is read
      own: [],
      blocks: [],
      findings: null,
      states: null,
      statesFilter: "",
    };

    // The pointer's drag of the drawing, and the question asked last, so an
    // answer about another is not shown
    dragging = null;
    asking = 0;
    // Whether the GM has changed or asked the question, so the first picture,
    // worked out as the whole graph is read, does not put theirs back
    touched = false;

    get where() {
      const { system, scenario, design } = this.props;
      return { system, scenario, design };
    }

    componentDidMount() {
      const { focus, local } = this.props;
      if (local) {
        // Around one block, a step each way, and nothing else read
        this.ask({ kind: "around", focus, look: "both", steps: "1" });
        return;
      }
      this.readWhole();
    }

    componentWillUnmount() {
      this.gone = true;
    }

    tell = (text) => this.setState({ said: { text, error: false } });

    fail = (e) => this.setState({ said: { text: e.message, error: true } });

    /** The answer drawn: seen whole, nothing chosen. */
    drawn(answer) {
      const whole = { w: Math.max(answer.layout.width, 1), h: Math.max(answer.layout.height, 1) };
      return { answer, whole, box: { x: 0, y: 0, ...whole }, chosen: null };
    }

    /** The whole graph once, for the names of its blocks, and as the first
     * picture if it is small enough to read. */
    async readWhole() {
      this.tell("Reading the game…");
      try {
        const all = await this.props.api(graphUrl(this.where, "graph"));
        if (this.gone) {
          return;
        }
        // A design's own first, as what a GM looks for
        let own = all.nodes.filter((n) => n.own);
        // The whole graph stacks blocks which are wired alike, so a design's
        // own inside a stack are not in it: they are asked for, alone
        const stacked = new Set(all.nodes.flatMap((n) => n.stack ?? []));
        if (stacked.size > 0 && this.where.design) {
          try {
            const mine = await this.props.api(graphUrl(this.where, "graph", "own=true&steps=0"));
            own = [...own, ...mine.nodes.filter((n) => n.own && stacked.has(n.id))];
          } catch {
            // The ways in without them
          }
          if (this.gone) {
            return;
          }
        }
        const blocks = [...own, ...all.nodes.filter((n) => !n.own)].map((n) => n.id);
        this.setState({ own, blocks });
        // A question the GM chose while the game was read is theirs: the
        // names of the blocks are for it, and no first picture replaces it
        if (this.touched) {
          // "Reading the game…" is done; one the GM asked says its own
          if (this.asking === 0) {
            this.tell("");
          }
          return;
        }
        const { focus } = this.props;
        if (focus && all.nodes.some((n) => n.id === focus)) {
          // Opened at a block, e.g. by an Editor field's Why?: around it, chosen
          await this.ask({ kind: "around", focus, look: "both", steps: "1" }, undefined, focus);
          return;
        }
        if (all.loads === false) {
          this.fail(new Error("The design has errors, so this is its game system alone: Check says what they are."));
          return;
        }
        if (all.nodes.length <= WHOLE_AT_MOST) {
          this.setState((s) => ({ form: { ...s.form, kind: "whole" }, ...this.drawn(all) }));
          this.tell(`${countsOf(all)}.`);
        } else if (own.length > 0 && this.where.design) {
          // Too many to read whole: the design's own blocks, with the game
          // system's one step out from them
          await this.ask({ kind: "own" });
          if (!this.gone) {
            this.tell(`${this.state.answer.nodes.length} blocks: the design's own, with the game system's one step out. The design and its game system have ${all.nodes.length}; ask about a block to see more.`);
          }
        } else {
          this.tell(
            own.length > 0
              ? `With its game system, the design has ${all.nodes.length} blocks, too many to read at once. Choose one of its own to start from.`
              : `This game has ${all.nodes.length} blocks, too many to read at once. Choose one to start from.`,
          );
        }
      } catch (e) {
        if (!this.gone) {
          this.fail(e);
        }
      }
    }

    /** Asks the question of the form, with what is changed in it, and
     * with the kinds left out, if they are changed. */
    ask = async (changes = {}, hidden = this.state.hidden, choosing = null) => {
      const form = { ...this.state.form, ...changes };
      const asking = ++this.asking;
      const before = this.state.chosen;
      this.setState({ form, hidden });
      this.tell("Working it out…");
      try {
        const answer = await this.props.api(graphUrl(this.where, "graph", question(form, hidden)));
        if (this.gone || asking !== this.asking) {
          return;
        }
        const drawn = this.drawn(answer);
        // A block the GM chose while it was worked out stays chosen, if it
        // is in the answer: the answer coming does not take it away
        const meanwhile = this.state.chosen !== before && this.state.chosen?.node ? this.state.chosen.id : null;
        const keep = choosing ?? meanwhile;
        const node = keep && answer.nodes.find((n) => n.id === keep);
        this.setState({ ...drawn, ...(node ? { chosen: { id: node.id, node } } : {}), tab: "graph" });
        this.tell(
          `${countsOf(answer)}.` +
            (hidden.size ? ` Leaving out: ${[...hidden].sort().join(", ").replaceAll("_", " ")}.` : ""),
        );
      } catch (e) {
        if (!this.gone && asking === this.asking) {
          // Beside a form: an entry nothing reads, changes or gives is no node
          if (this.props.local && form.focus === this.props.focus) {
            this.tell("Nothing in the game reads it, changes it or gives it, so it has no place in the graph yet.");
          } else {
            this.fail(e);
          }
        }
      }
    };

    askAround = (changes) => this.ask(changes);

    /** A kind of card or wire left out, or put back. */
    toggle = (word) => {
      const hidden = new Set(this.state.hidden);
      if (!hidden.delete(word)) {
        hidden.add(word);
      }
      this.ask({}, hidden);
    };

    showAll = () => this.ask({}, new Set());

    chooseNode = (node) => this.setState({ chosen: { id: node.id, node } });

    chooseWire = (route, places) => this.setState({ chosen: { id: `${route.from} ${route.kind} ${route.to}`, route, places } });

    async showFindings() {
      this.setState({ tab: "findings", findings: { status: "reading" } });
      try {
        const { findings } = await this.props.api(graphUrl(this.where, "findings"));
        if (!this.gone) {
          this.setState({ findings: { status: "read", findings } });
        }
      } catch (e) {
        if (!this.gone) {
          this.setState({ findings: { status: "failed", e } });
        }
      }
    }

    async showStates(only) {
      this.setState((s) => ({ tab: "states", statesFilter: only ?? s.statesFilter, states: { status: "reading" } }));
      try {
        const { states } = await this.props.api(graphUrl(this.where, "states"));
        if (!this.gone) {
          this.setState({ states: { status: "read", states } });
        }
      } catch (e) {
        if (!this.gone) {
          this.setState({ states: { status: "failed", e } });
        }
      }
    }

    /** The drawing seen through `box`, zoomed by `factor` about a point of
     * it, the box's centre if none. */
    zoom(factor, at) {
      this.setState(({ box, whole }) => {
        const cx = at?.x ?? box.x + box.w / 2;
        const cy = at?.y ?? box.y + box.h / 2;
        const w = Math.min(Math.max(box.w * factor, 60), whole.w * 4);
        const h = (w * box.h) / box.w;
        return { box: { x: cx - ((cx - box.x) * w) / box.w, y: cy - ((cy - box.y) * h) / box.h, w, h } };
      });
    }

    fit = () => this.setState(({ whole }) => ({ box: { x: 0, y: 0, ...whole } }));

    wheel = (event) => {
      event.preventDefault();
      const { box } = this.state;
      const r = event.currentTarget.getBoundingClientRect();
      const at = {
        x: box.x + ((event.clientX - r.left) / r.width) * box.w,
        y: box.y + ((event.clientY - r.top) / r.height) * box.h,
      };
      this.zoom(event.deltaY > 0 ? 1.15 : 1 / 1.15, at);
    };

    pointerDown = (event) => {
      if (event.target.closest(".graph-node")) {
        return;
      }
      this.dragging = { x: event.clientX, y: event.clientY, box: { ...this.state.box } };
      event.currentTarget.setPointerCapture(event.pointerId);
    };

    pointerMove = (event) => {
      const { dragging } = this;
      if (!dragging) {
        return;
      }
      const r = event.currentTarget.getBoundingClientRect();
      const { box } = this.state;
      this.setState({
        box: {
          ...dragging.box,
          x: dragging.box.x - ((event.clientX - dragging.x) / r.width) * box.w,
          y: dragging.box.y - ((event.clientY - dragging.y) / r.height) * box.h,
        },
      });
    };

    pointerUp = () => {
      this.dragging = null;
    };

    /** The drawing, which can be moved and zoomed, and its tools. */
    drawing() {
      const { answer, box, chosen } = this.state;
      return [
        h(
          "div",
          { key: "tools", className: "graph-tools" },
          h("button", { type: "button", onclick: () => this.zoom(1 / 1.3) }, "Zoom in"),
          h("button", { type: "button", onclick: () => this.zoom(1.3) }, "Zoom out"),
          h("button", { type: "button", onclick: this.fit }, "Fit"),
        ),
        h(
          "div",
          { key: "canvas", className: "graph-canvas" },
          h(
            "svg",
            {
              class: "graph-drawing",
              role: "img",
              viewBox: `${box.x} ${box.y} ${box.w} ${box.h}`,
              "aria-label": answer ? `${counted(answer.nodes.length, "block")} and ${counted(answer.wires.length, "wire")}` : undefined,
              onwheel: this.wheel,
              onpointerdown: this.pointerDown,
              onpointermove: this.pointerMove,
              onpointerup: this.pointerUp,
            },
            answer
              ? h(Shapes, { answer, chosen: chosen?.id ?? null, onNode: this.chooseNode, onWire: this.chooseWire })
              : null,
          ),
        ),
      ];
    }

    /** The chosen node or wire, or, with none, a way in. */
    side() {
      const { chosen, own } = this.state;
      const { api, show, inDesign, openBlocks, openEditor } = this.props;
      const { where } = this;
      if (chosen?.node) {
        const { node } = chosen;
        return (node.stack ?? []).length > 0
          ? h(StackPane, { key: chosen.id, node, onAsk: this.askAround })
          : h(NodePane, {
              key: chosen.id,
              node,
              where,
              api,
              show,
              inDesign,
              openBlocks,
              openEditor,
              onAsk: this.askAround,
              onStates: (id) => this.showStates(id),
            });
      }
      if (chosen) {
        return h(WirePane, { key: chosen.id, route: chosen.route, places: chosen.places, where, api, show, inDesign, openBlocks });
      }
      return h(
        Fragment,
        null,
        h("p", { className: "hint" }, "Choose a block to see what it is, as it is written, and to ask about it."),
        own.length === 0
          ? null
          : [
              h("h3", { key: "h" }, "The design's own"),
              h("p", { key: "p", className: "hint" }, "Each is what it starts from: choose one to see what leads to it and what follows."),
              ...[...new Set(own.map((n) => n.kind))].sort().map((k) =>
                h(
                  "div",
                  { key: k, className: "graph-own" },
                  h("h4", null, cap(k.replace("_", " "))),
                  h(
                    "ul",
                    null,
                    own
                      .filter((n) => n.kind === k)
                      .map((n) =>
                        h(
                          "li",
                          { key: n.id },
                          h(
                            "button",
                            { type: "button", onclick: () => this.askAround({ kind: "around", focus: n.id, look: "both" }) },
                            label(n),
                          ),
                        ),
                      ),
                  ),
                ),
              ),
            ],
      );
    }

    findings() {
      const f = this.state.findings;
      if (!f) {
        return null;
      }
      if (f.status === "reading") {
        return h("p", { className: "hint" }, "Looking…");
      }
      if (f.status === "failed") {
        return h("p", { className: "said error" }, f.e.message);
      }
      if (f.findings.length === 0) {
        return h("p", null, "Nothing found: every event sent is heard, everything declared is used, and every attribute changed is read.");
      }
      const keys = keysOf(f.findings.map((x) => `${x.node} ${x.message}`));
      return h(
        "ul",
        null,
        f.findings.map((x, i) =>
          h(
            "li",
            { key: keys[i] },
            h("strong", null, x.message),
            h("p", { className: "hint" }, x.help),
            x.file ? h("p", null, h("code", null, `${x.file}:${x.line}`)) : null,
            h(
              "button",
              { type: "button", onclick: () => this.askAround({ kind: "around", focus: x.node, look: "both" }) },
              "Show it",
            ),
          ),
        ),
      );
    }

    states() {
      const { states, statesFilter } = this.state;
      if (!states) {
        return null;
      }
      if (states.status === "reading") {
        return h("p", { className: "hint" }, "Looking…");
      }
      if (states.status === "failed") {
        return h("p", { className: "said error" }, states.e.message);
      }
      const want = statesFilter.trim().toLowerCase();
      const chosen = states.states.filter((m) => !want || m.id.toLowerCase().includes(want));
      return chosen.length === 0
        ? h("p", { className: "hint" }, "No flag, choice or status matches.")
        : h("div", null, chosen.map((m) => h(Machine, { key: m.id, m })));
    }

    /** The view beside a form in the Editor (see The local graph in the
     * Editor in PAGE.md): the drawing around one block, a step or two each
     * way, and what is chosen of it, with nothing else read or asked. */
    local({ form, said, hidden, answer }) {
      const steps = form.steps || "1";
      return h(
        "div",
        { className: "graph-view graph-local" },
        h(
          "div",
          { className: "graph-local-bar" },
          h("span", { className: "graph-local-what" }, "Around it:"),
          ["1", "2"].map((n) =>
            h(
              "button",
              { key: n, type: "button", "aria-pressed": String(steps === n), onclick: () => this.ask({ steps: n }) },
              n === "1" ? "A step each way" : "Two steps each way",
            ),
          ),
          h("p", { className: said.error ? "said error" : "said", role: "status" }, said.text),
        ),
        h(
          "div",
          { className: "graph-body" },
          h(
            "div",
            { className: "graph-main" },
            this.drawing(),
            h(Key, { answer, hidden, onToggle: this.toggle, onShowAll: this.showAll }),
          ),
          h("aside", { className: "graph-side panel", "aria-live": "polite" }, this.side()),
        ),
      );
    }

    render({ back, name, local }, { form, said, tab, hidden, answer, own, blocks, statesFilter }) {
      if (local) {
        return this.local({ form, said, hidden, answer });
      }
      return h(
        "main",
        { className: "graph-view" },
        back
          ? h("header", { className: "graph-header" }, h("h1", null, `Graph · ${name}`), h("button", { type: "button", onclick: back }, "Back"))
          : null,
        h(Tabs, {
          tab,
          onTab: (name) => this.setState({ tab: name }),
          onFindings: () => this.showFindings(),
          onStates: (only) => this.showStates(only),
        }),
        h(
          "section",
          { className: "graph-pane", hidden: tab !== "graph" },
          h(AskForm, {
            form,
            blocks,
            ownOffered: Boolean(this.where.design) && own.length > 0,
            onField: (changes) => {
              this.touched = true;
              this.setState({ form: { ...form, ...changes } });
            },
            onSubmit: () => {
              this.touched = true;
              this.ask();
            },
          }),
          h("p", { className: said.error ? "said error" : "said", role: "status" }, said.text),
          h(
            "div",
            { className: "graph-body" },
            h(
              "div",
              { className: "graph-main" },
              this.drawing(),
              h(Key, { answer, hidden, onToggle: this.toggle, onShowAll: this.showAll }),
            ),
            h("aside", { className: "graph-side panel", "aria-live": "polite" }, this.side()),
          ),
        ),
        h("section", { className: "graph-pane", hidden: tab !== "findings" }, h("div", { className: "graph-list" }, this.findings())),
        h(
          "section",
          { className: "graph-pane", hidden: tab !== "states" },
          h(
            "label",
            null,
            "Only those named",
            h("input", {
              type: "search",
              autocomplete: "off",
              spellcheck: false,
              value: statesFilter,
              oninput: (event) => this.setState({ statesFilter: event.target.value }),
            }),
          ),
          h("div", { className: "graph-list" }, this.states()),
        ),
      );
    }
  }

  // Where each opened view is drawn, so the next in the same place ends the last
  const roots = new WeakMap();

  /**
   * Opens the view in `app`, for one game system and scenario, or for a
   * design, whose `design` is its id.
   * `api(path)` asks the server; `show` shows elements in the page's
   * dialog; `back()` leaves, and without it the view has no header, as in
   * the workshop's tab. For a design, `inDesign(file)` says whether a file
   * is the design's, and `openBlocks(file, line)` goes to it in the Files tab's blocks.
   * It is drawn by Preact into a root of its own in `app`, made afresh at
   * each opening, so it starts with nothing chosen, and never compares
   * with what has gone from `app`.
   */
  function open({ app, api, show, back, system, scenario, name, design, inDesign, openBlocks, openEditor, focus }) {
    const old = roots.get(app);
    if (old) {
      render(null, old);
    }
    const root = document.createElement("div");
    root.className = "dom graph-root";
    roots.set(app, root);
    app.replaceChildren(root);
    render(h(Graph, { api, show, back, system, scenario, name, design, inDesign, openBlocks, openEditor, focus }), root);
  }

  /** The graph around one block of a design, for the Editor to put beside
   * the block's form: a component, drawn into the Editor's own, which reads
   * only what it shows, when it is shown. */
  function Local(props) {
    return h(Graph, { ...props, local: true });
  }

  // The highlighting is shared, e.g. by the workshop's blocks
  return { open, highlight, Local };
})();
