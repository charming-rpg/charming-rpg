// Each kind of step of the character maker, drawn: choices, pictures, words,
// scores, rolls and the review.
import { api, session } from "./app.js";
import { blockers, effectsSoon, hoverable, pointable, worthSaying } from "./creationpreview.js";
import { choose, editsPortrait, go, loadOptions, send } from "./creationsend.js";
import { listWords } from "./creationsheet.js";
import { OPTION_CARD, TYPING_PAUSE_MS, UNSEARCHED, act, current, designOf, needsNote, path, plural, renderBar, renderMain, signed, ui } from "./creationstate.js";
import { Markdown } from "./markdown.js";
import { Prose, escapeProse, proseIsLong } from "./prose.js";
import { Sheet, hideMissing } from "./sheet.js";
import { h, keysOf, opened } from "./vdom.js";
import { possessive } from "./words.js";

// Help: short always, long on pointing, or from `?`.

export function longHelp(key, text) {
  return text
    ? h("div", { className: `wz-long${ui.helpOpen === key ? " open" : ""}`, role: "tooltip" }, h(Prose, { text }))
    : null;
}

/** What an option's card's chips say of themselves, such as each trait a
 * species gives, its name in bold and its text, which its ? opens: a chip
 * inside the card, which chooses the option, cannot open by itself. */
function cardChipsSay(card) {
  return (card?.parts ?? [])
    .filter((p) => p.kind === "chips")
    .flatMap((p) => p.chips)
    .filter((c) => c.help)
    .map((c) => (c.help.startsWith("**") ? c.help : `**${escapeProse(c.text)}.** ${c.help}`))
    .join("\n\n");
}

/** Whether an option's card says more than it shows at first: text longer
 * than its first paragraph, or chips with words of their own. */
function cardSaysMore(card) {
  return Boolean(card?.parts?.some((p) => p.kind === "text" && proseIsLong(p.value?.text ?? ""))) || cardChipsSay(card) !== "";
}

export function helpButton(key, label, text) {
  if (!text) {
    return null;
  }
  const opened = ui.helpOpen === key;
  return act(
    "?",
    () => {
      ui.helpOpen = opened ? null : key;
      renderMain();
    },
    "wz-help",
    { "aria-label": `More about ${label}`, "aria-expanded": String(opened) },
  );
}

/** An option's More, in its card's corner, which shows the whole of what
 * the card says, and then Less: a ? beside the card took a column of its
 * own and did not say what it opened. The card is a button, so More is
 * laid over it, not in it. */
function moreButton(key, label, text) {
  if (!text) {
    return null;
  }
  const opened = ui.helpOpen === key;
  return act(
    opened ? "Less" : "More",
    () => {
      ui.helpOpen = opened ? null : key;
      renderMain();
    },
    "wz-card-more-toggle",
    { "aria-label": `${opened ? "Less" : "More"} about ${label}`, "aria-expanded": String(opened) },
  );
}

// The kinds of step.

/** A picture's label as plain text: not its file's ending, not too long. */
const labelOf = (file) => file.name.replace(/\.[a-z0-9]+$/i, "").replace(/[<>\p{Cc}]/gu, "").slice(0, 100) || "A picture";

/** A `picture` step: the character's portrait, one of the player's own
 * pictures, one uploaded now, or later (see A character's portrait in
 * docs/engine/characters.md). */
