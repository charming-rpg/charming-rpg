// Drawing play: the panels of the view, the banner and title bar, the actions, and keeping
// the player's place as the page is drawn again.
import { foldOf } from "./authorplace.js";
import { groupedActions } from "./actionlist.js";
import { askForButtons, askRequestWaits } from "./askrequests.js";
import { act, answer, cancelPrompt, delayButton, endScenarioButton, endSession, sessionButton, endTurn, focusActions, handOnButton, houseRules, modifierRows, nextChapter, readyButton, restart, runChapterEvent, showTurnCard, take, time } from "./actions.js";
import { ADVANCE_DIGITS, app, button, canSignIn, el, named, openGuide, session, worldName } from "./app.js";
import { answerAsk, diceChoice, facesForm, withdrawAsk } from "./asks.js";
import { gainLevel, lookAround, panelSheetContext, sheet, show, timeline, wholeLog } from "./dialogs.js";
import { discordLinks, discordSettings } from "./discord.js";
import { safetyButtons, safetyNotices } from "./safety.js";
import { nameOf } from "./entities.js";
import { abilityLines, whyBoxView, whyButton } from "./explain.js";
import { formContext, turnDo } from "./fights.js";
import { leaveTo } from "./library.js";
import { listLines, statusLine } from "./lists.js";
import { MapPanel } from "./map.js";
import { failed } from "./measure.js";
import { Prose } from "./prose.js";
import { slotPlace } from "./table.js";
import { Dom, Fragment, h, hbutton, hnamed, keyed, opened, render as paint } from "./vdom.js";
import { Media } from "./media.js";
import { people } from "./people.js";
import { Sheet } from "./sheet.js";
import { account } from "./signin.js";
import { keepRoomForBand, narrow, onNarrowChange, phoneBar, sheetOpen, turnDock } from "./phone.js";
import { PANELS, anythingNumbered, numbersHidden, toggleNumbers } from "./table.js";
import { moreMenu, openWindow, renderTable, windowBar } from "./windows.js";
import { leave, problem, request } from "./world.js";

/** A player's panels (see A player's windows in docs/page/playing.md), each of which
 * can be opened in a window of its own. The sheet is shown only there. */
const PLAY_PANELS = {
  map: { label: "Map" },
  turns: { label: "Turns" },
  actions: { label: "Actions" },
  character: { label: "Character" },
  log: { label: "Log" },
  // What the GM has shown, the sound, and a portrait (see Assets in a world in docs/server/api-server.md).
  shown: { label: "Shown" },
  sheet: { label: "Sheet", alone: true },
};

/** The GM's panels, or a player's. */
export function panelsFor(gm) {
  return gm ? PANELS : PLAY_PANELS;
}

/** The panels a first window shows: all but those `out` in windows of
 * their own, and those shown only there. */
export function firstPanels(gm, out = []) {
  return Object.entries(panelsFor(gm))
    .filter(([name, panel]) => !panel.alone && !out.includes(name))
    .map(([name]) => name);
}

/** A panel as an element, or null for a kind this page does not show. */
function viewPanel(model) {
  const body = (title, ...rest) =>
    h("section", { className: "view-panel" }, h("h3", {}, title), ...rest);
  switch (model.kind) {
    case "attributes":
      return body(
        model.title,
        model.description ? h(Prose, { text: model.description }) : null,
        ...(model.effects ?? []).map((o) => statusLine(o)),
        ...(model.sustaining ?? []).map((u) =>
          h(
            "p",
            { className: "sustaining" },
            `${u.text} `,
            session && !session.gm
              ? hbutton("End", () => take({ action: "end_sustain", inputs: { use: { kind: "entity", value: u.instance } } }))
              : null,
          )
        ),
        ...model.rows.flatMap((row) => {
          const line = h(
            "p",
            { key: row.attribute },
            `${row.label}: `,
            whyButton(row, model.entity, () => request(`/entities/${model.entity}/explain/${encodeURIComponent(row.attribute)}`)),
            row.underlying ? h("span", { className: "underlying" }, ` (underneath ${row.underlying})`) : null,
            row.derived ? h("span", { className: "derived" }, " (derived)") : null,
          );
          return [line, keyed(whyBoxView(model.entity, row.attribute, model), `why:${row.attribute}`)];
        }),
        ...abilityLines(model.abilities ?? []),
      );
    case "summary":
      return body(
        model.title,
        model.text ? h("p", {}, model.text) : null,
        ...listLines(model.lists),
      );
    case "entity_list":
      return body(model.title, ...listLines(model.lists));
    default:
      return null;
  }
}

/** A view's panels, then its errors. The play screen draws actions and log
 * panels itself. */
export function viewPanels(view, shownAbove = false) {
  const drawn = view.panels.filter((c) => !(shownAbove && c.above_map)).map(viewPanel).filter(Boolean);
  if (view.errors.length) {
    drawn.push(
      h(
        "section",
        { className: "view-panel errors" },
        ...view.errors.map((e) => h("p", {}, `Error: ${e}`)),
      ),
    );
  }
  return drawn;
}

/** What the header says of the world: its seat, time, turn and stream. The
 * tick, the program's count, is only in a tooltip, for the GM. */
function whereText() {
  const { summary, gm, live } = session;
  const where = [gm ? "GM" : "Player"];
  // The session, once the GM has started one (see Sessions in docs/engine/seats.md)
  if (summary.session) {
    where.push(summary.session.open ? `session ${summary.session.number}` : "between sessions");
  }
  if (summary.time) {
    // Not "0 rounds" before any has passed
    where.push(summary.time.now === 0 ? "no time passed" : summary.time.text);
  }
  const turns = summary.turns;
  if (turns) {
    where.push(turns.current < turns.order.length ? `turn: ${turns.order[turns.current]}` : "round over");
  }
  where.push(live ? "live" : "offline");
  return where.join(" · ");
}

/** What the stream is doing, in words: for the mark's tooltip and a screen
 * reader, and read out as it changes. While it is dropped, when it next
 * tries (a time of day, for presentation only). */
export function streamWords(world = session) {
  if (world.live) {
    return "Live: the world's changes arrive as they happen.";
  }
  const at = world.retryAt ? ` Trying again at ${new Date(world.retryAt).toLocaleTimeString()}.` : " Trying again.";
  return `Offline: the connection to the world dropped, so what is shown may be old.${at}`;
}

/** The small mark in a bar which shows the stream at a glance: a steady dot
 * while live, a ring (not by colour alone) while it is dropped. */
export function streamMark() {
  const { live } = session;
  return h("span", {
    className: `stream-mark ${live ? "stream-live" : "stream-offline"}`,
    role: "img",
    title: streamWords(),
    "aria-label": streamWords(),
  });
}

/** The header's tooltip, with the world's exact age in the game's words (the
 * engine says them, as `time.exact`), and for the GM the tick, with the same
 * words for a screen reader. */
function whereTitle() {
  const { summary, gm } = session;
  const said = [];
  if (summary.time && summary.time.now !== 0 && summary.time.exact) {
    said.push(`Exactly ${summary.time.exact} have passed`);
  }
  // Nothing to say before anything has happened
  if (gm && summary.tick > 0) said.push(`Tick ${summary.tick}`);
  if (!said.length) return {};
  const text = said.join(". ");
  return { title: text, "aria-label": `${whereText()}. ${text}` };
}

export function titleBar() {
  const { gm } = session;
  const world = worldName();
  const guide = gm ? "gm" : "player";
  const sheetButton = gm ? null : hbutton("Sheet", sheet);
  const lookButton = gm ? null : hbutton("Look", lookAround);
  // On a phone End turn is in the dock at the foot, with the turn's state;
  // on a wide screen it, Delay and Ready are in the turn order, so the header
  // does not grow a row as a turn comes
  const inCard = turnsInCard();
  const turnEnds = myTurn() && !withDock() && !inCard ? hbutton("End turn", endTurn) : null;
  // The GM's buttons used once a session or less, in the row where it is
  // wide enough, or else in More, the style choosing which is shown, so the
  // header is one row (see The GM's header in PAGE.md)
  const rare = () => [
    endScenarioButton(),
    session.keeper ? hbutton("Next chapter", nextChapter) : null,
    session.keeper ? hbutton("House rules", houseRules) : null,
    session.keeper ? hbutton("Discord", discordSettings) : null,
    // Set apart, and drawn as what loses the game, not as an everyday button
    session.keeper ? hbutton("Restart", restart, "restart danger") : null,
  ];
  const wide = (button) => (gm && button ? h("span", { className: "bar-wide" }, button) : button);
  const [ending, chapter, rules, discord, restarting] = rare().map(wide);
  const rest = [
    hbutton("Log", wholeLog),
    gm ? hbutton("Timeline", timeline) : null,
    sessionButton(),
    ending,
    chapter,
    rules,
    turnEnds,
    gm || inCard ? null : handOnButton(),
    inCard ? null : delayButton(),
    inCard ? null : readyButton(),
    session.keeper || (account && !session.token) ? hbutton("People", people) : null,
    discord,
    ...safetyButtons(),
    numbersButton(),
    // A world's token opens no guide but the first, where sign-in has them
    h("a", { href: `help/${canSignIn && !account ? "start" : guide}`, target: "_blank", rel: "noopener", className: "help-link", onclick: openGuide }, "Help"),
    // A test world goes back to the design it was made from
    hbutton(leaveTo ? "Back to the design" : "Leave", leave),
    gm ? moreMenu(rare()) : null,
    restarting,
  ];
  const where = h("span", { className: "where", ...whereTitle() }, whereText());
  if (!gm && narrow()) {
    return phoneBar({
      title: `Charming · ${world}`,
      stream: streamMark(),
      where,
      primary: [sheetButton, lookButton],
      rest: [...discordLinks(), ...rest],
    });
  }
  return h(
    "header",
    { className: gm ? "bar" : "bar bar-player" },
    // A player's is cut short where there is no room for it (see .bar-player)
    h("h1", gm ? {} : { title: `Charming · ${world}` }, `Charming · ${world}`),
    ...discordLinks(),
    streamMark(),
    where,
    h("div", { className: "buttons" }, sheetButton, lookButton, ...rest),
  );
}

