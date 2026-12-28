// The editor's tree: the kinds of thing a design has, and those its game gives.
import { asked, backToFront, chooseEntry, drawFront, fail, helpers, put, runRecipe, said, showFront, tell, withOwn } from "./editor.js";
import { isLayer, sayForm } from "./editorform.js";
import { chooseRules } from "./editorrules.js";
import { Grants } from "./grants.js";

// Kinds in the order a GM reads them, by what is shown
export const byLabel = (a, b) => a.kind.label.localeCompare(b.kind.label, "en");

/** A kind's label with those of the kinds it is within, "Monster ›
 * Dragon", where it is listed away from them. */
const pathOf = (v, k) => {
  const parent = k.kind.parent && v.kinds.find((x) => x.kind.id === k.kind.parent);
  return parent ? `${pathOf(v, parent)} › ${k.kind.label}` : k.kind.label;
};

/** The kinds within a kind, e.g. Dragon within Monster, by label. */
const kindsWithin = (v, id) => v.kinds.filter((k) => k.kind.parent === id).sort(byLabel);

/** Whether one of `members`, or a kind within one, is chosen. */
const holdsChosen = (v, members) => members.some((k) => v.kind?.id === k.kind.id || (v.kind?.id ?? "").startsWith(`${k.kind.id}.`));

/** A branch of the tree opens and closes, and stays as the GM leaves it;
 * until then it is open as `atFirst` says. */
const branchToggle = (v, key, open, text, name) => {
  const { button, named } = v;
  const toggle = button(text, () => {
    v.branches.set(key, !open);
    drawKinds(v);
  });
  toggle.classList.add("ed-branch-toggle");
  toggle.setAttribute("aria-expanded", open ? "true" : "false");
  return name ? named(toggle, name) : toggle;
};

// A kind's entries the tree shows at first, the rest a click away
const TREE_ENTRIES = 100;

/** A kind's entries for the tree: the chosen kind's as the Editor has
 * them, another's as fetched, or null while they are fetched, which
 * draws the tree again when they come. */
const treeEntries = (v, id) => {
  if (v.kind?.id === id && v.entries) {
    return v.entries;
  }
  const had = v.treeEntries.get(id);
  if (had !== undefined) {
    return had;
  }
  v.treeEntries.set(id, null);
  v.api(`/designs/${v.ctx.id()}/kinds/${encodeURIComponent(id)}`)
    .then((answer) => {
      v.treeEntries.set(id, answer.entries);
      drawKinds(v);
    })
    .catch(() => v.treeEntries.delete(id));
  return null;
};

/** An entry chosen from the tree: its kind chosen, if it is not, and the
 * entry. */
const chooseFromTree = async (v, id, key) => {
  if (v.kind?.id !== id) {
    await chooseKind(v, id);
  }
  if (v.kind?.id === id) {
    await chooseEntry(v, key);
  }
};

/** The kind which holds a definition, by its key: the design's own from
 * Yours, else the game's from the entries of each kind at the top, as
 * Find does, asked for only as one is looked for. */
const kindHolding = async (v, key) => {
  const mine = v.yours.find((o) => o.key === key);
  if (mine) {
    return mine.kind;
  }
  for (const k of v.kinds.filter((x) => !x.kind.parent && (x.kind.count || x.own))) {
    let list = v.kind?.id === k.kind.id && v.entries ? v.entries : v.treeEntries.get(k.kind.id);
    if (!list) {
      list = (await v.api(`/designs/${v.ctx.id()}/kinds/${encodeURIComponent(k.kind.id)}`).catch(() => ({ entries: [] }))).entries;
      v.treeEntries.set(k.kind.id, list);
    }
    const found = list.find((e) => e.key === key);
    if (found) {
      return found.within ?? k.kind.id;
    }
  }
  return null;
};

/** A node of the graph opened as its form: a definition, a monster, an
 * item or a spell, in its kind, or a status in Statuses; false for one
 * with no form. */
