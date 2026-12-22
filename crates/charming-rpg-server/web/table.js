// The GM's screen (see The GM's screen in docs/page/gm-screen.md): its panels, reading the table, and
// hiding the numbers which tell things of one name apart.
import { refresh } from "./actions.js";
import { NUMBERS, joinEntities, session } from "./app.js";
import { DicePanel } from "./dice.js";
import { everythingList, readEntity, sceneOf } from "./entities.js";
import { MapPanel } from "./map.js";
import { Media } from "./media.js";
import { logPanel, partyPanel, timePanel, turnsPanel } from "./panels.js";
import { render } from "./play.js";
import { entityDetail } from "./statuses.js";
import { Dom, h } from "./vdom.js";
import { account } from "./signin.js";
import { request, requestAll } from "./world.js";

/** The GM's panels (see Windows in docs/page/gm-screen.md): each drawn alone, from what
 * its window has read of the world, and saying what that is, so a window
 * reads only what its own panels show. */
export const PANELS = {
  world: { label: "The world", needs: ["lineForms", "commands"], draw: (t) => everythingList(t) },
  chosen: { label: "Chosen", needs: ["detail", "help", "fightCommands"], draw: (t) => entityDetail(t) },
  map: { label: "Map", needs: ["map"], draw: () => (MapPanel.shown() ? h(Dom, { node: MapPanel.element() }) : null) },
  turns: { label: "Turns", needs: ["help", "turnForms", "partyCommands", "fightCommands"], draw: (t) => turnsPanel(t) },
  party: { label: "Party", needs: ["lineForms", "cards", "partyCommands", "fightCommands"], draw: (t) => partyPanel(t) },
  time: { label: "Time", needs: ["map", "partyCommands"], draw: (t) => timePanel(t) },
  log: { label: "Log", needs: ["log", "help"], draw: (t) => logPanel(t) },
  // The pool builder, which reads the game's dice itself (see The dice
  // pool builder in MVP44.md).
  dice: { label: "Dice", needs: [], draw: () => h(Dom, { node: DicePanel.element() }) },
  // The world's pictures and sounds, read with the world (see Assets in a world in docs/server/api-server.md).
  media: { label: "Pictures and sounds", needs: [], draw: () => Media.worldPanel() },
};

/** The panels a window shows, in its columns: by default, the GM's screen
 * as it has always been, with the map in the middle when there is one. */
export function layoutOf(world, withMap) {
  const columns = world.columns ?? (withMap
    ? [["world"], ["map"], ["turns", "party", "time", "chosen", "log"]]
    : [["world"], ["chosen"], ["turns", "party", "time", "log"]]);
  const shown = new Set(world.panels);
  // A map which is not there, or a panel back from a window of its own,
  // which kept columns leave out, goes in the last column.
  const laid = columns
    .map((c) => c.filter((name) => shown.has(name) && (name !== "map" || withMap)))
    .filter((c) => c.length > 0);
  const placed = new Set(laid.flat());
  const left = world.panels.filter((name) => !placed.has(name) && (name !== "map" || withMap));
  if (left.length && laid.length) {
    laid[laid.length - 1] = [...laid[laid.length - 1], ...left];
  } else if (left.length) {
    laid.push(left);
  }
  return laid;
}

/** The tabs of the GM's first window, in order (see The GM's screen in
 * tabs in docs/page/gm-screen.md): as a kept layout lists them, then the rest in the
 * order a GM needs them, the map first; leaving out a map which is not
 * there, and what is out in windows of its own. */
const TAB_ORDER = ["map", "turns", "party", "chosen", "world", "log", "time", "dice", "media"];

export function tabOrder(world, withMap) {
  const shown = new Set(world.panels);
  const fits = (name) => shown.has(name) && (name !== "map" || withMap);
  const kept = (world.columns ?? []).flat().filter(fits);
  return [...new Set([...kept, ...TAB_ORDER.filter(fits)])];
}

/** The map this window shows, by id, the GM's current map, or `null` where
 * it shows none (see The GM's screen in tabs in docs/page/gm-screen.md). */
