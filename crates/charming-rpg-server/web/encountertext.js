// The encounters of a design, read from its text and written back into it.
import { ask } from "./app.js";
import { blocksOf, editedText, elementsOf } from "./designtext.js";
import { Editor } from "./editor.js";
import { freeCells, nearCells } from "./encountermap.js";
import { draw, weighSoon } from "./encounters.js";
import { draftCreature, draftEnc, wizardChanged } from "./encounterwizard.js";
import { MapPanel } from "./map.js";
import { h } from "./vdom.js";

/** The points written in an `at`, as `[x, y]` text. */
const pointsIn = (value) =>
  [...(value ?? "").matchAll(/point\(\s*(-?[\d.]+)\s*,\s*(-?[\d.]+)\s*\)/g)].map((m) => [m[1], m[2]]);
export const pointText = ([x, y]) => `point(${x}, ${y})`;
export const atText = (points) => (points.length === 1 ? pointText(points[0]) : `[${points.map(pointText).join(", ")}]`);
export const same = (a, b) => String(a[0]) === String(b[0]) && String(a[1]) === String(b[1]);
/** What the wizard's Area is while it is one the GM marks on the map, and
 * is written with the encounter. */
export const NEW_AREA = "(new)";
/** `definition.goblin` as `goblin`. */
const named = (value, root) => {
  const m = (value ?? "").trim().match(new RegExp(`^${root}\\.([A-Za-z_][A-Za-z0-9_]*)$`));
  return m ? m[1] : null;
};

/** The program's words as a GM reads them: a `name` the check puts in
 * backticks is said as the name. */
export const plain = (text) => String(text).replace(/`([^`]*)`/g, "$1");

/** Says an error, where the view says things. */
export function fail(ui, e) {
  ui.said.className = "said error";
  ui.said.textContent = plain(e.message ?? e);
}

/** Says something, or nothing, where the view says things. */
export function tell(ui, text) {
  ui.said.className = "said";
  ui.said.textContent = text;
}

// The design's text, through the module

/** A file's text after one edit made by the module, or an error saying why not. */
export const edited = (ui, path, edit, text) =>
  editedText(ui.ctx, path, edit, text, "The builder needs the workshop's module, which this server does not have.");

/** Each `encounter` block of the design, with its name. */
export function encounters(ui) {
  return blocksOf(ui.ctx, "encounter").map((e) => ({ ...e, name: e.block.labels[0] }));
}

/** The chosen encounter. */
export function current(ui) {
  return encounters(ui).find((e) => e.name === ui.chosen) ?? null;
}

/** The encounter being made or built: the wizard's draft, which is
 * read as a block of the structure is, or the chosen one. */
export function shownEnc(ui) {
  return ui.wizard ? draftEnc(ui) : current(ui);
}

/** A block's attribute of this key. */
export function attr(block, key) {
  return block.body.find((a) => a.kind === "attribute" && a.key === key) ?? null;
}

/** Changes one file by a few edits in turn, each worked out from the
 * text the last left, then keeps it as one change. */
export function change(ui, path, steps) {
  const { ctx } = ui;
  try {
    let text = ctx.files()[path] ?? "";
    for (const step of steps) {
      const edit = step(text);
      if (edit) {
        text = edited(ui, path, edit, text);
      }
    }
    if (text !== ctx.files()[path]) {
      ctx.setFile(path, text);
    }
    tell(ui, "");
    draw(ui);
    weighSoon(ui);
    return true;
  } catch (e) {
    fail(ui, e);
    return false;
  }
}

/** The chosen encounter in this text: its place in the file, and it. */
export function encounterIn(ui, path, text) {
  const { ctx } = ui;
  const elements = elementsOf(ctx, path, text);
  const index = elements.findIndex((b) => b.kind === "block" && b.ident === "encounter" && b.labels[0] === ui.chosen);
  if (index < 0) {
    throw new Error(`Encounter \`${ui.chosen}\` is no longer in ${path}: it was changed in the text.`);
  }
  return { index, block: elements[index] };
}

/** An attribute of the chosen encounter, or of one of its creatures,
 * set, added, or taken out if `value` is empty. */
