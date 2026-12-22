// New encounter, a step at a time (see The encounter wizard in
// docs/page/gm-screen.md).
import { ask } from "./app.js";
import { Editor } from "./editor.js";
import { drawMap, markArea, pointProblems, seeable } from "./encountermap.js";
import { Weighed, catalogue, creatureList, draw, field, focusOnMount, howManyField, partyForm, shownKept, weighSoon } from "./encounters.js";
import { NEW_AREA, areaKey, atText, countSaid, creatureLabel, creaturesOf, encounterText, encounters, fail, keyOfName, mapOf, placeInfo, plain, pointText, startRegion, tell, withArea, withEncounter, withTrigger } from "./encountertext.js";
import { MapPanel } from "./map.js";
import { h, hbutton, hnamed, keyed } from "./vdom.js";

// The encounter wizard (see The encounter wizard in docs/page/gm-screen.md): a new
// encounter made a step at a time, from this builder's own parts. What
// is chosen is a draft in memory, shaped as the structure of the block
// is, so the catalogue, the map, the difficulty and the creature list
// read it as they read an encounter of the design. Nothing is written
// until Done, which writes the block, and its trigger, together.

const STEPS = ["What it is", "Where", "Who", "Where they stand", "What the GM has", "How it starts", "Done"];

/** A creature of the wizard's draft. */
export function draftCreature({ name, label = null, definition = null, entity = null, points = [] }) {
  return {
  name,
  label,
  definition,
  entity,
  points,
  at: null,
  group: false,
  facing: "",
};
}

/** The draft as a block of the structure, as `creaturesOf` and the map read it. */
export function draftEnc(ui) {
  const attribute = (key, value) => ({ kind: "attribute", key, value });
  const body = ui.wizard.place ? [attribute("place", `entity.${ui.wizard.place}`)] : [];
  for (const c of ui.wizard.creatures) {
    body.push({
      kind: "block",
      ident: "creature",
      labels: [c.name],
      body: [
        ...(c.label && !c.entity ? [attribute("label", Editor.hclString(c.label))] : []),
        attribute(c.entity ? "entity" : "definition", c.entity ? `entity.${c.entity}` : `definition.${c.definition}`),
        ...(c.points.length ? [attribute("at", atText(c.points))] : []),
        ...(c.facing ? [attribute("facing", c.facing)] : []),
        ...(c.group ? [attribute("group", "true")] : []),
      ],
    });
  }
  return { path: null, name: ui.wizard.key, block: { kind: "block", ident: "encounter", labels: [ui.wizard.key], body } };
}

/** The wizard's own change: made to the draft, then drawn and weighed again. */
export function wizardChanged(ui, change) {
  change();
  tell(ui, "");
  draw(ui);
  weighSoon(ui);
}

/** Opens the wizard with a draft, named as typed. */
export function openWizard(ui, typed = "") {
  ui.wizard = {
    step: 0,
    title: typed.trim(),
    key: keyOfName(typed),
    place: ui.known?.places?.[0]?.key ?? "",
    creatures: [],
    notes: "",
    readAloud: "",
    treasure: "",
    // Give the treasure: its rewards chosen, and their words
    items: [],
    rewardsWords: "",
    starts: "gm",
    region: "",
    // An area marked on its map, written with it if Area says it is new
    area: { label: "", cells: [] },
    sees: "",
  };
  ui.placing = null;
  ui.newText = "";
  tell(ui, "");
  draw(ui);
  weighSoon(ui);
}

/** Whether the draft may be dropped: asked of the GM if it holds anything,
 * as another encounter chosen, or another begun, would throw it away. */
export async function mayDrop(ui) {
  const w = ui.wizard;
  if (!w || !(w.creatures.length || w.notes || w.readAloud || w.treasure || w.items.length || w.rewardsWords)) {
    return true;
  }
  return ask("The encounter being made is not written yet, and goes if you leave it.", "Throw it away", "Keep making it", { title: `Throw away ${w.title.trim() || "the new encounter"}?`, danger: true });
}

/** Closes the wizard, and drops its draft. */
function leaveWizard(ui) {
  ui.wizard = null;
  ui.placing = null;
  tell(ui, "");
  draw(ui);
}

/** What is wrong with the name: it must make a key no encounter has. */
function nameProblem(ui, w) {
  if (!w.key) {
    return "Name it with a letter or two, e.g. The Hall of Bones.";
  }
  if (encounters(ui).some((e) => e.name === w.key)) {
    return `The design has an encounter \`${w.key}\` already.`;
  }
  return null;
}

