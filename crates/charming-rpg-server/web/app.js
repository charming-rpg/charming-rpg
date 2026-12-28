// Playing a world on this server through its API (see The page and the module in docs/page/module.md and
// docs/API.md). Like the TUI, it lays out the play view's panels by kind, so
// it knows no game. Text from a world is only ever set as text.
//
// This file holds what the page shares: its constants and state, `el` and the other
// helpers, `api`, and `start`, which `main.js` calls once every module is loaded.
import { plain, tidy } from "./authorplace.js";
import { Creation } from "./creation.js";
import { GmPage } from "./gm.js";
import { designLeaveTo, invitedBy, joinByLink, openDesign, setLeaveTo, showStart } from "./library.js";
import { traceparent } from "./measure.js";
import { account, finishSignIn, keepAccount, link, refusedChange } from "./signin.js";
import { UsersPage } from "./users.js";
import { WelcomePage } from "./welcome.js";
import { windowAddress } from "./windows.js";
import { Workshop } from "./workshop.js";
import { enter } from "./world.js";

// Every address is relative to the page's `<base>`, the path the server is
// served under, e.g. `/charming/` (see Serving the page in docs/page/module.md).
export const API = "api/v1";
const SAVED = "charming.session";
export const SIGNING_IN = "charming.signing-in";
// Where the provider sends the browser back to, under the page's `<base>`.
export const CALLBACK = new URL("auth/callback", document.baseURI);
export const ADVANCE_DIGITS = 9;
// How this browser's player last chose to roll for an ask (see Real dice in
// docs/engine/randomness.md): "generator" or "own".
export const DICE = "charming.dice";
// Whether this browser hides the numbers which tell things of one name apart
export const NUMBERS = "charming.numbers";
// Whether this browser's GM has the world list show every thing's line
export const WORLD_LINES = "charming.world-lines";
// The width this browser's GM last gave the Editor's kinds, in pixels
export const EDITOR_KINDS = "charming.editor-kinds";

export const CHANGE_WORDS = {
  action: "an action",
  command: "the GM's command",
  prompt: "a question",
  answer: "an answer to a question",
  time_request: "a request for time",
  time_answer: "an answer to a request for time",
  time: "time passed",
  restart: "a restart",
  undo: "the GM undoing something",
  ended: "the scenario ended",
  halted: "a halted tick",
  ask: "something asked or answered",
  scenario: "a new chapter",
  layers: "the house rules changed",
  error: "a problem in the rules",
};

// What a page shows on the map, with no word of it to the player.
export const QUIET_CHANGES = ["moved", "map", "edit", "turn", "reminder", "trigger", "drawing", "play", "rejected"];

// What changes with no new entry on the Timeline.
export const OFF_THE_TIMELINE = ["reminder", "drawing", "assets", "sound", "seat", "presence"];

/** Whether a member or seat's holder has the world open, in words, for the GM
 * ("here now", or "last here 5 minutes ago" since the server started), and
 * nothing for one not known (see Who is online in docs/server/roles.md). */
export function herePhrase(who, now = Date.now()) {
  if (who.online) {
    return "here now";
  }
  if (who.last_here) {
    const minutes = Math.max(0, Math.floor((now / 1000 - who.last_here) / 60));
    if (minutes < 1) {
      return "last here just now";
    }
    return minutes < 60 ? `last here ${minutes} ${minutes === 1 ? "minute" : "minutes"} ago` : `last here ${Math.floor(minutes / 60)} ${minutes < 120 ? "hour" : "hours"} ago`;
  }
  return "";
}

export const app = document.getElementById("app");
export const dialog = document.getElementById("dialog");
/** What an open dialog shows of the world, e.g. a character sheet: how to
 *  read it, so `refresh` reads it again as notices come, and it stays
 *  current. Null for a dialog which is not about the world as it is. */
export let live = null;
dialog.addEventListener("close", () => {
  live = null;
});

/** Says what the open dialog shows of the world (see `live`). */
export function setLive(showing) {
  live = showing;
}

// The world being played, or null on the first screen.
export let session = null;

/** What the world is called where its page names it: the name its GM chose
 * (see A world's name in docs/page/world-name.md), or its id for one with no name. The id is
 * what the addresses use. */