export function setAttr(ui, creature, key, value) {
  return (text) => {
  const { path } = current(ui);
  const { index, block } = encounterIn(ui, path, text);
  let at = [index];
  let body = block.body;
  if (creature) {
    const c = block.body.findIndex((b) => b.kind === "block" && b.ident === "creature" && b.labels[0] === creature);
    if (c < 0) {
      throw new Error(`Creature \`${creature}\` is no longer there: it was changed in the text.`);
    }
    at = [index, c];
    body = block.body[c].body;
  }
  const i = body.findIndex((a) => a.kind === "attribute" && a.key === key);
  if (value == null || value === "") {
    return i < 0 ? null : { edit: "remove", at: [...at, i] };
  }
  if (i < 0) {
    return { edit: "add_attribute", at, key, value };
  }
  return body[i].value === value ? null : { edit: "set_value", at: [...at, i], value };
};
}

// The creatures of an encounter, as written

/** The creatures of an encounter block, as written. */
export function creaturesOf(block) {
  return block.body
    .filter((b) => b.kind === "block" && b.ident === "creature")
    .map((b) => ({
      name: b.labels[0],
      // What it is called in play, as written, if it has a name of its own
      label: (attr(b, "label")?.value ?? "").trim().replace(/^"(.*)"$/, "$1") || null,
      definition: named(attr(b, "definition")?.value, "definition"),
      entity: named(attr(b, "entity")?.value, "entity"),
      points: pointsIn(attr(b, "at")?.value),
      at: attr(b, "at")?.value ?? null,
      group: attr(b, "group")?.value === "true",
      // As written: a number, or dice in quotes, e.g. `"1d4"`
      count: (attr(b, "count")?.value ?? "").trim().replace(/^"(.*)"$/, "$1") || null,
      facing: attr(b, "facing")?.value ?? "",
    }));
}

/** The catalogue's entry of this key. */
export function entryOf(ui, key) {
  const kind = ui.kindOf.get(key);
  return kind ? ui.entriesOf.get(kind)?.find((e) => e.key === key) : null;
}

/** What a creature is called in lists: its entry's name, or its entity's. */
export function creatureLabel(ui, c) {
  if (c.definition) {
    return entryOf(ui, c.definition)?.name ?? c.definition;
  }
  if (c.entity) {
    return ui.known?.entities?.find((e) => e.key === c.entity)?.name
      ?? ui.known?.characters?.find((e) => e.key === c.entity)?.name
      ?? c.entity;
  }
  return c.name;
}

/** What an entry of the catalogue is worth, and its rating, as the game
 * system's `worth` names them: "Dread Grave · Bounty 50". */
export function worthOf(ui, e) {
  const w = ui.known?.worth;
  if (!w || !e) {
    return "";
  }
  return [
    w.rating && e.rating !== undefined ? `${w.rating_label} ${e.rating}` : null,
    e.worth !== undefined ? `${w.label} ${e.worth}` : null,
  ].filter(Boolean).join(" · ");
}

/** A fight's worth against the party's budget: "Bounty 20, of a budget
 * of Fair 40, Hard 80". */
export function worthLine(ui, worth) {
  if (!worth) {
    return null;
  }
  const budget = (worth.budget ?? []).map((t) => (t.label ? `${t.label} ${t.value}` : t.value)).join(", ");
  return h(
    "p",
    { className: "en-worth" },
    `${worth.label} ${worth.total}`,
    budget ? `, of a budget of ${budget}` : "",
    worth.error ? h("span", { className: "hint" }, ` (no budget: ${worth.error})`) : null,
  );
}

/** How many a creature makes: its `count`, one at each point, or one.
 * A count of dice is weighed at its mean, rounded half away from zero, as
 * the GM's Start dialog weighs it; a die of the game's own counts as 1. */
export function countOf(c) {
  if (c.entity) {
    return 1;
  }
  if (c.count !== null) {
    if (/^\d+$/.test(c.count)) {
      return Number(c.count);
    }
    const terms = c.count.split("+").map((t) => t.trim().match(/^(\d+)d(\d+)$/i));
    if (terms.every(Boolean)) {
      return Math.round(terms.reduce((sum, [, n, m]) => sum + (Number(n) * (Number(m) + 1)) / 2, 0));
    }
    return 1;
  }
  return Math.max(1, c.points.length);
}

