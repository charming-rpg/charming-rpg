// A browser of one's own for a play-tester, kept running between commands
// (see .claude/agents/playtester.md). Each person (gm, a, b...) has a headless
// Chromium, driven through its debugging port with the Playwright the page's
// tests use.
//
//   node scripts/playtest/pw.mjs <who> start [width height]  launch a browser for <who>, 1920x1080 unless told
//   node scripts/playtest/pw.mjs <who> look <file.png>       what a person sees: the screen alone, as a picture,
//                                                            and what is on it and what is out of sight, as text
//   node scripts/playtest/pw.mjs <who> audit                 the screen measured: how far it scrolls, what is cut
//                                                            off, repeated labels, unexplained controls, misaligned
//                                                            cards, small targets
//   node scripts/playtest/pw.mjs <who> snap                  the whole page as an accessibility tree, off-screen too:
//                                                            what a screen reader has, not what a person sees
//   node scripts/playtest/pw.mjs <who> shot <file.png> [full] a screenshot, of the whole page with `full`
//   node scripts/playtest/pw.mjs <who> size <width> <height> change the window's size
//   node scripts/playtest/pw.mjs <who> answer [button]      say the page's own question, open in its dialog, and press
//                                                            the button named (e.g. "Keep it"), or its first with none
//   node scripts/playtest/pw.mjs <who> run <<'JS' ... JS     run Playwright code; `page` and `context` in scope
//   node scripts/playtest/pw.mjs <who> version [url]         what the server plays: its commit, whether it was built
//                                                            dirty, and its API, for the top of the log, so a finding
//                                                            seen again can be told from a fix not yet on the server
//   node scripts/playtest/pw.mjs <who> say <text>            post to the table's chat (stands in for voice)
//   node scripts/playtest/pw.mjs <who> listen [secs]         new chat lines, waiting up to secs (default 120)
//   node scripts/playtest/pw.mjs <who> record start <dir>  record what <who> sees, for a video (scripts/playtest/record.mjs,
//                                                            and video.py, which makes it): the screen as it changes, and a pointer
//   node scripts/playtest/pw.mjs <who> narrate <text>       a line said over the video, at this moment: what is about to be done
//   node scripts/playtest/pw.mjs <who> record stop
//   node scripts/playtest/pw.mjs <who> stop
//
// `start` takes <who>'s usual port, or the next free one a hundred on, so two
// groups' `gm` never meet, and keeps it beside the profile for the rest.
// Profiles, the chat and pids are kept in PLAYTEST_DIR, or else .playtest/ at
// the top of the repository, which git ignores. signin.js, beside this, signs
// a browser in by email. PLAYTEST_CHROME_ARGS adds to
// how Chromium starts, one argument a line, e.g. "--host-resolver-rules=MAP
// game.example.org 127.0.0.1" for a server whose public name this computer
// cannot reach, and "--blink-settings=primaryHoverType=2,availableHoverTypes=2,
// primaryPointerType=4,availablePointerTypes=4" for a mouse which can point
// (headless Chromium says it has none, so `(hover: none)` holds). A page's
// confirm(), alert() or prompt() is printed as DIALOG and answered OK, or
// Cancel with PLAYTEST_DIALOG=dismiss.
import { createRequire } from "module";
import { spawn } from "child_process";
import fs from "fs";
import net from "net";
import path from "path";

const ROOT = path.resolve(path.dirname(new URL(import.meta.url).pathname), "../..");
const require = createRequire(path.join(ROOT, "web-tests/package.json"));
const { chromium } = require("playwright");
const DIR = process.env.PLAYTEST_DIR ?? path.join(ROOT, ".playtest");
fs.mkdirSync(DIR, { recursive: true });
const [who, cmd, ...args] = process.argv.slice(2);
const PORTS = { gm: 9301, a: 9302, b: 9303, org: 9304 };
const preferred = PORTS[who] ?? 9310 + ([...(who ?? "")].reduce((s, c) => s + c.charCodeAt(0), 0) % 80);
// The port `start` took, kept beside the profile, so a `gm` in another
// PLAYTEST_DIR, started first, is never driven by mistake; else the usual one
const portFile = `${DIR}/port-${who}`;
let port = fs.existsSync(portFile) ? Number(fs.readFileSync(portFile, "utf8")) : preferred;
let ep = `http://127.0.0.1:${port}`;

/** Whether nothing listens on `p`, on either loopback address, as a browser
 * left running, or another group's, would. */
