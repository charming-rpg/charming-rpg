// Sheets (see Sheets in docs/dsl/sheets.md): a page draws the sheet model the API sends, with
// one function for each of the engine's fixed set of components. It knows no
// game. Each part carries stable class names, e.g. `sheet-stat`,
// `mark-trained` and `src-race`, which a theme's stylesheet styles; with no
// theme, the page's own look serves. Text from a game system is only ever set
// as text. A sheet is described, and drawn by Preact (see Drawing with Preact
// in docs/page/module.md), so what its reader is doing in it stays as the page is drawn
// again.
import { Markdown } from "./markdown.js";
import { Prose, plainProse } from "./prose.js";
import { Component, Fragment, h, keyed, keysOf, render } from "./vdom.js";
import { possessive } from "./words.js";

/** A game system's picture which did not load, e.g. one its `art` folder
 * lacks, which `charming-rpg check` warns of: hidden, so the option or row is
 * drawn as with no picture, not with a broken one. Hidden rather than taken
 * out, as Preact keeps the element. */
export function hideMissing(event) {
  event.currentTarget.hidden = true;
}

export const Sheet = (() => {
  /** The URL of a theme's file: a shared theme's, or a game system's own. */
  function themeUrl(f) {
    const file = encodeURIComponent(f.file);
    const at = f.system
      ? `api/v1/systems/${encodeURIComponent(f.system)}/theme/${file}`
      : `api/v1/themes/${encodeURIComponent(f.theme)}/${file}`;
    return f.id ? `${at}#${encodeURIComponent(f.id)}` : at;
  }

  /** Adds a theme's stylesheets to the page, once each. */
  function useTheme(theme) {
    for (const style of theme?.styles ?? []) {
      const href = themeUrl(style);
      if (![...document.querySelectorAll("link[data-theme]")].some((l) => l.getAttribute("href") === href)) {
        const link = document.createElement("link");
        link.rel = "stylesheet";
        link.href = href;
        link.dataset.theme = style.theme;
        document.head.append(link);
      }
    }
  }

  /** A help or description for a tooltip: its marks taken out. */
  const plain = (text) => (text ? plainProse(text) : undefined);

  // Whether the group being drawn is laid out as prose, a stat block read whole.
  let proseGroup = false;

  // How the engine writes a value of nothing.
  const NOTHING = "—";

  // What each sheet on screen remembers between redraws: the page shown, the
  // groups made compact, a list's search, filters and chosen entry, and a
  // note being written.
  const kept = new Map();
  function memory(model) {
    const key = `${model.sheet}:${model.subject}`;
    if (!kept.has(key)) {
      kept.set(key, { page: model.page, compact: new Set(), search: {}, filters: {}, chosen: {}, notes: {} });
    }
    return kept.get(key);
  }

  // Draws the part of the page being described again, for what the sheet's
  // reader changed in it. Each part which changes something takes the one
  // of the sheet it is drawn in, as it is drawn.
  let again = () => {};

  // The steps a group has already said are still to choose, and a card's
  // name, for a part with none, while it is drawn.
  let toChoose = null;
  let cardLabel = null;

  /** A part of a sheet which draws itself again as its reader changes it. */
  class Live extends Component {
    render(props, state) {
      again = () => this.forceUpdate();
      return this.describe(props, state);
    }
  }

  /** A sheet, with its pages as tabs: the page the caller read, or the one
   * its reader opened since. */
  class SheetView extends Live {
    state = { read: null, error: null };

    open = async (page) => {
      const { model, ctx } = this.props;
      if (page.name === memory(model).page) {
        return;
      }
      try {
        const next = await ctx.page(page.name, model);
        ctx.why?.close?.();
        this.setState({ read: { of: model, model: next }, error: null });
      } catch (e) {
        this.setState({ error: `Cannot open ${page.label}: ${e.message}` });
      }
    };

    describe({ model, ctx }, { read, error }) {
      useTheme(model.theme);
      const shown = read?.of === model ? read.model : model;
      const mine = memory(model);
      mine.page = shown.page;
      const tabs = (event) => [...event.currentTarget.querySelectorAll("[role=tab]")];
      return h(
        "div",
        { className: "sheet", "data-themes": (model.theme?.themes ?? []).join(" "), "data-sheet": model.sheet, "data-subject": model.subject },
        h(
          "div",
          { className: "sheet-head" },
          h(ctx.titled === false ? "p" : "h2", { className: "sheet-title" }, model.title),
          ctx.head?.(model) ?? null,
          ctx.printable
            ? h(
              "button",
              {
                type: "button",
                className: "sheet-print-button small",
                title: "Print every page of this sheet, or save it as a PDF",
                onclick: async () => {
                  try {
                    this.setState({ error: null });
                    await print(shown, ctx);
                  } catch (e) {
                    this.setState({ error: `Cannot print: ${e.message}` });
                  }
                },
              },
              "Print",
            )
            : null,
        ),
        model.pages.length > 1
          ? h(
            "div",
            {
              className: "sheet-tabs",
              role: "tablist",
              "aria-label": `Pages of ${possessive(model.title)} sheet`,
              // Arrow keys move between tabs, as tabs do.
              onkeydown: (event) => {
                const all = tabs(event);
                const at = all.indexOf(document.activeElement);
                if (at < 0 || !["ArrowLeft", "ArrowRight"].includes(event.key)) {
                  return;
                }
                const next = all[(at + (event.key === "ArrowRight" ? 1 : all.length - 1)) % all.length];
                next.focus();
                next.click();
              },
            },
            ...model.pages.map((p) =>
              h(
                "button",
                {
                  key: p.name,
                  type: "button",
                  role: "tab",
                  className: "sheet-tab",
                  "data-page": p.name,
                  "aria-selected": String(p.name === shown.page),
                  tabIndex: p.name === shown.page ? 0 : -1,
                  onclick: () => this.open(p),
                },
                p.label,
              )
            ),
          )
          : null,
        h(
          "div",
          {
            className: "sheet-body",
            // A value with `opens` shows its page, as its tab would; one of a
            // sheet shown inside this one is that sheet's
            onclick: (event) => {
              const opens = event.target.closest?.("[data-opens]");
              if (opens && opens.closest(".sheet") === event.currentTarget.closest(".sheet")) {
                const page = model.pages.find((g) => g.name === opens.dataset.opens);
                if (page) {
                  this.open(page);
                }
              }
            },
          },
          error ? h("p", { className: "error" }, error) : null,
          // Each page is drawn afresh, not as the last one changed
          h(Fragment, { key: shown.page }, ...pageParts(shown, ctx, mine)),
        ),
      );
    }
  }

  /** A sheet (see Sheets in docs/dsl/sheets.md), drawn with its pages as tabs. `ctx`
   * gives what the page around it does: `page(name, model)` reads another page,
   * `ask(cell)` explains a value, `why` draws Explain as the rest of the
   * page does (`button(shown, entity, ask, props)` and `box(entity,
   * attribute, stamp)`, each a description), `head(model)` gives what sits
   * beside the title, such as a portrait, `art(image)` gives the URL of a
   * picture in the game system's art, `act(option)` takes an action,
   * `write(attribute, text)` writes a note, and `detail(sheet, entity)`
   * reads the sheet of a list's entry; `titled: false` says its title as
   * text, not a heading, where what is around it is headed by the same
   * name, as the Editor's preview is. It is a description, for a part drawn
   * by Preact, or `nodes(...)` for one drawn by `el`. */
  function draw(model, ctx) {
    return h(SheetView, { model, ctx });
  }

  /** A form of an entity, drawn again as it is changed. */
  class FormView extends Live {
    describe({ model, ctx }) {
      return formBody(model, ctx);
    }
  }

  /** A form of an entity, for where many are shown (see Forms in docs/dsl/sheets.md):
   * a line in one row, a card in a box, a badge as a bar and marks. With no
   * form to draw, a line or a card is its name and its summary, and a badge
   * nothing. `ctx` is as for `draw`, and `ctx.title`, if false, leaves the
   * name out, for a place which shows it already. */
  function form(model, ctx) {
    return h(FormView, { model, ctx });
  }

  function formBody(model, ctx) {
    useTheme(model.theme);
    const attributes = {
      className: `sheet sheet-form form-${model.form}${model.drawn ? ` drawn-${model.drawn}` : ""}`,
      "data-themes": (model.theme?.themes ?? []).join(" "),
      "data-sheet": model.sheet ?? "",
      "data-subject": model.subject,
      "data-place": model.place.name,
    };
    const title = ctx.title === false || model.form === "badge"
      ? null
      : h("span", { className: "form-title" }, model.title);
    if (!model.drawn) {
      return h(
        "div",
        attributes,
        title,
        model.summary && model.form !== "badge" ? h("span", { className: "form-summary quiet" }, model.summary) : null,
      );
    }
    const mine = memory({ sheet: `${model.sheet}:${model.drawn}`, subject: model.subject, page: model.drawn });
    return h(
      "div",
      attributes,
      title,
      ...parts(model.parts, model, ctx, mine),
      model.errors?.length
        ? h("span", { className: "sheet-value failed", title: model.errors.join("\n") }, "!")
        : null,
    );
  }

  /** What one page holds: its columns of groups, its errors and its key. */
  function pageParts(model, ctx, mine) {
    return [
      columns(model.columns, model, ctx, mine),
      model.errors?.length
        ? h("section", { className: "sheet-errors" }, ...model.errors.map((e) => h("p", {}, `Error: ${e}`)))
        : null,
      key(model.key, ctx),
    ];
  }

  function columns(cs, model, ctx, mine) {
    return h(
      "div",
      { className: "sheet-columns" },
      ...cs.map((c, i) =>
        h(
          "div",
          { key: i, className: `sheet-column ${c.width}` },
          ...c.groups.map((g) => keyed(group(g, model, ctx, mine), g.path)),
        )
      ),
    );
  }

  /** The components of a group or card, each kept for what it is. */
  function parts(ps, model, ctx, mine) {
    const named = keysOf(ps.map((p) => p.path ?? `${p.kind}:${p.label ?? ""}`));
    return ps.map((p, i) => keyed(part(p, model, ctx, mine), named[i]));
  }

  function group(g, model, ctx, mine) {
    const refresh = again;
    const compact = !ctx.print && mine.compact.has(g.path);
    // While a character is made, the step on screen lights the groups it
    // fills, and a group opens the step which fills it.
    const steps = g.steps ?? [];
    const lit = ctx.step && steps.includes(ctx.step);
    const needs = steps.some((id) => ctx.needs?.(id));
    let step = null;
    if (lit) {
      step = h("span", { className: "sheet-filled-by" }, `Filled by ${ctx.stepLabel?.(ctx.step) ?? ctx.step}`);
    } else if (steps.length && ctx.goStep && needs) {
      // A step still to do: once none is, the group has nothing to ask for,
      // and naming a step already done (Casting's "Background increases")
      // only sends the player somewhere with nothing to change
      const to = steps.find((id) => ctx.needs?.(id));
      const label = ctx.stepLabel?.(to) ?? to;
      step = h(
        "button",
        { type: "button", className: "sheet-open-step", title: `${label} fills this`, onclick: () => ctx.goStep(to) },
        `Go to ${label}`,
      );
    }
    // A group says once what is still to choose, and which step gives it:
    // the rest of what waits on that step is "—"
    const outer = toChoose;
    toChoose = new Set();
    const outerProse = proseGroup;
    proseGroup = g.layout === "prose";
    const drawn = parts(g.parts, model, ctx, mine);
    proseGroup = outerProse;
    toChoose = outer;
    return h(
      "section",
      {
        className: `sheet-group layout-${g.layout}${g.scroll && !ctx.print ? " scroll" : ""}${compact ? " compact" : ""}${lit ? " filled-now" : ""}${needs ? " needs-step" : ""}`,
        "data-path": g.path,
        "aria-label": g.label,
      },
      h(
        "div",
        { className: "sheet-group-head" },
        h("h3", { className: "sheet-group-title", title: plain(g.help) }, g.label),
        step,
        g.compact && !ctx.print
          ? h(
            "button",
            {
              type: "button",
              className: "sheet-compact",
              "aria-pressed": String(compact),
              onclick: () => {
                if (mine.compact.has(g.path)) {
                  mine.compact.delete(g.path);
                } else {
                  mine.compact.add(g.path);
                }
                refresh();
              },
            },
            compact ? "Full" : "Compact",
          )
          : null,
      ),
      h("div", { className: "sheet-group-body" }, ...drawn),
    );
  }

  /** One component, by its kind. One this page does not know is left out. */
  function part(p, model, ctx, mine) {
    switch (p.kind) {
      case "card": {
        // In a group, which says once what is still to choose; alone, a
        // card says it once itself.
        const outer = toChoose;
        const outerLabel = cardLabel;
        toChoose = outer ?? new Set();
        cardLabel = p.label ?? null;
        const drawn = parts(p.parts, model, ctx, mine);
        toChoose = outer;
        cardLabel = outerLabel;
        return h(
          "div",
          { className: "sheet-card", title: plain(p.help) ?? "" },
          p.label ? h("h4", { className: "sheet-card-title" }, p.label) : null,
          ...drawn,
        );
      }
      case "stat":
        return stat(p, model, ctx);
      case "row":
        return row(p, model, ctx);
      case "track":
        return track(p, model, ctx);
      case "chips":
        return chips(p);
      case "text":
        return text(p, model, ctx, mine);
      case "list":
        return list(p, model, ctx, mine);
      case "abilities":
        return abilities(p, ctx);
      case "figure":
        return figure(p, model, ctx);
      case "actions": {
        // Nothing on paper can be pressed
        if (ctx.print) {
          return null;
        }
        // A command the place already has a button for, as a creature's own
        // Attack beside its name in Turns, is not offered twice
        const buttons = p.buttons.filter((b) => !(b.command && ctx.covered?.has(b.command.command)));
        const named = keysOf(buttons.map((b) => b.command ?? b.ask ?? b.option?.label ?? b.label));
        return h(
          "div",
          { className: "sheet-actions" },
          h("span", { className: "sheet-label" }, p.label),
          ...buttons.map((b, i) =>
            keyed(
              b.command
                ? commandButton(b, model, ctx)
                : b.ask
                ? askButton(b, model, ctx)
                : actionButton(b.label, b.option, b.unavailable, ctx),
              named[i],
            )
          ),
        );
      }
      case "journal": {
        const lines = keysOf(p.lines);
        return h(
          "div",
          { className: "sheet-journal" },
          h("h4", {}, p.label),
          p.lines.length
            ? h("ol", { className: "sheet-journal-lines" }, ...p.lines.map((l, i) => h("li", { key: lines[i] }, l)))
            : h("p", { className: "quiet" }, "Nothing yet."),
        );
      }
      case "seats":
        return h(
          "ul",
          { className: "sheet-seats" },
          ...p.seats.map((s) =>
            h(
              "li",
              { key: s.seat_name },
              h("strong", {}, s.name),
              s.name === s.seat_name ? "" : ` (${s.seat_name})`,
              s.player ? `, played by ${s.player}` : "",
            )
          ),
        );
      case "sheet":
        return embedded(p, model, ctx, mine);
      case "preview":
        return h(
          "div",
          { className: "sheet-preview" },
          h("h4", {}, p.label),
          p.error ? h("p", { className: "quiet" }, p.error) : null,
          ...p.rows.map((r, i) =>
            h(
              "p",
              { key: `${r.label}:${i}`, className: "sheet-preview-row" },
              h("span", { className: "sheet-label" }, `${r.label} `),
              h("span", { className: "was" }, r.before),
              " → ",
              h("span", { className: "becomes" }, r.after),
            )
          ),
        );
      default:
        return null;
    }
  }

  /** A number stays on one line with the word after it, its unit in any
   * game's words, "60 feet", "10 minutes", "15 gp": a long value wraps
   * between its other words. */
  function together(text) {
    return typeof text === "string" ? text.replace(/(\d) (?=\p{L})/gu, "$1\u00a0") : text;
  }

  /** A value: its text, which explains itself when pressed if it can. It
   * is the description of the value, and of the box its explanation opens
   * in, if it has one. */
  function value(cell, label, model, ctx) {
    // While a character is made: still to choose, with the step which
    // gives it, once in a card; or what a choice pointed at, or finishing,
    // would change.
    if (cell.step && ctx.goStep && toChoose?.has(cell.step)) {
      return [
        h("span", { className: "sheet-value to-choose-again", title: `Needs ${ctx.stepLabel?.(cell.step) ?? cell.step}` }, "—"),
        null,
      ];
    }
    if (cell.step && ctx.goStep) {
      toChoose?.add(cell.step);
      return [
        h(
          "button",
          {
            type: "button",
            className: "sheet-value to-choose",
            title: `Go to ${ctx.stepLabel?.(cell.step) ?? cell.step}`,
            onclick: () => ctx.goStep(cell.step),
          },
          `${cell.text}\u00a0›`,
        ),
        null,
      ];
    }
    if (cell.was !== undefined && cell.was != null) {
      // Said once in a card; the rest say it on pointing at them.
      let because = null;
      if (cell.because && !toChoose?.has(`because:${cell.because}`)) {
        toChoose?.add(`because:${cell.because}`);
        because = h("span", { className: "sheet-because" }, cell.because);
      }
      return [
        h(
          "span",
          {
            className: "sheet-value moved",
            title: cell.because ? `${cell.was} → ${cell.text}, ${cell.because}` : undefined,
            "aria-label": `${label}: ${cell.was}, becoming ${cell.text}${cell.because ? `, ${cell.because}` : ""}`,
          },
          h("span", { className: "was" }, cell.was),
          " → ",
          h("span", { className: "becomes" }, together(cell.text)),
          because,
        ),
        null,
      ];
    }
    if (cell.hidden) {
      return [h("span", { className: "sheet-value hidden", title: "You cannot see this." }, "?"), null];
    }
    if (cell.error !== undefined && cell.error != null) {
      return [h("span", { className: "sheet-value failed", title: cell.error }, together(cell.text)), null];
    }
    // Nothing, "—", is not offered to explain: an empty slot explained says
    // only that it is empty.
    // A sheet with no way to ask, as a library character's, explains nothing.
    if (!ctx.why || (!cell.attribute && !(cell.explains && ctx.ask)) || cell.text === NOTHING) {
      return [h("span", { className: "sheet-value" }, together(cell.text)), null];
    }
    const entity = cell.entity ?? model.subject;
    const id = cell.attribute ?? cell.path;
    const ask = () => ctx.ask(cell, model);
    const shown = { label, value: together(cell.text), attribute: id };
    return [
      ctx.why.button(shown, entity, ask, {
        className: "sheet-value asks",
        title: `${label} ${cell.text}: press to see how it was worked out`,
      }),
      ctx.why.box(entity, id, model),
    ];
  }

  function fromChip(source) {
    if (!source) {
      return null;
    }
    return h("span", { className: `sheet-from${source.class ? ` src-${source.class}` : ""}`, title: `From ${source.name}` }, source.name);
  }

  /** A value with `opens`: a button which shows that page of the sheet, as
   * a line under Attacks opens Spells. Where the sheet does not show that
   * page, as while a character is made with some pages only, it is the value
   * as it is. `draw` opens the page. */
  function opener(p, model, shown, ctx) {
    const page = p.opens ? model.pages.find((g) => g.name === p.opens) : null;
    if (!page || ctx.print) {
      return shown;
    }
    return h(
      "button",
      {
        type: "button",
        className: "sheet-value sheet-opens",
        "data-opens": page.name,
        title: `Open ${page.label}`,
        "aria-label": `${p.value.text}: open ${page.label}`,
      },
      p.value.text,
    );
  }

  function stat(p, model, ctx) {
    const [valued, box] = value(p.value, p.label || cardLabel || "", model, ctx);
    const shown = opener(p, model, valued, ctx);
    return h(
      "div",
      { className: `sheet-stat${p.shape ? " shaped" : ""}${p.source?.class ? ` src-${p.source.class}` : ""}`, title: plain(p.help) },
      p.shape ? h("img", { className: "sheet-shape", src: themeUrl(p.shape), alt: "" }) : null,
      h("span", { className: "sheet-label" }, p.label),
      h("span", { className: "sheet-big" }, shown),
      p.small ? h("span", { className: "sheet-small" }, value(p.small, p.label, model, ctx)[0]) : null,
      fromChip(p.source),
      box,
    );
  }

  function markSymbol(name) {
    return h("span", { className: `sheet-mark mark-${name}`, "aria-hidden": "true" });
  }

  function row(p, model, ctx) {
    const [valued, box] = value(p.value, p.label, model, ctx);
    const shown = opener(p, model, valued, ctx);
    return h(
      "div",
      {
        className: `sheet-row${p.mark ? ` marked mark-${p.mark}` : ""}${p.source?.class ? ` src-${p.source.class}` : ""}`,
        title: plain(p.help),
      },
      p.mark ? markSymbol(p.mark) : h("span", { className: "sheet-mark none", "aria-hidden": "true" }),
      h("span", { className: "sheet-label" }, p.label),
      fromChip(p.source),
      // A picture of what it names, where its definition has one
      p.value.image && ctx.art
        ? h("img", { className: "sheet-row-art", src: ctx.art(p.value.image), alt: "", loading: "lazy", decoding: "async", onerror: hideMissing })
        : null,
      shown,
      box,
    );
  }

  /** The most pips or boxes drawn; past this a track is a bar. */
  const MOST_PIPS = 20;

  function track(p, model, ctx) {
    const [shown, box] = value(p.value, p.label, model, ctx);
    const [mostShown, mostBox] = value(p.max, `${p.label} (most)`, model, ctx);
    const now = p.value.number;
    const most = p.max.number;
    const known = Number.isInteger(now) && Number.isInteger(most) && most > 0;
    let style = p.style;
    if ((style === "pips" || style === "boxes") && (!known || most > MOST_PIPS)) {
      style = "bar";
    }
    let drawn = null;
    if (known && (style === "pips" || style === "boxes")) {
      drawn = h(
        "span",
        { className: "sheet-pips", "aria-hidden": "true" },
        ...Array.from({ length: most }, (_, i) => h("span", { key: i, className: i < now ? "pip full" : "pip" })),
      );
    } else if (known) {
      // For the GM, a traffic light: green above half, yellow to half, red at a
      // quarter or less, which the browser draws from `low` and `high`; the
      // numbers beside it say the same, and so does its title (floating
      // point is for what is shown alone here)
      const band = ctx.bands && p.bands ? (now * 4 <= most ? "a quarter or less" : now * 2 <= most ? "half or less" : "over half") : null;
      drawn = h("meter", {
        className: `sheet-meter${band === "a quarter or less" ? " band-low" : ""}${band && now <= 0 ? " empty" : ""}`,
        min: 0,
        max: most,
        ...(band ? { low: most / 4 + 0.001, high: most / 2 + 0.001, optimum: most, title: `${band} left` } : {}),
        value: Math.max(0, Math.min(now, most)),
        "aria-label": `${p.label}: ${p.value.text} of ${p.max.text}${band ? `, ${band}` : ""}`,
      });
    }
    return h(
      "div",
      { className: `sheet-track ${style}`, title: plain(p.help) },
      h("span", { className: "sheet-label" }, p.label),
      drawn,
      h("span", { className: "sheet-of" }, shown, " of ", mostShown),
      p.back ? h("span", { className: "sheet-back quiet" }, ` (${p.back})`) : null,
      box,
      mostBox,
    );
  }

  function chips(p) {
    const named = keysOf(p.chips.map((c) => c.text));
    const items = p.chips.map((c, i) => {
      const said = [plain(c.help), c.source ? `From ${c.source.name}.` : null].filter(Boolean).join(" ");
      return h(
        "li",
        {
          key: named[i],
          className: `sheet-chip${c.mark ? ` mark-${c.mark}` : ""}${c.source?.class ? ` src-${c.source.class}` : ""}`,
          title: said || undefined,
        },
        c.mark ? markSymbol(c.mark) : null,
        c.text,
      );
    });
    return h(
      "div",
      { className: "sheet-chips-part", title: plain(p.help) },
      h("span", { className: "sheet-label" }, p.label),
      p.error
        ? h("span", { className: "sheet-value failed", title: p.error }, "—")
        : items.length
        ? h("ul", { className: "sheet-chips" }, ...items)
        : h("span", { className: "quiet" }, p.empty ?? "None"),
    );
  }

  function text(p, model, ctx, mine) {
    const refresh = again;
    const seen = p.seen_by === "everyone" ? "Seen by everyone" : "Seen by some, and the GM";
    // Who sees it matters for a note being written, or for text not everyone
    // sees; text everyone reads and nobody writes needs no eye.
    const eye = p.writes || p.seen_by !== "everyone"
      ? h("span", { className: `sheet-eye ${p.seen_by}`, title: seen }, seen)
      : null;
    let body;
    if (p.writes && ctx.print) {
      // On paper a note is read, never written
      body = [p.value.text === NOTHING ? h("span", { className: "quiet" }, NOTHING) : h("div", { className: "sheet-notes-read" }, h(Markdown, { text: p.value.text }))];
    } else if (p.writes && ctx.write) {
      // What is typed and not saved, and how saving went, outlast a redraw
      // as the world changes.
      const note = mine.notes[p.path] ?? (mine.notes[p.path] = { text: null, status: "", saving: false, sent: null });
      const stored = p.value.text === NOTHING ? "" : p.value.text;
      // What was saved shows until the sheet is read again
      const shown = note.text ?? (note.sent?.from === stored ? note.sent.text : stored);
      body = [
        h("textarea", {
          className: "sheet-notes",
          value: shown,
          "aria-label": p.label,
          oninput: (event) => {
            note.text = event.target.value;
            note.status = "";
            refresh();
          },
        }),
        shown.trim() ? h("div", { className: "sheet-notes-read", "aria-label": `${p.label} as it reads` }, h(Markdown, { text: shown })) : null,
        h(
          "div",
          { className: "buttons" },
          h(
            "button",
            {
              type: "button",
              disabled: note.saving,
              onclick: async () => {
                note.saving = true;
                refresh();
                try {
                  await ctx.write(p.writes, shown, model);
                  note.sent = { from: stored, text: shown };
                  if (note.text === shown) {
                    note.text = null;
                  }
                  note.status = "Saved.";
                } catch (e) {
                  note.status = `Not saved: ${e.message}`;
                } finally {
                  note.saving = false;
                  refresh();
                }
              },
            },
            "Save",
          ),
          h("span", { className: "quiet", role: "status" }, note.saving ? "Saving…" : note.status),
        ),
      ];
    } else {
      // In a card which holds no button, such as an option's, its first
      // paragraph alone, the rest opened by what holds the card, or the
      // whole, never folded behind a button of its own
      body = [h(Prose, { text: p.value.text, className: "sheet-prose", ...("brief" in ctx ? { brief: ctx.brief } : { fold: !proseGroup }) })];
    }
    return h(
      "div",
      { className: "sheet-text", title: plain(p.help) },
      // No label and nothing to say of who sees it: no line for a heading
      p.label || eye ? h("div", { className: "sheet-text-head" }, h("span", { className: "sheet-label" }, p.label), eye) : null,
      ...body,
    );
  }

  function actionButton(label, option, unavailable, ctx) {
    const why = option?.unavailable ?? unavailable ?? null;
    const off = Boolean(why || !option || !ctx.act);
    return h(
      "button",
      {
        type: "button",
        className: "sheet-act",
        disabled: off,
        title: why ?? undefined,
        onclick: off ? undefined : () => ctx.act(option),
      },
      option?.label ?? label,
      why ? h("span", { className: "why" }, why) : null,
    );
  }

  /** Another sheet inside this one (see Sheets in docs/dsl/sheets.md): its
   * pages one after another, or one form of it. Its values are asked of the
   * sheet it is in, by their paths. */
  function embedded(p, model, ctx, mine) {
    useTheme(p.theme);
    const title = h("h4", { className: "sheet-embedded-title" }, p.label ?? p.title);
    const attributes = {
      className: "sheet sheet-embedded",
      "data-themes": (p.theme?.themes ?? []).join(" "),
      "data-sheet": p.sheet,
      "data-subject": p.subject,
    };
    if (p.form) {
      return h("section", attributes, title, formBody(p.form, { ...ctx, title: false, ask: (cell) => ctx.ask(cell, model) }));
    }
    return h(
      "section",
      attributes,
      title,
      ...p.pages.flatMap((page) => [
        p.pages.length > 1 ? h("h5", { key: `${page.name}:title`, className: "sheet-embedded-page" }, page.label) : null,
        keyed(columns(page.columns, model, ctx, mine), page.name),
      ]),
    );
  }

  /** The GM's command on the subject alone, which asks for its params,
   * the sheet's defaults filled in (see Sheets in docs/dsl/sheets.md). */
  function commandButton(b, model, ctx) {
    const off = Boolean(b.unavailable || !ctx.command);
    return h(
      "button",
      {
        type: "button",
        className: "sheet-act sheet-command",
        "aria-label": `${b.label}: ${model.title}`,
        disabled: off,
        title: off ? b.unavailable ?? "" : undefined,
        onclick: off ? undefined : () => ctx.command(b.command, model.subject, b.label, model.title),
      },
      b.label,
    );
  }

  /** The GM's ask of the subject alone, likewise (see Asks in docs/dsl/asks.md). */
  function askButton(b, model, ctx) {
    const off = Boolean(b.unavailable || !ctx.gmAsk);
    return h(
      "button",
      {
        type: "button",
        className: "sheet-act sheet-command",
        "aria-label": `${b.label}: ${model.title}`,
        disabled: off,
        title: off ? b.unavailable ?? "" : undefined,
        onclick: off ? undefined : () => ctx.gmAsk(b.ask, model.subject, b.label, model.title),
      },
      b.label,
    );
  }

  function list(p, model, ctx, mine) {
    const refresh = again;
    // What the API leaves out when it is empty.
    p = { filters: [], columns: [], ...p, entries: p.entries.map((e) => ({ filters: [], actions: [], cells: [], ...e })) };
    const search = mine.search[p.path] ?? "";
    const on = new Set(mine.filters[p.path] ?? []);
    const shown = p.entries.filter((e) =>
      (!search || e.name.toLowerCase().includes(search.toLowerCase()))
      && [...on].every((f) => e.filters.includes(f))
    );
    const searching = p.entries.length > 5;
    const tools = !ctx.print && (searching || p.filters.length)
      ? h(
        "div",
        { className: "sheet-list-tools" },
        searching
          ? h("input", {
            type: "search",
            className: "sheet-search",
            value: search,
            placeholder: "Search",
            "aria-label": `Search ${p.label}`,
            oninput: (event) => {
              mine.search[p.path] = event.target.value;
              refresh();
            },
          })
          : null,
        ...p.filters.map((f) =>
          h(
            "button",
            {
              key: f.name,
              type: "button",
              className: "sheet-filter",
              "aria-pressed": String(on.has(f.name)),
              onclick: () => {
                if (on.has(f.name)) {
                  on.delete(f.name);
                } else {
                  on.add(f.name);
                }
                mine.filters[p.path] = [...on];
                refresh();
              },
            },
            f.label,
          )
        ),
      )
      : null;
    const acts = !ctx.print && shown.some((e) => e.actions.length);
    const span = 2 + p.columns.length + (acts ? 1 : 0);
    const rows = [];
    let heading;
    for (const e of shown) {
      if (e.group !== undefined && e.group !== heading) {
        heading = e.group;
        rows.push(
          h("tr", { key: `group:${heading}`, className: "sheet-list-heading" }, h("th", { colSpan: span, scope: "rowgroup" }, heading)),
        );
      }
      const at = e.path ?? e.name;
      const chosen = mine.chosen[p.path] === e.path;
      const opens = !ctx.print && p.detail && e.entity !== undefined;
      // An entry with no sheet of its own opens as a card: what it is, and
      // what it gives (see An item opened from a sheet in PAGE.md)
      const reads = !ctx.print && !p.detail && e.entity !== undefined && ctx.gives;
      const doing = keysOf(e.actions.map((a) => a.label));
      const art = e.image && ctx.art ? h("img", { className: "sheet-entry-art", src: ctx.art(e.image), alt: "" }) : null;
      rows.push(
        h(
          "tr",
          {
            key: at,
            className: `sheet-entry${e.mark ? ` mark-${e.mark}` : ""}${e.source?.class ? ` src-${e.source.class}` : ""}${chosen ? " chosen" : ""}`,
          },
          h("td", {}, e.mark ? markSymbol(e.mark) : null),
          h(
            "td",
            {},
            art,
            opens || reads
              ? h(
                "button",
                {
                  type: "button",
                  className: "sheet-entry-name",
                  title: plain(e.description),
                  "aria-pressed": String(chosen),
                  onclick: () => {
                    mine.chosen[p.path] = chosen ? undefined : e.path;
                    refresh();
                  },
                },
                e.name,
              )
              : h("span", { className: "sheet-entry-name", title: plain(e.description) }, e.name),
            fromChip(e.source),
          ),
          ...e.cells.map((c) => h("td", {}, value(c, e.name, model, ctx)[0])),
          acts ? h("td", {}, ...e.actions.map((a, i) => keyed(actionButton(a.label, a, null, ctx), doing[i]))) : null,
        ),
      );
      if (!mine.compact.has(p.path.split("/").slice(0, 2).join("/")) && e.description && !p.columns.length) {
        rows.push(
          h(
            "tr",
            { key: `about:${at}`, className: "sheet-entry-about" },
            h("td", {}),
            h("td", { colSpan: span - 1, className: "quiet" }, h(Prose, { text: e.description, fold: !ctx.print })),
          ),
        );
      }
    }
    if (!shown.length) {
      rows.push(
        h("tr", { key: "none" }, h("td", { colSpan: span, className: "quiet" }, p.entries.length ? "Nothing matches." : "None")),
      );
    }
    const table = h(
      "table",
      { className: "sheet-list-table" },
      h(
        "thead",
        {},
        h(
          "tr",
          {},
          h("th", { scope: "col" }, ""),
          h("th", { scope: "col" }, "Name"),
          ...p.columns.map((c) => h("th", { scope: "col" }, c.label)),
          acts ? h("th", { scope: "col" }, "") : null,
        ),
      ),
      h("tbody", {}, ...rows),
    );
    const pick = p.entries.find((e) => e.path === mine.chosen[p.path]);
    return h(
      "div",
      { className: "sheet-list", "data-path": p.path },
      h("span", { className: "sheet-label" }, p.label),
      tools,
      p.error ? h("p", { className: "sheet-value failed", title: p.error }, "—") : table,
      p.detail && pick && ctx.detail ? h(Detail, { key: pick.path, detail: p.detail, entity: pick.entity, ctx, stamp: model }) : null,
      !p.detail && pick && pick.entity !== undefined && ctx.gives ? h(ItemCard, { key: pick.path, entry: pick, ctx, stamp: model }) : null,
    );
  }

  /** A list's entry opened to be read, beside the list: its name, its
   * description, and what it gives as the API answers it for the reader
   * (see What an item gives in docs/API.md), read as it is chosen and again
   * when the sheet it is in is read anew. */
  class ItemCard extends Live {
    state = { gives: null };
    reads = 0;

    componentDidMount() {
      this.read();
    }

    componentDidUpdate(before) {
      if (before.entry.entity !== this.props.entry.entity || before.stamp !== this.props.stamp) {
        this.read();
      }
    }

    async read() {
      const { entry, ctx } = this.props;
      const read = ++this.reads;
      try {
        const answer = await ctx.gives(entry.entity);
        if (read === this.reads) {
          this.setState({ gives: answer.gives ?? [] });
        }
      } catch {
        // What cannot be read is left out, as the card is still its text
        if (read === this.reads) {
          this.setState({ gives: [] });
        }
      }
    }

    describe({ entry }, { gives }) {
      return h(
        "section",
        { className: "sheet-item", "aria-label": entry.name },
        h("h4", {}, entry.name),
        entry.description ? h(Prose, { text: entry.description }) : null,
        gives?.length
          ? h(
            Fragment,
            null,
            h("h5", {}, "What it gives"),
            h(
              "ul",
              { className: "sheet-gives" },
              ...gives.map((g) =>
                h(
                  "li",
                  { key: g.name },
                  g.label,
                  " ",
                  h("span", { className: "quiet" }, g.holds ? "(gives it now)" : "(not now)"),
                )
              ),
            ),
          )
          : null,
      );
    }
  }

  /** The sheet of a list's entry, beside the list: read as it is chosen,
   * and again when the sheet it is in is read anew. */
  class Detail extends Live {
    state = { model: null, error: null };
    reads = 0;

    componentDidMount() {
      this.read();
    }

    componentDidUpdate(before) {
      if (before.entity !== this.props.entity || before.stamp !== this.props.stamp) {
        this.read();
      }
    }

    async read() {
      const { detail, entity, ctx } = this.props;
      const read = ++this.reads;
      try {
        const model = await ctx.detail(detail, entity);
        if (read === this.reads) {
          this.setState({ model, error: null });
        }
      } catch (err) {
        if (read === this.reads) {
          this.setState({ model: null, error: err.message });
        }
      }
    }

    describe({ ctx }, { model, error }) {
      return h(
        "div",
        { className: "sheet-detail" },
        error
          ? h("p", { className: "error" }, `Cannot open it: ${error}`)
          : model
          ? h(Fragment, null, ...pageParts(model, ctx, memory(model)))
          : h("p", { className: "quiet" }, "Opening…"),
      );
    }
  }

  /** What pointing at an ability's name says: the start of what it does, as
   * an entry's name says its description, and that it opens, as a value
   * says Why?. */
  function abilityHint(a, ctx) {
    if (ctx.print) {
      return undefined;
    }
    const about = plain(a.description)?.replace(/\s+/g, " ").trim();
    const start = about && about.length > 160 ? `${about.slice(0, 160).replace(/\s+\S*$/, "")}…` : about;
    return start ? `${start} Press to open it.` : "Press to read where it is from.";
  }

  function abilities(p, ctx) {
    // The same ability twice, from two sources, is two abilities with
    // rules of their own, e.g. a spell a feat gives always prepared and
    // the class's own: each says where it came from beside its name, so
    // the two are not taken for a mistake (A seventh play, 1, in
    // the play-test reviews of a fifth edition game)
    const named = new Map();
    for (const a of p.abilities) {
      named.set(a.name, (named.get(a.name) ?? 0) + 1);
    }
    const keys = keysOf(p.abilities.map((a) => `${a.name}:${a.source ?? ""}`));
    return h(
      "div",
      { className: "sheet-abilities" },
      h("span", { className: "sheet-label" }, p.label),
      p.abilities.length
        ? h(
          "ul",
          {},
          ...p.abilities.map((a, i) => {
            const uses = a.uses !== undefined ? ` ${a.uses_left ?? a.uses} of ${a.uses}` : "";
            const head = [
              a.ready && a.ready_label ? markSymbol("ready") : null,
              h("strong", {}, a.name),
              a.ready && a.ready_label ? ` (${a.ready_label.toLowerCase()})` : "",
              uses ? h("span", { className: "quiet" }, `,${uses}`) : null,
              named.get(a.name) > 1 && a.source
                ? h("span", { className: "quiet sheet-ability-from" }, `, from ${a.source}`)
                : null,
            ];
            // What it does and where it came from open from its name, as an
            // explanation does, not written beside every one
            const more = a.description || a.source;
            return h(
              "li",
              { key: keys[i], className: `sheet-ability${a.ready ? " ready" : ""}` },
              more
                ? h(
                  "details",
                  { className: "sheet-ability-more", open: ctx.print ? true : undefined },
                  // Pointed at, it says what it opens: the start of what it does
                  h("summary", { title: abilityHint(a, ctx) }, ...head),
                  a.description ? h(Prose, { text: a.description }) : null,
                  a.source ? h("p", { className: "quiet" }, `From ${a.source}`) : null,
                )
                : h(Fragment, null, ...head),
            );
          }),
        )
        : h("span", { className: "quiet" }, p.empty ?? "None"),
    );
  }

  /** A figure: the theme's picture, with each slot's callout beside it, on
   * the side it says, and its line to the anchor (see Sheets in docs/dsl/sheets.md).
   * The callouts are described with the sheet, and the figure lights the
   * anchor of the one pointed at. */
  function figure(p, model, ctx) {
    const callout = (s) => {
      const [shown, box] = value(s.holds, s.label, model, ctx);
      return h(
        "li",
        {
          key: s.name,
          className: `sheet-slot${s.filled ? " filled" : " empty"}`,
          "data-anchor": s.anchor,
          "data-slot": s.name,
          title: plain(s.description),
        },
        h("span", { className: "sheet-label" }, s.label),
        shown,
        // What fills more than this slot, "with Main paw"
        s.fills?.length > 1
          ? h("span", { className: "sheet-fills quiet" }, ` with ${s.fills.filter((l) => l !== s.label).join(", ")}`)
          : null,
        box,
      );
    };
    const side = (name) => p.slots.filter((s) => s.side === name).map(callout);
    return h(Figure, { figure: p, left: side("left"), right: side("right") });
  }

  class Figure extends Component {
    state = { lit: null };

    // The slot pointed at, or in
    lights = (event) => this.setState({ lit: event.target.closest?.("[data-slot]")?.dataset.slot ?? null });
    dims = () => this.setState({ lit: null });

    render({ figure: p, left, right }, { lit }) {
      return h(
        "div",
        { className: "sheet-figure", onmouseover: this.lights, onmouseleave: this.dims, onfocusin: this.lights, onfocusout: this.dims },
        h("ul", { className: "sheet-figure-side left" }, ...left),
        h(
          "div",
          { className: "sheet-figure-picture" },
          h("img", { className: "sheet-figure-image", src: themeUrl(p.image), alt: p.label || "A figure" }),
          ...p.slots.filter((s) => s.worn).map((s) =>
            h("img", { key: s.name, className: "sheet-figure-worn", src: themeUrl(s.worn), alt: "" })
          ),
          // Each slot's place on the figure: its anchor, drawn again over the
          // picture from the theme's own file, lit while its callout is pointed at.
          p.view_box
            ? h(
              "svg",
              { class: "sheet-figure-anchors", viewBox: p.view_box, "aria-hidden": "true" },
              ...p.slots.map((s) =>
                h("use", {
                  key: s.name,
                  href: `${themeUrl(p.image)}#${encodeURIComponent(s.anchor)}`,
                  class: `sheet-anchor ${s.filled ? "filled" : "empty"}${lit === s.name ? " lit" : ""}`,
                })
              ),
            )
            : null,
        ),
        h("ul", { className: "sheet-figure-side right" }, ...right),
      );
    }
  }

  /** The key at the foot of a page: the marks and colours it uses, so colour
   * is never alone. */
  function key(k, ctx) {
    const marks = k?.marks ?? [];
    const sources = k?.sources ?? [];
    if (!ctx.why && marks.length === 0 && sources.length === 0) {
      return null;
    }
    return h(
      "footer",
      { className: "sheet-key" },
      h("span", { className: "sheet-label" }, "Key"),
      // A sheet with no way to ask, as a library character's, does not
      // offer to.
      ctx.why
        ? h("span", { className: "sheet-key-item" }, h("span", { className: "sheet-asks-sample" }, "12"), "Ask how it was worked out")
        : null,
      ...marks.map((m) => h("span", { key: `mark:${m.name}`, className: "sheet-key-item" }, markSymbol(m.name), m.label)),
      ...sources.map((s) =>
        h("span", { key: `source:${s.name}`, className: "sheet-key-item" }, h("span", { className: `sheet-swatch src-${s.name}` }), s.label)
      ),
    );
  }

  /** What a sheet on paper is drawn with (see Printing a sheet in docs/page/sheets-and-themes.md):
   * what the page around it reads, and nothing it can do. Each page is read
   * as the viewer may see it, so a print shows no more than the screen. */
  function printContext(ctx) {
    return {
      page: ctx.page,
      art: ctx.art,
      print: true,
      // Prose is whole, never folded behind a button
      brief: false,
    };
  }

  /** A sheet's key once, whatever its pages each say. */
  function mergedKey(models) {
    const marks = new Map();
    const sources = new Map();
    for (const m of models) {
      for (const k of m.key?.marks ?? []) {
        marks.set(k.name, k);
      }
      for (const k of m.key?.sources ?? []) {
        sources.set(k.name, k);
      }
    }
    return { marks: [...marks.values()], sources: [...sources.values()] };
  }

  /** A sheet to print: its title, then each page after the other, each on a
   * sheet of paper of its own, and its key once at the end. */
  function PrintView({ model, pages, ctx }) {
    useTheme(model.theme);
    const mine = { page: model.page, compact: new Set(), search: {}, filters: {}, chosen: {}, notes: {} };
    const labelled = (page) => model.pages.find((p) => p.name === page.page)?.label ?? page.page;
    return h(
      "div",
      { className: "sheet sheet-print", "data-themes": (model.theme?.themes ?? []).join(" "), "data-sheet": model.sheet, "data-subject": model.subject },
      h("div", { className: "sheet-head" }, h("h1", { className: "sheet-title" }, model.title)),
      ...pages.map((page) =>
        h(
          "section",
          { key: page.page, className: "sheet-print-page", "data-page": page.page, "aria-label": labelled(page) },
          pages.length > 1 ? h("h2", { className: "sheet-print-page-title" }, labelled(page)) : null,
          ...pageParts({ ...page, key: null }, ctx, mine),
        )
      ),
      key(mergedKey(pages), ctx),
    );
  }

  /** Whether the theme's stylesheets and the sheet's pictures are in, which
   * the printed page waits for. */
  function loaded(root) {
    const sheets = [...document.querySelectorAll("link[data-theme]")].map((l) =>
      l.sheet ? null : new Promise((done) => {
        l.addEventListener("load", done, { once: true });
        l.addEventListener("error", done, { once: true });
      })
    );
    const pictures = [...root.querySelectorAll("img")].map((i) => i.decode().catch(() => {}));
    return Promise.all([...sheets, ...pictures]);
  }

  /** Prints a sheet: every page of it read, drawn one after another in a
   * place of its own, which only paper shows, and the browser's print
   * dialog opened, whose Save as PDF makes the file. `ctx.page(name, model)`
   * reads a page. */
  async function print(model, ctx) {
    const others = model.pages.filter((p) => p.name !== model.page);
    const pages = new Map();
    for (const p of others) {
      pages.set(p.name, await ctx.page(p.name, model));
    }
    // The page on screen last, so what reads pages for a panel which keeps
    // the last stays on that page
    pages.set(model.page, await ctx.page(model.page, model));
    const read = model.pages.map((p) => pages.get(p.name));
    document.getElementById("print-sheet")?.remove();
    const root = document.createElement("div");
    root.id = "print-sheet";
    document.body.append(root);
    render(h(PrintView, { model, pages: read, ctx: printContext(ctx) }), root);
    window.addEventListener("afterprint", () => {
      render(null, root);
      root.remove();
    }, { once: true });
    await loaded(root);
    window.print();
  }

  /** The page of a sheet last shown, to show again when it is read anew. */
  function remembered(sheet, subject) {
    return kept.get(`${sheet}:${subject}`)?.page;
  }

  return { draw, form, print, themeUrl, remembered };
})();
