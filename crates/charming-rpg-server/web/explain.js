// Explain: attribute provenance, and the abilities a sheet lists (see Explain in docs/engine/explain.md).
import { plainProse } from "./prose.js";
import { Component, Dom, Fragment, h, hbutton, render as paint } from "./vdom.js";
import { request } from "./world.js";
import { possessive } from "./words.js";

/* Explain: attribute provenance (see Explain in docs/engine/explain.md). Which explanations are
 * open, by entity and attribute, each a stack of what was asked, so one
 * stays open, and is asked again, when the sheet is drawn again. */
const whyOpen = new Map();



/** A value on a sheet, as a button which asks why it is what it is. Its
 * explanation opens in the box after its line, and closes again. `extra`
 * gives a class to add and the title to say, as a sheet's own values do. */
export function whyButton(row, entity, ask, extra = {}) {
  const id = `${entity}:${row.attribute}`;
  return h(
    "button",
    {
      type: "button",
      className: extra.className ? `why ${extra.className}` : "why",
      title: extra.title ?? "Why?",
      "aria-label": `Why is ${row.label} ${row.value}?`,
      "aria-expanded": String(whyOpen.has(id)),
      "data-why": id,
      onclick: (event) => {
        const node = event.currentTarget;
        const box = boxOf(node, id);
        if (!box) {
          return;
        }
        if (whyOpen.has(id)) {
          whyOpen.delete(id);
          paint(null, box);
          node.setAttribute("aria-expanded", "false");
        } else {
          // One at a time: a popover over the page would cover another
          for (const other of [...whyOpen.keys()]) {
            whyOpen.delete(other);
            for (const b of document.querySelectorAll(".why-box")) {
              if (b.dataset.why === other) {
                paint(null, b);
              }
            }
            for (const n of document.querySelectorAll("button.why[aria-expanded='true']")) {
              n.setAttribute("aria-expanded", "false");
            }
          }
          whyOpen.set(id, [ask]);
          node.setAttribute("aria-expanded", "true");
          fillWhy(box, id);
        }
      },
    },
    row.value,
  );
}

/** The box which is for a button: the nearest one of its value, as the same
 * value may be on a page twice, a sheet's and the GM's list of stored ones. */
function boxOf(node, id) {
  for (let up = node.parentElement; up; up = up.parentElement) {
    for (const b of up.querySelectorAll(".why-box")) {
      if (b.dataset.why === id) {
        return b;
      }
    }
  }
  return null;
}

/* Escape closes every explanation which is open, unless it is leaving a field
 * or a dialog (a player's sheet, whose explanation is kept for when it is
 * opened again), or something else (aiming, a ruler) has already used it. */
document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || event.defaultPrevented || whyOpen.size === 0) {
    return;
  }
  if (event.target instanceof Element && event.target.closest("input, textarea, select")) {
    return;
  }
  if (document.querySelector("dialog[open]")) {
    return;
  }
  // Focus goes back to what asked, if it is still there and focus is not
  // on something else
  const asker = document.querySelector("button.why[aria-expanded='true']");
  const inside = event.target instanceof Element && event.target.closest(".why-box");
  whyOpen.clear();
  for (const box of document.querySelectorAll(".why-box")) {
    paint(null, box);
  }
  for (const node of document.querySelectorAll("button.why[aria-expanded='true']")) {
    node.setAttribute("aria-expanded", "false");
  }
  if (inside || document.activeElement === document.body) {
    asker?.focus();
  }
});

/* An explanation is a popover over the page, never in its flow: it is placed
 * by what asked, under it, or over it where there is no room below, and
 * placed again as the page scrolls or is resized, or as the explanation
 * grows. Nothing around it moves. */
const MARGIN = 8;
/** The least width worth placing an explanation beside its value in. */
const BESIDE = 280;

function askerOf(box) {
  const id = box.dataset.why;
  for (let up = box.parentElement; up; up = up.parentElement) {
    for (const b of up.querySelectorAll("button.why[data-why]")) {
      if (b.dataset.why === id) {
        return b;
      }
    }
  }
  return null;
}