export const openNode = async (v, id) => {
  const at = id.indexOf(":");
  const [ident, key] = at < 0 ? [id, ""] : [id.slice(0, at), id.slice(at + 1)];
  if (ident === "status") {
    await Grants.chooseStatuses(v, helpers(), key);
    return true;
  }
  if (ident !== "definition") {
    return false;
  }
  const kind = await kindHolding(v, key);
  if (!kind) {
    sayForm(v, `${key} is not a kind of thing the Editor has a form for.`);
    return false;
  }
  await chooseFromTree(v, kind, key);
  return true;
};

/** Whether the check found a mistake in the design's own row or block, by
 * where it is written. */
const hasMistake = (v, e) => Boolean(e.own && e.file && (v.lastCheck?.errors ?? []).some((p) => p.file === e.file && p.line === e.line));

/** A mark for a row with a mistake in it, which says so to a screen reader
 * too. */
const mistakeMark = (v) => v.el("span", { className: "ed-mistake" }, "has a mistake");

/** What the list says while the design does not load, and of what could
 * not be read: kept as one place, and said again as the design is kept
 * and checked, so it goes when the design loads. */
const sayLoads = (v) => {
  const { el, loadsNote } = v;
  put(loadsNote,
    v.loads ? null : el("p", { className: "said error" }, "The design has errors, so its rows are listed as they are written, and its blocks are not listed until it loads."),
    ...v.unread.map((u) => el("p", { className: "said error ed-unread" }, `${u.file}${u.line ? `:${u.line}` : ""}: ${u.message}.`)),
  );
};

/** A kind's own entries under it in the tree, those no kind within it
 * holds, the design's own first, the first hundred and the rest when
 * asked for. */
const entryLines = (v, k) => {
  const { el, button } = v;
  const id = k.kind.id;
  const all = treeEntries(v, id);
  if (!all) {
    return [el("li", { className: "hint ed-tree-entry", role: "status" }, "Loading…")];
  }
  const own = all.filter((e) => !e.within);
  const ordered = [...own.filter((e) => e.own), ...own.filter((e) => !e.own)];
  const whole = v.branches.get(`all:${id}`) || ordered.length <= TREE_ENTRIES + 10;
  const shown = whole ? ordered : ordered.slice(0, TREE_ENTRIES);
  const lines = shown.map((e) => {
    const chosen = v.kind?.id === id && v.chosen === e.key;
    const b = button(said(e), () => chooseFromTree(v, id, e.key));
    b.setAttribute("aria-current", chosen ? "true" : "false");
    b.title = e.name ? `${said(e)} (${e.key})` : e.key;
    const mistaken = hasMistake(v, e);
    return el("li", { className: `ed-tree-entry${chosen ? " chosen" : ""}${e.own ? " own" : ""}${mistaken ? " mistaken" : ""}` }, b, e.own ? el("span", { className: "ed-yours" }, "yours") : null, mistaken ? mistakeMark(v) : null);
  });
  if (!whole) {
    lines.push(
      el(
        "li",
        { className: "ed-tree-entry ed-tree-more" },
        button(`All ${ordered.length}`, () => {
          v.branches.set(`all:${id}`, true);
          drawKinds(v);
        }),
      ),
    );
  }
  return lines;
};

/** Yours: the design's own, at the top of the tree and open at first,
 * so what the GM made is found without knowing its kind, e.g. a
 * marsh-kin within Monster › Humanoid. Each says its kind under its
 * name, by kind and then name, and is chosen as from that kind. */
const yoursBranch = (v) => {
  const { el, button } = v;
  const open = v.branches.get("yours") ?? true;
  const nameOf = (o) => o.name ?? o.key;
  const lines = v.yours
    .map((o) => {
      const k = v.kinds.find((x) => x.kind.id === o.kind);
      return { ...o, path: k ? pathOf(v, k) : o.kind };
    })
    .sort((a, b) => a.path.localeCompare(b.path, "en") || nameOf(a).localeCompare(nameOf(b), "en"))
    .map((o) => {
      const chosen = Boolean(v.kind) && v.chosen === o.key;
      const b = button(nameOf(o), () => chooseFromTree(v, o.kind, o.key));
      b.setAttribute("aria-current", chosen ? "true" : "false");
      b.title = `${nameOf(o)} (${o.key}), in ${o.path}`;
      const mistaken = hasMistake(v, { ...o, own: true });
      return el("li", { className: `ed-yours-entry${chosen ? " chosen" : ""}${mistaken ? " mistaken" : ""}` }, b, el("span", { className: "hint" }, o.path), mistaken ? mistakeMark(v) : null);
    });
  return el(
    "li",
    { className: "ed-branch ed-group ed-yours-group" },
    branchToggle(v, "yours", open, `Yours (${v.yours.length})`),
    open ? el("ul", { className: "ed-branch-kinds" }, ...lines) : null,
  );
};

