// The page's one condition editor (see Conditions as sentences in docs/page/gm-screen.md):
// a list of sentences, each of one creature or of each or any character in a
// seat, "Sesk's hit points is at most half its hit point maximum", "Sesk has
// Dead", "Sesk is in The bone cage", joined by all of them or any of them,
// and groups of them, and written as the expression the engine reads. The
// game says what may be said (its attributes and statuses by label, and the
// design's maps and regions by name, in the Endings API's `conditions`); the
// page knows no game.
//
// An expression is shown as sentences only if it is exactly what this
// writes, so reading it back and writing it again changes nothing. Any other
// is left as it is, written.
//
// A group is "all of these" or "any of these", and what is in it is joined
// the other way from what holds it, so a group is never one which could be
// said without its brackets: brackets are written only where `&&`, which
// binds tighter, would otherwise read the groups wrongly.

import { Editor } from "./editor.js";
import { h, hbutton, hnamed } from "./vdom.js";

export const Conditions = (() => {
  const NUMBER_OPS = [
    ["==", "is"],
    ["!=", "is not"],
    ["<", "is less than"],
    ["<=", "is at most"],
    [">", "is more than"],
    [">=", "is at least"],
  ];
  const SAME_OPS = [
    ["==", "is"],
    ["!=", "is not"],
  ];

  /** How a number may be scaled when it is another of the same one's: a
   * fraction of whole numbers, `times` over `over`, written `* times / over`.
   * `mul` and `div` take the number the GM says. */
  const SCALES = [
    { kind: "same", label: "the same as", times: 1, over: 1 },
    { kind: "half", label: "half of", times: 1, over: 2 },
    { kind: "third", label: "a third of", times: 1, over: 3 },
    { kind: "quarter", label: "a quarter of", times: 1, over: 4 },
    { kind: "threeq", label: "three quarters of", times: 3, over: 4 },
    { kind: "twice", label: "twice", times: 2, over: 1 },
    { kind: "mul", label: "× n", times: null, over: 1 },
    { kind: "div", label: "÷ n", times: 1, over: null },
  ];

  /** Where someone is, said as the page words it: `w:in` and `w:notin` name
   * a region, `w:on` and `w:noton` a map, `w:off` no map at all. */
  const WHERE = [
    ["w:in", "is in", "regions"],
    ["w:notin", "is not in", "regions"],
    ["w:on", "is on", "maps"],
    ["w:noton", "is not on", "maps"],
    ["w:off", "is on no map", null],
  ];
  /** What stands in a select before anything is chosen. */
  const CHOOSE = "Choose what is said";

  const other = (join) => (join === "&&" ? "||" : "&&");
  const isGroup = (node) => Array.isArray(node.items);

  /** The words an attribute's comparison may use. */
  const opsOf = (attribute) => (attribute?.kind === "number" ? NUMBER_OPS : SAME_OPS);

  /** What a clause speaks of: `e:key`, `all` or `any`. */
  const subjectOf = (offers, who) => {
    if (who === "all" || who === "any") {
      return offers.seated ?? null;
    }
    return offers.who.find((w) => `e:${w.key}` === who) ?? null;
  };

  /** The choices of who, the seats first, then each of the scenario's own. */
  const whoOptions = (offers) => [
    ...(offers.seated
      ? [
          { value: "all", label: "Every character in a seat" },
          { value: "any", label: "Any character in a seat" },
        ]
      : []),
    ...offers.who.map((w) => ({ value: `e:${w.key}`, label: w.name })),
  ];

  /** The places a where-sentence may name: its regions, or its maps. */
  const placesOf = (offers, test) => {
    const of = WHERE.find(([name]) => name === test)?.[2];
    return of ? offers[of] ?? [] : [];
  };

  /** The choices of what a subject may be said of, as the game words them,
   * and then where it is. */
  const whatOptions = (offers, subject) => [
    ...(subject?.attributes ?? []).map((x) => ({ value: `a:${x.name}`, label: x.label })),
    ...(subject?.statuses ?? []).flatMap((x) => [
      { value: `s:${x.name}`, label: `has ${x.label}` },
      { value: `n:${x.name}`, label: `does not have ${x.label}` },
    ]),
    ...(subject
      ? WHERE.filter(([, , of]) => (of ? (offers[of] ?? []).length : (offers.maps ?? []).length)).map(([test, label]) => ({ value: test, label }))
      : []),
  ];

  /** The choices whose words hold what was typed, as its words in any
   * order, without regard to capitals; the one chosen stays. */
  const filtered = (options, typed, chosen) => {
    const words = (typed ?? "").toLowerCase().split(/\s+/).filter(Boolean);
    if (!words.length) {
      return options;
    }
    return options.filter((x) => x.value === chosen || words.every((w) => x.label.toLowerCase().includes(w)));
  };

  /** A clause whose who is as it is and which says nothing yet: it is not
   * written, and not an error, until the GM has chosen what. */
  const blank = (who) => ({ who, test: "", op: "==", value: "", vs: "", scale: "same", times: "2" });

  /** A new clause, of the first who there is, saying nothing yet. */
  const fresh = (offers) => {
    const first = offers.who[0] ? `e:${offers.who[0].key}` : offers.seated ? "all" : null;
    return first ? blank(first) : null;
  };

  /** A clause saying what the subject's `test` is, with the first of what
   * it may be compared with. */
  const choose = (offers, clause, test) => {
    const subject = subjectOf(offers, clause.who);
    const next = blank(clause.who);
    next.test = test;
    if (test.startsWith("a:")) {
      const a = subject?.attributes.find((x) => `a:${x.name}` === test);
      next.op = opsOf(a)[0][0];
      next.value = a?.kind === "bool" ? "true" : a?.kind === "number" ? "0" : a?.options?.[0] ?? "";
    } else if (test.startsWith("w:")) {
      next.value = placesOf(offers, test)[0]?.key ?? "";
    }
    return next;
  };

  /** A clause whose who is as it is, saying the first thing it may: where it
   * was chosen, the first attribute, else the first status. */
  const reset = (clause, offers) => {
    const subject = subjectOf(offers, clause.who);
    const a = subject?.attributes[0];
    if (a) {
      return choose(offers, clause, `a:${a.name}`);
    }
    const s = subject?.statuses[0];
    return s ? { ...blank(clause.who), test: `s:${s.name}` } : blank(clause.who);
  };

  /** A clause which says the first thing of the first who, for an example. */
  const first = (offers) => {
    const made = fresh(offers);
    return made && reset(made, offers);
  };

  /** The attribute a clause's test names, if it names one. */
  const attributeOf = (offers, clause) => {
    const subject = subjectOf(offers, clause.who);
    return clause.test.startsWith("a:") ? subject?.attributes.find((a) => `a:${a.name}` === clause.test) ?? null : null;
  };

  /** The other number attributes a number may be compared with. */
  const comparable = (offers, clause) => {
    const a = attributeOf(offers, clause);
    if (a?.kind !== "number") {
      return [];
    }
    return (subjectOf(offers, clause.who)?.attributes ?? []).filter((x) => x.kind === "number" && x.name !== a.name);
  };

  const scaleOf = (clause) => SCALES.find((s) => s.kind === clause.scale) ?? SCALES[0];
  /** The fraction a clause scales by, `[times, over]`. */
  const fraction = (clause) => {
    const s = scaleOf(clause);
    return [s.times ?? Number(clause.times), s.over ?? Number(clause.times)];
  };
  /** The words which say what a scale does to a number, where it rounds. */
  const rounding = (clause) => {
    const over = fraction(clause)[1];
    return clause.vs && over > 0 && 1000 % over !== 0
      ? "Divided to three decimal places, half away from zero: a third of 10 is 3.333, and what is compared is that."
      : null;
  };

  /** What is wrong with a clause, in words, or `null`. A clause which says
   * nothing yet is not wrong. */
  const problem = (offers, clause) => {
    if (clause.test === "") {
      return null;
    }
    const subject = subjectOf(offers, clause.who);
    if (!subject) {
      return "Choose who is spoken of.";
    }
    if (clause.test.startsWith("w:")) {
      const of = WHERE.find(([name]) => name === clause.test);
      if (!of) {
        return "Choose what is said.";
      }
      if (of[2] && !placesOf(offers, clause.test).some((p) => p.key === clause.value)) {
        return of[2] === "maps" ? "Choose a map." : "Choose an area.";
      }
      return null;
    }
    const a = attributeOf(offers, clause);
    if (clause.test.startsWith("a:") && !a) {
      return "Choose what is said.";
    }
    if (a?.kind === "number" && clause.vs) {
      if (!comparable(offers, clause).some((x) => `a:${x.name}` === clause.vs)) {
        return `Choose what ${a.label.toLowerCase()} is compared with.`;
      }
      const s = scaleOf(clause);
      if ((s.times === null || s.over === null) && !/^[1-9]\d*$/.test(clause.times.trim())) {
        return "Say how many times as a whole number, above 0.";
      }
      return null;
    }
    if (a?.kind === "number" && !/^-?\d+$/.test(clause.value.trim())) {
      return `${a.label} needs a whole number.`;
    }
    if (a?.kind === "text" && clause.value.trim() === "") {
      return `Say what ${a.label.toLowerCase()} is.`;
    }
    if (a?.kind === "text" && /["\\]/.test(clause.value)) {
      return `${a.label} cannot have quotes or backslashes in it.`;
    }
    return null;
  };

  /** What is wrong with the first clause of a tree which is wrong, or `null`. */
  const problems = (offers, node) => {
    if (!isGroup(node)) {
      return problem(offers, node);
    }
    for (const item of node.items) {
      const bad = problems(offers, item);
      if (bad) {
        return bad;
      }
    }
    return null;
  };

  /** Every clause of a tree, as written down it. */
  const clausesOf = (node) => (isGroup(node) ? node.items.flatMap(clausesOf) : [node]);

  /** What follows a number which is scaled, as ` * 3 / 4`. */
  const suffix = (clause) => {
    const [times, over] = fraction(clause);
    return `${times !== 1 ? ` * ${times}` : ""}${over !== 1 ? ` / ${over}` : ""}`;
  };

  /** One clause as the expression it is, with the thing it speaks of
   * written `of`, or `null` while it says nothing. */
  const clauseText = (offers, clause, of) => {
    if (clause.test === "") {
      return null;
    }
    if (clause.test.startsWith("s:")) {
      return `${clause.op === "!=" ? "!" : ""}has_status(${of}, status.${clause.test.slice(2)})`;
    }
    switch (clause.test) {
      case "w:in":
        return `contains(regions_at(${of}), region.${clause.value})`;
      case "w:notin":
        return `!contains(regions_at(${of}), region.${clause.value})`;
      case "w:on":
        return `${of}.map == entity.${clause.value}`;
      case "w:noton":
        return `${of}.map != entity.${clause.value}`;
      case "w:off":
        return `${of}.map == null`;
      default:
    }
    const a = attributeOf(offers, clause);
    if (a?.kind === "number" && clause.vs) {
      return `${of}.${clause.test.slice(2)} ${clause.op} ${of}.${clause.vs.slice(2)}${suffix(clause)}`;
    }
    const value = a?.kind === "number" ? String(Number(clause.value.trim())) : a?.kind === "bool" ? clause.value : Editor.hclString(clause.value.trim());
    return `${of}.${clause.test.slice(2)} ${clause.op} ${value}`;
  };

  const clauseWritten = (offers, clause) => {
    const of = clause.who === "all" || clause.who === "any" ? "c" : `entity.${clause.who.slice(2)}`;
    const text = clauseText(offers, clause, of);
    return text && (of === "c" ? `${clause.who}([for c in seated() : ${text}])` : text);
  };

  /** A group as `{ text, op }`: what it writes, and the operator which holds
   * it together (`null` for one thing alone, or nothing). Brackets go round
   * a group only where it is `||` inside `&&`. */
  const groupText = (offers, group, join) => {
    const parts = group.items
      .map((item) => (isGroup(item) ? groupText(offers, item, other(join)) : { text: clauseWritten(offers, item), op: null }))
      .filter((x) => x.text);
    if (parts.length < 2) {
      return parts[0] ?? { text: "", op: null };
    }
    return {
      text: parts.map((x) => (x.op === "||" && join === "&&" ? `(${x.text})` : x.text)).join(` ${join} `),
      op: join,
    };
  };

  /** The expression a tree is, its clauses and groups joined by `&&` or `||`. */
  const write = (offers, root) => groupText(offers, root, root.join).text;

  const COMPARISON = /^(entity\.[a-z0-9_]+|c)\.([A-Za-z0-9_]+) (==|!=|<=|>=|<|>) (.+)$/;
  const STATUS = /^(!?)has_status\((entity\.[a-z0-9_]+|c), status\.([a-z0-9_]+)\)$/;
  const SEATED = /^(all|any)\(\[for c in seated\(\) : (.+)\]\)$/;
  const IN_REGION = /^(!?)contains\(regions_at\((entity\.[a-z0-9_]+|c)\), region\.([a-z0-9_]+)\)$/;
  const ON_MAP = /^(entity\.[a-z0-9_]+|c)\.map (==|!=) (?:entity\.([a-z0-9_]+)|(null))$/;
  const SCALED = /^(entity\.[a-z0-9_]+|c)\.([A-Za-z0-9_]+)(?: \* (\d+))?(?: \/ (\d+))?$/;

  /** What a number is scaled by, as a clause's `scale` and `times`, or `null`
   * for a scale the editor does not say. */
  const scaleFrom = (times, over) => {
    const t = times === undefined ? null : Number(times);
    const o = over === undefined ? null : Number(over);
    const exact = SCALES.find((s) => s.kind !== "mul" && s.kind !== "div" && s.times === (t ?? 1) && s.over === (o ?? 1));
    if (exact) {
      return { scale: exact.kind, times: "2" };
    }
    if (o === null && t !== null) {
      return { scale: "mul", times: String(t) };
    }
    if (t === null && o !== null) {
      return { scale: "div", times: String(o) };
    }
    return null;
  };

  /** One piece of an expression as a clause the offers can show, or `null`. */
  const clauseOf = (offers, piece) => {
    let who = null;
    let inner = piece;
    const seated = SEATED.exec(piece);
    if (seated) {
      who = seated[1];
      inner = seated[2];
    }
    const subjectFor = (of) => {
      if (!of || (who && of !== "c") || (!who && of === "c")) {
        return null;
      }
      who ??= `e:${of.slice(7)}`;
      return subjectOf(offers, who);
    };
    const region = IN_REGION.exec(inner);
    if (region) {
      if (!subjectFor(region[2]) || !(offers.regions ?? []).some((r) => r.key === region[3])) {
        return null;
      }
      return { ...blank(who), test: region[1] ? "w:notin" : "w:in", value: region[3] };
    }
    const map = ON_MAP.exec(inner);
    if (map) {
      if (!subjectFor(map[1])) {
        return null;
      }
      if (map[4]) {
        return map[2] === "==" ? { ...blank(who), test: "w:off" } : null;
      }
      if (!(offers.maps ?? []).some((m) => m.key === map[3])) {
        return null;
      }
      return { ...blank(who), test: map[2] === "==" ? "w:on" : "w:noton", value: map[3] };
    }
    const status = STATUS.exec(inner);
    const compared = status ? null : COMPARISON.exec(inner);
    const subject = subjectFor((status ?? compared)?.[status ? 2 : 1]);
    if (!subject) {
      return null;
    }
    if (status) {
      if (!subject.statuses.some((s) => s.name === status[3])) {
        return null;
      }
      return { ...blank(who), test: `s:${status[3]}`, op: status[1] ? "!=" : "==" };
    }
    const a = subject.attributes.find((x) => x.name === compared[2]);
    if (!a || !opsOf(a).some(([op]) => op === compared[3])) {
      return null;
    }
    let value = compared[4];
    const clause = { ...blank(who), test: `a:${a.name}`, op: compared[3] };
    if (a.kind === "number") {
      const scaled = SCALED.exec(value);
      if (scaled) {
        // Another of its own numbers, scaled or not
        const [, of, name, times, over] = scaled;
        const scale = scaleFrom(times, over);
        if (!scale || of !== compared[1] || !subject.attributes.some((x) => x.kind === "number" && x.name === name && name !== a.name)) {
          return null;
        }
        return { ...clause, vs: `a:${name}`, ...scale };
      }
      if (!/^-?\d+$/.test(value)) {
        return null;
      }
    } else if (a.kind === "bool") {
      if (value !== "true" && value !== "false") {
        return null;
      }
    } else {
      const quoted = /^"([^"\\]*)"$/.exec(value);
      if (!quoted || quoted[1] !== quoted[1].trim() || quoted[1] === "") {
        return null;
      }
      value = quoted[1];
    }
    return { ...clause, value };
  };

  /** Where `text` has `sep` outside any bracket or quote. */
  const splitTop = (text, sep) => {
    const parts = [];
    let depth = 0;
    let quoted = false;
    let from = 0;
    for (let i = 0; i < text.length; i += 1) {
      const c = text[i];
      if (quoted) {
        if (c === "\\") {
          i += 1;
        } else if (c === '"') {
          quoted = false;
        }
      } else if (c === '"') {
        quoted = true;
      } else if (c === "(" || c === "[" || c === "{") {
        depth += 1;
      } else if (c === ")" || c === "]" || c === "}") {
        depth -= 1;
      } else if (depth === 0 && text.startsWith(sep, i)) {
        parts.push(text.slice(from, i));
        from = i + sep.length;
        i = from - 1;
      }
    }
    parts.push(text.slice(from));
    return parts;
  };

  /** Whether a bracket opened at the start closes at the very end. */
  const wrapped = (text) => {
    if (!text.startsWith("(") || !text.endsWith(")")) {
      return false;
    }
    let depth = 0;
    let quoted = false;
    for (let i = 0; i < text.length; i += 1) {
      const c = text[i];
      if (quoted) {
        if (c === "\\") {
          i += 1;
        } else if (c === '"') {
          quoted = false;
        }
      } else if (c === '"') {
        quoted = true;
      } else if (c === "(") {
        depth += 1;
      } else if (c === ")") {
        depth -= 1;
        if (depth === 0) {
          return i === text.length - 1;
        }
      }
    }
    return false;
  };

  /** A piece of text as clauses and groups, `&&` binding tighter than `||`,
   * or `null` if a piece is not one the offers can say. A group is given
   * with its `join`; the editor drops it, as what it holds is joined the
   * other way from what holds it. */
  const parse = (offers, text, join) => {
    const said = text.trim();
    const parts = splitTop(said, ` ${join} `);
    if (parts.length > 1) {
      const items = parts.map((p) => (join === "||" ? parse(offers, p, "&&") : atom(offers, p)));
      return items.some((x) => !x) ? null : { items, join };
    }
    return join === "||" ? parse(offers, said, "&&") : atom(offers, said);
  };

  const atom = (offers, piece) => {
    if (wrapped(piece)) {
      return parse(offers, piece.slice(1, -1), "||");
    }
    return clauseOf(offers, piece);
  };

  /** A parsed group as the editor holds it, `null` if one holds another
   * joined the same way, which the writer would not bracket. */
  const shaped = (node, join) => {
    if (!isGroup(node)) {
      return node;
    }
    if (node.join !== join) {
      return null;
    }
    const items = node.items.map((x) => shaped(x, other(join)));
    return items.some((x) => !x) ? null : { items };
  };

  let made = 0;
  /** A group of the clauses the tree holds, with ids. */
  const withIds = (node) => {
    node.id ??= `cond-${(made += 1)}`;
    if (isGroup(node)) {
      node.items.forEach(withIds);
    }
    return node;
  };

  /** The expression as `{ root }`, a group with its `join`, or `null` if it
   * is not exactly what the editor writes. An empty one is no clauses. */
  const read = (offers, text) => {
    const said = text.trim();
    if (said === "") {
      return { root: withIds({ items: [], join: "&&" }) };
    }
    const parsed = parse(offers, said, "||");
    if (!parsed) {
      return null;
    }
    const root = isGroup(parsed) ? { items: parsed.items, join: parsed.join } : { items: [parsed], join: "&&" };
    const items = root.items.map((x) => shaped(x, other(root.join)));
    if (items.some((x) => !x)) {
      return null;
    }
    root.items = items;
    return write(offers, root) === said ? { root: withIds(root) } : null;
  };

  /** A condition in words and as written, for the first of what the game
   * offers, or `null` where it offers nothing to say it of. */
  const example = (offers) => {
    const c = first(offers);
    const subject = c && subjectOf(offers, c.who);
    if (!subject) {
      return null;
    }
    const a = attributeOf(offers, c);
    const who = c.who === "all" ? "every character in a seat" : c.who === "any" ? "any character in a seat" : subject.name;
    const root = { items: [c], join: "&&" };
    if (a?.kind === "number") {
      c.op = ">=";
      c.value = "1";
      return { words: `${who}: ${a.label} is at least 1`, written: write(offers, root) };
    }
    if (a) {
      const op = opsOf(a).find(([x]) => x === c.op)?.[1] ?? "is";
      const value = c.value === "true" ? "yes" : c.value === "false" ? "no" : c.value;
      return { words: `${who}: ${a.label} ${op}${value ? ` ${value}` : ""}`, written: write(offers, root) };
    }
    const s = subject.statuses[0];
    return s ? { words: `${who} has ${s.label}`, written: write(offers, root) } : null;
  };

  /** Above this many choices of who or what, a box narrows them. */
  const FILTER_FROM = 8;

  /** The editor, drawn: `state` holds `root` (a group with its `join`),
   * `written` (the expression is typed, not chosen) and `text` (what it
   * writes, or what is typed); `env` says how to draw again and how to read
   * typed words:
   * `{ offers, label, draw, tell, unreadable, hint, placeholder }`.
   * `label` names the group, as "Likely when", and the words which say what
   * the condition is for follow it in `hint`. */
  const view = (state, env) => {
    const { offers, label, draw } = env;
    const changed = () => {
      state.text = write(offers, state.root);
      draw();
    };
    const canChoose = Boolean(offers.who.length || offers.seated);
    if (state.written || !canChoose) {
      const bad = env.unreadable(state.text);
      const sample = example(offers);
      return h(
        "div",
        { className: "en-likely", role: "group", "aria-label": label },
        h("span", { className: "en-likely-head" }, label),
        h("input", {
          autocomplete: "off",
          spellcheck: false,
          placeholder: env.placeholder ?? "e.g. entity.sesk.HP > 0",
          "aria-label": `${label}, as written`,
          "aria-invalid": bad ? "true" : "false",
          value: state.text,
          oninput: (event) => {
            state.text = event.target.value;
            env.tell("");
            draw();
          },
        }),
        bad
          ? h(
              "div",
              { className: "said error", role: "alert" },
              h("p", {}, `Charming cannot read this condition. ${bad.plain}`),
              h("details", {}, h("summary", {}, "Details"), h("p", { className: "en-raw" }, bad.raw)),
            )
          : null,
        h(
          "p",
          { className: "hint" },
          `${canChoose ? "Written as an expression, which the choices cannot show." : "A condition on the world, written as an expression."} ${env.hint}${
            sample ? ` In this game, "${sample.words}" is written ${sample.written}.` : ""
          }`,
        ),
        canChoose
          ? hnamed(
              hbutton("Choose instead", () => {
                const shape = read(offers, state.text);
                state.root = shape?.root ?? withIds({ items: [], join: "&&" });
                state.written = false;
                state.text = shape ? state.text : "";
                env.tell("");
                draw();
              }),
              `Choose ${label} instead`,
            )
          : null,
      );
    }
    // Numbers for the words which say which clause or group
    let clauseNo = 0;
    let groupNo = 0;
    /** A box to type in, narrowing the choices beside it as it is typed. */
    const filterBox = (c, field, name, placeholder) =>
      h("input", {
        key: `${c.id}-${field}`,
        className: "en-filter",
        type: "search",
        autocomplete: "off",
        spellcheck: false,
        size: 10,
        placeholder,
        "aria-label": name,
        value: c[field] ?? "",
        oninput: (event) => {
          c[field] = event.target.value;
          draw();
        },
      });
    const clauseRow = (c, items, i) => {
      clauseNo += 1;
      const named = `Condition ${clauseNo}`;
      const subject = subjectOf(offers, c.who);
      const a = attributeOf(offers, c);
      const isStatus = c.test.startsWith("s:");
      const where = WHERE.find(([name]) => name === c.test);
      const what = isStatus ? `${c.op === "!=" ? "n" : "s"}:${c.test.slice(2)}` : c.test;
      const bad = problem(offers, c);
      const whoAll = whoOptions(offers);
      const whoShown = filtered(whoAll, c.whoFilter, c.who);
      const whatAll = whatOptions(offers, subject);
      const whatShown = filtered(whatAll, c.whatFilter, what);
      const others = comparable(offers, c);
      const scale = scaleOf(c);
      const note = rounding(c);
      const literal = (event) => ((c.value = event.target.value), changed());
      return h(
        "li",
        { key: c.id, className: "en-condition" },
        h(
          "select",
          {
            "aria-label": `${named} who`,
            value: c.who,
            onchange: (event) => {
              Object.assign(c, c.test === "" ? blank(event.target.value) : reset({ who: event.target.value }, offers), { whatFilter: "" });
              changed();
            },
          },
          ...whoShown.map((x) => h("option", { key: x.value, value: x.value }, x.label)),
        ),
        h(
          "select",
          {
            "aria-label": `${named} what`,
            value: what,
            onchange: (event) => {
              const picked = event.target.value;
              if (picked.startsWith("s:") || picked.startsWith("n:")) {
                Object.assign(c, blank(c.who), { test: `s:${picked.slice(2)}`, op: picked[0] === "n" ? "!=" : "==" });
              } else {
                Object.assign(c, choose(offers, c, picked));
              }
              changed();
            },
          },
          c.test === "" ? h("option", { key: "", value: "", disabled: true }, CHOOSE) : null,
          ...whatShown.map((x) => h("option", { key: x.value, value: x.value }, x.label)),
        ),
        a
          ? h(
              "select",
              {
                "aria-label": `${named} comparison`,
                value: c.op,
                onchange: (event) => {
                  c.op = event.target.value;
                  changed();
                },
              },
              ...opsOf(a).map(([op, words]) => h("option", { key: op, value: op }, words)),
            )
          : null,
        a && c.vs
          ? h(
              "select",
              {
                "aria-label": `${named} scale`,
                value: c.scale,
                onchange: (event) => ((c.scale = event.target.value), changed()),
              },
              ...SCALES.map((s) => h("option", { key: s.kind, value: s.kind }, s.label)),
            )
          : null,
        a && c.vs && (scale.times === null || scale.over === null)
          ? h("input", {
              autocomplete: "off",
              "aria-label": `${named} scaled by`,
              inputMode: "numeric",
              size: 3,
              value: c.times,
              oninput: (event) => ((c.times = event.target.value), changed()),
            })
          : null,
        others.length
          ? h(
              "select",
              {
                "aria-label": `${named} compared with`,
                value: c.vs,
                onchange: (event) => ((c.vs = event.target.value), changed()),
              },
              h("option", { value: "" }, "a number"),
              ...others.map((x) => h("option", { key: x.name, value: `a:${x.name}` }, `its ${x.label}`)),
            )
          : null,
        a?.kind === "bool"
          ? h(
              "select",
              { "aria-label": `${named} value`, value: c.value, onchange: literal },
              h("option", { value: "true" }, "yes"),
              h("option", { value: "false" }, "no"),
            )
          : a?.options?.length
            ? h(
                "select",
                { "aria-label": `${named} value`, value: c.value, onchange: literal },
                ...a.options.map((x) => h("option", { key: x, value: x }, x)),
              )
            : a && !c.vs
              ? h("input", {
                  autocomplete: "off",
                  list: a.seen?.length ? `en-seen-${c.id}` : undefined,
                  "aria-label": `${named} value`,
                  inputMode: a.kind === "number" ? "numeric" : "text",
                  size: 8,
                  value: c.value,
                  oninput: literal,
                })
              : null,
        where?.[2]
          ? h(
              "select",
              { "aria-label": `${named} value`, value: c.value, onchange: literal },
              ...placesOf(offers, c.test).map((p) => h("option", { key: p.key, value: p.key }, p.name)),
            )
          : null,
        a?.seen?.length && !a.options?.length ? h("datalist", { id: `en-seen-${c.id}` }, ...a.seen.map((x) => h("option", { key: x, value: x }))) : null,
        hnamed(
          hbutton("Remove", () => {
            items.splice(i, 1);
            changed();
          }),
          `Remove condition ${clauseNo}`,
        ),
        // In the sentence's row, after its Remove, as the other actions are
        whoAll.length > FILTER_FROM || whatAll.length > FILTER_FROM
          ? h(
              "div",
              { className: "en-filters" },
              whoAll.length > FILTER_FROM ? filterBox(c, "whoFilter", `Filter who, ${named.toLowerCase()}`, "Filter who") : null,
              whatAll.length > FILTER_FROM ? filterBox(c, "whatFilter", `Filter what, ${named.toLowerCase()}`, "Filter what") : null,
            )
          : null,
        note ? h("span", { className: "hint cond-rounding" }, note) : null,
        bad ? h("span", { className: "said error", role: "alert" }, bad) : null,
      );
    };
    const adders = (group, name) => {
      const add = (node) => {
        group.items.push(withIds(node));
        changed();
      };
      return h(
        "div",
        { className: "cond-adders" },
        hnamed(
          hbutton("Add a condition", () => {
            const made = fresh(offers);
            if (made) {
              add(made);
            }
          }),
          name ? `Add a condition to ${name}` : "Add a condition",
        ),
        hnamed(
          hbutton("Add a group", () => add({ items: [] })),
          name ? `Add a group to ${name}` : "Add a group",
        ),
      );
    };
    /** The items of a group, as a list. */
    const list = (group, join) =>
      h(
        "ul",
        { className: "en-conditions" },
        ...group.items.map((item, i) => {
          if (!isGroup(item)) {
            return clauseRow(item, group.items, i);
          }
          groupNo += 1;
          const name = `Group ${groupNo}`;
          const inner = other(join);
          return h(
            "li",
            { key: item.id, className: "cond-group", role: "group", "aria-label": name },
            h(
              "div",
              { className: "cond-group-head" },
              h("strong", null, item.items.length > 1 ? (inner === "&&" ? "All of these are true" : "Any of these is true") : name),
              hnamed(
                hbutton("Remove", () => {
                  group.items.splice(i, 1);
                  changed();
                }),
                `Remove ${name.toLowerCase()}`,
              ),
            ),
            item.items.length ? list(item, inner) : h("p", { className: "hint" }, "Nothing in this group yet."),
            adders(item, name.toLowerCase()),
          );
        }),
      );
    const root = state.root;
    return h(
      "div",
      { className: "en-likely", role: "group", "aria-label": label },
      h("span", { className: "en-likely-head" }, label),
      root.items.length > 1
        ? h(
            "select",
            {
              "aria-label": "How many must be true",
              value: root.join,
              onchange: (event) => ((root.join = event.target.value), changed()),
            },
            h("option", { value: "&&" }, "All of these are true"),
            h("option", { value: "||" }, "Any of these is true"),
          )
        : null,
      root.items.length ? list(root, root.join) : h("p", { className: "hint" }, env.nothing),
      adders(root, ""),
      state.text ? h("p", { className: "hint" }, "Written as ", h("code", null, state.text)) : null,
      h("p", { className: "hint" }, env.hint),
      hnamed(
        hbutton("Write it as an expression", () => {
          state.written = true;
          draw();
        }),
        `Write ${label} as an expression`,
      ),
    );
  };

  return { opsOf, subjectOf, whoOptions, whatOptions, filtered, fresh, blank, reset, attributeOf, problem, problems, write, read, example, view, withIds, clausesOf, SCALES };
})();