/** How long a sheet of actions which opened by itself, as the player's turn
 * came, takes no tap: one aimed at the map under it, as it came, is not
 * taken for an action. */
const SETTLE_MS = 700;

/** How much longer a phone's sheet of actions which came by itself takes no
 * tap, or 0 once it does. */
function settleLeft() {
  return session.sheetCame == null ? 0 : Math.max(0, session.sheetCame + SETTLE_MS - performance.now());
}

/** Draws again once the sheet takes taps, so it stops saying it does not. */
function drawOnceSettled(left) {
  const world = session;
  clearTimeout(world.settleTimer);
  world.settleTimer = setTimeout(() => world === session && render(), Math.ceil(left));
}

/** Stops a tap on a phone's sheet of actions which came under the finger
 * a moment ago, by itself (see A phone in Playing in docs/page/playing.md). */
function settling(event) {
  if (settleLeft() > 0) {
    event.preventDefault();
    event.stopPropagation();
  }
}

/** Whether a player's End turn, Delay and Ready are in the turn order's
 * card, beside whose turn it is and what is left of it, and not in the
 * header: on a wide screen, in the first window, with the turn order in it
 * (see Turns for players in docs/page/playing.md). */
function turnsInCard() {
  return !session.gm && !session.window && !narrow() && session.panels.includes("turns") && Boolean(session.summary.turns);
}

/** The player's turn's buttons, in the turn order: End turn, Hand on,
 * Delay and Ready. Off their turn End turn's room is kept, empty, so the
 * card is as tall either way and nothing under it moves as a turn comes. */
function turnButtons() {
  if (!turnsInCard()) {
    return null;
  }
  const end = myTurn()
    ? hbutton("End turn", endTurn, "main")
    : h("button", { type: "button", className: "turn-room", "aria-hidden": "true", tabIndex: -1, disabled: true }, "End turn");
  return h("div", { className: "buttons turn-buttons" }, end, handOnButton(), delayButton(), readyButton());
}

/** Whether a phone's dock is drawn: the player's map is, in the first
 * window, on a narrow screen (see A phone in Playing in docs/page/playing.md). */
function withDock() {
  return !session.gm && !session.window && narrow() && MapPanel.shown() && session.panels.includes("map");
}

/** The budgets of the turn as one line, "Actions 1 of 1 · Movement left 15
 * of 30", for the dock. */
function turnWords() {
  const turns = session.summary.turns;
  const own = (turns?.left ?? []).filter((l) => mine().includes(l.entity));
  return own
    .flatMap((l) => l.budgets.map((b) => `${b.label} ${b.left}${b.most !== undefined ? ` of ${b.most}` : ""}`))
    .slice(0, 3)
    .join(" · ");
}

/** Who is up, for the dock when it is not the player's turn. */
function upWords() {
  const turns = session.summary.turns;
  if (!turns || turns.current >= turns.order.length) {
    return null;
  }
  return `Up: ${turns.order[turns.current]}${slotPlace(turns, turns.current)}`;
}

/** Shows or hides the numbers which tell things of one name apart,
 *  "Goblin warrior 2", for this browser. Off while nothing is numbered, as
 *  it would change nothing seen. */
export function numbersButton() {
  const any = anythingNumbered();
  return h(
    "button",
    {
      type: "button",
      onclick: toggleNumbers,
      disabled: !any,
      "aria-pressed": String(!numbersHidden()),
      title: !any
        ? "Nothing here is numbered: no two things share a name"
        : numbersHidden()
          ? "Numbers are hidden: show the numbers which tell things of one name apart, as in Goblin warrior 1 and Goblin warrior 2"
          : "Hide the numbers which tell things of one name apart, as in Goblin warrior 1 and Goblin warrior 2",
    },
    "Name numbers",
  );
}

/** What the player's seat plays and commands, whose turns are theirs. */
function mine() {
  const { summary } = session;
  return [summary.player, ...(summary.commands ?? [])].filter((id) => id != null && id !== undefined);
}

/** Whether it is a turn of the player's, of their character or of what it
 * commands (see Turns and Encounters in docs/engine/turns.md). Never the GM's. */
export function myTurn() {
  const { summary, gm } = session;
  if (!summary.turns || gm || summary.watching) {
    return false;
  }
  const ours = mine();
  return summary.turns.who.some((w) => ours.includes(w));
}

/**
 * What is left of a turn, the game's budgets which fill again as a turn
 * starts, e.g. "Actions 0 of 1", for each the summary gives: a player's own,
 * or for the GM whoever's turn it is (see Turns for players in docs/page/playing.md).
 * Each is named when there is more than one. `nameOf(id)` names one.
 */
export function turnLeft(turns, nameOf) {
  const left = turns.left ?? [];
  if (left.length === 0) {
    return null;
  }
  const budget = (b) =>
    h(
      "li",
      { className: Number(b.left) <= 0 ? "spent" : "" },
      `${b.label} `,
      h("strong", {}, b.left),
      b.most !== undefined ? ` of ${b.most}` : "",
    );
  return h(
    "section",
    { className: "turn-left", "aria-label": "Left this turn" },
    h("h4", {}, "Left this turn"),
    ...left.map((l) =>
      h(
        "div",
        {},
        left.length > 1 ? h("p", { className: "hint" }, nameOf(l.entity)) : null,
        h("ul", {}, ...l.budgets.map(budget)),
      ),
    ),
  );
}

/** The turn order, as a player sees it: each slot by who rolled it, the one
 * whose turn it is marked, and their own (see Turns for players in docs/page/playing.md). */
function turnOrder() {
  const turns = session.summary.turns;
  if (!turns || session.gm) {
    return null;
  }
  const ours = mine();
  const slot = (name, i) => {
    const now = i === turns.current;
    const yours = ours.includes(turns.slots?.[i]);
    // Its line, as the player may see it, e.g. a monster's wounds
    const form = (session.turnForms ?? []).find((f) => f.place.slot === i);
    const next = !now && form?.place.next === true;
    return h(
      "li",
      {
        key: `${turns.slots?.[i] ?? ""}:${name}`,
        className: [now ? "now" : "", next ? "on-deck" : "", yours ? "yours" : ""].filter(Boolean).join(" "),
        "aria-current": now ? "step" : null,
      },
      h(
        "div",
        { className: "slot-head" },
        form?.place.initiative ? h("span", { className: "slot-initiative", title: "Initiative" }, form.place.initiative) : null,
        h("span", { className: "slot-name" }, name),
        form?.place.ranked ? h("span", { className: "why" }, ` (${form.place.ranked})`) : null,
        yours ? h("span", { className: "hint" }, " (you)") : null,
        now ? h("span", { className: "slot-mark up" }, "Up") : next ? h("span", { className: "slot-mark deck" }, "On deck") : null,
      ),
      form ? Sheet.form(form, formContext()) : null,
    );
  };
  // Folded to one line, who is up and who is next, so the actions are not
  // pushed below the fold; kept open or shut as the reader left it
  const nextAt = turns.order.findIndex((_, i) => i !== turns.current && (session.turnForms ?? []).find((f) => f.place.slot === i)?.place.next === true);
  const named = (i) => `${turns.order[i]}${ours.includes(turns.slots?.[i]) ? " (you)" : ""}`;
  const told = turns.current >= turns.order.length
    ? "the round is over"
    : [`Up: ${named(turns.current)}${slotPlace(turns, turns.current)}`, nextAt >= 0 ? `on deck: ${named(nextAt)}` : null].filter(Boolean).join(", ");
  // On the player's turn its heading says so, in the place of "Turn order",
  // so the card is as tall on their turn as off it and the actions under it
  // stay where they were
  const theirs = myTurn();
  return h(
    "section",
    { className: `turn-order view-panel${theirs ? " theirs" : ""}`, "aria-label": "Turn order" },
    h(
      "details",
      {
        className: "turn-order-fold",
        key: "turn-order",
        open: session.turnOrderOpen === true,
        ref: opened(session.turnOrderOpen === true),
        ontoggle: (event) => {
          session.turnOrderOpen = event.currentTarget.open;
        },
      },
      h("summary", {}, theirs ? h("strong", { className: "your-turn" }, "Your turn.") : h("strong", {}, "Turn order"), ` · ${told}`),
      h("ol", { className: "order" }, ...turns.order.map(slot)),
      turns.current >= turns.order.length ? h("p", { className: "hint" }, "The round is over.") : null,
    ),
    ownLines(),
    // A slot's name is who rolled it, which is how a player knows them
    turnLeft(turns, (id) => turns.order[(turns.slots ?? []).indexOf(id)] ?? "Yours"),
    turnButtons(),
  );
}

