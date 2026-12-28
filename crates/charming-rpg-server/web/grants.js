// What a definition gives, and statuses of the design's own: the workshop
// editor's forms for them (see What it gives and Statuses in the Editor in
// PAGE.md). What it gives is written as `grant` blocks apart, each naming
// the definition it is of, so a row of a game's table keeps its row and
// gives beside it, as a spell's row keeps an action beside it. A status is
// a block of the design's, whose parts the form changes and whose rest it
// keeps. It knows no game: every condition, status and number is the game
// system's.
import { openGuide } from "./app.js";
import { elementsOf } from "./designtext.js";
import { chooseKind, openNode } from "./editorkinds.js";
import { Picker } from "./picker.js";
import { Component, Fragment, h, hbutton, hnamed, keysOf } from "./vdom.js";

export const Grants = (() => {
  /** Where the forms write what they make, if the design has none of it. */
  const GIVES_FILE = "gives.charmrpg";
  const STATUS_FILE = "statuses.charmrpg";

  /** What the forms offer, from the design as last kept, asked once until
   * the next keep. */
  const offersOf = (v) => {
    v.offers ??= v.api(`/designs/${v.ctx.id()}/gives`).then((a) => a.offers).catch(() => null);
    return v.offers;
  };

  /** A top-level block's attributes, by key, as written. */
  const valuesOf = (b) => Object.fromEntries(b.body.filter((x) => x.kind === "attribute").map((x) => [x.key, x.value]));

  /** A name as the language writes it, without its kind, e.g. `guarded`
   * for `status.guarded`. */
  const bare = (written) => (written ?? "").replace(/^(status|definition)\./, "");

  /** Each top-level block of one ident in the design's files, as the files
   * come: its file, where it is, its name and itself. */
  const writtenAs = (v, ed, ident) =>
    Object.keys(v.ctx.files()).filter((p) => p.endsWith(".charmrpg")).flatMap((path) =>
      (ed.structure(v, path)?.elements ?? [])
        .map((block, at) => ({ path, at, name: block.labels?.[0], block }))
        .filter(({ block }) => block.kind === "block" && block.ident === ident));

  /** Each grant written apart of `key` in the design's files: its file,
   * where it is, its name and its values as written. */
  const apartOf = (v, ed, key) => {
    return writtenAs(v, ed, "grant")
      .map(({ path, at, name, block }) => ({ path, at, name, values: valuesOf(block) }))
      .filter((g) => bare(g.values.of) === key);
  };

  /** A `when` as the conditions offered, each with what it was given
   * beyond `self` and `bearer`; or null where it is more than those,
   * which the form keeps as written. */
  const parseWhen = (when, conditions) => {
    if (!when) {
      return [];
    }
    const chosen = [];
    for (const part of when.split(/\s*&&\s*/)) {
      const m = /^(\w+)\((.*)\)$/.exec(part.trim());
      const c = m && conditions.find((x) => x.name === m[1]);
      if (!c) {
        return null;
      }
      const args = m[2].split(/\s*,\s*/).filter((a) => a !== "");
      const skip = c.bearer ? 2 : 1;
      if (args[0] !== "self" || (c.bearer && args[1] !== "bearer") || args.length !== skip + c.params.length) {
        return null;
      }
      chosen.push({ name: c.name, args: args.slice(skip) });
    }
    return chosen;
  };

  /** The conditions chosen, as a `when`, or none for Always. */
  const writeWhen = (chosen, conditions) =>
    chosen
      .map((ch) => {
        const c = conditions.find((x) => x.name === ch.name);
        return `${c.name}(${["self", ...(c.bearer ? ["bearer"] : []), ...ch.args].join(", ")})`;
      })
      .join(" && ");

  /** A grant written apart, as text. */
  const grantText = (ed, key, g) => {
    const lines = [["of", `definition.${key}`], [g.kind, g.gives]];
    if (g.label) {
      lines.push(["label", ed.hclString(g.label)]);
    }
    if (g.when) {
      lines.push(["when", g.when]);
    }
    if (g.hidden) {
      lines.push(["hidden", "true"]);
    }
    const wide = Math.max(...lines.map(([k]) => k.length));
    return `grant ${ed.hclString(g.name)} {\n${lines.map(([k, value]) => `  ${k.padEnd(wide)} = ${value}`).join("\n")}\n}\n`;
  };

  /** A name for a new grant, from what it gives, which none of the
   * definition's grants has. */
  const freeName = (taken, gives) => {
    const base = gives.replace(/[^a-z0-9_]/gi, "_").toLowerCase() || "grant";
    let name = base;
    for (let n = 2; taken.includes(name); n++) {
      name = `${base}_${n}`;
    }
    return name;
  };

  /** One grant's form: what it gives, when, its label and whether it is
   * hidden, with Save, and Remove for one written. It keeps what its reader
   * has chosen and typed as the form around it is drawn again, and is made
   * anew, by its key, when the file's grant is not as it was. */
  class GrantForm extends Component {
    constructor(props) {
      super(props);
      const { ed, offers, written } = props;
      const values = written?.values ?? {};
      const kindNow = values.ability ? "ability" : "status";
      this.givesNow = bare(values.ability ?? values.status);
      // Only what one who could hold it can have: a status by what it is
      // on, an ability by who has it
      const chainOf = (ty) => offers.types.find((t) => t.name === ty)?.chain ?? [ty];
      const bearers = props.v.kind?.bearers ?? [];
      const reaches = (of) => !of || bearers.length === 0 || bearers.some((b) => chainOf(b).includes(of));
      this.choices = [
        ...offers.statuses.filter((s) => reaches(s.of)).map((s) => ({ value: `status:${s.name}`, label: s.label, name: s.name, group: "Statuses" })),
        ...offers.abilities.filter((a) => reaches(a.of)).map((a) => ({ value: `ability:${a.name}`, label: a.label, name: a.name, group: "Abilities" })),
      ];
      // When: Always, or the conditions the game offers, all of which must
      // hold; one written otherwise is kept as written
      const parsed = parseWhen(values.when, offers.conditions);
      this.byHand = parsed == null;
      const givesValue = this.givesNow ? `${kindNow}:${this.givesNow}` : "";
      this.state = {
        gives: givesValue,
        ticks: offers.conditions.map((c) => {
          const had = parsed?.find((p) => p.name === c.name);
          return { on: Boolean(had), args: c.params.map((_, i) => ed.unquoted(had?.args[i] ?? "") ?? had?.args[i] ?? "") };
        }),
        written: values.when ?? "",
        label: ed.unquoted(values.label ?? "") ?? values.label ?? "",
        hidden: values.hidden === "true",
        said: "",
      };
    }

    /** What the Nth condition is changed to, as the form says it. */
    tick(i, change) {
      this.setState({ ticks: this.state.ticks.map((t, j) => (j === i ? { ...t, ...change } : t)) });
    }

    save = () => {
      const { v, ed, of: key, itemName, offers, written, taken, done } = this.props;
      const { gives, ticks, label, hidden } = this.state;
      const [kind, name] = gives.split(":");
      if (!name) {
        this.setState({ said: "Choose what it gives." });
        return;
      }
      let when = this.state.written.trim();
      if (!this.byHand) {
        const missing = offers.conditions.findIndex((c, i) => ticks[i].on && ticks[i].args.some((a) => a.trim() === ""));
        if (missing >= 0) {
          const c = offers.conditions[missing];
          this.setState({ said: `${c.label} needs ${c.params[ticks[missing].args.findIndex((a) => a.trim() === "")].label}.` });
          return;
        }
        const chosen = offers.conditions
          .map((c, i) => ({ c, t: ticks[i] }))
          .filter(({ t }) => t.on)
          .map(({ c, t }) => ({
            name: c.name,
            args: c.params.map((p, i) => (p.ty === "number" || p.ty === "bool" ? t.args[i].trim() : ed.hclString(t.args[i]))),
          }));
        when = writeWhen(chosen, offers.conditions);
      }
      const g = {
        name: written?.name ?? freeName(taken, name),
        kind,
        gives: name,
        label: label.trim(),
        when,
        hidden,
      };
      try {
        const path = written?.path ?? GIVES_FILE;
        const text = v.ctx.files()[path] ?? "# What the design's own things give (see What a definition gives in docs/dsl/abilities.md)\n";
        const edit = { edit: "set_block", at: written ? [written.at] : [], text: grantText(ed, key, g) };
        ed.setFile(v, path, ed.edited(v, path, edit, text));
        const what = this.choices.find((c) => c.value === gives)?.label ?? name;
        ed.tell(v, written ? `Changed what ${itemName} gives.` : `${itemName} gives ${what}${when ? ", when its conditions hold" : ""}.`);
        done();
        ed.redraw(v);
      } catch (e) {
        ed.fail(v, e);
      }
    };

    remove = () => {
      const { v, ed, itemName, written, done } = this.props;
      try {
        ed.setFile(v, written.path, ed.edited(v, written.path, { edit: "remove", at: [written.at] }));
        ed.tell(v, `${itemName} no longer gives ${this.givesNow}.`);
        done();
        ed.redraw(v);
      } catch (e) {
        ed.fail(v, e);
      }
    };

    render({ of: key, offers, written }, { gives, ticks, written: byHandText, label, hidden, said }) {
      return h(
        "div",
        { className: "gives-row" },
        // What it gives, chosen from a picker of the statuses and abilities
        // which fit, by name or label
        h("div", { className: "gives-what" }, h("span", { className: "gives-label" }, "Gives"), Picker.view({
            key: "gives",
            label: "Gives",
            searchLabel: "Find what it gives",
            placeholder: "Find a status or ability",
            compact: true,
            searchFrom: 0,
            groups: [{ name: "Statuses", label: "Statuses" }, { name: "Abilities", label: "Abilities" }],
            chosen: gives ? [gives] : [],
            items: this.choices.map((c) => ({ id: c.value, label: c.label, key: c.name, end: c.name, group: c.group })),
            onPick: (item) => this.setState({ gives: item.id }),
          })),
        h(
          "fieldset",
          { className: "gives-when" },
          h("legend", null, "When"),
          this.byHand
            ? h(
                "label",
                null,
                "As written, kept as it is",
                h("textarea", {
                  rows: 2,
                  value: byHandText,
                  spellcheck: false,
                  "aria-label": "When, as written",
                  oninput: (event) => this.setState({ written: event.target.value }),
                }),
              )
            : h("p", { className: "hint" }, "Always, unless one or more of these is ticked: all must hold."),
          ...(this.byHand
            ? []
            : offers.conditions.map((c, i) =>
                h(
                  "div",
                  { key: c.name, className: "gives-condition" },
                  h(
                    "label",
                    null,
                    h("input", { type: "checkbox", checked: ticks[i].on, onchange: (event) => this.tick(i, { on: event.target.checked }) }),
                    ` ${c.label}`,
                  ),
                  ...c.params.map((p, j) => {
                    const set = (event) => this.tick(i, { args: ticks[i].args.map((a, k) => (k === j ? event.target.value : a)) });
                    return h(
                      "label",
                      { key: j },
                      ` ${p.label}`,
                      p.options.length
                        ? h("select", { value: ticks[i].args[j], onchange: set }, ...p.options.map((o) => h("option", { key: o, value: o }, o)))
                        : h("input", { value: ticks[i].args[j], autocomplete: "off", inputMode: p.ty === "number" ? "decimal" : "text", oninput: set }),
                    );
                  }),
                ),
              )),
        ),
        h(
          "label",
          null,
          "Label, what its sheet says it gives",
          h("input", { value: label, autocomplete: "off", "aria-label": "Label", oninput: (event) => this.setState({ label: event.target.value }) }),
        ),
        h(
          "label",
          null,
          h("input", { type: "checkbox", checked: hidden, onchange: (event) => this.setState({ hidden: event.target.checked }) }),
          " Hidden from the player until it is given",
        ),
        h(
          "div",
          { className: "buttons" },
          hbutton(written ? "Save" : "Add it", this.save, "main"),
          written ? hnamed(hbutton("Remove", this.remove), `Remove what ${key} gives: ${this.givesNow}`) : null,
        ),
        h("p", { className: "hint", role: "status" }, said),
      );
    }
  }

  /** Asks what the forms offer, once until the next keep, and says it to
   * `this` as it comes, for the parts of a form which show it. */
  class Offered extends Component {
    componentWillUnmount() {
      this.gone = true;
    }

    ask(v) {
      const asked = offersOf(v);
      if (asked !== this.asked) {
        this.asked = asked;
        asked.then((offers) => {
          if (!this.gone && this.asked === asked) {
            this.setState({ offers });
          }
        });
      }
    }
  }

  /** The form's What it gives: each grant written apart, to change; those
   * the definition or the game writes, said with where; and Add. */
  class Gives extends Offered {
    // How many times Add has been pressed, a new form each; 0 for none
    state = { offers: undefined, adding: 0 };

    render({ v, ed, of: key, itemName }, { offers, adding }) {
      this.ask(v);
      if (offers === undefined) {
        return h("fieldset", { className: "gives" }, h("legend", null, "What it gives"), h("p", { className: "hint" }, "Reading what the game offers…"));
      }
      if (!offers) {
        return h(
          "fieldset",
          { className: "gives" },
          h("legend", null, "What it gives"),
          h("p", { className: "hint" }, "What it gives can be chosen once the design loads."),
        );
      }
      const apart = apartOf(v, ed, key);
      const elsewhere = (offers.grants[key] ?? []).filter((g) => !g.apart);
      const taken = [...apart.map((g) => g.name), ...elsewhere.map((g) => g.name)];
      const form = (g, id) =>
        h(GrantForm, { key: id, v, ed, of: key, itemName, offers, written: g, taken, done: () => this.setState({ adding: 0 }) });
      // Each of those written apart by where it is and what it says, so one
      // changed in the text is drawn anew, and the others keep what is typed
      const apartKeys = keysOf(apart.map((g) => `${g.path}:${g.name}:${JSON.stringify(g.values)}`));
      return h(
        "fieldset",
        { className: "gives" },
        h("legend", null, "What it gives"),
        h("p", { className: "hint" }, "A status or an ability it gives whoever holds it, perhaps while a condition holds."),
        h(
          Fragment,
          null,
          ...elsewhere.map((g, i) =>
            h("p", { key: `${g.file}:${g.line}:${i}` }, `${g.label ?? g.gives}`, h("span", { className: "hint" }, ` ${g.kind} ${g.gives}${g.when ? `, when ${g.when}` : ""}; written in ${g.file}:${g.line}`))
          ),
        ),
        h(Fragment, null, ...apart.map((g, i) => form(g, apartKeys[i]))),
        h("div", null, adding ? form(null, `new:${adding}`) : null),
        h("div", { className: "buttons" }, hbutton("Add what it gives", () => this.setState({ adding: adding + 1 }))),
      );
    }
  }

  /** What one of the game's own gives, to read: each grant, said with
   * when and where it is written. */
  class Given extends Offered {
    state = { offers: undefined };

    render({ v, of: key }, { offers }) {
      this.ask(v);
      const grants = offers?.grants[key] ?? [];
      return h(
        "fieldset",
        { className: "gives", disabled: true },
        h("legend", null, "What it gives"),
        ...(offers === undefined
          ? []
          : grants.length
          ? grants.map((g, i) =>
              h("p", { key: `${g.file}:${g.line}:${i}` }, `${g.label ?? g.gives}`, h("span", { className: "hint" }, ` ${g.kind} ${g.gives}${g.when ? `, when ${g.when}` : ", always"}${g.hidden ? ", hidden until it is given" : ""}; written in ${g.file}:${g.line}`))
            )
          : [h("p", { key: "none", className: "hint" }, "Nothing, by a grant.")]),
      );
    }
  }

  const section = (v, ed, key, itemName = key) => h(Gives, { v, ed, of: key, itemName });

  const given = (v, ed, key) => h(Given, { v, ed, of: key });

  // Statuses of the design's own, a kind of the editor's own for every game

  /** The design's own statuses: each block, its file and where. */
  const ownStatuses = (v, ed) => writtenAs(v, ed, "status");

  /** The Statuses kind: the design's own to change, the game's to copy,
   * and New. */
  const chooseStatuses = async (v, ed, open = null) => {
    const { el, button, named, listPane } = v;
    v.kind = null;
    // No entry of a kind is chosen here, so none is drawn over a status's
    // form as the tab is shown again
    v.chosen = null;
    v.rulesKind = null;
    v.statuses = true;
    ed.drawKinds(v);
    const offers = await offersOf(v);
    const own = ownStatuses(v, ed);
    const naming = el("form", { className: "ed-naming" });
    const nameIt = el("input", { autocomplete: "off", required: true });
    named(nameIt, "Name of the new status");
    let from = null;
    naming.hidden = true;
    naming.append(el("label", {}, "Its name", nameIt), el("button", { type: "submit", className: "main" }, "Make it"));
    naming.onsubmit = (event) => {
      event.preventDefault();
      const name = nameIt.value.trim();
      if (name) {
        naming.hidden = true;
        makeStatus(v, ed, name, from, offers);
      }
    };
    const ask = (copied) => {
      from = copied;
      naming.hidden = false;
      nameIt.value = copied ? `${copied.label} (copy)` : "";
      nameIt.focus();
    };
    const game = (offers?.statuses ?? []).filter((s) => s.file?.startsWith("systems/"));
    ed.put(
      listPane,
      ed.back(v),
      el("h2", {}, "Statuses"),
      el("p", { className: "hint" }, "Something lasting on a creature or a thing: a bonus, a value nothing raises, a change to its rolls."),
      el("div", { className: "buttons" }, button("New status", () => ask(null), "main")),
      naming,
      // The design's own first, then the game's, each to copy, in a picker
      Picker.picker({
        label: "Statuses",
        searchLabel: "Find a status",
        className: "ed-entry-picker",
        searchFrom: 0,
        chosen: v.chosenStatus ? [`own:${v.chosenStatus}`] : [],
        items: [
          ...own.map((s) => {
            const shown = ed.unquoted(valuesOf(s.block).label ?? "") ?? s.name;
            return { id: `own:${s.name}`, label: `${shown} (${s.name})`, key: s.name, badge: "yours", verb: "Edit", className: "own" };
          }),
          ...game.map((s) => ({ id: `game:${s.name}`, label: `${s.label} (${s.name})`, key: s.name, verb: "Show", status: s })),
        ],
        counted: (shown) => {
          const yours = shown.filter((x) => x.badge).length;
          return yours ? `, ${yours} of them yours` : "";
        },
        extra: (item) => (item.status ? named(button("Copy", () => ask(item.status), "small"), `Copy ${item.status.label}`) : null),
        onPick: (item) => (item.status ? showGames(v, ed, item.status, ask) : showStatus(v, ed, item.key)),
      }).node,
    );
    ed.say(v, "Choose one of yours to change it, or make a new status, or a copy of the game's.");
    // Opened at one, as the graph's Open in the Editor asks: its form if it
    // is the design's own, as written if it is the game's
    if (open) {
      const theirs = game.find((s) => s.name === open);
      if (own.some((s) => s.name === open)) {
        showStatus(v, ed, open);
      } else if (theirs) {
        showGames(v, ed, theirs, ask);
      } else {
        ed.say(v, `${open} is not a status of this design or its game.`);
      }
    }
  };

  /** One of the game's statuses, as written, to read, with Copy. */
  const showGames = async (v, ed, s, ask) => {
    ed.say(v, `Reading ${s.label}…`, "status");
    try {
      const got = await v.api(`/designs/${v.ctx.id()}/game/status/${encodeURIComponent(s.name)}`);
      const redraw = () => showGames(v, ed, s, ask);
      ed.show(v, () =>
        h(
          Fragment,
          null,
          h("h2", null, s.label),
          h("p", { className: "hint" }, `The game's own, in ${got.file}:${got.line}. Copy it to make one of your own from it.`),
          h("div", { className: "buttons" }, hnamed(hbutton("Copy", () => ask(s), "main"), `Copy ${s.label}`)),
          h("div", { className: "en-shown" }, ...ed.graphPart(v, s.label, redraw, `status:${s.name}`)),
          h("pre", { className: "ed-game-text" }, got.text),
        ),
      );
    } catch (e) {
      ed.fail(v, e);
    }
  };

  /** A new status, empty but for its label and what it applies to, or a
   * copy of the game's, named `name`. */
  const makeStatus = async (v, ed, name, from, offers) => {
    const key = ed.keyFrom(name, "new_status");
    const taken = new Set([...ownStatuses(v, ed).map((s) => s.name), ...(offers?.statuses ?? []).map((s) => s.name)]);
    let free = key;
    for (let n = 2; taken.has(free); n++) {
      free = `${key}_${n}`;
    }
    try {
      let block;
      if (from) {
        const got = await v.api(`/designs/${v.ctx.id()}/game/status/${encodeURIComponent(from.name)}`);
        block = got.text.replace(/(status\s+)"[^"]*"/, `$1${ed.hclString(free)}`).replace(/(\n\s*label\s*=\s*)"[^"\n]*"/, `$1${ed.hclString(name)}`);
      } else {
        // What a status applies to most often in this game, to start with
        const counts = new Map();
        for (const s of offers?.statuses ?? []) {
          counts.set(s.of, (counts.get(s.of) ?? 0) + 1);
        }
        const on = [...counts].sort((a, b) => b[1] - a[1])[0]?.[0] ?? offers?.types[0]?.name ?? "thing";
        block = `status ${ed.hclString(free)} {\n  applies_to = ${on}\n  label      = ${ed.hclString(name)}\n}\n`;
      }
      const path = STATUS_FILE;
      const text = v.ctx.files()[path] ?? "# The design's own statuses (see Statuses in docs/dsl/statuses.md)\n";
      ed.setFile(v, path, ed.edited(v, path, { edit: "set_block", at: [], text: block.endsWith("\n") ? block : `${block}\n` }, text));
      ed.tell(v, from ? `Copied ${from.label} as ${name}.` : `Made ${name}: give it the rest.`);
      await chooseStatuses(v, ed);
      showStatus(v, ed, free);
    } catch (e) {
      ed.fail(v, e);
    }
  };

  /** A final value as written, as the form's three ways, or null. */
  const parseFinal = (attr, value) => {
    const m = /^(max|min)\(\s*under\.(\w+)\s*,\s*(-?[\d.]+)\s*\)$/.exec(value.trim());
    if (m && m[2] === attr) {
      return { how: m[1] === "max" ? "least" : "most", n: m[3] };
    }
    return /^-?[\d.]+$/.test(value.trim()) ? { how: "exactly", n: value.trim() } : null;
  };

  /** The rows of a list, each with a remove, and Add, as a fieldset;
   * `one` is what one row is called, e.g. "bonus". */
  const rowsBox = (title, one, rows, drawRow, remove, add) =>
    h(
      "fieldset",
      null,
      h("legend", null, title),
      h("div", { className: "status-rows" }, ...rows.map((row) => h(Fragment, { key: row.id }, drawRow(row, hbutton(`Remove this ${one}`, () => remove(row.id)))))),
      h("div", { className: "buttons" }, hbutton(`Add a ${one}`, add)),
    );

  // What gives a status of the design's own, and how to give it. A game
  // system can name no status of a design's, so the design's files, as they
  // are now, say all that gives it by name

  /** Keys whose statuses are asked about or kept off, never given. */
  const NOT_GIVING = ["immune_to", "includes", "counts_as"];

  /** A written value without what is asked of a status, e.g.
   * `has_status(self, status.x)` or `t.status == status.x`: what is left
   * of a status is passed on, and may be how it is given. */
  const passedOn = (value) => {
    let rest = value;
    for (let was = null; was !== rest; ) {
      was = rest;
      rest = rest.replace(/\b\w+\([^()]*\)/g, "0");
    }
    return rest.replace(/[\w.]+\s*[!=]=\s*status\.\w+|status\.\w+\s*[!=]=\s*[\w.]+/g, "0");
  };

  /** A top-level block which only holds others, so what gives is said by
   * the one within it, e.g. a map's trigger. */
  const HOLDERS = ["map", "scenario", "entity_type"];

  /** What in the design's files gives the status `name`: `givers`, by a
   * grant, a `status` effect or a zone; `maybe`, the other places which
   * pass it on by name; and the files which could not be read. */
  const givenBy = (v, ed, name) => {
    const named = new RegExp(`(^|[^.\\w])status\\.${name}(?![\\w])`);
    const givers = new Map();
    const maybe = new Map();
    const unread = [];
    // What each definition of the design's is called, by its key
    const names = {};
    let scenario = null;
    for (const [path, text] of Object.entries(v.ctx.files())) {
      if (path.endsWith(".csv")) {
        // A row of a table, whose formulas may give what it names
        const [head, ...rows] = text.split("\n").map((line) => line.split(",").map((c) => c.trim()));
        const [keyAt, nameAt] = [head.indexOf("id"), head.indexOf("name")];
        rows.forEach((cells, i) => {
          if (cells[keyAt] && cells[nameAt] && !cells[nameAt].startsWith('"')) {
            names[cells[keyAt]] = cells[nameAt];
          }
          if (cells.some((c, j) => c === `status.${name}` || (c === name && /status/i.test(head[j] ?? "")))) {
            maybe.set(`${path}:${i + 2}`, { path, line: i + 2, row: cells[0] });
          }
        });
        continue;
      }
      if (!path.endsWith(".charmrpg")) {
        continue;
      }
      const read = ed.structure(v, path);
      if (!read) {
        unread.push(path);
        continue;
      }
      const walk = (block, top, within) => {
        const giving = block.ident === "grant" || block.ident === "zone" || (block.ident === "effect" && block.labels?.[0] === "status");
        for (const part of block.body) {
          if (part.kind === "block") {
            const holds = HOLDERS.includes(within.ident) && !["grant", "effect", "zone"].includes(part.ident);
            walk(part, top, holds ? part : within);
            continue;
          }
          const gives = giving && part.key === "status";
          if (gives && (part.value === name || named.test(part.value))) {
            const of = block.ident === "grant" ? bare(valuesOf(block).of) : "";
            const definition = of || (top.ident === "definition" ? top.labels[0] : "");
            givers.set(definition ? `definition:${definition}` : `${path}:${within.line}`, { path, line: within.line, block: within, definition });
          } else if (!gives && !NOT_GIVING.includes(part.key) && !(block.labels?.[0] === "end_status") && named.test(passedOn(part.value))) {
            maybe.set(`${path}:${within.line}`, { path, line: within.line, block: within });
          }
        }
      };
      for (const block of read.elements.filter((e) => e.kind === "block")) {
        const called = block.ident === "definition" ? ed.unquoted(valuesOf(block).name ?? "") : null;
        if (called) {
          names[block.labels[0]] = called;
        }
        if (block.ident === "scenario") {
          scenario = { path, line: block.line };
        }
        // Starting itself again is not how one first has it
        if (!(block.ident === "status" && block.labels[0] === name)) {
          walk(block, block, block);
        }
      }
    }
    return { givers: [...givers.values()], maybe: [...maybe.values()].filter((m) => !givers.has(`${m.path}:${m.line}`)), names, unread, scenario };
  };

  /** Under a status's form: what gives it so far, each with a way to open
   * it, and the ways to give it. Read again as it is drawn, and as a file
   * is kept (see `forget`). */
  class Givers extends Component {
    state = { names: {} };

    componentDidMount() {
      this.props.v.givers = this;
      this.learn();
    }

    componentDidUpdate() {
      this.learn();
    }

    componentWillUnmount() {
      this.gone = true;
    }

    /** The game's kinds, if the Editor has not read them yet, and the
     * names of those of `wanted`, which the design's files do not say,
     * from the entries of the kinds whose things give, asked once each. */
    async learn() {
      const { v } = this.props;
      const ask = (of) => v.api(`/designs/${v.ctx.id()}/kinds${of}`).catch(() => null);
      if (!v.kinds?.length && !this.state.kinds) {
        this.kindsAsked ??= ask("").then((a) => !this.gone && this.setState({ kinds: a?.kinds ?? [] }));
        return;
      }
      this.asked ??= new Set();
      const wanted = (this.wanted ?? []).filter((key) => !this.asked.has(key));
      if (wanted.length === 0) {
        return;
      }
      wanted.forEach((key) => this.asked.add(key));
      const names = {};
      for (const { kind } of this.kinds().filter((k) => k.kind.gives)) {
        const answer = await ask(`/${encodeURIComponent(kind.id)}`);
        for (const e of answer?.entries ?? []) {
          if (wanted.includes(e.key) && e.name) {
            names[e.key] = e.name;
          }
        }
        if (this.gone || wanted.every((key) => names[key])) {
          break;
        }
      }
      if (!this.gone && Object.keys(names).length > 0) {
        this.setState({ names: { ...this.state.names, ...names } });
      }
    }

    kinds() {
      const { v } = this.props;
      return v.kinds?.length ? v.kinds : this.state.kinds ?? [];
    }

    /** One which gives it, or may: its name, which opens its form where
     * it has one, else its blocks, and what it is. */
    line({ path, line, block, definition, row }, names) {
      const { v, ed } = this.props;
      const blocks = () => v.ctx.openBlocks(path, line);
      if (row !== undefined) {
        return h("li", { key: `${path}:${line}` }, hnamed(hbutton(row, () => v.ctx.goTo(path, line), "small"), `Open ${row} in the text`), h("span", { className: "hint" }, ` a row in ${path}`));
      }
      const said = (key) => ed.unquoted(valuesOf(block)[key] ?? "");
      if (definition) {
        const called = names[definition] ?? this.state.names[definition] ?? definition;
        if (called === definition) {
          this.wanted.push(definition);
        }
        const open = async () => {
          if (!(await openNode(v, `definition:${definition}`))) {
            blocks();
          }
        };
        return h("li", { key: `definition:${definition}` }, hnamed(hbutton(called, open, "small"), `Open ${called}`), h("span", { className: "hint" }, " by what it gives"));
      }
      const labels = (block.labels ?? []).join(" ");
      const called = said("label") ?? (labels || block.ident);
      const open = block.ident === "status" ? () => openNode(v, `status:${block.labels[0]}`) : blocks;
      return h(
        "li",
        { key: `${path}:${line}` },
        hnamed(hbutton(called, open, "small"), `Open ${called}`),
        h("span", { className: "hint" }, ` ${block.ident.replace(/_/g, " ")}, in ${path}`),
      );
    }

    render({ v, ed, name, where, offers }) {
      const { givers, maybe, names, unread, scenario } = givenBy(v, ed, name);
      this.wanted = [];
      // What it is on, as the file says it now
      const written = ownStatuses(v, ed).find((s) => s.name === name);
      const on = written ? valuesOf(written.block).applies_to : null;
      const chain = offers.types.find((t) => t.name === on)?.chain ?? [on];
      // The kinds whose What it gives could give it, as a grant's picker
      // offers it: those one of its type, or one it extends, can hold
      const fit = this.kinds().map((k) => k.kind).filter((k) => k.gives && (k.bearers ?? []).some((b) => chain.includes(b)));
      const kinds = fit.filter((k) => !fit.some((p) => p.id === k.parent));
      const rules = scenario ?? { path: where.path, line: written?.block.line ?? 1 };
      return h(
        "section",
        { className: "status-given", "aria-label": "What gives it" },
        h("h3", null, "What gives it"),
        givers.length
          ? h("ul", { className: "status-givers" }, ...givers.map((g) => this.line(g, names)))
          : h("p", { className: "hint" }, maybe.length || unread.length ? "Nothing seen to give it." : "Nothing in the design gives it yet."),
        maybe.length ? h("p", { className: "hint" }, "Also named here, which may be how it is given:") : null,
        maybe.length ? h("ul", { className: "status-givers" }, ...maybe.map((m) => this.line(m, names))) : null,
        ...unread.map((path) => h("p", { key: path, className: "hint" }, `${path} could not be read, so there may be more.`)),
        h("h3", null, "How to give it"),
        h(
          "ul",
          null,
          kinds.length
            ? h(
                "li",
                null,
                "An item or the like, by its What it gives: ",
                ...kinds.map((k) => h("span", { key: k.id }, hbutton(k.label, () => chooseKind(v, k.id), "small"), " ")),
              )
            : null,
          h("li", null, "A rule or a trigger, with a status effect: ", hbutton("Write it in the blocks", () => v.ctx.openBlocks(rules.path, rules.line), "small")),
          h("li", null, `In play, you can start it yourself: on the GM's screen, choose ${on ? `a ${on}` : "one it may be on"} and find it under Statuses.`),
        ),
        h("p", null, h("a", { href: "help/language#statuses", target: "_blank", rel: "noopener", className: "help-words", onclick: openGuide }, "Help on statuses")),
      );
    }
  }

  /** A status of the design's own: its Label, Description, On, Bonuses,
   * Final values and Roll changes. What else it says is kept as written.
   * It keeps what its reader has typed and chosen, and the rows they have
   * added or taken away, until it is made again by `showStatus`. */
  class StatusForm extends Component {
    constructor(props) {
      super(props);
      const { ed, where, offers } = props;
      const body = where.block.body;
      const values = valuesOf(where.block);
      this.rows = 0;
      const id = () => ++this.rows;
      // The first plain `bonus` block, and the `final` block, are the form's;
      // a bonus under a stacking, or worked out live, is kept as written
      const plainBonus = body.findIndex((b) => b.kind === "block" && b.ident === "bonus" && !b.body.some((x) => x.kind === "attribute" && /^[a-z]/.test(x.key)));
      const finalAt = body.findIndex((b) => b.kind === "block" && b.ident === "final");
      const finalWritten = finalAt >= 0 ? body[finalAt].body.filter((x) => x.kind === "attribute") : [];
      this.keptFinals = finalWritten.filter((x) => !parseFinal(x.key, x.value));
      this.state = {
        label: ed.unquoted(values.label ?? "") ?? values.label ?? "",
        description: ed.unquoted(values.description ?? "") ?? values.description ?? "",
        on: values.applies_to ?? "",
        bonuses: (plainBonus >= 0 ? body[plainBonus].body.filter((x) => x.kind === "attribute") : []).map((x) => ({ id: id(), attr: x.key, n: x.value })),
        finals: finalWritten.filter((x) => parseFinal(x.key, x.value)).map((x) => ({ id: id(), attr: x.key, ...parseFinal(x.key, x.value) })),
        // Roll changes: each roll modifier, its rolls by their tags' labels,
        // and a flag or what it adds; what else it says is kept
        rolls: body
          .filter((b) => b.kind === "block" && b.ident === "roll_modifier")
          .map((b) => this.rollOf(id(), valuesOf(b))),
        said: "",
      };
      this.offers = offers;
    }

    /** A roll change's row, from what a roll modifier says, or a new one. */
    rollOf(id, row) {
      const { ed } = this.props;
      return {
        id,
        tags: (row?.rolls ?? "").replace(/[[\]\s]/g, "").split(",").filter(Boolean),
        flag: row?.flag ?? "",
        add: row?.add ? (ed.unquoted(row.add) ?? row.add) : "",
        // Whose rolls, and what is made of the total after (see A roll
        // scaled in docs/dsl/rolls.md)
        whose: ed.unquoted(row?.holder ?? "") === "rolled_against" ? "rolled_against" : "",
        scale: row?.scale ?? "",
        round: ed.unquoted(row?.round ?? "") ?? "down",
        atLeast: row?.at_least ?? "",
        kept: row ? Object.entries(row).filter(([k]) => !["rolls", "flag", "add", "holder", "scale", "round", "at_least"].includes(k)) : [],
      };
    }

    /** The numbers of what it may be on. */
    numbers() {
      return this.offers.types.find((t) => t.name === this.state.on)?.numbers ?? [];
    }

    /** One of a list of rows changed, by its id. */
    change(list, id, change) {
      this.setState({ [list]: this.state[list].map((r) => (r.id === id ? { ...r, ...change } : r)) });
    }

    drop(list, id) {
      this.setState({ [list]: this.state[list].filter((r) => r.id !== id) });
    }

    /** A new row, its number the first the status may be on has. */
    grow(list, row) {
      this.setState({ [list]: [...this.state[list], { ...row, id: ++this.rows }] });
    }

    numberPicker(chosen, onchange) {
      const numbers = this.numbers();
      return hnamed(
        h(
          "select",
          { value: chosen, onchange },
          ...numbers.map((n) => h("option", { key: n.name, value: n.name }, `${n.label} (${n.name})`)),
          chosen && !numbers.some((n) => n.name === chosen) ? h("option", { value: chosen }, chosen) : null,
        ),
        "Which number",
      );
    }

    save = () => {
      const { v, ed, where, name } = this.props;
      const { label, description, on, bonuses, finals, rolls } = this.state;
      try {
        const path = where.path;
        let text = v.ctx.files()[path];
        // The file as changed so far, read again after each change
        const elements = () => elementsOf(v.ctx, path, text);
        const now = () => elements().findIndex((b) => b.kind === "block" && b.ident === "status" && b.labels[0] === name);
        const block = () => elements()[now()];
        const edit = (e) => {
          text = ed.edited(v, path, e, text);
        };
        // Its own attributes
        const setAttr = (key, value) => {
          const b = block();
          const at = b.body.findIndex((x) => x.kind === "attribute" && x.key === key);
          if (value == null) {
            if (at >= 0) {
              edit({ edit: "remove", at: [now(), at] });
            }
          } else if (at >= 0) {
            edit({ edit: "set_value", at: [now(), at], value });
          } else {
            edit({ edit: "add_attribute", at: [now()], key, value });
          }
        };
        setAttr("applies_to", on);
        setAttr("label", ed.hclString(label.trim() || name));
        setAttr("description", description.trim() ? ed.hclText(description.trim(), block() ? valuesOf(block()).description : null) : null);
        // A block of the form's, written again after the rest
        const rewrite = (find, ident, attrs) => {
          const at = block().body.findIndex(find);
          if (at >= 0) {
            edit({ edit: "remove", at: [now(), at] });
          }
          if (attrs.length === 0) {
            return;
          }
          edit({ edit: "add_block", at: [now()], ident, labels: [] });
          const inner = block().body.length - 1;
          for (const [key, value] of attrs) {
            edit({ edit: "add_attribute", at: [now(), inner], key, value });
          }
        };
        const plain = (b) => b.kind === "block" && b.ident === "bonus" && !b.body.some((x) => x.kind === "attribute" && /^[a-z]/.test(x.key));
        rewrite(plain, "bonus", bonuses.map((row) => [row.attr, row.n.trim() || "0"]));
        const finalAttrs = finals.map((row) => {
          const n = row.n.trim() || "0";
          const value = row.how === "least" ? `max(under.${row.attr}, ${n})` : row.how === "most" ? `min(under.${row.attr}, ${n})` : n;
          return [row.attr, value];
        });
        rewrite((b) => b.kind === "block" && b.ident === "final", "final", [...finalAttrs, ...this.keptFinals.map((x) => [x.key, x.value])]);
        // Every roll modifier written again, in the order shown
        while (block().body.some((b) => b.kind === "block" && b.ident === "roll_modifier")) {
          edit({ edit: "remove", at: [now(), block().body.findIndex((b) => b.kind === "block" && b.ident === "roll_modifier")] });
        }
        for (const row of rolls) {
          const add = row.add.trim();
          const times = row.scale.trim();
          const floor = row.atLeast.trim();
          // A change which changes nothing is not written
          if (row.tags.length === 0 || (!row.flag && !add && !times && !floor)) {
            continue;
          }
          const attrs = [];
          if (row.whose) {
            attrs.push(["holder", ed.hclString(row.whose)]);
          }
          attrs.push(["rolls", `[${row.tags.join(", ")}]`]);
          if (row.flag) {
            attrs.push(["flag", row.flag]);
          } else {
            if (add) {
              attrs.push(["add", /^-?[\d.]+$/.test(add) ? add : ed.hclString(add)]);
            }
            if (times) {
              attrs.push(["scale", times], ["round", ed.hclString(row.round)]);
            }
            if (floor) {
              attrs.push(["at_least", floor]);
            }
          }
          attrs.push(...row.kept);
          edit({ edit: "add_block", at: [now()], ident: "roll_modifier", labels: [] });
          const inner = block().body.length - 1;
          for (const [key, value] of attrs) {
            edit({ edit: "add_attribute", at: [now(), inner], key, value });
          }
        }
        ed.setFile(v, path, text);
        this.setState({ said: `Saved ${name}.` });
        ed.tell(v, `Saved ${name}.`);
      } catch (e) {
        ed.fail(v, e);
      }
    };

    render({ v, ed, where, name }, { label, description, on, bonuses, finals, rolls, said }) {
      const { offers } = this;
      const typed = (field) => (event) => this.setState({ [field]: event.target.value });
      const number = (list, id, field) => (event) => this.change(list, id, { [field]: event.target.value });
      const first = () => this.numbers()[0]?.name ?? "";
      const values = valuesOf(where.block);
      const title = ed.unquoted(values.label ?? "") ?? name;
      // Its rules, how it ends and the rest, which the form keeps as
      // written, are in its block, a click away
      const again = () => showStatus(v, ed, name);
      const givers = h(Givers, { key: "givers", v, ed, name, where, offers });
      if (v.shownAs === "blocks") {
        return h(Fragment, null, h("h2", null, title), ed.waysTo(v, where, title, again, `status:${name}`), ed.blocksPart(v, where, again), givers);
      }
      return h(
        Fragment,
        null,
        h("h2", null, title),
        ed.waysTo(v, where, title, again, `status:${name}`),
        h("p", { className: "hint" }, `${name}, in ${where.path}. `, hbutton("Go to text", () => v.ctx.goTo(where.path, where.block.line))),
        h(
          "fieldset",
          null,
          h("legend", null, "Basics"),
          h("label", null, "Label", h("input", { value: label, autocomplete: "off", "aria-label": "Label", oninput: typed("label") })),
          h("label", null, "Description", h("textarea", { rows: 2, value: description, spellcheck: true, "aria-label": "Description", oninput: typed("description") })),
          h(
            "label",
            null,
            "On, what it may be on",
            hnamed(
              h("select", { value: on, onchange: typed("on") }, ...offers.types.map((t) => h("option", { key: t.name, value: t.name }, t.name))),
              "On",
            ),
          ),
        ),
        rowsBox(
          "Bonuses",
          "bonus",
          bonuses,
          (row, gone) =>
            h(
              "div",
              { className: "status-row" },
              this.numberPicker(row.attr, number("bonuses", row.id, "attr")),
              " adds ",
              hnamed(h("input", { value: row.n, autocomplete: "off", inputMode: "decimal", oninput: number("bonuses", row.id, "n") }), "What it adds"),
              gone,
            ),
          (id) => this.drop("bonuses", id),
          () => this.grow("bonuses", { attr: first(), n: "1" }),
        ),
        rowsBox(
          "Final values",
          "final value",
          finals,
          (row, gone) =>
            h(
              "div",
              { className: "status-row" },
              this.numberPicker(row.attr, number("finals", row.id, "attr")),
              " ",
              hnamed(
                h(
                  "select",
                  { value: row.how, onchange: number("finals", row.id, "how") },
                  h("option", { value: "least" }, "At least"),
                  h("option", { value: "most" }, "At most"),
                  h("option", { value: "exactly" }, "Exactly"),
                ),
                "How",
              ),
              " ",
              hnamed(h("input", { value: row.n, autocomplete: "off", inputMode: "decimal", oninput: number("finals", row.id, "n") }), "Number"),
              gone,
            ),
          (id) => this.drop("finals", id),
          () => this.grow("finals", { attr: first(), how: "least", n: "" }),
        ),
        rowsBox(
          "Roll changes",
          "roll change",
          rolls,
          (row, gone) => {
            const set = (field) => number("rolls", row.id, field);
            // Each part said in words beside it, as an empty field must not
            // look like a value
            return h(
              "div",
              { className: "status-row roll-change" },
              h(
                "label",
                null,
                "Whose rolls",
                hnamed(
                  h(
                    "select",
                    { value: row.whose, onchange: set("whose") },
                    h("option", { value: "" }, "Its own rolls"),
                    h("option", { value: "rolled_against" }, "Rolls against it"),
                  ),
                  "Whose rolls",
                ),
              ),
              h(
                "div",
                { className: "roll-tags" },
                h("span", { className: "gives-label" }, "Which rolls (pick one or more)"),
                Picker.view({
                  key: `tags:${row.id}`,
                  label: "Rolls tagged",
                  searchLabel: "Find a roll tag",
                  placeholder: "Find a roll tag",
                  searchFrom: 0,
                  choose: { min: 0, max: Infinity },
                  chosen: row.tags,
                  items: offers.roll_tags.map((t) => ({ id: t.name, label: t.label, key: t.name })),
                  onChange: (ids) => this.change("rolls", row.id, { tags: ids }),
                }),
              ),
              h(
                "label",
                null,
                "A flag",
                hnamed(
                  h(
                    "select",
                    { value: row.flag, onchange: set("flag") },
                    h("option", { value: "" }, "No flag"),
                    ...offers.roll_flags.map((f) => h("option", { key: f.name, value: f.name }, f.label)),
                  ),
                  "Flag",
                ),
              ),
              h("label", null, "Or adds, dice or a number, e.g. 1d4 or -2", hnamed(h("input", { value: row.add, autocomplete: "off", oninput: set("add") }), "Or adds, dice or a number")),
              h(
                "label",
                null,
                "Then times, e.g. 0.5 to halve it",
                hnamed(h("input", { value: row.scale, autocomplete: "off", inputMode: "decimal", oninput: set("scale") }), "Times, after what it adds"),
              ),
              h(
                "label",
                null,
                "Rounded",
                hnamed(
                  h(
                    "select",
                    { value: row.round, onchange: set("round") },
                    h("option", { value: "down" }, "rounded down"),
                    h("option", { value: "up" }, "rounded up"),
                    h("option", { value: "nearest" }, "rounded to the nearest"),
                  ),
                  "Rounded",
                ),
              ),
              h(
                "label",
                null,
                "At least, e.g. 0",
                hnamed(h("input", { value: row.atLeast, autocomplete: "off", inputMode: "decimal", oninput: set("atLeast") }), "At least"),
              ),
              h("p", { className: "hint" }, "Leave what it does not do empty."),
              gone,
            );
          },
          (id) => this.drop("rolls", id),
          () => this.grow("rolls", this.rollOf(0, null)),
        ),
        h("p", { className: "hint" }, "What else it says, its rules, how it ends and the rest, is kept as written: change it in its Blocks."),
        h("div", { className: "buttons" }, hbutton("Save", this.save, "main")),
        h("p", { className: "hint", role: "status" }, said),
        givers,
      );
    }
  }

  /** A status of the design's own, to change, in the form pane. */
  const showStatus = async (v, ed, name) => {
    v.chosenStatus = name;
    const offers = await offersOf(v);
    const where = ownStatuses(v, ed).find((s) => s.name === name);
    if (!where || !offers) {
      ed.say(v, `${name} is not in the design's files as they are now.`);
      return;
    }
    // Made anew each time it is shown, so it reads the file as it is
    v.statusShown = (v.statusShown ?? 0) + 1;
    const shown = v.statusShown;
    ed.show(v, () => h(StatusForm, { key: `${name}#${shown}`, v, ed, where, name, offers }));
  };

  /** An entity type and the types it extends, nearest first, as the game
   * declares them; just the type if the game's types cannot be read. */
  const chainOf = async (v, type) => {
    const offers = await offersOf(v);
    return offers?.types?.find((t) => t.name === type)?.chain ?? [type];
  };

  /** The design has changed: the offers are asked again, and what gives a
   * status shown is read again. */
  const forget = (v) => {
    v.offers = null;
    v.givers?.forceUpdate();
  };

  return { section, given, chooseStatuses, chainOf, forget };
})();