export function currentMap() {
  return MapPanel.shown() && session.mapId != null && session.mapId !== undefined ? session.mapId : null;
}

/** Where slot `i` of the turns stands, if not where this window looks, as a
 * suffix: ", in Sesk's Hollow" for the GM, who is told which map, and ", on
 * another map" for a player, who is told no more (see Visibility in
 * docs/engine/visibility.md). Empty on the map shown, and where the slot is on none. */
export function slotPlace(turns, i) {
  const place = turns?.places?.find((p) => p.slot === i);
  if (!place) {
    return "";
  }
  if (!session.gm) {
    return ", on another map";
  }
  const shown = currentMap();
  return shown == null || place.map === shown ? "" : `, in ${place.name ?? "another map"}`;
}

/** Whether `id` is the current map, or in or on it, by what holds it. */
export function onCurrentMap(table, id) {
  return onMap(table, id, currentMap());
}

/** Whether `id` is the map `map`, or in or on it, by what holds it. */
export function onMap(table, id, map) {
  if (map == null || map === undefined || id == null || id === undefined) {
    return false;
  }
  const rows = new Map(table.entities.map((r) => [r.id, r]));
  for (let at = id, depth = 0; at != null && at !== undefined && depth < 16; depth++) {
    if (at === map) {
      return true;
    }
    at = rows.get(at)?.parent;
  }
  return false;
}

/** The map with positions `id` is on, by what holds it, or `null`. */
export function mapHolding(table, id) {
  const maps = new Set((session.maps ?? []).map((m) => m.id));
  const rows = new Map(table.entities.map((r) => [r.id, r]));
  for (let at = rows.get(id)?.parent, depth = 0; at != null && at !== undefined && depth < 16; depth++) {
    if (maps.has(at)) {
      return at;
    }
    at = rows.get(at)?.parent;
  }
  return null;
}

/** Shows `row` on the map: its map in the Map tab, centred on it, pinged
 * (see The GM's screen in tabs in docs/page/gm-screen.md). */
export async function showOnMap(table, row) {
  const map = mapHolding(table, row.id);
  if (map == null) {
    return;
  }
  session.tab = "map";
  if (map !== session.mapId) {
    session.mapId = map;
    await refresh();
  } else {
    render();
  }
  requestAnimationFrame(() => MapPanel.locate(row.id));
}

/** Whether a window's panels need something read. */
export function needed(world, what) {
  return world.panels.some((name) => PANELS[name].needs.includes(what));
}

/** The characters offered for seats which wait for the GM, each with the
 * seat's name, for the GM who keeps the world, as People shows them; none
 * for anyone else, or where there is no signing in. */
async function offersWaiting(world) {
  if (!world.gm || !world.keeper || world.token || !account) {
    return [];
  }
  try {
    const [offers, seats] = await Promise.all([request("/offers"), request("/seats")]);
    return offers.map((o) => ({ id: o.id, name: o.name, seat: seatName(seats, o.seat) }));
  } catch {
    return [];
  }
}

/** The name of the seat whose key is `key`, from the world's seats. */
export function seatName(seats, key) {
  return seats.find((s) => s.character === key)?.name ?? "a seat";
}

