// The GM's screen: asking players for rolls and choices, and secret rolls.
import { act, inputStep, nowDoing } from "./actions.js";
import { DICE, dialog, el, session } from "./app.js";
import { focusFirst, ordinal, show } from "./dialogs.js";
import { field, nameOf, paramField, select, sent, stays, wanting } from "./entities.js";
import { render } from "./play.js";
import { info, problem, request } from "./world.js";
import { h } from "./vdom.js";

/** The GM's box for running something secretly: its rolls and what it
 *  works out are the GM's alone (see Secret rolls in docs/engine/visibility.md). */
export function secretBox(box) {
  return el(
    "label",
    { className: "choice" },
    box,
    " Secret: only you see its rolls and messages; what it changes is seen as ever",
  );
}

/** The GM asks for a roll: one of `offers`, of each of `on`, with its
 *  values given once, and Secret ticked where the ask says. Secretly,
 *  nobody is asked: the GM chooses each one's inputs, and each is answered
 *  at once with them. */
export function askDialog(title, offers, on, table = session.table) {
  const picker = select(offers.map((a) => [a.ask, a.label]), offers[0].ask);
  const fields = el("div", {});
  const secret = el("input", { type: "checkbox" });
  const said = el("p", { className: "said error", role: "alert" });
  let reads = [];
  let made = [];
  const chosen = () => {
    const ask = offers.find((a) => a.ask === picker.value);
    made = ask.params.map((p) => paramField(table, p));
    reads = ask.params.map((p, i) => [p.name, made[i].read]);
    secret.checked = ask.secret;
    fields.replaceChildren(
      el("p", { className: "list-label" }, `Of each ${ask.on} of: ${on.map((id) => nameOf(table, id)).join(", ")}`),
      ...made.map((m) => m.control),
    );
  };
  picker.onchange = chosen;
  chosen();
  show(
    title,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          if (wanting(made, said, fields)) {
            return;
          }
          const values = Object.fromEntries(reads.map(([name, read]) => [name, read()]));
          const label = picker.selectedOptions[0]?.textContent ?? picker.value;
          const ask = picker.value;
          const send = (inputs) =>
            act(async () => {
              const body = { ask, on, values, secret: secret.checked };
              if (secret.checked) {
                body.inputs = inputs;
              }
              const asked = await sent(request("/asks", { method: "POST", body }));
              if (stays(asked, said, fields)) {
                return asked;
              }
              dialog.close();
              if (asked.kind === "accepted" && asked.left_out.length) {
                info(`${label}: left out ${asked.left_out.map((id) => nameOf(table, id)).join(", ")}, which it is not for.`);
              }
              return asked;
            });
          if (!secret.checked) {
            return send({});
          }
          secretInputs(ask, label, values, on, table).then((inputs) => inputs && send(inputs));
        },
      },
      offers.length > 1 ? field("Ask", picker) : null,
      fields,
      secretBox(secret),
      el("button", { type: "submit", className: "main" }, "Ask"),
    ),
  );
  focusFirst();
}

/** Who sees what came of the GM's own ask: everyone, the player and the
 *  GM, or the GM alone, asked secretly (see The GM's own asks in docs/engine/gm.md). */
const SEEN = [
  ["everyone", "Everyone"],
  ["player", "The player and me"],
  ["gm", "Only me: nobody is asked, and it is rolled at once"],
];

/** The GM's own ask of a die, a roll on a table or a card, `what` as the
 *  server takes it, called `label`: of the characters in seats ticked,
 *  those selected in The world ticked to begin with, or the one seat where
 *  there is one; with a reason the player reads, and who sees what came of
 *  it. */
