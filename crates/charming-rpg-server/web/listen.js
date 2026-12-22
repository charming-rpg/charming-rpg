// Listening for the world's notices.
import { refresh } from "./actions.js";
import { CHANGE_WORDS, holderId, OFF_THE_TIMELINE, QUIET_CHANGES, readAgainWhenBack, session } from "./app.js";
import { discordChanged } from "./discord.js";
import { safetyChanged } from "./safety.js";
import { MapPanel } from "./map.js";
import { timeWords } from "./mapmoving.js";
import { peopleChanged } from "./people.js";
import { announceStream, firstPanels, render, streamWords } from "./play.js";
import { link } from "./signin.js";
import { viewOf } from "./windows.js";
import { info, problem, request, shutOut } from "./world.js";

/** The kinds of change which tell of time asked for. */
const TIME_WORDS = ["time_request", "time_answer"];

function heard(world, notice) {
  // A ping is no change to the world.
  if (notice.ping) {
    MapPanel.pinged(notice.ping);
    return;
  }
  world.seen = Math.max(world.seen ?? 0, notice.last_entry);
  // The table's safety tools, which are not the world's to show again: read
  // again as they change, and as the stream comes back, as a signal may
  // have come while it was away (see Safety tools in docs/page/playing.md).
  if (notice.changes.includes("safety") || notice.changes.includes("behind")) {
    safetyChanged(world);
    if (notice.changes.every((c) => c === "safety")) {
      return;
    }
  }
  // A link to Discord, which is not the world's to show again.
  if (notice.changes.includes("discord")) {
    discordChanged(world);
    // Linked to Discord or not, Discord's least age bears on the world or
    // not (see Age in MVP62.md)
    if (!notice.changes.includes("safety")) {
      safetyChanged(world);
    }
    if (notice.changes.every((c) => c === "discord")) {
      return;
    }
  }
  if (notice.changes.length > 0 && notice.changes.every((c) => OFF_THE_TIMELINE.includes(c))) {
    if (notice.changes.includes("seat") || notice.changes.includes("presence")) {
      peopleChanged();
    }
    if (world.busy) {
      remember(world, notice);
    } else {
      refresh();
    }
    return;
  }
  // A notice can beat the answer to our own request, which reads the world
  // again when it comes; but one which says the stream fell behind is
  // read again for what it missed off the Timeline, such as drawings.
  // What the page read is not what it told: a read for a quiet notice (a
  // move) may take in an action which came after it, whose own notice would
  // then be dropped unsaid (a skeleton's critical hit on a phone, never in
  // the Meanwhile). So it is dropped only once told, or read by the page's
  // own action, whose result says it (`told`, set where it is said).
  const toldTo = world.told ?? world.shown;
  if (notice.last_entry <= (notice.changes.some((c) => c in CHANGE_WORDS || c === "turn" || c === "edit") ? toldTo : world.shown) && !notice.changes.includes("behind")) {
    return;
  }
  // One which comes while the page is acting is heard again when it is done,
  // as what it read may be of the world before it.
  if (world.busy) {
    remember(world, notice);
    return;
  }
  world.newsFrom = toldTo;
  world.told = Math.max(toldTo, notice.last_entry);
  // "An action" says nothing of which, or by whom: the Log's lines say it
  // once they are read, and if there are none, nothing is said
  // A player is told of time asked for, and of its answer, only when it was
  // their own action which asked (see Playing in docs/page/playing.md); the GM hears all
  const hushed = (c) => !world.gm && TIME_WORDS.includes(c) && !world.askedTime;
  const words = notice.changes.filter((c) => c !== "action" && !hushed(c)).map((c) => CHANGE_WORDS[c]).filter(Boolean);
  // The flag goes once no request waits, as the world is read again (see
  // `refresh`): a request the GM holds still waits, and its approval is
  // the player's to hear too
  const unsaid = notice.changes.includes("action") && words.length === 0;
  MapPanel.moved(notice);
  // A table display, which the players see, says nothing of what happens: the
  // GM's words are not for it.
  if (world.display != null) {
    refresh();
    return;
  }
  if (words.length === 0 && !unsaid) {
    // A turn passing is shown by the turn bar, but a fight beginning or
    // ending is news: it is said when the Log says it
    if (notice.changes.includes("turn") && !world.gm) {
      const news = newsOf(world);
      const told = session.message;
      refresh();
      tellWhat(world, news, told, "", (lines) => lines.some(fightNews));
      return;
    }
    // The GM changing a value of theirs, which the game logs, or a seat's
    // sheet, is no kind of change which has a word, but the Log says it: a
    // player is told what it says, if it says anything (the GM sees what they
    // did)
    if (notice.changes.includes("edit") && !world.gm) {
      const news = newsOf(world);
      const told = session.message;
      refresh();
      tellWhat(world, news, told);
      return;
    }
    // Nothing worth a word, but the map may have changed, or something
    // came which is not known to be harmless, or the notice says nothing
    // of what changed, as when a player is told of what they saw nothing of.
    if (notice.changes.length === 0 || notice.changes.some((c) => QUIET_CHANGES.includes(c) || hushed(c) || !(c in CHANGE_WORDS))) {
      refresh();
    }
    return;
  }
  // What was done, in the Log's own words, comes after the kinds of change.
  // While a message of what happened meanwhile is still shown, what comes
  // adds to it, from where it began: a notice for each of a creature's
  // attacks must not take the one before it away
  const news = newsOf(world);
  // After a player's own result, which it does not replace, however many
  // notices come, until they put it away or act again
  const ownText = !world.gm && session.message && !session.message.error ? session.message.own ?? "" : "";
  const own = ownText ? `${ownText} ` : "";
  if (words.length > 0) {
    say(`${own}Meanwhile: ${words.join(", ")}.`, ownText, news);
  }
  if (notice.changes.includes("layers") && !world.gm) {
    reachedByRules(world);
  }
  const told = session.message;
  // How much time passed, as the world is read again with the new time
  const was = notice.changes.includes("time") ? session.summary?.time?.now : null;
  const read = refresh();
  if (was != null) {
    read.then(() => sayHowMuch(world, told, was));
  }
  tellWhat(world, news, told, own);
}