/** How many a creature makes, in words: its dice, if it rolls, or its
 * number. */
export function countSaid(c) {
  return c.count !== null && !/^\d+$/.test(c.count) ? c.count : String(countOf(c));
}

/** The key of the place an encounter block is at. */
export function placeOf(block) {
  return named(attr(block, "place")?.value, "entity");
}

/** What the server says of a place. */
export function placeInfo(ui, key) {
  return ui.known?.places?.find((p) => p.key === key) ?? null;
}

/** The place's map, if it has one the builder can draw. */
export function mapOf(ui, block) {
  const map = placeInfo(ui, placeOf(block))?.map ?? null;
  return map && MapPanel.shapeOf(map.grid) ? map : null;
}

/** A name for a new creature: its key, then numbered, unused. */
function freshName(block, base) {
  const taken = new Set(creaturesOf(block).map((c) => c.name));
  let name = base;
  for (let n = 2; taken.has(name); n++) {
    name = `${base}_${n}`;
  }
  return name;
}

// Adding creatures: worked out from a block, then written to the file,
// or to the wizard's draft, which writes nothing until it is done

/** What a creature about to be added is written under: the name the GM
 * typed, as a key ("Nell" is `nell`), else the key of what it is made
 * from. The name is used once, by the next creature added. */
function namedBy(ui, key) {
  return keyOfName(ui.nameText ?? "", "creature") || key;
}

/** The creatures to add of a definition: one block for each where the
 * place has no map, else one, at free cells. */
function planMade(ui, block, key, count) {
  const map = mapOf(ui, block);
  const base = namedBy(ui, key);
  // What the GM typed is the creature's name in play too, not only its block's key
  const label = (ui.nameText ?? "").trim() || null;
  if (!map) {
    const taken = new Set(creaturesOf(block).map((c) => c.name));
    const names = [];
    for (let n = 1; names.length < count; n++) {
      const next = n === 1 ? base : `${base}_${n}`;
      if (!taken.has(next)) {
        names.push(next);
      }
    }
    return names.map((name) => ({ name, label, definition: key, points: [] }));
  }
  return [{ name: freshName(block, base), label, definition: key, points: freeCells(map, block, count, nearCells(ui, map, block)) }];
}

/** Adds creatures of a definition to the encounter, or to the wizard's draft. */
export function addMade(ui, key, count) {
  const enc = shownEnc(ui);
  if (!enc) {
    return;
  }
  const plan = planMade(ui, enc.block, key, count);
  ui.nameText = "";
  if (ui.wizard) {
    wizardChanged(ui, () => ui.wizard.creatures.push(...plan.map((p) => draftCreature(p))));
    return;
  }
  change(ui, enc.path, plan.flatMap((p) => [
    (text) => ({ edit: "add_block", at: [encounterIn(ui, enc.path, text).index], ident: "creature", labels: [p.name] }),
    setAttr(ui, p.name, "label", p.label ? Editor.hclString(p.label) : ""),
    setAttr(ui, p.name, "definition", `definition.${key}`),
    setAttr(ui, p.name, "at", p.points.length ? atText(p.points) : ""),
  ]));
}

/** Adds a creature of the scenario's own to the encounter, or to the wizard's draft. */
export function addEntity(ui, key) {
  const enc = shownEnc(ui);
  if (!enc) {
    return;
  }
  if (creaturesOf(enc.block).some((c) => c.entity === key)) {
    fail(ui, new Error(`${key} is in this encounter already: an entity is in at most one creature.`));
    return;
  }
  const map = mapOf(ui, enc.block);
  const name = freshName(enc.block, namedBy(ui, key));
  ui.nameText = "";
  // Where it already stands, if it is on the map; else beside the rest
  const token = map && ui.known?.entities?.find((e) => e.key === key)
    ? (map.tokens ?? []).find((t) => t.name === ui.known.entities.find((e) => e.key === key).name)
    : null;
  const points = token ? [token.at] : map ? freeCells(map, enc.block, 1, nearCells(ui, map, enc.block)) : [];
  if (ui.wizard) {
    wizardChanged(ui, () => ui.wizard.creatures.push(draftCreature({ name, entity: key, points })));
    return;
  }
  change(ui, enc.path, [
    (text) => ({ edit: "add_block", at: [encounterIn(ui, enc.path, text).index], ident: "creature", labels: [name] }),
    setAttr(ui, name, "entity", `entity.${key}`),
    setAttr(ui, name, "at", points.length ? atText(points) : ""),
  ]);
}