export function pictureStep(s) {
  const mine = ui.pictures;
  const editing = ui.draft.editing;
  if (editing && !editsPortrait()) {
    return h(
      "div",
      { className: "wz-list wz-portrait", key: s.id },
      h("p", { className: "wz-quiet" }, `${possessive(editing.name)} portrait is the world's while it plays there: Portrait... beside its sheet's title changes it.`),
    );
  }
  // In an edit the character is given it at once, as it keeps no portrait
  // in its choices; otherwise the draft keeps it until it is finished
  const chosen = editing ? (ui.editedPortrait?.picture ?? null) : (s.picture ?? null);
  const choosePicture = editing
    ? async (asset) => {
        try {
          const c = await api(`/characters/${editing.character}/portrait`, null, { method: "PUT", body: { asset } });
          ui.editedPortrait = { character: editing.character, picture: c.portrait ?? null };
          ui.note = asset ? `${editing.name} has the portrait now.` : `${editing.name} has no portrait now.`;
        } catch (err) {
          ui.note = err.message;
        }
        renderMain();
      }
    : (asset) => choose({ picture: { asset } });
  if (designOf()) {
    return h(
      "div",
      { className: "wz-list wz-portrait", key: s.id },
      h("p", { className: "wz-quiet" }, "A character of a scenario has no portrait of its own here: its player or the GM gives it one in the world it plays in."),
    );
  }
  const upload = async (e) => {
    const file = e.currentTarget.files[0];
    e.currentTarget.value = "";
    if (!file) {
      return;
    }
    ui.note = "Sending the picture...";
    renderMain();
    try {
      const added = await api(`/assets?label=${encodeURIComponent(labelOf(file))}`, undefined, { method: "POST", bytes: file });
      ui.pictures = [added, ...(ui.pictures ?? [])];
      ui.note = null;
      await choosePicture(added.id);
    } catch (err) {
      // A library with no room says so in the server's words (how much it
      // holds); the player is told what that means for this picture, and
      // their way out, which is not on this step
      ui.note =
        err.status === 409 && /remove/i.test(err.message)
          ? `This picture was not kept: ${err.message}. Remove a picture or sound under Pictures and sounds on the first screen (this character is kept as a draft), or choose one of your pictures here, or press Next to go on without a portrait.`
          : err.message;
      renderMain();
    }
  };
  // Nothing of their own, and nowhere to keep one yet
  const noRoom = ui.keepsNone === true && !mine?.length;
  const game = s.offered ?? [];
  const pick = (a, src, id) =>
    h(
      "li",
      { key: id },
      h(
        "button",
        {
          type: "button",
          className: "wz-portrait-pick",
          "aria-pressed": String(chosen === id),
          onclick: () => choosePicture(id),
        },
        h("img", { className: "wz-portrait-image", src, alt: "", loading: "lazy", decoding: "async" }),
        h("span", { className: "wz-portrait-label", title: a.label }, a.label),
      ),
    );
  return h(
    "div",
    { className: "wz-list wz-portrait", key: s.id },
    h(
      "p",
      { className: "wz-quiet" },
      game.length
        ? editing
          ? "Choosing one gives it to the character now. A picture of the game costs you nothing; one of your own is yours, and goes with the character into any world."
          : "A picture of the game costs you nothing; one of your own is yours, and goes with the character into any world. Next goes on without one."
        : editing
          ? "It is yours, and goes with the character into any world. Choosing one gives it to the character now."
          : "It is yours, and goes with the character into any world. Next goes on without one.",
    ),
    game.length
      ? h(
          "ul",
          { className: "wz-portraits wz-portraits-game", "aria-label": "Pictures of the game" },
          ...game.map((o) => pick(o, artUrl(o.image), o.id)),
        )
      : null,
    noRoom
      ? h(
          "p",
          { className: "wz-quiet wz-no-pictures" },
          game.length
            ? "You can add a portrait of your own once you have joined a world, from Edit. Next goes on without one."
            : "You can add a portrait once you have joined a world, from Edit. Next goes on without one.",
        )
      : null,
    noRoom
      ? null
      : mine === null
      ? h("p", { className: "wz-quiet" }, "Reading your pictures...")
      : mine.length
        ? h(
            "ul",
            { className: "wz-portraits", "aria-label": "Your pictures" },
            ...mine.map((a) => pick(a, a.url, a.id)),
          )
        : h("p", { className: "wz-quiet" }, (game.length ? "You have no pictures of your own yet. Upload one, or choose one of the game's, or leave this for later." : "You have no pictures yet. Upload one, or leave this for later.")),
    h(
      "div",
      { className: "buttons" },
      // A button, which the keyboard presses, as the file's own input
      // is hidden
      ...(noRoom
        ? []
        : [
            act("Upload a picture...", () => document.getElementById("wz-portrait-file")?.click()),
            h("input", { type: "file", id: "wz-portrait-file", className: "visually-hidden", tabindex: "-1", "aria-hidden": "true", accept: "image/png,image/jpeg,image/webp", onchange: upload }),
          ]),
      chosen ? act("No portrait", () => choosePicture(null)) : null,
    ),
  );
}

export function textStep(s) {
  // What is typed is kept here until the draft says the same, so a step
  // drawn again while a save is on its way shows every letter typed, not
  // the text the save before had
  ui.typed ??= {};
  if (ui.typed[s.id] === s.text) {
    delete ui.typed[s.id];
  }
  const id = `wz-text-${s.id}`;
  // One save of what is typed, which Next waits for however it began:
  // by a pause, by leaving the field, or by Next itself
  let saving = null;
  const flush = () => {
    clearTimeout(ui.typingTimer);
    saving ??= (async () => {
      await ui.sending;
      const text = ui.typed[s.id];
      try {
        return text === undefined ? null : await choose({ text: { text } });
      } finally {
        if (ui.flush === flush) {
          ui.flush = null;
        }
      }
    })();
    return saving;
  };
  const shown = ui.typed[s.id] ?? s.text;
  return h(
    "div",
    { className: "wz-field", key: s.id },
    h("label", { htmlFor: id }, s.label),
    // Several lines, such as a backstory, are written as a note is, and
    // shown as they will read on the sheet
    h(s.multiline ? "textarea" : "input", {
      id,
      value: shown,
      maxLength: s.max_length,
      ...(s.multiline ? { className: "wz-lines", rows: 10, spellcheck: true } : { autocomplete: "off" }),
      // Saved once typing pauses, or on leaving the field: not each letter
      oninput: (e) => {
        ui.typed[s.id] = e.currentTarget.value;
        saving = null;
        clearTimeout(ui.typingTimer);
        ui.status = "saving";
        renderBar();
        ui.flush = flush;
        ui.typingTimer = setTimeout(flush, TYPING_PAUSE_MS);
      },
      onchange: () => {
        if (ui.flush) {
          ui.flush();
        }
      },
    }),
    h(
      "span",
      { className: "wz-quiet" },
      `Up to ${s.max_length.toLocaleString("en-GB")} characters${s.multiline ? ", with Markdown for *emphasis*, lists and headings" : ""}${s.required ? "" : ". You may leave this empty"}.`,
    ),
    s.multiline && shown.trim()
      ? h("div", { className: "sheet-notes-read", "aria-label": `${s.label} as it reads` }, h(Markdown, { text: shown }))
      : null,
  );
}

