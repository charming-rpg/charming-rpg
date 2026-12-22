// The sheet beside the maker's steps: its budgets, what a choice changes on it,
// and why a value is what it is.
import { api } from "./app.js";
import { blockers, loadForm, preview } from "./creationpreview.js";
import { go } from "./creationsend.js";
import { act, current, needsNote, path, renderSide, ui } from "./creationstate.js";
import { artUrl, left, longHelp, portraitOf } from "./creationsteps.js";
import { Explained, MAKER_LOOK, whyAmount } from "./explain.js";
import { Prose } from "./prose.js";
import { Sheet } from "./sheet.js";
import { h, keysOf } from "./vdom.js";
import { possessive } from "./words.js";

// Explain: why a value on the sheet is what it is (see Explain in docs/engine/explain.md), worked
// out by the module if there is one, and otherwise by the server.

async function explained(attribute) {
  return (await preview.explain(attribute)) ?? (await api(path(`/explain/${encodeURIComponent(attribute)}`)));
}

let whysAsked = 0;

/** Opens the explanation of the last of `stack`, the values asked about
 * in turn, the first of which is on the sheet. */
async function openWhy(stack) {
  const attribute = stack[stack.length - 1];
  ui.why = { stack, said: null, error: null, asked: ++whysAsked };
  renderSide();
  const asked = ui.why;
  try {
    asked.said = await explained(attribute);
  } catch (err) {
    asked.error = err.message;
  }
  if (ui.why === asked) {
    renderSide();
  }
}

/** The button beside a value, which opens why it is what it is: with the
 * class and title the sheet gives its values, `extra`. */
function whyValueView(r, extra = {}) {
  const open = ui.why?.stack[0] === r.attribute;
  return h(
    "button",
    {
      type: "button",
      className: extra.className ? `wz-explain ${extra.className}` : "wz-explain",
      title: extra.title ?? "Why?",
      "aria-label": `Why is ${r.label} ${r.value}?`,
      "aria-expanded": String(open),
      onclick: () => {
        if (open) {
          ui.why = null;
          renderSide();
        } else {
          openWhy([r.attribute]);
        }
      },
    },
    r.value,
  );
}

/** The explanation open, as the sheet's own is (`Explained` in explain.js),
 * each read of the character's own which explains opening its own beneath
 * it. */
function whyPane() {
  const w = ui.why;
  if (!w) {
    return null;
  }
  const e = w.said;
  const lines = [];
  if (w.error) {
    lines.push(h("p", { className: "wz-error" }, `Cannot say why: ${w.error}`));
  } else if (!e) {
    lines.push(h("p", { className: "wz-quiet" }, "Working it out…"));
  } else {
    lines.push(h("p", {}, h("strong", {}, `${e.label} ${whyAmount(e.value, true)}`)));
    lines.push(
      h(Explained, {
        // What is opened in it is its own, so a value asked in turn starts afresh
        key: w.asked,
        e,
        look: MAKER_LOOK,
        plain: true,
        opens: (r) => r.entity === e.entity,
        ask: (r) => explained(r.attribute),
      }),
    );
  }
  return h(
    "div",
    { className: "wz-explain-pane", role: "region", "aria-label": e ? `Why ${e.label} is ${e.value}` : "Why" },
    ...lines,
    act("Close", () => {
      ui.why = null;
      renderSide();
    }),
  );
}

// Budgets and the sheet.

// `value` is the text, compared with the preview and with before, and
// `shown` what stands for it on the page, such as a button saying why.
function valueLine(blocking, row, value, next, extra, flag, shown = value) {
  const moved = next !== undefined && next !== value;
  const stops = blocking.has(row.label);
  const changed = !moved && ui.before[row.label] !== undefined && ui.before[row.label] !== value;
  return h(
    "div",
    { className: `wz-line${row.help ? " has-help" : ""}`, key: row.label },
    h(
      "dt",
      { className: `${moved ? "wz-moved" : ""} ${stops ? "wz-stops" : ""}`, tabIndex: row.help ? 0 : null },
      row.label,
      stops ? h("span", { className: "wz-hidden" }, ": in the way") : null,
      row.short ? h(Prose, { text: row.short, className: "wz-short" }) : null,
      longHelp(`side-${row.label}`, row.help),
    ),
    h(
      "dd",
      { className: `${moved ? "wz-moved" : ""} ${stops ? "wz-stops" : ""} ${flag ?? ""} ${changed ? "wz-flash" : ""}` },
      // What it is, struck out, then what it would be: "76 gp → 78 gp"
      moved ? h("span", { className: "wz-was" }, value) : null,
      moved ? h("span", { className: "wz-to", "aria-hidden": "true" }, " → ") : null,
      moved ? next : shown,
      extra ? h("span", { className: "wz-of" }, ` of ${extra}`) : null,
      needsNote(blocking.get(row.label)),
    ),
  );
}