/** The player's own characters, each by the line its sheet draws, their hit
 * points in a fifth edition game, with its name: always in sight, in a fight beside whose
 * turn it is and what is left of it, and outside one by itself, on their turn
 * and off it, so it is as tall either way (see Their own line in Turns for
 * players in docs/page/playing.md). In a fight they are in the order the turns
 * come, as the turn order's forms give them, else in the order the seat
 * lists them. Nothing where the game draws no line. */
export function ownLines() {
  const turns = session.summary.turns;
  if (session.gm) {
    return null;
  }
  const ours = mine();
  const forms = turns
    ? (session.turnForms ?? []).filter((f) => ours.includes(turns.slots?.[f.place.slot]))
    : session.ownForms ?? [];
  if (forms.length === 0) {
    return null;
  }
  return h(
    "div",
    { className: "own-lines", role: "group", "aria-label": "Yours" },
    ...forms.map((form) =>
      h(
        "div",
        { className: "own-line", key: turns ? form.place.slot : form.subject },
        h("span", { className: "own-name" }, turns ? turns.order[form.place.slot] : form.title),
        Sheet.form(form, formContext()),
      )
    ),
  );
}

/** The player's own line, as a card of its own where there is no fight, in
 * the place the turn order's card has it in one, at the top of the side panel:
 * the turn order's card kept as the fight ends, less what is only of a fight,
 * not a second line above it (see Their own line in Turns for players in docs/page/playing.md). */
function ownStrip() {
  const lines = session.summary.turns ? null : ownLines();
  return lines ? h("section", { className: "own-strip view-panel", "aria-label": "Your character" }, lines) : null;
}

/** What the world waits on, and whether it has ended. `turnTold` where the
 * player's turn is said elsewhere, in the turn order or a phone's dock, so
 * it is not said again over the actions. */
export function banner({ turnTold = false } = {}) {
  const { busy } = session;
  const waits = [];
  const line = (text, ...controls) =>
    waits.push(h("div", { className: "buttons" }, h("span", {}, text), ...controls));
  // A turn of the player's, which cannot be missed.
  if (myTurn() && !turnTold) {
    waits.push(h("div", { className: "your-turn" }, "Your turn."));
  }
  const control = (text, onclick, className = "") =>
    h("button", { type: "button", onclick, className, disabled: busy }, text);
  // A signal from the X-card or Pause first, for the GM, which cannot be
  // missed, and the world's lines and veils at a glance (see Safety tools in
  // docs/page/playing.md)
  waits.push(...safetyNotices());
  const w = { waits, line, control };
  promptWaits(w);
  askWaits(w);
  askRequestWaits(w);
  turnWaits(w);
  clockWaits(w);
  levelWaits(w);
  endingWaits(w);
  return h("div", { className: "waits", role: "status" }, ...waits);
}

/** What the world waits on, said to the one it waits on, "Waiting for you:
 * Roll 1d20 for swing", not by their character's name, as for someone else. */
function forYou(waiting) {
  return waiting.replace(/^Waiting for [^:]+:/, "Waiting for you:");
}

/** What the world waits on, said by who answers it, as the server knows: the
 * GM reads "Your answer for Ilse: ..." for what they answer, and a player
 * "Waiting for the GM, for Ilse: ..."; what a player holds reads "Waiting for
 * Wren's player, Ann: ...". Anything it is not told is read as it is written
 * (see Who answers in ENGINE.md). */
function whoWaits(prompt, gm) {
  const found = /^Waiting for ([^:]+): ([\s\S]*)$/.exec(prompt.waiting);
  if (!found || prompt.gm || !prompt.answers) {
    return prompt.waiting;
  }
  const [, name, rest] = found;
  if (prompt.answers === "gm") {
    return gm ? `Your ${prompt.dice?.length ? "roll" : "answer"} for ${name}: ${rest}` : `Waiting for the GM, for ${name}: ${rest}`;
  }
  return `Waiting for ${name}'s player${prompt.by ? `, ${prompt.by}` : ""}: ${rest}`;
}

/** The banner's lines for the prompt the world waits on, if any. Each part of
 * the banner takes its `waits`, its `line` and its `control`. */
function promptWaits({ waits, line, control }) {
  const { summary, gm } = session;
  if (summary.prompt?.gm) {
    // A throw a player entered, waiting for the GM to accept it (see Own
    // dice in docs/engine/randomness.md): the GM's alone to answer.
    line(
      summary.prompt.waiting,
      gm ? control("Accept", () => answer(true)) : null,
      gm ? control("Throw again", () => answer(false)) : null,
    );
  } else if (summary.prompt?.dice?.length) {
    // A throw of a player's own dice waits for its faces (see Real dice in
    // docs/engine/randomness.md): theirs to enter, or the GM's to roll by the computer.
    const own = !gm &&
      (summary.prompt.actor === summary.player || (summary.commands ?? []).includes(summary.prompt.actor));
    const id = summary.prompt.id;
    const generator = () => act(() => request("/prompt", { method: "POST", body: { prompt: id, generator: true } }));
    // Another player's waiting roll is no one else's to roll: the server
    // refuses it, so the button is the GM's, and the roller's own below
    line(own ? forYou(summary.prompt.waiting) : whoWaits(summary.prompt, gm), gm && !own ? control("Roll for them", generator) : null);
    if (own) {
      // What the roll is for, as the player chose it: the prompt names the
      // roll, not the action or the ask behind it (see Asks and rolls on the page in docs/page/asks-and-rolls.md).
      if (session.doing) {
        waits.push(h("div", { className: "roll-for" }, session.doing));
      }
      waits.push(facesForm(summary.prompt), h("div", { className: "buttons" }, control("Roll for me", generator)));
    }
  } else if (summary.prompt) {
    // Only the character's player or the GM can answer (see Offering reactions in docs/engine/rolls.md),
    // and the player of what commands it (see Zones in docs/dsl/maps.md).
    const mine = gm || summary.prompt.actor === summary.player || (summary.commands ?? []).includes(summary.prompt.actor);
    line(
      mine && !gm ? forYou(summary.prompt.waiting) : whoWaits(summary.prompt, gm),
      mine ? control(summary.prompt.required ? "Go on" : "Yes", () => answer(true)) : null,
      // A required prompt is made, not declined (see Required reactions in docs/dsl/rolls.md)
      mine && !summary.prompt.required ? control("No", () => answer(false)) : null,
      gm && !summary.prompt.required ? control("Cancel", cancelPrompt) : null,
    );
  }
}

/** The banner's lines for what is asked. */
function askWaits({ line, control }) {
  const { gm } = session;
  // What is asked (see Asks in docs/dsl/asks.md): the player's own, with how to roll, and
  // for the GM, everyone's, to answer for them or withdraw.
  // The player's own throw waiting for its faces is the one prompt: the ask
  // it belongs to is answered, so it is not offered again beside it.
  const throwing = !gm && session.summary.prompt?.dice?.length &&
    (session.summary.prompt.actor === session.summary.player || (session.summary.commands ?? []).includes(session.summary.prompt.actor));
  // Only one question waits at a time (see Prompts and stopped ticks in
  // docs/engine/rolls.md): while another's throw or reaction waits above, an ask is seen
  // and not answered, and says so, as the server would refuse it.
  const behind = Boolean(session.summary.prompt) && !throwing;
  const button = (text, onclick, className = "") => (behind ? waiting(text, className) : control(text, onclick, className));
  for (const open of throwing ? [] : session.asks ?? []) {
    // The GM's own ask says what it asks for beside the GM's reason, unless
    // the reason is that already (see The GM's own asks in docs/engine/gm.md)
    const question = open.what && open.what !== open.question ? `${open.question} (${open.what})` : open.question;
    if (gm) {
      const who = session.table ? nameOf(session.table, open.entity) : "";
      // How many have answered, of an ask with `together`.
      const count = open.together ? ` (${open.together.answered} of ${open.together.of} answered)` : "";
      line(
        (who ? `${who}: ${question}` : question) + count,
        button("Answer for them", () => answerAsk(open, "generator")),
        button("Withdraw", () => withdrawAsk(open)),
      );
      continue;
    }
    // A card is drawn by the server: there is no die of their own to throw
    if (open.draws) {
      line(`Asked: ${question}${behind ? ". Yours can be answered once the question above is." : ""}`, button("Draw a card", () => answerAsk(open, "generator"), "main"));
      continue;
    }
    // The way this browser's player last chose comes first
    const roll = (className) => button("Roll for me", () => answerAsk(open, "generator"), className);
    const own = (className) => button("I'll roll", () => answerAsk(open, "own"), className);
    const said = `Asked: ${question}${behind ? ". Yours can be answered once the question above is." : ""}`;
    if (diceChoice() === "own") {
      line(said, own("main"), roll());
    } else {
      line(said, roll("main"), own());
    }
  }
}