function stepperRow(s, o, blocking) {
  const value = (v) => ({ value: { id: o.id, value: v } });
  const needs = blocking.get(o.label);
  // A press made while the one before it saves goes on from what that
  // gave, as the value shown is the one before: two presses are two
  const press = async (way) => {
    while (ui.sending) {
      await ui.sending;
    }
    const now = current().id === s.id ? ui.options?.options.find((x) => x.id === o.id) : null;
    if (now && !now[way].unavailable) {
      choose(value(now[way].to));
    }
  };
  const up = act("+", () => press("raise"), "", {
    "aria-label": `Raise ${o.label}`,
    "aria-disabled": o.raise.unavailable ? "true" : null,
    ...(o.raise.unavailable ? {} : hoverable(s.id, value(o.raise.to))),
  });
  const down = act("−", () => press("lower"), "", {
    "aria-label": `Lower ${o.label}`,
    "aria-disabled": o.lower.unavailable ? "true" : null,
    ...(o.lower.unavailable ? {} : hoverable(s.id, value(o.lower.to))),
  });
  const fx = o.raise.unavailable ? null : effectsSoon(s.id, value(o.raise.to), `${ui.draft.id}\n${s.id}\n${o.id}`);
  const shown = fx ? worthSaying(fx.out, o.label) : [];
  const said = shown.length ? `. ${shown.map((e) => `${e.label} ${e.from} to ${e.to}`).join(", ")}` : "";
  const next = o.raise.cost ? `Next: ${o.raise.cost}${said}` : said.slice(2);
  return h(
    "div",
    { className: `wz-opt${needs ? " wz-blocking" : ""}`, "data-label": o.label, key: o.id, ...pointable(o.raise.blocked_by) },
    h(
      "div",
      { className: "wz-explained" },
      h(
        "div",
        { className: "buttons" },
        h("strong", {}, o.label),
        h("span", { className: "wz-needs-slot" }, needsNote(needs)),
        helpButton(o.id, o.label, o.help),
      ),
      o.short ? h(Prose, { text: o.short, className: "wz-short", fold: true }) : null,
      longHelp(o.id, o.help),
    ),
    h(
      "div",
      { className: "wz-stepper" },
      down,
      h("input", {
        id: `wz-value-${o.id}`,
        value: o.value,
        inputMode: "decimal",
        "aria-label": `${o.label} value`,
        onchange: (e) => {
          const typed = e.currentTarget.value.trim();
          if (typed !== o.value) {
            choose(value(typed));
          }
        },
      }),
      up,
    ),
    // A budget spent is information, not a fault, so only what else is
    // in the way is marked.
    h("span", { className: `wz-why${o.raise.blocked_by?.some((b) => !b.budget) ? " wz-blocked" : ""}` }, o.raise.unavailable ?? next),
  );
}

function valuesRow(s, o, blocking) {
  // A value rolled twice is listed once: giving it again takes the other
  // copy, or swaps once none is left.
  const values = [...new Set(s.values)];
  const needs = blocking.get(o.label);
  return h(
    "div",
    { className: `wz-opt${needs ? " wz-blocking" : ""}`, "data-label": o.label, key: o.id },
    h(
      "div",
      { className: "wz-explained" },
      h("div", { className: "buttons" }, h("strong", {}, o.label), h("span", { className: "wz-needs-slot" }, needsNote(needs)), helpButton(o.id, o.label, o.help)),
      o.short ? h(Prose, { text: o.short, className: "wz-short", fold: true }) : null,
      longHelp(o.id, o.help),
    ),
    h(
      "div",
      { className: "wz-choice" },
      h(
        "select",
        {
          id: `wz-pick-${o.id}`,
          "aria-label": `${o.label} value`,
          value: o.value ?? "",
          onchange: (e) => choose({ value: { id: o.id, value: e.currentTarget.value } }),
        },
        h("option", { value: "", disabled: true }, "Choose"),
        ...values.map((v) =>
          h("option", { key: v, value: v }, `${s.format === "signed" ? signed(v) : v}${o.taken.includes(v) ? " (swap)" : ""}`)
        ),
      ),
    ),
  );
}