function placeWhy(box) {
  const asker = askerOf(box);
  if (!asker || box.childNodes.length === 0) {
    return;
  }
  const at = asker.getBoundingClientRect();
  // The room it has: the window, and the dialog its asker is in, if any, so
  // it is not drawn past the dialog's edge
  const room = { left: MARGIN, top: MARGIN, right: window.innerWidth - MARGIN, bottom: window.innerHeight - MARGIN };
  const dialog = asker.closest("dialog");
  if (dialog) {
    const d = dialog.getBoundingClientRect();
    room.left = Math.max(room.left, d.left + 4);
    room.top = Math.max(room.top, d.top + 4);
    room.right = Math.min(room.right, d.right - 4);
    room.bottom = Math.min(room.bottom, d.bottom - 4);
  }
  box.style.maxWidth = `${Math.max(0, Math.floor(room.right - room.left))}px`;
  box.style.maxHeight = `${Math.max(0, Math.floor(room.bottom - room.top))}px`;
  const width = box.offsetWidth;
  const height = box.offsetHeight;
  // Under what asked, or over it where there is no room below; in a dialog,
  // where over it would cover the values above, beside it, past every value
  // there which can be asked, so none is covered; and with room nowhere, as
  // near as it can be kept
  let top = at.bottom + 4;
  let left = Math.max(room.left, Math.min(at.left, room.right - width));
  if (top + height > room.bottom) {
    const above = at.top - 4 - height;
    const beside = Math.max(
      at.right,
      ...[...(dialog?.querySelectorAll("button.why") ?? [])].map((b) => b.getBoundingClientRect().right),
    ) + 12;
    let placed = false;
    if (dialog && room.right - beside >= BESIDE) {
      box.style.maxWidth = `${Math.floor(room.right - beside)}px`;
      const wide = box.offsetHeight;
      if (wide <= room.bottom - room.top) {
        top = Math.max(room.top, Math.min(at.top, room.bottom - wide));
        left = beside;
        placed = true;
      }
    }
    if (!placed) {
      box.style.maxWidth = `${Math.max(0, Math.floor(room.right - room.left))}px`;
      top = above >= room.top ? above : Math.max(room.top, Math.min(top, room.bottom - height));
    }
  }
  box.style.top = `${Math.round(top)}px`;
  box.style.left = `${Math.round(left)}px`;
}

function placeAllWhys() {
  for (const box of document.querySelectorAll(".why-box")) {
    placeWhy(box);
  }
}

window.addEventListener("resize", placeAllWhys);
document.addEventListener("scroll", placeAllWhys, true);
/* Placed again every frame while any explanation is open, as what moves
 * the asker is not always a scroll the page hears (a scrolled pane, a
 * panel drawn again, the page settling after its first draw). */
let keeping = false;
function keepPlaced() {
  if (keeping) {
    return;
  }
  keeping = true;
  // Only while one is shown: an explanation kept open by a sheet since
  // closed is in no box, or in one hidden with its dialog, and its box drawn
  // again (fillWhy) or shown again (its size, below) starts this again
  const frame = () => {
    placeAllWhys();
    if (whyOpen.size > 0 && shownWhy()) {
      requestAnimationFrame(frame);
    } else {
      keeping = false;
    }
  };
  requestAnimationFrame(frame);
}

/** Whether an open explanation's box is on the screen. */
function shownWhy() {
  return [...document.querySelectorAll(".why-box:not(:empty)")].some((box) => box.getClientRects().length > 0);
}

const sizes = new ResizeObserver((entries) => {
  for (const entry of entries) {
    placeWhy(entry.target);
  }
  if (whyOpen.size > 0 && shownWhy()) {
    keepPlaced();
  }
});

/** Closes every explanation which is open, as a sheet's reader goes to
 * another of its pages: what was asked of one page is not carried to the
 * next, where the same value may be drawn. */
export function closeWhys() {
  whyOpen.clear();
}

/** Where a value's explanation goes, below it, filled if it is open. */
export function whyBox(entity, attribute) {
  const id = `${entity}:${attribute}`;
  const box = document.createElement("div");
  box.className = "why-box";
  box.dataset.why = id;
  sizes.observe(box);
  if (whyOpen.has(id)) {
    fillWhy(box, id);
  }
  return box;
}

/** Where a value's explanation goes, as a description: one box for as long
 * as the value is drawn, which keeps what is open in it as the page is
 * drawn again, and asks again when `stamp`, what the value was read from,
 * is a new one, an explanation which is open. */
export function whyBoxView(entity, attribute, stamp) {
  return h(WhyBox, { entity, attribute, stamp });
}

class WhyBox extends Component {
  box = null;
  id = null;

  render({ entity, attribute }) {
    const id = `${entity}:${attribute}`;
    if (id !== this.id) {
      this.id = id;
      this.box = whyBox(entity, attribute);
    }
    return h(Dom, { node: this.box });
  }

  componentDidUpdate(before) {
    if (before.stamp !== this.props.stamp && whyOpen.has(this.id)) {
      fillWhy(this.box, this.id, true);
    }
  }
}

