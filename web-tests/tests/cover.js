// What of the browser's module runs (see scripts/module-coverage.sh), only
// when CHARMING_COVER_WASM names a marked module: it is served in place of
// the one CHARMING_COVER_NAME names, e.g. maps.wasm, and after each call into it, the functions newly marked are
// written to CHARMING_COVER_OUT, one to a line after the export called.
const fs = require("fs");

const BASE = 1024;

const script = (count) => `(() => {
  const real = WebAssembly.instantiate.bind(WebAssembly);
  WebAssembly.instantiate = async (bytes, imports) => {
    const made = await real(bytes, imports);
    const raw = made.instance.exports;
    const seen = new Uint8Array(${count});
    const report = (name) => {
      const marks = new Uint8Array(raw.memory.buffer, ${BASE}, ${count});
      const fresh = [];
      for (let i = 0; i < ${count}; i++) {
        if (marks[i] && !seen[i]) { seen[i] = 1; fresh.push(i); }
      }
      if (fresh.length) window.__charmingCover(name, fresh);
    };
    const exports = {};
    for (const [name, value] of Object.entries(raw)) {
      exports[name] = typeof value !== "function" ? value : (...args) => {
        try { return value(...args); } finally { report(name); }
      };
    }
    return { module: made.module, instance: { exports } };
  };
})();`;

/** Covers a browser context's pages, if asked to. */
async function cover(context) {
  const marked = process.env.CHARMING_COVER_WASM;
  if (!marked) {
    return;
  }
  const out = process.env.CHARMING_COVER_OUT;
  await context.route(`**/${process.env.CHARMING_COVER_NAME}*`, (route) =>
    route.fulfill({ path: marked, contentType: "application/wasm" }));
  await context.exposeBinding("__charmingCover", (_source, name, fresh) =>
    fs.appendFileSync(out, fresh.map((i) => `${name} ${i}`).join("\n") + "\n"));
  await context.addInitScript(script(Number(process.env.CHARMING_COVER_COUNT)));
}

module.exports = { cover };