/** "time passed" with how much, "10 minutes passed", where the message it is
 * in is still shown. */
function sayHowMuch(world, told, was) {
  const now = session?.summary?.time?.now;
  if (session !== world || now == null || now <= was || world.message !== told || !told.text.includes("time passed")) {
    return;
  }
  told.text = told.text.replace("time passed", `${timeWords(now - was)} passed`);
  render();
}

/** The news this notice adds to: that of the message shown, or of a notice
 * whose lines are still being read, or a new one from where the world was
 * read to. */
function newsOf(world) {
  const shown = session.message?.news;
  const reading = world.news && world.news.base === session.message ? world.news : null;
  const news = shown ?? reading ?? { from: world.newsFrom ?? world.shown, notices: 0, base: session.message };
  news.notices += 1;
  if (!shown) {
    world.news = news;
  }
  return news;
}

/** The house rules changed: a player whose library character they reach is
 * told so as it happens, and where to read how, not only when they next open
 * their Sheet (see Characters made before the rules changed in
 * docs/engine/characters.md). A character the scenario wrote, with no
 * library character, is told to the GM alone, in the preview. */
async function reachedByRules(world) {
  const key = session.summary?.seat;
  if (!key) {
    return;
  }
  let back;
  try {
    back = await request(`/seats/${encodeURIComponent(key)}/take-back`);
  } catch {
    return;
  }
  if (session === world && back?.house_rules?.length > 0) {
    say(`Meanwhile: the house rules changed, and they reach ${back.name}. Open Sheet to read how: nothing you chose is taken away.`);
    render();
  }
}

/** Says something of what happened meanwhile, with the player's own result
 * it comes after, which later notices keep before it, and `news`, where what
 * is said since it was first said begins. */
function say(text, own, news) {
  info(text);
  if (own) {
    session.message.own = own;
  }
  if (news) {
    session.message.news = news;
  }
}

/** Keeps what was heard while the page acts, to hear it when it is done. */
function remember(world, notice) {
  const last = world.missed;
  world.missed = {
    ...notice,
    last_entry: Math.max(last?.last_entry ?? 0, notice.last_entry),
    changes: [...new Set([...(last?.changes ?? []), ...notice.changes])],
  };
}

/** Hears again what came while the page was acting, if the world has moved on
 * since what it read. */
export function hearMissed(world) {
  const missed = world.missed;
  world.missed = null;
  if (missed && session === world) {
    // What the player's action just said is theirs, and stays (see `heard`)
    heard(world, missed);
  }
}

/** Whether a line of the Log says a fight began or ended, in the engine's
 * words (see Encounters in docs/engine/turns.md). */
function fightNews(line) {
  return line.includes("The encounter ends.") || /^.+ begins\.$/.test(line);
}

/** How many lines of what happened meanwhile are said, before "and N more". */
const MEANWHILE_LINES = 3;