export function worldName(of = session) {
  return of?.summary?.name ?? of?.world ?? "";
}

/** Opens a world as the one being played, or, with null, leaves it. */
export function setSession(next) {
  session = next;
}
// Whether this server has sign-in.
export let canSignIn = false;
// Whether a world's tokens open it: on a server with no sign-in, always; with
// it, only if the server was started to allow them.
export let worldTokens = true;
// The ways in it offers. None leaves the choice to the identity provider.
export let waysIn = [];
// Whether only those on its list may sign in.
export let byInvitation = false;

/** How many characters this server lets the one signed in keep until they
 *  are in a world, or 0 if it holds them to no such limit (see Limits for
 *  those signed in in docs/server/api-server.md). Asked as it is shown, as joining lifts it. */
export async function lockedTo() {
  const offered = await api("/auth").catch(() => null);
  return Number(offered?.locked_to) || 0;
}

/** How often, at most, what is shown is read again as its window is come
 *  back to: a window clicked into and out of reads once. */
const BACK_EVERY_MS = 3000;

/** What each part of the screen reads itself again with, by name, as its
 *  window is come back to: its element, and how. A part whose element has
 *  left the page is dropped; one with none is read while it is registered. */
const comingBack = new Map();
let lastBack = 0;

/** Has a part of the screen read itself again as its window is come back to,
 *  as another window or device may have changed what it shows (see Reading
 *  again in docs/page/module.md). `name` replaces what was registered by it before, so a
 *  screen drawn again registers once. `node`, if given, is the part, which
 *  is read again only while it is on the page, and not while someone is
 *  typing in it, so nothing they have not sent is lost. */
export function readAgainWhenBack(name, node, read) {
  comingBack.set(name, { node, read });
}

/** Reads again every part of the screen which is on the page, as its window
 *  is come back to. */
function cameBack() {
  if (document.visibilityState !== "visible") {
    return;
  }
  // Real time, for when to draw, which decides nothing in a game
  const now = Date.now();
  if (now - lastBack < BACK_EVERY_MS) {
    return;
  }
  lastBack = now;
  for (const [name, { node, read }] of comingBack) {
    if (node && !node.isConnected) {
      comingBack.delete(name);
    } else if (!node || (!node.closest("[hidden]") && !typingIn(node))) {
      Promise.resolve()
        .then(read)
        .catch(() => {
          // What is shown stays as it was, to be read again next time
        });
    }
  }
}
document.addEventListener("visibilitychange", cameBack);
window.addEventListener("focus", cameBack);

/** Whether someone is typing in a part of the screen, or has typed there and
 *  not sent it. */
function typingIn(node) {
  const active = document.activeElement;
  const typing = active && node.contains(active) && active.matches("input, textarea, select, [contenteditable]");
  return Boolean(typing) || node.querySelector("[data-typed]") !== null;
}

/** What a game system says it is for, as a short tag: none for a game to
 * play, "Example" for a small one made to try or teach the language, "Test"
 * for a fixture of the page's tests (see What a game system is for in DSL.md). */
export function kindTag(system) {
  return system?.kind === "example" ? "Example" : system?.kind === "test" ? "Test" : "";
}

/** Game systems, the games to play first, then the rest, each in the order
 * they came. */
export function gamesFirst(systems) {
  return [...systems.filter((g) => !kindTag(g)), ...systems.filter((g) => kindTag(g))];
}

/** Makes an element, with properties and children. */
export function el(tag, props, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter((c) => c != null && c !== undefined));
  return node;
}

/** A link to one of the guides the server serves (see Guides in docs/page/module.md),
 *  opened in a tab or window of its own, so the page stays as it is: Help,
 *  drawn as the buttons beside it are, or, with `className`, a link in
 *  words. */
export function helpLink(guide, text = "Help", className = "help-link") {
  return el("a", { href: `help/${guide}`, target: "_blank", rel: "noopener", className, onclick: openGuide }, text);
}

/** A guide's link, clicked: on a server with sign-in the guides but the first
 * are read with the session, which the browser holds as a cookie for `help`
 * alone, made as the session is, so the session is made fresh first, and the
 * guide opened when it is (see Guides in docs/page/module.md). Without an account, or
 * with a key held, the link is followed as it is. */