/** Asks for the latest explanation in a box's stack, and shows it, saying it
 * is working unless `quietly`, which leaves what is there until the new one
 * comes. */
async function fillWhy(box, id, quietly = false) {
  const stack = whyOpen.get(id);
  if (!stack) {
    return;
  }
  keepPlaced();
  if (!quietly) {
    paint(h("p", { className: "quiet" }, "Working it out…"), box);
  }
  try {
    const e = await stack[stack.length - 1]();
    // Gone while it was asked
    if (whyOpen.get(id) === stack) {
      paint(
        h(SheetWhy, {
          e,
          // One explanation for each value asked in turn, so what is opened
          // in it is not carried to the next
          key: stack.length,
          back: stack.length > 1 ? () => {
            stack.pop();
            fillWhy(box, id);
          } : null,
        }),
        box,
      );
    }
  } catch (err) {
    paint(h("p", { className: "error" }, `Cannot say why: ${err.message}`), box);
  }
}

/** An amount first on its line: a sum's first term as it is, every other
 * signed, "+2", "−1". */
export function whyAmount(v, first) {
  const text = String(v ?? "");
  if (first || !/^-?\d/.test(text)) {
    return text.replace(/^-(?=\d)/, "−");
  }
  return text.startsWith("-") ? `−${text.slice(1)}` : `+${text}`;
}

/** Whether a value says nothing is there: an empty slot or list. */
export function whyEmpty(v) {
  return v == null || v === undefined || v === "nothing" || v === "none" || v === "—";
}

/** How a value which is not worked out came to be, in a line. A change with
 * no entry is not on a Timeline, but a character's choice in the making. */
function startText(start) {
  switch (start.kind) {
    case "stored": {
      const value = whyAmount(start.value, true);
      return start.latest?.entry === 0
        ? `${value}, ${start.latest.cause}`
        : start.latest
        ? `${value}: changed from ${start.latest.from ?? "nothing"} to ${start.latest.to}, by ${start.latest.cause}`
        : `${value}, as it started`;
    }
    case "form":
      return `${whyAmount(start.value, true)}, as ${start.label}`;
    default:
      return whyAmount(start.value, true);
  }
}

/** Each status's part in a value, a bonus or a final, a line each, with
 * what gives it, where an item's grant does (see What a definition gives
 * in DSL.md). */
function partLines(e) {
  return (e.parts ?? []).map((p, i) => {
    const by = p.final ? `then ${p.by} by ${p.label}` : `${whyAmount(p.by, false)} ${p.label}`;
    const stacking = p.stacking ? ` (${p.stacking})` : "";
    const why = p.why ? `: ${p.why}` : "";
    const given = p.given_by ? `, given by ${p.given_by}${p.given_as ? `: ${p.given_as}` : ""}` : "";
    return h("p", { key: i, className: p.counted === false ? "not-counted" : "" }, `${by}${stacking}${given}${p.counted === false ? `, not counted${why}` : why}`);
  });
}

/** The class names of an explanation drawn on the sheet, and of one drawn in
 * the character maker, which says it in its own words (see `Explained`). */
export const SHEET_LOOK = {
  terms: "why-terms",
  reads: "why-reads",
  nil: "why-nil",
  by: "why-term-by",
  quiet: "quiet",
  error: "error",
  sub: "why-sub",
  read: "why-read",
  formula: "why-formula",
};
export const MAKER_LOOK = {
  terms: "wz-terms",
  reads: "wz-terms wz-reads",
  nil: "wz-nil",
  by: "wz-term-by",
  quiet: "wz-quiet",
  error: "wz-error",
  sub: "wz-why-sub",
  read: "wz-explain",
  formula: "wz-formula",
};

/**
 * What a value is made of, as lines (see Explain in docs/engine/explain.md): what it adds
 * up from, the largest or smallest it took, or what it read, each amount
 * first; how it started if it is not worked out; each status's part in it;
 * and the formula, tucked away, where the explanation has one. What the
 * explanation does not have it does not say, so a value the character maker
 * explains shows no formula or part lines it has none of. What adds nothing
 * now, or reads only what is empty, is greyed. A read which explains opens
 * its own beneath its line, as a tree, to five levels, as `ask(read)` gives
 * its explanation where `opens(read)` says it may; `plain` leaves out
 * the name of whose a read is where it is the value's own. What is opened
 * is the component's own, so drawing it again keeps it. `after` is drawn
 * between how it started and its parts.
 */
export class Explained extends Component {
  state = { more: {} };

