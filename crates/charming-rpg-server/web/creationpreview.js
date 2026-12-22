// What a choice pointed at would change, worked out by the engine in the browser
// and asked of the server where it cannot be (see
// docs/page/making-a-character.md).
import { API, api } from "./app.js";
import { appearing, changedCells } from "./creationsheet.js";
import { current, path, renderMain, renderSide, ui } from "./creationstate.js";
import { left } from "./creationsteps.js";
import { Engine } from "./engine.js";
import { holdOpen } from "./measure.js";

// The engine in the browser.

export const preview = {
  system: null,
  // The page's own module, loaded only where the worker cannot say
  own: null,
  rules: null,
  // The module in a worker of its own, which holds the only copy of it and
  // of the game system, and answers everything the page asks of it (see
  // Sheets in the module in docs/page/module.md)
  apart: Engine.apart(),
  // What the worker is working out, by the draft's state, so what is
  // asked again while it works waits for it, not asking twice
  asking: new WeakMap(),

  /** Has the worker load the module and the game's rules, which it
   * fetches itself, so neither passes through the page's thread. It may
   * fail, and then the page's own module is tried, and failing that the
   * wizard works with no previews. */
  load(system, layers = [], world = null) {
    // The game system as the draft's house rules make it (see Content
    // Layers in docs/dsl/content-layers.md), or as the world it is made
    // for plays it, its scenario's rules too (see Characters fitting a
    // scenario in docs/dsl/scenarios.md)
    const key = `${system}|${layers.join(",")}|${world ?? ""}`;
    // The same key is no promise of the same rules, as a design's house
    // rules may have been changed since: the worker asks the server again,
    // which answers that they are as they were, or sends them
    const again = this.system === key;
    this.system = key;
    this.own = null;
    if (!again) {
      this.answers = new WeakMap();
    }
    const query = world
      ? `?world=${encodeURIComponent(world)}`
      : layers.length > 0
      ? `?layers=${encodeURIComponent(layers.join(","))}`
      : "";
    this.rules = `systems/${encodeURIComponent(system)}/creation${query}`;
    this.apart.load(key, new URL(`${API}/${this.rules}`, document.baseURI).href, again);
  },

  /** The page's own module, with the game's rules, or null: only for a
   * page whose worker cannot run or cannot load them. */
  ownModule() {
    if (!this.own) {
      const rules = this.rules;
      this.own = (async () => {
        try {
          const exports = await Engine.load("creation");
          if (!exports) {
            return null;
          }
          const text = JSON.stringify(await api(`/${rules}`));
          return exports.load(...Engine.write(exports, text)) === 1 ? exports : null;
        } catch {
          return null;
        }
      })();
    }
    return this.own;
  },

  /** Asks the engine in the browser with JSON, and gives its answer, or
   * null if it cannot say. The worker answers; where it cannot be had,
   * the page's own module does. */
  async ask(name, asked) {
    if (!this.system) {
      return null;
    }
    const answer = await this.apart.ask(name, asked);
    if (answer !== undefined) {
      return answer;
    }
    const exports = await this.ownModule();
    return exports?.[name] ? Engine.ask(exports, name, asked) : null;
  },

  /** How a value on the sheet was worked out, or null (see Explain in docs/engine/explain.md). */
  async explain(attribute) {
    return ui.draft ? this.ask("explain", { draft: ui.draft.state, attribute }) : null;
  },

  /** What a request would make of the draft, or null. Each option is
   * previewed as its step is drawn, and the step is drawn again on every
   * ? opened or pointer moved, so an answer is kept for as long as the
   * draft it was asked of: a page of spells is not worked out again each
   * time. */
  answers: new WeakMap(),

  /** What is kept for the draft open, made as it is first asked for. */
  keptFor() {
    const state = ui.draft?.state;
    if (!this.system || !state) {
      return null;
    }
    let kept = this.answers.get(state);
    if (!kept) {
      kept = new Map();
      this.answers.set(state, kept);
    }
    return kept;
  },

  /** What a request would make of the draft, if it is kept: `undefined`
   * if it has not been worked out. */
  kept(step, request) {
    const kept = this.keptFor();
    return kept ? kept.get(`${step}\n${JSON.stringify(request)}`) : null;
  },

  /** Works out several requests of a step at once, which the module does
   * with the draft worked out once for them all, and keeps each: in the
   * worker, so the page goes on answering while it is, and kept for the
   * draft as it was asked of. */
  async manyApart(step, requests) {
    const kept = this.keptFor();
    const state = ui.draft?.state;
    if (!kept) {
      return;
    }
    const asking = this.asking.get(state) ?? new Map();
    this.asking.set(state, asking);
    const keyOf = (r) => `${step}\n${JSON.stringify(r)}`;
    const missing = requests.filter((r) => !kept.has(keyOf(r)) && !asking.has(keyOf(r)));
    if (missing.length > 0) {
      const answered = this.ask("previews", { draft: state, step, requests: missing }).then((all) => {
        missing.forEach((request) => asking.delete(keyOf(request)));
        missing.forEach((request, i) => kept.set(keyOf(request), Array.isArray(all) ? all[i] : null));
      });
      for (const request of missing) {
        asking.set(keyOf(request), answered);
      }
    }
    await Promise.all(new Set(requests.map((r) => asking.get(keyOf(r))).filter(Boolean)));
  },

  /** What a request would make of several pages of the sheet, in order,
   * worked out together and kept for the draft open, or null: pointing at
   * an option which changes nothing on the page in view looks at every
   * other page, with and without it. */
  async sheets(step, request, pages) {
    const kept = this.keptFor();
    const state = ui.draft?.state;
    if (!kept) {
      return null;
    }
    const key = `sheets\n${step}\n${JSON.stringify(request)}\n${JSON.stringify(pages)}`;
    if (!kept.has(key)) {
      const asking = this.asking.get(state) ?? new Map();
      this.asking.set(state, asking);
      if (!asking.has(key)) {
        const answered = this.ask("sheet_previews", { draft: state, step, request, pages }).then((all) => {
          asking.delete(key);
          kept.set(key, Array.isArray(all) ? all : null);
        });
        asking.set(key, answered);
      }
      await asking.get(key);
    }
    return kept.get(key);
  },
};