async function free(p) {
  const tryOn = (host) =>
    new Promise((resolve) => {
      const server = net.createServer();
      server.once("error", (e) => resolve(e.code === "EADDRNOTAVAIL"));
      server.listen(p, host, () => server.close(() => resolve(true)));
    });
  return (await tryOn("127.0.0.1")) && (await tryOn("::1"));
}

/** The browser, with its page at the size chosen: a size set over one
 * connection is lost with it, so it is kept, and set again on each. */
async function connect() {
  const browser = await chromium.connectOverCDP(ep);
  const context = browser.contexts()[0];
  const page = context.pages().filter((p) => !p.url().startsWith("devtools"))[0] ?? (await context.newPage());
  const sized = `${DIR}/size-${who}`;
  if (fs.existsSync(sized)) {
    const [width, height] = fs.readFileSync(sized, "utf8").split("x").map(Number);
    await page.setViewportSize({ width, height });
  }
  return { browser, context, page };
}

/** What is on the screen, in the page: each heading, tab, button, field and
 * line of text a person can see without scrolling, and how much there is
 * out of sight, below, to the right, and in panels which scroll. */
function onScreen() {
  const W = innerWidth;
  const H = innerHeight;
  const seen = (r) => r.width > 0 && r.height > 0 && r.bottom > 0 && r.right > 0 && r.top < H && r.left < W;
  // Inside a closed fold is not shown, though it keeps its layout
  const shown = (e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true, contentVisibilityAuto: true });
  // Clipped by a scrolling ancestor counts as out of sight
  const clipped = (e, r) => {
    for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) {
      const s = getComputedStyle(p);
      if (/(auto|scroll|hidden)/.test(s.overflowY + s.overflowX)) {
        const q = p.getBoundingClientRect();
        if (r.bottom <= q.top || r.top >= q.bottom || r.right <= q.left || r.left >= q.right) {
          return true;
        }
      }
    }
    return false;
  };
  const text = (e) => (e.getAttribute("aria-label") || e.innerText || e.value || e.placeholder || "").replace(/\s+/g, " ").trim().slice(0, 80);
  const kinds = [
    ["h1,h2,h3,h4", "heading"],
    ["[role=tab]", "tab"],
    ["button,[role=button],summary", "button"],
    ["a[href]", "link"],
    ["input,select,textarea", "field"],
    ["[role=dialog],dialog[open]", "dialog"],
    ["p,li,td,label", "text"],
  ];
  const lines = [];
  let below = 0;
  let right = 0;
  let hiddenInPanels = 0;
  const done = new Set();
  for (const [selector, kind] of kinds) {
    for (const e of document.querySelectorAll(selector)) {
      if (done.has(e) || !shown(e)) {
        continue;
      }
      done.add(e);
      const r = e.getBoundingClientRect();
      if (r.width === 0 || r.height === 0) {
        continue;
      }
      if (!seen(r)) {
        if (kind !== "text") {
          if (r.top >= H) below++;
          else if (r.left >= W) right++;
        }
        continue;
      }
      if (clipped(e, r)) {
        if (kind !== "text") hiddenInPanels++;
        continue;
      }
      // Text only where it is not inside a control already listed
      if (kind === "text" && e.closest("button,summary,[role=tab],a,h1,h2,h3,h4")) {
        continue;
      }
      const words = text(e);
      if (words) {
        lines.push(`${kind}: ${words}${kind === "button" && e.disabled ? " (disabled)" : ""}`);
      }
    }
  }
  const tall = document.documentElement.scrollHeight;
  return {
    url: location.href,
    screen: `${W}x${H}`,
    page: `${(tall / H).toFixed(1)} screens tall, scrolled to ${(scrollY / H).toFixed(1)}`,
    out_of_sight: { controls_below: below, controls_to_the_right: right, controls_in_panels_scrolled_away: hiddenInPanels },
    on_screen: lines.slice(0, 160),
  };
}

/** The screen measured, for what a person would be put off by but a
 * snapshot of the page hides: how far it and its panels scroll, text cut
 * off, the same label more than once in one place, controls which do not
 * say what they do, cards whose insides do not line up, and targets too
 * small to tap. */
