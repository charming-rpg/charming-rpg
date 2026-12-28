// A table's agreements, in the world's Safety (see Agreements recorded and
// signed in MVP62.md): each kept word for word, signed by each member with
// a key of theirs, and each player's signature countersigned by the GM. The
// GM adds one, from Charming's example or their own words, and retires it
// once it no longer holds; its words never change.
import { api, button, el, keepNewest, named, session } from "./app.js";
import { show } from "./dialogs.js";
import { myKey, showKeys, signWith } from "./keys.js";
import { Markdown } from "./markdown.js";
import { account } from "./signin.js";
import { info } from "./world.js";
import { h, nodes } from "./vdom.js";
import { possessive } from "./words.js";

const markdown = (text) => el("div", { className: "agreement-text" }, ...nodes(h(Markdown, { text })));
const when = (ms) => new Date(ms).toLocaleDateString();

/** Reads the world's agreements, or none where the server keeps none, as
 * one without sign-in does not. */
export async function readAgreements(world) {
  if (!(await keepNewest(world, "agreements", () => api(`${world.path}/agreements`, world.token)))) {
    return;
  }
  // Asked once, as they come in, to read and sign what they have not
  const unsigned = (world.agreements?.agreements ?? []).filter((a) => a.you === "unsigned");
  if (!world.gm && !world.askedToSign && unsigned.length) {
    world.askedToSign = true;
    info(`Your GM asks you to read and sign: ${unsigned.map((a) => a.title).join(", ")}. It is in Safety.`);
  }
}

/** Who has signed, in a line: for whoever looks after the world, each with
 * whether the GM has countersigned, who has not, and how many have since been
 * removed; for a player, whether they signed, and how many have, with no one
 * else's name. */
function signedLine(a) {
  if (!session.keeper) {
    const mine = a.signatures.find((s) => s.yours);
    const said = [mine ? `You signed it${mine.countersigned ? ", countersigned" : ", waiting for the GM"}.` : a.retired ? "You did not sign it." : "You have not signed it."];
    if (a.signed_count !== undefined) {
      said.push(`${a.signed_count} of ${a.member_count} signed.`);
    }
    return said.join(" ");
  }
  const parts = a.signatures.map((s) => `${s.by}${s.yours ? " (you)" : ""}${s.countersigned ? ", countersigned" : ", waiting for the GM"}`);
  for (let i = 0; i < (a.removed_signers ?? 0); i++) {
    parts.push("someone since removed");
  }
  const said = [parts.length ? `Signed by ${parts.join("; ")}.` : "Nobody has signed it yet."];
  if (a.unsigned?.length) {
    said.push(`Not yet: ${a.unsigned.join(", ")}.`);
  }
  return said.join(" ");
}

/** The Agreements part of Safety: each agreement, who signed it, and for
 * the GM, adding, countersigning and retiring. `back` draws Safety again. */
export function agreementsSection(back) {
  const all = session.agreements;
  if (!all) {
    return null;
  }
  const open = all.agreements.filter((a) => !a.retired);
  const retired = all.agreements.filter((a) => a.retired);
  const item = (a) =>
    el(
      "li",
      { className: "agreement" },
      el("strong", {}, a.title),
      a.retired ? ` (retired ${when(a.retired)})` : null,
      " ",
      named(button(a.you === "unsigned" ? "Read and sign" : "Read", () => showAgreement(a.id, back), a.you === "unsigned" ? "main" : ""), `${a.you === "unsigned" ? "Read and sign" : "Read"} ${a.title}`),
      el("p", { className: "hint" }, signedLine(a)),
    );
  return el(
    "section",
    { className: "safety-agreements" },
    el("h3", {}, "Agreements"),
    el("p", { className: "hint" }, "What your table agreed, kept word for word. Each of you signs it, and the GM countersigns each signature, so everyone can see who agreed to what, and when."),
    markdown(all.disclaimer),
    open.length ? el("ul", {}, ...open.map(item)) : el("p", { className: "hint" }, "None yet."),
    retired.length ? el("details", {}, el("summary", {}, `Retired (${retired.length})`), el("ul", {}, ...retired.map(item))) : null,
    session.gm ? addForm(back) : null,
  );
}