/** What the window's panels of the GM's screen show. */
export async function readTable(world) {
  const needs = (what) => needed(world, what);
  const everything = await requestAll("/entities", joinEntities);
  const [log, offered, forParty, forFight, help, turnForms, prepared, offers, seats] = await Promise.all([
    needs("log") ? request("/log") : { lines: [] },
    needs("commands") ? request("/commands") : { commands: [] },
    // The commands which run on every seated character, for the whole party
    // at once (see The GM at the table in docs/page/gm-screen.md)
    needs("partyCommands") ? request("/commands?party=true").catch(() => ({ commands: [] })) : { commands: [] },
    // What the game offers on a creature in a fight, and of whom (see
    // `fight` in Commands in docs/dsl/commands.md)
    needs("fightCommands") ? request("/commands?fight=true").catch(() => ({ commands: [], fits: {} })) : { commands: [], fits: {} },
    needs("help") && everything.turns ? request("/turn") : { given: [], refused: [], by_rules: [] },
    // Each slot drawn by its entity's line (see The GM's table on the page in docs/page/gm-screen.md); the names alone
    // if the forms cannot be had.
    needs("turnForms") && everything.turns ? request("/forms/turns").catch(() => ({ forms: [] })) : { forms: [] },
    // The scenario's prepared encounters (see The `encounter` block in MVP44.md)
    needs("turnForms") && everything.turns ? request("/encounters").catch(() => ({ encounters: [] })) : { encounters: [] },
    // Characters offered for seats, waiting for the GM (see Offers in People in docs/page/playing.md)
    offersWaiting(world),
    // Who plays each seat, for the party's cards, in People's words
    needs("cards") ? request("/seats").catch(() => []) : [],
  ]);
  const numbered = numberDuplicates(everything.entities);
  const scene = sceneOf(everything.entities);
  // Each thing in a place by its line, and each seated character by its
  // card, for the world list and the party (see The GM's table on the page in docs/page/gm-screen.md).
  // What the party holds together, as its treasure, by its card too, and
  // the commands each takes (see The whole party in PAGE.md)
  const stores = everything.entities.filter((r) => r.party_store).slice(0, 8);
  const [lines, cards, storeCommands] = await Promise.all([
    needs("lineForms") ? formsOf("list", scene.placed.map((r) => r.id)) : new Map(),
    needs("cards") ? formsOf("party", everything.entities.filter((r) => r.seat || r.party_store).map((r) => r.id)) : new Map(),
    needs("partyCommands") ? commandsOfStores(stores) : new Map(),
  ]);
  // Kept by `refresh`, once no later read has overtaken this one.
  const chosen = everything.entities.find((e) => e.id === world.chosen);
  return {
    ...everything,
    lines: log.lines,
    commands: offered.commands,
    partyCommands: forParty.commands,
    partyFits: forParty.fits ?? {},
    fightCommands: forFight.commands,
    fightFits: forFight.fits ?? {},
    asks: offered.asks ?? [],
    help,
    turnForms: turnForms.forms,
    prepared: prepared.encounters,
    offers,
    seats,
    numbered,
    scene,
    lineForms: lines,
    cards,
    storeCommands,
    chosen,
    detail: chosen && needs("detail") ? await readEntity(chosen) : null,
  };
}

/** The commands the game marks `party` which run on each store, by its id:
 * where a GM gives to the party's treasure as to a character. */
async function commandsOfStores(stores) {
  const out = new Map();
  await Promise.all(stores.map(async (store) => {
    const got = await request(`/commands?for=${store.id}`).catch(() => ({ commands: [] }));
    out.set(store.id, got.commands.filter((c) => c.party));
  }));
  return out;
}

/** Forms of entities in a place, by id, asked for at most 200 at a time;
 * none if they cannot be had, so the names alone show. */
async function formsOf(place, ids) {
  const out = new Map();
  for (let i = 0; i < ids.length; i += 200) {
    const some = ids.slice(i, i + 200);
    const got = await request(`/forms/${place}?entities=${some.join(",")}`).catch(() => ({ forms: [] }));
    for (const f of got.forms) {
      out.set(f.subject, f);
    }
  }
  return out;
}

/** Names on the page for entities of one name in one place: "Goblin
 * warrior 1" and "Goblin warrior 2", from the `number` the server gives each
 * row beside its name, which the world keeps unnumbered (see The GM's table
 * on the page in docs/page/gm-screen.md). */
function numberDuplicates(rows) {
  const out = new Map();
  for (const r of rows) {
    if (r.number) {
      out.set(r.id, `${r.name} ${r.number}`);
    }
  }
  return out;
}

/** An entity's name on the page: numbered, if another in its place has its
 * name, unless numbers are hidden. */
export function shownName(table, row) {
  return (numbersHidden() ? null : table.numbered?.get(row.id)) ?? row.name;
}

/** Whether this browser hides the numbers which tell things of one name
 *  apart, the engine's and the page's (see Names told apart in docs/engine/worlds.md).
 *  They are shown unless hidden. */