function audit() {
  const H = innerHeight;
  const W = innerWidth;
  const label = (e) => (e.getAttribute("aria-label") || e.innerText || "").replace(/\s+/g, " ").trim().slice(0, 60);
  const where = (e) => {
    const box = e.closest("section,[role=region],[role=dialog],dialog,aside,main,header");
    const head = box?.querySelector("h1,h2,h3,h4");
    return (box?.getAttribute("aria-label") || head?.innerText || box?.className || "page").toString().replace(/\s+/g, " ").trim().slice(0, 40);
  };
  const visible = (e) => {
    const r = e.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true, contentVisibilityAuto: true });
  };
  const out = {};
  out.page = {
    screens_tall: Number((document.documentElement.scrollHeight / H).toFixed(1)),
    scrolls_sideways: document.documentElement.scrollWidth > W + 1,
  };
  // Panels which scroll, and how far
  out.scrolling_panels = [...document.querySelectorAll("*")]
    .filter((e) => visible(e) && /(auto|scroll)/.test(getComputedStyle(e).overflowY) && e.scrollHeight > e.clientHeight * 1.5 && e.clientHeight > 50)
    .map((e) => `${where(e)}: ${(e.scrollHeight / e.clientHeight).toFixed(1)} times its height`)
    .slice(0, 15);
  // Text cut short
  out.cut_off = [...document.querySelectorAll("body *")]
    .filter((e) => visible(e) && e.children.length === 0 && e.scrollWidth > e.clientWidth + 1 && /(hidden|clip)/.test(getComputedStyle(e).overflowX))
    .map((e) => `${where(e)}: "${label(e)}"`)
    .slice(0, 20);
  // One label twice or more in one place
  const counts = new Map();
  for (const b of document.querySelectorAll("button,[role=tab],a[href]")) {
    if (!visible(b) || !label(b)) continue;
    const key = `${where(b)} | ${label(b)}`;
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  out.repeated_labels = [...counts].filter(([, n]) => n > 1).map(([k, n]) => `${k} x${n}`).slice(0, 25);
  // Controls whose words say little: a count, a symbol, "...", with nothing more on pointing
  out.unexplained = [...document.querySelectorAll("button,summary,[role=tab]")]
    .filter((e) => visible(e) && /^(\d+ more|\.\.\.|…|[^\p{L}\p{N}]{1,2}|more|details?)$/iu.test((e.innerText || "").trim()) && !e.title && !e.getAttribute("aria-label"))
    .map((e) => `${where(e)}: "${(e.innerText || "").trim()}"`)
    .slice(0, 20);
  // Cards side by side or in a column whose insides start at different places
  const misaligned = [];
  for (const parent of document.querySelectorAll("ul,ol,div,section")) {
    const kids = [...parent.children].filter((k) => visible(k) && k.className && k.firstElementChild);
    if (kids.length < 2) continue;
    const byClass = new Map();
    for (const k of kids) byClass.set(k.className, [...(byClass.get(k.className) ?? []), k]);
    for (const [cls, same] of byClass) {
      if (same.length < 2) continue;
      const insets = same.map((k) => {
        const inner = [...k.children].find((c) => visible(c) && !c.matches("button,summary") && c.getBoundingClientRect().width > 40);
        return inner ? Math.round(inner.getBoundingClientRect().left - k.getBoundingClientRect().left) : null;
      }).filter((v) => v !== null);
      if (insets.length >= 2 && Math.max(...insets) - Math.min(...insets) > 4) {
        misaligned.push(`${where(parent)}: .${String(cls).split(" ")[0]} insides start ${Math.min(...insets)} to ${Math.max(...insets)}px in`);
      }
    }
  }
  out.misaligned = [...new Set(misaligned)].slice(0, 15);
  // Targets smaller than 24px, the least WCAG 2.2 allows
  out.small_targets = [...document.querySelectorAll("button,a[href],input,select,[role=tab]")]
    .filter((e) => {
      const r = e.getBoundingClientRect();
      return visible(e) && (r.width < 24 || r.height < 24) && e.type !== "hidden";
    })
    .map((e) => `${where(e)}: "${label(e) || e.type}"`)
    .slice(0, 15);
  return out;
}

