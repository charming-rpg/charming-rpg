// Rewards chosen, not written: the part of a form which makes an ending's
// rewards (see Endings in the workshop in docs/page/gm-screen.md) and an encounter's
// treasure (see The builder's treasure in docs/page/gm-screen.md), each one of the
// procedures the game offers, with a field for each of its values, given to
// each character in a seat or to one of the scenario's own. One part, used
// by both, so an encounter's treasure is chosen as an ending's rewards are.
//
// The server says what the game offers and whom a reward may be given to,
// `{ offers, to, definitions }`, as the Endings API's and the Encounters
// API's `rewards` give them (see docs/API.md). The part knows nothing of
// where the rewards are written: its host writes them.

import { blocksOf, editedText, elementsOf } from "./designtext.js";
import { Editor } from "./editor.js";
import { paramField, valueOf } from "./entities.js";
import { Dom, h, hbutton, hnamed } from "./vdom.js";

export const Rewards = (() => {
  /** `Sesk freed, the village's friends` as `sesk_freed_the_village_s_friends`. */
  const keyOf = (text) => {
    const key = text.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
    return /^[0-9]/.test(key) ? `ending_${key}` : key;
  };

  /** A value the engine holds, as a reward gives it. */
  const given = (value) => {
    switch (value.kind) {
      case "number":
        return { kind: "number", value: String(value.value) };
      case "bool":
        return { kind: "bool", value: value.value };
      case "block":
        return { kind: "definition", value: value.name };
      default:
        return { kind: "text", value: String(value.value) };
    }
  };

  /** A value a reward gives, as the engine holds it, among a parameter's options. */
  const held = (param, value) => {
    switch (value.kind) {
      case "number":
        return valueOf("Number", value.value);
      case "bool":
        return { kind: "bool", value: value.value };
      case "definition":
        return (param.options ?? []).find((o) => o.kind === "block" && o.name === value.value) ?? null;
      default:
        return valueOf("String", value.value);
    }
  };

  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);

  /** A value given, as the language writes it, as `Reward::hcl` in
   * `charming_rpg_dsl::chosen` writes it. */
  const givenText = (value) => {
    switch (value.kind) {
      case "number":
        return String(value.value);
      case "bool":
        return value.value ? "true" : "false";
      case "definition":
        return `definition.${value.value}`;
      default:
        return Editor.hclString(String(value.value));
    }
  };

  /** A reward's `effect` block's attributes, in the order `Reward::hcl`
   * writes them: whom it is given to first, then its values. */
  const effectLines = (reward) => {
    const lines = [];
    if (reward.to) {
      if (reward.to.whom.kind === "seated") {
        lines.push(["for_each", "seated()"], [reward.to.param, "each"]);
      } else {
        lines.push([reward.to.param, `entity.${reward.to.whom.value}`]);
      }
    }
    return [...lines, ...reward.values.map((v) => [v.name, givenText(v.value)])];
  };

  /**
   * The part, for a host which writes what it makes:
   * * `ctx`: the workshop's, for the design's files, its module and keeping
   * * `api`: the page's
   * * `known()`: what the server says the game offers, `{ offers, to, definitions }`
   * * `read()`: reads it again, after New... or New item... writes to the design
   * * `draw()`, `tell(text)`, `fail(error)`: draws the host again, says what went well, says an error
   */
  function part({ ctx, api, known, read, draw, tell, fail }) {
    // Each reward, as it is made, is told from the others
    let made = 0;

    const edited = (path, edit, text) =>
      editedText(ctx, path, edit, text, "Rewards are written by the workshop's module, which this server does not have.");

    /** The kinds of definition a reward's choice may make, by the game. */
    const definitionKinds = (field) => known()?.definitions?.find((d) => d.definition_of === field.param.definition_of)?.new ?? [];

    /** A choice of definitions with the scenario's own first, as the game's
     * 867 are found by name below them. */
    const ownFirst = (param) => {
      if (!param.options || param.kind !== "definition") {
        return param;
      }
      const mine = new Set(blocksOf(ctx, "definition").map((d) => d.block.labels[0]));
      const rows = param.options.map((value, i) => ({ value, label: param.labels?.[i], own: value.kind === "block" && mine.has(value.name) }));
      const sorted = [...rows.filter((r) => r.own), ...rows.filter((r) => !r.own)];
      return { ...param, options: sorted.map((r) => r.value), ...(param.labels ? { labels: sorted.map((r) => r.label) } : {}) };
    };

    /** A reward of the draft, with a field for each of its values. */
    const itemOf = (offer, reward) => {
      const entityParam = offer.params.find((p) => p.kind === "entity") ?? null;
      const valueOfParam = (p) => {
        const v = reward?.values.find((x) => x.name === p.name)?.value;
        return v === undefined ? p.default : held(p, v) ?? p.default;
      };
      const fields = offer.params
        .filter((p) => p.kind !== "entity")
        .map((p) => {
          const own = ownFirst(p);
          // A search which finds nothing offers to make what was typed
          const nothing = (typed) =>
            own.kind === "definition" && definitionKinds({ param: own }).length
              ? hnamed(
                  hbutton(`New ${own.label.toLowerCase()}…`, () => {
                    item.defining = true;
                    item.definingName = typed;
                    draw();
                  }),
                  `New ${own.label.toLowerCase()}…`,
                )
              : null;
          return { param: own, made: paramField(null, { ...own, default: valueOfParam(own) }, (name) => api(`/designs/${ctx.id()}/definitions/${encodeURIComponent(name)}/card`), nothing) };
        });
      const item = { id: (made += 1), offer, entityParam, toInfo: null, fields, to: null, auto: false, kind: null, typed: "", making: false };
      // The form of a new definition comes into view as it opens, once (a
      // ref which is the same each time it is drawn is called only as the
      // form is added), and moves nothing else
      item.showForm = (node) => node?.scrollIntoView({ block: "nearest" });
      const toInfo = entityParam ? known().to.find((t) => t.entity_type === entityParam.entity_type) : null;
      let to = null;
      if (entityParam) {
        if (reward?.to) {
          to = reward.to.whom.kind === "seated" ? "seated" : `e:${reward.to.whom.value}`;
        } else if ((toInfo?.seated ? 1 : 0) + (toInfo?.own.length ?? 0) > 1) {
          // Each character in a seat, or a treasure of the scenario's: the
          // GM says which, as a party's gold is not each one's by default
          to = "";
        } else if (toInfo?.seated) {
          to = "seated";
        } else if (toInfo?.own.length) {
          to = `e:${toInfo.own[0].key}`;
        } else {
          to = "new";
        }
      }
      // Where the form chose, because only one place fit, the GM has not: it
      // is chosen again if more fit later
      const auto = Boolean(entityParam) && !reward?.to && to !== "";
      return Object.assign(item, { toInfo, to, auto });
    };

    /** The rewards read back by the server, as the form's items, leaving
     * out one of a procedure the game no longer offers. */
    const itemsOf = (chosen) =>
      (chosen ?? []).flatMap((r) => {
        const offer = known().offers.find((o) => o.name === r.procedure);
        return offer ? [itemOf(offer, r)] : [];
      });

    /** What a reward's fields hold, as a reward gives them. */
    const valuesOf = (item, except = null) => {
      const values = [];
      for (const { param, made: field } of item.fields.filter((f) => f.param.name !== except)) {
        const missing = field.missing?.();
        if (missing) {
          throw new Error(missing);
        }
        const value = field.read();
        if (!same(value, param.default)) {
          values.push({ name: param.name, value: given(value) });
        }
      }
      return values;
    };

    /** The rewards the form holds, as the API takes them. */
    const rewardsOf = (items) =>
      items.map((item) => {
        const reward = { procedure: item.offer.name, values: [] };
        if (item.entityParam) {
          if (item.to === "new" || !item.to) {
            throw new Error(`Say who ${item.offer.label} is given to: each character in a seat, or one of the scenario's own. New... makes one.`);
          }
          reward.to = {
            param: item.entityParam.name,
            whom: item.to === "seated" ? { kind: "seated" } : { kind: "entity", value: item.to.slice(2) },
          };
        }
        reward.values = valuesOf(item);
        return reward;
      });

    /** The rewards, in words, from the server: "100 XP each, 50 gold
     * pieces to the party's treasure". */
    const wordsOf = async (items) => (await api(`/designs/${ctx.id()}/endings/words`, null, { method: "POST", body: { rewards: rewardsOf(items) } })).words;

    /** A new scenario's own entity of a type, for New... */
    const makeOwn = async (item, type, typed) => {
      const name = typed.trim();
      if (!name) {
        throw new Error("Name it, e.g. The party's treasure.");
      }
      const taken = new Set(blocksOf(ctx, "entity").map((e) => e.block.labels[0]));
      const base = keyOf(name) || type;
      let key = base;
      for (let n = 2; taken.has(key); n++) {
        key = `${base}_${n}`;
      }
      const path = blocksOf(ctx, "scenario")[0]?.path ?? "scenario.charmrpg";
      const text = ctx.files()[path] ?? "";
      const block = `entity "${key}" {\n  type = ${type}\n  name = ${Editor.hclString(name)}\n}\n`;
      ctx.setFile(path, edited(path, { edit: "set_block", at: [], text: block }, text));
      await ctx.keep();
      await read();
      // Offered at once, even if the design has errors and was not read
      for (const t of known()?.to ?? []) {
        if (t.entity_type === item.entityParam.entity_type && !t.own.some((o) => o.key === key)) {
          t.own.push({ key, name });
        }
      }
      item.to = `e:${key}`;
      return key;
    };

    /** A new definition of the scenario's own, of a type the reward's choice
     * takes, for New item...: written at once, as New... writes its entity, and
     * chosen in the reward, whose other values stay. */
    const makeDefinition = async (items, item, field, type, typed, described, numbers = {}) => {
      const name = typed.trim();
      if (!name) {
        throw new Error(`Name it, e.g. ${field.param.label === "Item" ? "A jade fish" : "A silver key"}.`);
      }
      const taken = new Set([...blocksOf(ctx, "definition").map((d) => d.block.labels[0]), ...(field.param.options ?? []).map((o) => o.name)]);
      const base = keyOf(name) || type;
      let key = base;
      for (let n = 2; taken.has(key); n++) {
        key = `${base}_${n}`;
      }
      const path = blocksOf(ctx, "definition")[0]?.path ?? blocksOf(ctx, "scenario")[0]?.path ?? "scenario.charmrpg";
      const text = ctx.files()[path] ?? "";
      const words = described.trim() ? `  description = ${Editor.hclString(described.trim())}\n` : "";
      // The numbers the game's type declares, such as an item's weight and
      // worth, as typed; left as the type has it where not
      const fields = definitionKinds(field).find((k) => k.entity_type === type)?.fields ?? [];
      const set = fields.filter((f) => String(numbers[f.name] ?? "").trim() !== "");
      const bad = set.find((f) => !/^-?\d+(\.\d+)?$/.test(String(numbers[f.name]).trim()));
      if (bad) {
        throw new Error(`${bad.label} is a number, e.g. 25.`);
      }
      const written = set.map((f) => `  ${f.name.padEnd(11)} = ${String(numbers[f.name]).trim()}\n`).join("");
      const block = `definition "${key}" {\n  type        = ${type}\n  name        = ${Editor.hclString(name)}\n${words}${written}}\n`;
      // The reward's other values, before the design is read again
      const values = valuesOf(item, field.param.name);
      ctx.setFile(path, edited(path, { edit: "set_block", at: [], text: block }, text));
      await ctx.keep();
      await read();
      const offer = known()?.offers?.find((o) => o.name === item.offer.name);
      const offered = offer?.params.find((p) => p.name === field.param.name)?.options?.some((o) => o.kind === "block" && o.name === key);
      if (!offered) {
        throw new Error(`${name} is written, but the design has errors, so it is not offered until they are mended (see Check).`);
      }
      const reward = { procedure: offer.name, values: [...values, { name: field.param.name, value: { kind: "definition", value: key } }] };
      const to = item.to;
      const remade = itemOf(offer, reward);
      Object.assign(remade, { id: item.id, to, auto: item.auto });
      items[items.indexOf(item)] = remade;
      return key;
    };

    const whatItGives = (item, own) => {
      const what = item.offer.label.toLowerCase();
      const holder = typeof item.to === "string" && item.to.startsWith("e:") ? own.find((o) => `e:${o.key}` === item.to)?.name ?? item.to.slice(2) : null;
      const said =
        item.to === "seated"
          ? `Each character in a seat is given this ${what}: with four characters, four of it, one each.`
          : holder
            ? `Gives this ${what} once, to ${holder}, where the party can share it out. For one to share, not one each.`
            : item.to === "new"
              ? `Makes the holder first, then gives this ${what} to it once, for the party to share out.`
              : null;
      return said ? h("p", { key: "gives", className: "hint ending-gives" }, said) : null;
    };

    const itemRow = (items, item) => {
      // As last read, as New... makes more of them
      const info = item.entityParam ? known().to.find((t) => t.entity_type === item.entityParam.entity_type) : null;
      const own = info?.own ?? [];
      // Chosen for the GM while only one place fitted, and no longer is
      if (item.auto) {
        const fits = (info?.seated ? 1 : 0) + own.length;
        item.to = fits > 1 ? "" : info?.seated ? "seated" : own.length ? `e:${own[0].key}` : "new";
        item.auto = fits <= 1;
      }
      const options = [
        ...(item.to === "" ? [h("option", { key: "choose", value: "" }, "Choose who...")] : []),
        ...(info?.seated ? [h("option", { key: "seated", value: "seated" }, "Each character in a seat")] : []),
        ...own.map((o) => h("option", { key: `e:${o.key}`, value: `e:${o.key}` }, o.name)),
        ...(typeof item.to === "string" && item.to.startsWith("e:") && !own.some((o) => `e:${o.key}` === item.to)
          ? [h("option", { key: item.to, value: item.to }, item.to.slice(2))]
          : []),
        // For a reward of a choice of definitions (an item), New item... is beside
        // the choice: this one makes who holds it, so it says so
        ...(info?.new.length ? [h("option", { key: "new", value: "new" }, item.fields.some((f) => f.param.kind === "definition" && f.param.options) ? "New holder..." : "New...")] : []),
      ];
      const making =
        item.to === "new"
          ? h(
              "div",
              { className: "ending-new" },
              info.new.length > 1
                ? h(
                    "label",
                    { className: "field" },
                    "Kind",
                    h(
                      "select",
                      { value: item.kind ?? info.new[0].entity_type, onchange: (event) => (item.kind = event.target.value) },
                      ...info.new.map((n) => h("option", { key: n.entity_type, value: n.entity_type }, n.label)),
                    ),
                  )
                : null,
              h(
                "label",
                { className: "field" },
                "Name of the new one",
                h("input", {
                  autocomplete: "off",
                  placeholder: "e.g. The party's treasure",
                  value: item.typed,
                  oninput: (event) => (item.typed = event.target.value),
                }),
              ),
              hbutton("Make it", async () => {
                try {
                  await makeOwn(item, item.kind ?? info.new[0].entity_type, item.typed);
                  tell("");
                  draw();
                } catch (e) {
                  fail(e);
                }
              }),
            )
          : null;
      // The choice of a definition, which may make another
      const defined = item.fields.find((f) => f.param.kind === "definition" && f.param.options && definitionKinds(f).length);
      const defining = defined && item.defining
        ? h(
            "div",
            { className: "ending-new", ref: item.showForm },
            definitionKinds(defined).length > 1
              ? h(
                  "label",
                  { className: "field" },
                  "Kind",
                  h(
                    "select",
                    { "aria-label": "Kind of the new one", value: item.definingKind ?? definitionKinds(defined)[0].entity_type, onchange: (event) => {
                      item.definingKind = event.target.value;
                      draw();
                    } },
                    ...definitionKinds(defined).map((n) => h("option", { key: n.entity_type, value: n.entity_type }, n.label)),
                  ),
                )
              : null,
            h(
              "label",
              { className: "field" },
              "Name of the new one",
              h("input", { autocomplete: "off", "aria-label": "Name of the new one", value: item.definingName ?? "", oninput: (event) => (item.definingName = event.target.value) }),
            ),
            h(
              "label",
              { className: "field" },
              "What it is (optional)",
              h("input", { autocomplete: "off", "aria-label": "What the new one is", value: item.definingText ?? "", oninput: (event) => (item.definingText = event.target.value) }),
            ),
            // What the game's type of it declares as numbers, e.g. an item's
            // weight and worth, with what each is if left alone
            ...(definitionKinds(defined).find((k) => k.entity_type === (item.definingKind ?? definitionKinds(defined)[0].entity_type))?.fields ?? []).map((f) =>
              h(
                "label",
                { key: `number-${f.name}`, className: "field" },
                f.label,
                h("input", {
                  autocomplete: "off",
                  inputMode: "decimal",
                  "aria-label": `${f.label} of the new one`,
                  placeholder: f.default == null ? "" : `${f.default}`,
                  value: item.definingNumbers?.[f.name] ?? "",
                  oninput: (event) => {
                    item.definingNumbers = { ...item.definingNumbers, [f.name]: event.target.value };
                  },
                }),
              )
            ),
            hbutton("Make it", async () => {
              try {
                await makeDefinition(items, item, defined, item.definingKind ?? definitionKinds(defined)[0].entity_type, item.definingName ?? "", item.definingText ?? "", item.definingNumbers ?? {});
                tell("");
              } catch (e) {
                fail(e);
              }
              draw();
            }),
          )
        : null;
      return h(
        "li",
        { key: item.id, className: "ending-reward" },
        h("strong", null, item.offer.label),
        // Each value's field makes itself, and is kept for as long as the reward is
        // New item... is beside the choice it makes another for, and its form under it
        ...item.fields.map((f) =>
          f === defined
            ? h(
                "div",
                { key: f.param.name, className: "ending-defined" },
                h(Dom, { node: f.made.control }),
                hnamed(
                  hbutton(`New ${f.param.label.toLowerCase()}…`, () => {
                    item.defining = !item.defining;
                    draw();
                  }, "ending-define"),
                  `New ${f.param.label.toLowerCase()}…`,
                ),
                defining,
              )
            : h(Dom, { key: f.param.name, node: f.made.control }),
        ),
        // To is on a row of its own under the values, whatever they are, and
        // so is Remove, so each kind of reward lines up
        h(
          "div",
          { className: "ending-to" },
          item.entityParam
            ? h(
                "label",
                { className: "field" },
                "To",
                h("select", { value: item.to, onchange: (event) => {
                  item.to = event.target.value;
                  item.auto = false;
                  draw();
                } }, ...options),
              )
            : null,
          hnamed(
            hbutton("Remove reward", () => {
              items.splice(items.indexOf(item), 1);
              draw();
            }),
            `Remove ${item.offer.label}`,
          ),
        ),
        // What the choice gives, plainly: each character is given one of its
        // own, so four characters make four; a holder is given one, which the
        // party shares out later (the language gives to each seat or to one
        // entity, see Rewards chosen in DSL.md)
        item.entityParam ? whatItGives(item, own) : null,
        making,
      );
    };

    const addReward = (items) =>
      h(
        "select",
        {
          className: "en-add-reward",
          "aria-label": "Add a reward",
          // Back to its prompt once one is added
          value: "",
          onchange: (event) => {
            const offer = known().offers.find((o) => o.name === event.target.value);
            event.target.value = "";
            if (offer) {
              items.push(itemOf(offer, null));
              draw();
            }
          },
        },
        h("option", { value: "" }, "Add a reward"),
        ...known().offers.map((o) => h("option", { key: o.name, value: o.name }, o.label)),
      );

    /** The rewards of `items`, a row each, with Add a reward under them. */
    const view = (items) => [
      items.length ? h("ul", { className: "ending-rewards" }, ...items.map((item) => itemRow(items, item))) : h("p", { className: "hint" }, "None yet."),
      known().offers.length ? addReward(items) : h("p", { className: "hint" }, "This game offers no rewards: nothing in it has a label to choose by."),
    ];

    /** The rewards written into the block at `at` of `text` (a file of the
     * design), in place of the effects it has: each as its `effect` block,
     * the call to the game's procedure an ending's block holds. The block's
     * effects are all ones the form could have made, as the host checks. */
    const writeInto = (path, text, at, rewards) => {
      const blockAt = (t) => at.reduce((body, i, n) => (n === 0 ? body[i] : body.body[i]), elementsOf(ctx, path, t));
      let out = text;
      // The old ones, from the last, so each place counted stays true
      const effects = blockAt(out).body.map((b, i) => (b.kind === "block" && b.ident === "effect" ? i : -1)).filter((i) => i >= 0).reverse();
      for (const i of effects) {
        out = edited(path, { edit: "remove", at: [...at, i] }, out);
      }
      for (const reward of rewards) {
        out = edited(path, { edit: "add_block", at, ident: "effect", labels: [reward.procedure] }, out);
        const body = blockAt(out).body;
        const e = body.length - 1 - [...body].reverse().findIndex((b) => b.kind === "block" && b.ident === "effect");
        for (const [key, value] of effectLines(reward)) {
          out = edited(path, { edit: "add_attribute", at: [...at, e], key, value }, out);
        }
      }
      return out;
    };

    return { itemOf, itemsOf, rewardsOf, wordsOf, view, writeInto };
  }

  return { part };
})();
