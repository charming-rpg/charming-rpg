// What a person waits for on the page, and how the page fails, measured here
// and sent back by the model to the server, which counts them beside its own
// (see What the page measures in docs/page/module.md). Each wait is an operation, from
// the click to all it set off drawn and presented: it has a trace of its own,
// made at the click, which each request sent in it carries (`traceparent`),
// so the server's spans are within it, and the server sends it as a span with
// the long tasks in it and the drawing as parts of it. Only names of what the
// page does are sent, never what a world holds or a person typed, and only
// the kinds the server knows, which `crates/charming-rpg-server/src/api/
// telemetry.rs` lists too: any other is not measured.

/** What a person waits for, by what they did: a choice in the character
 * maker, Next in it, Finish, an action, a move on the map, a sheet, a map or
 * a world opened, a seat taken, a tab of the workshop shown, a file of a design saved, a
 * tab of the GM's page shown, a dialog read from the world, and an
 * encounter's difficulty weighed. */
const WAITS = [
  "maker.choice",
  "maker.next",
  "maker.finish",
  "action",
  "move",
  "sheet",
  "map",
  "world",
  "seat",
  "workshop.tab",
  "workshop.save",
  "gm.tab",
  "dialog",
  "encounter",
];
/** The screens a long task may be on. */
const SCREENS = ["start", "maker", "workshop", "gm", "users", "play", "table", "window"];
/** The page's failures: a screen it could not draw, an error nothing
 * caught, and a promise whose failure nothing handled. */
const FAILURES = ["draw", "error", "rejection"];
// The most of a failure's message sent; the server keeps no more.
const MESSAGE_CHARS = 300;
// The most kept until the model is there to take them.
const EARLY_MOST = 50;

// Where what is measured goes: the model, once the page has one.
let sink = null;
const early = [];
// The world open, if any, which tells the screen.
let worldOpen = () => null;

function note(item) {
  if (sink) {
    sink(item);
  } else if (early.length < EARLY_MOST) {
    early.push(item);
  }
}

/** Sends what is measured to `link`, the model, from now on, and what was
 * measured before; `world` gives the world open, if any. */
export function connect(link, world) {
  sink = (item) => link.measured(item);
  worldOpen = world;
  for (const item of early.splice(0)) {
    sink(item);
  }
}

/** The screen the page shows, which a long task is told by. */
function screen() {
  const at = location.hash;
  const shown = at.startsWith("#draft/")
    ? "maker"
    : at.startsWith("#design/")
      ? "workshop"
      : at.startsWith("#gm")
        ? "gm"
        : at === "#users"
          ? "users"
          : null;
  const world = worldOpen();
  return shown ?? (world ? (world.window ? "window" : world.gm ? "table" : "play") : "start");
}

/** Once the page has presented what was just done: after the next frame,
 * and whatever was queued behind it. Gives when that frame was drawn, which
 * work queued behind it, as the maker's options' words, does not move. */
const drawn = () =>
  new Promise((done) =>
    requestAnimationFrame(() => {
      const at = performance.now();
      setTimeout(() => done(at), 0);
    }),
  );

/** An id of `bytes` random bytes, as hex, as W3C Trace Context has them. */
const hex = (bytes) =>
  Array.from(crypto.getRandomValues(new Uint8Array(bytes)), (b) => b.toString(16).padStart(2, "0")).join("");

/** A time of `performance.now()`, as milliseconds since 1970, by the
 * browser's clock: the server puts it on its own by the batch's `now`. */
const epoch = (t) => Math.round(performance.timeOrigin + t);

// The operations under way, the latest last, and the last few ended, which
// a long task the browser tells of late is found in.
const open = [];
const ended = [];
const ENDED_KEPT = 20;
// How long an operation may be under way before it is given up on: two
// minutes, which no click should take
const ABANDONED_MS = 120000;

/** The `traceparent` of the operation under way, the latest begun, for
 * each request the page sends in it, or undefined if none is. */
export function traceparent() {
  const op = open.at(-1);
  return op ? `00-${op.trace}-${op.span}-01` : undefined;
}