/** The game's recipes, each by its label, its help when pointed at, which
 * asks its questions: a branch open at first, or, while a kind or a name
 * is being found, those whose label or name has it. None for a game with
 * none. */
const recipesBranch = (v, find) => {
  const { el, button } = v;
  const found = v.recipes.filter((r) => !find || r.label.toLowerCase().includes(find) || r.name.toLowerCase().includes(find));
  if (!found.length) {
    return null;
  }
  const open = Boolean(find) || (v.branches.get("recipes") ?? true);
  const lines = found.map((r) => {
    const b = button(`${r.label}…`, () => runRecipe(v, r.name));
    b.title = r.help ?? "";
    return el("li", { className: "ed-recipe-entry" }, b);
  });
  return el(
    "li",
    // Not one of the game's groups of kinds, spaced as they are
    { className: "ed-branch ed-recipes" },
    find ? el("p", { className: "ed-found-head" }, `Recipes: ${found.length}`) : branchToggle(v, "recipes", open, `Recipes (${found.length})`),
    open ? el("ul", { className: "ed-branch-kinds" }, ...lines) : null,
  );
};

// The most found by name a search shows, the rest said in a count
const FOUND_MOST = 50;

/** What Find a kind finds besides kinds: any of the game's own or the
 * design's, by name or key, as each kind at the top lists those of the
 * kinds within it too. Each says its kind under its name, as in Yours,
 * and is chosen from the kind which holds it. */
const foundEntries = (v, find) => {
  const { el, button } = v;
  const tops = v.kinds.filter((k) => !k.kind.parent && (k.kind.count || k.own));
  const lists = tops.map((k) => [k, treeEntries(v, k.kind.id)]);
  const found = lists
    .flatMap(([k, list]) => (list ?? []).map((e) => ({ e, kind: v.kinds.find((x) => x.kind.id === e.within) ?? k })))
    .filter(({ e }) => said(e).toLowerCase().includes(find) || e.key.toLowerCase().includes(find))
    .map((f) => ({ ...f, path: pathOf(v, f.kind), name: said(f.e) }))
    .sort((a, b) => Number(b.e.own) - Number(a.e.own) || a.name.localeCompare(b.name, "en") || a.path.localeCompare(b.path, "en"));
  const reading = lists.some(([, list]) => !list);
  if (!found.length) {
    return reading ? [el("li", { className: "hint", role: "status" }, "Finding…")] : [];
  }
  const lines = found.slice(0, FOUND_MOST).map(({ e, kind, path, name }) => {
    const chosen = v.kind?.id === kind.kind.id && v.chosen === e.key;
    const b = button(name, () => chooseFromTree(v, kind.kind.id, e.key));
    b.setAttribute("aria-current", chosen ? "true" : "false");
    b.title = `${name} (${e.key}), in ${path}`;
    return el("li", { className: `ed-yours-entry${chosen ? " chosen" : ""}` }, b, el("span", { className: "hint" }, e.own ? `yours, ${path}` : path));
  });
  const more = found.length - lines.length;
  return [
    el(
      "li",
      { className: "ed-branch ed-group ed-found" },
      el("p", { className: "ed-found-head", role: "status" }, `Found by name: ${found.length}${reading ? ", finding more…" : ""}`),
      el("ul", { className: "ed-branch-kinds" }, ...lines, more ? el("li", { className: "hint" }, `and ${more} more: find a longer name`) : null),
    ),
  ];
};