/** Of several notices' lines, how many of the newest are chosen from. */
const NEWEST_RUNS = 6;

/** The Log's lines, those the same as the one before gathered into one with
 * how many times it came: "Nettle Whitlow moves." three times is one line of
 * three, not the card grown by each step (the Log itself keeps every one). */
export function sameInARun(lines) {
  const runs = [];
  for (const line of lines) {
    const last = runs.at(-1);
    if (last && last.line === line) {
      last.times += 1;
    } else {
      runs.push({ line, times: 1 });
    }
  }
  return runs;
}

/** Whether a line only shows how something was worked out: a roll's dice, a
 * value's change, a roll asked for. What it decided is said in the lines
 * which are not (see Playing in docs/page/playing.md). */
export function isMechanical(line) {
  return /\brolls? \d*d\d+/.test(line) || /\bwent from .+ to /.test(line) || /^The GM set .+ from .+ to /.test(line) || /\bis asked for\b/.test(line);
}

/** The lines of a notice in the order what they decided comes before how it
 * was worked out, each kept in the order it came: what a player's own action
 * did is read first, and "Insensible" is not cut for the dice before it. */
export function decidedFirst(lines) {
  return [...lines.filter((l) => !isMechanical(l)), ...lines.filter(isMechanical)];
}

/** Up to `n` of the runs, those of the lowest tier first (a tier is a number,
 * the runs which decided something before those which only show dice), the
 * oldest of a tier first, or the newest, and kept in the order they came. */
export function pickRuns(runs, n, newest, tier = (r) => (isMechanical(r.line) ? 1 : 0)) {
  const order = runs.map((r, i) => i).sort((a, b) => tier(runs[a]) - tier(runs[b]) || (newest ? b - a : a - b));
  return order.slice(0, Math.max(n, 0)).sort((a, b) => a - b).map((i) => runs[i]);
}

/** A line of a run as a sentence: "Nettle Whitlow moves (3 times)." */
export function sentenceOf({ line, times }) {
  const end = /[.!?]$/.test(line) ? line.slice(-1) : ".";
  const body = line.replace(/[.!?]$/, "");
  return times > 1 ? `${body} (${times} times)${end}` : `${body}${end}`;
}

/** The viewer's character's name, for what concerns them to come first. */
async function myName(world) {
  if (world.gm) {
    return null;
  }
  if (!world.myName) {
    try {
      // Their seat is in the summary: with none, no seat is read. A name not
      // found yet is asked for again, as the seat may be taken after the first
      // notice, such as the GM's edit as they join
      const key = session.summary?.seat;
      const seats = key ? await request("/seats") : [];
      const seat = seats.find((s) => s.character === key);
      world.myName = seat?.playing ?? seat?.name ?? null;
      world.party = seats.filter((s) => s.character !== key).map((s) => s.playing ?? s.name).filter(Boolean);
    } catch {
      // Without it, the lines come in the order they happened.
    }
  }
  return world.myName ?? null;
}

/** Says what happened since the entry `news.from`, as the viewer's Log tells
 * it (and the server shows them no more), in place of the kinds of change
 * `told` named: their own character's lines first, a few, and how many are
 * left (see Playing in docs/page/playing.md). */