if (cmd === "start") {
  const [w, h] = [args[0] ?? 1920, args[1] ?? 1080];
  port = preferred;
  while (!(await free(port))) {
    port += 100;
    if (port > 65000) {
      console.error("no free port for", who);
      process.exit(1);
    }
  }
  ep = `http://127.0.0.1:${port}`;
  fs.writeFileSync(portFile, String(port));
  const child = spawn(
    chromium.executablePath(),
    [
      "--headless=new",
      `--remote-debugging-port=${port}`,
      `--user-data-dir=${DIR}/profile-${who}`,
      "--ignore-certificate-errors",
      `--window-size=${w},${h}`,
      "--no-first-run",
      "--no-default-browser-check",
      // As Playwright starts one: a headless window counts as hidden, and
      // without these its drawing and timers are slowed or stopped, so a
      // click waits for ever for the page to settle
      "--disable-backgrounding-occluded-windows",
      "--disable-renderer-backgrounding",
      "--disable-background-timer-throttling",
      "--disable-ipc-flooding-protection",
      ...(process.env.PLAYTEST_CHROME_ARGS ?? "").split("\n").map((a) => a.trim()).filter(Boolean),
      "about:blank",
    ],
    { detached: true, stdio: "ignore" },
  );
  child.unref();
  fs.writeFileSync(`${DIR}/pid-${who}`, String(child.pid));
  fs.writeFileSync(`${DIR}/size-${who}`, `${w}x${h}`);
  for (let i = 0; i < 50; i++) {
    try {
      await (await fetch(ep + "/json/version")).json();
    } catch {
      await new Promise((r) => setTimeout(r, 200));
      continue;
    }
    // Headless Chromium makes no window narrower than 500, so a phone's size is the page's
    await connect();
    console.log("started", who, port, `${w}x${h}`);
    process.exit(0);
  }
  console.error("did not start");
  process.exit(1);
} else if (cmd === "say") {
  fs.appendFileSync(`${DIR}/chat.md`, `[${who}] ${args.join(" ")}\n`);
  console.log("said");
} else if (cmd === "listen") {
  // Prints chat lines since this person last listened; waits up to N seconds (default 120) for one.
  const mark = `${DIR}/read-${who}`;
  const secs = Number(args[0] ?? 120);
  const seenSoFar = fs.existsSync(mark) ? Number(fs.readFileSync(mark, "utf8")) : 0;
  const lines = () => (fs.existsSync(`${DIR}/chat.md`) ? fs.readFileSync(`${DIR}/chat.md`, "utf8").split("\n").filter(Boolean) : []);
  let all = lines();
  const end = Date.now() + secs * 1000;
  while (Date.now() < end && !all.slice(seenSoFar).some((l) => !l.startsWith(`[${who}]`))) {
    await new Promise((r) => setTimeout(r, 1000));
    all = lines();
  }
  fs.writeFileSync(mark, String(all.length));
  const fresh = all.slice(seenSoFar);
  console.log(fresh.length ? fresh.join("\n") : "(nothing new)");
} else if (cmd === "record") {
  const kept = `${DIR}/record-${who}`;
  if (args[0] === "start") {
    if (!args[1]) {
      console.error("record start needs a folder for the recording, e.g. record start /data/video/maker");
      process.exit(2);
    }
    const dir = path.resolve(args[1]);
    fs.mkdirSync(dir, { recursive: true });
    const child = spawn(process.execPath, [path.join(ROOT, "scripts/playtest/record.mjs"), String(port), dir], {
      detached: true,
      stdio: ["ignore", "ignore", fs.openSync(path.join(dir, "record.log"), "a")],
    });
    child.unref();
    fs.writeFileSync(kept, `${child.pid}\n${dir}`);
    for (let i = 0; i < 50 && !fs.existsSync(path.join(dir, "recording")); i++) {
      await new Promise((r) => setTimeout(r, 200));
    }
    console.log(fs.existsSync(path.join(dir, "recording")) ? `recording ${who} to ${dir}` : `did not start: see ${dir}/record.log`);
  } else if (args[0] === "stop") {
    const [pid, dir] = fs.existsSync(kept) ? fs.readFileSync(kept, "utf8").split("\n") : [];
    try {
      process.kill(Number(pid), "SIGTERM");
    } catch {
      // Gone already
    }
    for (let i = 0; dir && i < 50 && fs.existsSync(path.join(dir, "recording")); i++) {
      await new Promise((r) => setTimeout(r, 200));
    }
    fs.rmSync(kept, { force: true });
    console.log(dir ? `stopped recording ${who}; it is in ${dir}` : "nothing was recording");
  } else {
    console.error("record start <dir> or record stop");
    process.exitCode = 2;
  }
} else if (cmd === "narrate") {
  const kept = `${DIR}/record-${who}`;
  if (!fs.existsSync(kept)) {
    console.error("nothing is recording: record start <dir> first");
    process.exit(1);
  }
  const dir = fs.readFileSync(kept, "utf8").split("\n")[1];
  fs.appendFileSync(path.join(dir, "narration.jsonl"), JSON.stringify({ t: Date.now(), text: args.join(" ") }) + "\n");
  console.log("narrated");
} else if (cmd === "stop") {
  try {
    process.kill(Number(fs.readFileSync(`${DIR}/pid-${who}`, "utf8")));
  } catch {
    // Gone already
  }
  fs.rmSync(portFile, { force: true });
  console.log("stopped");
} else {
  const { context, page } = await connect();
  // The page asks in its own dialog now (`#ask-dialog`, buttons named for
  // their answers: click one with `snap` and `click`), the workshop's too. A page's own confirm(), alert() or prompt() is said, and answered OK, as
  // a person reading it mostly would; PLAYTEST_DIALOG=dismiss answers Cancel.
  // Unanswered, Playwright would dismiss it unseen, and the page take that as
  // Cancel. A `run` which listens for dialogs itself answers them alone.
  page.on("dialog", async (dialog) => {
    const cancel = process.env.PLAYTEST_DIALOG === "dismiss";
    const own = page.listenerCount("dialog") > 1;
    console.log(`DIALOG (${dialog.type()}): ${dialog.message()}\n  -> answered ${own ? "by the run's own handler" : cancel ? "Cancel" : "OK"}`);
    if (own) return;
    await (cancel ? dialog.dismiss() : dialog.accept()).catch(() => {});
  });
  try {
    if (cmd === "look") {
      if (!args[0]) throw new Error("look needs a file to save the screen to, e.g. look shots/turns-1.png");
      await page.screenshot({ path: args[0] });
      const seen = await page.evaluate(onScreen);
      console.log(`Saved the screen to ${args[0]}: open it, and judge it as a person would.`);
      console.log(JSON.stringify(seen, null, 1));
    } else if (cmd === "audit") {
      console.log(JSON.stringify(await page.evaluate(audit), null, 1));
    } else if (cmd === "snap") {
      console.log(`URL: ${page.url()}\n(The whole page, off-screen too; use look for what a person sees.)\n` + (await page.locator("body").ariaSnapshot()));
    } else if (cmd === "shot") {
      await page.screenshot({ path: args[0], fullPage: args[1] === "full" });
      console.log("saved", args[0]);
    } else if (cmd === "size") {
      await page.setViewportSize({ width: Number(args[0]), height: Number(args[1]) });
      fs.writeFileSync(`${DIR}/size-${who}`, `${args[0]}x${args[1]}`);
      console.log("size", `${args[0]}x${args[1]}`);
    } else if (cmd === "answer") {
      const box = page.locator("#ask-dialog[open]");
      if ((await box.count()) === 0) {
        throw new Error("The page is asking nothing now.");
      }
      const title = (await box.locator("h2").count()) ? `${await box.locator("h2").innerText()} ` : "";
      console.log(`ASKED: ${title}${(await box.locator("p").allInnerTexts()).join(" ")}`);
      const buttons = await box.getByRole("button").allInnerTexts();
      console.log(`Buttons: ${buttons.join(" | ")}`);
      const name = args[0] ?? buttons[0];
      await box.getByRole("button", { name, exact: true }).click();
      console.log(`-> pressed ${name}`);
    } else if (cmd === "version") {
      // Asked by the browser, so its host rules hold, of the server of the
      // page open; with none, `url` (or PLAYTEST_URL) is opened first
      const url = args[0] ?? process.env.PLAYTEST_URL;
      if (!page.url().startsWith("http") || args[0]) {
        if (!url) throw new Error("No page is open: say the server's address, e.g. version https://game.example.org/charming/");
        await page.goto(url, { waitUntil: "domcontentloaded" });
      }
      const v = await page.evaluate(async () => (await fetch(new URL("api/v1/version", document.baseURI))).json());
      const short = String(v.commit).slice(0, 12);
      console.log(`Played: charming ${v.version}, commit ${short}${v.dirty ? " (dirty: built with changes not committed)" : ""}, API ${v.api}`);
      console.log("Put this line at the top of the log.");
    } else if (cmd === "run") {
      const code = fs.readFileSync(0, "utf8");
      const fn = new (Object.getPrototypeOf(async function () {}).constructor)("page", "context", code);
      const out = await fn(page, context);
      if (out !== undefined) console.log(typeof out === "string" ? out : JSON.stringify(out, null, 2));
    } else {
      console.error("unknown command; see the top of scripts/playtest/pw.mjs");
      process.exitCode = 2;
    }
  } catch (e) {
    console.error("ERROR:", e.message.split("\n").slice(0, 6).join("\n"));
    process.exitCode = 1;
  }
  // Leave the browser and its page running.
  process.exit();
}
