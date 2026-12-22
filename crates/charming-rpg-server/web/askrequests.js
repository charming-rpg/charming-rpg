// A player asks the GM for a roll of their own choosing, "Ask for a check...",
// and the GM approves it, with values of their own, or refuses it (see Asks
// a player may ask for in PAGE.md).
import { act } from "./actions.js";
import { dialog, el, session } from "./app.js";
import { focusFirst, show } from "./dialogs.js";
import { field, nameOf, paramField, sent, stays, wanting } from "./entities.js";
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
  const made = offer.params.map((p) => paramField(session.table, p));
  const note = el("input", { type: "text", maxLength: 300, placeholder: "e.g. Hssik, while he talks" });
  const said = el("p", { className: "said error", role: "alert" });
  const fields = el("div", {}, ...made.map((m) => m.control), field("What it is about (optional)", note));
  show(
    `Ask the GM for a ${offer.label.toLowerCase()}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          if (wanting(made, said, fields)) {
            return;
          }
          const values = Object.fromEntries(offer.params.map((p, i) => [p.name, made[i].read()]));
          act(async () => {
            const body = { ask: offer.ask, values, note: note.value };
            const asked = await sent(request("/asks/requests", { method: "POST", body }));
            if (stays(asked, said, fields)) {
              return asked;
            }
            dialog.close();
            return asked;
          });
        },
      },
      el("p", { className: "hint" }, "The GM sets how hard it is, and answers when ready."),
      fields,
      el("button", { type: "submit", className: "main" }, "Ask the GM"),
    ),
  );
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
  const made = offer.params.map((p) => paramField(table, r.values[p.name] ? { ...p, default: r.values[p.name] } : p));
  const said = el("p", { className: "said error", role: "alert" });
  const fields = el("div", {}, ...made.map((m) => m.control));
  show(
    `${r.text} for ${nameOf(table, r.entity)}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          if (wanting(made, said, fields)) {
            return;
          }
          const values = Object.fromEntries(offer.params.map((p, i) => [p.name, made[i].read()]));
          act(async () => {
            const answer = await sent(request(`/asks/requests/${r.id}/approve`, { method: "POST", body: { values } }));
            if (stays(answer, said, fields)) {
              return answer;
            }
            dialog.close();
            return answer;
          });
        },
      },
      el("p", { className: "hint" }, r.note ? `Asked: ${r.note}.` : "Change anything you like."),
      fields,
      el("button", { type: "submit", className: "main" }, "Approve and ask"),
    ),
  );
  focusFirst();
}