export async function openGuide(event) {
  if (!account || event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey) {
    return;
  }
  event.preventDefault();
  const { href } = event.currentTarget;
  await api("/me").catch(() => null);
  window.open(href, "_blank", "noopener");
}

/** Runs `work`, and says in `said` what went wrong if it fails, as a part
 * of the page does which has a line for it. */
export async function trying(said, work) {
  try {
    await work();
  } catch (e) {
    said.textContent = e.message;
  }
}

/** For `.catch`: says in `said` what went wrong. */
export const tell = (said) => (e) => {
  said.textContent = e.message;
};

/** A character's name, with what tells it from another of the same name in
 * `among`: its sheet's line, then when it was made, then which of the
 * copies it is, e.g. "Bramble (High elf · Rogue 1 · Criminal)". A name of
 * its own is left as it is. */
export function tellApart(c, among) {
  const same = among.filter((o) => o.name === c.name);
  if (same.length < 2) {
    return c.name;
  }
  const made = (o) => (o.created ? `made ${new Date(o.created).toISOString().slice(0, 19).replace("T", " ")} UTC` : null);
  const ways = [
    (o) => [o.summary],
    (o) => [o.summary, made(o)],
    (o) => [o.summary, made(o), `copy ${same.indexOf(o) + 1} of ${same.length}`],
  ];
  const way = ways.find((w) => new Set(same.map((o) => w(o).filter(Boolean).join(", "))).size === same.length) ?? ways[2];
  const said = way(c).filter(Boolean).join(", ");
  return said ? `${c.name} (${said})` : c.name;
}

export function button(text, onclick, className = "") {
  return el("button", { type: "button", onclick, className }, text);
}

/** The answer the open question waits for, if one is open. */
let asking = null;

/** Asks a question in the page's own dialog, over whatever is open, and
 * says whether the first button, `yes`, was pressed. Each button is named for
 * what it does ("Remove it", "Keep it"), as the browser's box cannot. Escape,
 * or another question, answers no. `question` is a line, or a list of lines
 * (text or nodes) saying what follows; `title` heads it, saying what is
 * asked. The main button is red where `danger`, for what removes or throws
 * something away. */
export function ask(question, yes, no = "Cancel", { danger = false, title } = {}) {
  const box = document.getElementById("ask-dialog");
  // Another question open is answered no, and its box is reused
  asking?.(false, false);
  return new Promise((resolve) => {
    const answer = (value, close = true) => {
      if (asking !== answer) {
        return;
      }
      asking = null;
      resolve(value);
      if (close) {
        box.close();
      }
    };
    asking = answer;
    box.onclose = () => answer(false);
    box.setAttribute("aria-label", title ?? "Are you sure?");
    // The yes has the focus, though the question holds buttons of its own
    const yesButton = button(yes, () => answer(true), danger ? "main danger" : "main");
    yesButton.autofocus = true;
    document.getElementById("ask-body").replaceChildren(
      ...(title ? [el("h2", {}, title)] : []),
      ...[].concat(question).map((line) => (typeof line === "string" ? el("p", {}, line) : line)),
      el("div", { className: "buttons" }, yesButton, button(no, () => answer(false))),
    );
    if (!box.open) {
      holdPage();
      box.showModal();
    }
  });
}

/** Answers the question open, if there is one, no: for one which is no longer
 * true, as the turn it asked about has passed. */
export function withdrawAsk() {
  asking?.(false);
}

/** Before a dialog opens: keeps the page where it is under it. The stylesheet
 * stops the page scrolling while one is open (see Dialogs in PAGE.md), which
 * takes its scroll bar away, so the width of the bar is kept as padding
 * and the page does not move across by it. One opened over another finds
 * the bar gone already, and leaves what the first kept. */
export function holdPage() {
  const root = document.documentElement;
  if (!document.querySelector("dialog[open]")) {
    root.style.setProperty("--page-bar", `${window.innerWidth - root.clientWidth}px`);
  }
}

/** An option's note after its label, e.g. "Neutral" on a target which is
 * no foe (see Several inputs in docs/dsl/actions.md), on the button or label naming it. */
export function noted(node, option) {
  if (option.note) {
    node.append(" ", el("span", { className: "option-note" }, option.note));
  }
  return node;
}

