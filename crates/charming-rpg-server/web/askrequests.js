// A player asks the GM for a roll of their own choosing, "Ask for a check...",
// and the GM approves it, with values of their own, or refuses it (see Asks
// a player may ask for in PAGE.md).
import { act } from "./actions.js";
import { el, session } from "./app.js";
import { askValues, focusFirst } from "./dialogs.js";
import { field, nameOf } from "./entities.js";
import { request } from "./world.js";
import { h } from "./vdom.js";

/** The player's buttons, one for each ask the game lets them ask the GM for,
 * under their actions, in a fight too: the GM decides when. */
export function askForButtons() {
  const { summary, gm } = session;
  if (gm || summary?.watching) {
    return [];
  }
  return (session.askOffers ?? []).map((offer) =>
    h(
      "button",
      { type: "button", className: "ask-the-gm", disabled: session.busy, onclick: () => askTheGm(offer) },
      `Ask for a ${offer.label.toLowerCase()}…`,
    )
  );
}

/** The box of what the player chooses of the ask, and what it is about. */
function askTheGm(offer) {
  const note = el("input", { type: "text", maxLength: 300, placeholder: "e.g. Hssik, while he talks" });
  askValues(`Ask the GM for a ${offer.label.toLowerCase()}`, {
    table: session.table,
    params: offer.params,
    more: [field("What it is about (optional)", note)],
    above: el("p", { className: "hint" }, "The GM sets how hard it is, and answers when ready."),
    main: "Ask the GM",
    send: (values) => request("/asks/requests", { method: "POST", body: { ask: offer.ask, values, note: note.value } }),
  });
  focusFirst();
}

/** The banner's lines for requests: the GM's, to approve or refuse, and
 * the player's own, which wait. */
export function askRequestWaits({ line, control }) {
  const { gm, table } = session;
  for (const r of session.askRequests ?? []) {
    const about = r.note ? `, ${r.note}` : "";
    if (gm) {
      const who = table ? nameOf(table, r.entity) : "A player";
      line(
        `${who} asks for ${r.text}${about}.`,
        control("Approve", () => approving(r), "main"),
        control("Refuse", () => refusing(r)),
      );
    } else if (r.yours) {
      line(`You asked the GM for ${r.text}${about}. It waits for the GM.`);
    }
  }
}

function refusing(r) {
  return act(() => request(`/asks/requests/${r.id}/refuse`, { method: "POST", body: {} }));
}

/** The GM approves: every value of the ask, the player's as they chose them,
 * for the GM to change, such as the DC the player is never asked for. */
function approving(r) {
  const { table } = session;
  const offer = (table?.asks ?? []).find((a) => a.ask === r.ask);
  if (!offer) {
    return act(() => request(`/asks/requests/${r.id}/approve`, { method: "POST", body: {} }));
  }
  askValues(`${r.text} for ${nameOf(table, r.entity)}`, {
    table,
    params: offer.params.map((p) => (r.values[p.name] ? { ...p, default: r.values[p.name] } : p)),
    above: el("p", { className: "hint" }, r.note ? `Asked: ${r.note}.` : "Change anything you like."),
    main: "Approve and ask",
    send: (values) => request(`/asks/requests/${r.id}/approve`, { method: "POST", body: { values } }),
  });
  focusFirst();
}
