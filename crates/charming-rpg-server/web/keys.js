// A user's keys, which sign a table's agreements (see Agreements recorded
// and signed in MVP62.md): each made in one browser by WebCrypto, ECDSA on
// P-256, its private half not exportable and kept in this browser's
// IndexedDB, its public half kept by the server, which checks each
// signature against it. A key the server held would say only "the server
// says so", so it holds none.
import { api, button, el, named } from "./app.js";
import { show } from "./dialogs.js";
import { account } from "./signin.js";

const DB = "charming-keys";
const STORE = "keys";

/** This browser's store of keys, by the user they are for. */
function opened() {
  return new Promise((resolve, reject) => {
    const asked = indexedDB.open(DB, 1);
    asked.onupgradeneeded = () => asked.result.createObjectStore(STORE);
    asked.onsuccess = () => resolve(asked.result);
    asked.onerror = () => reject(asked.error);
  });
}

async function kept(mode, act) {
  const db = await opened();
  try {
    return await new Promise((resolve, reject) => {
      const done = act(db.transaction(STORE, mode).objectStore(STORE));
      done.onsuccess = () => resolve(done.result);
      done.onerror = () => reject(done.error);
    });
  } finally {
    db.close();
  }
}

/** The key this browser keeps for the one signed in, if any: its id, its
 * name, and its private half, which signs and is never read out. */
async function local() {
  if (!account || !globalThis.indexedDB || !globalThis.crypto?.subtle) {
    return null;
  }
  return (await kept("readonly", (s) => s.get(account.user.id))) ?? null;
}

/** This browser's key for the one signed in, where the server still has it
 * as one which signs; else nothing, and one the server removed is
 * forgotten here too. */
export async function myKey() {
  const mine = await local().catch(() => null);
  if (!mine) {
    return null;
  }
  const { keys } = await api("/keys");
  if (keys.some((k) => k.id === mine.id && !k.removed)) {
    return mine;
  }
  await kept("readwrite", (s) => s.delete(account.user.id)).catch(() => {});
  return null;
}

/** Makes a key in this browser, named `label`, and gives the server its
 * public half. */
async function makeKey(label) {
  const pair = await crypto.subtle.generateKey({ name: "ECDSA", namedCurve: "P-256" }, false, ["sign", "verify"]);
  const jwk = await crypto.subtle.exportKey("jwk", pair.publicKey);
  const key = await api("/keys", null, {
    method: "POST",
    body: { label, public_key: { kty: jwk.kty, crv: jwk.crv, x: jwk.x, y: jwk.y } },
  });
  await kept("readwrite", (s) => s.put({ id: key.id, label: key.label, privateKey: pair.privateKey }, account.user.id));
  return key;
}

/** Signs `text` with `mine`, as the server checks it: `r` then `s`, in
 * base64url. */
export async function signWith(mine, text) {
  const signature = await crypto.subtle.sign({ name: "ECDSA", hash: "SHA-256" }, mine.privateKey, new TextEncoder().encode(text));
  const bytes = String.fromCharCode(...new Uint8Array(signature));
  return btoa(bytes).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** Your keys: those the server has, which of them is this browser's, and a
 * key to make here where this browser has none. `then`, if given, is shown
 * again once one is made, as signing asks for one. */
export async function showKeys(then = null, said = "") {
  let keys = [];
  let mine = null;
  try {
    [{ keys }, mine] = await Promise.all([api("/keys"), myKey()]);
  } catch (e) {
    said = e.message;
  }
  const when = (ms) => new Date(ms).toLocaleDateString();
  const row = (k) =>
    el(
      "li",
      { className: k.removed ? "key-removed" : "" },
      `${k.label}, made ${when(k.added)}`,
      mine?.id === k.id ? el("strong", {}, " (this browser)") : null,
      k.removed ? `, removed ${when(k.removed)}: what it signed stays signed ` : " ",
      k.removed ? null : named(button("Remove", () => removeKey(k, then)), `Remove ${k.label}`),
    );
  const label = el("input", { type: "text", maxLength: 100, value: "", placeholder: "e.g. Laptop", autocomplete: "off" });
  named(label, "A name for this browser's key");
  const make = async () => {
    try {
      await makeKey(label.value.trim() || "This browser");
    } catch (e) {
      showKeys(then, e.message);
      return;
    }
    if (then) {
      then();
    } else {
      showKeys(null, "Made. This browser can sign your table's agreements now.");
    }
  };
  const live = keys.filter((k) => !k.removed);
  show(
    "Your keys",
    el("p", { className: "hint" }, "A key signs your table's agreements, so anyone in the world can check it was you. It is made in this browser, and its secret half never leaves it: not even this server has it. Make one in each browser you sign from. Remove one you no longer use, e.g. on a computer you gave away: what it signed stays signed."),
    keys.length ? el("ul", { className: "keys-list" }, ...live.map(row), ...keys.filter((k) => k.removed).map(row)) : el("p", { className: "hint" }, "You have no keys yet."),
    mine
      ? el("p", { className: "hint" }, `This browser signs with ${mine.label}.`)
      : el(
          "div",
          { className: "buttons" },
          label,
          named(button("Make a key in this browser", make, "main"), "Make a key in this browser"),
        ),
    said ? el("p", { className: "said", role: "status" }, said) : null,
  );
}

async function removeKey(k, then) {
  let said = `${k.label} is removed. What it signed stays signed.`;
  try {
    await api(`/keys/${encodeURIComponent(k.id)}`, null, { method: "DELETE" });
    const mine = await local().catch(() => null);
    if (mine?.id === k.id) {
      await kept("readwrite", (s) => s.delete(account.user.id));
    }
  } catch (e) {
    said = e.message;
  }
  showKeys(then, said);
}