async function tellWhat(world, news, told, own = "", worth = () => true) {
  let lines;
  let name;
  try {
    lines = (await request(`/log?after=${news.from}`)).lines;
    name = await myName(world);
  } catch {
    return;
  } finally {
    // Read, so what comes next is not added to it unless it is shown
    if (world.news === news) {
      world.news = null;
    }
  }
  // Said something else meanwhile, or left the world. A later notice's
  // message of the same news is not something else: it reads from the same
  // place, and says what this one would, and more.
  if (session !== world || (world.message !== told && world.message?.news !== news) || lines.length === 0 || !worth(lines)) {
    return;
  }
  // An engine error is the GM's to read as an error, in words, not as
  // news: its file's path stays in the Log.
  const wrong = lines.filter((l) => l.startsWith("Error: "));
  if (wrong.length > 0) {
    const [first] = wrong;
    const said = first.slice("Error: ".length);
    const words = said.replace(/\s*\(at [^)]*\)/g, "");
    const more = wrong.length > 1 ? ` ${wrong.length - 1} more are in the Log.` : "";
    problem(`${words}${more}${words === said ? "" : " The Log has the file and line."}`);
    render();
    return;
  }
  // A line the same as the one before is said once, with how many times
  const all = sameInARun(lines);
  // Of what several notices brought, the newest lines are what they came to:
  // an old line of the player's own (their initiative) must not stay first,
  // and the box, cut at two lines on a phone, say it still after minutes
  const runs = news.notices > 1 ? all.slice(-NEWEST_RUNS) : all;
  // A fight beginning or ending is said first, whoever it names
  const fight = runs.filter((r) => fightNews(r.line));
  const mine = (r) => Boolean(name) && r.line.includes(name) && !fightNews(r.line);
  const theirs = runs.filter(mine);
  const rest = runs.filter((r) => !mine(r) && !fightNews(r.line));
  // Of the others' lines, a friend's, before the rest: that Bramble is down is
  // not left to "more in the Log" (see Playing in docs/page/playing.md)
  const friends = world.party ?? [];
  const tierOf = (r) => (isMechanical(r.line) ? 2 : 0) + (friends.some((f) => r.line.includes(f)) ? 0 : 1);
  // Of what several notices brought, the newest: what they came to. Their
  // own lines are the newest of theirs too, and leave a line for the newest
  // of the others, so a message kept long is not filled with what it said
  // before
  const several = news.notices > 1;
  const keep = several && rest.length > 0 ? MEANWHILE_LINES - 1 : MEANWHILE_LINES;
  const fightSaid = fight.slice(-1);
  const ownSaid = pickRuns(theirs, Math.min(several ? keep : MEANWHILE_LINES, MEANWHILE_LINES - fightSaid.length), several);
  const room = Math.max(MEANWHILE_LINES - fightSaid.length - ownSaid.length, 0);
  const others = pickRuns(rest, room, several, tierOf);
  const said = [...fightSaid, ...ownSaid, ...others].slice(0, MEANWHILE_LINES);
  const more = lines.length - said.reduce((n, r) => n + r.times, 0);
  // Each line ends its sentence, so the count of the rest is a sentence too
  const sentences = said.map(sentenceOf);
  say(`${own}Meanwhile: ${sentences.join(" ")}${more > 0 ? ` ${more} more in the Log.` : ""}`, own.trim(), news);
  render();
}

/** Follows the world's notices, by the model, until the world is left, from
 * where it got to. */
export function listen(world) {
  world.seen = world.shown;
  world.told = world.shown;
  const followed = link.follow(world.path, world.token || undefined, world.seen, {
    notice: (notice) => heard(world, notice),
    live: (live, retryIn) => {
      // When it next tries, said in the mark's tooltip
      world.retryAt = live || retryIn == null ? null : Date.now() + retryIn;
      if (world.live !== live) {
        // Back from offline: what was missed which is not on the Timeline,
        // such as drawings and reminders, is read again with the rest
        const back = world.live === false && live;
        const dropped = world.live === true && !live;
        world.live = live;
        render();
        // Read out once, as other messages are, from the one region
        if (dropped) {
          announceStream(streamWords(world));
        } else if (back && world.wasLive) {
          announceStream(streamWords(world));
        }
        if (live) {
          world.wasLive = true;
        }
        if (back && session === world) {
          refresh();
          // An offer or a seat may have changed before the stream was
          // listening, and they are not in what is read again
          peopleChanged();
          // A signal may have come while it was away
          safetyChanged(world);
        }
      }
    },
    shut: (message) => {
      if (session === world) {
        shutOut(new Error(message));
      }
    },
    // Chosen or ticked in another window of the world (see Windows in
    // docs/page/gm-screen.md).
    table: (state) => {
      if (session !== world) {
        return;
      }
      const chose = world.chosen !== state.chosen;
      world.chosen = state.chosen;
      world.selected = new Set(state.selected);
      if (chose) {
        refresh();
      } else {
        render();
      }
    },
    // Panels opened in windows of their own leave the first, and come back
    // when their window closes.
    out: (out) => {
      if (session !== world || world.window) {
        return;
      }
      const panels = firstPanels(world.gm, out);
      if (panels.join() !== world.panels.join()) {
        world.panels = panels;
        refresh();
      }
    },
  }, world.window ? viewOf(world) : null, world.token && !world.gm ? { character: world.seatKey ?? null, holder: holderId() } : null);
  world.shareTable = followed.share;
  readAgainWhenBack("world", null, () => {
    if (session === world) {
      refresh();
      safetyChanged(world);
    }
  });
  world.followed = followed;
  world.streams.signal.addEventListener("abort", followed.stop);
}

/** What this window chose and ticked, for the world's other windows. */
export function tableChanged() {
  session.shareTable?.({ chosen: session.chosen ?? null, selected: [...(session.selected ?? [])] });
}