/** One kind's line: its toggle, its label, its sentence when pointed at,
 * and how many the game has, and the design. Opened, the kinds within it
 * are under it, then its own entries, those none of them holds; it is
 * closed at first, but when it, or what is chosen, is in it, as its
 * entries are chosen here alone. Every kind has its toggle, so their
 * names line up. */
const kindLine = (v, k, label = k.kind.label) => {
  const { el, button } = v;
  const chosen = v.kind?.id === k.kind.id;
  const b = button(label, () => chooseKind(v, k.kind.id));
  b.setAttribute("aria-current", chosen ? "true" : "false");
  if (k.kind.help) {
    b.title = k.kind.help;
  }
  const count = el("span", { className: "hint" }, ` ${k.own ? `${k.own} yours, ` : ""}${k.kind.count}`);
  count.title = `${k.kind.count} in the game${k.own ? `, ${k.own} of them the design's own` : ""}`;
  // Found by name, a kind is listed with its path, and those within it
  // are listed too, so not under it
  const within = label === k.kind.label ? kindsWithin(v, k.kind.id) : [];
  const key = `kind:${k.kind.id}`;
  // Not while a search lists what it finds, which a kind's entries bury
  const open = v.branches.get(key) ?? ((chosen && !v.findKind.value.trim()) || holdsChosen(v, within));
  const toggle = branchToggle(v, key, open, "", within.length ? `Kinds within ${k.kind.label}` : `What ${k.kind.label} holds`);
  toggle.classList.add("ed-chevron");
  const empty = !within.length && !k.kind.count && !k.own;
  if (empty) {
    toggle.disabled = true;
  }
  return el(
    "li",
    { className: "ed-branch" },
    el("div", { className: `ed-kind-row${chosen ? " chosen" : ""}` }, toggle, b, count),
    open && !empty ? el("ul", { className: "ed-branch-kinds" }, ...within.map((x) => kindLine(v, x)), ...entryLines(v, k)) : null,
  );
};

/** The kinds, as a tree: the game's groups in the order its `workshop`
 * blocks write them, each a branch which opens and closes, its kinds
 * under it, and a kind's own kinds under it in turn; the rest under
 * Everything else, closed at first. Found by name, all of them by label,
 * each with the kinds it is within (see The workshop block in docs/dsl/workshop.md). */
export const drawKinds = (v) => {
  sayLoads(v);
  const { findKind, kindsList, button, el } = v;
  const find = findKind.value.trim().toLowerCase();
  // A layer changes the game's own rules too, any of its blocks
  const rules = isLayer(v)
    ? el(
        "li",
        { className: v.rulesKind && !v.kind ? "chosen" : "" },
        button("The game's rules", () => chooseRules(v)),
        el("span", { className: "hint" }, " any of its blocks"),
      )
    : null;
  // Statuses of the design's own, a kind of the editor's for every game
  // (see What it gives and Statuses in the Editor in PAGE.md)
  const statuses = !find || "statuses".includes(find)
    ? el(
        "li",
        { className: v.statuses ? "chosen" : "" },
        button("Statuses", () => Grants.chooseStatuses(v, helpers())),
        el("span", { className: "hint" }, " lasting effects"),
      )
    : null;
  // The first page, chosen while no kind is
  const onFront = !v.kind && !v.statuses && !v.rulesKind;
  // Statuses and the game's rules, which the tree does not hold, have a
  // list of their own beside the form; a kind's heading is above it
  v.layout?.classList.toggle("ed-listing", Boolean(v.statuses || (v.rulesKind && !v.kind)));
  const front = button("What to make", () => showFront(v));
  front.setAttribute("aria-current", onFront ? "true" : "false");
  const start = find ? null : el("li", { className: onFront ? "chosen" : "" }, front);
  const yours = find || !v.yours.length ? null : yoursBranch(v);
  if (find) {
    const shown = v.kinds
      .map((k) => [pathOf(v, k), k])
      .filter(([path, k]) => path.toLowerCase().includes(find) || k.kind.id.toLowerCase().includes(find))
      .sort(([a], [b]) => a.localeCompare(b, "en"));
    put(kindsList, rules, statuses, recipesBranch(v, find), ...shown.map(([path, k]) => kindLine(v, k, path)), ...foundEntries(v, find));
    return;
  }
  const byId = new Map(v.kinds.map((k) => [k.kind.id, k]));
  const grouped = v.groups.map((g) => ({ ...g, kinds: g.kinds.map((id) => byId.get(id)).filter(Boolean) })).filter((g) => g.kinds.length);
  const inGroups = new Set(grouped.flatMap((g) => g.kinds.map((k) => k.kind.id)));
  const rest = v.kinds.filter((k) => !k.kind.parent && !inGroups.has(k.kind.id)).sort(byLabel);
  const recipes = recipesBranch(v, find);
  if (!grouped.length) {
    put(kindsList, start, yours, rules, statuses, recipes, ...rest.map((k) => kindLine(v, k)));
    return;
  }
  // A group's branch, open at first, and Everything else's, closed but
  // when what is chosen is in it
  const branch = (key, label, members, atFirst) => {
    const open = v.branches.get(key) ?? (atFirst || holdsChosen(v, members));
    return el(
      "li",
      { className: "ed-branch ed-group" },
      branchToggle(v, key, open, `${label} (${members.length})`),
      open ? el("ul", { className: "ed-branch-kinds" }, ...members.map((k) => kindLine(v, k))) : null,
    );
  };
  put(kindsList,
    start,
    yours,
    rules,
    statuses,
    recipes,
    ...grouped.map((g) => branch(`group:${g.name}`, g.label, g.kinds, true)),
    rest.length ? branch("rest", "Everything else", rest, false) : null,
  );
};