/** Goes to a step of the wizard, once the first has a name that will do. */
function goStep(ui, to) {
  if (to > 0 && ui.wizard.step === 0) {
    const problem = nameProblem(ui, ui.wizard);
    if (problem) {
      fail(ui, new Error(problem));
      return;
    }
  }
  ui.wizard.step = Math.max(0, Math.min(STEPS.length - 1, to));
  ui.placing = null;
  tell(ui, "");
  draw(ui);
  weighSoon(ui);
}

/** Done: the block, and its trigger, written as one change. Both texts
 * are worked out before either is kept, so a failure writes nothing.
 * A trigger on a map in another file is a second file changed, with
 * its own undo. */
async function finish(ui) {
  const { ctx } = ui;
  const w = ui.wizard;
  // The treasure's words, for its button, from its rewards where none were typed
  if (w.items.length && !w.rewardsWords.trim()) {
    w.rewardsWords = await ui.rewards.wordsOf(w.items).catch(() => "");
    if (ui.wizard !== w) {
      // Cancelled while the server answered
      return;
    }
  }
  try {
    const problem = nameProblem(ui, w);
    if (problem) {
      throw new Error(problem);
    }
    if (!w.creatures.length) {
      throw new Error("Add at least one creature, in Who.");
    }
    const path = encounters(ui)[0]?.path ?? "encounters.charmrpg";
    const files = new Map();
    files.set(path, withEncounter(ui, w, path, ctx.files()[path] ?? ""));
    let trigger = null;
    if (w.starts === "enter" && w.region === NEW_AREA) {
      const marked = withArea(ui, w.place, areaKey(ui, w), w.area.label.trim() || `${w.title.trim()} starts`, w.area.cells, (p) => files.get(p) ?? ctx.files()[p]);
      files.set(marked.path, marked.text);
    }
    if (w.starts === "enter" || w.starts === "sees") {
      trigger = withTrigger(ui, w.key, w.place, startRegion(ui, w), (p) => files.get(p) ?? ctx.files()[p], w.starts === "sees" ? w.sees : "", `${w.title.trim()} starts`);
      files.set(trigger.path, trigger.text);
    }
    for (const [p, text] of files) {
      if (text !== ctx.files()[p]) {
        ctx.setFile(p, text);
      }
    }
    ui.chosen = w.key;
    ui.wizard = null;
    // Made by the builder's questions, it is built on in the builder
    ui.shown = "builder";
    shownKept(ctx, "builder");
    ui.placing = null;
    tell(ui, trigger ? `${w.title.trim()} is made, with a trigger on its place's map which starts it.` : `${w.title.trim()} is made.`);
    draw(ui);
    weighSoon(ui);
  } catch (e) {
    fail(ui, e);
  }
}

/** The wizard: its steps, the current one, and its buttons. */
export function drawWizard(ui) {
  const w = ui.wizard;
  const enc = draftEnc(ui);
  const map = mapOf(ui, enc.block);
  const regions = placeInfo(ui, w.place)?.regions ?? [];
  const canMark = Boolean(map && MapPanel.shapeOf(map.grid).cells().length);
  if (w.starts === "enter" && !(w.region === NEW_AREA && canMark) && !regions.some((r) => r.name === w.region)) {
    w.region = regions[0]?.name ?? (canMark ? NEW_AREA : "");
  }
  // Someone seen who is no longer in it, or no fog of sight: the GM alone
  const seen = seeable(ui, w, enc);
  if (w.starts === "sees" && !seen.some((c) => c.entity === w.sees)) {
    w.sees = seen[0]?.entity ?? "";
    if (!w.sees) {
      w.starts = "gm";
    }
  }
  return [
    h("h2", { key: "title" }, w.title.trim() || "A new encounter"),
    // The steps down the side, as the guide's are (see .gd-layout)
    h(
      "div",
      { key: "layout", className: "en-layout" },
      h(
        "div",
        { className: "en-steps" },
        h(
          "ol",
          null,
          ...STEPS.map((name, i) =>
            h(
              "li",
              { key: name },
              h("button", { type: "button", "aria-label": `Step ${i + 1}: ${name}`, "aria-current": w.step === i ? "step" : "false", onclick: () => goStep(ui, i) }, `${i + 1}. ${name}`),
            ),
          ),
        ),
      ),
      h(
        "div",
        { className: "en-main" },
        // Each step is its own, so what one holds is not carried to the next
        h("div", { key: `step-${w.step}`, className: "en-step" }, ...wizardStep(ui, w, enc, map, regions)),
        h(
          "div",
          { key: "buttons", className: "buttons" },
          w.step > 0 ? hbutton("Back", () => goStep(ui, w.step - 1)) : null,
          w.step < STEPS.length - 1 ? hbutton("Next", () => goStep(ui, w.step + 1), "main") : hbutton("Done", () => finish(ui), "main"),
          hbutton("Cancel", () => leaveWizard(ui)),
        ),
        h("p", { key: "hint", className: "hint" }, "Nothing is written until Done."),
      ),
    ),
  ];
}