/** Takes a creature out of the encounter, or of the wizard's draft. */
export function removeCreature(ui, name) {
  if (ui.wizard) {
    wizardChanged(ui, () => {
      ui.wizard.creatures = ui.wizard.creatures.filter((c) => c.name !== name);
    });
    return;
  }
  const enc = current(ui);
  change(ui, enc.path, [
    (text) => {
      const { index, block } = encounterIn(ui, enc.path, text);
      const c = block.body.findIndex((b) => b.kind === "block" && b.ident === "creature" && b.labels[0] === name);
      return c < 0 ? null : { edit: "remove", at: [index, c] };
    },
  ]);
}

/** Sets where a creature stands, in the encounter or in the wizard's draft. */
export function setPoints(ui, c, points) {
  if (ui.wizard) {
    wizardChanged(ui, () => {
      ui.wizard.creatures.find((x) => x.name === c.name).points = points;
    });
    return;
  }
  const enc = current(ui);
  change(ui, enc.path, [setAttr(ui, c.name, "at", points.length ? atText(points) : "")]);
}

/** Sets the way a creature faces, whole degrees clockwise from north or
 * none, in the encounter or in the wizard's draft. */
export function setFacing(ui, c, facing) {
  if (ui.wizard) {
    wizardChanged(ui, () => {
      ui.wizard.creatures.find((x) => x.name === c.name).facing = facing;
    });
    return;
  }
  change(ui, current(ui).path, [setAttr(ui, c.name, "facing", facing)]);
}

/** The ways to face: the compass on a square map, a hex's six, which
 * are multiples of 60 (see `facing` in DSL.md). */
export function facings(map) {
  return map?.grid?.kind === "hex"
    ? [0, 60, 120, 180, 240, 300].map((d) => [String(d), `${d}°`])
    : [["0", "North"], ["90", "East"], ["180", "South"], ["270", "West"]];
}

/** Sets whether a creature's kind share one roll, in the encounter or in the wizard's draft. */
export function setGroup(ui, c, on) {
  if (ui.wizard) {
    wizardChanged(ui, () => {
      ui.wizard.creatures.find((x) => x.name === c.name).group = on;
    });
    return;
  }
  change(ui, current(ui).path, [setAttr(ui, c.name, "group", on ? "true" : "")]);
}

// What starts it

/** What starts an encounter, as list items. */
export function startedBy(ui, enc) {
  const listed = ui.known?.encounters?.find((e) => e.name === enc.name)?.started_by ?? [];
  if (!listed.length) {
    return [h("li", { key: "gm" }, "By the GM alone, from the turns panel.")];
  }
  return listed.map((s, i) => {
    if (s.kind === "trigger") {
      const region = s.enters ? placeInfo(ui, s.map)?.regions?.find((r) => r.name === s.enters)?.label ?? s.enters : null;
      const on = placeInfo(ui, s.map)?.name ?? s.map;
      const words = triggerWords(triggersOf(ui, enc).find((t) => t.name === s.name) ?? { name: s.name });
      return h("li", { key: i, title: `Written as trigger ${s.name}` }, region ? `When someone enters ${region} (${words}, on ${on}).` : `By a trigger on ${on} (${words}).`);
    }
    return h("li", { key: i }, `By the ${s.kind} ${s.name}.`);
  });
}

/** A map trigger, on the place's map, which starts the encounter when
 * someone enters a region: the map's file as it will be, with its path
 * and the trigger's name. `textOf` says a file's text as it is now, so
 * a file already changed in the same step is built on. Nothing is
 * written. */