export const loadKinds = async (v) => {
  const { api, ctx, kindsList, el } = v;
  // The first time, a big game takes a moment to read
  if (!v.kinds?.length) {
    put(kindsList, el("li", { className: "hint", role: "status" }, "Reading the game's kinds…"));
  }
  try {
    const [answer, recipes] = await Promise.all([api(`/designs/${ctx.id()}/kinds`), ctx.recipes()]);
    v.recipes = recipes;
    v.kinds = answer.kinds;
    v.groups = answer.groups ?? [];
    v.yours = answer.yours ?? [];
    v.loads = answer.loads;
    drawKinds(v);
    // The first page, until a kind is chosen
    if (!v.kind && !v.statuses && !v.rulesKind) {
      drawFront(v);
    }
  } catch (e) {
    fail(v, e);
  }
};

export const chooseKind = async (v, id) => {
  const { listPane, el, api, ctx, button, naming } = v;
  tell(v, "");
  v.statuses = false;
  // The first page goes as a kind is asked for, so nothing on it is
  // clicked while the kind loads
  if (v.onFront) {
    sayForm(v, "");
  }
  const asking = v.kinds.find((k) => k.kind.id === id)?.kind;
  put(listPane, el("p", { className: "hint", role: "status" }, `Loading ${asking ? asking.label.toLowerCase() : "them"}…`));
  listPane.setAttribute("aria-busy", "true");
  try {
    const answer = await api(`/designs/${ctx.id()}/kinds/${encodeURIComponent(id)}`);
    v.kind = answer.kind;
    v.entries = withOwn(v, answer);
    v.loads = answer.loads;
    v.chosen = null;
    put(listPane,
      backToFront(v),
      el("h2", {}, v.kind.label),
      v.kind.parent ? el("p", { className: "ed-within" }, "Within ", button(v.kinds.find((k) => k.kind.id === v.kind.parent)?.kind.label ?? v.kind.parent, () => chooseKind(v, v.kind.parent))) : null,
      v.kind.help ? el("p", { className: "ed-kind-help" }, v.kind.help) : null,
      v.loadsNote,
      el("div", { className: "buttons" }, button(`New ${v.kind.label.toLowerCase()}`, () => asked(v, null), "main")),
      naming,
    );
    listPane.removeAttribute("aria-busy");
    sayForm(v, `Choose one under ${v.kind.label} on the left to see it, or make a new ${v.kind.label.toLowerCase()}.`);
    drawKinds(v);
  } catch (e) {
    listPane.removeAttribute("aria-busy");
    put(listPane);
    fail(v, e);
  }
};