/** What is left of each budget, with what a choice pointed at would
 * leave. Beside the steps, or in the bar with a sheet of the game's own. */
export function budgetsPane(blocking = blockers()) {
  const d = ui.draft;
  const p = ui.preview;
  // One which must be spent, and is, says nothing more once its step is
  // past, as a background's increases (A sixth play, 14, in
  // the play-test reviews of a fifth edition game)
  const here = current()?.spends ?? [];
  // Nor does one with nothing in it, before the choices which give it
  // something are made: "Gold 0 gp of 0 gp" says nothing
  const budgets = d.budgets.filter((b) =>
    !(b.unspent === "must_spend" && Number(b.left) === 0 && !here.includes(b.id) && (p?.budgets.get(b.id) ?? left(b)) === left(b))
    && !(Number(b.total) === 0 && Number(b.left) === 0 && !p?.budgets.has(b.id))
  );
  return budgets.length
    ? h(
        "section",
        { className: "wz-pane wz-budgets", id: "wz-budgets", "aria-label": "Budgets" },
        h("h3", {}, "Budgets"),
        h(
          "dl",
          { className: "wz-values" },
          ...budgets.map((b) => valueLine(blocking, b, left(b), p?.budgets.get(b.id), b.total_shown ?? b.total, Number(b.left) < 0 ? "wz-below" : "")),
        ),
      )
    : null;
}

export function side() {
  const d = ui.draft;
  const p = ui.preview;
  const blocking = blockers();
  const line = (...args) => valueLine(blocking, ...args);
  // With a sheet of the game's own, the budgets are in the bar.
  const budgets = ui.form ? null : budgetsPane(blocking);
  // The sheet has no help until it is pointed at, to fit beside a step.
  // Each value can be asked why it is what it is.
  const rows = () =>
    h(
      "dl",
      { className: "wz-values wz-small" },
      ...d.sheet.map((r) => {
        const help = [r.short, r.help].filter(Boolean).join("\n\n");
        const shown = r.attribute ? whyValueView(r) : r.value;
        return line({ label: r.label, help }, r.value, p?.rows.get(r.label), undefined, undefined, shown);
      }),
    );
  // A sheet of the game system's own, where the process names one.
  const note = () =>
    ui.previewNote && (p || ui.formPreview) ? h("p", { className: "wz-preview-note" }, `${ui.previewNote}:`) : null;
  // With a sheet of the game's own, the note is in the strip above it.
  const drawn = () => [ui.form ? null : note(), ui.form ? formSheet() : rows()];
  const sheet = h(
    "section",
    { className: `wz-pane wz-sheet${ui.form ? " wz-form" : ""}` },
    h("details", { className: "wz-narrow", id: "wz-sheet-narrow" }, h("summary", {}, "Sheet"), ...drawn()),
    h("div", { className: "wz-wide" }, h("h3", {}, "Sheet"), ...drawn()),
    whyPane(),
  );
  const seen = Object.fromEntries([
    ...d.sheet.map((r) => [r.label, r.value]),
    ...d.budgets.map((b) => [b.label, left(b)]),
  ]);
  if (!p) {
    queueMicrotask(() => {
      ui.before = seen;
    });
  }
  return h("aside", { className: "wz-side", id: "wz-side" }, budgets, sheet);
}

/** What a screen reader is told when a budget changes, which is not said
 * while a choice is only pointed at. */
export function announced() {
  if (!ui.preview) {
    const changed = ui.draft.budgets.filter((b) => b.label in ui.before && ui.before[b.label] !== left(b));
    if (changed.length) {
      ui.said = changed.map((b) => `${b.label}: ${left(b)}`).join(". ");
    }
  }
  return h("div", { id: "wz-said", className: "wz-hidden", "aria-live": "polite" }, ui.said);
}

/** Each value a sheet's preview changes, with the label it is under:
 * a cell is a value with `was`, from finishing or a preview. With `heads`,
 * a card whose stat changes is said by the stat alone, e.g. Constitution,
 * and not its save and skills, which follow from it. */