/** The GM's form for a new agreement. */
function addForm(back) {
  const title = el("input", { type: "text", maxLength: 100, placeholder: "e.g. Our table agreement", autocomplete: "off" });
  named(title, "The agreement's title");
  const text = el("textarea", { rows: 8, maxLength: 20000 });
  named(text, "The agreement's words");
  const said = el("p", { className: "said", role: "status" });
  const add = async () => {
    try {
      session.agreements = await api(`${session.path}/agreements`, session.token, { method: "POST", body: { title: title.value, text: text.value } });
    } catch (e) {
      said.textContent = e.message;
      return;
    }
    back();
  };
  return el(
    "details",
    { className: "agreement-add" },
    el("summary", {}, "Add an agreement"),
    el("p", { className: "hint" }, "Once added, its words never change: to change it, add a new one and retire this. Link a published checklist by its address rather than copying it, unless its licence allows."),
    title,
    text,
    el(
      "div",
      { className: "buttons" },
      button("Start from Charming's example", () => {
        text.value = session.agreements?.example ?? "";
        if (!title.value) {
          title.value = "Our table agreement";
        }
      }),
      named(button("Add", add, "main"), "Add the agreement"),
    ),
    said,
  );
}

/** One agreement, its words, the disclaimer and what signing means, and
 * Sign, Countersign or Retire, as the one reading may. */
function showAgreement(id, back, said = "") {
  const a = session.agreements?.agreements.find((x) => x.id === id);
  if (!a) {
    back();
    return;
  }
  const signedIn = account && !session.token;
  const counter = session.gm ? a.signatures.filter((s) => !s.countersigned && !s.yours) : [];
  show(
    a.title,
    a.retired ? el("p", { className: "said warning" }, `Retired ${when(a.retired)}: kept, with its signatures, and signed no more.`) : null,
    markdown(a.text),
    el("p", { className: "hint agreement-hash" }, `Its words' SHA-256: ${a.sha256}`),
    el("p", { className: "hint" }, signedLine(a)),
    markdown(session.agreements.disclaimer),
    !a.retired && a.you === "unsigned" ? markdown(session.agreements.signing) : null,
    el(
      "div",
      { className: "buttons" },
      !a.retired && a.you === "unsigned" && signedIn ? named(button("Sign", () => sign(a, null, back), "main"), `Sign ${a.title}`) : null,
      ...(a.retired ? [] : counter.map((s) => named(button(`Countersign ${possessive(s.by)}`, () => sign(a, s, back)), `Countersign ${possessive(s.by)} signature of ${a.title}`))),
      !a.retired && session.gm ? named(button("Retire", () => retire(a, back)), `Retire ${a.title}`) : null,
      button("Back to Safety", back),
    ),
    !a.retired && a.you === "unsigned" && !signedIn ? el("p", { className: "hint" }, "Sign in to sign: a world's link names nobody.") : null,
    said ? el("p", { className: "said error", role: "alert" }, said) : null,
  );
}

/** Signs an agreement, or countersigns `theirs`, with this browser's key:
 * one is made first where this browser has none. */
async function sign(a, theirs, back) {
  let mine;
  try {
    mine = await myKey();
  } catch (e) {
    showAgreement(a.id, back, e.message);
    return;
  }
  if (!mine) {
    showKeys(() => sign(a, theirs, back), "To sign, make a key in this browser first.");
    return;
  }
  const base = `${session.path}/agreements/${encodeURIComponent(a.id)}`;
  try {
    const { statement } = await api(`${base}/statement`, session.token, { method: "POST", body: theirs ? { countersigns: theirs.id } : {} });
    const signature = await signWith(mine, statement);
    try {
      session.agreements = await api(`${base}/signatures`, session.token, { method: "POST", body: { statement, signature, key: mine.id } });
    } catch (e) {
      // Sent again after an answer was lost, it is refused as signed already:
      // if the server shows it signed, it is done, as it was asked
      if (e.status !== 409 || !(await signedNow(a, theirs))) {
        throw e;
      }
    }
  } catch (e) {
    showAgreement(a.id, back, e.message);
    return;
  }
  info(theirs ? `You countersigned ${possessive(theirs.by)} signature of ${a.title}.` : `You signed ${a.title}.`);
  showAgreement(a.id, back);
}

/** Whether the server shows the agreement signed by this user, or `theirs`
 * countersigned, as it is now: it reads the agreements again to say. */
async function signedNow(a, theirs) {
  try {
    const now = await api(`${session.path}/agreements`, session.token);
    const again = now.agreements.find((x) => x.id === a.id);
    const done = theirs ? again?.signatures.some((s) => s.id === theirs.id && s.countersigned) : again?.you === "signed";
    if (done) {
      session.agreements = now;
    }
    return !!done;
  } catch {
    return false;
  }
}

async function retire(a, back) {
  try {
    session.agreements = await api(`${session.path}/agreements/${encodeURIComponent(a.id)}`, session.token, { method: "DELETE" });
  } catch (e) {
    showAgreement(a.id, back, e.message);
    return;
  }
  back();
}