  /** Opens or closes a read's own explanation inside this one. */
  async toggle(r) {
    const key = `${r.entity}:${r.attribute}`;
    if (this.state.more[key]) {
      this.setState(({ more: { [key]: _gone, ...rest } }) => ({ more: rest }));
      return;
    }
    const open = { said: null, error: null };
    this.setState(({ more }) => ({ more: { ...more, [key]: open } }));
    try {
      open.said = await this.props.ask(r);
    } catch (err) {
      open.error = err.message;
    }
    this.forceUpdate();
  }

  /** A read's name, and its value unless `bare`; one which explains opens
   * its own beneath the line. `said` says it as what it is, then whose,
   * "Gold from Bryn Ashford", where a value read only that one thing:
   * "66, from: 66 Bryn Ashford's Gold" went round in a circle. */
  readOf(r, bare, said = false) {
    const { e, look, opens = () => true, plain, depth = 0 } = this.props;
    if (r.hidden) {
      return [h("span", { className: look.quiet }, "something you cannot see")];
    }
    const value = whyEmpty(r.value) ? "nothing" : whyAmount(r.value, true);
    const whose = plain && r.entity === e.entity ? "" : `${possessive(r.name)} `;
    const text = said
      ? `${r.label}${bare ? "" : ` ${value}`} from ${r.name}`
      : `${whose}${r.label}${bare ? "" : ` ${value}`}`;
    if (!r.explains || depth >= 5 || !opens(r)) {
      return [h("span", {}, text)];
    }
    const open = this.state.more[`${r.entity}:${r.attribute}`];
    return [
      h("button", { type: "button", className: look.read, "aria-expanded": String(Boolean(open)), onclick: () => this.toggle(r) }, text),
      open ? h("div", { className: look.sub }, this.opened(open)) : null,
    ];
  }

  /** What a read opened shows. */
  opened(open) {
    const { look, ask, opens, plain, depth = 0 } = this.props;
    if (open.error) {
      return h("p", { className: look.error }, `Cannot say why: ${open.error}`);
    }
    if (!open.said) {
      return h("p", { className: look.quiet }, "Working it out…");
    }
    return h(Explained, { e: open.said, look, ask, opens, plain, depth: depth + 1 });
  }

  /** One line: its amount first, then what gave it, greyed if it adds
   * nothing now or reads only what is empty. */
  line(key, amount, reads, nil, note) {
    const { look } = this.props;
    return h(
      "li",
      { key, className: nil ? look.nil : "" },
      h("span", { className: look.by }, amount),
      " ",
      ...reads,
      note ? h("span", { className: look.quiet }, ` ${note}`) : null,
    );
  }

  /** The reads of each term or pick, a comma between them. */
  readsOf(t, bare) {
    return t.reads.flatMap((r, j) => (j ? [", ", ...this.readOf(r, bare)] : this.readOf(r, bare)));
  }

  /** A derived value's lines. */
  derived(start) {
    const { look } = this.props;
    const value = whyAmount(start.value, true);
    const terms = start.terms ?? [];
    const picks = start.picks ?? [];
    if (terms.length) {
      return [
        h("p", {}, `${value}, adding up:`),
        h(
          "ul",
          { className: look.terms },
          ...terms.map((t, i) => {
            // One read giving the amount says it once
            const bare = t.reads.length === 1 && t.reads[0].value === t.by.replace(/^-/, "");
            const nil = Number(t.by) === 0;
            return this.line(i, whyAmount(t.by, i === 0), this.readsOf(t, bare), nil, nil ? "(adds nothing now)" : "");
          }),
        ),
      ];
    }
    if (picks.length) {
      // The largest or smallest of several: the one taken, and those which
      // gave way to it
      const taken = picks.findIndex((t) => t.by === start.value);
      return [
        h("p", {}, `${value}, the ${start.pick} of:`),
        h(
          "ul",
          { className: look.terms },
          ...picks.map((t, i) => {
            const bare = t.reads.length === 1 && t.reads[0].value === t.by;
            return this.line(i, whyAmount(t.by, true), this.readsOf(t, bare), i !== taken, i === taken ? "(taken)" : "(gives way)");
          }),
        ),
      ];
    }
    return [
      h("p", {}, `${value}, from:`),
      h(
        "ul",
        { className: look.reads },
        ...start.reads.map((r, i) => {
          const empty = !r.hidden && whyEmpty(r.value);
          // One thing read is said as what it is and whose, in plain words
          const alone = start.reads.length === 1 && !r.hidden;
          return this.line(i, r.hidden ? "" : empty ? "—" : whyAmount(r.value, true), this.readOf(r, true, alone), empty, empty ? "(empty now)" : "");
        }),
      ),
    ];
  }