/** A button which cannot be pressed yet, and says why. */
function waiting(text, className = "") {
  return h("button", { type: "button", className, disabled: true, title: "It can be answered once the question above is." }, text);
}

/** The banner's lines for time, readied actions and actions refused. */
function turnWaits({ line, control }) {
  const { summary, gm } = session;
  // A long stretch passes a part at a time, and says how far it has got
  // (see Time passing in docs/engine/time.md)
  if (summary.passing) {
    line(`Time is passing: ${summary.passing.text}.`);
  }
  if (summary.time_request?.held) {
    // Held stays in sight, for the GM to approve when ready (see The GM's answer in docs/engine/time.md)
    line(
      gm
        ? `Held: ${summary.time_request.text} requested${timeWhy(summary.time_request)}.`
        : `The GM is holding time: ${summary.time_request.text} requested${timeWhy(summary.time_request)}.`,
      gm ? control("Approve", () => time({ kind: "approve" })) : null,
    );
  } else if (summary.time_request) {
    line(
      // The player whose action asked for it is told it is done: it waits
      // on time, not on a failure (see The GM's answer in docs/engine/time.md)
      `Waiting for the GM: ${summary.time_request.text} requested${timeWhy(summary.time_request)}.${
        !gm && summary.time_request.yours ? " Your action is done; the GM is asked to move time on." : ""
      }`,
      gm ? control("Approve", () => time({ kind: "approve" })) : null,
      gm ? control("Hold", () => time({ kind: "hold" })) : null,
    );
  }
  // The player's own held action (see Readied actions in docs/engine/turns.md).
  for (const held of (!gm && summary.turns?.held) || []) {
    if (held.who === summary.player) {
      line(`Ready: ${held.label}. ${held.waits_for}.`);
    }
  }
  // Actions refused for being out of turn, which the GM can allow.
  for (const refused of (gm && session.table?.help?.refused) || []) {
    line(
      `Out of turn: ${refused.what}.`,
      control("Allow", () => turnDo({ kind: "allow", entry: refused.entry })),
      control("Refuse", () => turnDo({ kind: "refuse", entry: refused.entry })),
    );
  }
}

/** Who asked for the time, and what for, so the GM sees what the round is
 * for: " by Wren, for Search for traps (Wisdom, Perception)". Each once, as
 * the server gives them, and only as the viewer may know them. */
export function timeWhy({ asked_by: by = [], reasons = [] }) {
  const unique = (list) => [...new Set(list)];
  const who = unique(by);
  const why = unique(reasons);
  const names = who.length > 1 ? `${who.slice(0, -1).join(", ")} and ${who.at(-1)}` : who[0];
  return `${names ? ` by ${names}` : ""}${why.length ? `, for ${why.join(", ")}` : ""}`;
}

/** The banner's lines for the scene's clocks. */
function clockWaits({ line, control }) {
  const { summary, gm } = session;
  // The scene's clocks, which belong to no character, and the GM moves
  // them by a segment (see Clocks in MVP36.md)
  for (const clock of summary.clocks ?? []) {
    const by = (n) => () =>
      act(() => request("/edits", { method: "POST", body: { kind: "clock", clock: clock.name, value: String(Number(clock.filled) + n) } }));
    line(
      `${clock.label}: ${clock.filled} of ${clock.segments}`,
      ...(gm
        ? [hnamed(control("\u2212", by(-1)), `One less of ${clock.label}`), hnamed(control("+", by(1)), `One more of ${clock.label}`)]
        : []),
    );
  }
}

/** The banner's lines for levels due and a chapter's event. */
function levelWaits({ line, control }) {
  const { summary, gm } = session;
  // A character offered for a seat waits in People for the GM to accept,
  // send back or refuse (see Offers in People in docs/page/playing.md)
  for (const offer of (gm && session.table?.offers) || []) {
    line(`${offer.name} is offered for ${offer.seat}.`, control("Open People", people));
  }
  // A level due (see Levels on the page in docs/page/editing-a-character.md): the GM is told of every
  // seat's, and a player of their own, with the way to gain it.
  for (const seat of summary.levels_due ?? []) {
    if (gm) {
      // A level the player gains waits in People, as an edit (see Levels on the page in docs/page/editing-a-character.md)
      line(
        `${session.table ? nameOf(session.table, seat) : "A character"}: a level is due.`,
        session.keeper || (account && !session.token) ? control("Open People", people) : null,
      );
    } else if (seat === summary.player) {
      if (session.levelSent) {
        line("Your level is sent to the GM, and waiting.");
      } else {
        line("A level is due.", account && !session.token ? control("Gain a level", gainLevel) : null);
      }
    }
  }
  // Between sessions only downtime is taken (see Sessions in docs/engine/seats.md)
  if (summary.session && !summary.session.open) {
    line(
      gm
        ? `Between sessions: session ${summary.session.number} has ended. Players may take only downtime; you can change anything.`
        : "Between sessions: only downtime until the GM starts the next.",
    );
  }
  if (summary.chapter_event && session.keeper) {
    line(
      `Chapter ${summary.chapter} has something to run as it begins.`,
      control("Run it", runChapterEvent),
    );
  }
}

/** The banner's lines for how the scenario ended, and mistakes in its rules. */
function endingWaits({ waits, line, control }) {
  const { summary, gm } = session;
  // Ended with one of its endings, the table is told which, what to read
  // out and what it gave (see Endings in docs/dsl/scenarios.md).
  // What the table acts on comes first, and is never cut: what the ending
  // gave, and the GM's End session; its read-aloud, which is long, is last,
  // so at 1366 by 768 it is not the card's scrolling which hides them (the
  // table of 2026-12-20)
  let readAloud = [];
  if (summary.ending) {
    line(`The scenario has ended: ${summary.ending.label}.`);
    if (summary.ending.rewards) {
      waits.push(h("div", { className: "buttons" }, h("span", { className: "whole" }, `Rewards: ${summary.ending.rewards}`)));
    }
    if (summary.ending.read_aloud) {
      // The card shows the first lines of it, and it is read whole in a
      // place of its own, not over the map
      const text = summary.ending.read_aloud;
      const read = () => show(`The scenario has ended: ${summary.ending.label}`, h("div", {}, h("figure", { className: "read-aloud" }, h("blockquote", {}, h(Prose, { text }))), summary.ending.rewards ? h("p", { className: "hint" }, `Rewards: ${summary.ending.rewards}`) : null));
      readAloud = [
        h("figure", { className: "read-aloud read-short" }, h("blockquote", {}, h("div", { className: "read-clamp" }, h(Prose, { text })))),
        h("div", { className: "buttons" }, h("button", { type: "button", onclick: read }, gm ? "Read the ending aloud" : "Show the whole ending")),
      ];
    }
  } else if (summary.ended) {
    line(`The scenario has ended: ${summary.ended}`);
  }
  // The scenario over, a session still being played is offered its end, for
  // the GM to take: it is counted from it (see Sessions in docs/engine/seats.md); nothing ends it
  // by itself
  if (session.keeper && summary.ended && summary.session?.open) {
    line(
      `Session ${summary.session.number} is still being played.`,
      control(`End session ${summary.session.number}...`, endSession),
    );
  }
  waits.push(...readAloud);
  // Mistakes in the game's rules, for the GM (see Errors in AGENTS.md).
  for (const error of (gm && summary.errors) || []) {
    line(`A mistake in the game's rules: ${error}`);
  }
}

/** Actions the engine says are the same choice are one button, e.g. a card
 * held twice (see Actions which are the same choice in docs/engine/worlds.md). Actions
 * on different things are never merged, however alike their labels. */
export function sameActions(actions) {
  const kept = new Map();
  actions.forEach((option, i) => {
    const same = option.same_as ?? i;
    const had = kept.get(same);
    kept.set(same, had ? { ...had, count: had.count + 1 } : { option: actions[same] ?? option, count: 1 });
  });
  return [...kept.values()];
}

/** What an action does, for its button to be known by as the list changes. */
export function actionKey(option) {
  return JSON.stringify([option.action, option.actor ?? null, option.inputs ?? {}]);
}

/** One action's button, which is what it does and no number, as its place in
 * the list changes with what can be done. `text` is for a bundle of options
 * seen as one, greyed. */
function actionButton({ option, count }, text) {
  const times = count > 1 ? ` ×${count}` : "";
  return h(
    "button",
    {
      // Kept by what it does, not where it is in the list, so a button
      // pressed as the list changes takes what it said it would
      key: actionKey(option),
      "data-action": actionKey(option),
      type: "button",
      onclick: () => take(option),
      disabled: session.busy || option.unavailable != null,
      ...MapPanel.pointing(option),
    },
    `${text ?? option.label}${text ? "" : times}`,
    option.note ? [" ", h("span", { className: "option-note" }, option.note)] : null,
    option.unavailable != null ? h("span", { className: "why" }, option.unavailable) : null,
  );
}