export function withTrigger(ui, encounter, place, region, textOf, sees = "", said = "") {
  const { ctx } = ui;
  const map = blocksOf(ui.ctx, "map").find((m) => m.block.labels[0] === place);
  if (!map) {
    throw new Error(`The map of ${place} is not in the design's own files, so its trigger is written in the text.`);
  }
  const triggers = new Set(map.block.body.filter((b) => b.kind === "block" && b.ident === "trigger").map((b) => b.labels[0]));
  let name = `${encounter}_starts`;
  for (let n = 2; triggers.has(name); n++) {
    name = `${encounter}_starts_${n}`;
  }
  const mapIndex = (text) => elementsOf(ctx, map.path, text)
    .findIndex((b) => b.kind === "block" && b.ident === "map" && b.labels[0] === place);
  const trigger = (text) => {
    const i = mapIndex(text);
    const elements = ctx.call("structure", { path: map.path, text }).structure.elements;
    return [i, elements[i].body.findIndex((b) => b.kind === "block" && b.ident === "trigger" && b.labels[0] === name)];
  };
  let text = textOf(map.path);
  text = edited(ui, map.path, { edit: "add_block", at: [mapIndex(text)], ident: "trigger", labels: [name] }, text);
  // Named as a GM says it, so a reminder or a list does not show its key
  if (said) {
    text = edited(ui, map.path, { edit: "add_attribute", at: trigger(text), key: "label", value: Editor.hclString(said) }, text);
  }
  if (sees) {
    // Someone sees one of its creatures which is already in the scenario
    text = edited(ui, map.path, { edit: "add_attribute", at: trigger(text), key: "on", value: "\"sees\"" }, text);
    text = edited(ui, map.path, { edit: "add_attribute", at: trigger(text), key: "target", value: `entity.${sees}` }, text);
  } else {
    text = edited(ui, map.path, { edit: "add_attribute", at: trigger(text), key: "where", value: `region.${region}` }, text);
    text = edited(ui, map.path, { edit: "add_attribute", at: trigger(text), key: "on", value: "\"enter\"" }, text);
  }
  text = edited(ui, map.path, { edit: "add_block", at: trigger(text), ident: "effect", labels: ["start_encounter"] }, text);
  const [m, t] = trigger(text);
  const effects = ctx.call("structure", { path: map.path, text }).structure.elements[m].body[t].body;
  const e = effects.findIndex((b) => b.kind === "block" && b.ident === "effect");
  text = edited(ui, map.path, { edit: "add_attribute", at: [m, t, e], key: "encounter", value: `encounter.${encounter}` }, text);
  return { path: map.path, text, name };
}

/** The key a new area is written as: from its name as typed, or the
 * encounter's, never one a place of the design has a region of already. */
export function areaKey(ui, w) {
  const taken = new Set((ui.known?.places ?? []).flatMap((p) => (p.regions ?? []).map((r) => r.name)));
  const base = keyOfName(w.area.label) || `${w.key || "encounter"}_start`;
  let key = base;
  for (let n = 2; taken.has(key); n++) {
    key = `${base}_${n}`;
  }
  return key;
}

/** The key of the region which starts the encounter: one the place has, or
 * the one the GM marked. */
export const startRegion = (ui, w) => (w.region === NEW_AREA ? areaKey(ui, w) : w.region);

/** The map's file as it will be with a region of these cells added to
 * the map of `place`, hidden, as the trigger it starts is the GM's. `textOf`
 * says a file's text as it is now. Nothing is written. */
export function withArea(ui, place, key, label, cells, textOf) {
  const map = blocksOf(ui.ctx, "map").find((m) => m.block.labels[0] === place);
  if (!map) {
    throw new Error(`The map of ${place} is not in the design's own files, so its area is written in the text.`);
  }
  if (!cells.length) {
    throw new Error("Mark the area's cells on the map, in How it starts.");
  }
  const { ctx } = ui;
  const elements = (text) => ctx.call("structure", { path: map.path, text }).structure.elements;
  const mapIndex = (text) => elements(text).findIndex((b) => b.kind === "block" && b.ident === "map" && b.labels[0] === place);
  const regionAt = (text) => {
    const i = mapIndex(text);
    return [i, elements(text)[i].body.findIndex((b) => b.kind === "block" && b.ident === "region" && b.labels[0] === key)];
  };
  let text = textOf(map.path);
  text = edited(ui, map.path, { edit: "add_block", at: [mapIndex(text)], ident: "region", labels: [key] }, text);
  text = edited(ui, map.path, { edit: "add_attribute", at: regionAt(text), key: "label", value: Editor.hclString(label) }, text);
  text = edited(ui, map.path, { edit: "add_attribute", at: regionAt(text), key: "cells", value: `[${cells.map((c) => pointText(c.map(String))).join(", ")}]` }, text);
  text = edited(ui, map.path, { edit: "add_attribute", at: regionAt(text), key: "visible", value: "false" }, text);
  return { path: map.path, text };
}