/** The descriptions of the wizard's current step. */
function wizardStep(ui, w, enc, map, regions) {
  if (w.step === 0) {
    return wizardWhat(ui, w);
  }
  if (w.step === 1) {
    return wizardWhere(ui, w);
  }
  if (w.step === 2) {
    return wizardWho(ui, enc);
  }
  if (w.step === 3) {
    return wizardStands(ui, enc, map);
  }
  if (w.step === 4) {
    return wizardGm(ui, w);
  }
  if (w.step === 5) {
    return wizardStarts(ui, w, regions, map);
  }
  return wizardDone(ui, w, regions);
}

/** The step which names it. */
function wizardWhat(ui, w) {
  return [
    h("p", null, "What is this fight called?"),
    h(
      "label",
      null,
      "What it is",
      h("input", {
        autocomplete: "off",
        placeholder: "e.g. The Hall of Bones",
        "aria-label": "What it is",
        value: w.title,
        // The step is drawn with its first field in hand
        ref: focusOnMount,
        oninput: (event) => {
          w.title = event.target.value;
          w.key = keyOfName(event.target.value);
          draw(ui);
        },
        onkeydown: (event) => {
          if (event.key === "Enter") {
            event.preventDefault();
            goStep(ui, 1);
          }
        },
      }),
    ),
    // The key is for a designer: out of a GM's first sight, a click away
    w.key ? h("details", { className: "hint en-key" }, h("summary", null, "Its key"), `It is written as encounter \`${w.key}\`.`) : null,
  ];
}

/** The step which chooses its place. */
function wizardWhere(ui, w) {
  return [
    h("p", null, "Where does it happen?"),
    h(
      "label",
      null,
      "Place",
      h(
        "select",
        {
          "aria-label": "Place",
          value: w.place,
          onchange: (event) =>
            wizardChanged(ui, () => {
              w.place = event.target.value;
              w.region = "";
              w.area.cells = [];
              // Their points belonged to the last place's map
              for (const c of w.creatures) {
                c.points = [];
              }
            }),
        },
        h("option", { value: "" }, "None"),
        ...(ui.known?.places ?? []).map((p) => h("option", { key: p.key, value: p.key }, p.name)),
      ),
    ),
    ui.known?.places?.length ? null : h("p", { className: "hint" }, "The design has no places yet: a place is a map, or an entity, in the scenario."),
  ];
}

/** The step which chooses who is in it, with how hard it is and the catalogue. */
function wizardWho(ui, enc) {
  return [
    h("p", null, "Who is in it? Add each kind of creature, and how many."),
    creatureList(ui, enc, null),
    h("h3", null, "How hard it is"),
    partyForm(ui),
    h(Weighed, { ui }),
    h("h3", null, "Add creatures"),
    howManyField(ui),
    catalogue(ui),
  ];
}

/** The step which says where they stand, on the place's map. */
function wizardStands(ui, enc, map) {
  const problems = map ? pointProblems(ui, enc, map) : [];
  return [
    h("p", null, map ? "Where do they stand? Click a creature's button, then a cell, or leave them where the map has room." : "This place has no map, so its creatures stand nowhere in particular."),
    creatureList(ui, enc, map),
    map ? drawMap(ui, enc, map) : null,
    problems.length ? h("ul", { className: "ws-problems en-placed" }, ...problems.map((p, i) => h("li", { key: i, className: "warning" }, p))) : null,
  ];
}