export function numbersHidden() {
  try {
    return localStorage.getItem(NUMBERS) === "hidden";
  } catch {
    return false;
  }
}

/** Whether anything on screen has a number to hide: a name the engine
 *  numbered, or one the page numbered for the GM. */
export function anythingNumbered() {
  return (session?.summary?.numbered?.length ?? 0) > 0 || (session?.table?.numbered?.size ?? 0) > 0;
}

export function toggleNumbers() {
  const hide = !numbersHidden();
  try {
    if (hide) {
      localStorage.setItem(NUMBERS, "hidden");
    } else {
      localStorage.removeItem(NUMBERS);
    }
  } catch {
    // Remembering is a convenience: without it, numbers stay shown.
  }
  // What is drawn has had its numbers taken out (or not) by hand, which
  // Preact does not know, so it draws the screen afresh
  if (session) {
    session.root = null;
  }
  render();
  if (hide) {
    unnumber(document.body);
  }
}

/** Text with each numbered name the viewer can see in its plain form,
 *  "Goblin warrior" for "Goblin warrior 2", longest first, and never a
 *  name followed by another digit. */
function unnumbered(text) {
  const numbered = session?.summary?.numbered ?? [];
  if (!text || !numbered.length) {
    return text;
  }
  let out = text;
  for (const { name, plain } of [...numbered].sort((a, b) => b.name.length - a.name.length)) {
    if (out.includes(name)) {
      out = out.replace(new RegExp(`${name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}(?!\\d)`, "g"), plain);
    }
  }
  return out;
}

/** Takes the numbers out of everything under `root`: its text, and what
 *  is read aloud or shown on hover. */
function unnumber(root) {
  if (!numbersHidden()) {
    return;
  }
  const fix = (node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      const plain = unnumbered(node.data);
      if (plain !== node.data) {
        node.data = plain;
      }
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) {
      return;
    }
    for (const attribute of ["aria-label", "title"]) {
      const said = node.getAttribute(attribute);
      const plain = unnumbered(said);
      if (plain !== said) {
        node.setAttribute(attribute, plain);
      }
    }
  };
  fix(root);
  if (root.nodeType === Node.ELEMENT_NODE) {
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
    while (walker.nextNode()) {
      fix(walker.currentNode);
    }
  }
}

// Whatever the page writes, while numbers are hidden, loses them as it
// appears: the Log, actions, dialogs and the map alike.
new MutationObserver((records) => {
  if (!numbersHidden()) {
    return;
  }
  for (const r of records) {
    if (r.type === "childList") {
      r.addedNodes.forEach(unnumber);
    } else {
      unnumber(r.target);
    }
  }
}).observe(document.body, {
  subtree: true,
  childList: true,
  characterData: true,
  attributes: true,
  attributeFilter: ["aria-label", "title"],
});

/** Notes of those who left the map shown, from the table just read and the
 * map now shown, by what was read before: a seated character who stood on
 * the map shown at the last read and is on another now, where the GM's map
 * did not follow it. One who came back, or whose map is shown, needs none.
 * The GM's own page keeps them; a player is told nothing. */
export function noteLeavers(world, table) {
  if (!world.gm || !table) {
    return;
  }
  const now = new Map();
  for (const row of table.entities) {
    if (row.seat) {
      now.set(row.id, mapHolding(table, row.id));
    }
  }
  const before = world.seatMaps;
  const shownThen = world.shownThen;
  const shown = world.mapId ?? null;
  world.seatMaps = now;
  world.shownThen = shown;
  let notes = world.leavers ?? [];
  if (before && shownThen != null) {
    for (const [id, map] of now) {
      // One the GM brought is where the GM sent it, and needs no note
      if (world.bringing?.get(id) === map) {
        world.bringing.delete(id);
        continue;
      }
      if (before.get(id) === shownThen && map != null && map !== shownThen && map !== shown) {
        const row = table.entities.find((r) => r.id === id);
        notes = [...notes.filter((n) => n.id !== id), { id, name: shownName(table, row), from: shownThen, to: map }];
      }
    }
  }
  world.leavers = notes.filter((n) => now.get(n.id) === n.to && n.to !== shown);
}
