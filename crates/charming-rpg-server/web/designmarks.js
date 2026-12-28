// Who and what is on a design's map, drawn to be read beside its walls (see
// Drawing a design's maps in docs/page/gm-screen.md): the creatures of the
// encounters at that place, where they start, as the design's text says
// (marked as the encounter builder marks them), and the cells of the map's
// triggers (marked as a world's map shows its GM).
import { blocksOf } from "./designtext.js";
import { Editor } from "./editor.js";
import { creatureMark, markNumber } from "./encountermap.js";
import { loadKinds } from "./encounters.js";
import { attr, creatureLabel, creaturesOf, placeOf, triggerWords } from "./encountertext.js";
import { MapPanel } from "./map.js";
import { triggerMark } from "./mapoverlay.js";

/** Each creature, with points, of each encounter at the place `key`: it, its
 * place in its encounter's list, and what the encounter is called. */
export function encounterCreatures(ctx, key) {
  return blocksOf(ctx, "encounter")
    .filter(({ block }) => placeOf(block) === key)
    .flatMap(({ block }) => {
      const encounter = Editor.unquoted(attr(block, "label")?.value ?? "") || triggerWords({ name: block.labels[0] });
      return creaturesOf(block)
        .map((creature, n) => ({ creature, n, encounter }))
        .filter(({ creature }) => creature.points.length);
    });
}

/** What the design's creatures are called, as the encounter builder reads it
 * (what `creatureLabel` takes); none for a game with no Encounters. */
export async function creatureNames(ctx) {
  const ui = { api: ctx.api, ctx, entriesOf: new Map(), kindInfo: new Map(), kindOf: new Map() };
  ui.known = MapPanel.points(await ctx.api(`/designs/${ctx.id()}/encounters`));
  await loadKinds(ui);
  return ui;
}

/** The marks, as elements of the drawing over the map, the triggers' first.
 * Each is named by all that is marked on its cell, so what one covers is
 * said too. Off the map, a point or a cell is not drawn. */
export function placeMarks(shape, creatures, triggers, names) {
  const cellKey = (at) => `${Number(at[0])},${Number(at[1])}`;
  const onMap = (at) => {
    const { x, y } = shape.centre(at);
    return shape.at(x, y) != null;
  };
  const said = new Map();
  const say = (key, line) => said.set(key, [...(said.get(key) ?? []), line]);
  for (const t of triggers) {
    const line = `Trigger: ${t.note ? `${t.label}: ${t.note}` : t.label}`;
    new Set([...t.cells, ...(t.pin ? [t.pin] : [])].map(cellKey)).forEach((key) => say(key, line));
  }
  const standing = creatures.flatMap(({ creature, n, encounter }) =>
    creature.points.map((at, i) => {
      const called = creature.label ?? creatureLabel(names ?? { kindOf: new Map(), entriesOf: new Map() }, creature);
      const number = markNumber(creature, n, i);
      return { at, number, line: `${called} ${number} at ${at[0]}, ${at[1]}, in ${encounter}` };
    }).filter((mark) => onMap(mark.at)));
  standing.forEach((mark) => say(cellKey(mark.at), mark.line));
  const nameOf = (at) => said.get(cellKey(at)).join("\n");
  const named = (element, at) => {
    element.querySelector("title")?.remove();
    element.append(Object.assign(document.createElementNS(element.namespaceURI, "title"), { textContent: nameOf(at) }));
    return element;
  };
  const marked = triggers.flatMap((t) => {
    const cells = t.cells.filter(onMap);
    const pin = t.pin && onMap(t.pin) ? t.pin : null;
    const parts = triggerMark({ ...t, cells, pin }, shape);
    return parts.map((part, i) => named(part, i < cells.length ? cells[i] : pin));
  });
  const r = shape.unitWidth * 0.38;
  const taken = new Set();
  const circles = standing.map((mark) => {
    // One on another's cell hides it, so two numbers are not read as one
    const over = taken.has(cellKey(mark.at)) ? " dd-over" : "";
    taken.add(cellKey(mark.at));
    const element = creatureMark(shape.centre(mark.at), r, mark.number, nameOf(mark.at), { class: `en-point dd-creature${over}` });
    element.style.setProperty("--en-text", `${(shape.unitWidth * 0.34).toFixed(2)}px`);
    return element;
  });
  return [...marked, ...circles];
}