export function assignStep(s) {
  const blocking = blockers();
  return h(
    "div",
    { key: s.id },
    suggestButton(s),
    ...ui.options.options.map((o) => (s.values ? valuesRow(s, o, blocking) : stepperRow(s, o, blocking))),
  );
}

/** "Choose for me": the values the game suggests, given one by one. Those
 * which go down first, so a budget is never overspent on the way, as
 * buying a higher score before a lower one would be (A human QA pass,
 * 18). */
function suggestButton(s) {
  if (!s.suggested?.length) {
    return null;
  }
  // What each option has now: null for one not given yet, which counts as
  // nothing to lower
  const given = (id) => ui.options.options.find((o) => o.id === id)?.value ?? null;
  const now = (id) => Number(given(id) ?? 0);
  return h(
    "p",
    { className: "wz-suggest" },
    act("Choose for me", () => {
      const order = [...s.suggested].sort(([a, x], [b, y]) => (Number(x) - now(a)) - (Number(y) - now(b)));
      for (const [id, value] of order) {
        if (given(id) == null || String(given(id)) !== value) {
          choose({ value: { id, value } });
        }
      }
    }),
    h("span", { className: "wz-quiet" }, " Puts each score where the game suggests. You can change any after."),
  );
}

export function chooseStep(s) {
  const query = ui.query[s.id] ?? {};
  // Merged with the filter as it is now, not as it was when the step was
  // drawn: a search typed before the redraw after a group is pressed
  // keeps that group
  // A search whose answer does not come says so, unless a later one has
  // overtaken it, and the list stays as it was
  const set = (next) => {
    ui.query[s.id] = { ...(ui.query[s.id] ?? {}), ...next };
    const asked = ui.optionsAsked + 1;
    loadOptions().then(() => {
      if (ui.note === UNSEARCHED) {
        ui.note = null;
      }
      renderMain();
    }, (e) => {
      if (asked === ui.optionsAsked) {
        ui.note = e.status ? e.message : UNSEARCHED;
        renderMain();
      }
    });
  };
  // One group is every option there is, so it and "All" would be the same list
  const grouped = s.groups.length > 1 ? s.groups : [];
  // Kept while it filters, so a search which leaves a few can be changed
  // or cleared
  const filtering = Boolean(query.q || query.group);
  const many = grouped.length > 0 || ui.options.total > 12 || filtering;
  // A few options each say all they have, so pointing at one does not
  // grow it and move the rest from under the pointer
  const few = ui.options.total <= 6;
  const full = s.max > 1 && s.chosen.length >= s.max;
  const search = many
    ? h("input", {
        id: `wz-search-${s.id}`,
        type: "search",
        placeholder: "Search",
        value: query.q ?? "",
        "aria-label": `Search ${s.label}`,
        oninput: (e) => set({ q: e.currentTarget.value, page: 1 }),
      })
    : null;
  const groups = ["All", ...grouped].map((g) =>
    act(g, () => set({ group: g === "All" ? null : g, page: 1 }), "", {
      key: g,
      "aria-pressed": String((query.group ?? "All") === g),
    })
  );
  const rows = ui.options.options.map((o) => {
    // With `repeat`, choosing one adds another, and a count beside it
    // takes one off or adds one more (A human QA pass, 38)
    const at = s.chosen.lastIndexOf(o.id);
    const fewer = at < 0 ? null : { picked: { chosen: [...s.chosen.slice(0, at), ...s.chosen.slice(at + 1)] } };
    // What a click chooses, from the choices as they stand now, which
    // are those of the last click still waiting to be saved: two quick
    // clicks are two choices, not the second alone
    const nextFrom = (chosen, on) => {
      if (s.repeat) {
        return [...chosen, o.id];
      }
      if (s.max === 1) {
        const without = s.min === 0 ? [] : chosen;
        return on ? without : [o.id];
      }
      return on ? chosen.filter((x) => x !== o.id) : [...chosen, o.id];
    };
    const next = nextFrom(s.chosen, o.chosen);
    const request = { picked: { chosen: next } };
    const blocked = s.repeat
      ? (Boolean(o.unavailable) && !o.chosen) || s.chosen.length >= s.max
      : !o.chosen && Boolean(o.unavailable);
    const fx = o.chosen || blocked ? null : effectsSoon(s.id, request, `${ui.draft.id}\n${s.id}\n${o.id}`);
    const said = fx ? worthSaying(fx.out, o.label) : [];
    // Pointing at what is chosen shows what taking it off would do. The
    // one choice of a step which needs one cannot be taken off, and
    // choosing it again changes nothing, so it shows nothing.
    const off = o.chosen && next.length < s.chosen.length;
    const card = h(
      "button",
      {
        type: "button",
        className: `wz-pick${o.invalid ? " wz-flagged" : ""}`,
        onclick: () => {
          if (!blocked) {
            // What is chosen now is the draft's, which a save has moved on
            // before the page is drawn from it: `s` is as it was drawn, so
            // a click in that gap would drop the choice just saved
            const saved = ui.draft.steps.find((x) => x.id === s.id)?.chosen ?? s.chosen;
            const now = ui.picking?.step === s.id ? ui.picking.chosen : saved;
            const chosen = nextFrom(now, now.includes(o.id));
            ui.picking = { step: s.id, chosen };
            choose({ picked: { chosen } });
          }
        },
        "aria-pressed": String(o.chosen),
        "aria-disabled": blocked ? "true" : null,
        ...(!blocked && (off || !o.chosen || s.repeat) ? hoverable(s.id, request, off ? `If you take ${o.label} off` : null) : {}),
      },
      // Its picture, from the game system's art, loaded as it scrolls into
      // view (see An option's picture in docs/page/making-a-character.md)
      o.image
        ? h("img", { className: "wz-art", src: artUrl(o.image), alt: o.label, loading: "lazy", decoding: "async", onerror: hideMissing, ...(o.image_focus === undefined ? {} : { style: `object-position: center ${o.image_focus}%` }) })
        : null,
      h("span", { className: "wz-tick", "aria-hidden": "true" }, o.chosen ? ((o.count ?? 1) > 1 ? `${o.count}×` : "✓") : ""),
      h(
        "strong",
        {},
        o.label,
        // What the scenario suits (see Characters fitting a scenario in docs/dsl/scenarios.md)
        o.preferred ? h("span", { className: "wz-suits", title: o.preferred }, "Suits this scenario") : null,
      ),
      h("span", { className: "wz-cost" }, o.cost ?? ""),
      // The game's own card for it, where its type has one (see An option
      // drawn by its game's card in ENGINE.md); else its short help
      // Its text's first paragraph, and the whole once its ? is opened, or
      // where the step has few options and their help is shown
      o.card
        ? h("span", { className: "wz-card" }, Sheet.form(o.card, { ...OPTION_CARD, brief: !(few || ui.helpOpen === o.id) }))
        : null,
      o.card && (few || ui.helpOpen === o.id) && cardChipsSay(o.card)
        ? h(Prose, { text: cardChipsSay(o.card), className: "wz-desc wz-card-more" })
        : null,
      // A long one (a spell's rules) shows its first paragraph, cut at a
      // few lines, until its More is opened; a few options show it whole
      !o.card && o.short ? h(Prose, { text: o.short, className: "wz-desc", brief: !(few || ui.helpOpen === o.id) }) : null,
      o.help ? h(Prose, { text: o.help, className: `wz-desc wz-more${ui.helpOpen === o.id ? " shown" : ""}` }) : null,
      o.invalid ? h("span", { className: "wz-reason" }, `No longer valid: ${o.unavailable}`) : null,
      // A full step says so once, above its options, not on each: none
      // can be taken until one is taken off, whatever else it needs
      blocked && !full ? h("span", { className: "wz-why-not" }, o.unavailable) : null,
      said.length
        ? h("span", { className: "wz-effects" }, ...said.map((e, i) => h("span", { key: i }, `${e.label} ${e.from} to ${e.to}`)))
        : null,
    );
    const counter = s.repeat && o.chosen
      ? h(
          "span",
          { className: "wz-counter" },
          act("−", () => choose(fewer), "", { "aria-label": `One fewer ${o.label}` }),
          h("span", { className: "wz-count-shown" }, String(o.count ?? 1)),
          act("+", () => {
            if (!blocked) {
              choose(request);
            }
          }, "", { "aria-label": `One more ${o.label}`, "aria-disabled": blocked ? "true" : null }),
        )
      : null;
    const more = few ? null : moreButton(o.id, o.label, o.help || (cardSaysMore(o.card) ? o.label : null) || (!o.card && proseIsLong(o.short ?? "") ? o.label : null));
    // The count, with More, in the card's foot, kept on every card of a
    // step which takes several of one: choosing one shows it there, and
    // moves and squeezes nothing (the user: the card shrank as − 1 +
    // came beside it)
    return h(
      "div",
      { className: "wz-pick-row", key: o.id, ...pointable(o.blocked_by) },
      more || s.repeat ? h("div", { className: "wz-pick-box" }, card, counter, more) : card,
    );
  });
  // What is chosen and not among the rows, because of the search or group
  const shownIds = new Set(ui.options.options.map((o) => o.id));
  const hidden = filtering
    ? s.chosen.filter((id, i) => !shownIds.has(id) && s.chosen.indexOf(id) === i).map((id) => ui.names[`${s.id}\n${id}`] ?? id)
    : [];
  const pager = ui.options.pages > 1
    ? h(
        "div",
        { className: "wz-pager" },
        act("Earlier", () => set({ page: ui.options.page - 1 }), "", { disabled: ui.options.page <= 1 }),
        h("span", { className: "wz-quiet" }, `Page ${ui.options.page} of ${ui.options.pages}`),
        act("Later", () => set({ page: ui.options.page + 1 }), "", { disabled: ui.options.page >= ui.options.pages }),
      )
    : null;
  return h(
    "div",
    { className: "wz-list", key: s.id },
    s.max > 1
      ? h(
          "p",
          {},
          `Choose ${s.max}: ${s.chosen.length} chosen${s.chosen.length >= s.max ? ". Take one off to choose another." : ""}`,
        )
      : null,
    many ? h("div", { className: "wz-filters" }, search, ...(grouped.length ? groups : [])) : null,
    hidden.length
      ? h("p", { className: "wz-quiet wz-hidden-chosen" }, `Chosen, and left out by what you typed or pressed: ${hidden.join(", ")}.`)
      : null,
    rows.length
      ? h("div", { className: `wz-picks${few ? " wz-few" : ""}` }, ...rows)
      : h("p", { className: "wz-quiet" }, "Nothing matches that."),
    pager,
  );
}

