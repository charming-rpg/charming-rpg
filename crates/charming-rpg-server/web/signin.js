// Signing in: the account the model holds, and the sign-in the identity
// provider answers (see Signing in in docs/server/signing-in.md). The session itself is in
// a cookie the page cannot read (see Sessions in cookies in docs/server/signing-in.md).
import { API, CALLBACK, SIGNING_IN, api, forget, session } from "./app.js";
import { showStart, worldsChanged } from "./library.js";
import { enter } from "./world.js";

/** Signed in: the server has set the session's cookies, and said who. */
function saveAccount(signed) {
  keepAccount({ user: signed.user, session: Model.newNonce() });
  link.setAccount(account);
}

export function forgetAccount() {
  keepAccount(null);
  link.setAccount(null);
}

// The signed-in user: { user, session }, or null, where `session` is the
// model's mark of a sign-in, not the session itself. The model holds it,
// and tells every window of a change (see model.js).
export let account = null;

/** The account as the model has it now. */
export function keepAccount(next) {
  account = next;
}

/** The model's account changed, as it was refreshed, or signed in or out
 * in another window, or `ended`, as the server refused to renew it. */
function heardAccount(next, ended) {
  const was = account;
  keepAccount(next);
  // A renewed sign-in, or none, ends the warning
  document.getElementById("ending")?.remove();
  if (next) {
    runOut = false;
  }
  // Signed out in another window of this browser, whose cookie is gone, or
  // refused: this window stops showing what it showed, rather than at its
  // next request
  if (was && !next) {
    session?.streams.abort();
    forget();
    runOut = ended;
    showStart(ended ? runOutWords() : "You signed out in another window. Sign in again.");
  }
}

// Whether the sign-in page is showing a sign-in run out, and when a change
// was last refused for it, which the page says was not done, whichever of
// the two is heard first
let runOut = false;
let refusedAt = 0;
const runOutWords = () =>
  Date.now() - refusedAt < 10000
    ? "Your sign-in has run out, so what you just did was not done. Sign in again, then do it again."
    : "Your sign-in has run out. Sign in again.";

/** A change was refused for the sign-in (see `api`). */
export function refusedChange() {
  refusedAt = Date.now();
  if (runOut) {
    showStart(runOutWords());
  }
}

/** Gets a new session, from the model, which refreshes once for every
 * window. False, and signed out, if there can be none. */
export function renew() {
  return link.renew();
}

/** Random bytes or a hash, as PKCE wants them: base64url, without padding. */
function base64url(bytes) {
  return btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "");
}

/** Goes to the identity provider, which comes back to `finishSignIn`. */
export async function signIn(said, connector) {
  // Browsers offer this only on https and on localhost.
  if (!crypto.subtle) {
    said.textContent = "Signing in needs this page to be on https.";
    return;
  }
  const verifier = base64url(crypto.getRandomValues(new Uint8Array(32)));
  const state = base64url(crypto.getRandomValues(new Uint8Array(16)));
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(verifier));
  try {
    sessionStorage.setItem(SIGNING_IN, JSON.stringify({ state, verifier, hash: location.hash }));
  } catch {
    said.textContent = "Signing in needs this browser to allow session storage.";
    return;
  }
  const query = new URLSearchParams({
    redirect_uri: CALLBACK.href,
    state,
    code_challenge: base64url(digest),
  });
  if (connector) {
    query.set("connector", connector);
  }
  location.assign(`${API}/auth/login?${query}`);
}

/** Back from the provider. Gives what went wrong, if anything. The state must
 * be the one this tab sent, so nobody else's sign-in can be pushed on it. */
export async function finishSignIn() {
  const answer = new URLSearchParams(location.search);
  // The code is taken out of the address at once, so it is not kept.
  history.replaceState(null, "", document.baseURI);
  let pending = null;
  try {
    pending = JSON.parse(sessionStorage.getItem(SIGNING_IN));
    sessionStorage.removeItem(SIGNING_IN);
  } catch {
    // Refused below, as an answer nobody asked for.
  }
  if (answer.get("error") === "temporarily_unavailable" && answer.get("error_description")) {
    // The server's own, when the provider does not answer: said as it is
    return answer.get("error_description");
  }
  if (answer.has("error")) {
    return `Signing in failed: ${answer.get("error_description") ?? answer.get("error")}`;
  }
  if (!pending || !answer.get("code") || answer.get("state") !== pending.state) {
    return "Signing in failed: that answer was not for this tab. Try again.";
  }
  try {
    const signed = await api("/auth/exchange", null, {
      method: "POST",
      body: {
        code: answer.get("code"),
        code_verifier: pending.verifier,
        redirect_uri: CALLBACK.href,
      },
    });
    saveAccount(signed);
  } catch (e) {
    return e.message;
  }
  // The address the page was opened at, e.g. a design's, so signing in
  // lands on it, not on the first screen
  if (/^#[\w%./-]+$/.test(pending.hash ?? "")) {
    history.replaceState(null, "", `${document.baseURI}${pending.hash}`);
  }
  return null;
}