/** Which turn of the player's own is on, for the action list to keep in
 * its place what is spent in it, or null when it is not theirs. Out of a
 * fight it is the time the world is at: what is spent stays where it was
 * until time moves on. On a phone nothing is kept: a finger has no place
 * under it to hold, and a dozen greyed rows would stand at the top of the
 * sheet, over what can be done (see Playing in docs/page/playing.md). */
function keptTurn() {
  const { summary, gm } = session;
  if (gm || summary.watching || withDock()) {
    return null;
  }
  if (!summary.turns) {
    return `${mine().join(",")}|free|${summary.time?.now ?? 0}`;
  }
  return myTurn() ? `${mine().join(",")}|${summary.turns.current}` : null;
}

/** The game's smallest unit of time, in the singular, as the summary names it
 * (its text may be in larger units, "8 hours"). */
function timeUnit() {
  return session.summary.time?.unit || "unit";
}

/** The game's unit of time, in the plural: "rounds", as a field for how many
 * says it. */
export function timeUnits() {
  const unit = timeUnit();
  return unit.endsWith("s") ? unit : `${unit}s`;
}

/** The units of time the game counts in, smallest first, each with how many
 * of the smallest it is: `[["round", 1], ["turn", 10], ["watch", 360]]`. */
function timeSizes() {
  const time = session.summary.time ?? {};
  return [[timeUnit(), 1], ...(time.larger ?? []).map((u) => [u.unit, u.of])];
}

/** The units of time a GM typed, as a number of the game's smallest: a whole
 * number, with or without the smallest unit after it ("3", "3 rounds"), or
 * a number of any of the game's units, "1 watch", "2 hours", or several,
 * "1 hour and 30 minutes". A unit alone is one of it ("watch"). Gives
 * `{ amount }`, or `{ why }` saying in the game's words what it takes. */
export function amountOfTime(text) {
  const sizes = timeSizes();
  const names = sizes.map(([name]) => name);
  const said = text.trim();
  const takes = `Pass time takes a number of ${listOf(names.map((n) => `${n}s`))}, such as 3, 3 ${names[0]}s${
    names.length > 1 ? ` or 1 ${names[names.length - 1]}` : ""
  }`;
  const refuse = (because) => ({ why: `${takes}; ${because}.` });
  if (said === "") {
    return refuse("nothing was typed");
  }
  const tokens = said.toLowerCase().replace(/,/g, " ").split(/\s+/).filter((t) => t !== "and");
  const sizeOf = (word) => sizes.find(([name]) => word === name || word === `${name}s` || word === `${name}es`);
  let amount = 0;
  let terms = 0;
  for (let i = 0; i < tokens.length; i++) {
    const token = tokens[i];
    let count = 1;
    if (/^\d+$/.test(token)) {
      if (token.length > ADVANCE_DIGITS) {
        return refuse(`"${token}" is too large`);
      }
      count = Number(token);
      i += 1;
      if (i >= tokens.length) {
        if (terms > 0) {
          return refuse(`"${token}" has no unit after it`);
        }
        amount = count;
        terms = 1;
        break;
      }
    } else if (token === "a" || token === "an") {
      i += 1;
    }
    const size = tokens[i] === undefined ? undefined : sizeOf(tokens[i]);
    if (!size) {
      return refuse(`"${tokens[i] ?? token}" is not a unit of time here`);
    }
    amount += count * size[1];
    terms += 1;
  }
  return { amount };
}

/** What the box for time to pass says it takes, in the game's units: "3 rounds, 1 watch". */
function hintOfTime() {
  const names = timeSizes().map(([name]) => name).slice(0, 3);
  return names.map((name, i) => (i === 0 ? `3 ${name}s` : `1 ${name}`)).join(", ");
}

/** "rounds, turns or watches" for a list of plurals. */
function listOf(words) {
  return words.length < 2 ? words.join("") : `${words.slice(0, -1).join(", ")} or ${words[words.length - 1]}`;
}

/** What the GM last typed to pass time, and why it was refused, kept
 * while the panel is drawn again. */
const passing = { typed: "", refused: null };

/** The GM's control for letting any number of units pass. */
export function advance() {
  const unit = timeUnit();
  return h(
    "form",
    {
      className: "buttons advance-form",
      onsubmit: (event) => {
        event.preventDefault();
        const typed = event.currentTarget.querySelector("input").value;
        const read = amountOfTime(typed);
        passing.typed = typed;
        if (read.why) {
          passing.refused = read.why;
          problem(read.why);
          render();
          return;
        }
        passing.refused = null;
        passing.typed = "";
        time({ kind: "advance", amount: read.amount });
      },
    },
    h(
      "label",
      { className: "advance-label" },
      "Units of time to pass",
      h("input", {
        className: "advance",
        maxLength: ADVANCE_DIGITS + 20,
        required: true,
        // In the game's own units, not its smallest alone
        placeholder: hintOfTime(),
        title: `A number of ${unit}s, or of the game's larger units, such as 3 or 1 hour`,
        value: passing.typed,
        "aria-invalid": passing.refused ? "true" : undefined,
        oninput: (event) => {
          passing.typed = event.currentTarget.value;
        },
      }),
    ),
    h("button", { type: "submit", disabled: session.busy }, "Pass time"),
    passing.refused ? h("p", { className: "why advance-refused", role: "alert" }, passing.refused) : null,
  );
}

/** The fields someone types or chooses in: not a file, nor a box ticked,
 * which says itself what it is. */
const KEPT_FIELDS = "textarea, select, input:not([type=file], [type=checkbox], [type=radio], [type=button], [type=submit])";

/** Marks a field someone has typed or chosen in, so a part of the page
 * read again as it is come back to leaves it be (see `typingIn` in
 * `app.js`). Called once every file is loaded (see `main.js`). */
export function markTyping() {
  app.addEventListener("input", (event) => {
    if (event.target.matches(KEPT_FIELDS)) {
      event.target.dataset.typed = "true";
    }
  });
}

/** A message as the page says it. */
export function saying(message) {
  return message ? (message.error ? `Error: ${message.text}` : message.text) : null;
}

const announced = document.getElementById("announced");

/** Reads out a change of the stream once, from the same region as the
 * messages. */
export function announceStream(words) {
  announced.textContent = words;
  lastSaid = null;
}
let lastSaid = null;

/** Reads a message out once, from the one region a screen reader follows,
 * which drawing the page again does not replace. */
function announce(message) {
  if (message !== lastSaid) {
    lastSaid = message;
    announced.textContent = saying(message) ?? "";
  }
}

/** The timer which lets go of a drag which holds the drawing, once it has
 * gone unheard for `MapPanel.HOLD_MS`. */
let held = null;

export function render() {
  if (!session) {
    return;
  }
  // A token in the air stays there. What came meanwhile is shown as it lands
  // (a held drawing is run once the press ends or is cancelled, and never
  // held for more than a moment: see `MapPanel.HOLD_MS`).
  if (MapPanel.dragging()) {
    session.redrawLater = true;
    sayCatchingUp();
    held ??= setTimeout(letGo, MapPanel.HOLD_MS + 50);
    return;
  }
  clearTimeout(held);
  held = null;
  session.redrawLater = false;
  try {
    draw();
    // Preact does not know "catching up" was written over its text
    const where = app.querySelector(".bar .where");
    if (where && where.textContent.endsWith("catching up")) {
      where.textContent = whereText();
    }
    session.drawError = null;
    document.getElementById("draw-error")?.remove();
  } catch (error) {
    // Say so, rather than leave a screen which looks live and is not.
    session.drawError = error;
    console.error(error);
    failed("draw", error);
    showDrawError(error);
  }
}

/** What held the drawing for a drag which was never let go of is cancelled,
 * and what came meanwhile is drawn. */
function letGo() {
  held = null;
  if (session?.redrawLater && !MapPanel.dragging()) {
    MapPanel.letGo();
    render();
  } else if (session?.redrawLater) {
    // Heard of since: held a little longer
    render();
  }
}

/** The header says "live" only while what was heard has been drawn. */
function sayCatchingUp() {
  // The text node's own data is changed, as Preact keeps that very node and
  // would not set it again were its text unchanged (see `render`)
  const text = app.querySelector(".bar .where")?.firstChild;
  if (text && text.data.endsWith(" · live")) {
    text.data = `${text.data.slice(0, -"live".length)}catching up`;
  }
}

/** A screen which could not be drawn, said above what is left of the old
 * one, with a way to read the page again. */
function showDrawError(error) {
  let bar = document.getElementById("draw-error");
  if (!bar) {
    bar = document.createElement("div");
    bar.id = "draw-error";
    bar.className = "stale";
    bar.setAttribute("role", "alert");
    document.body.prepend(bar);
  }
  const words = document.createElement("span");
  words.textContent = `The page could not be drawn (${error?.message ?? error}), so what it shows may be old. Reload to read the world again.`;
  const reload = document.createElement("button");
  reload.textContent = "Reload";
  reload.addEventListener("click", () => location.reload());
  bar.replaceChildren(words, reload);
}

