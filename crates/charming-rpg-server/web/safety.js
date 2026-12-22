// The table's safety tools (see Safety tools in docs/page/playing.md): the world's lines
// and veils, set by the GM and added by anyone, the scenario's content
// notes beside them, and the X-card and the pause, which the GM hears with
// no name.
import { api, button, dialog, el, named, session } from "./app.js";
import { show } from "./dialogs.js";
import { render } from "./play.js";
import { account } from "./signin.js";
import { info, request } from "./world.js";
import { agreementsSection, readAgreements } from "./agreements.js";
import { h, hbutton, hnamed } from "./vdom.js";

/** The pages tables use, each by its makers, linked where they publish it
 * and never copied: each is its makers' work. */
export const TOOLS = [
  { name: "Consent in Gaming", by: "Monte Cook Games", href: "https://www.montecookgames.com/consent-in-gaming/", about: "a checklist each player fills in before play, of what they want, what is fine veiled, and what is out" },
  { name: "TTRPG Safety Toolkit", by: "Kienna Shaw and Lauren Bryant-Monk", href: "https://ttrpgsafetytoolkit.com/", about: "many tools gathered, with how to use them, Lines and Veils among them" },
  { name: "X-Card", by: "John Stavropoulos", href: "https://docs.google.com/document/d/1SB0jsx34bWHZWbnNIVVuMjhDkrdFGo1_hSC2BWPlI3A/edit", about: "tap it to take out what is happening, with no reason needed" },
  { name: "Script Change", by: "Beau Jágr Sheldon", href: "https://briebeau.com/thoughty/script-change/", about: "rewind, fast forward and pause, as a film is" },
  { name: "Lines and Veils", by: "Ron Edwards", href: "https://ttrpgsafetytoolkit.com/", about: "first written in Sex & Sorcery, and described in the TTRPG Safety Toolkit" },
];

/** What each signal is called, as the GM is told it. */
const SIGNALS = { "x-card": "the X-card", pause: "Pause" };

/** A scenario's content notes, as the server marked them against the
 * world's lines and veils: each marked where it meets one. Used for the
 * Safety setting and for the scenarios a next chapter may be, so there is one
 * way of marking them. */
export function notesList(notes) {
  return el(
    "ul",
    {},
    ...notes.map((n) => el("li", { className: n.meets ? "meets" : "" }, n.text, n.meets ? el("strong", {}, ` meets a ${n.meets} of this world`) : null)),
  );
}

/** What the last change said was wrong, shown in the setting. */
let safetySaid = "";

/** Reads the world's lines, veils and notes, and for the GM, its signals.
 * A world which cannot say has none. */
export async function readSafety(world) {
  try {
    world.safety = await api(`${world.path}/safety`, world.token);
  } catch {
    world.safety = null;
  }
  // Its agreements, read with it, as a change to them is told as one to
  // Safety (see Agreements recorded and signed in MVP62.md)
  await readAgreements(world);
}

/** Whether this screen is told of the X-card and Pause: the GM's, and with an
 * automatic GM, where nobody else is there to hear them, every screen, a
 * table display too. */
function hearsSignals(safety) {
  return Array.isArray(safety?.signals) && (safety.automatic === true || (session.gm && session.display == null));
}

/** How many times anything has been tapped, of what has not been seen. */
function tapped(safety) {
  return (safety?.signals ?? []).reduce((n, s) => n + s.count, 0);
}

/** Reads them again as they change, or as a signal comes, which the GM is
 * told of at once. */
export async function safetyChanged(world) {
  const before = tapped(world.safety);
  await readSafety(world);
  if (session !== world) {
    return;
  }
  if (hearsSignals(world.safety) && session.display == null && tapped(world.safety) > before) {
    info(`${signalWords(world.safety.signals)}. Nobody is told who.`);
  }
  render();
  if (dialog.open && document.getElementById("dialog-title").textContent === "Safety") {
    showSafety();
  }
}

/** "Someone tapped the X-card", and what else was, for the GM. */
function signalWords(signals) {
  return signals
    .map((s) => `Someone tapped ${SIGNALS[s.kind] ?? s.kind}${s.count > 1 ? ` (${s.count} times)` : ""}`)
    .join("; ");
}