export async function signOut() {
  session?.streams.abort();
  // Ends the session on every device, with its refreshes, so one taken from
  // this browser is no use either, and the server takes its cookies away
  // (see Sessions in docs/server/signing-in.md). Signed out here whatever the server says.
  await api("/auth/sign-out", null, { method: "POST" }).catch(() => {});
  forgetAccount();
  forget();
  showStart();
}

// The local model, which alone talks to the API (see The local model in
// docs/page/module.md).
export const link = Model.open({ onAccount: heardAccount, onBuild: heardBuild, onTold: heardTold, onEnding: heardEnding });

/** The provider will not renew the sign-in, though the session still holds:
 * said over whatever is open, with a way to sign in again, which comes back
 * to the same address (see Warned before it runs out in
 * docs/server/signing-in.md). It goes when the account changes. */
function heardEnding() {
  if (!account || document.getElementById("ending")) {
    return;
  }
  const bar = document.createElement("div");
  bar.id = "ending";
  bar.className = "stale";
  bar.setAttribute("role", "alert");
  const words = document.createElement("span");
  words.textContent = "Your sign-in is running out and cannot be renewed. Sign in again soon, so that nothing you do is refused. You will come back to this page.";
  const again = document.createElement("button");
  again.type = "button";
  again.textContent = "Sign in again";
  again.addEventListener("click", () => signIn(words));
  bar.append(words, again);
  document.body.prepend(bar);
}

/** The server says which build of the page it has. One which is not the
 * build this page came with has been upgraded under it: the page's scripts
 * are old, and its module is not used, so the user is told to reload (see
 * Versions in docs/page/module.md). */
function heardBuild(build) {
  const mine = document.querySelector('meta[name="charming-build"]')?.content;
  if (!mine || !build || build === mine || document.documentElement.dataset.stale) {
    return;
  }
  document.documentElement.dataset.stale = "yes";
  const bar = document.createElement("div");
  bar.id = "stale";
  bar.className = "stale";
  bar.setAttribute("role", "alert");
  const words = document.createElement("span");
  words.textContent = "Charming has been upgraded since this page was opened. Reload to carry on with the new version.";
  const reload = document.createElement("button");
  reload.textContent = "Reload";
  reload.addEventListener("click", () => location.reload());
  bar.append(words, reload);
  document.body.prepend(bar);
}

/** The user's own stream tells something outside any world they have open:
 * a session of one of their worlds started or ended. It is a message to put
 * away, over whatever page is open, read out as it comes, with a way into
 * the world for a start; an end is told quieter, with none; and an offer
 * the GM sent back says why, to a player who holds no seat to hear it from.
 * And Your worlds, if it is shown, says which worlds are in session (see Told
 * of a session starting in PAGE.md). */
function heardTold(notice) {
  const sentBack = notice?.kind === "offer_sent_back";
  if (notice?.kind !== "session_started" && notice?.kind !== "session_ended" && !sentBack) {
    return;
  }
  worldsChanged();
  let bar = document.getElementById("told");
  if (!bar) {
    bar = document.createElement("div");
    bar.id = "told";
    bar.className = "told";
    // A polite status, so it is read out once as it comes
    bar.setAttribute("role", "status");
    document.body.append(bar);
  }
  const started = notice.kind === "session_started";
  const note = document.createElement("div");
  note.className = started || sentBack ? "told-note" : "told-note quiet";
  note.dataset.told = notice.kind;
  const words = document.createElement("span");
  words.textContent = notice.message;
  note.append(words);
  const away = document.createElement("button");
  away.type = "button";
  away.textContent = "Put away";
  away.addEventListener("click", () => note.remove());
  // A world they are in already is not one to join
  if (started && session?.world !== notice.world) {
    const join = document.createElement("button");
    join.type = "button";
    join.className = "main";
    join.textContent = "Join";
    join.setAttribute("aria-label", `Join ${notice.name ?? notice.world}`);
    join.addEventListener("click", () => {
      note.remove();
      session?.streams.abort();
      forget();
      enter(notice.world, null, null);
    });
    note.append(join);
  }
  note.append(away);
  // The newest of a world replaces the last it said, so a table which ends
  // and starts again is not told twice over. An offer sent back is its own
  // character's, and replaces nothing of a session's
  const mark = sentBack ? "offer" : "world";
  const of = sentBack ? notice.character : notice.world;
  for (const old of bar.querySelectorAll(`[data-${mark}="${CSS.escape(of)}"]`)) {
    old.remove();
  }
  note.dataset[mark] = of;
  bar.append(note);
}
