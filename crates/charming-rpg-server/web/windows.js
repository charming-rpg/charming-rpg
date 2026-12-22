// Windows: some of the GM's panels in a window of their own, and drawing the GM's table.
import { endTurn, refresh } from "./actions.js";
import { api, session } from "./app.js";
import { addEntity, choose } from "./entities.js";
import { autoGmNote, formContext, runTurn } from "./fights.js";
import { MapPanel } from "./map.js";
import { banner, messageAway, myTurn, notices, numbersButton, panelsFor, playRoot, render, saying, streamMark, titleBar } from "./play.js";
import { safetyNotices } from "./safety.js";
import { Sheet } from "./sheet.js";
import { steadyActs } from "./statuses.js";
import { PANELS, layoutOf, shownName, slotPlace, tabOrder } from "./table.js";
import { info, problem, request } from "./world.js";
import { Fragment, h, hbutton, hnamed, render as paint } from "./vdom.js";

/** A window's address, for some of the GM's panels of a world:
 * `#world/crypt/window/map`, or `#world/crypt/window/turns,log`. */
export function windowAddress() {
  const found = location.hash.match(/^#world\/([^/]+)\/window\/([a-z,;]+)(?:\/map\/(\d+))?(?:\/as\/(\d+))?$/);
  if (!found) {
    return null;
  }
  return {
    world: decodeURIComponent(found[1]),
    columns: found[2].split(";").map((c) => c.split(",")),
    map: found[3] === undefined ? null : Number(found[3]),
    as: found[4] === undefined ? null : Number(found[4]),
  };
}

/** A window's address, for what it shows: `#world/crypt/window/map/map/3`,
 * or `#world/crypt/window/turns,log;chosen`, a column of two beside one, or
 * a table display, `#world/crypt/window/map/map/3/as/7`. */
function addressOf(view) {
  const columns = view.columns.map((c) => c.join(",")).join(";");
  const map = view.map == null || view.map === undefined ? "" : `/map/${view.map}`;
  const as = view.as == null || view.as === undefined ? "" : `/as/${view.as}`;
  return `#world/${encodeURIComponent(session.world)}/window/${columns}${map}${as}`;
}

/** What a window of its own shows, as the model is told. */
export function viewOf(world) {
  const view = { columns: world.columns, map: world.panels.includes("map") ? world.mapId ?? null : null };
  if (world.display != null && world.display !== undefined) {
    view.as = world.display;
  }
  return view;
}

/** Opens a table display: the map, for a screen the players see, as one of
 * them sees it, with no GM tools (see Windows in docs/page/gm-screen.md). */
export function openDisplay() {
  const seated = session.table.entities.find((r) => r.seat);
  if (!seated) {
    problem("Nobody is seated, so there is nobody for a table display to see as.");
    return render();
  }
  openView({ columns: [["map"]], map: session.mapId ?? null, as: seated.id });
}

/** A table display sees as another seated character. */
function displayAs(id) {
  session.display = id;
  MapPanel.lookAs(id);
  history.replaceState(null, "", addressOf(viewOf(session)));
  session.followed?.shows(viewOf(session));
  refresh();
}

/** Opens a window of some panels, which the GM can put on another monitor.
 * They leave this window, and come back when that one closes. */
function openView(view) {
  const shown = view.columns.flat();
  const size = shown.includes("map") ? "width=1100,height=800"
    : shown.includes("sheet") ? "width=900,height=900"
    : "width=520,height=760";
  const address = addressOf(view);
  const opened = window.open(address, `charming-${session.world}-${address}`, `popup,${size}`);
  if (!opened) {
    problem("The browser did not open a window. It may be blocking pop-ups from this page.");
    render();
  }
  return opened != null;
}

export function openWindow(name) {
  openView({ columns: [[name]], map: name === "map" && session.gm ? session.mapId ?? null : null });
}

/** The layout the GM keeps, for this world: the first window's columns are
 * this one's, and the others wait for "Open my windows". */
export async function keptLayout(world) {
  const kept = await api(`${world.path}/layout`, world.token).catch(() => ({ layout: null }));
  world.kept = kept.layout;
  const first = kept.layout?.windows[0];
  if (first) {
    world.columns = first.columns.map((c) => c.filter((name) => PANELS[name])).filter((c) => c.length > 0);
    world.mapId = first.map ?? null;
  }
}

/** Keeps this window's columns and map, and every window of the world's
 * own, for opening again from any computer. */
export async function keepWindows() {
  const withMap = MapPanel.shown() && session.panels.includes("map");
  // The first window's tabs, in their order, as one column
  const first = { columns: [tabOrder(session, withMap)] };
  if (withMap && session.mapId != null && session.mapId !== undefined) {
    first.map = session.mapId;
  }
  // Only what each says: a map, and whom a table display sees as.
  const others = (await session.followed.windows()).map((v) =>
    Object.fromEntries(Object.entries(v).filter(([, value]) => value != null && value !== undefined)));
  try {
    const kept = await request("/layout", { method: "PUT", body: { windows: [first, ...others] } });
    session.kept = kept.layout;
    info(others.length === 0
      ? "This window's layout is kept."
      : `This window's layout is kept, and ${others.length === 1 ? "the other window" : `the ${others.length} other windows`}.`);
  } catch (e) {
    problem(e.message);
  }
  render();
}

/** The kept windows which are not open now. */
async function windowsToOpen() {
  const open = (await session.followed.windows()).map((v) => addressOf(v));
  return (session.kept?.windows.slice(1) ?? []).filter((v) => !open.includes(addressOf(v)));
}

/** Opens the next of the windows the GM keeps: one a click, as a browser
 * opens one window for each. */
export async function openKept() {
  const waiting = await windowsToOpen();
  if (waiting.length === 0) {
    info("Your windows are all open.");
    return render();
  }
  if (openView(waiting[0])) {
    const left = waiting.length - 1;
    info(left === 0 ? "Your windows are all open." : `${left} more to open: Open my windows again.`);
    render();
  }
}

/** The GM's table, in place of a character's screen, drawn by Preact into
 * a root of its own (see Drawing with Preact in docs/page/module.md). */
export function renderTable() {
  const { message, table } = session;
  const said = h(
    "div",
    { className: message?.error ? "said error" : "said" },
    saying(message),
  );
  let screen;
  if (!table) {
    screen = [titleBar(), banner(), said, messageAway()];
  } else {
    MapPanel.out(null);
    screen = session.window
      ? [windowBar(), notices(...safetyNotices(), remindersCard(), said, messageAway()), tableOf(table)]
      : [titleBar(), notices(banner(), remindersCard(), said, messageAway()), tabsOf(table)];
  }
  paint(h(Fragment, null, ...screen), playRoot());
  if (table && !session.window) {
    keepInSight();
  }
}

/** The chosen one and whose turn it is, in sight on the Map tab, above To
 * hand where it is held over the map's foot (see To hand in PAGE.md). */
function keepInSight() {
  if (!document.querySelector(".gm-tab-body.tab-map")) {
    return;
  }
  const turns = session.summary.turns;
  const up = turns ? turns.slots?.[turns.current] ?? null : null;
  const hand = document.querySelector(".to-hand");
  const foot = hand ? hand.getBoundingClientRect().top : window.innerHeight;
  MapPanel.keepInSight([session.chosen, up].filter((id) => id != null), foot);
}

/** A window of some panels: what they are, of which world, and putting
 * them back in the first window, which closes this one. */
export function windowBar() {
  const { world, live } = session;
  const names = session.display != null
    ? "Table display"
    : session.panels.map((name) => panelsFor(session.gm)[name].label).join(", ");
  return h(
    "header",
    { className: "bar" },
    h("h1", {}, `${names} · ${world}`),
    streamMark(),
    h("span", { className: "where" }, live ? "live" : "offline"),
    h(
      "div",
      { className: "buttons" },
      session.display != null ? seenAsPicker() : null,
      myTurn() ? hbutton("End turn", endTurn) : null,
      numbersButton(),
      hbutton("Put back", () => window.close()),
    ),
  );
}

/** More, in the GM's header, shown where it is too narrow for every button
 * in one row: the buttons used once a session or less, as a card under it,
 * put away as one is pressed, with Escape, or as focus leaves it. */
export function moreMenu(buttons) {
  if (!buttons.some(Boolean)) {
    return null;
  }
  const shut = (box) => {
    box.open = false;
  };
  return h(
    "details",
    {
      className: "bar-more",
      key: "bar-more",
      onclick: (event) => {
        if (event.target.closest(".bar-more-card button")) {
          shut(event.currentTarget);
        }
      },
      onkeydown: (event) => {
        if (event.key === "Escape" && event.currentTarget.open) {
          shut(event.currentTarget);
          event.currentTarget.querySelector("summary").focus();
        }
      },
      onfocusout: (event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) {
          shut(event.currentTarget);
        }
      },
    },
    h("summary", {}, "More"),
    h("div", { className: "bar-more-card buttons" }, ...buttons),
  );
}