/** When, as the time of day here, e.g. "20:14". */
function timeOf(ms) {
  return new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

/** At the head of the screen: a signal not yet seen, which cannot be
 * missed, for the GM, or for everyone where the GM is automatic; and for the
 * GM, the world's lines and veils at a glance. */
export function safetyNotices() {
  const safety = session.safety;
  if (!safety || !hearsSignals(safety)) {
    return [];
  }
  const shown = [];
  const signals = safety.signals ?? [];
  if (signals.length > 0) {
    const last = Math.max(...signals.map((s) => s.last));
    const table = safety.automatic === true;
    shown.push(
      h(
        "div",
        { className: "safety-signal", role: "alert" },
        h("strong", {}, `${signalWords(signals)}.`),
        table
          ? ` Last at ${timeOf(last)}. Nobody is told who. Take out what is happening, or stop for a moment, and talk as a table about how to go on. Anyone may clear this when you have.`
          : ` Last at ${timeOf(last)}. Nobody is told who. Take out what is happening, or stop for a moment, and ask the table how to go on.`,
        hbutton(table ? "Carry on" : "Seen", seenSignals, "main"),
      ),
    );
  }
  const items = safety.items ?? [];
  // Never on a table display, which the players see
  if (session.gm && session.display == null && items.length > 0) {
    const of = (kind) => items.filter((i) => i.kind === kind).map((i) => i.text).join(", ");
    const parts = [
      of("line") ? `Lines: ${of("line")}` : null,
      of("veil") ? `Veils: ${of("veil")}` : null,
    ].filter(Boolean);
    shown.push(h("p", { className: "safety-glance" }, parts.join(" · ")));
  }
  return shown;
}

/** The title bar's buttons: Safety for everyone, and the X-card and Pause
 * for the players, whom the GM hears with no name. */
export function safetyButtons() {
  if (session.display != null) {
    return [];
  }
  return [
    hbutton("Safety", safetySettings),
    session.gm ? null : hnamed(hbutton("X-card", () => tap("x-card"), "x-card"), "X-card: take out what is happening. The GM is not told who"),
    session.gm ? null : hnamed(hbutton("Pause", () => tap("pause")), "Pause: stop for a moment. The GM is not told who"),
  ];
}

/** Taps the X-card or Pause. */
async function tap(kind) {
  try {
    await request("/safety/signals", { method: "POST", body: { kind } });
    const who = session.safety?.automatic === true ? "The table has" : "The GM has";
    info(kind === "x-card"
      ? `${who} been told someone tapped the X-card, but not who. You do not need to say why.`
      : `${who} been told someone asked to pause, but not who.`);
  } catch (e) {
    info(`It could not be sent: ${e.message}. Say it aloud, or in the table's chat.`);
  }
  render();
}

async function seenSignals() {
  try {
    session.safety = await request("/safety/signals", { method: "DELETE" });
  } catch {
    // Read again as the notice comes
  }
  render();
}

/** The Safety setting, for everyone. */
export async function safetySettings() {
  safetySaid = "";
  await readSafety(session);
  showSafety();
}

function showSafety() {
  const safety = session.safety ?? { items: [], notes: [] };
  const items = safety.items ?? [];
  const list = (kind, title, none) => {
    const of = items.filter((i) => i.kind === kind);
    return el(
      "section",
      { className: "safety-list" },
      el("h3", {}, title),
      of.length === 0
        ? el("p", { className: "hint" }, none)
        : el("ul", {}, ...of.map(itemRow)),
    );
  };
  const parts = [
    el("p", { className: "hint" }, "A line is something that never comes up in our game. A veil is something that may happen, but out of sight: we say it happened, and do not play it out. Anyone here can add one. The other players never see who did, and the GM sees who only if it was not added anonymously."),
    list("line", "Lines", "None yet."),
    list("veil", "Veils", "None yet."),
    addForm(),
  ];
  if (safetySaid) {
    parts.push(el("p", { className: "said warning", role: "alert" }, safetySaid));
  }
  const notes = safety.notes ?? [];
  if (notes.length > 0) {
    parts.push(
      el(
        "section",
        { className: "safety-notes" },
        el("h3", {}, "This scenario's content notes"),
        el("p", { className: "hint" }, "What the scenario's designer says is in it. If one is marked as meeting a line or veil of this world, talk about it before you play."),
        notesList(notes),
      ),
    );
  }
  const age = ageSection(safety);
  if (age) {
    parts.push(age);
  }
  const agreements = agreementsSection(showSafety);
  if (agreements) {
    parts.push(agreements);
  }
  if (!session.gm) {
    parts.push(
      el(
        "section",
        { className: "safety-signals" },
        el("h3", {}, "The X-card and Pause"),
        el(
          "p",
          { className: "hint" },
          `The X-card takes out whatever is happening right now. Pause stops the game for a moment. You never need to say why. ${safety.automatic === true ? "Everyone at the table is told straight away, but not who tapped it, and any of you can clear it once you have talked." : "The GM is told straight away, but not who tapped it."} Charming does not keep who. You will find both buttons at the top of the screen too.`,
        ),
        el(
          "div",
          { className: "buttons" },
          named(button("X-card", () => tap("x-card"), "x-card"), "X-card: take out what is happening. The GM is not told who"),
          named(button("Pause", () => tap("pause")), "Pause: stop for a moment. The GM is not told who"),
        ),
      ),
    );
  }
  parts.push(
    el(
      "section",
      { className: "safety-tools" },
      el("h3", {}, "Tools tables use"),
      el("p", { className: "hint" }, "Each was made by the people named, and is on their own page."),
      el(
        "ul",
        {},
        ...TOOLS.map((t) =>
          el(
            "li",
            {},
            el("a", { href: t.href, target: "_blank", rel: "noopener noreferrer" }, t.name),
            ` by ${t.by}: ${t.about}.`,
          ),
        ),
      ),
    ),
  );
  show("Safety", ...parts);
}

/** Who the world is for, in one line, or nothing where no least age bears
 * on it (see Age in MVP62.md): the highest of the world's, the server's
 * and, where the world is linked to Discord, Discord's. */
export function ageLine(safety) {
  const counts = safety?.age?.counts;
  return counts ? `This world is for ${counts} and older.` : null;
}

/** Who the world is for: each least age which bears on it, and, for the GM,
 * the world's to set. Nobody's age is checked. */
function ageSection(safety) {
  const age = safety.age ?? {};
  if (!session.gm && !age.counts) {
    return null;
  }
  const said = [];
  if (age.world) {
    said.push(age.set
      ? `This world's: ${age.world}, set by its GM${age.scenario ? `; its scenario says ${age.scenario}` : ""}.`
      : `This world's: ${age.world}, as its scenario says.`);
  }
  if (age.server) {
    said.push(`This server's: ${age.server}.`);
  }
  if (age.discord) {
    said.push(`Discord's: ${age.discord} in most countries, and older in some, for everyone who uses it, as this world is linked to Discord.`);
  }
  const part = el(
    "section",
    { className: "safety-age" },
    el("h3", {}, "Who this world is for"),
    age.counts ? el("p", {}, el("strong", {}, ageLine(safety))) : el("p", { className: "hint" }, "Nothing says yet. Its scenario gives no least age."),
    said.length ? el("ul", {}, ...said.map((t) => el("li", {}, t))) : null,
  );
  if (session.gm) {
    const input = el("input", { type: "number", min: 1, max: 99, inputMode: "numeric", value: age.set ? age.world : "" });
    named(input, "This world's least age");
    input.placeholder = age.scenario ? String(age.scenario) : "None";
    const set = async (min_age) => {
      safetySaid = "";
      try {
        session.safety = await request("/safety/age", { method: "PUT", body: min_age ? { min_age } : {} });
      } catch (e) {
        safetySaid = e.message;
      }
      showSafety();
      render();
    };
    part.append(
      el("p", { className: "hint" }, "Set it higher or lower than the scenario's, as you know how you run it, e.g. its gore veiled. Never below the server's. Everyone in the world is told, and nobody's age is checked."),
      el(
        "div",
        { className: "buttons" },
        input,
        named(button("Set", () => set(Number(input.value) || null), "main"), "Set this world's least age"),
        age.set ? button("Back to the scenario's", () => set(null)) : null,
      ),
    );
  }
  return part;
}

/** A line or veil, whose it is if the one reading may know, and Take away
 * where they may. */
function itemRow(item) {
  const whose = item.yours ? " (yours)" : session.gm && item.by ? ` (from ${item.by})` : "";
  const mayTake = session.gm || item.yours;
  return el(
    "li",
    {},
    `${item.text}${whose} `,
    mayTake ? named(button("Take away", () => takeAway(item.id)), `Take away ${item.text}`) : null,
  );
}

/** Adding a line or veil: anonymously, for one signed in, so not even the
 * GM is told who. */
function addForm() {
  const kind = el("select", {}, el("option", { value: "line" }, "Line"), el("option", { value: "veil" }, "Veil"));
  named(kind, "Line or veil");
  const text = el("input", { type: "text", maxLength: 200, placeholder: "e.g. spiders", autocomplete: "off" });
  named(text, "What it is, in a few words");
  // A world's token names nobody, so all it adds is anonymous already
  const signedIn = account && !session.token;
  const anonymous = el("input", { type: "checkbox" });
  const add = async () => {
    safetySaid = "";
    try {
      session.safety = await request("/safety/items", {
        method: "POST",
        body: { kind: kind.value, text: text.value, anonymous: signedIn ? anonymous.checked : false },
      });
    } catch (e) {
      safetySaid = e.message;
    }
    showSafety();
    render();
  };
  text.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      add();
    }
  });
  return el(
    "section",
    { className: "safety-add" },
    el("h3", {}, "Add one"),
    el("div", { className: "buttons" }, kind, text, named(button("Add", add, "main"), "Add it")),
    signedIn && !session.gm
      ? el("label", {}, anonymous, " Add it anonymously: the GM will not see it was you. Then only the GM can take it away.")
      : null,
    signedIn && !session.gm ? el("p", { className: "hint" }, "If you do not, the GM can see it was you, and you can take it away again yourself.") : null,
  );
}

async function takeAway(id) {
  safetySaid = "";
  try {
    session.safety = await request(`/safety/items/${id}`, { method: "DELETE" });
  } catch (e) {
    safetySaid = e.message;
  }
  showSafety();
  render();
}