export function changedCells(model, heads = false, before = null) {
  const out = [];
  // What a value was labelled before, by its path: a row named for what is
  // in it, such as the weapon in a hand, is a different thing once that is
  // changed, and its old figures are not the new one's
  const wasLabels = new Map();
  const labels = (node, label) => {
    if (Array.isArray(node)) {
      node.forEach((n) => labels(n, label));
    } else if (node && typeof node === "object" && node.kind !== "text") {
      const here = typeof node.label === "string" && node.label ? node.label : label;
      if (typeof node.text === "string" && typeof node.path === "string") {
        wasLabels.set(node.path, here);
      }
      Object.values(node).forEach((v) => labels(v, here));
    }
  };
  if (before) {
    labels(before.columns, "");
  }
  const changed = (node) =>
    node && typeof node === "object" && typeof node.text === "string" &&
    node.was !== undefined && node.was != null && node.was !== node.text;
  // A label two parts of the sheet carry, as Strength is both the ability
  // and its saving throw, is said with the box it is in, e.g. "Saving
  // throws: Strength", so the strip does not name one as the other.
  const counts = new Map();
  const count = (node) => {
    if (Array.isArray(node)) {
      node.forEach(count);
    } else if (node && typeof node === "object" && node.kind !== "text") {
      if ((node.kind === "row" || node.kind === "stat") && typeof node.label === "string" && node.label) {
        counts.set(node.label, (counts.get(node.label) ?? 0) + 1);
      }
      Object.values(node).forEach(count);
    }
  };
  count(model?.columns);
  const named = (label, box) => (box && box !== label && counts.get(label) > 1 ? `${box}: ${label}` : label);
  const add = (node, label, box = "", own = label) => {
    // A value the sheet shows twice is said once.
    const before = wasLabels.get(node.path);
    const swapped = before && before !== own && !node.label;
    const [was, now] = swapped ? [`${before}: ${node.was}`, `${own}: ${node.text}`] : [node.was, node.text];
    const said = swapped && box ? box : label;
    if (!out.some((c) => c.label === said && c.was === was && c.now === now)) {
      out.push({ label: said, was, now });
    }
  };
  const walk = (node, label, box = "") => {
    if (Array.isArray(node)) {
      node.forEach((n) => walk(n, label, box));
    } else if (node && typeof node === "object" && node.kind !== "text") {
      // Words, such as what a race gives, are not listed: the option
      // pointed at says them already.
      const here = typeof node.label === "string" && node.label ? node.label : label;
      if (changed(node)) {
        add(node, named(here, box), box, here);
        return;
      }
      const stats = heads && node.kind === "card"
        ? node.parts.filter((p) => p.kind === "stat" && (changed(p.value) || changed(p.small)))
        : [];
      if (stats.length) {
        for (const p of stats) {
          [p.value, p.small].filter(changed).forEach((c) => add(c, p.label || here));
        }
        return;
      }
      const inside = node.layout !== undefined && Array.isArray(node.parts) ? here : box;
      Object.values(node).forEach((v) => walk(v, here, inside));
    }
  };
  walk(model?.columns, "");
  return out;
}

/** What a preview shows or takes away which no `was` marks, by path: a
 * value shown only now, or no longer, such as Darkvision once a race
 * has it, and chips which come or go, such as a resistance. */
export function appearing(before, after) {
  const parts = (model) => {
    const out = new Map();
    const walk = (node, label) => {
      if (Array.isArray(node)) {
        node.forEach((n) => walk(n, label));
      } else if (node && typeof node === "object") {
        const here = typeof node.label === "string" && node.label ? node.label : label;
        if (node.kind === "text") {
          // Words, such as what a race gives, which its option says already
        } else if (node.kind === "chips" || node.kind === "abilities") {
          // Abilities come and go as chips kind: a cantrip learnt is "+Light"
          const items = node.kind === "chips" ? node.chips.map((c) => c.text) : node.abilities.map((a) => a.name);
          const text = items.length ? items.join(", ") : node.empty ?? "None";
          out.set(node.path, { label: here, text, chips: items });
        } else if (typeof node.text === "string" && typeof node.path === "string") {
          out.set(node.path, { label: here, text: node.text });
        } else {
          Object.values(node).forEach((v) => walk(v, here));
        }
      }
    };
    walk(model?.columns, "");
    return out;
  };
  const was = parts(before);
  const now = parts(after);
  const out = [];
  for (const [path, n] of now) {
    const w = was.get(path);
    if (!w && n.text !== "—") {
      out.push({ label: n.label, was: "—", now: n.text });
    } else if (w && n.chips && w.text !== n.text) {
      // Only the chips which go and those which come: taking one skill
      // away strikes out that one, not the whole list
      const had = w.chips ?? [];
      out.push({
        label: n.label,
        gone: had.filter((t) => !n.chips.includes(t)),
        came: n.chips.filter((t) => !had.includes(t)),
      });
    }
  }
  for (const [path, w] of was) {
    if (!now.has(path) && w.text !== "—") {
      out.push({ label: w.label, was: w.text, now: "—" });
    }
  }
  return out;
}