/** A button named for a screen reader by what it acts on, e.g. "Open Wren"
 * among a list of characters' Open buttons. */
export function named(node, label) {
  node.setAttribute("aria-label", label);
  return node;
}

/** Keeps what `read` gives on the world, as its `what`, or null if it fails,
 * unless a read asked for since has already been kept: of two close together
 * the older may answer last, and would put back what has changed. One which
 * answers in its turn is kept at once, however long the next takes. Says
 * whether it was kept. */
export async function keepNewest(world, what, read) {
  world.reads ??= {};
  const reads = (world.reads[what] ??= { asked: 0, kept: 0 });
  reads.asked += 1;
  const turn = reads.asked;
  const said = await read().catch(() => null);
  if (turn < reads.kept) {
    return false;
  }
  reads.kept = turn;
  world[what] = said;
  return true;
}

/** Who this window is among those holding one world token, made up once
 * and kept in the window, so the server tells two apart (see A player's
 * world token in SERVER.md). */
export function holderId() {
  try {
    let id = sessionStorage.getItem("charming.holder");
    if (!id) {
      id = crypto.randomUUID();
      sessionStorage.setItem("charming.holder", id);
    }
    return id;
  } catch {
    return holderFallback;
  }
}
const holderFallback = crypto.randomUUID();

/** A request to the API, by the model, with `token`, or else as the
 * signed-in user, whose session is refreshed if it has run out. An HTTP error
 * is thrown with what it said. `bytes` and `binary` send and take bytes, such
 * as a zip, in place of JSON. */
export async function api(path, token, { method = "GET", body, character, bytes, binary } = {}) {
  // Within what a person is doing, if anything: its trace (see `measure.js`)
  const trace = traceparent();
  // A world token holds no seat of its own: the one its holder chose goes
  // with each request, or the server gives the first free one (see A
  // player's world token in SERVER.md)
  if (character === undefined && token && session?.token === token && !session.gm && session.seatKey) {
    character = session.seatKey;
  }
  const holder = token && session?.token === token && !session.gm ? holderId() : undefined;
  const said = await link.ask(path, { token: token || undefined, method, body, character, holder, bytes, binary, trace });
  if (said.failed !== undefined) {
    // A change whose answer never came, in all four tries, may have been
    // made: said so, and how to see (see Sent again in PAGE.md)
    if (method !== "GET") {
      const error = new Error(`No answer came back, though this was sent four times (${said.failed}). It may or may not have been done: the page shows what the server has, so look for it, or reload the page, before doing it again.`);
      error.failed = true;
      throw error;
    }
    throw new Error(said.failed);
  }
  if (!said.ok) {
    // A change refused for the sign-in is said not to have been done, and
    // the sign-in page says so too (see Warned before it runs out in
    // docs/server/signing-in.md)
    if (said.status === 401 && method !== "GET" && !token && !path.startsWith("/auth/")) {
      refusedChange();
      const error = new Error("Your sign-in had run out, so that was not done. Sign in again, then do it again.");
      error.status = 401;
      error.body = said.answer;
      throw error;
    }
    const error = new Error(plain(said.answer?.error) ?? `The server answered ${said.status}.`);
    error.status = said.status;
    error.body = said.answer;
    throw error;
  }
  // The Timeline keeps the place, as the GM reads it there for the author
  return path.includes("/timeline") ? said.answer : tidy(said.answer);
}

/** A list read whole, from its pages: each answer says where the next
 * starts, as `next`, and `join` puts a page on what was read before. The
 * first page is the whole list unless it is a very long one. */
export async function apiAll(path, token, join, options) {
  let whole = await api(path, token, options);
  let page = whole;
  while (page.next != null) {
    const at = `${path}${path.includes("?") ? "&" : "?"}after=${encodeURIComponent(page.next)}`;
    page = await api(at, token, options);
    whole = join(whole, page);
  }
  return whole;
}

/** The pages of a list of the GM's entities, joined. */
export const joinEntities = (a, b) => ({ ...a, entities: [...a.entities, ...b.entities], next: b.next });

/** The pages of a library, joined: a game system's shelf cut between two
 * pages is one shelf again. */
