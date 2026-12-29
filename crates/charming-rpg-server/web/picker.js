// A picker: a long list to choose from, such as a game's items, spells or
// statuses, found by a search, narrowed by filters and read in groups (see
// Pickers in docs/page/module.md). Every long list on the page is one, so each finds,
// filters, counts and answers the keyboard the same way. It is a component,
// which keeps its own state, drawn by Preact (see Drawing with Preact in
// docs/page/module.md): a description for a screen drawn by Preact, and a handle for a
// part drawn by `el`.

import { Component, Dom, Fragment, h, opened, render } from "./vdom.js";

/** How many of several are wanted, in words: "2", "1 to 3" or "at least 1".
 * An action's short list of choices says it too (see `inputStep`). */
export const howMany = ({ min, max }) => (min === max ? `${max}` : max === Infinity ? `at least ${min}` : `${min} to ${max}`);

export const Picker = (() => {
  // Each kept picker's search, filters, sort and folds, by its `keep`, so a
  // redraw of what holds it starts where the last one was
  const kept = new Map();

  /** Text as searched: no case, accents, underscores or hyphens, so
   * "wand_of_magic_missiles" is found by "wand of magic". */
  const fold = (text) =>
    String(text ?? "")
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .toLowerCase()
      .replace(/[_-]+/g, " ");

  /** The words of a search. */
  const wordsOf = (query) => fold(query).split(/\s+/).filter(Boolean);

  /**
   * How well an item answers a search, lower first, or null for one which
   * does not: every word must be found in its label, key or words. One
   * whose label is the search comes first, then one whose label starts
   * with it, then one each of whose words begins a word of its label,
   * then one found in its label, then the rest.
   */
  const rank = (item, words) => {
    if (words.length === 0) {
      return 0;
    }
    const label = fold(item.label);
    const all = `${label} ${fold(item.key)} ${fold((item.words ?? []).join(" "))}`;
    if (!words.every((w) => all.includes(w))) {
      return null;
    }
    const said = words.join(" ");
    if (label === said) {
      return 0;
    }
    if (label.startsWith(said)) {
      return 1;
    }
    const labelWords = label.split(/\s+/);
    if (words.every((w) => labelWords.some((l) => l.startsWith(w)))) {
      return 2;
    }
    return words.every((w) => label.includes(w)) ? 3 : 4;
  };

  /** An item's values for a filter, as a list. */
  const valuesOf = (item, name) => {
    const v = item.facets?.[name];
    return v === undefined || v == null || v === "" ? [] : Array.isArray(v) ? v.map(String) : [String(v)];
  };

  /** Values in order: numbers, and fractions such as a challenge rating's
   * 1/4, by size first, then the rest by their letters. */
  const compareValues = (a, b) => {
    const n = (x) => {
      const m = /^(-?\d+)(?:\/(\d+))?$/.exec(x.trim());
      return m ? Number(m[1]) / Number(m[2] ?? 1) : null;
    };
    const [x, y] = [n(a), n(b)];
    if (x != null && y != null) {
      return x - y;
    }
    if (x != null || y != null) {
      return x != null ? -1 : 1;
    }
    const [p, q] = [fold(a), fold(b)];
    return p < q ? -1 : p > q ? 1 : 0;
  };

  let made = 0;

  /**
   * A picker. `options`:
   *
   * * `label`: what it lists, e.g. "Statuses", for its count and names
   * * `items`: each `{ id, label, key?, hint?, note?, badge?, end?, group?,
   *   facets?, words?, title?, unavailable?, className? }`: `hint` a line
   *   under its label, e.g. "Level 3, Evocation"; `note` and `badge` after
   *   it, e.g. "Neutral" and "yours"; `end` at its row's end, e.g. "50 XP";
   *   `facets` its value, or values, for each filter; `words` more it is
   *   found by; `unavailable` why it cannot be chosen
   * * `facets`: `[{ name, label }]`, filters by an item's `facets`, each a
   *   button for each value, or a list of them when it has more than ten.
   *   More than two are folded under "Filters", saying how many are chosen
   * * `groups`: `[{ name, label, folded? }]`, in order; one folded opens
   *   when a search or filter finds something in it
   * * `sorts`: `[{ label, compare }]`, the first the one at first; with
   *   none, items in the order given. A search with the first sort puts
   *   what it finds best first
   * * `choose`: "one", the default, each a button which calls `onPick`
   *   with the item; or `{ min, max, repeat }`, each a box, or a number for
   *   one chosen more than once, calling `onChange` with the ids chosen
   * * `chosen`: the ids chosen, or the one shown, at first. One picked is
   *   marked chosen, unless `mark` is false, e.g. for one which acts
   * * `compact`: for a form's field: what is chosen, with Change, which
   *   opens the list, closed again by choosing; open at first if nothing is
   * * `verb`: said before an item's label to a screen reader, e.g. "Start",
   *   or an item's own `verb`
   * * `extra(item)`: more for an item's row, such as an Add button
   * * `counted(shown)`: more for the count, e.g. ", 2 of them yours"
   * * `peek(item)`: what to show of the item pointed at or chosen, below
   *   the list: a description, or a promise of one, or null, e.g. the card
   *   of a definition (see An option drawn by its game's card in ENGINE.md)
   * * `owner`: called with the component as it is made, for a handle
   * * `keep`: a name to keep its search and filters by, so one made again,
   *   by a part drawn by `el`, starts where the last one was
   * * `limit`: how many are drawn before "Show more", 100 at first
   * * `searchFrom`: how many items it takes to have a search, 9 at first
   * * `placeholder`, `searchLabel`, `empty`, `className`
   *
   * `Picker.view(options)` describes one, for a screen drawn by Preact,
   * which keeps it for as long as it is drawn, with what its reader did
   * in it, as the description changes: draw it with a `key` for what it
   * lists. `Picker.picker(options)` makes one for a part drawn by `el`, and
   * gives `{ node, search, update(items, chosen?), chosen(), focus() }`.
   */

  class PickerView extends Component {
    listId = `picker-${(made += 1)}`;
    keepName = undefined;
    mine = null;
    stamp = undefined;
    // What is chosen: for one, the ids shown as chosen; for several, how
    // many times each is chosen
    shown = new Set();
    picked = new Map();
    open = true;
    searchEl = null;
    listEl = null;
    openerEl = null;
    o = null;
    // What `peek` last made, and of which item
    peekId = null;
    peekNode = null;
    peekTimer = null;

    constructor(props) {
      super(props);
      // For a handle, which asks it what is chosen and to focus
      props.owner?.(this);
    }

    setSearch = (node) => {
      this.searchEl = node;
    };

    setList = (node) => {
      this.listEl = node;
    };

    setOpener = (node) => {
      this.openerEl = node;
    };

    /** The options, with what was kept by `keep` and what is chosen read
     * again when it was given anew. */
    settle(props) {
      const o = {
        choose: "one",
        limit: 100,
        searchFrom: 9,
        facets: [],
        groups: [],
        sorts: [],
        mark: true,
        compact: false,
        ...props,
      };
      o.items ??= [];
      this.o = o;
      this.one = o.choose === "one";
      this.several = this.one ? null : { min: 0, max: Infinity, repeat: false, ...o.choose };
      if (!this.mine || this.keepName !== o.keep) {
        this.keepName = o.keep;
        this.mine = (o.keep && kept.get(o.keep)) || { query: "", facets: {}, sort: 0, more: 0, opened: [] };
        if (o.keep) {
          kept.set(o.keep, this.mine);
        }
      }
      const stamp = o.chosenAt ?? JSON.stringify(o.chosen ?? null);
      if (stamp !== this.stamp) {
        const first = this.stamp === undefined;
        this.stamp = stamp;
        this.shown = this.one ? new Set((o.chosen ?? []).map(String)) : new Set();
        this.picked = new Map();
        for (const id of this.one ? [] : o.chosen ?? []) {
          this.picked.set(String(id), (this.picked.get(String(id)) ?? 0) + 1);
        }
        if (first) {
          this.open = !o.compact || this.shown.size === 0;
        }
      }
      return o;
    }

    active() {
      return wordsOf(this.mine.query).length > 0 || Object.values(this.mine.facets).some((s) => s.length);
    }

    total() {
      return [...this.picked.values()].reduce((a, b) => a + b, 0);
    }

    /** The ids chosen of several, one for each time it is chosen. */
    ids() {
      return [...this.picked].flatMap(([id, times]) => Array(times).fill(id));
    }

    /** The search, opening a compact one to it. */
    focus() {
      if (this.open) {
        this.searchEl?.focus();
      } else {
        this.open = true;
        this.forceUpdate(() => this.searchEl?.focus());
      }
    }

    changed() {
      this.forceUpdate();
      this.o.onChange?.(this.ids());
    }

    /** Those found by the search and every filter but `except`'s. */
    found(except) {
      const words = wordsOf(this.mine.query);
      const out = [];
      this.o.items.forEach((item, at) => {
        const r = rank(item, words);
        if (r == null) {
          return;
        }
        for (const f of this.o.facets) {
          const wanted = this.mine.facets[f.name] ?? [];
          if (f.name !== except && wanted.length && !valuesOf(item, f.name).some((v) => wanted.includes(v))) {
            return;
          }
        }
        out.push({ item, rank: r, at });
      });
      return out;
    }

    /** Each filter's values, from the items, each with how many it would
     * find with the search and the other filters as they are. */
    facetControls() {
      const { o } = this;
      const state = this.mine;
      return o.facets.map((f) => {
        const all = new Set();
        o.items.forEach((item) => valuesOf(item, f.name).forEach((v) => all.add(v)));
        const wanted = state.facets[f.name] ?? [];
        wanted.forEach((v) => all.add(v));
        if (all.size === 0) {
          return null;
        }
        const values = [...all].sort(compareValues);
        const others = this.found(f.name);
        const counted = (v) => others.filter((x) => valuesOf(x.item, f.name).includes(v)).length;
        const set = (next) => {
          state.facets[f.name] = next;
          state.more = 0;
          this.forceUpdate();
        };
        if (values.length > 10) {
          return h(
            "label",
            { key: f.name, className: "picker-facet" },
            h("span", {}, f.label),
            h(
              "select",
              {
                "aria-label": f.label,
                value: wanted[0] ?? "",
                onchange: (event) => set(event.currentTarget.value ? [event.currentTarget.value] : []),
              },
              h("option", { key: "", value: "" }, "Any"),
              ...values.map((v) => h("option", { key: v, value: v }, `${v} (${counted(v)})`)),
            ),
          );
        }
        return h(
          "div",
          { key: f.name, className: "picker-facet", role: "group", "aria-label": f.label },
          h("span", {}, f.label),
          ...values.map((v) => {
            const on = wanted.includes(v);
            const n = counted(v);
            return h(
              "button",
              {
                key: `chip:${f.name}:${v}`,
                type: "button",
                className: "picker-chip",
                "aria-pressed": String(on),
                disabled: !on && n === 0,
                onclick: () => set(on ? wanted.filter((x) => x !== v) : [...wanted, v]),
              },
              v,
              h("span", { className: "picker-chip-count" }, ` ${n}`),
            );
          }),
        );
      }).filter(Boolean);
    }

    /** What is chosen of several, each with × to take it off, as a filter
     * may hide it. */
    picks() {
      const byId = new Map(this.o.items.map((item) => [String(item.id), item]));
      return h(
        "div",
        { className: "picker-picks" },
        h("span", { className: "picker-picked" }, `${this.total()} of ${howMany(this.several)} chosen`),
        ...[...this.picked].map(([id, times]) => {
          const label = byId.get(id)?.label ?? id;
          return h(
            "button",
            {
              key: `pick:${id}`,
              type: "button",
              className: "picker-pick",
              "aria-label": `Take off ${label}`,
              onclick: () => {
                this.picked.delete(id);
                this.changed();
              },
            },
            times > 1 ? `${label} ×${times}` : label,
            h("span", { "aria-hidden": "true" }, " ×"),
          );
        }),
      );
    }

    /** The item pointed at, or chosen, shown by `peek`: at once for what is
     * chosen or focused, a moment after for a pointer passing over rows. */
    point(item, soon = false) {
      const { peek } = this.o;
      if (!peek) {
        return;
      }
      const id = String(item.id);
      clearTimeout(this.peekTimer);
      if (this.peekId === id) {
        return;
      }
      const show = () => {
        this.peekId = id;
        const told = (node) => {
          if (this.peekId === id) {
            this.peekNode = node ?? null;
            this.forceUpdate();
          }
        };
        Promise.resolve(peek(item)).then(told, () => told(null));
      };
      if (soon) {
        this.peekTimer = setTimeout(show, 120);
      } else {
        show();
      }
    }

    componentWillUnmount() {
      clearTimeout(this.peekTimer);
    }

    /** One item's row: a button for one, else a box or a number. */
    row(item) {
      const { o, one, several } = this;
      const id = String(item.id);
      const blocked = Boolean(item.unavailable);
      // Each part a word apart, so it is read as "Guarded guarded", not
      // run together
      const words = [
        h("span", { className: "picker-label" }, item.label),
        ...[
          item.note ? h("span", { className: "option-note" }, item.note) : null,
          item.badge ? h("span", { className: "picker-badge" }, item.badge) : null,
          item.end ? h("span", { className: "picker-end" }, item.end) : null,
          item.hint ? h("span", { className: "picker-hint" }, item.hint) : null,
          blocked ? h("span", { className: "picker-why-not" }, item.unavailable) : null,
        ].filter(Boolean).flatMap((part) => [" ", part]),
      ];
      let control;
      if (one) {
        control = h(
          "button",
          {
            type: "button",
            className: "picker-option",
            title: item.title ?? "",
            "aria-pressed": String(this.shown.has(id)),
            "aria-disabled": blocked ? "true" : null,
            "aria-label": item.verb ?? o.verb ? `${item.verb ?? o.verb} ${item.label}` : null,
            "data-id": id,
            onmouseenter: () => this.point(item, true),
            onfocus: () => this.point(item),
            onclick: () => {
              if (blocked) {
                return;
              }
              this.point(item);
              if (o.mark) {
                this.shown = new Set([id]);
              }
              if (o.compact) {
                this.open = false;
              }
              this.forceUpdate(o.compact ? () => this.openerEl?.focus() : undefined);
              o.onPick?.(item);
            },
          },
          ...words,
        );
      } else if (several.repeat) {
        control = h(
          "label",
          { className: "picker-option picker-several", title: item.title ?? "" },
          h("input", {
            type: "number",
            min: 0,
            step: 1,
            inputMode: "numeric",
            value: String(this.picked.get(id) ?? 0),
            disabled: blocked,
            "aria-label": item.label,
            "data-id": id,
            onchange: (event) => {
              const n = Math.max(0, Math.floor(Number(event.currentTarget.value) || 0));
              if (n) {
                this.picked.set(id, n);
              } else {
                this.picked.delete(id);
              }
              this.changed();
            },
          }),
          ...words,
        );
      } else {
        control = h(
          "label",
          { className: "picker-option picker-several", title: item.title ?? "" },
          h("input", {
            type: "checkbox",
            checked: this.picked.has(id),
            disabled: blocked || (!this.picked.has(id) && this.total() >= several.max),
            "data-id": id,
            onchange: (event) => {
              if (event.currentTarget.checked) {
                this.picked.set(id, 1);
              } else {
                this.picked.delete(id);
              }
              this.changed();
            },
          }),
          ...words,
        );
      }
      // What a caller adds to a row is a description, or an element made by
      // `el`
      const extra = (o.extra ? [o.extra(item)].flat() : [])
        .filter((x) => x != null && x !== false)
        .map((x) => (x instanceof Node ? h(Dom, { node: x }) : x));
      return h(
        "li",
        { key: id, className: `picker-row${this.shown.has(id) || this.picked.has(id) ? " chosen" : ""} ${item.className ?? ""}`.trim() },
        control,
        ...extra,
      );
    }

    /** The items found, in their groups, each group with its rows, the
     * button for more and what is said where nothing is found. */
    listParts(facetCount) {
      const { o } = this;
      const state = this.mine;
      const items = o.items;
      // Those found, in their groups' order, then by the sort, then best
      // found first, then as given
      const groupAt = new Map(o.groups.map((g, i) => [g.name, i]));
      const compare = o.sorts[state.sort]?.compare;
      const bySearch = state.sort === 0;
      const shown = this.found(null).sort((a, b) =>
        (groupAt.get(a.item.group) ?? groupAt.size) - (groupAt.get(b.item.group) ?? groupAt.size)
        || (compare ? compare(a.item, b.item) : 0)
        || (bySearch ? a.rank - b.rank : 0)
        || a.at - b.at
      );
      const limit = o.limit * (state.more + 1);
      const drawn = shown.slice(0, limit);
      // The groups, in order, each with those drawn of it
      const groups = [];
      for (const { item } of drawn) {
        const name = item.group ?? null;
        let g = groups.find((x) => x.name === name);
        if (!g) {
          const declared = o.groups.find((x) => x.name === name);
          g = { name, label: declared?.label ?? name, folded: declared?.folded ?? false, rows: [], of: 0 };
          groups.push(g);
        }
        g.rows.push(this.row(item));
      }
      for (const g of groups) {
        g.of = shown.filter((x) => (x.item.group ?? null) === g.name).length;
      }
      const headed = groups.length > 1 || groups.some((g) => g.folded);
      const sections = groups.map((g) => {
        const rows = h("ul", { className: "picker-rows" }, ...g.rows);
        const key = `group:${g.name ?? ""}`;
        if (!headed) {
          return h(Fragment, { key }, rows);
        }
        if (g.folded) {
          return h(
            "details",
            {
              key,
              className: "picker-group",
              ref: opened(state.opened.includes(g.name) || this.active()),
              ontoggle: (event) => {
                if (!this.active()) {
                  state.opened = event.currentTarget.open
                    ? [...new Set([...state.opened, g.name])]
                    : state.opened.filter((x) => x !== g.name);
                }
              },
            },
            h("summary", {}, `${g.label} (${g.of})`),
            rows,
          );
        }
        return h("section", { key, className: "picker-group" }, h("h4", {}, `${g.label} (${g.of})`), rows);
      });
      const more = shown.length > drawn.length
        ? h(
          "button",
          {
            key: "more",
            type: "button",
            className: "small picker-more",
            onclick: () => {
              state.more += 1;
              this.forceUpdate();
            },
          },
          `Show ${Math.min(o.limit, shown.length - drawn.length)} more of ${shown.length - drawn.length}`,
        )
        : null;
      const nothing = items.length === 0
        ? h("p", { key: "nothing", className: "hint" }, o.empty ?? "There is nothing to choose.")
        : shown.length === 0
        ? h(
          "div",
          { key: "nothing", className: "picker-nothing" },
          h("p", { className: "hint" }, state.query.trim() ? `Nothing is called “${state.query.trim()}”${facetCount && Object.values(state.facets).some((s) => s.length) ? " with these filters" : ""}.` : "Nothing has these filters."),
          // What the owner offers instead, given what was searched for
          state.query.trim() ? o.nothing?.(state.query.trim()) ?? null : null,
        )
        : null;
      return { parts: [...sections, more, nothing], shown };
    }

    /** The controls of the keyboard: the options, their boxes and Show
     * more, which can be reached. */
    controls() {
      return [...(this.listEl?.querySelectorAll(".picker-option, .picker-option input, .picker-more") ?? [])]
        .filter((c) => !(c.tagName === "LABEL") && !c.closest("details:not([open])"));
    }

    render(props) {
      const o = this.settle(props);
      const { one } = this;
      const state = this.mine;
      const items = o.items;
      // The filters, folded when there are more than two
      const facetControls = this.facetControls();
      const folded = o.facets.length > 2;
      const chosenFacets = o.facets.filter((f) => (state.facets[f.name] ?? []).length).length;
      const facetsBox = h("div", { className: "picker-facets" }, ...facetControls);
      const { parts, shown } = this.listParts(facetControls.length);
      // How many of how many, and by which filters
      const by = o.facets
        .filter((f) => (state.facets[f.name] ?? []).length)
        .map((f) => `${f.label} ${state.facets[f.name].join(" or ")}`)
        .join(", ");
      const count = `${o.label ?? ""}${by ? `: ${by}` : ""}: ${shown.length} of ${items.length}${o.counted ? o.counted(shown.map((x) => x.item)) : ""}`;
      // What is chosen, and Change, for a compact one; the rest in its body
      const at = items.find((item) => this.shown.has(String(item.id)));
      // Not "Close", which the dialog around a picker says too
      const action = this.open ? "Done" : at ? "Change" : "Choose";
      const lower = String(o.label ?? "").toLowerCase();
      // The search, and the keyboard: down from the search to the list, up
      // and down in it, Enter choosing the first found, Escape emptying it,
      // and a letter typed in the list going to the search
      const search = h("input", {
        ref: this.setSearch,
        type: "search",
        className: "picker-search",
        autocomplete: "off",
        spellcheck: false,
        value: state.query,
        placeholder: o.placeholder ?? "Find by name",
        "aria-label": o.searchLabel ?? `Find ${lower}`.trim(),
        "aria-controls": this.listId,
        "data-picker": o.keep ?? null,
        oninput: (event) => {
          state.query = event.currentTarget.value;
          state.more = 0;
          this.forceUpdate();
        },
        onkeydown: (event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault();
            this.controls()[0]?.focus();
          } else if (event.key === "Enter") {
            event.preventDefault();
            if (state.query.trim()) {
              this.controls().find((c) => c.getAttribute("aria-disabled") !== "true" && !c.disabled)?.click();
            }
          } else if (event.key === "Escape" && event.currentTarget.value) {
            event.preventDefault();
            event.stopPropagation();
            state.query = "";
            this.forceUpdate();
          }
        },
      });
      const tools = h(
        "div",
        { className: "picker-tools" },
        items.length >= o.searchFrom || o.facets.length ? search : null,
        o.sorts.length > 1
          ? h(
            "select",
            {
              className: "picker-sort",
              "aria-label": "Sort",
              value: String(state.sort),
              onchange: (event) => {
                state.sort = Number(event.currentTarget.value);
                this.forceUpdate();
              },
            },
            ...o.sorts.map((s, i) => h("option", { key: `sort:${s.label}`, value: String(i) }, s.label)),
          )
          : null,
        h(
          "button",
          {
            type: "button",
            className: "small picker-clear",
            hidden: !this.active(),
            onclick: () => {
              state.query = "";
              state.facets = {};
              state.more = 0;
              this.forceUpdate(() => this.searchEl?.focus());
            },
          },
          "Clear",
        ),
      );
      const body = h(
        "div",
        { className: "picker-body", hidden: o.compact && !this.open },
        tools,
        folded
          ? h(
            "details",
            { className: "picker-filters" },
            h("summary", {}, chosenFacets ? `Filters: ${chosenFacets} chosen` : "Filters"),
            facetsBox,
          )
          : facetsBox,
        h("p", { className: "picker-count hint", role: "status" }, count),
        one ? null : this.picks(),
        h("div", { className: "picker-list", id: this.listId, ref: this.setList, onkeydown: (event) => this.listKey(event) }, ...parts),
      );
      return h(
        "div",
        { className: `picker ${o.compact ? "picker-compact " : ""}${o.className ?? ""}`.trim(), role: "group", "aria-label": o.label ?? null },
        o.compact
          ? h(
            "div",
            { className: "picker-current" },
            h("span", { className: "picker-current-label" }, at ? at.label : this.shown.size ? [...this.shown][0] : "Nothing chosen"),
            h(
              "button",
              {
                ref: this.setOpener,
                type: "button",
                className: "small picker-opener",
                "aria-controls": this.listId,
                "aria-expanded": String(this.open),
                "aria-label": `${action} ${lower}`.trim(),
                onclick: () => {
                  this.open = !this.open;
                  this.forceUpdate(() => this.open && this.searchEl?.focus());
                },
              },
              action,
            ),
          )
          : null,
        body,
        this.peekNode ? h("div", { className: "picker-peek", "aria-live": "polite" }, this.peekNode) : null,
      );
    }

    /** Up and down in the list, and a letter typed there going to the
     * search. */
    listKey(event) {
      const all = this.controls();
      const at = all.indexOf(document.activeElement);
      if (at < 0) {
        return;
      }
      const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: all.length - 1 }[event.key];
      if (to !== undefined) {
        event.preventDefault();
        (to < 0 ? this.searchEl : all[Math.min(to, all.length - 1)])?.focus();
      } else if (event.key.length === 1 && event.key !== " " && !event.ctrlKey && !event.metaKey && !event.altKey && this.searchEl?.isConnected) {
        this.searchEl.focus();
      }
    }
  }

  /** A picker as a description, for a screen drawn by Preact (see
   * `picker` for its options): it keeps what its reader did in it while
   * it is drawn, as a description with the same key. */
  const view = (options) => h(PickerView, options);

  function picker(options) {
    // A part drawn by `el` is drawn again whole, so a picker made again
    // starts where the last one was, by `keep`, with its search's focus: the
    // one it replaces had it as it was made
    const had = options.keep && document.activeElement?.dataset?.picker === options.keep
      ? { at: document.activeElement.selectionStart, end: document.activeElement.selectionEnd }
      : null;
    // It is drawn into a box of its own and its root is its node, which
    // stays the same element, wherever it is put
    const box = document.createElement("div");
    let items = options.items ?? [];
    let given = options.chosen;
    let givenAt = 0;
    let inside = null;
    const draw = () => render(h(PickerView, { ...options, items, chosen: given, chosenAt: givenAt, owner: (made) => { inside = made; } }), box);
    draw();
    const node = box.firstChild;
    if (had) {
      requestAnimationFrame(() => {
        const search = node.querySelector(".picker-search");
        if (search?.isConnected && (document.activeElement === document.body || !document.activeElement?.isConnected)) {
          search.focus();
          search.setSelectionRange(had.at, had.end);
        }
      });
    }
    return {
      node,
      get search() {
        return node.querySelector(".picker-search");
      },
      /** New items, and what is chosen, keeping the search and filters. */
      update(next, chosen) {
        items = next;
        if (chosen !== undefined) {
          given = chosen;
          givenAt += 1;
        }
        draw();
      },
      /** The ids chosen of several, one for each time it is chosen. */
      chosen: () => inside.ids(),
      /** The search, opening a compact one to it. */
      focus: () => inside.focus(),
    };
  }

  /** Forgets what a kept picker was showing, e.g. when it lists another
   * kind of thing. */
  const forget = (keep) => kept.delete(keep);

  return { picker, view, forget, fold, rank };
})();
