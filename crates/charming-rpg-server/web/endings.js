// The Endings tab (see The Endings tab in PAGE.md): a design's `ending`
// blocks, each shown first as its block, drawn by the workshop's blocks
// alone, and made with a form a click away: its words, and its rewards chosen from the
// procedures the game offers, each given to each character in a seat or to
// one of the scenario's own. Done writes the block, by the workshop's
// module, as one change to the file, and the design is kept and checked, so
// the tab, the Structure view and the text follow each other. An ending
// written by hand which the form could have made opens in it; one which it
// could not opens with its words alone to change.
//
// The server says what the game offers, whom a reward may be given to and
// what each ending reads back as, from a world made in memory from the
// design as last kept.

import { ask } from "./app.js";
import { Blocks } from "./blocks.js";
import { blocksOf, editedText, elementsOf, hclFiles, structureOf } from "./designtext.js";
import { Editor } from "./editor.js";
import { Conditions } from "./conditions.js";
import { Rewards } from "./rewards.js";
import { Dom, h, hbutton, hnamed, keyed, render } from "./vdom.js";

export const Endings = (() => {
  /** An ending's id from its label: the first few words, without the
   * apostrophe's `s`, within a length, e.g. `Sesk freed, the village's
   * friends` as `sesk_freed_the_villages`. */
  const WORDS = 4;
  const LONGEST = 32;
  const idOf = (text) => {
    const words = text.toLowerCase().replace(/['\u2019]/g, "").split(/[^a-z0-9]+/).filter(Boolean).slice(0, WORDS);
    while (words.length > 1 && words.join("_").length > LONGEST) {
      words.pop();
    }
    const key = words.join("_").slice(0, LONGEST);
    return /^[0-9]/.test(key) ? `ending_${key}` : key;
  };

  function view(ctx) {
    const { el, api } = ctx;
    const label = ctx.named;
    const said = el("p", { className: "said", role: "status" });
    const fail = (e) => {
      said.className = "said error";
      said.textContent = e.message ?? String(e);
    };
    // What went well is said in the workshop's toast, which does not move
    // the page; what failed stays here, by the form
    const tell = (text) => {
      said.className = "said";
      said.textContent = "";
      if (text) {
        ctx.told(text);
      }
    };

    // Rewards chosen: the part the encounter builder's treasure shares
    const rewards = Rewards.part({ ctx, api, known: () => known, read: () => read(), draw: () => draw(), tell, fail });

    // What the server says of the design: kept as last read, so a design
    // with errors keeps what it had
    let known = null;
    let knownError = null;
    let lastCheck = null;
    // The ending open: its name, or `null` for a new one, and its draft
    let chosen = null;
    let draft = null;
    // How the chosen ending is shown: as its block, first, or by the form;
    // and the blocks it is shown in, made when first shown
    let shown = "blocks";
    let blocks = null;
    // The ending Show me is to open, and the one it marks as nothing
    // reaches: its name
    let wanted = null;
    let pointed = null;

    const listPane = label(el("section", { className: "en-list" }), "Endings");
    const formPane = label(el("section", { className: "ending-form" }), "Ending");
    const root = el("div", { className: "en-view" }, said, el("div", { className: "ending-layout" }, listPane, formPane));
    root.hidden = true;

    ctx.onCheck((check) => {
      lastCheck = check;
      blocks?.checked(check);
    });

    // The design's text, through the module

    const edited = (path, edit, text) =>
      editedText(ctx, path, edit, text, "The Endings tab needs the workshop's module, which this server does not have.");
    const writtenAs = (name) => blocksOf(ctx, "ending").find((e) => e.block.labels[0] === name) ?? null;
    const attr = (block, key) => block.body.find((a) => a.kind === "attribute" && a.key === key) ?? null;
    /** The file of a rule which ends the scenario with this ending, found by
     * its blocks: an `effect "end_scenario"` with `ending = ending.<name>`,
     * however deep in a rule or a trigger. A comment naming it is not one.
     * It is what Remove goes by where the design does not load, and so has
     * no `reached_in` of the server's: the loaded design's own is better. */
    const ended = (name) => {
      const names = (elements) =>
        elements.some(
          (e) =>
            e.kind === "block" &&
            ((e.ident === "effect" && e.labels[0] === "end_scenario" && e.body.some((a) => a.kind === "attribute" && a.key === "ending" && a.value.trim() === `ending.${name}`)) ||
              names(e.body)),
        );
      return hclFiles(ctx).find((p) => names(elementsOf(ctx, p))) ?? null;
    };

    // A draft: what the form holds, until Done writes it

    /** What an ending's Likely when may say, as the game offers it. */
    const offers = () => known?.conditions ?? { who: [], seated: null };
    /** The raw reason an expression typed cannot be read, or `null` where it
     * reads (whether it says anything the design has is Check's). */
    const reasonOf = (text) => {
      if (!text.trim()) {
        return null;
      }
      try {
        edited("probe.charmrpg", { edit: "set_block", at: [], text: `ending "probe" {\n  likely = ${text.trim()}\n}\n` }, "");
        return null;
      } catch (e) {
        return String(e.message ?? e).replace(/^the block cannot be read: /, "");
      }
    };
    /** What a GM reads of a parser's reason for words which cannot be read:
     * what went wrong, and what to do. The parser's own words stay behind
     * Details. */
    const plainReason = (text, raw) => {
      const typed = text.trim();
      if (/^expected newline or eof/.test(raw)) {
        // The longest start (ending at a space) which is a whole condition
        const cuts = [...typed.matchAll(/\s+/g)].map((m) => m.index).reverse();
        const cut = cuts.find((i) => reasonOf(typed.slice(0, i)) === null);
        if (cut === undefined) {
          return /[)}\]]\s*$/.test(typed)
            ? "There is a closing bracket with no opening one. Take it away, or add the `(` it closes."
            : "Something comes after a whole condition. Join conditions with `&&` (and) or `||` (or).";
        }
        const head = typed.slice(0, cut).trim();
        const left = typed.slice(cut).trim();
        const first = left.split(/\s+/)[0];
        let todo = "Join them with `&&` (and) or `||` (or).";
        if (/^(and|or)$/i.test(first)) {
          todo = `Write \`${first.toLowerCase() === "and" ? "&&" : "||"}\` for \`${first}\`.`;
        } else if (/^[)}\]]/.test(left)) {
          todo = "That closing bracket has no opening one: take it away, or add the `(` it closes.";
        } else if (/^=($|[^=])/.test(left)) {
          todo = "To compare, write `==` (is) with two equals signs.";
        } else if (/^\{/.test(left)) {
          todo = "A `{` has no place in a condition: take it away.";
        }
        return `Charming read \`${head}\` as a whole condition, then found \`${left}\` after it. ${todo}`;
      }
      if (/this text has no closing/.test(raw) || /expected `}`, newline or identifier/.test(raw)) {
        return "A quote was opened and not closed. Add the closing \" on the same line.";
      }
      if (/expected `\)`/.test(raw)) {
        return "A bracket `(` was opened and not closed. Add the closing `)`.";
      }
      if (/^invalid expression/.test(raw)) {
        const curly = /[\u201c\u201d\u2018\u2019]/.test(typed);
        return curly
          ? "The text has curly quotes, which Charming does not read. Use plain quotes (\")."
          : "The condition stops before it is whole, or starts with something which is not a value. After an operator such as `>` or `&&` there must be a value, a name or a bracket.";
      }
      if (/^invalid traversal operator/.test(raw)) {
        return "A `.` must be followed by a name or a number, as in `entity.sesk.HP`.";
      }
      return "The words are not a condition Charming can read.";
    };
    /** What is wrong with an expression typed, as `{ plain, raw }`, or `null`
     * where it reads. */
    const unreadable = (text) => {
      const raw = reasonOf(text);
      return raw === null ? null : { plain: plainReason(text, raw), raw };
    };
    /** What is wrong with a draft's Likely when, in words, or `null`. */
    const likelyProblem = (d) =>
      d.when.written ? unreadable(d.when.text)?.plain ?? null : Conditions.problems(offers(), d.when.root);
    /** A draft's Likely when, shown as sentences where it can be. */
    const likelyOf = (text) => {
      const shape = Conditions.read(offers(), text);
      return { root: shape?.root ?? Conditions.withIds({ items: [], join: "&&" }), written: shape === null, text };
    };
    const draftOf = (e) => {
      const entry = e ? writtenAs(e.name) : null;
      const likely = entry ? attr(entry.block, "likely")?.value ?? "" : "";
      return {
        when: likelyOf(likely),
        isNew: !e,
        name: e?.name ?? null,
        why: e?.why ?? null,
        readable: !e || e.chosen != null,
        label: e?.label ?? "",
        templated: e?.templated ?? [],
        read_aloud: e?.read_aloud ?? "",
        notes: e?.notes ?? "",
        words: e?.rewards ?? "",
        items: rewards.itemsOf(e?.chosen),
      };
    };

    // Writing it

    /** The file a new ending goes in: beside the others, or `endings.charmrpg`. */
    const fileForNew = () => blocksOf(ctx, "ending")[0]?.path ?? "endings.charmrpg";

    const writeAttr = (path, name, key, value, raw = false) => {
      const text = ctx.files()[path];
      const entry = writtenAs(name);
      const a = attr(entry.block, key);
      if (value === "") {
        return a ? edited(path, { edit: "remove", at: [entry.index, entry.block.body.indexOf(a)] }, text) : text;
      }
      const quoted = raw ? value : Editor.hclString(value);
      if (!a) {
        return edited(path, { edit: "add_attribute", at: [entry.index], key, value: quoted }, text);
      }
      return a.value === quoted ? text : edited(path, { edit: "set_value", at: [entry.index, entry.block.body.indexOf(a)], value: quoted }, text);
    };

    /** The draft written into the design: its block whole, or, for one the
     * form could not have made, its words alone. */
    const write = async () => {
      const d = draft;
      const typed = d.label.trim();
      let name = d.name ?? idOf(typed);
      if (d.name === null || d.name === undefined) {
        // Numbered where another ending has the id
        const base = name;
        for (let n = 2; base && blocksOf(ctx, "ending").some((e) => e.block.labels[0] === name); n++) {
          name = `${base}_${n}`;
        }
      }
      if (!name) {
        throw new Error("Name it with a letter or two, e.g. Treasure found.");
      }
      if (d.isNew && blocksOf(ctx, "ending").some((e) => e.block.labels[0] === name)) {
        throw new Error(`The design has an ending \`${name}\` already.`);
      }
      if (!typed) {
        throw new Error("An ending needs a name.");
      }
      const unclear = likelyProblem(d);
      if (unclear) {
        // What is wrong is said beside Likely when, once
        throw new Error("Nothing was saved: Likely when needs mending first, as it says.");
      }
      if (d.readable) {
        const chosenRewards = rewards.rewardsOf(d.items);
        const words = { label: typed, read_aloud: d.read_aloud, notes: d.notes, rewards: d.words, templated: d.templated };
        if (d.when.text.trim()) {
          words.likely = d.when.text.trim();
        }
        const asked = ctx.call("ending", { name, words, rewards: chosenRewards });
        if (!asked) {
          throw new Error("The Endings tab needs the workshop's module, which this server does not have.");
        }
        if (asked.error) {
          throw new Error(asked.error);
        }
        const entry = d.isNew ? null : writtenAs(name);
        if (!d.isNew && !entry) {
          throw new Error(`Ending \`${name}\` is no longer in the design: it was changed in the text.`);
        }
        const path = entry?.path ?? fileForNew();
        const text = ctx.files()[path] ?? "";
        const next = edited(path, { edit: "set_block", at: entry ? [entry.index] : [], text: asked.text }, text);
        if (next !== text) {
          ctx.setFile(path, next);
        }
      } else {
        const entry = writtenAs(name);
        if (!entry) {
          throw new Error(`Ending \`${name}\` is no longer in the design: it was changed in the text.`);
        }
        let text = ctx.files()[entry.path];
        // Words which are templates are written as the language writes them
        const asTemplate = (key, value) => (d.templated.includes(key) ? [value.startsWith("<<") ? value : `"${value.replace(/\n/g, "\\n")}"`, true] : [value]);
        for (const [key, value, raw] of [["label", typed], ["read_aloud", ...asTemplate("read_aloud", d.read_aloud)], ["notes", ...asTemplate("notes", d.notes)], ["rewards", ...asTemplate("rewards", d.words)], ["likely", d.when.text.trim(), true]]) {
          text = writeAttr(entry.path, name, key, value, raw);
          if (text !== ctx.files()[entry.path]) {
            ctx.setFile(entry.path, text);
          }
        }
      }
      chosen = name;
      await ctx.keep();
      await read();
      draft = draftOf(known?.endings?.find((e) => e.name === name) ?? null);
      if (draft.isNew) {
        // The design has errors, so it was not read back: keep what was typed
        draft = null;
      }
      return name;
    };

    /** Done: written, kept and checked, and said. */
    const done = async () => {
      try {
        await write();
        const check = lastCheck;
        tell(check && !check.ok ? `Saved. The design has ${check.errors.length || 1} error${check.errors.length === 1 ? "" : "s"}, listed under Check.` : "Saved and checked: no errors.");
      } catch (e) {
        fail(e);
        return;
      }
      draw();
    };

    // The view

    const writeWords = async () => {
      try {
        draft.words = await rewards.wordsOf(draft.items);
        tell("");
        draw();
      } catch (e) {
        fail(e);
      }
    };

    /** The file of a rule which ends the scenario with this ending: as the
     * design loads, read afresh (`reached_in` of the Endings API, from every
     * effect the game has), or, where it does not load, found by its blocks. */
    const endedBy = async (name) => {
      await ctx.keep();
      await read();
      const e = knownError ? null : known?.endings?.find((x) => x.name === name);
      return e?.reached_in ? (e.reached_in[0] ?? null) : ended(name);
    };

    const removeEnding = async () => {
      const name = draft.name;
      // Said by its label, as the list shows it, not its id
      const removed = draft.label?.trim() || "the ending";
      const entry = writtenAs(name);
      if (!entry) {
        chosen = null;
        draft = null;
        return draw();
      }
      const by = await endedBy(name);
      const lines = [`It goes from ${entry.path}. Undo brings it back.`];
      if (by) {
        lines.unshift(`A rule ends the scenario with ${draft.label || name}, in ${by}.`);
      }
      if (!(await ask(lines, by ? "Remove it anyway" : "Take it out", "Cancel", { title: `Remove ${removed}?`, danger: true }))) {
        return;
      }
      const before = ctx.files()[entry.path];
      try {
        ctx.setFile(entry.path, edited(entry.path, { edit: "remove", at: [entry.index] }, before));
        chosen = null;
        draft = null;
        await ctx.keep();
        await read();
        // Gone from the list even if the design has errors and was not read
        known.endings = known.endings.filter((e) => e.name !== name);
        // The one way back by this tab, as the blocks' Undo is by theirs
        tell("");
        said.textContent = `Removed ${removed}. `;
        said.append(
          label(
            el("button", {
              type: "button",
              className: "ending-undo",
              onclick: async () => {
                try {
                  ctx.setFile(entry.path, before);
                  await ctx.keep();
                  await read();
                  tell(`Brought back ${removed}.`);
                } catch (e) {
                  fail(e);
                }
                draw();
              },
            }, "Undo"),
            `Undo removing ${removed}`,
          ),
        );
      } catch (e) {
        fail(e);
      }
      draw();
    };

    /** Whether nothing ends the scenario with this ending where the GM is
     * automatic: one who is a person chooses it at the table, so it says
     * nothing then. */
    const unreached = (name) => Boolean(known?.auto && known.endings?.find((e) => e.name === name && e.reached === false));

    /** What is said of an ending nothing reaches, with the way to make a
     * trigger which does. */
    const unreachedView = (name) =>
      unreached(name)
        ? h(
            "div",
            { key: "unreached", className: pointed === name ? "ending-unreached gd-marked" : "ending-unreached", role: "note" },
            h("p", { className: "hint" }, "Nothing ends the scenario with this ending, and the GM here is automatic, so it will never be read out. A trap, a door or an area can end it: make a trigger which ends the scenario with it."),
            hnamed(hbutton("Make the trigger", makeTrigger), "Make the trigger"),
          )
        : null;

    const makeTrigger = async () => {
      try {
        // As its block it is already written; as a form, Done's work first
        if (shown === "blocks") {
          await ctx.keep();
        } else {
          await write();
        }
      } catch (e) {
        fail(e);
        return;
      }
      draw();
      ctx.drawMaps(chosen ? `trigger:${chosen}` : null);
    };

    const playIt = async () => {
      try {
        await write();
      } catch (e) {
        fail(e);
        return;
      }
      draw();
      // Opens End the scenario with this ending chosen
      ctx.play(undefined, chosen ? `end:${chosen}` : "end");
    };

    const open = (e) => {
      pointed = null;
      chosen = e ? e.name : null;
      draft = draftOf(e);
      // A new one is made by the form's questions
      if (!e) {
        shown = "form";
      }
      tell("");
      draw();
    };

    /** A change made in the blocks, to the file the ending is in: kept, and
     * the list and the form read again from it. */
    const blocksEdit = (path) => (made) => {
      try {
        const text = edited(path, made, ctx.files()[path]);
        if (text !== ctx.files()[path]) {
          ctx.setFile(path, text);
        }
        tell("");
        draw();
        return true;
      } catch (e) {
        fail(e);
        return false;
      }
    };

    /** The ending as its block, drawn alone by the workshop's blocks. */
    const blocksView = (entry) => {
      blocks ??= Blocks.view({
        api,
        id: ctx.id,
        edit: (made) => {
          const now = chosen ? writtenAs(chosen) : null;
          return now ? blocksEdit(now.path)(made) : false;
        },
        goTo: (line) => {
          const now = chosen ? writtenAs(chosen) : null;
          return now && ctx.goTo?.(now.path, line);
        },
      });
      if (lastCheck) {
        blocks.checked(lastCheck);
      }
      blocks.show(structureOf(ctx, entry.path), entry.path, ctx.files()[entry.path] ?? "", [entry.index]);
      return h(Dom, { key: "blocks", node: blocks.root });
    };

    /** Blocks or Form, the two ways to an ending, and the way to it in the
     * Files tab's blocks. */
    const shownSwitch = (entry) => {
      const choice = (way, text, help) =>
        h(
          "button",
          {
            type: "button",
            className: shown === way ? "chosen" : "",
            "aria-pressed": shown === way ? "true" : "false",
            title: help,
            onclick: () => {
              shown = way;
              // The form from the ending as it is now, not as it was opened
              if (way === "form" && chosen) {
                const e = known?.endings?.find((x) => x.name === chosen);
                draft = e ? draftOf(e) : draft;
              }
              draw();
            },
          },
          text,
        );
      return h(
        "div",
        { key: "shown", className: "en-shown" },
        h(
          "div",
          { className: "en-shown-choice", role: "group", "aria-label": "Show the ending as" },
          choice("blocks", "Blocks", "As its block in its file, every field of it"),
          choice("form", "Form", "Its words, rewards and when it is likely, by a form"),
        ),
        entry && ctx.openBlocks ? hnamed(hbutton("Open in the blocks", () => ctx.openBlocks(entry.path, entry.block.line), "small"), `Open ${chosen} in the blocks`) : null,
      );
    };

    /** The ending as its block, with Play it and Remove under it. */
    const asBlocks = (entry) => {
      const title = known?.endings?.find((x) => x.name === chosen)?.label || chosen;
      return [
        h("h2", { key: "title" }, title),
        shownSwitch(entry),
        unreachedView(chosen),
        blocksView(entry),
        h(
          "div",
          { key: "buttons", className: "buttons" },
          hnamed(
            hbutton("Play it", async () => {
              await ctx.keep();
              ctx.play(undefined, `end:${chosen}`);
            }, "main"),
            "Play it",
          ),
          hnamed(hbutton("Remove", removeEnding, "ending-remove danger"), "Remove"),
        ),
        h("p", { key: "hint", className: "hint" }, "Play it keeps the design, makes a test world, and opens the End dialog in it."),
      ];
    };

    /** A field of the draft, typed in, with the form drawn again so the title follows. */
    const typedIn = (key) => (event) => {
      draft[key] = event.target.value;
      if (key === "label") {
        draw();
      }
    };

    /** Likely when: sentences chosen from what the game offers, or, for what
     * they cannot say, the expression as written (see Conditions). */
    const likelyView = (d) =>
      Conditions.view(d.when, {
        offers: offers(),
        label: "Likely when",
        draw,
        tell,
        unreadable,
        placeholder: "e.g. entity.sesk.HP > 0",
        hint: "While it is true, End the scenario offers this ending first, marked likely.",
        nothing: "Nothing chosen: no ending is offered first, and the GM chooses.",
      });

    const formView = () => {
      const d = draft;
      const title = d.label.trim() || (d.isNew ? "New ending" : d.name);
      const entry = d.isNew ? null : writtenAs(d.name);
      return [
        h("h2", { key: "title" }, title),
        entry ? shownSwitch(entry) : null,
        !d.isNew ? unreachedView(d.name) : null,
        h(
          "div",
          { key: "cols", className: "en-cols" },
          h(
            "div",
            { key: "when", className: "en-col" },
            h(
              "div",
              { key: "words", className: "en-fields" },
              h(
                "label",
                null,
                "Name",
                h("input", {
                  autocomplete: "off",
                  placeholder: "e.g. Treasure found",
                  "aria-label": "Name",
                  value: d.label,
                  oninput: typedIn("label"),
                }),
              ),
              h("label", null, "Read aloud", h("textarea", { spellcheck: true, rows: 3, "aria-label": "Read aloud", value: d.read_aloud, oninput: typedIn("read_aloud") })),
              h("label", null, "GM's notes", h("textarea", { spellcheck: true, rows: 2, "aria-label": "GM's notes", value: d.notes, oninput: typedIn("notes") })),
              likelyView(d),
            ),
          ),
          h(
            "div",
            { key: "what", className: "en-col" },
            d.readable
              ? h(
                  "div",
                  { key: "rewards" },
                  h("h3", null, "Rewards"),
                  ...rewards.view(d.items),
                )
              : h(
                  "div",
                  { key: "rewards" },
                  h("h3", null, "Rewards"),
                  h("p", { className: "hint" }, `The form cannot show this ending's rewards: ${d.why}`),
                  h("p", { className: "hint" }, "Its words can be changed here. The rest is written in the blocks."),
                  hnamed(
                    hbutton("Open in the blocks", () => {
                      const entry = writtenAs(d.name);
                      if (entry) {
                        ctx.openBlocks(entry.path, known.endings.find((e) => e.name === d.name)?.line ?? 1);
                      }
                    }),
                    "Open in the blocks",
                  ),
                ),
            h(
              "div",
              { key: "inwords", className: "en-fields" },
              h("label", null, "In words", h("textarea", { spellcheck: true, rows: 2, "aria-label": "In words", value: d.words, oninput: typedIn("words") })),
            ),
            d.readable ? hnamed(hbutton("Write it from the rewards", writeWords), "Write it from the rewards") : null,
          ),
        ),
        h(
          "div",
          { key: "buttons", className: "buttons" },
          // Done is the one filled button; Play it makes a world as well
          hnamed(hbutton("Play it", playIt), "Play it"),
          hnamed(hbutton("Done", done, "main"), "Done"),
          // Apart from the rest, as what is not undone by Done
          d.isNew ? null : hnamed(hbutton("Remove", removeEnding, "ending-remove danger"), "Remove"),
        ),
        h("p", { key: "hint", className: "hint" }, "Play it keeps the ending, makes a test world, and opens the End dialog in it."),
      ];
    };

    const draw = () => {
      if (root.hidden) {
        return;
      }
      if (knownError && !known) {
        render([h("h2", null, "Endings")], listPane);
        render(h("p", { className: "hint" }, knownError), formPane);
        return;
      }
      const all = known?.endings ?? [];
      render(
        [
          h("h2", { key: "h" }, "Endings"),
          knownError ? h("p", { key: "error", className: "hint" }, knownError) : null,
          all.length
            ? h(
                "ul",
                { key: "list", className: "en-encounters ending-list" },
                ...all.map((e) =>
                  keyed(
                    h(
                      "li",
                      { className: chosen === e.name ? "chosen" : "" },
                      h("button", { type: "button", "aria-label": `Open ${e.label}`, "aria-current": chosen === e.name ? "true" : "false", onclick: () => open(e) }, e.label),
                      e.rewards ? h("span", { className: "quiet" }, e.rewards) : null,
                      unreached(e.name) ? h("span", { className: "quiet ending-unreached-mark" }, "Nothing ends the scenario with it") : null,
                    ),
                    e.name,
                  ),
                ),
              )
            : h("p", { key: "none", className: "hint" }, "None yet. An ending is a way the scenario can end: what you read out, and the rewards it gives, such as experience or treasure."),
          hbutton("New ending", () => open(null)),
        ],
        listPane,
      );
      const entry = draft && !draft.isNew && shown === "blocks" ? writtenAs(draft.name) : null;
      render(entry ? asBlocks(entry) : draft ? formView() : h("p", { className: "hint" }, "Choose an ending, or make a new one."), formPane);
    };

    /** What the server says of the design, as last kept. */
    let reading = null;
    const read = async () => {
      if (reading) {
        await reading;
      }
      reading = (async () => {
        try {
          known = await api(`/designs/${ctx.id()}/endings`);
          knownError = null;
        } catch (e) {
          knownError = e.status === 422 ? "The design has errors: the tab shows what it last read until it has none." : e.message;
        } finally {
          reading = null;
        }
      })();
      return reading;
    };

    ctx.onKept(async () => {
      // What the blocks say of what the design's rules touch
      blocks?.kept();
      // The form's draft is not read over; the blocks' ending is, as it
      // was changed there
      const onBlocks = draft && !draft.isNew && shown === "blocks";
      if (!root.hidden && (!draft || onBlocks)) {
        await read();
        const e = onBlocks ? known?.endings?.find((x) => x.name === chosen) : null;
        if (e) {
          draft = draftOf(e);
        }
        draw();
      }
    });

    return {
      root,
      async shown() {
        root.hidden = false;
        await ctx.keep();
        await read();
        const asked = known?.endings?.find((x) => x.name === wanted) ?? null;
        if (asked) {
          wanted = null;
          chosen = asked.name;
          draft = draftOf(asked);
          pointed = asked.name;
        }
        const e = known?.endings?.find((x) => x.name === chosen) ?? null;
        if (!draft || (chosen && !e)) {
          chosen = null;
          draft = null;
        }
        // The first opens, as the Encounters tab's first does, so the form
        // fills the room and the list is not left in a narrow column beside
        // a line of words
        if (!draft && known?.endings?.length) {
          chosen = known.endings[0].name;
          draft = draftOf(known.endings[0]);
        }
        draw();
        // Once, the way to put it right brought into sight
        const note = asked ? formPane.querySelector(".ending-unreached") : null;
        if (note) {
          note.scrollIntoView({ block: "center" });
          note.querySelector("button")?.focus({ preventScroll: true });
        }
      },
      /** The ending to open when next shown, marked, for Show me. */
      want(name) {
        wanted = name;
      },
      /** The text changed in another view. */
      changed() {},
    };
  }

  return { view };
})();