/** The step which gathers what the GM has for it. */
function wizardGm(ui, w) {
  return [
    h("p", null, "What does the GM have? All of it may be left empty."),
    field(ui, "Read aloud", w.readAloud, (v) => { w.readAloud = v; }, { multiline: true, live: true, placeholder: "What the players hear as it starts" }),
    field(ui, "Notes", w.notes, (v) => { w.notes = v; }, { multiline: true, live: true }),
    field(ui, "Treasure", w.treasure, (v) => { w.treasure = v; }, { multiline: true, live: true, placeholder: "What there is to find once it is over" }),
    h(
      "div",
      { key: "give", className: "en-treasure" },
      h("h3", null, "Give the treasure"),
      h("p", { className: "hint" }, "What Give the treasure gives, through the game's rules, in one press as the fight ends. With none, the GM gives it by hand."),
      ...ui.rewards.view(w.items),
      h("div", { className: "en-treasure-words" }, field(ui, "In words", w.rewardsWords, (v) => { w.rewardsWords = v; }, { live: true, placeholder: "e.g. 40 gold, a lucky charm" })),
      w.items.length
        ? hnamed(
            hbutton("Write it from the rewards", async () => {
              try {
                w.rewardsWords = await ui.rewards.wordsOf(w.items);
                tell(ui, "");
                draw(ui);
              } catch (e) {
                fail(ui, e);
              }
            }),
            "Write it from the rewards",
          )
        : null,
    ),
  ];
}

/** The step which says how it starts. */
function wizardStarts(ui, w, regions, map) {
  const seen = seeable(ui, w, draftEnc(ui));
  // An area can be marked on the place's own map, cell by cell, where it
  // has cells to mark
  const canMark = Boolean(map && MapPanel.shapeOf(map.grid).cells().length);
  const marking = w.starts === "enter" && w.region === NEW_AREA && canMark;
  const radio = (value, disabled, aria) =>
    h("input", { type: "radio", name: "en-starts", checked: w.starts === value, disabled, "aria-label": aria, onchange: () => wizardChanged(ui, () => { w.starts = value; }) });
  return [
    h("p", { key: "ask" }, "How does it start?"),
    h(
      "label",
      { key: "gm", className: "en-choice" },
      radio("gm", false, "By the GM alone"),
      " By the GM alone, from the turns panel. Started in a fight, they join it: so creatures who arrive part-way are an encounter of their own, which the GM starts then",
    ),
    h("label", { key: "enter", className: "en-choice" }, radio("enter", !regions.length && !canMark, "When someone enters an area"), " When someone enters an area of its place"),
    w.starts === "enter"
      ? h(
          "label",
          { key: "area", className: "en-choice-field" },
          "Area",
          h(
            "select",
            { "aria-label": "Area", value: w.region, onchange: (event) => wizardChanged(ui, () => { w.region = event.target.value; }) },
            ...regions.map((r) => h("option", { key: r.name, value: r.name }, r.label)),
            canMark ? h("option", { key: NEW_AREA, value: NEW_AREA }, "A new area, marked on the map") : null,
          ),
        )
      : null,
    marking
      ? h(
          "label",
          { key: "area-name", className: "en-choice-field" },
          "Name of the area",
          h("input", {
            autocomplete: "off",
            placeholder: `e.g. ${w.title.trim() || "The hall"} starts`,
            "aria-label": "Name of the area",
            value: w.area.label,
            oninput: (event) => { w.area.label = event.target.value; },
          }),
        )
      : null,
    marking ? keyed(markArea(ui, w, map), "mark") : null,
    h("label", { key: "sees", className: "en-choice" }, radio("sees", !seen.length, "When someone sees them"), " When someone sees one of them who is already in the scenario"),
    w.starts === "sees"
      ? h(
          "label",
          { key: "who", className: "en-choice-field" },
          "Who is seen",
          h(
            "select",
            { "aria-label": "Who is seen", value: w.sees, onchange: (event) => { w.sees = event.target.value; } },
            ...seen.map((c) => h("option", { key: c.entity, value: c.entity }, creatureLabel(ui, c))),
          ),
        )
      : null,
    regions.length || canMark ? null : h("p", { key: "no-areas", className: "hint" }, "Its place has no areas, and its map cannot be marked here: paint one with the Areas tool of Draw the maps, or write a region on its map."),
    seen.length ? null : h("p", { key: "no-sight", className: "hint" }, "Someone sees them needs the place's fog set to Sight (the Fog tool of Draw the maps) and one of them already in the scenario, such as someone met in the cast step, added in Who."),
  ];
}

