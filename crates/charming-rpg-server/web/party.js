// A design's party (see For a design in docs/page/making-a-character.md): the
// scenario's characters, each made with the game's character maker as a
// player makes one, or written in the text. Making or changing one opens
// the character maker on a draft for the design; finishing it writes the
// character's choices into the design, and comes back here. What the GM
// gives one beside its choices, a value or an item, is written from here
// too (see Given by the GM, in For a design in docs/page/making-a-character.md).

import { apiAll, ask, joinShelves } from "./app.js";
import { Creation } from "./creation.js";
import { definitionPeek } from "./cards.js";
import { MapPanel } from "./map.js";
import { Picker } from "./picker.js";
import { Starts } from "./starts.js";
import { possessive } from "./words.js";

export const Party = (() => {
  function view(ctx) {
    const { el, api, button, named } = ctx;
    const put = (node, ...children) => node.replaceChildren(...children.filter((c) => c != null && c !== undefined));
    const said = el("p", { className: "said", role: "status" });
    const fail = (e) => {
      said.className = "said error";
      said.textContent = e.message ?? String(e);
    };
    const list = el("ul", { className: "ws-party-list" });
    const making = el("div", {});
    const actions = el("div", { className: "buttons" });
    const library = el("div", { className: "ws-party-library" });
    const root = named(
      el(
        "section",
        { className: "ws-party" },
        el("h2", {}, "Party"),
        el(
          "p",
          { className: "hint" },
          "The characters the scenario's players play. Make them with the game's character maker, as players make theirs: what you choose is written in the design, and the rest is worked out from it.",
        ),
        said,
        list,
        making,
        actions,
        library,
      ),
      "Party",
    );

    /** Opens the character maker on a draft, after keeping what is typed. */
    const openDraft = async (draftId) => {
      await ctx.keep();
      Creation.open(draftId);
    };

    /** A new draft for the design, as `body` says, opened. */
    const start = async (body) => {
      try {
        await ctx.keep();
        const draft = await api(`/designs/${ctx.id()}/drafts`, null, { method: "POST", body });
        // Where the maker was opened from, for Put in the design to go back to
        try {
          sessionStorage.setItem(`charming.maker.${draft.id}`, JSON.stringify(ctx.origin?.() ?? null));
        } catch {
          // Kept in the Party, as before
        }
        Creation.open(draft.id);
      } catch (e) {
        fail(e);
      }
    };

    /** Where an entity is written, as a file and a line. */
    const whereIs = (key) => {
      for (const [path, text] of Object.entries(ctx.files())) {
        const at = text.split("\n").findIndex((line) => line.startsWith(`entity "${key}"`));
        if (at >= 0) {
          return [path, at + 1];
        }
      }
      return null;
    };

    /** A change the server writes in the design, then the design read
     * again, and the party with it. */
    const change = async (path, init, done) => {
      try {
        await ctx.keep();
        await api(path, null, init);
        await ctx.reload();
        await load();
        said.className = "said";
        said.textContent = done;
      } catch (e) {
        fail(e);
      }
    };

    /** Set a value…: one of the type's attributes, by its label in its
     * section, and its value. */
    const valueForm = (m, offer, base, form) => {
      const sections = new Map();
      for (const a of offer.attributes) {
        const s = a.section ?? "";
        sections.set(s, [...(sections.get(s) ?? []), a]);
      }
      const pick = el(
        "select",
        {},
        ...[...sections].flatMap(([s, list]) => {
          const options = list.map((a) => el("option", { value: a.name }, a.label));
          return s ? [el("optgroup", { label: s }, ...options)] : options;
        }),
      );
      const slot = el("span", {});
      let input;
      const chosen = () => offer.attributes.find((a) => a.name === pick.value);
      const draw = () => {
        const a = chosen();
        const now = m.given.values.find((v) => v.attribute === a.name)?.value;
        if (a.kind === "bool") {
          input = el("select", {}, el("option", { value: "true" }, "Yes"), el("option", { value: "false" }, "No"));
        } else {
          input = el("input", { type: a.kind === "number" ? "number" : "text", required: true });
          if (a.kind === "number") {
            input.step = "any";
            if (a.min != null) input.min = a.min;
            if (a.max != null) input.max = a.max;
          }
        }
        if (now != null) {
          input.value = now;
        }
        put(slot, el("label", {}, "To ", input));
      };
      pick.addEventListener("change", draw);
      draw();
      return el(
        "form",
        {
          className: "ws-party-form",
          onsubmit: (event) => {
            event.preventDefault();
            const a = chosen();
            const value = input.value;
            const shownValue = a.kind === "bool" ? (value === "true" ? "Yes" : "No") : value;
            change(
              `${base}/values/${encodeURIComponent(a.name)}`,
              { method: "PUT", body: { value } },
              `${possessive(m.name)} ${a.label} is ${shownValue}.`,
            );
          },
        },
        el("label", {}, "Set ", pick),
        slot,
        el("button", { type: "submit", className: "main" }, "Set"),
        button("Cancel", () => put(form)),
      );
    };

    /** Give an item…: a definition the type holds, chosen from a picker,
     * by its name or where it may be held, and where it is held, of the
     * holders which take it. */
    const itemForm = (m, offer, base, form) => {
      const label = (h) => offer.holders.find((x) => x.holder === h)?.label ?? h;
      const items = offer.items.map((i) => ({
        id: i.definition,
        label: i.name,
        key: i.definition,
        // What a character was made by is after what it carries, under a
        // heading of its own, when the game has any (see Give an item)
        group: i.record ? "record" : "carried",
        facets: { held: i.holders.map(label) },
      }));
      const groups = offer.items.some((i) => i.record)
        ? [
          { name: "carried", label: "What a character carries" },
          { name: "record", label: "What a character was made by, such as a background, class or skill" },
        ]
        : [];
      let item = null;
      const peekAt = definitionPeek((name) => api(`/designs/${ctx.id()}/definitions/${encodeURIComponent(name)}/card`));
      const where = el("select", {});
      const said = el("p", { className: "said error", role: "alert" });
      // What the item's type lets a GM set as it is given, each left as the
      // game has it until one is chosen (a fifth edition game's Attuned, charges and the like)
      const setting = el("fieldset", { className: "ws-party-values", hidden: true });
      let settings = [];
      const fit = () => {
        const holders = item ? offer.holders.filter((h) => item.holders.includes(h.holder)) : [];
        put(where, ...holders.map((h) => el("option", { value: h.holder }, h.label)));
        where.disabled = !item;
        const attributes = (item && offer.item_values?.[item.entity_type]) || [];
        settings = attributes.map((a) => {
          const input =
            a.kind === "bool"
              ? el("select", {}, el("option", { value: "" }, "As the game has it"), el("option", { value: "true" }, "Yes"), el("option", { value: "false" }, "No"))
              : el("input", { type: a.kind === "number" ? "number" : "text", placeholder: "As the game has it" });
          if (a.kind === "number") {
            input.step = "any";
            if (a.min != null) input.min = a.min;
            if (a.max != null) input.max = a.max;
          }
          return { a, input, row: el("label", {}, `${a.label} `, input) };
        });
        setting.hidden = settings.length === 0;
        put(setting, el("legend", {}, `Set as ${item?.name ?? "it"} is given`), ...settings.map((x) => x.row));
      };
      const picker = Picker.picker({
        label: "Items",
        searchLabel: "Find an item",
        keep: `party-items:${m.given.entity_type}`,
        compact: true,
        facets: [{ name: "held", label: "Held in" }],
        groups,
        items,
        peek: (item) => peekAt(item.id),
        onPick: (chosen) => {
          item = offer.items.find((i) => i.definition === chosen.id);
          said.textContent = "";
          fit();
        },
      });
      fit();
      const give = el(
        "form",
        {
          className: "ws-party-form ws-party-give",
          onsubmit: (event) => {
            event.preventDefault();
            if (!item) {
              said.textContent = "Choose an item from the list.";
              picker.focus();
              return;
            }
            const held = offer.holders.find((h) => h.holder === where.value)?.label ?? where.value;
            const values = Object.fromEntries(settings.filter((x) => x.input.value !== "").map((x) => [x.a.name, x.input.value]));
            change(
              `${base}/items`,
              { method: "POST", body: { definition: item.definition, holder: where.value, values } },
              `${m.name} holds ${item.name}, in ${held}.`,
            );
          },
        },
        picker.node,
        el("label", {}, "Held in ", where),
        setting,
        said,
        el("button", { type: "submit", className: "main" }, "Give"),
        button("Cancel", () => put(form)),
      );
      // Looked at where it opens: the search, the first input
      give.focusFirst = () => picker.focus();
      return give;
    };

    /** Teach an ability…: one the character's game lets it have, found in a
     * picker under what the game calls each kind's list, "Spells" or
     * "Tricks". It is learnt with the character, and ready as far as its
     * kind allows, as an ability a scenario lists is; or, for a kind with
     * some only ready, learnt and not ready, as `learn` leaves one in play. */
    const teachForm = (m, offer, base, form) => {
      const kinds = [...new Set(offer.abilities.map((a) => a.kind))];
      const items = offer.abilities
        .filter((a) => !m.given.abilities.some((t) => t.definition === a.definition))
        .map((a) => ({ id: a.definition, label: a.name, key: a.definition, group: a.kind, readied: Boolean(a.readied) }));
      let chosen = null;
      // Ready, or learnt and not: asked only of a kind which has some only ready
      const how = el(
        "fieldset",
        { className: "ws-party-values ws-party-how" },
        el("legend", {}, "How it is known"),
        el("label", {}, el("input", { type: "radio", name: "teach-how", value: "ready", checked: true }), " Ready as far as its kind allows"),
        el("label", {}, el("input", { type: "radio", name: "teach-how", value: "learnt" }), " Learnt, not ready until it is prepared"),
      );
      how.hidden = true;
      const peekAt = definitionPeek((name) => api(`/designs/${ctx.id()}/definitions/${encodeURIComponent(name)}/card`));
      const said = el("p", { className: "said error", role: "alert" });
      const picker = Picker.picker({
        label: "Abilities",
        searchLabel: "Find an ability",
        keep: `party-abilities:${m.given.entity_type}`,
        compact: true,
        groups: kinds.length > 1 ? kinds.map((k) => ({ name: k, label: k })) : [],
        items,
        peek: (item) => peekAt(item.id),
        onPick: (item) => {
          chosen = item;
          said.textContent = "";
          how.hidden = !item.readied;
        },
      });
      const teach = el(
        "form",
        {
          className: "ws-party-form ws-party-give",
          onsubmit: (event) => {
            event.preventDefault();
            if (!chosen) {
              said.textContent = "Choose an ability from the list.";
              picker.focus();
              return;
            }
            const learnt = chosen.readied && how.querySelector("input[value=learnt]").checked;
            change(
              `${base}/abilities`,
              { method: "POST", body: learnt ? { definition: chosen.id, learnt: true } : { definition: chosen.id } },
              `${m.name} is taught ${chosen.label}${learnt ? ", learnt and not ready" : ""}.`,
            );
          },
        },
        picker.node,
        how,
        el(
          "p",
          { className: "hint" },
          offer.abilities.some((a) => a.readied)
            ? "It is learnt with the character, and ready as far as its kind allows, as an ability a scenario lists is."
            : "It is learnt with the character, as an ability a scenario lists is.",
        ),
        said,
        el("button", { type: "submit", className: "main" }, "Teach"),
        button("Cancel", () => put(form)),
      );
      teach.focusFirst = () => picker.focus();
      return teach;
    };

    /** Starts at…: the map the character starts on, and its cell, chosen on
     * the map's picture. It is the character's `location` and `at`. */
    const startForm = (m, places, form) => {
      const maps = places.filter((p) => Starts.drawable(p.map));
      const now = m.starts && maps.some((p) => p.key === m.starts.place) ? m.starts : null;
      const where = el("select", { name: "starts-map" }, ...maps.map((p) => el("option", { value: p.key }, p.name)));
      where.value = now?.place ?? maps[0].key;
      let cell = now ? [now.x, now.y] : null;
      const across = el("input", { type: "number", step: "any", name: "starts-x", value: cell?.[0] ?? "" });
      const down = el("input", { type: "number", step: "any", name: "starts-y", value: cell?.[1] ?? "" });
      const said = el("p", { className: "said error", role: "alert" });
      const figure = el("figure", { className: "en-figure" });
      let drawn = null;
      const chosenCell = (c) => {
        cell = c;
        across.value = c[0];
        down.value = c[1];
        said.textContent = "";
      };
      const draw = () => {
        const place = maps.find((p) => p.key === where.value);
        drawn = Starts.picture(place.map, { chosen: cell, who: m.name, onPick: chosenCell });
        put(figure, drawn.node, el("figcaption", { className: "hint" }, `Click the cell ${m.name} starts on. Plain: who stands there now. Shaded: regions.`));
      };
      where.addEventListener("change", () => {
        cell = now && now.place === where.value ? [now.x, now.y] : null;
        across.value = cell?.[0] ?? "";
        down.value = cell?.[1] ?? "";
        draw();
      });
      const typed = () => {
        if (across.value !== "" && down.value !== "") {
          cell = [across.value, down.value];
          drawn?.mark(cell);
        }
      };
      across.addEventListener("input", typed);
      down.addEventListener("input", typed);
      draw();
      return el(
        "form",
        {
          className: "ws-party-form ws-party-starts",
          onsubmit: (event) => {
            event.preventDefault();
            if (!cell) {
              said.textContent = "Click a cell on the map, or type its column and row.";
              return;
            }
            const place = maps.find((p) => p.key === where.value);
            change(
              `/designs/${ctx.id()}/characters/${encodeURIComponent(m.entity)}/start`,
              { method: "PUT", body: { place: where.value, x: String(cell[0]), y: String(cell[1]) } },
              `${m.name} starts on ${place.name}, at ${cell[0]}, ${cell[1]}.`,
            );
          },
        },
        el("label", {}, "Starts on ", where),
        el("label", {}, "Column ", across),
        el("label", {}, "Row ", down),
        figure,
        said,
        el("button", { type: "submit", className: "main" }, "Set"),
        button("Cancel", () => put(form)),
      );
    };

    /** Given by the GM: what a character made by choices has beside them,
     * each to take out, and the forms to give more. */
    const givenPart = (m, gives) => {
      const offer = gives[m.given.entity_type];
      const base = `/designs/${ctx.id()}/characters/${encodeURIComponent(m.entity)}`;
      const form = el("div", {});
      const lines = [
        ...m.given.values.map((v) =>
          el(
            "li",
            {},
            el("span", {}, `${v.label} ${v.value ?? "(worked out in the text)"}`),
            v.chosen != null && v.chosen !== v.value
              ? el("span", { className: "quiet" }, ` (${v.chosen} from the choices)`)
              : null,
            " ",
            named(
              button(
                "Take out",
                () => change(`${base}/values/${encodeURIComponent(v.attribute)}`, { method: "DELETE" }, `${possessive(m.name)} ${v.label} is from the choices again.`),
                "small",
              ),
              `Take out ${possessive(m.name)} ${v.label}`,
            ),
          ),
        ),
        ...m.given.items.map((i) =>
          el(
            "li",
            {},
            el(
              "span",
              {},
              (i.where ? `${i.name}, in ${i.where}` : i.name) +
                (i.values?.length ? ` (${i.values.map((v) => `${v.label} ${v.value === "true" ? "Yes" : v.value === "false" ? "No" : v.value}`).join(", ")})` : ""),
            ),
            " ",
            named(
              button(
                "Take back",
                () => change(`${base}/items/${encodeURIComponent(i.key)}`, { method: "DELETE" }, `${i.name} is taken back from ${m.name}.`),
                "small",
              ),
              `Take back ${i.name} from ${m.name}`,
            ),
          ),
        ),
      ];
      const taught = (m.given.abilities ?? []).map((a) =>
        el(
          "li",
          {},
          el("span", {}, a.learnt ? `${a.name}, taught, not ready` : `${a.name}, taught`),
          " ",
          named(
            button(
              "Take away",
              () => change(`${base}/abilities/${encodeURIComponent(a.definition)}`, { method: "DELETE" }, `${a.name} is taken away from ${m.name}.`),
              "small",
            ),
            `Take ${a.name} away from ${m.name}`,
          ),
        ),
      );
      lines.push(...taught);
      return el(
        "div",
        { className: "ws-party-given" },
        el("h3", {}, "Given by the GM"),
        lines.length
          ? el("ul", { className: "ws-party-given-list" }, ...lines)
          : el("p", { className: "hint" }, "Nothing yet. A value or an item given here wins over what the choices give, as the printed character has."),
        el(
          "div",
          { className: "buttons" },
          offer?.attributes.length
            ? named(button("Set a value…", () => {
              const set = valueForm(m, offer, base, form);
              put(form, set);
              set.querySelector("select")?.focus();
            }), `Set a value of ${m.name}`)
            : null,
          offer?.items.length
            ? named(button("Give an item…", () => {
              const give = itemForm(m, offer, base, form);
              put(form, give);
              give.focusFirst();
            }), `Give ${m.name} an item`)
            : null,
          offer?.abilities?.length
            ? named(button("Teach an ability…", () => {
              const teach = teachForm(m, offer, base, form);
              put(form, teach);
              teach.focusFirst();
            }), `Teach ${m.name} an ability`)
            : null,
        ),
        form,
      );
    };

    const row = (m, gives, places) => {
      const where = whereIs(m.entity);
      const starting = el("div", {});
      const canStart = places.some((p) => Starts.drawable(p.map));
      return el(
        "li",
        { className: "ws-party-member" },
        el(
          "div",
          { className: "ws-party-who" },
          el("strong", {}, m.name),
          m.summary ? el("span", { className: "quiet" }, m.summary) : null,
          m.starts
            ? el("span", { className: "quiet" }, `Starts on ${places.find((p) => p.key === m.starts.place)?.name ?? m.starts.place}, at ${m.starts.x}, ${m.starts.y}`)
            : null,
          el(
            "span",
            { className: "quiet" },
            m.open
              ? "An open seat: a player makes this character at the table"
              : m.made
                ? "Made with the character maker"
                : "Written by hand",
          ),
        ),
        el(
          "div",
          { className: "buttons" },
          m.draft
            ? named(button("Carry on", () => openDraft(m.draft)), `Carry on changing ${m.name}`)
            : m.made
              ? named(button("Edit", () => start({ entity: m.entity })), `Edit ${m.name} in the character maker`)
              : null,
          where ? named(button("Blocks", () => ctx.openBlocks(...where)), `Open ${m.name} in the blocks`) : null,
          canStart
            ? named(
              button("Starts at…", () => {
                const set = startForm(m, places, starting);
                put(starting, set);
                set.querySelector("select")?.focus();
              }),
              `Choose where ${m.name} starts`,
            )
            : null,
        ),
        starting,
        m.given ? givenPart(m, gives) : null,
      );
    };

    /** The designer's library characters of this game, to copy one in. */
    const showLibrary = async (system) => {
      try {
        const { systems } = await apiAll(`/characters?system=${encodeURIComponent(system)}`, undefined, joinShelves);
        const characters = systems.flatMap((s) => s.characters);
        if (!characters.length) {
          put(library, el("p", { className: "hint" }, "Your library has no characters of this game."));
          return;
        }
        const pick = el(
          "select",
          {},
          ...characters.map((c) => el("option", { value: c.id }, c.summary ? `${c.name}, ${c.summary}` : c.name)),
        );
        put(
          library,
          el("label", {}, "From your library ", pick),
          button("Copy into the design", () => start({ from_library: pick.value })),
        );
      } catch (e) {
        fail(e);
      }
    };

    /** What the game's character maker says its level is, if it does, which
     * an open seat is asked for (`level` of the API's party). */
    let seatLevel = null;

    /** Add an open seat: its name, which the Party and the seat list say it
     * by, and its level where the game says which attribute is one; a player
     * makes the character at the table. */
    const seatForm = () => {
      const name = el("input", { type: "text", required: true, placeholder: "Novice", name: "seat-name" });
      const level = seatLevel
        ? el("input", {
            type: "number",
            name: "seat-level",
            step: "1",
            required: true,
            // An open seat is a character not yet made, so it starts at the
            // foot of the range, below a made character's default
            value: seatLevel.min ?? seatLevel.default ?? "",
            ...(seatLevel.min === null ? {} : { min: String(seatLevel.min) }),
            ...(seatLevel.max === null ? {} : { max: String(seatLevel.max) }),
          })
        : null;
      const form = el(
        "form",
        {
          className: "ws-party-form",
          onsubmit: async (event) => {
            event.preventDefault();
            const called = name.value.trim();
            if (!called) {
              fail(new Error("Name the seat, e.g. Novice."));
              name.focus();
              return;
            }
            const body = { name: called };
            if (level) {
              // The browser holds it to its range, and the server does too
              body.level = Number(level.value);
            }
            await change(`/designs/${ctx.id()}/seats`, { method: "POST", body }, `${called} is an open seat: a player makes the character at the table.`);
            put(library);
          },
        },
        el("label", {}, "Name of the seat ", name),
        level ? el("label", {}, `${seatLevel.label} of the seat `, level) : null,
        el("button", { type: "submit", className: "main" }, "Add"),
        button("Cancel", () => put(library)),
      );
      form.focusFirst = () => name.focus();
      return form;
    };

    const load = async () => {
      let party;
      try {
        party = await api(`/designs/${ctx.id()}/characters`);
      } catch (e) {
        fail(e);
        return;
      }
      said.textContent = "";
      seatLevel = party.level ?? null;
      if (!party.makes) {
        put(list, el("li", { className: "hint" }, "This game has no character maker: its characters are written in the text."));
        put(making);
        put(actions);
        put(library);
        return;
      }
      put(
        list,
        ...(party.loads
          ? party.party.length
            ? party.party.map((m) => row(m, party.gives ?? {}, MapPanel.points(party.places ?? [])))
            : [el("li", { className: "hint" }, "No characters yet.")]
          : [el("li", { className: "hint" }, ctx.noParty?.()
              ? "No characters yet. Make a character, and they are the design's first player: the design needs someone to play before it can be played."
              : "The design has errors: put them right, and its party shows here.")]),
      );
      put(
        making,
        party.drafts.length ? el("h3", {}, "Being made") : null,
        party.drafts.length
          ? el(
              "ul",
              { className: "ws-party-list" },
              ...party.drafts.map((d) =>
                el(
                  "li",
                  { className: "ws-party-member" },
                  el(
                    "div",
                    { className: "ws-party-who" },
                    el("strong", {}, d.name),
                    // How far it got
                    d.at ? el("span", { className: "quiet" }, `At ${d.at}, step ${d.step} of ${d.steps}`) : null,
                  ),
                  el(
                    "div",
                    { className: "buttons" },
                    named(button("Carry on", () => openDraft(d.id)), `Carry on making ${d.name}`),
                    named(
                      button("Throw away", async () => {
                        if (!(await ask("The unfinished character goes for good.", "Throw away", "Cancel", { title: `Throw ${d.name} away?`, danger: true }))) {
                          return;
                        }
                        try {
                          await api(`/drafts/${d.id}`, null, { method: "DELETE" });
                          await load();
                          said.className = "said";
                          said.textContent = `${d.name} is thrown away.`;
                        } catch (e) {
                          fail(e);
                        }
                      }),
                      `Throw ${d.name} away`,
                    ),
                  ),
                ),
              ),
            )
          : null,
      );
      put(
        actions,
        button("Make a character", () => start({}), "main"),
        button("From your library…", () => showLibrary(ctx.system())),
        button("Add an open seat…", () => {
          const form = seatForm();
          put(library, form);
          form.focusFirst();
        }),
      );
      put(library);
    };

    return {
      root,
      /** Read again each time it is shown, as the design may have changed. */
      shown: load,
    };
  }

  return { view };
})();