function draw() {
  noteNewReminders();
  MapPanel.numbers(numbersHidden(), session.summary?.numbered);
  MapPanel.update(session.map);
  // Both screens are drawn by Preact, which keeps their reader's place
  // (see Drawing with Preact in docs/page/module.md)
  followingLogs(session.gm ? renderTable : renderPlay);
  keepNoticesAboveToHand();
  // The sheet of actions coming over a phone's map brings the player's token
  // into sight above it, once
  const sheetUp = Boolean(app.querySelector(".actions-sheet.open"));
  if (sheetUp && !session.sheetUp) {
    MapPanel.sheetCame();
  }
  session.sheetUp = sheetUp;
  keepRoomForBand();
  keepColumnClearOfStrip();
  liftMapControls();
  keepNoticesOffTokens();
  // A turn coming round to the player is read out once, as it comes.
  const turnNow = myTurn();
  if (turnNow && !session.wasMyTurn) {
    announce({ text: "Your turn." });
  } else if (session.message !== session.toldMessage) {
    announce(session.message);
  }
  session.toldMessage = session.message;
  session.wasMyTurn = turnNow;
}

/** A reminder which has come, in any of the GM's windows, is told: its card
 * is marked for a few seconds (a pulse round it), and it is read out, as a
 * request for time or a roll waiting is in the card beside it. The first
 * reading of them is of what was there. */
function noteNewReminders() {
  if (!session.gm || !session.reminders) {
    return;
  }
  const ids = new Set(session.reminders.map((r) => r.id));
  const seen = session.remindersSeen;
  session.remindersSeen = ids;
  const fresh = seen ? [...ids].filter((id) => !seen.has(id)) : [];
  if (fresh.length === 0) {
    return;
  }
  const note = session.reminders.find((r) => r.id === fresh[0]);
  session.remindersNew = new Set(fresh);
  announceStream(`Reminder: ${[note.title, note.note].filter(Boolean).join(". ")}`);
  clearTimeout(session.remindersTimer);
  session.remindersTimer = setTimeout(() => {
    session.remindersNew = null;
    render();
  }, 4000);
}

/** Draws, a log following its newest line unless its reader had scrolled
 * back to read, and one new to the page starting there. The rest of the
 * reader's place Preact keeps, as it keeps their elements. */
function followingLogs(draw) {
  const newest = new Map([...app.querySelectorAll(".log")].map((n) => [n, n.scrollTop + n.clientHeight >= n.scrollHeight - 2]));
  draw();
  for (const log of app.querySelectorAll(".log")) {
    if (newest.get(log) ?? true) {
      log.scrollTop = log.scrollHeight;
    }
  }
}

function renderPlay() {
  const { play, message, gm } = session;
  const shows = (name) => session.panels.includes(name);
  // As the modifiers chosen change them, or as the view gives them
  const actions = session.changed ?? play.panels.find((c) => c.kind === "actions")?.actions ?? [];
  const log = play.panels.find((c) => c.kind === "log");
  const said = h(
    "div",
    { className: message?.error ? "said error" : "said" },
    saying(message),
    message?.error ? foldOf(message.text) : null,
  );
  const withMap = MapPanel.shown() && shows("map");
  MapPanel.out(session.window || !withMap ? null : outButton("map"));
  const logView = log && shows("log")
    ? h(
      "section",
      { className: "view-panel log", tabIndex: 0, "aria-label": "Event Log" },
      h("h3", {}, "Log"),
      ...log.lines.map((l) => h("p", {}, l)),
    )
    : null;
  const passTime = gm && session.summary.time ? advance() : null;
  // On a phone the actions are a sheet over the map, opened from the dock
  const dock = withDock();
  const mineNow = myTurn();
  if (session.sheetTurn !== mineNow) {
    session.sheetTurn = mineNow;
    session.actionsOpen = undefined;
    // Opened by itself, as the turn came: see `settling`
    session.sheetCame = mineNow ? performance.now() : null;
    session.cardCame = mineNow;
  }
  const open = dock && sheetOpen(mineNow);
  // While it takes no tap, its buttons say so: a tap is never dropped by
  // one which looks ready
  const left = dock ? settleLeft() : 0;
  if (left > 0) {
    drawOnceSettled(left);
  }
  const actionList = shows("actions")
    ? h(
      "section",
      { className: "actions view-panel", "aria-disabled": left > 0 ? "true" : undefined, onclickCapture: dock ? settling : null },
      h("h3", {}, "Actions"),
      session.summary.watching
        ? h(
          "p",
          { className: "watching" },
          // Set aside by the GM, or taken by something in the game (see A
          // seat set aside, and Swap and possession, in ENGINE.md)
          (session.summary.aside ?? []).includes(session.summary.player)
            ? "The GM has set your character aside for now. You can only watch."
            : "Someone else has your character for now. You can only watch.",
        )
        : null,
      ...modifierRows(),
      ...askForButtons(),
      ...(actions.length ? groupedActions(sameActions(actions), actionButton, { fight: Boolean(session.summary.turns), turn: keptTurn(), keep: (session.actionsKept ??= { who: null, keys: new Set(), places: new Set() }) }) : [h("p", {}, "none")]),
      passTime,
    )
    : null;
  const turns = playPanel("turns", shows("turns") ? turnOrder() ?? ownStrip() : null);
  // On a phone, the player's own line heads the sheet, by the dock which
  // says whose turn it is
  const acting = playPanel("actions", dock && actionList ? ownLines() : null, actionList, dock ? `actions-sheet${open ? " open" : ""}` : "");
  const character = playPanel("character", ...(shows("character") ? viewPanels(play, withMap) : []));
  const logged = playPanel("log", logView);
  const shownPanel = playPanel("shown", shows("shown") ? Media.shownPanel() : null);
  // Always below the actions: it filling must not push them down (see
  // Pictures and sounds on the page in docs/page/playing.md)
  const sheetShown = shows("sheet") ? sheetPanel() : null;
  let scene;
  if (withMap) {
    scene = h(
      "main",
      { className: "play with-map" },
      h(Dom, { node: MapPanel.element() }),
      h(
        "div",
        { className: MapPanel.folded() ? "map-side folded" : "map-side" },
        turns,
        acting,
        ...MapPanel.sidePanels(actions),
        character,
        logged,
        shownPanel,
        sheetShown,
      ),
    );
  } else if (session.window) {
    // A window of some panels alone, one above another.
    scene = h("main", { className: "play alone" }, sheetShown, turns, acting, character, logged, shownPanel);
  } else {
    // With no map the page is two columns, the character and the Log, and
    // the actions: the player's own line, where there is no fight, is with
    // the character, so the actions stay in the column they are in
    const apart = !session.summary.turns;
    scene = h(
      "main",
      { className: "play" },
      h("div", { className: "scene" }, apart ? turns : null, character, logged),
      apart ? null : turns,
      acting,
      shownPanel,
    );
  }
  const above = withMap
    ? play.panels.filter((c) => c.above_map).map(viewPanel).filter(Boolean)
    : [];
  // With the sheet shut the dock says the player's own line, their hit points
  // and what ails them, in a fight too, in place of the budgets' words, which
  // are on the sheet; where the game draws no line, it says the budgets
  const dockLine = dock && !open ? ownLines() : null;
  paint(
    h(
      Fragment,
      null,
      session.window ? windowBar() : titleBar(),
      notices(banner({ turnTold: dock || shows("turns") }), Media.soundBar(), said, messageAway()),
      above.length ? h("div", { className: "above-map" }, ...above) : null,
      scene,
      dock
        ? turnDock({
          mine: mineNow,
          told: upWords(),
          left: mineNow && !dockLine ? turnWords() : "",
          own: dockLine,
          open,
          toggle: () => {
            session.actionsOpen = !open;
            render();
          },
        })
        : null,
    ),
    playRoot(),
  );
  // As their turn comes, the card which says so is brought into sight, once
  if (session.cardCame) {
    session.cardCame = false;
    showTurnCard(true);
  }
  focusFaces();
}

/** A player's own throw waiting for its faces, as it first appears, takes
 * focus in its first box, whether it came of "I'll roll" or of an action
 * taken with their own dice, so typing the face and Enter rolls it (see Real
 * dice in docs/engine/randomness.md). Once for each throw, and never from under a box open. */
function focusFaces() {
  const { summary, gm } = session;
  const prompt = summary.prompt;
  const own = !gm && prompt?.dice?.length && (prompt.actor === summary.player || (summary.commands ?? []).includes(prompt.actor));
  if (!own) {
    session.facesFocused = null;
    return;
  }
  if (session.facesFocused === prompt.id || document.querySelector("dialog[open]")) {
    return;
  }
  const first = document.querySelector("form.faces [data-face]");
  if (first) {
    session.facesFocused = prompt.id;
    first.focus({ preventScroll: true });
  }
}

/** Where the player's play screen is drawn: a root of its own in `#app`,
 * made again when another screen has taken its place, so Preact draws it
 * afresh and never compares with what has gone. */
export function playRoot() {
  if (!session.root?.isConnected) {
    session.root = el("div", { className: "play-root" });
    app.replaceChildren(session.root);
  }
  return session.root;
}