/** What each option of a step drawn says it changes, by the step and the
 * option, as last worked out: shown while the draft's new ones are, so a
 * click answers at once and the options do not move as their words come. */
const lastSaid = new Map();

/** The previews still to work out, by step, for the draft they were
 * asked of, and whether working them out is planned. */
const owed = { state: null, steps: new Map(), planned: false, held: null };

/** What an option drawn changes: as kept for the draft, or else what it
 * said last while the draft's are worked out, together, once the page
 * has shown the click. `said` names the option, as `draft\nstep\noption`. */
export function effectsSoon(step, request, said) {
  const p = preview.kept(step, request);
  if (p !== undefined) {
    const fx = effectsFrom(p);
    lastSaid.set(said, fx);
    return fx;
  }
  if (owed.state !== ui.draft?.state) {
    owed.state = ui.draft?.state;
    owed.steps.clear();
  }
  if (!owed.steps.has(step)) {
    owed.steps.set(step, []);
  }
  owed.steps.get(step).push(request);
  if (!owed.planned) {
    owed.planned = true;
    // The click which set it off ends once they are presented too
    owed.held = holdOpen();
    // After the next frame is drawn, so what the click changed shows first
    requestAnimationFrame(() => setTimeout(workOutOwed, 0));
  }
  return lastSaid.get(said) ?? null;
}

/** Works out the previews owed, in the worker, and draws them once
 * they are, if the draft is still the one they were asked of. */
async function workOutOwed() {
  owed.planned = false;
  const held = owed.held;
  owed.held = null;
  const state = owed.state;
  const steps = [...owed.steps];
  owed.steps.clear();
  try {
    if (state !== ui.draft?.state || steps.length === 0) {
      return;
    }
    await Promise.all(steps.map(([step, requests]) => preview.manyApart(step, requests)));
    if (state === ui.draft?.state) {
      renderMain();
    }
  } finally {
    held?.();
  }
}

function effectsFrom(p) {
  if (!p) {
    return null;
  }
  const budgets = new Map(p.budgets);
  const rows = new Map(p.rows);
  const out = [];
  for (const b of ui.draft.budgets) {
    if (budgets.has(b.id) && budgets.get(b.id) !== left(b)) {
      out.push({ label: b.label, from: left(b), to: budgets.get(b.id), budget: true });
    }
  }
  for (const r of ui.draft.sheet) {
    if (rows.has(r.label) && rows.get(r.label) !== r.value) {
      out.push({ label: r.label, from: r.value, to: rows.get(r.label) });
    }
  }
  return { p: { budgets, rows }, out };
}

/** What an option changes, less what its own row or cost already says. */
export const worthSaying = (out, label) =>
  out.filter((e) => !e.budget && e.label !== label && !e.to.includes(label));

// What is in the way.

/** Of the option pointed at, and of anything chosen which is not valid. */
export function blockers() {
  const out = new Map();
  const add = (list) => {
    for (const b of list ?? []) {
      const needs = out.get(b.label) ?? new Set();
      if (b.needs) {
        needs.add(b.needs);
      }
      out.set(b.label, needs);
    }
  };
  for (const o of ui.options?.options ?? []) {
    if (o.invalid) {
      add(o.blocked_by);
    }
    if (o.raise && o.value != null && o.value !== o.min) {
      add(o.raise.blocked_by.filter((b) => !b.budget));
    }
  }
  add(ui.pointing);
  return out;
}

export function pointAt(list) {
  const next = list?.length ? list : null;
  if (next !== ui.pointing) {
    ui.pointing = next;
    renderSide();
    // The rows of an assign step say what is in the way of each.
    if (current()?.kind === "assign") {
      renderMain();
    }
  }
}