/** Words joined as a list is said: "A", "A and B", "A, B and C". */
export const listWords = (words) => words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}` : words.join("");

/** What the choice pointed at changes, between the step and the sheet, so
 * a preview is in sight however far down the sheet its values are. */
export function changesStrip() {
  // On Review, nothing is pointed at: what finishing changes is listed,
  // as the sheet marks it.
  const review = ui.step === "review" && !ui.formPreview;
  const shown = review
    ? changedCells(ui.form, true)
    : ui.formPreview
    ? [...changedCells(ui.formPreview, false, ui.form), ...appearing(ui.form, ui.formPreview)]
    : [];
  const keys = keysOf(shown.map((c) => c.label));
  const said = review ? "Finishing changes:" : ui.previewNote ? `${ui.previewNote}:` : "This changes:";
  // It keeps one height while choices are pointed at, so the sheet under
  // it never moves: what it says is drawn over the sheet's top when it
  // is long. On Review nothing is pointed at, so it takes the room it
  // needs, and hides none of the sheet.
  return h(
    "section",
    {
      className: `wz-changes${review ? " wz-changes-review" : ""}`,
      id: "wz-changes",
      "aria-label": "What this changes",
    },
    h(
      "div",
      {
        // It stands out while it has something to say (A human QA pass, 16)
        className: `wz-pane wz-changes-box${(ui.formPreview || review) && shown.length ? " has-changes" : ""}`,
      },
      (ui.formPreview || review) && shown.length
      ? [
          h("span", { className: "wz-changes-said" }, said),
          h(
            "ul",
            {},
            ...shown.map((c, i) => h(
              "li",
              { key: keys[i] },
              h("span", { className: "wz-changes-label" }, c.label),
              ...(c.gone || c.came
                ? [
                    ...c.gone.flatMap((g) => [" ", h("span", { className: "wz-was" }, h("span", { className: "wz-hidden" }, "loses "), g)]),
                    ...c.came.flatMap((n) => [" ", h("strong", {}, `+${n}`)]),
                  ]
                : [" ", h("span", { className: "wz-was" }, c.was), " ", h("strong", {}, c.now)]),
            )),
          ),
        ]
      : h(
          "span",
          { className: "wz-quiet" },
          review
            ? "Finishing changes nothing on the sheet."
            : ui.formPreview && ui.formElsewhere?.length
            ? `Nothing on this page changes. It changes the ${listWords(ui.formElsewhere)} ${ui.formElsewhere.length > 1 ? "pages" : "page"}.`
            : ui.formPreview
            ? "Nothing on the sheet changes."
            : "Point at a choice to see what it changes.",
        ),
    ),
  );
}

/** The game system's sheet, as play shows it, with what only a draft
 * shows: what the step on screen fills, what is still to choose, and what
 * a choice pointed at would change. */
function formSheet() {
  const labelOf = (id) => ui.draft.steps.find((s) => s.id === id)?.label ?? id;
  const needing = new Set(ui.draft.problems.map((p) => p.step));
  return Sheet.draw(ui.formPreview ?? ui.form, {
    page: async (name) => {
      ui.formPage = name;
      await loadForm();
      return ui.form;
    },
    // A value is explained by its attribute, or by its path, which the
    // explanation pane asks of the module, or the server.
    ask: () => null,
    why: {
      button: (shown, entity, ask, extra) => whyValueView({ attribute: shown.attribute, label: shown.label, value: shown.value }, extra),
      box: () => null,
    },
    art: artUrl,
    // The portrait chosen, beside the title, as play shows it
    head: () => {
      const step = ui.draft.steps.find((x) => x.kind === "picture");
      const asset = ui.draft.editing ? null : portraitOf(step?.picture, step);
      return asset
        ? h("div", { className: "sheet-portrait-box" }, h("img", { className: "sheet-portrait", src: asset.url, alt: `${possessive(ui.draft.character ?? "The character")} portrait`, decoding: "async" }))
        : null;
    },
    act: null,
    write: null,
    detail: null,
    step: ui.step,
    stepLabel: labelOf,
    needs: (id) => needing.has(id),
    goStep: (id) => go(id),
  });
}