  render({ e, look, after }) {
    const start = e.start;
    return h(
      Fragment,
      null,
      ...(start.kind === "derived" ? this.derived(start) : [h("p", {}, startText(start))]),
      // The formula as written, tucked away beneath what it worked out
      start.formula ? h("details", { className: look.formula }, h("summary", {}, "Formula"), h("code", {}, start.formula)) : null,
      after ?? null,
      ...partLines(e),
    );
  }
}

/** Earlier changes to a stored value, a page at a time, on asking. */
class Earlier extends Component {
  state = { pages: [], error: null, more: true };

  async ask() {
    const { entity, attribute, before } = this.props;
    const last = this.state.pages[this.state.pages.length - 1];
    try {
      const page = await request(
        `/entities/${entity}/explain/${encodeURIComponent(attribute)}/history?before=${last ? last.entry : before}`,
      );
      const changes = page.changes;
      this.setState(({ pages }) => ({
        pages: [...pages, { changes, entry: changes[changes.length - 1]?.entry }],
        more: Boolean(page.more && changes.length),
        error: null,
      }));
    } catch (err) {
      this.setState({ error: `Cannot go back: ${err.message}` });
    }
  }

  render(_, { pages, error, more }) {
    const none = pages.length > 0 && pages.every((p) => p.changes.length === 0);
    return h(
      "div",
      { className: "why-history" },
      pages.length === 0 || (more && !error) ? hbutton("Earlier", () => this.ask()) : null,
      ...pages.map((p, i) =>
        h("ul", { key: i }, ...p.changes.map((c) => h("li", { key: c.entry }, `${c.from ?? "nothing"} to ${c.to}, by ${c.cause}`)))
      ),
      none ? h("p", { className: "quiet" }, "No earlier changes.") : null,
      error ? h("p", { className: "error" }, error) : null,
    );
  }
}

/** An explanation on the sheet: what it says of the value, with each read
 * which explains a button which opens its own in place, how it was set
 * where a house rule did, and a way back to the value it was opened from. */
class SheetWhy extends Component {
  render({ e, back }) {
    const ask = (r) => request(`/entities/${r.entity}/explain/${encodeURIComponent(r.attribute)}`);
    // A house rule which gave it (see Content Layers in docs/dsl/content-layers.md)
    const by = e.set_by;
    const whose = by?.layer ? `in ${by.layer}` : "of the scenario";
    const was = by?.was ? `; the game says ${by.was}` : "";
    return h(
      "div",
      { role: "region", className: "why-region", "aria-label": `Why ${e.label} is ${e.value}` },
      h("p", {}, h("strong", {}, `${e.label} ${e.value}`), e.short ? ` — ${e.short}` : ""),
      h(Explained, {
        e,
        look: SHEET_LOOK,
        ask,
        // A stored value's earlier changes, where it is a thing's own
        after: e.start.kind === "stored" && e.start.latest && e.entity !== undefined
          ? h(Earlier, { entity: e.entity, attribute: e.attribute, before: e.start.latest.entry })
          : null,
      }),
      by
        ? h("p", { className: "set-by" }, by.patch ? `A house rule: ${by.patch} ${whose}${was}.` : `Added by house rules: ${by.layer}.`)
        : null,
      // Where what was read differs from what the formula names: the GM's,
      // folded away, for an author wondering why a value surprises them
      e.note
        ? h(
            "details",
            { className: "gm-note" },
            h("summary", {}, "Reads and the formula"),
            ...(e.note.not_read ?? []).map((n) => h("p", {}, `Named, and not read: ${n}`)),
            ...(e.note.not_named ?? []).map((n) => h("p", {}, `Read, and not named: ${n}`)),
          )
        : null,
      back ? hbutton("Back", back) : null,
    );
  }
}

/**
 * A character's abilities, under the name of each kind, in the order gained:
 * whether each is ready, its uses left, and what it came from (see Abilities in docs/dsl/abilities.md).
 */
export function abilityLines(abilities) {
  const lines = [];
  let kind = null;
  for (const a of abilities) {
    if (a.kind !== kind) {
      kind = a.kind;
      lines.push(h("h4", { className: "ability-kind" }, a.kind_label));
    }
    const notes = [];
    if (a.ready_label && a.ready) notes.push(a.ready_label);
    if (a.uses != null) notes.push(`${a.uses_left} of ${a.uses} left`);
    if (a.source) notes.push(`from ${a.source}`);
    lines.push(h(
      "p",
      { className: a.ready ? "ability" : "ability unready", title: plainProse(a.description || "") },
      a.name,
      notes.length ? h("span", { className: "quiet" }, ` (${notes.join(", ")})`) : null,
    ));
  }
  return lines;
}
