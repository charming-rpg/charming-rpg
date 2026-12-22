// Asking the server's operator to remove one's own account (see Asking the
// operator to remove an account in docs/server/signing-in.md): from the
// first screen, confirmed once, kept as a request the operators see on
// Operator functions, which the user can take back while it waits, and
// which the operator may turn down. What goes with the account is what
// What is kept about you says (welcome/kept.md).
import { api, button, dialog, el, named } from "./app.js";
import { show } from "./dialogs.js";
import { sentence, showStart } from "./library.js";
import { account } from "./signin.js";
import { h, hbutton } from "./vdom.js";

const when = (ms) => new Date(ms).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });
const mine = () => `/users/${encodeURIComponent(account.user.id)}/removal-request`;

/** Says what removing the account takes, and asks the operator only on a
 * second press. */
export function askRemoval() {
  const ask = hbutton("Ask the operator", async () => {
    try {
      await api(mine(), null, { method: "PUT" });
    } catch (e) {
      dialog.close();
      showStart(sentence(e.message));
      return;
    }
    dialog.close();
    showStart(null, "You have asked the server's operator to remove your account. Nothing is removed yet: you can take the request back here until they do.");
  }, "main danger");
  show(
    "Remove my account?",
    h("p", {}, "This asks the server's operator to remove your account. It is not done at once: they may turn it down, and you can take the request back until they remove it. When they do, these go for good:"),
    h(
      "ul",
      {},
      h("li", {}, "your library: your characters, unfinished characters, designs, saved dice pools, pictures and sounds"),
      h("li", {}, "your places in worlds, and anything you signed there"),
    ),
    h("p", { className: "hint" }, "What your characters did stays in each world's history, and a character of yours seated in a world stays there for its GM. You could still sign in again, as a new user with nothing."),
    h("div", { className: "buttons" }, ask, hbutton("Cancel", () => dialog.close())),
  );
}

/** The first screen's button, and where the request is said, which fills
 * once the server has answered. */
export function removalControls() {
  const status = el("span", { className: "removal-status", role: "status" });
  const ask = named(button("Remove my account…", askRemoval), "Remove my account");
  api(mine())
    .then((now) => {
      if (now.asked) {
        status.replaceChildren(
          `You asked the operator to remove your account on ${when(now.asked)}. It is not done yet. `,
          button("Take the request back", () => settle(status, "You took the request back.")),
        );
      } else if (now.turned_down) {
        status.replaceChildren(
          `The operator turned down your request to remove your account on ${when(now.turned_down)}. `,
          button("Dismiss", () => settle(status, "")),
        );
      }
    })
    .catch(() => {});
  return { ask, status };
}

async function settle(status, said) {
  try {
    await api(mine(), null, { method: "DELETE" });
    status.textContent = said;
  } catch (e) {
    status.textContent = sentence(e.message);
  }
}