/** Writes a trigger which starts the encounter when someone enters a region. */
export function addTrigger(ui, enc, region) {
  const { ctx } = ui;
  const place = placeOf(enc.block);
  const called = Editor.unquoted(attr(enc.block, "label")?.value ?? "") || triggerWords({ name: enc.name });
  try {
    const made = withTrigger(ui, enc.name, place, region, (path) => ctx.files()[path], "", `${called} starts`);
    ctx.setFile(made.path, made.text);
    tell(ui, `A trigger which starts ${called} is added to the map of ${placeInfo(ui, place)?.name ?? place}.`);
  } catch (e) {
    fail(ui, e);
  }
}

/** Adds an empty encounter, named as typed, and chooses it. */
export function make(ui) {
  const { ctx } = ui;
  // Its label as typed, and its name in the text made from it
  const typed = ui.newText.trim();
  const name = keyOfName(typed);
  if (!name) {
    fail(ui, new Error("Name it with a letter or two, e.g. The Hall of Bones."));
    return;
  }
  if (encounters(ui).some((e) => e.name === name)) {
    fail(ui, new Error(`The design has an encounter \`${name}\` already.`));
    return;
  }
  const place = ui.known?.places?.[0]?.key;
  const path = encounters(ui)[0]?.path ?? "encounters.charmrpg";
  const title = typed;
  ui.chosen = name;
  const at = (text) => [elementsOf(ctx, path, text).findIndex((b) => b.kind === "block" && b.ident === "encounter" && b.labels[0] === name)];
  try {
    let text = ctx.files()[path] ?? "";
    text = edited(ui, path, { edit: "add_block", at: [], ident: "encounter", labels: [name] }, text);
    text = edited(ui, path, { edit: "add_attribute", at: at(text), key: "label", value: Editor.hclString(title) }, text);
    if (place) {
      text = edited(ui, path, { edit: "add_attribute", at: at(text), key: "place", value: `entity.${place}` }, text);
    }
    ctx.setFile(path, text);
    ui.newText = "";
    tell(ui, "");
    draw(ui);
  } catch (e) {
    fail(ui, e);
  }
}

/** A copy of an encounter, beside it, labelled as a copy, and chosen.
 * What starts the original does not start the copy. */
export function copyEncounter(ui, enc, title) {
  const { ctx } = ui;
  let name = `${enc.name}_copy`;
  for (let n = 2; encounters(ui).some((e) => e.name === name); n++) {
    name = `${enc.name}_copy_${n}`;
  }
  const indexOf = (text, of) =>
    elementsOf(ctx, enc.path, text).findIndex(
      (b) => b.kind === "block" && b.ident === "encounter" && b.labels[0] === of,
    );
  try {
    let text = ctx.files()[enc.path] ?? "";
    text = edited(ui, enc.path, { edit: "copy", at: [indexOf(text, enc.name)], label: name }, text);
    const i = indexOf(text, name);
    const block = ctx.call("structure", { path: enc.path, text }).structure.elements[i];
    const a = block.body.findIndex((x) => x.kind === "attribute" && x.key === "label");
    const value = Editor.hclString(`${title} (copy)`);
    text = edited(ui,
      enc.path,
      a >= 0 ? { edit: "set_value", at: [i, a], value } : { edit: "add_attribute", at: [i], key: "label", value },
      text,
    );
    ctx.setFile(enc.path, text);
    ui.chosen = name;
    tell(ui, `Copied as ${title} (copy). Give it a label of its own, and a way to start it.`);
    draw(ui);
    weighSoon(ui);
  } catch (e) {
    fail(ui, e);
  }
}

