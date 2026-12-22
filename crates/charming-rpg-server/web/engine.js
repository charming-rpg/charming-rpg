// The engine, built for the browser, as three modules, each fetched and
// compiled once for the page, and only by what uses it: creation.wasm, the
// previews of making a character and its sheet; maps.wasm, the previews of
// moving on a map, which needs none of making a character, usually done in
// another session; and workshop.wasm, a file's structure, only for the
// workshop (see Module budget in docs/page/module.md).

export const Engine = (() => {
  // Each module's exports, as it loads, or null if it cannot
  const loading = new Map();
  const MODULES = {
    creation: ["charming-creation", "creation.wasm"],
    maps: ["charming-maps", "maps.wasm"],
    workshop: ["charming-workshop", "workshop.wasm"],
  };

  /** A module's exports, `creation`, `maps` or `workshop`, or null if it
   * cannot be had. One which failed is fetched again the next time it is
   * asked for. */
  function load(which) {
    const [meta, path] = MODULES[which];
    // A page left behind by an upgrade has no module: it is the server's
    // which would be asked, and an old page's reading of its answers is not
    // to be trusted (see The module in docs/page/module.md)
    if (document.documentElement.dataset.stale) {
      return Promise.resolve(null);
    }
    if (!loading.has(which)) {
      const fetching = (async () => {
        try {
          // By its stamp, from the page, so a new module is fetched at once
          // and an unchanged one is kept (see `web.rs`)
          const at = document.querySelector(`meta[name="${meta}"]`)?.content ?? path;
          const answer = await fetch(at);
          if (!answer.ok) {
            return null;
          }
          const { instance } = await WebAssembly.instantiate(await answer.arrayBuffer(), {});
          return instance.exports;
        } catch {
          return null;
        }
      })();
      loading.set(which, fetching);
    }
    const ready = loading.get(which);
    ready.then((exports) => {
      if (!exports && loading.get(which) === ready) {
        loading.delete(which);
      }
    });
    return ready;
  }

  /** Puts text into the module's memory: where it is, and its length. */
  function write(exports, text) {
    const bytes = new TextEncoder().encode(text);
    const ptr = exports.alloc(bytes.length);
    new Uint8Array(exports.memory.buffer, ptr, bytes.length).set(bytes);
    return [ptr, bytes.length];
  }

  /** Calls one of the module's functions with text, and gives its answer as
   * text, which the module handed over with its length first. */
  function call(exports, name, text) {
    const { memory, release } = exports;
    const out = exports[name](...write(exports, text));
    const size = new DataView(memory.buffer).getUint32(out, true);
    const answer = new TextDecoder().decode(new Uint8Array(memory.buffer, out + 4, size));
    release(out, size + 4);
    return answer;
  }

  /** Asks the module with JSON, and gives its JSON answer, or null. */
  function ask(exports, name, asked) {
    try {
      return JSON.parse(call(exports, name, JSON.stringify(asked)));
    } catch {
      return null;
    }
  }

  /** `creation.wasm` in a worker of its own, `previews.js`, which holds the
   * only copy of it and of the game system, and answers what the page asks
   * of it, so the page goes on answering while it works (see Sheets in the
   * module in docs/page/module.md). `load` has it fetch the game system from an address,
   * by a key the page names it by, so the game system never passes through
   * the page; `ask` gives a promise of its answer, of null if it cannot
   * say, or of undefined if it cannot be asked, as when there is no worker
   * or it has not that game system: the page then asks its own module. */
  function apart() {
    let worker = null;
    let key = null;
    let next = 0;
    const waiting = new Map();
    const done = (id, answer) => {
      waiting.get(id)?.(answer);
      waiting.delete(id);
    };
    return {
      load(named, rulesAt, again = false) {
        key = named;
        if (document.documentElement.dataset.stale) {
          return;
        }
        try {
          if (!worker) {
            const at = document.querySelector('meta[name="charming-previews"]')?.content ?? "previews.js";
            worker = new Worker(Model.scriptUrl(at), { name: "charming-previews" });
            worker.onmessage = ({ data }) => {
              if (data.kind === "answer") {
                done(data.id, data.answer);
              }
            };
            // A worker which cannot run answers nothing more: each waiting
            // is answered undefined, and none is asked of it again
            worker.onerror = () => {
              worker = null;
              for (const id of [...waiting.keys()]) {
                done(id, undefined);
              }
            };
          }
          const [, path] = MODULES.creation;
          const module = document.querySelector('meta[name="charming-creation"]')?.content ?? path;
          worker.postMessage({
            kind: "load",
            key: named,
            module: new URL(module, document.baseURI).href,
            rules: rulesAt,
            again,
          });
        } catch {
          worker = null;
        }
      },
      ask(name, asked) {
        if (!worker) {
          return Promise.resolve(undefined);
        }
        const id = next++;
        const answer = new Promise((resolve) => waiting.set(id, resolve));
        worker.postMessage({ kind: "ask", id, key, name, asked });
        return answer;
      },
    };
  }

  return { load, write, ask, apart };
})();