export function askForDialog(what, label, table = session.table) {
  const seats = (table?.entities ?? []).filter((e) => e.seat);
  const picked = seats.filter((e) => session.selected?.has(e.id));
  const ticked = new Set((picked.length ? picked : seats.length === 1 ? seats : []).map((e) => e.id));
  const boxes = seats.map((e) => {
    // The box is named for its character, as its label named it before, so a
    // screen reader still says whose it is
    const box = el("input", { type: "checkbox", value: String(e.id), ariaLabel: nameOf(table, e.id) });
    box.checked = ticked.has(e.id);
    // A click on the name chooses that one alone; the box itself ticks or
    // unticks, to choose several
    const only = el("button", {
      type: "button",
      className: "link-like",
      ariaLabel: `Only ${nameOf(table, e.id)}`,
      title: `Only ${nameOf(table, e.id)}: everyone else is left out`,
      onclick: () => boxes.forEach(([id, other]) => {
        other.checked = id === e.id;
      }),
    }, nameOf(table, e.id));
    return [e.id, box, el("span", { className: "choice" }, box, " ", only)];
  });
  const reason = el("input", { type: "text", maxLength: 300, placeholder: "e.g. Fate: how does the ferryman take you?" });
  const seen = select(SEEN, "everyone");
  const said = el("p", { className: "said error", role: "alert" });
  const who = el(
    "fieldset",
    { className: "ask-for-who" },
    el("legend", {}, what.kind === "card" ? "Who draws" : "Who rolls"),
    ...(boxes.length
      ? [
        ...boxes.map(([, , l]) => l),
        el("p", { className: "hint" }, "Click a name to choose them alone, or tick boxes to choose several."),
        el("button", {
          type: "button",
          className: "small",
          onclick: () => boxes.forEach(([, box]) => {
            box.checked = true;
          }),
        }, "Everyone"),
      ]
      : [el("p", { className: "hint" }, "Nobody plays a character here yet.")]),
  );
  show(
    `Ask for ${label}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          const on = boxes.filter(([, box]) => box.checked).map(([id]) => id);
          if (!on.length) {
            if (!said.isConnected) {
              who.after(said);
            }
            said.textContent = what.kind === "card" ? "Tick who draws." : "Tick who rolls.";
            return;
          }
          act(async () => {
            const body = { on, what, reason: reason.value, seen: seen.value };
            const asked = await sent(request("/asks/gm", { method: "POST", body }));
            if (!stays(asked, said, who)) {
              dialog.close();
            }
            return asked;
          });
        },
      },
      who,
      field("Reason ", reason),
      field("Who sees what comes of it ", seen),
      el("button", { type: "submit", className: "main" }, "Ask"),
    ),
  );
  focusFirst();
}

/** The GM's choice of each one's inputs for a secret ask, before asking,
 *  as a player chooses their own as they answer: one after another, for
 *  each of `on` in turn. One the ask is not for is passed by, as asking
 *  leaves it out. Null if something chosen does not fit. */
async function secretInputs(ask, label, values, on, table) {
  const chosen = {};
  for (const id of on) {
    const inputs = {};
    for (;;) {
      let choosing;
      try {
        choosing = await request("/asks/choices", { method: "POST", body: { ask, entity: id, values, inputs } });
      } catch (e) {
        problem(e.message);
        render();
        return null;
      }
      const next = choosing.next;
      if (!next) {
        if (choosing.refused && Object.keys(inputs).length) {
          dialog.close();
          problem(choosing.refused);
          render();
          return null;
        }
        if (!choosing.refused && Object.keys(inputs).length) {
          chosen[id] = inputs;
        }
        break;
      }
      inputs[next.name] = await new Promise((resolve) =>
        show(`${nameOf(table, id)}: ${label}`, ...inputStep(next, choosing.refused ?? null, resolve)));
    }
  }
  return chosen;
}

/** How this browser's player last chose to roll, the computer by default. */
export function diceChoice() {
  try {
    return localStorage.getItem(DICE) === "own" ? "own" : "generator";
  } catch {
    return "generator";
  }
}

/** Answers an open ask, choosing its inputs in turn as an action's are,
 *  then rolling with `dice`: "generator" or "own". */
export async function answerAsk(open, dice) {
  if (!session.gm) {
    try {
      localStorage.setItem(DICE, dice);
    } catch {
      // Remembering is a convenience.
    }
  }
  const inputs = {};
  nowDoing(`For: ${open.question}`);
  const step = async () => {
    let choosing;
    try {
      choosing = await request(`/asks/${open.id}/choices`, { method: "POST", body: { inputs } });
    } catch (e) {
      problem(e.message);
      return render();
    }
    if (!choosing.next) {
      dialog.close();
      if (choosing.refused) {
        problem(choosing.refused);
        return render();
      }
      await act(() => request(`/asks/${open.id}/answer`, { method: "POST", body: { inputs, dice } }));
      // A card drawn is shown, with its picture and words
      if (open.draws) {
        await showDrawn(open);
      }
      return;
    }
    show(open.question, ...inputStep(choosing.next, choosing.refused ?? null, (input) => {
      inputs[choosing.next.name] = input;
      step();
    }));
  };
  await step();
}

/** The card drawn for the GM's ask of `open`, in the dialog, as the GM's
 *  list of who drew lately has it; nothing if none was drawn, as the deck
 *  and its discard were empty, which the Log says. */
async function showDrawn(open) {
  let lately;
  try {
    lately = (await request("/asks/lately?limit=5")).lately;
  } catch {
    return;
  }
  const drawn = lately.find((l) => l.entity === open.entity && l.what.kind === "card");
  if (drawn?.card) {
    show(`${drawn.who} drew ${drawn.card.name}`, cardFigure(drawn.card));
  }
}

/** A card drawn, with its picture and its words, or `small`, its picture
 *  alone, as a list which says its name beside it has it; nothing small for
 *  a card with no picture. */
export function cardFigure(card, small = false) {
  const system = encodeURIComponent(session.summary?.system ?? "");
  if (small) {
    return card.image ? el("figure", { className: "drawn-card small" }, el("img", { src: `art/${system}/${encodeURIComponent(card.image)}`, alt: "" })) : null;
  }
  return el(
    "figure",
    { className: "drawn-card" },
    card.image ? el("img", { src: `art/${system}/${encodeURIComponent(card.image)}`, alt: "" }) : null,
    el(
      "figcaption",
      {},
      el("strong", {}, card.name),
      card.description ? el("span", {}, card.description) : null,
    ),
  );
}

/** The GM withdraws an open ask. */
export function withdrawAsk(open) {
  act(() => request(`/asks/${open.id}`, { method: "DELETE" }));
}

/** A throw of the player's own dice: a box for each die, or a declared
 *  die's faces to choose from, and Enter (see Real dice in docs/engine/randomness.md). */
export function facesForm(prompt) {
  const controls = prompt.dice.map((die, i) => {
    const label = `${ordinal(i + 1)} ${die.die}`;
    const key = `${prompt.id}:${i}`;
    const control = die.faces?.length
      ? h("select", { key, "aria-label": label, "data-face": "" }, ...die.faces.map((f, n) => h("option", { value: String(n + 1) }, f)))
      : h("input", {
        key,
        type: "number",
        min: 1,
        max: die.sides,
        step: 1,
        required: true,
        inputMode: "numeric",
        className: "face",
        "aria-label": label,
        "data-face": "",
      });
    return [h("span", { key: `${key}:label` }, label), control];
  });
  return h(
    "form",
    {
      className: "buttons faces",
      onsubmit: (event) => {
        event.preventDefault();
        const faces = [...event.currentTarget.querySelectorAll("[data-face]")].map((c) => Number(c.value));
        act(() => request("/prompt", { method: "POST", body: { prompt: prompt.id, faces } }));
      },
    },
    ...controls.flat(),
    h("button", { type: "submit", className: "main", disabled: session.busy }, "Enter"),
  );
}

/** Each selected entity joins the turns, in entity order. */
export function joinSelected(table) {
  const taking = new Set(session.summary.turns?.participants ?? []);
  const joining = table.entities.filter((e) => session.selected.has(e.id) && !taking.has(e.id));
  act(async () => {
    let last = { kind: "accepted" };
    for (const row of joining) {
      last = await request("/encounters/current", { method: "POST", body: { join: row.id } });
      if (last.kind !== "accepted") {
        break;
      }
    }
    return last;
  });
}