/** Starts an operation of `kind` now, as a person clicks, which the
 * function it gives ends, once what it did is presented, and what it set off
 * to draw after (`holdOpen`) is too. A page out of sight draws nothing, so
 * an operation which ends there says nothing of Charming, and is not
 * counted. */
export function begin(kind) {
  const op = { kind, trace: hex(16), span: hex(8), from: performance.now(), to: null, parts: [], holds: 0, free: null };
  op.freed = new Promise((done) => {
    op.free = done;
  });
  open.push(op);
  // One never ended, as by a failure nothing caught, stops being the one
  // under way, so it carries no later request's trace, and is not counted
  setTimeout(() => {
    if (op.to === null && open.includes(op)) {
      open.splice(open.indexOf(op), 1);
    }
  }, ABANDONED_MS);
  let over = false;
  return async () => {
    if (over) {
      return;
    }
    over = true;
    const settled = performance.now();
    op.parts.push({ name: "draw", span: hex(8), from: settled, to: await drawn() });
    while (op.holds > 0) {
      await op.freed;
    }
    finish(op);
  };
}

/** Says the operation under way has more to draw, later than its answer,
 * as the options' words in the maker, or a map's pictures: it ends only once
 * that is presented too, which the function this gives says, as a part of
 * it, `fill`. With no operation under way, it does nothing. */
export function holdOpen() {
  const op = open.at(-1);
  if (!op) {
    return () => {};
  }
  op.holds += 1;
  const from = performance.now();
  let over = false;
  return async () => {
    if (over) {
      return;
    }
    over = true;
    op.parts.push({ name: "fill", span: hex(8), from, to: await drawn() });
    op.holds -= 1;
    if (op.holds === 0) {
      op.free();
      op.freed = new Promise((done) => {
        op.free = done;
      });
    }
  };
}

/** Holds the operation under way open, or, with none, as when another's
 * notice changes the map, begins one of `kind`. Either way, the function it
 * gives ends it. */
export function holdOrBegin(kind) {
  return open.length ? holdOpen() : begin(kind);
}

function finish(op) {
  // Ended as its last part was presented
  op.to = Math.max(op.from, ...op.parts.map((p) => p.to));
  if (!open.includes(op)) {
    return;
  }
  open.splice(open.indexOf(op), 1);
  ended.push(op);
  if (ended.length > ENDED_KEPT) {
    ended.shift();
  }
  if (!WAITS.includes(op.kind) || document.visibilityState !== "visible") {
    return;
  }
  note({
    wait: op.kind,
    ms: Math.round(op.to - op.from),
    trace: op.trace,
    span: op.span,
    start: epoch(op.from),
    parts: op.parts.map((p) => ({ name: p.name, span: p.span, start: epoch(p.from), ms: Math.round(p.to - p.from) })),
  });
}

/** The operation a moment `t` was in: the latest begun before it, under
 * way then. */
function opAt(t) {
  for (const op of [...open, ...ended].sort((a, b) => b.from - a.from)) {
    if (op.from <= t && (op.to === null || t <= op.to)) {
      return op;
    }
  }
  return null;
}

/** Times `work`, a promise or a function which gives one, as a wait of
 * `kind`, and gives what it gives. With no work, nothing is timed. */
export async function timed(kind, work) {
  if (!work) {
    return work;
  }
  const done = begin(kind);
  try {
    return await (typeof work === "function" ? work() : work);
  } finally {
    done();
  }
}

/** A failure's message as it is sent: what it quotes, which may be what a
 * person typed or a world holds, as a browser quotes the text it could not
 * read as JSON, and any address, left out. */