// A picture in the draft's game system's art folder.
export const artUrl = (image) => `art/${encodeURIComponent(ui.draft.system)}/${encodeURIComponent(image)}`;

/** A portrait chosen, by its id, as something to draw: one of the game's
 * own, `art:` and a file's name (from what the step offers, or its file's
 * name if it no longer offers it), or one of the player's library. */
export const portraitOf = (id, step) => {
  if (!id) {
    return null;
  }
  if (id.startsWith("art:")) {
    const offer = step?.offered?.find((o) => o.id === id);
    const file = id.slice(4);
    return { url: artUrl(file), label: offer?.label ?? file.replace(/\.[a-z0-9]+$/i, "").replace(/[_-]/g, " ") };
  }
  return ui.pictures?.find((a) => a.id === id) ?? null;
};

// What is left of a budget, as its game writes it, e.g. "85 gp 5 sp".
export const left = (b) => b.left_shown ?? b.left;

// Each die as the server says it: its number, or its symbols, and an
// explosion marked with `!` (see Dice in docs/dsl/dice.md).
const shown = (result) => (result.shown && result.shown.length ? result.shown : result.faces.map(String));

// Dice as a newcomer says them: "4d6kh3" is "4d6, keep the highest 3", and
// one throw of a die the game declares, "1d[d66]", is "d66". What is not plain
// dice with a keep is left as written.
const diceWords = (dice) => {
  // A die the game declares, "1d[d66]": its own name, "d66", for one throw
  const own = /^(\d+)d\[(\w+)\]$/.exec(String(dice).trim());
  if (own) {
    return Number(own[1]) === 1 ? own[2] : `${own[1]} × ${own[2]}`;
  }
  const m = /^(\d+d\d+)(?:k([hl])(\d+))?$/.exec(String(dice).trim());
  if (!m || !m[2]) {
    return dice;
  }
  const n = Number(m[3]);
  return `${m[1]}, keep the ${m[2] === "h" ? "highest" : "lowest"}${n === 1 ? "" : ` ${n}`}`;
};