/** Removes an encounter from the design once the GM has said yes. */
export async function removeEncounter(ui, enc, title) {
  const { ctx } = ui;
  if (!(await ask("It goes from the design. Undo, or going back to an earlier version, brings it back.", "Remove encounter", "Cancel", { title: `Remove ${title}?`, danger: true }))) {
    return;
  }
  ui.chosen = null;
  change(ui, enc.path, [
    (text) => {
      const elements = elementsOf(ctx, enc.path, text);
      const i = elements.findIndex((b) => b.kind === "block" && b.ident === "encounter" && b.labels[0] === enc.name);
      return i < 0 ? null : { edit: "remove", at: [i] };
    },
  ]);
}

/** Attributes as the formatter writes them: their `=` in a column. */
function aligned(pairs, indent) {
  const width = Math.max(...pairs.map(([k]) => k.length));
  return pairs.map(([k, v]) => `${indent}${k.padEnd(width)} = ${v}\n`).join("");
}

/** The `encounter` block the draft will be, as text. */
export function encounterText(w) {
  const attrs = [["label", Editor.hclString(w.title.trim())]];
  if (w.place) {
    attrs.push(["place", `entity.${w.place}`]);
  }
  for (const [key, value] of [["notes", w.notes], ["read_aloud", w.readAloud], ["treasure", w.treasure], ["rewards", w.rewardsWords]]) {
    if (value.trim()) {
      attrs.push([key, Editor.hclString(value.trim())]);
    }
  }
  let out = `encounter ${Editor.hclString(w.key)} {\n${aligned(attrs, "  ")}`;
  for (const c of w.creatures) {
    const lines = c.label && !c.entity ? [["label", Editor.hclString(c.label)]] : [];
    lines.push(c.entity ? ["entity", `entity.${c.entity}`] : ["definition", `definition.${c.definition}`]);
    if (c.points.length) {
      lines.push(["at", atText(c.points)]);
    }
    if (c.facing) {
      lines.push(["facing", c.facing]);
    }
    if (c.group) {
      lines.push(["group", "true"]);
    }
    out += `\n  creature ${Editor.hclString(c.name)} {\n${aligned(lines, "    ")}  }\n`;
  }
  return `${out}}\n`;
}

/** A file's text with the draft's `encounter` block in it, after the
 * others, and its treasure's rewards as its effects. */
export function withEncounter(ui, w, path, text) {
  let out = edited(ui, path, { edit: "set_block", at: [], text: encounterText(w) }, text);
  const rewards = ui.rewards.rewardsOf(w.items);
  if (rewards.length) {
    const index = elementsOf(ui.ctx, path, out).findLastIndex((b) => b.kind === "block" && b.ident === "encounter" && b.labels[0] === w.key);
    out = ui.rewards.writeInto(path, out, [index], rewards);
  }
  return out;
}

/** The name an encounter is written under, made from what was typed. */
export function keyOfName(typed, what = "encounter") {
  const name = typed.trim().toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
  return /^[0-9]/.test(name) ? `${what}_${name}` : name;
}

/** The map triggers which start the encounter, read from the files as
 * they are, not as last kept without errors: each `trigger` of a map
 * with a `start_encounter` effect naming it, with its file, its place
 * there, and its line. */
export function triggersOf(ui, enc) {
  const named = `encounter.${enc.name}`;
  // One with no label (made before the page gave them) is named by the
  // encounter it starts, not by its key, as the game names it
  const own = Editor.unquoted(attr(enc.block, "label")?.value ?? "");
  const starts = (x) =>
    x.kind === "block" &&
    x.ident === "trigger" &&
    x.body.some((e) => e.kind === "block" && e.ident === "effect" && e.labels[0] === "start_encounter" && attr(e, "encounter")?.value === named);
  return blocksOf(ui.ctx, "map").flatMap((m) =>
    m.block.body.flatMap((x, j) =>
      starts(x) ? [{ path: m.path, at: [m.index, j], line: x.line, name: x.labels[0] ?? "", label: Editor.unquoted(attr(x, "label")?.value ?? "") || (own ? `${own} starts` : ""), on: placeInfo(ui, m.block.labels[0])?.name ?? m.block.labels[0] }] : [],
    ),
  );
}

/** A trigger as a GM reads it: its label, or else its key in words, as the
 * game does ("Into the temple" for `into_the_temple`). */
export function triggerWords(t) {
  if (t.label) {
    return t.label;
  }
  const spaced = (t.name ?? "").replace(/_/g, " ");
  return spaced.charAt(0).toUpperCase() + spaced.slice(1);
}