function plain(error) {
  const said = String(error?.message ?? error ?? "");
  return said
    .replace(/(["`])[\s\S]*?(\1|$)/g, "$1…$2")
    .split(/\s+/)
    .map((word) => (word.includes("://") ? "…" : word))
    .join(" ")
    .slice(0, MESSAGE_CHARS);
}

/** Where in the page's code a failure was: `file.js:line:column`, from its
 * stack, or else as the browser said it, never the file's address. */
function placeOf(error, file, line, column) {
  const found = String(error?.stack ?? "").match(/([\w.-]+\.m?js):(\d+)(?::(\d+))?/);
  if (found) {
    return found.slice(1).filter(Boolean).join(":");
  }
  const name = file?.split(/[?#]/)[0].split("/").pop();
  return name ? [name, line, column].filter(Boolean).join(":") : undefined;
}

/** Says the page failed, as `kind`, at `level`, "error" or "warn". */
export function failed(kind, error, level = "error", at = placeOf(error)) {
  if (FAILURES.includes(kind)) {
    note({ failure: kind, level, message: plain(error), at, trace: open.at(-1)?.trace });
  }
}

let loaded = false;

/** The page's first screen is drawn: the time since the browser began to
 * load it is measured, once. */
export async function firstDrawn() {
  if (loaded || document.visibilityState !== "visible") {
    loaded = true;
    return;
  }
  loaded = true;
  await drawn();
  note({ load: Math.round(performance.now()) });
}

addEventListener("error", (event) => {
  const at = placeOf(event.error) ?? placeOf(null, event.filename, event.lineno, event.colno);
  failed("error", event.error ?? event.message, "error", at);
});
addEventListener("unhandledrejection", (event) => failed("rejection", event.reason, "warn"));

/** A task which kept the page from answering, from `start` for `ms`,
 * found `by` one of `MEASURED_BY`, and the script which held it, if known;
 * a span of the operation it came in, if any. */
function longTask(start, ms, by, script) {
  const on = screen();
  if (!SCREENS.includes(on)) {
    return;
  }
  const op = opAt(start);
  note({
    long_task: on,
    ms: Math.round(ms),
    by,
    script,
    ...(op ? { trace: op.trace, parent: op.span, span: hex(8), start: epoch(start) } : {}),
  });
}

/** How a long task was found (see `MEASURED_BY` in the server's
 * `telemetry.rs`). */
const MEASURED_BY = ["task", "frame", "lag"];

/** The script which held a frame longest, as `file.js:function`, never its
 * address. */
function scriptOf(frame) {
  const script = [...(frame.scripts ?? [])].sort((a, b) => b.duration - a.duration)[0];
  const file = script?.sourceURL?.split(/[?#]/)[0].split("/").pop();
  if (!file || !/^[\w.-]{1,64}$/.test(file)) {
    return undefined;
  }
  const fn = (script.sourceFunctionName ?? "").replace(/[^\w$.<>-]/g, "").slice(0, 64);
  return fn ? `${file}:${fn}` : file;
}

// What kept the page from answering, 50 ms or more: where the browser says
// which script held a frame, by it; else by its long tasks; else, as in
// Firefox and Safari, by a timer which comes late, while the page is seen
const SAYS = typeof PerformanceObserver === "function" ? PerformanceObserver.supportedEntryTypes ?? [] : [];
if (SAYS.includes("long-animation-frame")) {
  new PerformanceObserver((list) => {
    for (const frame of list.getEntries()) {
      longTask(frame.startTime, frame.duration, MEASURED_BY[1], scriptOf(frame));
    }
  }).observe({ type: "long-animation-frame" });
} else if (SAYS.includes("longtask")) {
  new PerformanceObserver((list) => {
    for (const task of list.getEntries()) {
      longTask(task.startTime, task.duration, MEASURED_BY[0]);
    }
  }).observe({ type: "longtask" });
} else {
  // A tick every tenth of a second, which a task holding the page makes
  // late by about as long as it held it
  const TICK_MS = 100;
  let timer = null;
  let due = 0;
  const tick = () => {
    const now = performance.now();
    const late = now - due;
    if (late >= 50) {
      longTask(due, late, MEASURED_BY[2]);
    }
    due = now + TICK_MS;
    timer = setTimeout(tick, TICK_MS);
  };
  const watch = () => {
    clearTimeout(timer);
    timer = null;
    if (document.visibilityState === "visible") {
      due = performance.now() + TICK_MS;
      timer = setTimeout(tick, TICK_MS);
    }
  };
  document.addEventListener("visibilitychange", watch);
  watch();
}