export function rollStep(s) {
  const r = s.roll;
  const roll = (keep) => {
    if (ui.sending || ui.pending) {
      return null;
    }
    const url = path(`/steps/${s.id}/roll`);
    const body = { revision: ui.draft.revision, keep };
    return send(() => api(url, null, { method: "POST", body }));
  };
  const result = r.result;
  // A step rolled several times shows each throw, with the dice it
  // dropped crossed out, and keeps the totals, highest first unless the
  // step keeps them in the order thrown.
  const each = result?.each ?? [];
  const ordered = each.map((e) => Number(e.total));
  const totals = (r.ordered ? ordered : ordered.sort((a, b) => b - a)).join(", ");
  const kept = each.length ? totals : `${result?.total} ${r.unit}`;
  const throwRow = (e, n) =>
    h(
      "div",
      {
        // A new roll is new dice, which tumble in; one kept is left alone
        key: `${n}:${e.shown.join(",")}`,
        className: "wz-dice wz-throw",
        role: "img",
        "aria-label": `Rolled ${e.shown.map((f, i) => (e.kept[i] ? f : `${f}, dropped`)).join(", ")}: ${e.total}`,
      },
      ...e.shown.map((f, i) =>
        h("span", { className: `wz-die${e.kept[i] ? "" : " wz-dropped"}`, style: `animation-delay:${(n * e.shown.length + i) * 40}ms` }, f)
      ),
      h("strong", { className: "wz-throw-total" }, `= ${e.total}`),
    );
  return h(
    "div",
    { className: "wz-list", key: s.id },
    result && each.length
      ? h(
          "div",
          {},
          ...each.map(throwRow),
          h("p", {}, h("strong", {}, totals), h("span", { className: "wz-quiet" }, `, from ${result.dice}, ${each.length} times`)),
        )
      : null,
    result && !each.length
      ? h(
          "div",
          {},
          h(
            "div",
            { key: shown(result).join(","), className: "wz-dice", role: "img", "aria-label": `Rolled ${shown(result).join(", ")}, total ${result.total}` },
            ...shown(result).map((f, i) => h("span", { className: "wz-die", style: `animation-delay:${i * 40}ms` }, f)),
          ),
          h("p", {}, h("strong", {}, `${result.total} ${r.unit}`), h("span", { className: "wz-quiet" }, `, from ${result.dice}`)),
        )
      : null,
    r.due ? act(`Roll ${diceWords(r.dice)}`, () => roll(false), "main") : null,
    r.stale
      ? h(
          "div",
          { className: "wz-list" },
          h("p", {}, `${r.because ?? "Something has changed since this was rolled"}, so the dice are now ${diceWords(r.dice)}. Keep what you have, or take the one new roll this gives you.`),
          h("div", { className: "buttons" }, act(`Roll ${diceWords(r.dice)}`, () => roll(false), "main"), act(`Keep ${kept}`, () => roll(true))),
        )
      : null,
    result && !r.stale && r.rerolls_left > 0
      ? act(`Roll again (${r.rerolls_left} left)`, () => roll(false))
      : null,
    result && !r.stale ? h("p", { className: "wz-quiet" }, "This stays, however often you come back.") : null,
    ui.draft.log.length
      ? h("details", { id: "wz-log", ref: opened(ui.logOpen), ontoggle: (event) => { ui.logOpen = event.currentTarget.open; } }, h("summary", {}, "Log"), h("ul", {}, ...keysOf(ui.draft.log).map((key, i) => h("li", { key }, ui.draft.log[i]))))
      : null,
  );
}

