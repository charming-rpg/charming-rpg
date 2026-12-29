// The scenario guide (see The scenario guide in docs/page/gm-screen.md): a scenario made a
// step at a time, in the order docs/SCENARIO_DESIGN.md designs one, each
// step a question in the GM's words. Where the design is comes from its
// files, as the server reads them each time, so a design made by hand, or
// changed in the text, is where its files say. Each step's panel uses the
// workshop's own parts: the Party, the Encounters and the Endings tabs are
// put in it as they are, and the game's recipes are offered by their
// labels. Nothing in the guide refuses: the check does that, as ever.
import { openGuide } from "./app.js";
import { editedText, elementsOf } from "./designtext.js";
import { Editor } from "./editor.js";
import { Places } from "./places.js";
import { Problems } from "./problems.js";
import { Recipes } from "./recipes.js";
import { Component, Dom, Fragment, h, hbutton, hnamed, render } from "./vdom.js";
import { possessive } from "./words.js";

export const Guide = (() => {
  // A pause in typing long enough to save what is typed
  const TYPING_PAUSE_MS = 800;
  /** What docs/SCENARIO_DESIGN.md does which the guide does not ask, each
   * done in the blocks and the text, with the cookbook's pages for it. */
  const LATER = [
    ["Lay the trail", "React to an event; Spring a trap with a trigger"],
    ["Wind the clock", "Make something happen when a value crosses a line"],
    ["Shape it", "Make a creature act each round; Give the GM commands"],
    ["Prepare the table", "Leave yourself a reminder"],
  ];

  /** A cookbook recipe, as a link which opens the cookbook guide at its
   * heading, as the page opens its other guides (see Guides in docs/page/module.md), the heading's anchor as the server
   * makes it: its words lowercased, each run of what is not a letter or a
   * digit one `-`. */
  const recipeLink = (recipe) => {
    const anchor = recipe.toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "");
    return h("a", { href: `help/cookbook#${anchor}`, target: "_blank", rel: "noopener", className: "help-words gd-recipe", onclick: openGuide }, recipe);
  };

  /** `The Old Mill` as `the_old_mill`. */
  const keyOf = (text) => {
    const key = text.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
    return /^[0-9]/.test(key) ? `place_${key}` : key || "place";
  };

  /** A key in words, for what has no name: `marsh_kin_3` as "Marsh kin 3". */
  const words = (key) => {
    const said = String(key).replace(/_/g, " ");
    return said.charAt(0).toUpperCase() + said.slice(1);
  };

  /** Attributes laid out as `charming-rpg fmt` writes them: `=` in a column. */
  const aligned = (pairs, indent) => {
    const width = Math.max(...pairs.map(([k]) => k.length));
    return pairs.map(([k, v]) => `${indent}${k.padEnd(width)} = ${v}`).join("\n");
  };

  /** The scenario's block, and the file it is in. */
  function scenarioBlockOf(ctx) {
    for (const [path, text] of Object.entries(ctx.files())) {
      if (!path.endsWith(".charmrpg")) {
        continue;
      }
      const elements = elementsOf(ctx, path, text);
      const index = elements.findIndex((e) => e.kind === "block" && e.ident === "scenario");
      if (index >= 0) {
        return { path, index, block: elements[index], elements };
      }
    }
    return null;
  }

  /** An edit to a file by the workshop's module, kept. */
  function editFile(ctx, path, change) {
    ctx.setFile(path, edited(ctx, path, ctx.files()[path], change));
  }

  /** `text`, the file at `path`, as the workshop's module changes it, not
   * kept, so edits made one after another are one step of its history. */
  function edited(ctx, path, text, change) {
    return editedText(ctx, path, change, text, "The guide cannot change the design without the workshop's module.");
  }

  /** What a map's key is called to a GM, for the fields Show me marks. */
  const KEY_LABELS = { name: "name", columns: "number of columns", rows: "number of rows", scale: "scale" };
  const cap = (text) => `${text[0].toUpperCase()}${text.slice(1)}`;

  /** The `entity` block written at `line` of `path`, with its place among
   * the file's elements and what it says of itself: how a place with no map
   * is read, as `mapsOf` reads those with one. */
  function entityAt(ctx, path, line) {
    const text = ctx.files()[path];
    const elements = text === undefined ? [] : elementsOf(ctx, path, text);
    const index = elements.findIndex((e) => e.kind === "block" && e.ident === "entity" && e.line === line);
    if (index < 0) {
      return null;
    }
    const value = (key) => {
      const a = elements[index].body.find((x) => x.kind === "attribute" && x.key === key);
      return a ? Editor.unquoted(a.value) ?? a.value : null;
    };
    return { index, description: value("description"), grid: value("grid") };
  }

  /** A place written as an `entity`, which has no map, made a `map` block
   * of a square grid, as it was added with one: its words kept, the grid
   * said after them, to be drawn on. `scale` is the design's, if it has one. */
  function withMap(ctx, path, line, scale) {
    const text = ctx.files()[path];
    const had = entityAt(ctx, path, line);
    if (!had) {
      throw new Error("That place is not written as an entity any more: it cannot be given a map here.");
    }
    const lines = text.split("\n");
    lines[line - 1] = lines[line - 1].replace(/^(\s*)entity(\s)/, "$1map$2");
    let out = lines.join("\n");
    for (const [key, value] of [["grid", '"square"'], ["columns", "12"], ["rows", "12"], ["scale", scale]]) {
      out = edited(ctx, path, out, { edit: "add_attribute", at: [had.index], key, value });
    }
    ctx.setFile(path, out);
  }

  /** The design's `map` blocks, in its files, as the text says them: their
   * key, name, kind and what is seen there, and their grid and size, each
   * as written (see Places and maps in PAGE.md). */
  function mapsOf(ctx) {
    const found = [];
    for (const [path, text] of Object.entries(ctx.files())) {
      if (!path.endsWith(".charmrpg")) {
        continue;
      }
      for (const [index, e] of elementsOf(ctx, path, text).entries()) {
        if (e.kind !== "block" || e.ident !== "map") {
          continue;
        }
        const value = (key, body = e.body) => {
          const a = body.find((x) => x.kind === "attribute" && x.key === key);
          return a ? Editor.unquoted(a.value) ?? a.value : null;
        };
        // Its sites, each where it is and the map it leads to, by key
        const sites = e.body
          .filter((x) => x.kind === "block" && x.ident === "site")
          .map((x) => ({
            name: x.labels[0],
            at: value("at", x.body)?.match(/point\(\s*(-?[\d.]+)\s*,\s*(-?[\d.]+)\s*\)/)?.slice(1, 3) ?? null,
            to: value("to", x.body)?.replace(/^entity\./, "") ?? null,
            label: value("label", x.body),
            icon: value("icon", x.body),
          }));
        found.push({
          path,
          index,
          line: e.line,
          endLine: e.end_line,
          body: e.body,
          length: e.body.length,
          sites,
          key: e.labels[0],
          name: value("name"),
          type: value("type"),
          description: value("description"),
          grid: value("grid"),
          orientation: value("orientation"),
          columns: value("columns"),
          rows: value("rows"),
          scale: value("scale"),
        });
      }
    }
    return found;
  }

  /** Where a new place is on another of the design's maps, as a site there
   * which leads to it (see Sites in docs/dsl/maps.md): **On the map of**, one of
   * `places` or none, and **Where on it**, a cell picked or typed. `set` is
   * told `{map, at}`, `at` `[x, y]` or null. */
  class SiteOn extends Component {
    state = { which: "" };

    render({ places, set }, { which }) {
      const place = places.find((p) => p.key === which);
      const called = place ? place.name ?? place.key : null;
      return h(
        "fieldset",
        { className: "gd-site-on" },
        h("legend", null, "On another map"),
        h(
          "label",
          null,
          "On the map of",
          h(
            "select",
            {
              value: which,
              onchange: (event) => {
                this.setState({ which: event.target.value });
                set({ map: event.target.value, at: null });
              },
            },
            h("option", { value: "" }, "None: it is reached some other way"),
            ...places.map((p) => h("option", { key: p.key, value: p.key }, p.name ?? p.key)),
          ),
        ),
        place
          ? h(
            "div",
            null,
            h("p", { className: "hint" }, `A site on ${called} leads here: the party goes in by it, from a land they travel, and comes out onto it again.`),
            h(Recipes.OnMap, {
              key: which,
              a: { kind: "point", name: "where", label: "Where on it" },
              places: [place],
              fixed: true,
              set: (v) => set({ map: which, at: v ? [v.x, v.y] : null }),
            }),
          )
          : null,
      );
    }
  }

  /** The file a site goes into, as the module edits it: the `site` block,
   * at the end of the `map` block `on`, at `at`, leading to `key`. */
  function withSite(ctx, text, on, key, at) {
    let out = edited(ctx, on.path, text, { edit: "add_block", at: [on.index], ident: "site", labels: [key] });
    out = edited(ctx, on.path, out, { edit: "add_attribute", at: [on.index, on.length], key: "at", value: `point(${at[0]}, ${at[1]})` });
    return edited(ctx, on.path, out, { edit: "add_attribute", at: [on.index, on.length], key: "to", value: `entity.${key}` });
  }

  /**
   * The form which adds a place and its map to the design, as the guide's
   * places step and the Places and maps tab have it, or `null` for a game
   * with no maps. `guide` is what `GET .../guide` gave, and `wrote(text)` is
   * called, after it is kept, with what to say.
   */
  function placeForm(ctx, guide, wrote) {
    const types = guide?.place_types ?? [];
    if (!types.length) {
      return null;
    }
    const found = scenarioBlockOf(ctx);
    // The scale of a map the design has, else 5
    const scale = mapsOf(ctx).find((m) => m.scale)?.scale ?? "5";
    // Where it is on another map, if the design has one with a grid,
    // chosen in a part drawn once the maps are read
    let onMap = { map: "", at: null };
    const more = document.createElement("div");
    Recipes.withMaps(ctx.api, ctx.id()).then((places) => {
      if (places.length) {
        render(h(SiteOn, { places, set: (v) => (onMap = v) }), more);
      }
    });
    return Places.form({
      types,
      words: guide?.type_words,
      sees: guide?.sees,
      units: guide?.units,
      scale,
      heading: "Add a place",
      more,
      onSubmit: async (place) => {
        if (!found) {
          throw new Error("The design has no scenario block yet.");
        }
        const taken = new Set(Object.values(ctx.files()).flatMap((text) => [...text.matchAll(/^(?:map|entity)\s+"([^"]+)"/gm)].map((m) => m[1])));
        let key = keyOf(place.name);
        for (let n = 2; taken.has(key); n++) {
          key = `${keyOf(place.name)}_${n}`;
        }
        const pairs = [["type", place.type], ["name", Editor.hclString(place.name)]];
        if (place.description) {
          pairs.push(["description", Editor.hclString(place.description)]);
        }
        if (place.grid !== "none") {
          pairs.push(["grid", `"${place.grid}"`]);
          if (place.orientation) {
            pairs.push(["orientation", `"${place.orientation}"`]);
          }
          pairs.push(["columns", String(place.columns)], ["rows", String(place.rows)], ["scale", place.scale]);
          if (place.fog) {
            pairs.push(["fog", '"sight"']);
          }
        }
        const on = onMap.map ? mapsOf(ctx).find((m) => m.key === onMap.map) : null;
        if (on && !onMap.at) {
          throw new Error(`Say where on ${on.name ?? on.key} it is: click its cell, or type it as x, y.`);
        }
        // One step of history for each file: the place's block and the
        // site, made together, are undone together
        const changed = {};
        const text = (path) => changed[path] ?? ctx.files()[path];
        changed[found.path] = edited(ctx, found.path, text(found.path), { edit: "set_block", at: [], text: `map "${key}" {\n${aligned(pairs, "  ")}\n}\n` });
        if (on) {
          changed[on.path] = withSite(ctx, text(on.path), on, key, onMap.at);
        }
        for (const [path, written] of Object.entries(changed)) {
          ctx.setFile(path, written);
        }
        await wrote(on ? `Added ${place.name}, on ${on.name ?? on.key}.` : `Added ${place.name}.`);
      },
    });
  }

  /** The scenario's sentence, in a field which keeps what is typed, as the
   * guide is drawn again, until the design says something else. It is kept
   * as they stop typing, on leaving the field and on leaving the step, as a
   * character maker's text is, and says "Saved" as it is (a review found a
   * sentence typed and left by Next not kept). */
  class Situation extends Component {
    typed = null;
    seen = null;
    // What was last written, so a design which then says it is not taken
    // for another's change while more is typed
    sent = null;
    status = null;
    timer = null;
    chain = Promise.resolve();

    componentWillUnmount() {
      this.gone = true;
      this.flush();
    }

    /** Writes what is typed, after any write before it. */
    flush = () => {
      clearTimeout(this.timer);
      this.chain = this.chain.then(async () => {
        const { had, found, edit, wrote, fail } = this.props;
        const value = had ? Editor.unquoted(had.value) ?? had.value : "";
        const text = (this.typed ?? value).trim();
        if (!text || text === value) {
          // Typed and typed away again: nothing is being kept
          if (this.status === "saving") {
            this.say(null);
          }
          return;
        }
        this.sent = text;
        this.say("saving");
        try {
          // A heredoc kept one, so the file keeps its form
          const written = Editor.hclText(text, had?.value);
          const index = found.block.body.indexOf(had);
          edit(found.path, had ? { edit: "set_value", at: [found.index, index], value: written } : { edit: "add_attribute", at: [found.index], key: "description", value: written });
          await wrote("Saved: what is going on.");
          this.say(this.typed !== null && this.typed.trim() !== text ? "saving" : "saved");
        } catch (e) {
          this.say(null);
          fail(e);
        }
      });
      return this.chain;
    };

    say(status) {
      this.status = status;
      if (!this.gone) {
        this.setState({});
        // The step's Next or Skip says whether what is typed is still to be kept
        this.props.saving?.(status === "saving");
      }
    }

    render({ had, done }) {
      const value = had ? Editor.unquoted(had.value) ?? had.value : "";
      if (value !== this.seen) {
        this.seen = value;
        // More typed since it was written stays
        if (this.typed === null || value !== this.sent || this.typed === value) {
          this.typed = null;
        }
      }
      const words = { saving: "Saving…", saved: "Saved" }[this.status] ?? "";
      return h(
        "div",
        { className: "gd-form" },
        h("p", { className: "hint" }, "In a sentence or two. It is shown with the scenario's name where a GM chooses one. It is saved as you stop typing."),
        h("textarea", {
          rows: 3,
          value: this.typed ?? value,
          "aria-label": "What is going on",
          oninput: (event) => {
            this.typed = event.target.value;
            this.status = event.target.value.trim() ? "saving" : this.status;
            this.props.saving?.(this.status === "saving");
            clearTimeout(this.timer);
            this.timer = setTimeout(this.flush, TYPING_PAUSE_MS);
            this.setState({});
          },
          onblur: () => {
            if (this.typed !== null) {
              this.flush();
            }
          },
        }),
        h("span", { className: done ? "gd-saved done" : "gd-saved", role: "status", "aria-busy": this.status === "saving" ? "true" : null }, words),
      );
    }
  }

  /** The step's heading, which takes the focus as it is drawn when the
   * step has just been gone to, as the button pressed is gone (a review
   * found it dropped to the page). */
  function Heading({ focused, children }) {
    return h("h2", {
      tabIndex: -1,
      ref: (node) => {
        if (node && focused()) {
          node.focus();
        }
      },
    }, children);
  }

  /**
   * The guide's view. `ctx` has the workshop's `el`, `api`, `id`, `files`,
   * `setFile`, `call`, `keep` and `goTo`; `part`, which gives one of the
   * workshop's tabs (`party`, `encounters` or `endings`), an element drawn
   * as it is by `Dom`, to put in a step's panel; `recipes`, which opens a
   * recipe; `check`, the last check; `play`, `drawMaps` and `everything`,
   * the workshop as it is; and `onKept`. The guide is drawn by Preact into
   * its root, an element the workshop shows and hides.
   */
  function view(ctx) {
    const root = ctx.el("div", {});
    root.hidden = true;
    // What went wrong, said above the step; what went well is said in the
    // workshop's toast, which does not move the page
    let failure = null;
    const fail = (e) => {
      failure = e.message ?? String(e);
      draw();
    };
    // What went well is said in the workshop's toast, which does not move
    // the page; what failed stays here, above the step
    const tell = (text) => {
      failure = null;
      if (text) {
        ctx.told(text);
      }
    };

    let guide = null;
    let at = null;
    // The encounter wizard open in the fights step: its own steps, Back
    // and Next are the ones to follow, so the guide's are put away (a
    // review found two lists of steps and two Backs on one screen)
    let wizarding = false;
    // Whether the step's heading takes the focus as it is drawn
    let focusHeading = false;
    // The steps passed with Skip, by design, marked so in the list till
    // they are done, and kept in this browser, so a design opened again
    // still shows them
    const skips = new Map();
    const SKIPPED = "charming.guide.skipped.";
    const skipped = () => {
      const id = ctx.id();
      if (!skips.has(id)) {
        let held = [];
        try {
          held = JSON.parse(localStorage.getItem(SKIPPED + id) ?? "[]");
        } catch {
          // Nothing kept, or not readable
        }
        const set = new Set(Array.isArray(held) ? held : []);
        const keep = () => {
          try {
            localStorage.setItem(SKIPPED + id, JSON.stringify([...set]));
          } catch {
            // Kept for this page alone, then
          }
        };
        skips.set(id, {
          has: (step) => set.has(step),
          add: (step) => {
            set.add(step);
            keep();
          },
          delete: (step) => {
            if (set.delete(step)) {
              keep();
            }
          },
        });
      }
      return skips.get(id);
    };

    // Whether the GM has been to Test it, by design, kept in this browser:
    // the step is ticked only once it has been reached, not as soon as the
    // design is complete and its check clean
    const REACHED = "charming.guide.reached.";
    const reached = {
      has: () => {
        try {
          return localStorage.getItem(REACHED + ctx.id()) === "1";
        } catch {
          return false;
        }
      },
      add: () => {
        try {
          localStorage.setItem(REACHED + ctx.id(), "1");
        } catch {
          // Not kept: ticked for the page's life only, by the step open
        }
      },
    };

    const read = async () => {
      try {
        // The maps' pictures read beside it, for the places' table
        [guide] = await Promise.all([ctx.api(`/designs/${ctx.id()}/guide`), ctx.readMaps?.()]);
      } catch (e) {
        failure = e.message ?? String(e);
      }
    };

    // A field a problem asked to be shown, marked in its step: `{step,
    // field, file, line}` (see `Problems.explain`)
    let marked = null;
    // Whether it is still to be brought into sight
    let pointing = false;
    const markFor = (spec) => {
      marked = spec.field ? spec : null;
      pointing = spec.field !== undefined && spec.step === "places";
      if (spec.step === "ending" && spec.key) {
        ctx.showEnding(spec.key);
      }
    };
    const showMarked = (spec) => {
      // A problem with no step is put right at its block
      if (!spec.step) {
        ctx.showFault(spec);
        return;
      }
      markFor(spec);
      go(spec.step);
    };

    /** The field Show me came for, focused and in sight; where the step has
     * none for it, its block in the blocks, marked. */
    const point = () => {
      if (!pointing) {
        return;
      }
      pointing = false;
      const rows = [...root.querySelectorAll(".gd-fix.gd-marked")];
      const row = rows.find((r) => r.dataset.key === marked?.key) ?? rows[0];
      if (!row) {
        // A fault in the game's own file, say, has no block here
        if (marked?.line && ctx.files()[marked.file] !== undefined) {
          ctx.showFault({ ...marked, step: null, field: null });
        }
        return;
      }
      row.scrollIntoView({ block: "center" });
      row.querySelector("input, select")?.focus({ preventScroll: true });
    };

    const stepOf = (id) => guide?.steps.find((s) => s.id === id) ?? null;

    const scenarioBlock = () => scenarioBlockOf(ctx);

    /** An edit to a file by the workshop's module, kept. */
    const edit = (path, change) => editFile(ctx, path, change);

    /** Writes, keeps, and reads where the design is again. */
    const wrote = async (text) => {
      await ctx.keep();
      await read();
      tell(text);
      draw();
    };

    // Each step's own parts, below its question

    // Whether what is typed in a step is still being kept: its way on is then
    // Next, not Skip, as the step has an answer, and leaving keeps it
    let saving = false;
    const setSaving = (on) => {
      if (saving !== on) {
        saving = on;
        draw();
      }
    };

    const situation = (step) => {
      const found = scenarioBlock();
      if (!found) {
        return h("p", { className: "hint" }, "The design has no scenario block yet: it is written in its first file.");
      }
      const had = found.block.body.find((a) => a.kind === "attribute" && a.key === "description");
      return h(Situation, { had, done: step.done, found, edit, wrote, fail, saving: setSaving });
    };

    /** The game's recipes for a step, each a button. */
    const recipesFor = (step) => {
      const offered = (guide?.recipes ?? []).filter((r) => r.step === step);
      if (!offered.length) {
        return null;
      }
      return h(
        "div",
        { className: "gd-recipes" },
        h("h3", null, "Ready-made by the game"),
        ...offered.map((r) =>
          h(
            "p",
            { key: r.name },
            hnamed(hbutton(`${r.label}…`, () => ctx.recipes(r.name)), `Add ${r.label}`),
            r.help ? h("span", { className: "hint" }, ` ${r.help}`) : null,
          ),
        ),
      );
    };

    /** A step's parts as a list of links to them in the blocks. */
    const partsList = (step) =>
      h(
        "ul",
        null,
        ...step.items.map((i) => {
          const called = i.name ?? words(i.key);
          return h("li", { key: `${i.path}:${i.key}` }, hnamed(h("button", { type: "button", className: "small", title: `Open ${called} in the blocks`, onclick: () => ctx.openBlocks(i.path, i.line) }, called), `Open ${called} in the blocks`));
        }),
      );

    /**
     * A step's parts as a table: `columns` are its headings, and each of
     * `rows` has a `key` and its `cells`, one for each column, the `head`th of them
     * (the second, to begin with) the row's heading. On a narrow
     * screen each row is a block, its cells under their headings (see
     * `.gd-table` in style/18-workshop-tabs.css), so it never scrolls sideways.
     */
    const partsTable = (label, columns, rows, head = 1) =>
      h(
        "table",
        { className: "gd-table", "aria-label": label },
        h("thead", null, h("tr", null, ...columns.map((c) => h("th", { key: c, scope: "col" }, c)))),
        h(
          "tbody",
          null,
          ...rows.map((r) =>
            h(
              "tr",
              { key: r.key, className: r.marked ? "gd-marked" : null },
              ...r.cells.map((cell, n) => h(n === head ? "th" : "td", { key: columns[n], scope: n === head ? "row" : null, "data-label": columns[n] }, cell)),
            ),
          ),
        ),
      );

    /** One field of a map the check named, to put right at once: a choice,
     * or, with no `options`, a word or a number. It writes `key` into the
     * map's block, which is the design's text, and marks and focuses itself
     * where Show me came for it. */
    const fixRow = (m, key, label, on, options, said, why) => {
      const had = m.body.findIndex((x) => x.kind === "attribute" && x.key === key);
      const write = async (value) => {
        if (!value) {
          return;
        }
        try {
          const written = key === "name" || key === "type" || options ? `"${value}"` : value;
          edit(m.path, had >= 0 ? { edit: "set_value", at: [m.index, had], value: written } : { edit: "add_attribute", at: [m.index], key, value: written });
          marked = null;
          await wrote(`${said} ${value}.`);
        } catch (e) {
          fail(e);
        }
      };
      return h(
        "p",
        { key: `${key}:${m.path}:${m.key}`, className: on ? "gd-marked gd-fix" : "gd-fix", "data-key": key },
        h(
          "label",
          null,
          label,
          options
            ? h(
                "select",
                { "aria-invalid": "true", onchange: (event) => write(event.target.value) },
                h("option", { value: "" }, "Choose…"),
                ...options.map(([value, text]) => h("option", { key: value, value }, text)),
              )
            : h("input", {
                "aria-invalid": "true",
                type: key === "name" ? "text" : "number",
                min: key === "name" ? null : "1",
                onchange: (event) => write(event.target.value.trim()),
              }),
        ),
        h("span", { className: "hint" }, ` ${why}`),
      );
    };

    /** The places made so far: each one's picture, name and what is seen there.
     * A place with no map is listed as much as one with, saying so, and
     * offering one. */
    const placesTable = (step) => {
      const maps = mapsOf(ctx);
      const scale = maps.find((m) => m.scale)?.scale ?? "5";
      const mappable = (guide?.place_types ?? []).length > 0;
      const table = partsTable(
        "The places so far",
        ["Map", "Place", "Seen there"],
        step.items.map((i) => {
          const m = maps.find((x) => x.key === i.key);
          const written = m ? null : entityAt(ctx, i.path, i.line);
          const called = i.name ?? m?.name ?? words(i.key);
          const hasGrid = m?.grid && m.grid !== "none";
          const picture = hasGrid ? ctx.picture?.(i.key) : null;
          const seen = m?.description ?? written?.description;
          return {
            key: `${i.path}:${i.key}`,
            marked: marked?.step === "places" && marked.file === i.path && marked.line >= i.line && marked.line <= (m?.endLine ?? i.line),
            cells: [
              picture ??
                h(
                  "span",
                  { className: "hint" },
                  hasGrid ? "A map" : "No map",
                  !m && written && mappable
                    ? h(
                        Fragment,
                        null,
                        " ",
                        hnamed(
                          h(
                            "button",
                            {
                              type: "button",
                              className: "small",
                              title: `Give ${called} a square map, 12 by 12, to draw on`,
                              onclick: async () => {
                                try {
                                  withMap(ctx, i.path, i.line, scale);
                                  await wrote(`${called} has a map now, 12 by 12: Draw the maps to paint it.`);
                                } catch (e) {
                                  fail(e);
                                }
                              },
                            },
                            "Draw a map",
                          ),
                          `Draw a map for ${called}`,
                        ),
                      )
                    : null,
                ),
              hnamed(h("button", { type: "button", className: "small", title: `Open ${called} in the blocks`, onclick: () => ctx.openBlocks(i.path, i.line) }, called), `Open ${called} in the blocks`),
              seen ? h("span", null, seen) : h("span", { className: "hint" }, "Nothing said"),
            ],
          };
        }),
      );
      // A hex map which does not say which way its hexes lie does not
      // load: said here, to choose, where the check sends them
      const unsaid = maps.filter((m) => m.grid === "hex" && !m.orientation);
      const orientation = unsaid.map((m) => {
        const called = m.name ?? words(m.key);
        const on = marked?.step === "places" && marked.field === "orientation" && marked.file === m.path && marked.line >= m.line && marked.line <= m.endLine;
        return fixRow(m, "orientation", `Hexes of ${called}`, on, [["flat", "Flat"], ["pointy", "Pointy"]], `${possessive(called)} hexes are`, "It needs this to load.");
      });
      // What else the check may name in a map, marked as it is sent to
      const asked = marked?.step === "places" ? maps.find((m) => m.path === marked.file && marked.line >= m.line && marked.line <= m.endLine) : null;
      const fixes = [];
      if (asked && marked.field === "size") {
        for (const key of ["name", "columns", "rows", "scale"]) {
          if (asked[key] === null || asked[key] === undefined) {
            const called = asked.name ?? words(asked.key);
            fixes.push(fixRow(asked, key, `${cap(KEY_LABELS[key])} of ${called}`, true, null, `${possessive(called)} ${KEY_LABELS[key]} is`, "It needs this to load."));
          }
        }
      } else if (asked && (marked.field === "grid" || marked.field === "kind")) {
        // `kind of map` is the grid's, "square" or "hex", the game's own
        // kinds of place being chosen in Add a place
        const called = asked.name ?? words(asked.key);
        fixes.push(fixRow(asked, "grid", `Kind of map of ${called}`, true, [["square", "Square"], ["hex", "Hex"]], `${possessive(called)} map is`, "It needs a kind of map the game has, to have positions."));
      }
      const bare = step.items.some((i) => !maps.some((x) => x.key === i.key));
      return h(
        "div",
        null,
        table,
        bare ? h("p", { className: "hint" }, "A place with no map: its creatures and things stand in no particular spot.") : null,
        ...orientation,
        ...fixes,
      );
    };

    /** The cast made so far: each one's name, kind and what they are there for. */
    const castTable = (step) =>
      partsTable(
        "The cast so far",
        ["Name", "Kind", "There for"],
        step.items.map((i) => {
          const called = i.name ?? words(i.key);
          return {
            key: `${i.path}:${i.key}`,
            cells: [
              hnamed(h("button", { type: "button", className: "small", title: `Open ${called} in the blocks`, onclick: () => ctx.openBlocks(i.path, i.line) }, called), `Open ${called} in the blocks`),
              i.kind ? h("span", null, words(i.kind)) : h("span", { className: "hint" }, "Not said"),
              i.note ? h("span", null, i.note) : h("span", { className: "hint" }, "Nothing said"),
            ],
          };
        }),
        0,
      );

    const places = () => {
      const made = placeForm(ctx, guide, wrote);
      if (!made) {
        return h("p", { className: "hint" }, "This game has no maps: the places above are written in the text, and its creatures and things stand in no particular spot.");
      }
      return h("div", null, h(Dom, { node: made.node }), h("p", null, hbutton("Draw the maps", () => ctx.drawMaps()), h("span", { className: "hint" }, " Walls, doors, land and areas are drawn in a test world, and taken back into the design.")));
    };

    const challenges = () =>
      h(
        "div",
        null,
        recipesFor("challenges"),
        h(
          "p",
          null,
          hbutton("Draw the maps", () => ctx.drawMaps()),
          h("span", { className: "hint" }, " Add a trigger, on a map in a test world, sets anything off where someone steps, and is taken back into the design."),
        ),
      );

    /** Play it, filled once the check finds nothing, and not to be
     * pressed till then, saying why. */
    const playIt = (check) =>
      h("button", {
        type: "button",
        className: check?.ok ? "main" : "",
        disabled: Boolean(check && !check.ok),
        title: check && !check.ok ? "It can be played once its errors are put right." : null,
        onclick: () => ctx.play(),
      }, "Play it");

    const test = () => {
      const check = ctx.check();
      // A design with no one to play it, its only error, said as Check says
      // it, with the step which puts it right (a review found the loader's
      // words, `player` and all, and only Show me, to the text)
      if (ctx.noParty?.()) {
        return h(
          "div",
          null,
          h(
            "p",
            { className: "said error party-first" },
            "No characters yet: it can be played once the design has someone to play. ",
            hbutton("Make a character", () => go("table"), "main"),
          ),
          h("p", { className: "buttons" }, playIt(check), hbutton("Draw the maps", () => ctx.drawMaps())),
        );
      }
      const errors = check?.errors ?? [];
      const warnings = check?.warnings ?? [];
      const names = Problems.namesIn(ctx.files());
      const items = (problems, kind) =>
        problems.map((p, i) =>
          h("li", { key: `${i}:${p.message}`, className: kind }, ...Problems.say(p, { files: ctx.files(), goTo: (file, line) => ctx.goTo(file, line), show: (spec) => showMarked(spec), names })),
        );
      // Warnings do not stop it being played, and are said as such
      return h(
        "div",
        null,
        check ? h("p", { className: check.ok ? "ok" : "error" }, check.ok ? "It has no errors: it can be played." : `It has ${errors.length || 1} error${errors.length === 1 ? "" : "s"} to put right before it can be played.`) : null,
        errors.length ? h("ul", { className: "gd-problems" }, ...items(errors, "error")) : null,
        warnings.length
          ? h(
              "div",
              { className: "gd-warnings" },
              h("p", null, `It has ${warnings.length} warning${warnings.length === 1 ? "" : "s"}: ${errors.length ? "" : "it can still be played, but "}${warnings.length === 1 ? "it" : "they"} may be worth a look.`),
              h("ul", { className: "gd-problems" }, ...items(warnings, "warning")),
            )
          : null,
        h("p", { className: "buttons" }, playIt(check), hbutton("Draw the maps", () => ctx.drawMaps())),
      );
    };

    // The workshop's tabs put in the steps, as they were last asked for:
    // the encounter wizard opening draws the guide again, and must not
    // read the tab, and so the wizard, anew
    const tabs = new Map();
    let reading = true;
    const tab = (which) => {
      if (reading || !tabs.has(which)) {
        tabs.set(which, ctx.part(which));
      }
      return h(Dom, { node: tabs.get(which) });
    };

    /** The step's own parts. A tab of the workshop is its own element,
     * drawn by its own part, so it goes in by `Dom`, the same one each
     * time. */
    const partsOf = (id) => {
      switch (id) {
        case "table":
          return tab("party");
        case "situation":
          return situation(stepOf("situation"));
        case "cast":
          return h(
            "div",
            null,
            recipesFor("cast"),
            h("p", null, hbutton("The Editor", () => ctx.everything("editor", { front: true })), h("span", { className: "hint" }, " makes anyone else from the game's catalogue, as one of this scenario's own people.")),
          );
        case "places":
          return places();
        case "challenges":
          return challenges();
        case "fights":
          return tab("encounters");
        case "ending":
          return tab("endings");
        case "test":
          return test();
        default:
          return null;
      }
    };

    const go = (id) => {
      if (marked && marked.step !== id) {
        marked = null;
      }
      at = id;
      saving = false;
      // What was said of the last step is not said of this one
      tell("");
      focusHeading = true;
      draw();
      focusHeading = false;
    };

    const draw = () => {
      if (!guide) {
        // Not read yet: opening, said with the design's name, or why it
        // could not be
        render(
          h(
            "div",
            { className: "gd-view gd-opening", "aria-busy": failure ? null : "true" },
            failure
              ? h("p", { className: "said error", role: "alert" }, `The guide for ${ctx.name()} could not be opened: ${failure}`)
              : h("p", { className: "hint", role: "status" }, `Opening the guide for ${ctx.name()}…`),
          ),
          root,
        );
        return;
      }
      at ??= guide.next ?? "test";
      const step = stepOf(at) ?? guide.steps[0];
      const index = guide.steps.indexOf(step);
      // Test it is done when the check is clean, but not ticked before the
      // GM has come to it
      const last = stepOf("test");
      if (last) {
        // What the server said, kept, as `done` is what the list shows
        last.clean ??= last.done;
        if (last.clean && !reached.has() && step.id === "test") {
          reached.add();
        }
        last.done = last.clean && reached.has();
      }
      for (const s of guide.steps) {
        if (s.done) {
          skipped().delete(s.id);
        }
      }
      // What it has so far, above the step's own parts, each by its name,
      // or its key in words, a button which goes to it in the text; not for
      // a step whose part is a tab, which lists them itself
      const listed = !["table", "fights", "ending"].includes(step.id) && step.items.length;
      const next = guide.steps[index + 1];
      render(
        h(
          "div",
          { className: `gd-view${wizarding && at === "fights" ? " gd-wizarding" : ""}` },
          h("p", { className: failure ? "said error" : "said", role: "status" }, failure),
          h(
            "div",
            { className: "gd-layout" },
            hnamed(
              h(
                "nav",
                { className: "gd-steps" },
                h(
                  "ol",
                  null,
                  ...guide.steps.map((s) => {
                    const passed = !s.done && skipped().has(s.id);
                    return h(
                      "li",
                      { key: s.id },
                      hnamed(
                        h("button", {
                          type: "button",
                          className: s.done ? "gd-done" : passed ? "gd-skipped" : "",
                          "aria-current": s.id === step.id ? "step" : null,
                          onclick: () => go(s.id),
                        }, h("span", { className: "gd-tick" }, s.done ? "✓" : passed ? "–" : " "), ` ${s.number} ${s.title}`),
                        `Step ${s.number}: ${s.title}${s.done ? ", done" : passed ? ", skipped" : ""}`,
                      ),
                    );
                  }),
                ),
                hbutton("Show me everything", () => ctx.everything("files")),
              ),
              "Steps",
            ),
            hnamed(
              h(
                "section",
                { className: "gd-step" },
                h(Heading, { key: step.id, focused: () => focusHeading }, `${step.number} ${step.title}`),
                h("p", { className: "gd-question" }, step.question),
                // Test it lists the check's errors itself, so does not say the
                // first twice
                step.done || step.id === "test" ? null : h("p", { className: "hint gd-why" }, step.why),
                step.id === "fights" ? h("p", { className: "hint gd-wizard-note" }, "The guide goes on once the new encounter is Done, or cancelled.") : null,
                // What the design has, above the ways to add more
                listed
                  ? h(
                      "div",
                      { className: "gd-items" },
                      h("h3", null, "So far", h("span", { className: "hint" }, " (press one to see it and change it)")),
                      step.id === "places" ? placesTable(step) : step.id === "cast" ? castTable(step) : partsList(step),
                    )
                  : null,
                h("div", { key: `part:${step.id}`, className: "gd-part" }, partsOf(step.id)),
                h(
                  "div",
                  { className: "buttons gd-moves" },
                  index > 0 ? hbutton("Back", () => go(guide.steps[index - 1].id)) : null,
                  // Next is the way on once a step is done; Skip is not to be
                  // pressed for want of anything else, so it is plain
                  next
                    ? hbutton(step.done || saving ? "Next" : "Skip", () => {
                        if (!step.done && !saving) {
                          skipped().add(step.id);
                        }
                        go(next.id);
                      }, step.done || saving ? "main" : "")
                    : null,
                ),
                step.id === "test"
                  ? h(
                      "div",
                      { className: "gd-later hint" },
                      h("p", null, "What the guide does not ask is done in the blocks and the text, with the cookbook's recipes:"),
                      h("ul", null, ...LATER.map(([what, recipes]) => h(
                        "li",
                        { key: what },
                        h("strong", null, what),
                        ": ",
                        ...recipes.split("; ").flatMap((recipe, i) => [i ? "; " : null, recipeLink(recipe)]),
                      ))),
                    )
                  : null,
              ),
              "Step",
            ),
          ),
        ),
        root,
      );
      point();
    };

    ctx.onKept(async () => {
      if (!root.hidden) {
        await read();
        draw();
      }
    });

    return {
      root,
      /** Shown at the first step not done, or at `step`. */
      async shown(step = null) {
        // A step to go to, or one with a field to mark in it (see Problems)
        const spec = step && typeof step === "object" ? step : { step };
        markFor(spec);
        step = spec.step;
        root.hidden = false;
        if (!guide) {
          failure = null;
          draw();
        }
        await ctx.keep();
        await read();
        at = step ?? guide?.next ?? at ?? "test";
        draw();
      },
      /** The encounter wizard opened, or left. */
      wizarding(open) {
        wizarding = open;
        if (guide) {
          reading = false;
          draw();
          reading = true;
        }
      },
      /** The check changed: the last step says it. */
      checked() {
        if (!root.hidden && at === "test") {
          draw();
        }
      },
    };
  }

  return { view, placeForm, mapsOf, entityAt, withMap };
})();