/** "Open in a window", for a panel of the first window. */
function outButton(name) {
  return named(
    button("Open in a window", () => openWindow(name), "small panel-out"),
    `Open ${panelsFor(session.gm)[name].label} in a window`,
  );
}

/** One of a player's panels, its parts under "Open in a window" in the
 * first window; nothing if it has no parts. */
function playPanel(name, ...all) {
  const [kind, ...parts] = typeof all[all.length - 1] === "string" ? [all.pop(), ...all] : ["", ...all];
  const shown = parts.filter(Boolean);
  if (shown.length === 0) {
    return null;
  }
  return h(
    "div",
    { className: `play-panel ${kind}`.trim(), "data-panel": name },
    session.window ? null : hnamed(
      hbutton("Open in a window", () => openWindow(name), "small panel-out"),
      `Open ${panelsFor(session.gm)[name].label} in a window`,
    ),
    ...shown,
  );
}

/** The character's sheet, in a window of its own, as Sheet shows it. */
function sheetPanel() {
  const read = session.sheet;
  const body = !read
    ? [h("p", { className: "hint" }, "Reading the sheet...")]
    : read.model
    ? [Sheet.draw(read.model, panelSheetContext(read))]
    : viewPanels(read.view);
  return h("div", { className: "play-panel play-sheet", "data-panel": "sheet" }, ...body);
}

/** A button to put the message said away, which stays until the next. */
export function messageAway() {
  if (!session.message) {
    return null;
  }
  return h(
    "div",
    { className: "said-away" },
    h("button", {
      type: "button",
      className: "small",
      "aria-label": "Dismiss: put the message away",
      onclick: () => {
        session.message = null;
        render();
        // The button has gone with it: a player goes on from their actions
        focusActions();
      },
    }, "Dismiss"),
  );
}

/** What waits and what was said, held over the page at the foot of the
 * screen, so it takes no space above the map and its coming and going never
 * moves the map under the pointer (see Drawing the map in docs/page/maps.md).
 * Small first: each line of words is two lines at most, and More opens them
 * all, shown only where some words are cut (see `keepNoticesOffTokens`). */
export function notices(...parts) {
  const open = Boolean(session.noticesOpen);
  return h(
    "div",
    { className: open ? "notices open" : "notices" },
    ...parts,
    h("button", {
      type: "button",
      className: "small notices-more",
      "aria-expanded": String(open),
      onclick: () => {
        session.noticesOpen = !open;
        render();
      },
    }, open ? "Less" : "More"),
  );
}

/** Lifts the notices' card above To hand, held at the foot of the GM's
 * screen too, so the card never covers its buttons (`--to-hand-height`). */
function keepNoticesAboveToHand() {
  // The header's height, so the GM's table reaches the screen's foot, and
  // To hand is there, whatever tab is shown
  const bar = app.querySelector("header.bar");
  const high = bar ? `${bar.getBoundingClientRect().height}px` : "";
  if (document.documentElement.style.getPropertyValue("--bar-height") !== high) {
    document.documentElement.style.setProperty("--bar-height", high);
  }
  const box = app.querySelector(".to-hand");
  const height = box ? Math.ceil(box.getBoundingClientRect().height) : 0;
  const was = document.documentElement.style.getPropertyValue("--to-hand-height");
  if (was !== `${height}px`) {
    document.documentElement.style.setProperty("--to-hand-height", `${height}px`);
  }
}

/** On a phone, the map's zoom and Fit, which the open sheet of actions, the
 * bar of what waits and what was said, or the dock would cover, float above
 * them: moved up by a transform, so nothing in the page's layout changes and
 * the map neither moves nor shrinks (see A phone in Playing in
 * docs/page/playing.md). */
function liftMapControls() {
  const controls = app.querySelector(".map-view-buttons");
  if (!controls) {
    return;
  }
  controls.style.transform = "";
  controls.classList.remove("lifted");
  // What is held at the foot, the highest top of them
  const bar = typeof matchMedia === "function" && matchMedia("(max-width: 40rem)").matches;
  const tops = [".actions-sheet.open", ".turn-dock", bar ? ".notices" : null]
    .filter(Boolean)
    .map((selector) => app.querySelector(selector))
    .filter((n) => n && n.offsetHeight > 0 && getComputedStyle(n).position === "fixed")
    .map((n) => n.getBoundingClientRect().top);
  if (tops.length === 0) {
    return;
  }
  // Above what is held, and never lower than the map's own foot: with the
  // sheet shut, the map ends above the bar of what waits, and the bar would
  // else lie over the hint under it ("To come out to ...")
  const stage = app.querySelector(".map-stage")?.getBoundingClientRect();
  const foot = stage && stage.bottom > 0 ? Math.min(Math.min(...tops), stage.bottom + 6) : Math.min(...tops);
  const home = controls.getBoundingClientRect();
  const over = home.bottom > Math.min(...tops) ? home.bottom - foot : 0;
  if (over > 0) {
    controls.style.transform = `translateY(${-Math.ceil(over + 6)}px)`;
    controls.classList.add("lifted");
  }
}
window.addEventListener("resize", liftMapControls);

const stripWatched = { card: null, observer: null };

/** The turn order, or the player's own line, is held at the top of the side
 * panel as it scrolls, so what is brought into view there, as focus moves
 * down the actions, is not left under it: the panel's `scroll-padding-top` is
 * its height, as it changes. */
function keepColumnClearOfStrip() {
  const column = app.querySelector(".map-side");
  const card = column?.querySelector(":scope > .play-panel[data-panel='turns']") ?? null;
  const clear = () => column?.style.setProperty("scroll-padding-top", card ? `${Math.ceil(card.getBoundingClientRect().height)}px` : "0px");
  clear();
  if (card && typeof ResizeObserver === "function" && stripWatched.card !== card) {
    stripWatched.observer ??= new ResizeObserver(() => keepColumnClearOfStrip());
    stripWatched.observer.disconnect();
    stripWatched.observer.observe(card);
    stripWatched.card = card;
  }
}

let keepingOff = false;
const noticesWatched = { card: null, observer: null };

/** Where the card of what waits and what was said is held. On a map it goes
 * to the lower left of the part of the map in sight, above To hand and
 * wholly in the window, or to the lower right where a character of the
 * party (the viewer's own and their side's; for the GM, the player
 * characters) stands under the lower left, or fewer stand under the right:
 * chosen as it appears, and kept while it is shown, so it never jumps under
 * the pointer (see What waits and what was said in docs/page/maps.md). A
 * click through it reaches the token under it, as only its buttons take
 * one. The zoom buttons are under the map, not in it. On a tab of the GM's
 * with no map, such as the Party, it is held in a corner of the window which
 * has no card, button or field under it, and the tab is given room at its
 * foot so its last row can be scrolled clear of it. It stays where it was
 * chosen while nothing is under it, so it does not wander as more arrives. */
function keepNoticesOffTokens() {
  const card = app.querySelector(".notices");
  if (!card) {
    return;
  }
  placeNotices(card);
  markClamped(card);
  // Over the map it takes no click but its buttons', unless it scrolls: then
  // the wheel and the scroll bar are its own, and never the map's
  card.classList.toggle("scrolls", card.classList.contains("on-map") && card.scrollHeight > card.clientHeight + 1);
  // The bar's height is known now: the zoom bar goes above it
  liftMapControls();
}

/** Whether some words of the card are cut at two lines, so More is offered
 * (kept while it is open, as nothing is cut then to measure). */
function markClamped(card) {
  if (!session.noticesOpen) {
    session.noticesClamped = [...card.querySelectorAll(".waits .buttons > span:not(.whole), .said")].some((n) => n.scrollHeight > n.clientHeight + 1);
  }
  const clamped = Boolean(session.noticesClamped);
  if (card.classList.contains("clamped") !== clamped) {
    card.classList.toggle("clamped", clamped);
  }
}

/** The page's right edge as it is laid out, with a scroll bar if it has one:
 * while a dialog is open the bar is gone and kept as padding (see `holdPage`),
 * and the card, held by the window's edge, is kept off that edge by it, so it
 * does not slide across as the dialog opens. */
function pageRight() {
  const bar = parseFloat(document.documentElement.style.getPropertyValue("--page-bar"));
  return innerWidth - (Number.isFinite(bar) ? bar : innerWidth - document.documentElement.clientWidth);
}

