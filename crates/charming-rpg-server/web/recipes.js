// Recipes (see Recipes in the workshop in docs/page/gm-screen.md): a feature a game system offers a GM,
// such as a trap or a way on, made by answering a few questions. The
// dialog asks the recipe's questions, each as its kind says: a number, a
// text, a choice, or a point, a line or an area picked on a place's map.
// Beside them it shows the blocks the recipe will write with the answers so
// far, as the server writes them; Done puts them in the design's files, as
// one change, which is kept and checked. It knows no game: the questions
// and the blocks are the game's.
import { show as showDialog } from "./dialogs.js";
import { MapPanel } from "./map.js";
import { Picker } from "./picker.js";
import { Component, Fragment, h, hbutton, hnamed } from "./vdom.js";

export const Recipes = (() => {
  /** Waits this long after the last answer before asking what it makes. */
  const SHOW_AFTER_MS = 350;
  /** A choice of more than this many options is a searchable picker. */
  const LONG_CHOICE = 12;
  const ON_MAP = new Set(["point", "line", "area"]);

  /** Cells, corners or sides as typed: `3, 4; 5, 6`, each a list of numbers. */
  const typedCells = (text, width) =>
    text
      .split(";")
      .map((part) => part.trim())
      .filter(Boolean)
      .map((part) => part.split(/[\s,]+/).filter(Boolean))
      .filter((parts) => parts.length === width && parts.every((n) => /^-?\d+(\.\d+)?$/.test(n)));
  const cellsText = (cells) => cells.map((c) => c.join(", ")).join("; ");
  /** "an" before a word which starts with a vowel, e.g. "an entity". */
  const article = (word) => (/^[aeiou]/i.test(word) ? "an" : "a");
  const PAD = 4;
  const same = (a, b) => a.length === b.length && a.every((n, i) => String(n) === String(b[i]));

  /** A question the dice answered, with what they showed: "2 (rolled 2d6kl1: (5), 2 = 2)". */
  const rolledWords = (r) => {
    const added = Number(r.added) ? ` + ${r.added}` : "";
    const row = r.said ? `, ${r.table ?? "table"}: ${r.said}` : "";
    return `${r.answer} (rolled ${r.dice}: ${r.faces}${added} = ${r.total}${row})`;
  };

  /** An answer in words, as the GM gave it: a choice by its label, a point,
   * a line or an area by its map's name. */
  const inWords = (a, value, placeName) => {
    if (value === undefined || value == null || value === "") {
      return "—";
    }
    if (a.options && a.labels) {
      const i = a.options.findIndex((o) => String(o) === String(value));
      return i < 0 ? String(value) : a.labels[i];
    }
    if (a.kind === "bool") {
      return value ? "yes" : "no";
    }
    if (a.kind === "point") {
      return `${value.x}, ${value.y} in ${placeName(value.map)}`;
    }
    if (a.kind === "area") {
      return `${value.cells.length} cell${value.cells.length === 1 ? "" : "s"} of ${placeName(value.map)}`;
    }
    if (a.kind === "line") {
      const n = (value.points ?? value.edges ?? []).length;
      return `a line of ${n} ${value.points ? "corner" : "side"}${n === 1 ? "" : "s"} in ${placeName(value.map)}`;
    }
    return String(value);
  };

  /** What an ask's `raw` is, as the server takes it: a choice as its
   * option, a number as one if it is whole, a text trimmed, a check as
   * true or false, and `undefined` for what is not answered. */
  const answerOf = (a, raw) => {
    if (a.kind === "bool") {
      return raw === true;
    }
    if (a.options) {
      const i = a.options.findIndex((o) => String(o) === raw);
      return i < 0 ? undefined : a.options[i];
    }
    const v = String(raw ?? "").trim();
    if (v === "") {
      return undefined;
    }
    return a.kind === "number" && /^-?\d+$/.test(v) ? Number(v) : v;
  };

  /** A number, a text, true or false, or a choice of keys, as it is
   * typed or chosen: `raw` is what the field holds, `set(raw)` what to do
   * when it changes. */
  function Plain({ a, raw, set }) {
    const label = a.label ?? a.name;
    const def = a.default ?? null;
    if (a.kind === "bool") {
      return h("label", { className: "rc-check" }, h("input", { type: "checkbox", checked: raw === true, onchange: (event) => set(event.target.checked) }), ` ${label}`);
    }
    if (a.options) {
      const labels = a.labels ?? a.options.map(String);
      if (a.options.length > LONG_CHOICE) {
        // Hundreds of monsters are found by typing, as an item is
        return h(
          "div",
          { className: "rc-choice", role: "group", "aria-label": label },
          h("span", null, label),
          Picker.view({
            key: `ask-${a.name}`,
            label,
            searchLabel: `Find ${label.toLowerCase()}`,
            placeholder: `Find ${label.toLowerCase()}`,
            compact: true,
            searchFrom: 0,
            chosen: raw === "" || raw == null ? [] : [String(raw)],
            items: a.options.map((o, i) => ({ id: String(o), label: labels[i], key: String(o) })),
            onPick: (item) => set(item.id),
          }),
        );
      }
      const none = a.options.length === 0 ? h("span", { className: "hint" }, a.kind === "place" ? " The scenario has no places yet." : " There are none to choose.") : null;
      return h(
        "label",
        null,
        label,
        h(
          "select",
          { value: raw, onchange: (event) => set(event.target.value) },
          ...(def == null ? [h("option", { key: "", value: "" }, "Choose…")] : []),
          ...a.options.map((o, i) => h("option", { key: String(o), value: String(o) }, labels[i])),
        ),
        none,
      );
    }
    return h(
      "label",
      null,
      label,
      h("input", {
        autocomplete: "off",
        spellcheck: a.kind === "text",
        inputMode: a.kind === "number" ? "decimal" : null,
        placeholder: def == null ? null : `default ${def}`,
        value: raw,
        oninput: (event) => set(event.target.value),
      }),
    );
  }

  /** What a place's map has, drawn: its cells, areas, walls, doors and
   * who stands there. It is the same while the place is, so a point, line
   * or area being picked does not draw it again. */
  class Ground extends Component {
    shouldComponentUpdate(next) {
      return next.map !== this.props.map || next.shape !== this.props.shape;
    }

    render({ map, shape }) {
      const outline = (at) => shape.outline(at).map(([x, y]) => `${x},${y}`).join(" ");
      const pointsOf = (list) => list.map((p) => shape.corner(p)).map(({ x, y }) => `${x},${y}`).join(" ");
      return h(
        Fragment,
        null,
        ...shape.cells().map((at) => h("polygon", { points: outline(at), class: "en-cell" })),
        ...(map.regions ?? []).flatMap((r) => [
          ...(r.cells ?? []).map((at) => h("polygon", { points: outline(at), class: "en-region" }, h("title", null, r.label))),
          // Named, so a GM can tell the stair from the door
          ...(r.cells?.length
            ? [
                (() => {
                  const { x, y } = shape.centre(r.cells[0]);
                  // Ended at the map's edge, where its words would be cut off
                  const late = x > shape.width * 0.6;
                  return h("text", { x: late ? x + shape.unitWidth * 0.5 : x, y: y - shape.unitWidth * 0.3, class: "en-region-label", "text-anchor": late ? "end" : "middle" }, r.label);
                })(),
              ]
            : []),
        ]),
        ...(map.walls ?? []).filter((w) => w.points?.length).map((w) => h("polyline", { points: pointsOf(w.points), class: "en-wall" })),
        // Doors and gates already placed, so a new one is not put on one
        ...(map.barriers ?? []).flatMap((b) => {
          const stretches = b.edges ? b.edges.map((edge) => shape.edge(edge).map(({ x, y }) => `${x},${y}`).join(" ")) : [pointsOf(b.points ?? [])];
          return stretches.filter(Boolean).map((points) => h("polyline", { points, class: "rc-placed" }, h("title", null, b.name)));
        }),
        ...(map.tokens ?? []).map((t) => {
          const { x, y } = shape.centre(t.at);
          return h("circle", { cx: x, cy: y, r: shape.unitWidth * 0.38, class: "en-token" }, h("title", null, t.name));
        }),
      );
    }
  }

  /** A point, a line or an area, picked on a place's map, or typed. What is
   * picked, and the text beside it which says the same, are its own, and
   * `set` is told the answer. `fixed` leaves out the choice of map, for one
   * chosen elsewhere, as Add a place chooses where a site goes. */
  class OnMap extends Component {
    // Cells, corners or a hex map's sides, as picked, and the words beside
    // the map which say the same
    state = { which: this.props.first ?? this.props.places[0]?.key, picked: [], text: "", scale: 1 };
    // The drawing's width in its units, and the width of the numbers beside it in pixels
    drawn = { width: 100, room: 0 };
    // Cells painted, with "add" or "remove" while the pointer is down
    painting = null;

    // The map is drawn smaller than its own units, so its area names are
    // sized in them for the page's small text on the screen
    fit = (svg) => {
      this.observer?.disconnect();
      this.svg = svg;
      if (svg) {
        this.observer = new ResizeObserver(() => this.scaleNames());
        this.observer.observe(svg);
      }
    };

    scaleNames() {
      const { svg } = this;
      const wide = svg?.clientWidth;
      if (wide) {
        // The map's drawing, and the room its numbers take along two edges,
        // which is in the page's pixels, are to fit the width
        const scale = (this.drawn.width + 2 * PAD) / Math.max(1, wide - this.drawn.room);
        svg.style.setProperty("--rc-scale", String(scale));
        if (Math.abs(scale - this.state.scale) > 0.01 * scale) {
          this.setState({ scale });
        }
      }
    }

    componentDidUpdate() {
      this.scaleNames();
    }

    componentWillUnmount() {
      this.observer?.disconnect();
    }

    place = () => this.props.places.find((p) => p.key === this.state.which);
    hexLine = () => this.props.a.kind === "line" && this.place().map.grid.kind === "hex";
    width = () => (this.hexLine() ? 3 : 2);

    answer(picked = this.state.picked, which = this.state.which) {
      if (!picked.length) {
        return undefined;
      }
      const n = (c) => c.map(Number);
      const { kind } = this.props.a;
      if (kind === "point") {
        return { map: which, x: Number(picked[0][0]), y: Number(picked[0][1]) };
      }
      if (kind === "area") {
        return { map: which, cells: picked.map(n) };
      }
      return this.hexLine() ? { map: which, edges: picked.map(n) } : { map: which, points: picked.map(n) };
    }

    /** What is picked changed: its words follow it, unless they are what
     * was typed. */
    changed(picked, { fromTyped = false, which = this.state.which } = {}) {
      this.setState(fromTyped ? { picked } : { picked, text: cellsText(picked), which });
      this.props.set(this.answer(picked, which));
    }

    pointAt = (event) => {
      const m = event.currentTarget.getScreenCTM();
      return m ? new DOMPoint(event.clientX, event.clientY).matrixTransform(m.inverse()) : null;
    };

    // An area is painted: a press on a cell not picked adds those the
    // pointer goes over, and on one picked takes them away
    paint(cell) {
      const { picked } = this.state;
      const had = picked.some((c) => same(c, cell));
      if (this.painting === "add" && !had) {
        this.setState({ picked: [...picked, cell], text: cellsText([...picked, cell]) });
        return;
      }
      if (this.painting === "remove" && had) {
        const left = picked.filter((c) => !same(c, cell));
        this.setState({ picked: left, text: cellsText(left) });
      }
    }

    down = (event) => {
      const pt = this.pointAt(event);
      if (!pt) {
        return;
      }
      event.preventDefault();
      if (this.props.a.kind === "area") {
        const cell = MapPanel.shapeOf(this.place().map.grid).at(pt.x, pt.y);
        if (cell) {
          this.painting = this.state.picked.some((c) => same(c, cell)) ? "remove" : "add";
          this.paint(cell);
          event.currentTarget.setPointerCapture(event.pointerId);
        }
      }
    };

    move = (event) => {
      if (!this.painting) {
        return;
      }
      const pt = this.pointAt(event);
      const cell = pt && MapPanel.shapeOf(this.place().map.grid).at(pt.x, pt.y);
      if (cell) {
        this.paint(cell);
      }
    };

    up = (event) => {
      // The cells painted so far are drawn as they are painted, the ground
      // not at all (it is drawn only when the place changes); the answer is
      // sent when the pointer is let go, not as it goes over each cell
      if (this.painting) {
        this.painting = null;
        this.props.set(this.answer());
        return;
      }
      const pt = this.pointAt(event);
      if (!pt) {
        return;
      }
      const { a } = this.props;
      const { picked } = this.state;
      const shape = MapPanel.shapeOf(this.place().map.grid);
      if (a.kind === "point") {
        const cell = shape.at(pt.x, pt.y);
        if (cell) {
          this.changed([cell]);
        }
      } else if (a.kind === "line" && this.hexLine()) {
        const side = shape.edgeNear(pt.x, pt.y);
        if (side) {
          this.changed(picked.some((s) => same(s, side)) ? picked.filter((s) => !same(s, side)) : [...picked, side.map(String)]);
        }
      } else if (a.kind === "line") {
        const corner = shape.cornerNear?.(pt.x, pt.y);
        if (corner) {
          // The last corner again takes it off
          this.changed(picked.length && same(picked.at(-1), corner) ? picked.slice(0, -1) : [...picked, corner]);
        }
      }
    };

    render({ a, places }, { which, picked, text }) {
      const label = a.label ?? a.name;
      if (places.length === 0) {
        return h("div", null, h("span", null, label), h("p", { className: "hint" }, "The scenario has no place with a map drawn here. Add a place with a map, then come back."));
      }
      const place = this.place();
      const { map } = place;
      const shape = MapPanel.shapeOf(map.grid);
      const hex = this.hexLine();
      const pad = PAD;
      const scale = this.state.scale;
      // The numbers x and y are typed as: each column along the top and each
      // row down the side, as far apart as the page's small text needs
      const axes = shape.axes?.() ?? { across: [], down: [] };
      const spot = (cell) => (a.kind === "line" && !hex && map.grid.kind === "square" ? shape.corner(cell) : shape.centre(cell));
      const thin = (list, along, gap) => {
        let last = -Infinity;
        return list
          .map((n) => ({ ...n, ...spot(n.at) }))
          .filter((n) => {
            const kept = n[along] - last >= gap;
            if (kept) {
              last = n[along];
            }
            return kept;
          });
      };
      const wideText = Math.max(1, ...axes.down.map((n) => n.text.length));
      // About 0.85rem of 16px text, so a digit is 8px across
      const room = wideText * 8 + 10;
      this.drawn = { width: shape.width, room };
      const across = thin(axes.across, "x", Math.max(...axes.across.map((n) => n.text.length), 1) * 9 * scale + 6 * scale);
      const down = thin(axes.down, "y", 16 * scale);
      const outline = (at) => shape.outline(at).map(([x, y]) => `${x},${y}`).join(" ");
      let line = null;
      if (a.kind === "line" && hex) {
        line = picked.map((side) => {
          const [p, q] = shape.edge(side.map(Number));
          return h("line", { x1: p.x, y1: p.y, x2: q.x, y2: q.y, class: "rc-line" });
        });
      } else if (a.kind === "line" && picked.length) {
        const corners = picked.map((p) => shape.corner(p));
        line = [
          h("polyline", { points: corners.map(({ x, y }) => `${x},${y}`).join(" "), class: "rc-line" }),
          ...corners.map(({ x, y }) => h("circle", { cx: x, cy: y, r: shape.unitWidth * 0.12, class: "rc-corner" })),
        ];
      } else if (a.kind !== "line") {
        line = picked.map((at) => h("polygon", { points: outline(at), class: "rc-picked" }));
      }
      return h(
        "fieldset",
        { className: "rc-on-map" },
        h("legend", null, label),
        this.props.fixed ? null : h(
          "label",
          null,
          "Map",
          hnamed(
            h(
              "select",
              {
                value: which,
                onchange: (event) => {
                  this.changed([], { which: event.target.value });
                },
              },
              ...places.map((p) => h("option", { key: p.key, value: p.key }, p.name ?? p.key)),
            ),
            `Map for ${label}`,
          ),
        ),
        h(
          "figure",
          { className: "en-figure rc-figure" },
          h(
            "svg",
            {
              class: "en-map rc-map",
              ref: this.fit,
              viewBox: `${-pad - room * scale} ${-pad - 18 * scale} ${shape.width + pad * 2 + room * scale} ${shape.height + pad * 2 + 18 * scale}`,
              role: "img",
              "aria-label": `Map of ${place.name ?? place.key}, for ${label}`,
              onpointerdown: this.down,
              onpointermove: this.move,
              onpointerup: this.up,
            },
            h(Ground, { map, shape }),
            line,
            ...across.map((n) => h("text", { key: `x${n.text}`, x: n.x, y: -6 * scale, class: "rc-axis", "text-anchor": "middle" }, n.text)),
            ...down.map((n) => h("text", { key: `y${n.text}`, x: -6 * scale, y: n.y, class: "rc-axis", "text-anchor": "end", "dominant-baseline": "central" }, n.text)),
          ),
          h(
            "figcaption",
            { className: "hint" },
            `${{
              point:
                map.grid.kind === "hex"
                  ? "Click the cell, or type it as q, r, as the cells along the edges are numbered."
                  : "Click the cell, or type it as x, y: x is along the top and y down the side.",
              line: "Click each corner along it, or type them as x, y; x, y. The last again takes it off.",
              area: "Click or drag over the cells, again to take them off, or type them as x, y; x, y.",
            }[a.kind]} Shaded and named: its areas. Dots: who stands there, by name when pointed at.`,
          ),
        ),
        h(
          "div",
          { className: "rc-typed-row" },
          hnamed(
            h("input", {
              autocomplete: "off",
              spellcheck: false,
              className: "rc-typed",
              placeholder: a.kind === "point" ? "x, y" : "x, y; x, y",
              value: text,
              oninput: (event) => {
                let typed = typedCells(event.target.value, this.width());
                if (a.kind === "point") {
                  typed = typed.slice(0, 1);
                }
                this.setState({ text: event.target.value });
                this.changed(typed, { fromTyped: true });
              },
            }),
            `${label}, typed`,
          ),
          hbutton("Clear", () => this.changed([]), "small"),
        ),
      );
    }
  }

  /** The recipe's questions, and what they make, in the dialog: each
   * answer is kept here, and what the answers so far make is asked of the
   * server soon after the last. */
  class Ask extends Component {
    // Each ask's answer, as the server takes it, or none
    answers = {};
    // What each plain ask holds, as it is typed or chosen
    raw = {};
    // What the server said is wrong with an ask, by its name
    problems = {};
    // What it makes: null while it is not to be had, else the server's answer
    made = null;
    // Said in What it makes: the words, or what was made, or what failed
    note = null;
    // Why Done cannot be pressed yet, beside it
    waiting = "";
    finishing = false;
    asking = 0;
    timer = null;

    constructor(props) {
      super(props);
      const { recipe, typed } = props;
      for (const a of recipe.asks) {
        if (ON_MAP.has(a.kind)) {
          continue;
        }
        const def = a.default ?? null;
        this.raw[a.name] = a.kind === "bool" ? def === true : a.options ? (def == null ? "" : String(def)) : a.name === "name" && typed ? typed : "";
        const value = answerOf(a, this.raw[a.name]);
        if (value !== undefined) {
          this.answers[a.name] = value;
        }
      }
    }

    componentDidMount() {
      // Wider, for the map beside what it makes, until it is closed
      const dialog = document.getElementById("dialog");
      dialog.classList.add("with-recipe");
      dialog.addEventListener(
        "close",
        () => {
          clearTimeout(this.timer);
          this.stopped = true;
          dialog.classList.remove("with-recipe");
        },
        { once: true },
      );
      this.look();
    }

    componentWillUnmount() {
      clearTimeout(this.timer);
      this.stopped = true;
    }

    redraw() {
      if (!this.stopped) {
        this.setState({});
      }
    }

    showSoon() {
      this.made = null;
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.look(), SHOW_AFTER_MS);
      this.redraw();
    }

    answered(a, value) {
      if (value === undefined || value === "") {
        delete this.answers[a.name];
      } else {
        this.answers[a.name] = value;
      }
      this.showSoon();
    }

    missing() {
      // A question the dice answer, if it is not answered, is not missing
      return this.props.recipe.asks.filter((a) => this.answers[a.name] === undefined && (a.default == null || a.default === undefined) && !a.rolled);
    }

    placeName = (key) => this.props.places.find((p) => p.key === key)?.name ?? key;

    /** What the answers so far make, from the server. */
    async look() {
      const { recipe, ctx } = this.props;
      const wanted = this.missing();
      this.problems = {};
      if (wanted.length) {
        const answer = `Answer ${wanted.map((a) => a.label ?? a.name).join(", ")}`;
        this.note = { hint: `${answer} to see what it makes.` };
        this.waiting = `${answer} first.`;
        this.redraw();
        return;
      }
      this.waiting = "";
      const mine = ++this.asking;
      this.note = { hint: "Writing it…" };
      this.redraw();
      try {
        const answer = await ctx.api(`/designs/${ctx.id()}/recipes/${recipe.name}/made`, null, { method: "POST", body: { answers: MapPanel.sendable(this.answers), ...(this.props.file ? { file: this.props.file } : {}), ...(this.seed ? { seed: this.seed } : {}) } });
        if (mine !== this.asking || this.stopped) {
          return;
        }
        this.made = answer;
        // What was rolled stays as it was while the answers change, until the GM rolls again
        this.seed = answer.rolled?.length ? answer.seed : undefined;
        this.note = { made: answer };
      } catch (e) {
        if (mine !== this.asking || this.stopped) {
          return;
        }
        const at = e.body?.ask && recipe.asks.some((a) => a.name === e.body.ask) ? e.body.ask : null;
        if (at) {
          this.problems[at] = e.message;
          this.note = { hint: "Nothing yet: one answer is wrong, as it says." };
          this.waiting = `${recipe.asks.find((a) => a.name === at)?.label ?? at} is wrong, as it says.`;
        } else {
          this.note = { error: e.message };
          this.waiting = "It cannot be made as it is, as What it makes says.";
        }
      }
      this.redraw();
    }

    async done() {
      const { made } = this;
      const { ctx, goTo, places, onMade } = this.props;
      if (!made) {
        return;
      }
      this.finishing = true;
      this.redraw();
      for (const [p, text] of Object.entries(made.files)) {
        ctx.setFile(p, text);
      }
      await ctx.keep();
      ctx.closeDialog();
      // Said by its name and where it is, then shown in its file, which
      // may not be the one open
      const last = made.blocks.at(-1);
      const called = typeof this.answers.name === "string" && this.answers.name.trim() ? this.answers.name.trim() : last.key;
      const where = last.in ? places.find((p) => p.key === last.in)?.name ?? last.in : null;
      const text = made.files[last.file] ?? "";
      const at = text.indexOf(`${last.kind} "${last.key}"`);
      const line = at < 0 ? 1 : text.slice(0, at).split("\n").length;
      goTo?.(last.file, line);
      const words = `${this.props.recipe.label} made: ${called}${where ? `, in ${where}` : ""}, written in ${last.file}.`;
      // Said by whoever asked for it, where it says it itself
      (onMade ?? ctx.told)(words, { file: last.file, line });
    }

    /** What it makes, in words first, each answer as the GM gave it, and
     * what is written where; the blocks themselves folded under them. */
    madeIn() {
      const { recipe } = this.props;
      const { note } = this;
      if (note?.made) {
        const answer = note.made;
        return [
          h(
            "ul",
            { className: "rc-summary" },
            ...recipe.asks.map((a) => {
              const rolled = (answer.rolled ?? []).find((r) => r.ask === a.name);
              return h("li", { key: a.name }, h("strong", null, `${a.label ?? a.name}: `), rolled ? rolledWords(rolled) : inWords(a, this.answers[a.name] ?? a.default, this.placeName));
            }),
          ),
          answer.rolled?.length
            ? h("p", null, h("button", { type: "button", className: "small", onclick: () => { this.seed = undefined; this.showSoon(); } }, "Roll again"), " Answer a rolled question to choose it instead.")
            : null,
          h(
            "p",
            { className: "hint" },
            `It writes ${answer.blocks.map((b) => `${article(b.kind)} ${b.kind}${b.in ? ` in ${this.placeName(b.in)}` : ""}`).join(", ")}, in ${[...new Set(answer.blocks.map((b) => b.file))].join(" and ")}.`,
          ),
          h(
            "details",
            { className: "rc-blocks" },
            h("summary", null, "The blocks, as they will be written"),
            ...answer.blocks.map((b) =>
              h(
                "figure",
                { key: `${b.kind}:${b.key}:${b.file}`, className: "rc-block" },
                h("figcaption", null, `${b.kind} ${b.key}`, h("span", { className: "hint" }, b.in ? ` in ${this.placeName(b.in)}, ${b.file}` : ` in ${b.file}`)),
                h("pre", null, b.text),
              ),
            ),
          ),
        ];
      }
      if (note?.error) {
        return [h("p", { className: "said error" }, note.error)];
      }
      return [h("p", { className: "hint" }, note?.hint ?? "")];
    }

    render({ recipe, places, ctx }) {
      return h(
        Fragment,
        null,
        h(
          "div",
          { className: "rc-scroll" },
          recipe.help ? h("p", { className: "hint" }, recipe.help) : h("span", null),
          h(
            "div",
            { className: "rc-layout" },
            h(
              "div",
              { className: "rc-asks" },
              ...recipe.asks.map((a) =>
                h(
                  "div",
                  { key: a.name, className: "rc-ask" },
                  ON_MAP.has(a.kind)
                    ? h(OnMap, { a, places, first: this.props.first, set: (value) => this.answered(a, value) })
                    : h(Plain, {
                        a,
                        raw: this.raw[a.name],
                        set: (raw) => {
                          this.raw[a.name] = raw;
                          this.answered(a, answerOf(a, raw));
                        },
                      }),
                  h("p", { className: "said error rc-problem", hidden: !this.problems[a.name], role: "alert" }, this.problems[a.name]),
                ),
              ),
            ),
            hnamed(h("section", { className: "rc-made" }, h("h3", null, "What it makes"), ...this.madeIn()), "What it makes"),
          ),
        ),
        h(
          "div",
          { className: "buttons" },
          h("button", { type: "button", className: "main", disabled: !this.made || this.finishing, title: this.waiting || null, onclick: () => this.done() }, "Done"),
          hbutton("Cancel", () => ctx.closeDialog()),
          h("span", { className: "hint rc-waiting" }, this.waiting),
        ),
      );
    }
  }

  /**
   * Recipes for a design: `open(name, { typed })` asks the recipe's
   * questions in the page's dialog, `typed` answering its `name` ask. `ctx`
   * has the workshop's `api`, `id`, `setFile`, `keep`, `closeDialog`,
   * `addPlace`, `show` and `told`, which says what was made.
   */
  /** The design `id`'s places with a map drawn here, from the encounter
   * builder's answer; none for a game without Encounters. */
  async function withMaps(api, id) {
    try {
      const known = MapPanel.points(await api(`/designs/${id}/encounters`));
      return (known.places ?? []).filter((p) => p.map && MapPanel.shapeOf(p.map.grid));
    } catch {
      return [];
    }
  }

  function maker(ctx) {
    const { api } = ctx;

    /** The game's recipes, as last read, for the blocks' new block line. */
    let offered = [];
    let reading = null;
    const load = () => {
      reading = (async () => {
        try {
          offered = (await api(`/designs/${ctx.id()}/recipes`)).recipes ?? [];
        } catch {
          offered = [];
        }
        return offered;
      })();
      return reading;
    };

    /** The recipes, read once: they are the game's, so a change to the
     * design does not change which there are. */
    const known = () => reading ?? load();

    const placesWithMaps = () => withMaps(api, ctx.id());

    /** `show` goes to what it made once done, in its file; the guide,
     * which lists it in the step, does not. `file` is the file the blocks
     * at the top go in, the one the recipe was asked for from. `onMade`, if
     * given, says what was made, `onMade(words, { file, line })`, in place
     * of `told`: the Editor says it with a way to open it. */
    async function open(name, { typed = "", show = true, file = null, onMade = null } = {}) {
      await ctx.keep();
      let read;
      try {
        read = await api(`/designs/${ctx.id()}/recipes`);
      } catch (e) {
        showDialog("A recipe", h("p", { className: "said error" }, e.message));
        return;
      }
      offered = read.recipes ?? [];
      const recipe = offered.find((r) => r.name === name);
      if (!recipe) {
        showDialog("A recipe", h("p", { className: "said error" }, `The game has no recipe called ${name}.`));
        return;
      }
      if (!read.loads) {
        showDialog(
          recipe.label,
          h("p", { className: "said error" }, "The design has errors, listed under Check. A recipe is made into a design with none but its party still to come: put them right, then come back."),
        );
        return;
      }
      const onMaps = recipe.asks.some((a) => ON_MAP.has(a.kind));
      const places = onMaps ? await placesWithMaps() : [];
      if (onMaps && !places.length) {
        // Said before anything is asked, so nothing typed is lost
        showDialog(
          recipe.label,
          h("p", null, `${recipe.label} is put on a map, and the scenario has no place with a map yet.`),
          h("p", null, "Add a place with a map first, then come back to it."),
          h("div", { className: "buttons" }, hbutton("Add a place…", () => ctx.addPlace(), "main")),
        );
        return;
      }
      // Opened on the map written in the file it was asked for from
      const text = file ? ctx.text?.(file) ?? "" : "";
      const first = places.find((p) => new RegExp(`^(map|entity)\\s+"${p.key}"`, "m").test(text))?.key;
      showDialog(recipe.label, h(Ask, { recipe, places, typed, ctx, file, first, goTo: show ? ctx.show : null, onMade }));
    }

    return { load, known, open, offered: () => offered };
  }

  return { maker, OnMap, withMaps };
})();