/** Whom a table display sees as: one of the seated characters, chosen in
 * the window (see Windows in docs/page/gm-screen.md). */
function seenAsPicker() {
  const seated = (session.table?.entities ?? []).filter((r) => r.seat);
  return h(
    "select",
    {
      "aria-label": "Seen as",
      value: String(session.display),
      onchange: (event) => displayAs(Number(event.currentTarget.value)),
    },
    ...seated.map((r) => h("option", { value: String(r.id), key: r.id }, `Seen as ${shownName(session.table, r)}`)),
  );
}

/** The GM's first window: each panel a tab, the map first and shown to
 * begin with, what is to hand above them all, and each tab able to go to a
 * window of its own (see The GM's screen in tabs in docs/page/gm-screen.md). */
function tabsOf(table) {
  const withMap = MapPanel.shown() && session.panels.includes("map");
  // Each panel drawn once: a tab for each which shows something
  const drawn = new Map();
  for (const name of tabOrder(session, withMap)) {
    const made = PANELS[name].draw(table);
    const parts = Array.isArray(made) ? made : [made];
    if (parts.some(Boolean)) {
      drawn.set(name, parts);
    }
  }
  const names = [...drawn.keys()];
  const first = names.includes("map") ? "map" : names.includes("party") ? "party" : names[0];
  const current = names.includes(session.tab) ? session.tab : first;
  const show = (name) => {
    session.tab = name;
    render();
  };
  const tab = (name) => {
    const on = name === current;
    const label = `Open ${PANELS[name].label} in a window`;
    return h(
      "span",
      { className: on ? "gm-tab-wrap on" : "gm-tab-wrap", key: name },
      h(
        "button",
        {
          type: "button",
          role: "tab",
          className: "gm-tab",
          onclick: () => show(name),
          "aria-selected": String(on),
          tabIndex: on ? 0 : -1,
          "data-tab": name,
        },
        PANELS[name].label,
      ),
      h("button", { type: "button", className: "gm-tab-out", onclick: () => openWindow(name), "aria-label": label, title: label }, "\u2197"),
    );
  };
  const strip = h(
    "div",
    {
      className: "gm-tabs",
      role: "tablist",
      "aria-label": "The GM's panels",
      // Arrow keys move between tabs, as tabs do.
      onkeydown: (event) => {
        const box = event.currentTarget;
        const all = [...box.querySelectorAll("[role=tab]")];
        const at = all.indexOf(document.activeElement);
        if (at < 0 || !["ArrowLeft", "ArrowRight"].includes(event.key)) {
          return;
        }
        const next = all[(at + (event.key === "ArrowRight" ? 1 : all.length - 1)) % all.length].dataset.tab;
        show(next);
        box.querySelector(`[data-tab="${next}"]`)?.focus();
      },
    },
    ...names.map(tab),
  );
  // Kept by the tab, so what one panel holds is never taken for another's
  const body = h(
    "div",
    { className: `gm-tab-body tab-${current}`, role: "tabpanel", "data-panel": current, key: current },
    ...(drawn.get(current) ?? []),
  );
  // To hand is after the tab shown, held at the foot of the screen, so its
  // coming and going, and growing, never moves what is above it
  return h("main", { className: "table tabbed" }, strip, body, toHand(table, current));
}