export function reviewStep() {
  const d = ui.draft;
  // What happens to what is left, in a player's words (A human QA pass, 24)
  const words = {
    must_spend: (b) => `${b.label} left: ${left(b)}. It must all be spent before you finish.`,
    lost: (b) => `${b.label} left: ${left(b)}. It is lost when you finish.`,
    carried: (b) => `${b.label} left: ${left(b)}. The character keeps it.`,
  };
  const unspent = d.budgets.filter((b) => Number(b.left) > 0);
  const problems = keysOf(d.problems.map((p) => `${p.step}:${p.label}: ${p.text}`));
  // The portrait chosen, if the game asks for one and it is drawn
  const portraitStep = d.steps.find((s) => s.kind === "picture" && !designOf() && (!d.editing || editsPortrait()));
  const shownPicture = d.editing ? (editsPortrait() ? ui.editedPortrait?.picture : null) : portraitStep?.picture;
  const portrait = portraitOf(shownPicture, portraitStep);
  return h(
    "div",
    { className: "wz-list", key: "review" },
    portraitStep
      ? h(
          "div",
          { className: "wz-review-portrait" },
          portrait ? h("img", { className: "wz-portrait-image", src: portrait.url, alt: `${portraitStep.label}: ${portrait.label}` }) : null,
          h("p", {}, portrait ? `${portraitStep.label}: ${portrait.label}. ` : `${portraitStep.label}: for later. `, act(portrait ? "Change" : "Choose one", () => go(portraitStep.id), "wz-link")),
        )
      : null,
    d.problems.length
      ? h(
          "div",
          {},
          h("h3", {}, `${plural(d.problems.length, "thing")} to put right`),
          h(
            "ul",
            { className: "wz-problems" },
            ...d.problems.map((p, i) => h("li", { key: problems[i] }, act(`${p.label}: ${p.text}`, () => go(p.step), "wz-link"))),
          ),
        )
      : h("p", {}, "Nothing to put right."),
    unspent.length
      ? h("div", {}, h("h3", {}, "Left over"), ...unspent.map((b) => h("p", { key: b.id }, words[b.unspent](b))))
      : null,
    // Where it goes against what its scenario prefers: allowed, and the
    // GM sees it (see Characters fitting a scenario in docs/dsl/scenarios.md)
    d.against?.length
      ? h(
          "div",
          { className: "wz-against", id: "wz-against" },
          h("h3", {}, "Not what the scenario suits"),
          ...d.against.map((text) => h("p", { key: text }, text)),
          h("p", { className: "wz-quiet" }, "You may choose so. The GM will see it."),
        )
      : null,
    // What a step started with, which the player took off: a kit's armour
    // pressed again (see Choice processes in docs/dsl/choice-processes.md)
    ...d.steps
      .filter((s) => s.taken_off?.length)
      .map((s) =>
        h(
          "p",
          { key: `off-${s.id}`, className: "wz-taken-off" },
          act(
            // What is chosen in its place is a swap, not a loss
            s.taken_for?.length
              ? `${s.label}: ${listWords(s.taken_for)} in place of ${listWords(s.taken_off)}, which ${s.taken_off.length > 1 ? "were" : "was"} there at the start.`
              : `${s.label}: ${s.taken_off.join(", ")}, there at the start, ${s.taken_off.length > 1 ? "are" : "is"} taken off.`,
            () => go(s.id),
            "wz-link",
          ),
        ),
      ),
    // Where Finish sends it, for a seat
    !d.editing && ui.seatInfo && !designOf()
      ? h(
          "p",
          { className: "wz-quiet wz-finish-goes", key: "goes" },
          ui.seatInfo.automatic
            ? `Finish puts this character in your library and in ${possessive(ui.seatInfo.name)} seat${ui.seatInfo.worldName ? ` in ${ui.seatInfo.worldName}` : ""}.`
            : `Finish puts this character in your library and offers it for ${possessive(ui.seatInfo.name)} seat${ui.seatInfo.worldName ? ` in ${ui.seatInfo.worldName}` : ""}. The GM says yes first: until then it waits there, and you can withdraw it.`,
        )
      : null,
    d.editing
      ? changeList(d.editing)
      : h(
          "p",
          { className: "wz-quiet" },
          `The whole sheet is ${ui.form ? "below" : "beside this"}. ${designOf() ? "Once it is in the design, Edit in the design's Party changes these choices, and Add a level gains one." : "Once finished, Edit in your library changes your choices."}`,
        ),
  );
}