export function joinShelves(a, b) {
  const systems = a.systems.map((s) => ({ ...s, characters: [...s.characters] }));
  for (const shelf of b.systems) {
    const last = systems[systems.length - 1];
    if (last?.system === shelf.system) {
      last.characters.push(...shelf.characters);
    } else {
      systems.push({ ...shelf, characters: [...shelf.characters] });
    }
  }
  return { ...a, systems, next: b.next };
}

/** `answer`, unless it is the game's refusal, which is thrown as an error
 * with its reason: for a request which is not an action, whose refusal by
 * the game is answered 200 all the same (see How answers look
 * in docs/API.md), such as seating a library character. */
export function accepted(answer) {
  if (answer?.kind === "rejected" || answer?.kind === "halted") {
    throw new Error(plain(answer.reason));
  }
  return answer;
}

// The token stays in this tab only, so storage which is refused or empty just
// means opening the world again.
export function save(world, token) {
  try {
    sessionStorage.setItem(SAVED, JSON.stringify({ world, token }));
  } catch {
    // Reloading will ask for the token again.
  }
}

function saved() {
  try {
    return JSON.parse(sessionStorage.getItem(SAVED));
  } catch {
    return null;
  }
}

export function forget() {
  try {
    sessionStorage.removeItem(SAVED);
  } catch {
    // Nothing was kept.
  }
}

/** Finds out what this server offers, and carries on from where this tab
 * got to. */
export async function start() {
  // Whoever the browser's cookie signs in, as the model has it (see
  // Sessions in cookies in docs/server/signing-in.md).
  keepAccount(await link.hello());
  const offered = await api("/auth").catch(() => null);
  canSignIn = offered?.sign_in === true;
  worldTokens = !canSignIn || offered?.world_tokens === true;
  waysIn = offered?.ways ?? [];
  byInvitation = offered?.by_invitation === true;
  let problem;
  if (location.pathname === CALLBACK.pathname) {
    problem = await finishSignIn();
  }
  // Safety and privacy first, for one signed in who has not read it as it
  // is now, then on to where they were going (see The first sign-in page in
  // MVP62.md). A window opened from a page already open is not held up
  if (!windowAddress()) {
    const due = await WelcomePage.due();
    if (due) {
      WelcomePage.open(due, () => route(problem));
      return;
    }
  }
  route(problem);
}

// An address for a window of panels, typed or pasted into a tab which has
// the front page or a world open, opens it as a reload would: the page reads
// its address as it loads, and a change of the fragment alone does not load
// it again (a play-test's popped-out window opened nothing until it was)
window.addEventListener("hashchange", () => {
  const alone = windowAddress();
  if (alone && !(session?.window && session.world === alone.world)) {
    location.reload();
  }
});

/** Goes where this tab got to: a world, a design, a page of its own, or
 * the first screen, saying `problem` if signing in had one. */
function route(problem) {
  const resume = saved();
  const draft = Creation.fromAddress();
  const designed = Workshop.fromAddress();
  const alone = windowAddress();
  if (alone && (account || resume?.world === alone.world)) {
    // A window opened for some panels, with the token of the world it was
    // opened from, if it was opened by one.
    enter(alone.world, resume?.world === alone.world ? resume.token : null, null, alone);
  } else if (invitedBy()) {
    // An invitation's link: asks to join, or signs in first
    joinByLink(invitedBy(), problem);
  } else if (draft && account) {
    Creation.open(draft.id, draft.step);
  } else if (WelcomePage.fromAddress() && account) {
    // Safety and privacy, read again, as it was
    WelcomePage.open();
  } else if (UsersPage.fromAddress() && account?.user.admin) {
    // Operator functions, for an operator, as they were
    UsersPage.open();
  } else if (GmPage.fromAddress() && account && account.user.gm !== false) {
    // The GM page, at its tab, as it was
    GmPage.open();
  } else if (designed && account) {
    // A design open in the workshop, at its tab and file, as it was
    openDesign(designed.id, null, null, null, false, designed.at);
  } else if (resume?.world && (resume.token || account)) {
    // A test world goes back to its design, as before the reload
    setLeaveTo(designLeaveTo(resume.world));
    enter(resume.world, resume.token);
  } else {
    showStart(problem);
  }
}