/** The reminders the map's triggers and the GM set, each until it is done,
 * in the card of what waits, in every window of the GM's, so they are held
 * as it is and never missed in the one not looked at (see Reminders in
 * docs/page/maps.md). */
function remindersCard() {
  const panel = MapPanel.remindersPanel();
  return panel ? h("div", { className: session.remindersNew?.size ? "notice-reminders fresh" : "notice-reminders" }, panel) : null;
}

/** What a GM needs whatever tab is shown: the reminders waiting; whose
 * turn it is and who is next,
 * with End turn and Rules take it; the chosen one's line, its bars and
 * quick buttons, opening it in Chosen, and what it can do now; a character
 * who is down; and the Log's last line. The buttons pressed again and again
 * stay where they are, whatever it holds (see To hand in PAGE.md): its foot
 * is one row, End turn first in it, and the chosen one's actions are in a
 * frame of a fixed height above it, which scrolls inside, each kept in its
 * place through the turn. */
function toHand(table, current) {
  const turns = session.summary.turns;
  const name = (i) => turns.order[i] ?? null;
  // Each left out where the tab shown has it already
  // Neither button once the round is over: there is no turn to end, and
  // time is what it waits for
  const over = turns && turns.current >= turns.order.length;
  // Said whole in its title, for the names a narrow screen cuts
  const upWords = !turns
    ? ""
    : over
    ? "The round is over."
    : `Up: ${name(turns.current)}${slotPlace(turns, turns.current)}${name(turns.next) ? ` · next: ${name(turns.next)}` : ""}`;
  const turn = turns && current !== "turns"
    ? h(
      "div",
      { className: "to-hand-turn" },
      over ? null : hbutton("End turn", () => runTurn("end"), "small"),
      over ? null : hbutton("Rules take it", () => runTurn("rules"), "small"),
      h(
        "span",
        // Where focus goes once the turn has passed, so a second press does
        // not end the next one's turn too (see `runTurn`)
        { className: "to-hand-up", tabIndex: -1, title: upWords },
        upWords,
      ),
    )
    : null;
  const auto = turns && current !== "turns" ? autoGmNote() : null;
  const row = table.entities.find((e) => e.id === session.chosen);
  const form = row ? table.lineForms?.get(row.id) : null;
  const chosen = row && current !== "chosen"
    ? h(
      "div",
      { className: "to-hand-chosen" },
      h("button", {
        type: "button",
        className: "small",
        "data-find": row.id,
        onclick: () => {
          session.tab = "chosen";
          render();
        },
      }, shownName(table, row)),
      // Down is said where the GM acts, as in Turns, not only there
      row && (turns?.down ?? []).concat(MapPanel.downIds()).includes(row.id)
        ? h("span", { className: "slot-mark down", title: "Down: out of the fight" }, "Down")
        : null,
      form && form.drawn ? Sheet.form(form, formContext()) : null,
    )
    : null;
  // What the chosen one can do now, to act for it with the map in view, in a
  // fight each kept in its place while it is chosen in this turn
  session.toHandActs ??= { who: null, list: [] };
  const can = row && current !== "chosen" && table.detail
    ? steadyActs(table.detail, turns ? `${row.id}|${turns.current}` : null, session.toHandActs)
    : [];
  const acting = can.length
    // Keyed by who it is for, so one chosen after another starts at its
    // first row, not at the row the last was scrolled to
    ? h("div", { key: `acts-${row.id}`, className: "buttons to-hand-acts", role: "group", tabIndex: -1, "aria-label": `Act for ${shownName(table, row)}` }, ...can)
    : null;
  // A character of the party who is down, said whoever's turn it is, as
  // their token may be anywhere on the map, or on none in sight
  const down = downLine(table, turns);
  // The Log's last line, unless the message above it says it already: an
  // event is said once, the message while it stays, then this
  const lastLine = table.lines.at(-1);
  const last = current !== "log" && lastLine && !session.message?.text?.includes(lastLine) ? lastLine : null;
  const said = last ? h("p", { className: "to-hand-last", title: "The Log's last line" }, last) : null;
  // The tray, under the map, is under To hand while To hand is shown, so
  // one press brings it into sight, above To hand; and its Add... is under
  // To hand too, so To hand has its own, at the right whatever the tray holds
  // (Tray (n) is left of it), which opens the same dialog
  const loose = current === "map" ? MapPanel.trayCount() : 0;
  const tray = loose
    ? h("button", {
      type: "button",
      className: "small to-hand-tray",
      title: "The tray under the map, of what is Off Map or not placed: brings it into sight, to drag onto the map",
      onclick: () => MapPanel.showTray(),
    }, `Tray (${loose})`)
    : null;
  const add = current === "map" && MapPanel.shown() && session.gm
    ? h("button", {
      type: "button",
      className: "small to-hand-tray",
      title: "Add a creature, an item or a place to the world, to place on the map",
      onclick: () => addEntity(),
    }, "Add...")
    : null;
  const tools = tray || add ? h("div", { className: "to-hand-tools" }, tray, add) : null;
  if (!turn && !chosen && !said && !down) {
    return null;
  }
  return h(
    "section",
    { className: current === "map" || chosen || acting ? "to-hand" : "to-hand to-hand-short", "aria-label": "To hand" },
    auto,
    acting,
    h("div", { className: "to-hand-foot" }, turn, chosen, said, down, tools),
  );
}