// An edit of a finished character (see Editing a character in play in docs/engine/characters.md): what it changes on the
// character as play has left it, worked out by the server.

function changeList(editing) {
  const c = editing.change;
  if (!c) {
    return h("p", { className: "wz-reason" }, editing.problem ?? "What this changes cannot be worked out.");
  }
  const lines = [
    ...c.values.map((v) => `${v.label} ${v.was} → ${v.will}${v.because ? `, from ${v.because}` : ""}`),
    ...c.removed.map((i) => `Loses ${i.label}`),
    ...c.added.map((i) => `Gains ${i.label}`),
  ];
  const answer = (attribute, keep) => () => {
    if (ui.sending || ui.pending) {
      return null;
    }
    const url = path(`/clashes/${encodeURIComponent(attribute)}`);
    return send(() => api(url, null, { method: "PUT", body: { revision: ui.draft.revision, keep } }));
  };
  return h(
    "div",
    { className: "wz-change", id: "wz-change" },
    h("h3", {}, "What changes"),
    lines.length
      ? h("ul", {}, ...keysOf(lines).map((key, i) => h("li", { key }, lines[i])))
      : h("p", {}, "Nothing yet. Change a choice, and what it changes is listed here."),
    ...c.clashes.map((k) =>
      h(
        "div",
        { className: "wz-clash", key: k.attribute },
        h("p", {}, `${k.label}: was ${k.made} when made, is ${k.now} now, and the edit gives ${k.edit}. Which to keep?`),
        h(
          "div",
          { className: "buttons" },
          act(`Keep ${k.now}`, answer(k.attribute, "now"), k.answer === "now" ? "main" : "", { "aria-pressed": String(k.answer === "now") }),
          act(`Take ${k.edit}`, answer(k.attribute, "edit"), k.answer === "edit" ? "main" : "", { "aria-pressed": String(k.answer === "edit") }),
        ),
      )
    ),
    c.notes.length ? h("ul", { className: "wz-quiet" }, ...keysOf(c.notes).map((key, i) => h("li", { key }, c.notes[i]))) : null,
    c.problems.length ? h("ul", { className: "wz-problems wz-reason" }, ...keysOf(c.problems).map((key, i) => h("li", { key }, c.problems[i]))) : null,
    h(
      "p",
      { className: "wz-quiet" },
      editing.applies
        ? "Play is kept: what was lost or spent stays so. Apply changes the character at once."
        // Said as the engine does it: an automatic GM applies a request at
        // once, with nobody to send it back (see Edits on an offer in docs/engine/characters.md)
        : session?.summary?.gm === "auto"
          ? "Play is kept: what was lost or spent stays so. This world's GM is automatic, so the rules apply this as you finish."
          : "Play is kept: what was lost or spent stays so. The GM applies this, or sends it back.",
    ),
  );
}
