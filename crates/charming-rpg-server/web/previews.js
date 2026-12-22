// The previews of a step's options, worked out in a worker of their own, so
// the page goes on answering while they are: a fifth edition game's 27 spells took the
// page's thread for half a second after each choice (see Sheets in the
// module in docs/page/module.md). It fetches and loads `creation.wasm` and the game
// system itself, and answers what the page asks of it, in order; the page
// holds no copy of either unless this cannot run.
// It is a classic script, as the model is, so it needs no import map.

"use strict";

let exports = null;
// How many times each function was called, which the page's tests read
const calls = {};
// The game system loaded, as the page names it, and its loading
let loaded = null;
// The tag the server gave the rules loaded, to ask whether they have changed
let tag = null;
let ready = Promise.resolve();

/** Puts text into the module's memory: where it is, and its length. */
function write(text) {
  const bytes = new TextEncoder().encode(text);
  const ptr = exports.alloc(bytes.length);
  new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
  return [ptr, bytes.length];
}

/** Calls one of the module's functions with text, and gives its answer as
 * text, which the module handed over with its length first. */
function call(name, text) {
  const { memory, release } = exports;
  const out = exports[name](...write(text));
  const size = new DataView(memory.buffer).getUint32(out, true);
  const answer = new TextDecoder().decode(new Uint8Array(memory.buffer, out + 4, size));
  release(out, size + 4);
  return answer;
}

/** Fetches the module and the game system's rules, both by address, and
 * loads them: the rules as the server sent them, as text, so they never
 * pass through the page. Where it cannot, it says so, and the page asks its
 * own module. */
async function load({ module, rules, key, again }) {
  const held = again && exports && loaded === key ? { exports, tag } : null;
  exports = null;
  loaded = null;
  calls.loads = (calls.loads ?? 0) + 1;
  try {
    const signal = AbortSignal.timeout(60000);
    // As the page's own requests say they are, with its session's cookie
    const asked = { headers: { "Charming-Page": "1" }, signal };
    if (held) {
      // The game system by that key, asked for again: a design's house rules
      // may have changed under it. If the server says the tag is the same,
      // what is loaded stays, with no module fetched and nothing worked out
      const said = await fetch(rules, asked).catch(() => null);
      // Not heard from: what is loaded is kept, as it was before the asking
      const unheard = !said || (!said.ok && said.status >= 500);
      if (unheard || (said.ok && held.tag && said.headers.get("etag") === held.tag)) {
        ({ exports } = held);
        tag = held.tag;
        loaded = key;
        calls.same = (calls.same ?? 0) + 1;
        postMessage({ kind: "loaded", key, ok: true });
        return;
      }
    }
    const [wasm, said] = await Promise.all([fetch(module, { signal }), fetch(rules, asked)]);
    if (wasm.ok && said.ok) {
      ({ exports } = (await WebAssembly.instantiate(await wasm.arrayBuffer(), {})).instance);
      if (exports.load(...write(await said.text())) === 1) {
        loaded = key;
        tag = said.headers.get("etag");
      } else {
        exports = null;
      }
    }
  } catch {
    exports = null;
  }
  postMessage({ kind: "loaded", key, ok: loaded === key });
}

/** Its answer, null if the module could not say, or undefined if it has not
 * the game system asked of. */
function ask({ key, name, asked }) {
  if (!exports || loaded !== key || !exports[name]) {
    return undefined;
  }
  calls[name] = (calls[name] ?? 0) + 1;
  try {
    return JSON.parse(call(name, JSON.stringify(asked)));
  } catch {
    return null;
  }
}

onmessage = ({ data }) => {
  if (data.kind === "load") {
    ready = ready.then(() => load(data));
  } else if (data.kind === "ask") {
    // Once what was loaded before it is
    ready = ready.then(() => postMessage({ kind: "answer", id: data.id, answer: ask(data) }));
  }
};
