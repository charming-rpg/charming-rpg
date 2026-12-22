// Records what one play-tester's browser shows, for a video of a play-test
// (see scripts/playtest/video.py, which makes the video from it). Started and
// stopped by pw.mjs (`record start <dir>`, `record stop`), never by hand:
//
//   node scripts/playtest/record.mjs <port> <dir>
//
// It keeps the browser's screencast, which sends a picture only when the
// screen changes, so the minutes a play-tester spends thinking cost nothing:
// each picture is <dir>/frames/<n>.jpg, and <dir>/frames.jsonl says when it
// came (milliseconds, the computer's clock, as narrate's lines are). A
// headless browser draws no pointer, so the page is given one, drawn above
// everything and touching nothing: an arrow which follows the mouse, and a
// ring where it presses, both left out of what `look` and `audit` read, as
// neither has words. It runs until it is sent SIGTERM.
import { createRequire } from "module";
import fs from "fs";
import path from "path";

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), "../..");
const require = createRequire(path.join(ROOT, "web-tests/package.json"));
const { chromium } = require("playwright");
const [port, dir] = process.argv.slice(2);
fs.mkdirSync(path.join(dir, "frames"), { recursive: true });
const log = fs.openSync(path.join(dir, "frames.jsonl"), "a");

// The pointer, made by the DOM alone, as the page allows no innerHTML
// (Trusted Types); kept above the page's own dialogs by the top layer's
// absence of anything higher than the largest z-index
const POINTER = `(() => {
  if (window.__recordPointer) return;
  window.__recordPointer = true;
  const make = () => {
    const ns = "http://www.w3.org/2000/svg";
    const arrow = document.createElementNS(ns, "svg");
    arrow.setAttribute("width", "22");
    arrow.setAttribute("height", "22");
    arrow.setAttribute("viewBox", "0 0 22 22");
    arrow.setAttribute("aria-hidden", "true");
    const shape = document.createElementNS(ns, "path");
    shape.setAttribute("d", "M2 2 L2 18 L6.5 13.5 L9.5 20 L12.5 18.7 L9.6 12.3 L16 12.3 Z");
    shape.setAttribute("fill", "#111");
    shape.setAttribute("stroke", "#fff");
    shape.setAttribute("stroke-width", "1.5");
    arrow.appendChild(shape);
    Object.assign(arrow.style, { position: "fixed", left: "-40px", top: "-40px", zIndex: "2147483647", pointerEvents: "none" });
    document.documentElement.appendChild(arrow);
    addEventListener("mousemove", (e) => {
      arrow.style.left = e.clientX - 2 + "px";
      arrow.style.top = e.clientY - 2 + "px";
    }, true);
    addEventListener("mousedown", (e) => {
      const ring = document.createElement("div");
      ring.setAttribute("aria-hidden", "true");
      Object.assign(ring.style, {
        position: "fixed", left: e.clientX - 18 + "px", top: e.clientY - 18 + "px", width: "36px", height: "36px",
        borderRadius: "50%", border: "3px solid #e0a030", boxSizing: "border-box", zIndex: "2147483646", pointerEvents: "none",
      });
      document.documentElement.appendChild(ring);
      ring.animate([{ transform: "scale(0.4)", opacity: 1 }, { transform: "scale(1.4)", opacity: 0 }], { duration: 600 }).onfinish = () => ring.remove();
    }, true);
  };
  if (document.documentElement) make(); else addEventListener("DOMContentLoaded", make);
})();`;

const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
const context = browser.contexts()[0];
let n = fs.readdirSync(path.join(dir, "frames")).length;
let session = null;

/** Records `page`, leaving whichever was recorded before. A page's dialog
 * is pw.mjs's to answer: listened to here, Playwright leaves it alone, where
 * unheard it would dismiss it unseen. */
async function follow(page) {
  if (page.listenerCount("dialog") === 0) page.on("dialog", () => {});
  if (session) await session.detach().catch(() => {});
  session = await context.newCDPSession(page);
  await session.send("Page.enable");
  await session.send("Page.addScriptToEvaluateOnNewDocument", { source: POINTER });
  await session.send("Runtime.evaluate", { expression: POINTER }).catch(() => {});
  session.on("Page.screencastFrame", ({ data, sessionId }) => {
    n += 1;
    fs.writeFileSync(path.join(dir, "frames", `${String(n).padStart(6, "0")}.jpg`), Buffer.from(data, "base64"));
    fs.writeSync(log, JSON.stringify({ n, t: Date.now() }) + "\n");
    session.send("Page.screencastFrameAck", { sessionId }).catch(() => {});
  });
  await session.send("Page.startScreencast", { format: "jpeg", quality: 85, everyNthFrame: 1 });
}

const pages = () => context.pages().filter((p) => !p.url().startsWith("devtools"));
await follow(pages()[0] ?? (await context.newPage()));
// A page opened later (a link to a new tab) is the one the play-tester looks at
context.on("page", (page) => follow(page).catch((e) => console.error("record:", e.message)));
fs.writeFileSync(path.join(dir, "recording"), String(process.pid));

process.on("SIGTERM", async () => {
  if (session) await session.send("Page.stopScreencast").catch(() => {});
  fs.closeSync(log);
  fs.rmSync(path.join(dir, "recording"), { force: true });
  process.exit(0);
});