function placeNotices(card) {
  // What the card says is drawn after this is called, and it grows or
  // shrinks: it is placed again then
  if (typeof ResizeObserver === "function" && noticesWatched.card !== card) {
    noticesWatched.observer ??= new ResizeObserver(() => {
      if (!keepingOff) {
        keepingOff = true;
        requestAnimationFrame(() => {
          keepingOff = false;
          keepNoticesOffTokens();
        });
      }
    });
    noticesWatched.observer.disconnect();
    noticesWatched.observer.observe(card);
    noticesWatched.card = card;
  }
  for (const side of ["top", "left", "right", "bottom", "width", "max-height"]) {
    card.style.removeProperty(side);
  }
  card.classList.remove("on-map");
  const stage = app.querySelector(".map-stage");
  const tab = app.querySelector(".gm-tab-body");
  // On a narrow screen it is a bar across the foot, which stays there, over a player's map as over a tab
  const bar = !session.gm && typeof matchMedia === "function" && matchMedia("(max-width: 40rem)").matches;
  const shown = getComputedStyle(card).position === "fixed" && card.offsetHeight > 0;
  const room = shown && !stage && tab ? Math.ceil(card.getBoundingClientRect().height) + 8 : 0;
  if (document.documentElement.style.getPropertyValue("--notices-room") !== `${room}px`) {
    document.documentElement.style.setProperty("--notices-room", `${room}px`);
  }
  if (!shown || bar || (!stage && (!tab || narrow()))) {
    session.noticesAt = null;
    session.noticesSince = null;
    return;
  }
  const gap = 8;
  if (stage) {
    // The part of the map in sight: not under To hand, nor off the window
    const hand = app.querySelector(".to-hand")?.getBoundingClientRect().top ?? innerHeight;
    const box = stage.getBoundingClientRect();
    const view = { left: Math.max(box.left, 0), right: Math.min(box.right, pageRight()), top: Math.max(box.top, 0), bottom: Math.min(box.bottom, innerHeight, hand) };
    const wide = Math.max(0, view.right - view.left - 2 * gap);
    const high = Math.max(0, view.bottom - view.top - 2 * gap);
    // Of the width it asks for, no more than 34rem, and no more than most of what is in sight, and as high as 45% of it
    const asked = Math.floor(Math.min(parseFloat(getComputedStyle(card).width), wide * 0.6));
    // Opened by More, no more than 30% of it, and it scrolls: it never grows
    // over the party (see `noticesOpen`)
    card.style.maxHeight = `${Math.floor(high * (session.noticesOpen ? 0.3 : 0.45))}px`;
    // The party, where it stands in sight: a corner with one under it is
    // the other's, or the one with fewer
    const party = [...app.querySelectorAll(".map-tokens > .token-character, .map-tokens > .token-yours")]
      .map((t) => t.getBoundingClientRect())
      .filter((r) => r.width > 0 && r.right > view.left && r.left < view.right && r.bottom > view.top && r.top < view.bottom);
    // The card as wide as it asks; but where the party stands in the middle
    // of the map's foot, under both corners (a card 60% of a 1366 by 768
    // map's width does, p-10 of the check of batch 58), it is made narrower,
    // as far as 18rem, until a corner is clear of it
    const fits = (w) => {
      card.style.width = `${w}px`;
      const { width, height } = card.getBoundingClientRect();
      const corners = {
        "map-left": { left: view.left + gap, top: view.bottom - height - gap },
        "map-right": { left: view.right - width - gap, top: view.bottom - height - gap },
      };
      const under = (name) => {
        const c = corners[name];
        return party.filter((r) => r.left < c.left + width && r.right > c.left && r.top < c.top + height && r.bottom > c.top).length;
      };
      return { width, height, corners, under };
    };
    const least = Math.min(asked, 18 * parseFloat(getComputedStyle(document.documentElement).fontSize));
    let found = fits(asked);
    for (const shrink of [0.85, 0.7, 0.55, 0]) {
      if (found.under("map-left") === 0 || found.under("map-right") === 0) {
        break;
      }
      found = fits(Math.floor(Math.max(least, asked * shrink)));
    }
    if (found.under("map-left") > 0 && found.under("map-right") > 0) {
      found = fits(asked);
    }
    const { corners, under } = found;
    // Chosen as the card appears, and kept while it is shown; but within
    // its first moments, while the map is still being fitted, a corner with
    // the party under it is chosen again
    session.noticesSince ??= Date.now();
    const kept = corners[session.noticesAt] ? session.noticesAt : null;
    const settling = Date.now() - session.noticesSince < 700;
    // Opened, which is the player's own doing, it is also taken from a
    // corner it would now cover the party in, to one it does not
    const other = kept === "map-left" ? "map-right" : "map-left";
    const covers = kept && under(kept) > 0 && (settling || (session.noticesOpen && under(other) < under(kept)));
    const chosen = kept && !covers ? kept : under("map-left") <= under("map-right") ? "map-left" : "map-right";
    session.noticesAt = chosen;
    // Anchored by the foot, so it grows upwards as more is said
    const root = document.documentElement;
    card.style.left = chosen === "map-left" ? `${Math.round(view.left + gap)}px` : "auto";
    card.style.right = chosen === "map-right" ? `calc(${Math.round(pageRight() - view.right + gap)}px + var(--page-bar, 0px))` : "auto";
    card.style.bottom = `${Math.round(root.clientHeight - view.bottom + gap)}px`;
    card.style.top = "auto";
    card.classList.add("on-map");
    return;
  }
  // The window above To hand, where the card may be
  const hand = app.querySelector(".to-hand")?.getBoundingClientRect().top ?? innerHeight;
  const bounds = { top: Math.max(app.querySelector("header.bar")?.getBoundingClientRect().bottom ?? 0, tab.getBoundingClientRect().top), bottom: hand, left: 0, right: pageRight() };
  const view = { top: Math.max(bounds.top, 0), bottom: Math.min(bounds.bottom, innerHeight), left: Math.max(bounds.left, 0), right: Math.min(bounds.right, pageRight()) };
  const wanted = card.getBoundingClientRect().width;
  // A line of words is where its words are drawn, not its box, as wide as
  // the tab: the prepared encounters' notes at the Turns tab's foot reached
  // the bottom right corner where no word of theirs was, and the card went
  // to the top right (GM 34 of the temple's play-test of 2026-12-13)
  const wordsOf = (t) => {
    const range = document.createRange();
    range.selectNodeContents(t);
    return [...range.getClientRects()];
  };
  // What is folded away, as the Turns tab's prepared encounters on other
  // maps, is not drawn, though the browser gives it a box below its fold's
  // summary when asked: under the bottom right at the temple, it sent the
  // card to the top right (GM 34)
  const folded = (t) => t.closest("details:not([open]) > :not(summary)") != null;
  const blocks = [...tab.querySelectorAll(".party-card, button, a[href], input, select, textarea, summary, .sheet-value, .sheet-row, td, th, dd, li > span, p")]
    .filter((t) => !folded(t))
    .flatMap((t) => (t.matches("summary, dd, li > span, p") ? wordsOf(t) : [t.getBoundingClientRect()]))
    .filter((r) => r.width > 0 && r.height > 0);
  // What the card must not cover: the tab's cards, buttons and fields, and
  // the words and figures the GM reads, as a treasure's gold. A card which
  // is too wide or too tall for any corner is made narrower, as far as
  // 18rem, until one corner is clear
  const place = (shrink) => {
    card.style.width = shrink === 1 ? "" : `${Math.floor(wanted * shrink)}px`;
    const here = card.getBoundingClientRect();
    const { width, height } = here;
    const corners = {
      "bottom-right": here,
      "bottom-left": { left: view.left + gap, top: view.bottom - height - gap },
      "top-right": { left: view.right - width - gap, top: view.top + gap },
      "top-left": { left: view.left + gap, top: view.top + gap },
    };
    // Or against the right edge, below any of the tab's cards or lines, where room is left there
    const tops = [...new Set(blocks.map((r) => Math.ceil(r.bottom) + gap))].sort((x, y) => x - y);
    for (const top of tops) {
      if (top > view.top + gap && top + height <= view.bottom - gap) {
        corners[`right-${top}`] = { left: view.right - width - gap, top };
      }
    }
    const under = (c) => blocks.filter((r) => r.left < c.left + width && r.right > c.left && r.top < c.top + height && r.bottom > c.top).length;
    const names = Object.keys(corners);
    const sticky = corners[session.noticesAt] && under(corners[session.noticesAt]) === 0 ? session.noticesAt : null;
    const chosen = sticky ?? names.find((n) => under(corners[n]) === 0) ?? null;
    return { corners, chosen, least: names.reduce((x, y) => (under(corners[y]) < under(corners[x]) ? y : x)), width };
  };
  const smallest = Math.min(1, (18 * parseFloat(getComputedStyle(document.documentElement).fontSize)) / wanted);
  let found = null;
  for (const shrink of [1, 0.85, 0.7, 0.55, smallest]) {
    found = place(Math.max(shrink, smallest));
    if (found.chosen) {
      break;
    }
  }
  if (!found.chosen) {
    found = place(1);
  }
  const { corners } = found;
  const chosen = found.chosen ?? found.least;
  session.noticesAt = chosen;
  if (chosen !== "bottom-right") {
    const at = corners[chosen];
    card.style.top = `${at.top}px`;
    card.style.left = `${at.left}px`;
    card.style.right = "auto";
    card.style.bottom = "auto";
  }
}

// A page scrolls under the card of what waits, which is then kept off what
// has come under it, or where the map in sight now is
window.addEventListener("scroll", () => {
  if (keepingOff || !app.querySelector(".notices")) {
    return;
  }
  keepingOff = true;
  requestAnimationFrame(() => {
    keepingOff = false;
    keepNoticesOffTokens();
    liftMapControls();
  });
}, { passive: true });
window.addEventListener("resize", () => keepNoticesOffTokens());

// The header and the dock are drawn for a narrow screen, or not
onNarrowChange(render);