/** The party's characters who are down, by their token, each a button which
 * chooses them, e.g. "Down: Ilse". */
function downLine(table, turns) {
  const ids = new Set([...(turns?.down ?? []), ...MapPanel.downIds()]);
  const party = table.entities.filter((e) => e.seat && ids.has(e.id));
  if (party.length === 0) {
    return null;
  }
  return h(
    "p",
    { className: "to-hand-down", role: "status" },
    h("strong", {}, "Down: "),
    ...party.map((e) =>
      h("button", {
        key: e.id,
        type: "button",
        className: "small",
        onclick: () => choose(e),
        title: `Choose ${shownName(table, e)}`,
      }, shownName(table, e))
    ),
  );
}

/** The window's panels, in its columns, with the map in the middle when it
 * is one of them and there is one. */
function tableOf(table) {
  const withMap = MapPanel.shown() && session.panels.includes("map");
  const columns = layoutOf(session, withMap);
  const main = (withMap ? `table with-map${MapPanel.folded() ? "" : " unfolded"}` : "table")
    + (session.display != null ? " display" : "");
  return h(
    "main",
    { className: `${main} columns-${columns.length}` },
    ...columns.map((names, i) => {
      // Beside the map, the last column folds away on a phone.
      const side = withMap && i === columns.length - 1 && i > 0;
      return h(
        "div",
        { className: side ? `table-column map-side${MapPanel.folded() ? " folded" : ""}` : "table-column", key: i },
        ...names.map((name) => {
          const drawn = PANELS[name].draw(table);
          const parts = Array.isArray(drawn) ? drawn : [drawn];
          // In the first window, each can be opened in a window of its own.
          const out = session.window || !parts.some(Boolean)
            ? null
            : hnamed(hbutton("Open in a window", () => openWindow(name), "small panel-out"), `Open ${PANELS[name].label} in a window`);
          return h("div", { className: "table-panel", "data-panel": name, key: name }, out, ...parts);
        }),
      );
    }),
  );
}
