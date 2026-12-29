// The check's errors and warnings, said as a GM reads them (see The check's
// words in PAGE.md): one rule, used by the Check panel, the scenario's
// blocks and the guide's Test it. The loader's message is kept whole, and
// is behind Details; what is shown has no backticks, says a key as the name
// the design gives it where the design's files say one, and says its place
// in words, with a link to it.
import { h } from "./vdom.js";

export const Problems = (() => {
  /** The name each key in the design is given, by what it is: `name`, or
   * else `label`, of the first block of that kind and key. `kind` is the
   * block's, as a message says it: `entity.gate`, `map.cellar`. */
  function namesIn(files) {
    const names = new Map();
    const header = /^(\s*)([a-z_]+)\s+"([^"]+)"\s*\{\s*$/;
    for (const text of Object.values(files ?? {})) {
      if (typeof text !== "string") {
        continue;
      }
      const lines = text.split("\n");
      lines.forEach((line, i) => {
        const found = header.exec(line);
        if (!found) {
          return;
        }
        const [, indent, kind, key] = found;
        let named = null;
        for (let j = i + 1; j < lines.length; j++) {
          const inner = lines[j];
          if (inner.startsWith(`${indent}}`) && !inner.startsWith(`${indent} `)) {
            break;
          }
          const own = new RegExp(`^${indent}  (name|label)\\s*=\\s*"([^"]*)"\\s*$`).exec(inner);
          if (own && (own[1] === "name" || !named)) {
            named = own[2];
            if (own[1] === "name") {
              break;
            }
          }
        }
        if (named && !names.has(`${kind}.${key}`)) {
          names.set(`${kind}.${key}`, named);
        }
      });
    }
    return names;
  }

  /** A message with its backticks taken out: a key such as `entity.gate`
   * said as the name the design gives it, or as the key alone; anything
   * else as the words it is. A sentence, as the loader's are not always. */
  function sentence(message, names) {
    let text = String(message ?? "").replace(/`([^`]*)`/g, (_, inside) => {
      const kind = /^([a-z_]+)\.([A-Za-z0-9_]+)$/.exec(inside);
      if (kind) {
        return names.get(inside) ?? kind[2];
      }
      return inside;
    });
    text = text.trim();
    if (!text) {
      return text;
    }
    text = text[0].toUpperCase() + text.slice(1);
    return /[.!?)"]$/.test(text) ? text : `${text}.`;
  }

  /** What the loader's messages say, by their kind, as a GM is told what to
   * do (see The check's words in PAGE.md): each rule is a pattern for the
   * message, not its whole text, and gives the sentence, with where Show me
   * goes: the guide's `step` it is put right in, and the `field` there to
   * mark; or, with `block` and no step, the block at fault, and the `field`
   * of it (the message's to say, or always the same). A message no rule
   * matches is said as it is, as a sentence. */
  const KEY_WORDS = {
    name: "name",
    label: "name",
    columns: "number of columns",
    rows: "number of rows",
    scale: "scale",
    on: "moment, `on`",
    where: "area, `where`",
    at: "place, `at`",
    to: "destination, `to`",
    text: "text",
    points: "corners, `points`",
    target: "target",
    action: "action",
    kind: "kind",
    cells: "cells",
  };
  const RULES = [
    {
      kind: "hex orientation",
      match: /^a hex map needs `orientation`/,
      words: () => "Your map needs its hexes' orientation: choose flat or pointy in Places.",
      step: "places",
      field: "orientation",
    },
    {
      kind: "map key",
      match: /^a map needs `(columns|rows|scale|name)`/,
      words: (m) => `Your map needs its ${KEY_WORDS[m[1]]}: say it in Places, or in the map's block.`,
      step: "places",
      field: "size",
      key: (m) => m[1],
    },
    {
      kind: "map without a grid",
      match: /needs a map with positions|a trigger needs a map with positions/,
      words: () => "A map needs a grid for anything to stand on it: choose Square or Hex for its map in Places.",
      step: "places",
      field: "grid",
    },
    {
      kind: "kind of map",
      match: /^unknown kind of map, `([^`]*)`/,
      words: () => "The game has no such kind of place: choose one it has in Places.",
      step: "places",
      field: "kind",
    },
    {
      kind: "entity without a kind",
      match: /needs one of `type`, `definition` or `choices`/,
      words: (m, what) => `${what} needs to say what it is: give it a definition from the game in its block, or make them from a recipe.`,
      block: true,
      field: "definition",
    },
    {
      kind: "ending nothing reaches",
      match: /^ending `([a-z0-9_]+)` is never reached/,
      words: (m, what, names) => `${names.get(`ending.${m[1]}`) ?? m[1]} is never reached: nothing ends the scenario with it, and the GM is automatic, so no one will choose it. Make a trigger which ends the scenario with it, in the Endings tab.`,
      step: "ending",
      field: "trigger",
      key: (m) => m[1],
    },
    {
      kind: "ending without a label",
      match: /^ending .*needs `label`/,
      words: () => "An ending needs its name: say it in the ending's block.",
      // The block, not the step: the Endings tab cannot read a design which
      // does not load
      block: true,
      field: "label",
    },
    {
      kind: "something missing",
      match: /^(.+?) needs `(name|label|on|where|at|to|text|points|target|action|kind|cells)`/,
      words: (m, what) => `${what} needs its ${KEY_WORDS[m[2]].replace(/, `.*`$/, "")}: add it in its block.`,
      block: true,
      field: (m) => m[2],
    },
  ];

  /** The rule for a problem, with its sentence, or null. */
  function explain(problem, names) {
    const message = String(problem.message ?? "");
    for (const rule of RULES) {
      const m = rule.match.exec(message);
      if (m) {
        const lead = /^(.+?) needs\b/.exec(message);
        const what = lead ? sentence(lead[1], names).replace(/\.$/, "") : "It";
        const field = typeof rule.field === "function" ? rule.field(m) : rule.field;
        return { kind: rule.kind, words: rule.words(m, what, names), step: rule.step ?? null, field: field ?? null, block: rule.block ?? false, key: rule.key?.(m) ?? null };
      }
    }
    return null;
  }

  /** Where a problem is, in words: "in scenario.charmrpg, line 5". */
  function placeOf(problem) {
    if (!problem.file) {
      return "";
    }
    return problem.line ? `in ${problem.file}, line ${problem.line}` : `in ${problem.file}`;
  }

  /** One problem as the nodes of a list item. `files` are the design's
   * (to know a place can be gone to and what things are called) and `goTo`
   * goes to a file and line. `place` false leaves the place out, where the
   * problem is shown at its block. `show` is Show me: told the rule's step,
   * field and key, and the problem's file, line and message. A rule of a
   * block has it only where the file is the design's, at a line, and so
   * does every rule where `guided` is false, as in house rules, which have
   * no guide. */
  function say(problem, { files, goTo, show = null, guided = true, names = namesIn(files), place = true }) {
    const rule = explain(problem, names);
    const words = rule ? rule.words : sentence(problem.message, names);
    const where = place ? placeOf(problem) : "";
    const own = problem.file && files?.[problem.file] !== undefined && goTo;
    const raw = `${problem.file ? `${problem.file}${problem.line ? `:${problem.line}` : ""}: ` : ""}${problem.message ?? ""}`;
    return [
      where ? (own ? h("button", { type: "button", className: "problem-place", onclick: () => goTo(problem.file, problem.line) }, where) : h("span", { className: "problem-place" }, where)) : null,
      where ? ": " : null,
      h("span", { className: "problem-words" }, words),
      problem.help && !rule ? h("span", { className: "hint" }, ` ${sentence(problem.help, names)}`) : null,
      show && ((rule?.step && guided) || ((rule?.step || rule?.block) && own && problem.line))
        ? h("button", { type: "button", className: "small problem-show", onclick: () => show({ step: rule.step, field: rule.field, key: rule.key, file: problem.file, line: problem.line, message: problem.message }) }, "Show me")
        : null,
      raw.trim() && raw.trim() !== words ? h("details", { className: "problem-raw" }, h("summary", null, "Details"), h("code", null, raw)) : null,
    ];
  }

  return { namesIn, sentence, explain, placeOf, say };
})();