/** The draft's block as Done writes it, or, while a reward is not whole,
 * as far as it goes and what is wanting. */
function previewOf(ui, w) {
  try {
    return withEncounter(ui, w, "preview.charmrpg", "");
  } catch (e) {
    return `${encounterText(w)}\n# ${plain(e.message ?? e)}\n`;
  }
}

/** The last step: what the draft makes, in words and as text. */
function wizardDone(ui, w, regions) {
  const { ctx } = ui;
  let trigger = null;
  let triggerError = null;
  if (w.starts === "enter" || w.starts === "sees") {
    try {
      const files = new Map();
      if (w.starts === "enter" && w.region === NEW_AREA) {
        const marked = withArea(ui, w.place, areaKey(ui, w), w.area.label.trim() || `${w.title.trim()} starts`, w.area.cells, (p) => ctx.files()[p]);
        files.set(marked.path, marked.text);
      }
      trigger = withTrigger(ui, w.key || "encounter", w.place, startRegion(ui, w), (p) => files.get(p) ?? ctx.files()[p], w.starts === "sees" ? w.sees : "", `${w.title.trim()} starts`);
    } catch (e) {
      triggerError = plain(e.message);
    }
  }
  // What it makes in words, first, as a recipe says it, and the text
  // folded under it (a review found this step HCL alone)
  const who = creaturesOf(draftEnc(ui).block).map((c) => (c.entity ? creatureLabel(ui, c) : `${creatureLabel(ui, c)} × ${countSaid(c)}`));
  const where = placeInfo(ui, w.place)?.name ?? w.place;
  const area = w.region === NEW_AREA ? w.area.label.trim() || `${w.title.trim()} starts` : regions.find((r) => r.name === w.region)?.label ?? w.region;
  const seenName = creaturesOf(draftEnc(ui).block).filter((c) => c.entity && c.entity === w.sees).map((c) => creatureLabel(ui, c))[0] ?? w.sees;
  const has = [["notes", w.notes], ["words to read aloud", w.readAloud], ["treasure", w.treasure]].filter(([, v]) => v.trim()).map(([k]) => k);
  if (w.items.length) {
    has.push("its treasure to give in one press");
  }
  return [
    h(
      "p",
      { key: "words", className: "en-words" },
      `${w.title.trim() || "The encounter"}${where ? `, at ${where}` : ""}, with ${who.length ? who.join(", ") : "nobody yet"}. `,
      w.starts === "enter" ? `It starts when someone enters ${area}.` : w.starts === "sees" ? `It starts when someone sees ${seenName}.` : "The GM starts it, from the turns panel.",
      has.length ? ` The GM has ${has.join(", ").replace(/, ([^,]*)$/, " and $1")} for it.` : "",
    ),
    h("p", { key: "done", className: "hint" }, "Done makes it, as one change."),
    h(
      "details",
      { key: "text", className: "en-text" },
      h("summary", null, "The text it writes"),
      h("pre", { key: "block", className: "en-preview" }, previewOf(ui, w)),
      w.starts === "enter" && w.region === NEW_AREA
        ? h("pre", { key: "area", className: "en-preview" }, `region "${areaKey(ui, w)}" {\n  label   = ${Editor.hclString(area)}\n  cells   = ${`[${w.area.cells.map((c) => pointText(c.map(String))).join(", ")}]`}\n  visible = false\n}\n`)
        : null,
      w.starts === "enter"
        ? h("pre", { key: "trigger", className: "en-preview" }, triggerError ?? `trigger "${trigger.name}" {\n  label = ${Editor.hclString(`${w.title.trim()} starts`)}\n  where = region.${startRegion(ui, w)}\n  on    = "enter"\n\n  effect "start_encounter" {\n    encounter = encounter.${w.key}\n  }\n}\n`)
        : w.starts === "sees"
          ? h("pre", { key: "trigger", className: "en-preview" }, triggerError ?? `trigger "${trigger.name}" {\n  label  = ${Editor.hclString(`${w.title.trim()} starts`)}\n  on     = "sees"\n  target = entity.${w.sees}\n\n  effect "start_encounter" {\n    encounter = encounter.${w.key}\n  }\n}\n`)
          : null,
      trigger ? h("p", { key: "goes", className: "hint" }, `The trigger goes on the map of ${where}, in ${trigger.path}.`) : null,
    ),
  ];
}