/** A row shows what is in the way while it is pointed at, focused or
 * tapped. */
export const pointable = (list) => ({
  onpointerenter: (e) => {
    if (e.pointerType === "mouse") {
      pointAt(list);
    }
  },
  onpointerleave: (e) => {
    if (e.pointerType === "mouse") {
      pointAt(null);
    }
  },
  onfocusin: () => pointAt(list),
  onfocusout: () => pointAt(null),
  onclick: () => pointAt(list),
});

function previewOn(effects, step, request, note) {
  ui.preview = effects?.p ?? null;
  ui.previewNote = note ?? null;
  renderSide();
  if (ui.draft?.form && step) {
    previewForm(step, request);
  }
}

export function previewOff() {
  ui.formAsked += 1;
  ui.pointed += 1;
  if (ui.preview || ui.formPreview) {
    ui.preview = null;
    ui.formPreview = null;
    ui.previewNote = null;
    renderSide();
  }
}

/** The sheet beside the steps, read again, as Review shows what finishing
 * would make of it. */
export async function loadForm() {
  if (!ui.draft?.form) {
    ui.form = null;
    return;
  }
  const page = ui.formPage ? `/${encodeURIComponent(ui.formPage)}` : "";
  const finished = ui.step === "review" ? "?finished=true" : "";
  ui.form = await api(path(`/sheet${page}${finished}`)).catch(() => null);
  ui.formPreview = null;
}

/** A choose step's choice as it stands, as a request, to preview a page
 * as it is now; none for another kind of step. */
function currentChoice(step) {
  const s = ui.draft.steps.find((x) => x.id === step);
  return s?.kind === "choose" ? { picked: { chosen: s.chosen ?? [] } } : null;
}

/** What a choice would make of the sheet: from the module, or from the
 * server where there is none. Only the latest asked for is shown. */
async function previewForm(step, choice) {
  const asked = ++ui.formAsked;
  const page = ui.form?.page ?? ui.formPage ?? undefined;
  // Every page at once, the one in view first: the draft and the choice
  // are worked out once for them all
  const shown = page ?? ui.form?.page ?? null;
  const others = (ui.form?.pages ?? []).map((p) => p.name).filter((n) => n !== shown);
  const pages = [page ?? null, ...others];
  const state = ui.draft.state;
  const all = await preview.sheets(step, choice, pages);
  // The pointer has moved on, or the draft has changed, while it was asked
  const stale = () => asked !== ui.formAsked || state !== ui.draft?.state;
  if (stale()) {
    return;
  }
  const here = all?.[0];
  if (here) {
    ui.formPreview = here;
    // A choice which changes nothing on the page in view may change
    // another, as a cantrip the Spells page: those are named
    const now = currentChoice(step);
    const base = changedCells(here).length || appearing(ui.form, here).length || !now
      ? null
      : await preview.sheets(step, now, pages);
    if (stale()) {
      return;
    }
    const elsewhere = [];
    for (const p of base ? (here.pages ?? []).filter((q) => q.name !== here.page) : []) {
      const i = pages.indexOf(p.name);
      const [there, before] = await Promise.all([
        i > 0 ? all[i] : preview.sheets(step, choice, [p.name]).then((r) => r?.[0]),
        i > 0 ? base[i] : preview.sheets(step, now, [p.name]).then((r) => r?.[0]),
      ]);
      if (stale()) {
        return;
      }
      if (there && before && (changedCells(there).length > 0 || appearing(before, there).length > 0)) {
        elsewhere.push(p.label);
      }
    }
    ui.formElsewhere = elsewhere;
    renderSide();
    return;
  }
  ui.formElsewhere = [];
  const body = { step, choice, page };
  const answer = await api(path("/sheet/preview"), null, { method: "POST", body }).catch(() => null);
  if (asked === ui.formAsked && answer) {
    ui.formPreview = answer;
    renderSide();
  }
}

/** Shows what an option would change, as the worker has it, or once it
 * has worked it out, if the pointer is still there. */
function point(step, request, note) {
  const mark = ++ui.pointed;
  const state = ui.draft?.state;
  const show = () => previewOn(effectsFrom(preview.kept(step, request) ?? null), step, request, note);
  if (preview.kept(step, request) !== undefined) {
    show();
  } else {
    preview.manyApart(step, [request]).then(() => {
      if (mark === ui.pointed && state === ui.draft?.state) {
        show();
      }
    });
  }
}

/** Previews on pointing and focus, which only a mouse can do. On a touch
 * screen the words beside each option say the same. */
export const hoverable = (step, request, note) => ({
  onpointerenter: (e) => {
    if (e.pointerType === "mouse") {
      point(step, request, note);
    }
  },
  onpointerleave: previewOff,
  // Only from the keyboard: a click leaves focus here, and the next click's
  // preview is not what someone who just clicked wants to see.
  onfocus: (e) => {
    if (e.currentTarget.matches(":focus-visible")) {
      point(step, request, note);
    }
  },
  onblur: previewOff,
});
