// Dialogs: showing one, the sheet, looking around, and the Log and Timeline.
import { act, refresh, take } from "./actions.js";
import { accepted, ask, button, dialog, el, holdPage, live, named, session, setLive } from "./app.js";
import { askDialog, secretBox } from "./asks.js";
import { Creation } from "./creation.js";
import { DicePanel } from "./dice.js";
import { paramField, sent, stays, wanting } from "./entities.js";
import { closeWhys, whyBoxView, whyButton } from "./explain.js";
import { begin, holdOrBegin } from "./measure.js";
import { people } from "./people.js";
import { render, viewPanels } from "./play.js";
import { Media } from "./media.js";
import { Sheet } from "./sheet.js";
import { account } from "./signin.js";
import { openWindow } from "./windows.js";
import { info, problem, request } from "./world.js";
import { Dom, Fragment, h, hbutton, hnamed, nodes, render as paint } from "./vdom.js";
import { possessive } from "./words.js";

/** Closes the dialog, then does what comes next, once its close has been
 * heard: a dialog shown next is not then taken to have closed. */
export function closeThen(then) {
  if (!dialog.open) {
    return then();
  }
  dialog.addEventListener("close", () => then(), { once: true });
  dialog.close();
}

/** Which dialog is drawn: a new `show` is a new one, so what a dialog kept,
 * a sheet's page or what was typed, is not carried to the next, while
 * reading the same one again keeps it. */
let shown = 0;

/** What a dialog holds, drawn in its body by Preact. A part may be a
 * description, or an element made by `el`, which goes in by `Dom`; one left
 * out is null or undefined. */
function drawBody(parts) {
  const holder = document.getElementById("dialog-body");
  paint(
    h(
      Fragment,
      { key: shown },
      ...parts.filter((p) => p != null).map((p) => (p instanceof Node ? h(Dom, { node: p }) : p)),
    ),
    holder,
  );
}

/** Shows a dialog: its parts are descriptions or elements. */
export function show(title, ...body) {
  setLive(null);
  document.getElementById("dialog-title").textContent = title;
  // What was there, drawn by Preact or put there by hand, goes
  const holder = document.getElementById("dialog-body");
  paint(null, holder);
  holder.replaceChildren();
  shown++;
  drawBody(body);
  if (!dialog.open) {
    holdPage();
    dialog.showModal();
  }
}

/** Puts focus on the first field of the dialog shown, so what is typed goes
 * there, as it does where a command is chosen for one creature. A dialog
 * which opens on a picker, or a form, is given it, as native focus lands on
 * nothing in it, and one of buttons or boxes to tick, shown after another in
 * the same dialog. */
export function focusFirst() {
  const body = document.getElementById("dialog-body");
  // A field to type in, else a box to tick or a button to press, as a choice
  // of a few is
  (body?.querySelector("input:not([type=hidden]):not([type=checkbox]):not([type=radio]), select, textarea")
    ?? body?.querySelector("input:not([type=hidden]):not(:disabled), button:not(:disabled)"))
    ?.focus();
}

/** Shows a dialog read from the world, which follows it while it is open.
 * `read` gives descriptions. `title` is the words, or a function which gives
 * them once the reading is done, as a sheet is named by whose it is. */
export async function showLive(title, read) {
  // A dialog read from the world: a wait of its own, unless it is part of
  // one, as a sheet opened is
  const done = holdOrBegin("dialog");
  try {
    const body = await read();
    show(titled(title), ...body);
    setLive({ title, read });
  } finally {
    done();
  }
}

/** A live dialog's title, which may be worked out from what was read. */
function titled(title) {
  return typeof title === "function" ? title() : title;
}

/** Reads the open dialog again, if it follows the world. It is drawn again
 *  as it is, so where it was scrolled to, the focus and what is typed stay
 *  with the elements Preact keeps. */
export async function rereadDialog() {
  const reading = live;
  if (!reading || !dialog.open) {
    return;
  }
  const body = await reading.read().catch(() => null);
  if (body && live === reading && dialog.open) {
    drawBody(body);
    // A sheet renamed has its new name at the top
    document.getElementById("dialog-title").textContent = titled(reading.title);
  }
}

export function hlines(texts) {
  return h("div", { className: "lines" }, ...texts.map((t, i) => h("p", { key: i }, t)));
}

/** `hlines`, as an element, for a part drawn by `el`. */
export function lines(texts) {
  return nodes(hlines(texts))[0];
}

/** "1st", "2nd", "3rd", "4th" and so on. */
export function ordinal(n) {
  const tens = n % 100;
  const suffix = tens >= 11 && tens <= 13 ? "th" : ({ 1: "st", 2: "nd", 3: "rd" }[n % 10] ?? "th");
  return `${n}${suffix}`;
}

/**
 * A character's levels (see Advancement in docs/engine/characters.md): each gained, by its class, with
 * Revise, and Take back on the last; and Gain a level, if one is due.
 * `path` is where its changes start, and `start` opens the draft a POST
 * there gives.
 */
export function levelsPart(name, levels, due, path, start) {
  // Each is said by the level it reached, as the sheet says it: a character
  // made is at level 1, so the first level gained is its level 2, and the
  // count of the gains is not read as the level (see Your characters in
  // PAGE.md). The API's `{level}` is the gain's count, from 1
  const rows = levels.map((cls, i) =>
    el(
      "p",
      { className: "level" },
      `Level ${i + 2}${cls ? `: ${cls}` : ""} `,
      named(button("Revise", () => start(`${path}/levels/${i + 1}/edit`)), `Revise ${possessive(name)} level ${i + 2}`),
      i === levels.length - 1
        ? named(button("Take back", () => start(`${path}/levels/take-back`)), `Take back ${possessive(name)} last level`)
        : null,
    )
  );
  return [
    ...rows,
    due
      ? named(button("Gain a level", () => start(`${path}/advance`)), `Gain a level for ${name}`)
      : el("p", { className: "hint" }, "No level is due yet: the GM says when one is."),
  ];
}

/** Starts the level due to the player's own seat, from the banner. */
export async function gainLevel() {
  try {
    // The seat is in the summary, so the others are not read
    const key = session.gm ? null : session.summary.seat;
    if (!key) {
      return;
    }
    const draft = await request(`/seats/${encodeURIComponent(key)}/advance`, { method: "POST" });
    Creation.open(draft.id);
  } catch (e) {
    problem(e.message);
  }
}

/** What a player with a library character here can take back, if any. */
async function takeBackPart() {
  if (!account || session.token || session.gm) {
    return [];
  }
  // Their seat is in the summary, so nobody's is looked for among them all
  const key = session.summary.seat;
  const seat = key ? (await request("/seats")).find((s) => s.character === key) : null;
  if (!seat) {
    return [];
  }
  const path = `/seats/${encodeURIComponent(seat.character)}/take-back`;
  const back = await request(path).catch((e) => {
    if (e.status === 404) {
      return null;
    }
    throw e;
  });
  if (!back) {
    return [];
  }
  const leaving = back.left_behind.length > 0
    ? [el("h4", {}, "Left behind in the world"), lines(back.left_behind)]
    : [];
  const ending = back.ending.length > 0
    ? [el("h4", {}, "Ending first, which may change what goes back"), lines(back.ending)]
    : [];
  const edit = button("Edit", async () => {
    try {
      const draft = await request(`/seats/${encodeURIComponent(seat.character)}/edit`, { method: "POST" });
      dialog.close();
      Creation.open(draft.id);
    } catch (e) {
      info(e.message);
    }
  });
  const changing = async (path) => {
    try {
      const draft = await request(path, { method: "POST" });
      dialog.close();
      Creation.open(draft.id);
    } catch (e) {
      info(e.message);
    }
  };
  const levels = seat.advances
    ? [
      el("h4", {}, "Levels"),
      seat.level_due ? el("p", { className: "due" }, "A level is due.") : null,
      ...(seat.errors ?? []).map((e) => el("p", { className: "error" }, `A mistake in the game's rules: ${e}`)),
      ...levelsPart(back.name, seat.levels ?? [], seat.level_due, `/seats/${encodeURIComponent(seat.character)}`, changing),
    ]
    : [];
  // What the world's rules now offer this character, or ask of it: nothing
  // it chose is taken away (see Characters made before the rules changed in
  // docs/page/editing-a-character.md)
  const rules = (back.house_rules ?? []).length > 0
    ? [
      el("h4", {}, "House rules"),
      el("div", { className: "house-rules-reach" }, lines(back.house_rules)),
      el("p", { className: "hint" }, "Nothing you chose has been taken away. Edit opens the maker under these rules, where you can choose what is new."),
    ]
    : [];
  return [
    ...rules,
    ...levels,
    ...ending,
    ...leaving,
    el("div", { className: "buttons" }, edit, button("Take back", () => takeBack(back, path))),
  ];
}

async function takeBack(back, path) {
  if (!(await ask(`Take ${back.name} back to your library? They stay in this world's story, and you give up the seat.`, "Take them back", "Stay in the seat"))) {
    return;
  }
  try {
    accepted(await request(path, { method: "POST", body: {} }));
    dialog.close();
    info(`${back.name} is back in your library.`);
    session.summary = await request("");
    await refresh();
    if (session?.summary.player == null) {
      await people();
    }
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

export async function sheet() {
  const done = begin("sheet");
  // Whose it is, from what was read: the sheet's own title is the dialog's
  let whose = null;
  try {
    await showLive(() => (whose ? `${possessive(whose)} sheet` : "Character sheet"), async () => [
      // On a computer, the sheet can have a window of its own (see A
      // player's windows in docs/page/playing.md).
      session.window ? null : hnamed(
        hbutton("Open in a window", () => {
          dialog.close();
          openWindow("sheet");
        }, "small panel-out"),
        "Open Sheet in a window",
      ),
      ...(await viewOrSheet(await request("/views/character_sheet"), (model) => {
        whose = model.title;
      })),
      ...(await takeBackPart()),
    ].filter(Boolean));
  } catch (e) {
    problem(e.message);
    render();
  }
  done();
}

export async function lookAt(entity) {
  const done = begin("sheet");
  try {
    await showLive(entity.name, async () => viewOrSheet(await request(`/look/${entity.id}`)));
  } catch (e) {
    problem(e.message);
    render();
  }
  done();
}

/** A view's panels, or the sheet it shows (see Sheets in docs/dsl/sheets.md), on the page last
 * opened. */
async function viewOrSheet(view, onModel = () => {}) {
  if (!view.sheet) {
    dialog.classList.remove("with-sheet");
    return viewPanels(view);
  }
  const model = await sheetOn(view.sheet);
  onModel(model);
  dialog.classList.add("with-sheet");
  return [Sheet.draw(model, { ...sheetContext(), printable: true })];
}

/** A sheet on the page last opened. */
async function sheetOn(model) {
  const was = Sheet.remembered(model.sheet, model.subject);
  if (was && was !== model.page && model.pages.some((p) => p.name === was)) {
    return request(`${sheetPath(model)}/${encodeURIComponent(was)}`);
  }
  return model;
}

/** Where a sheet's pages and values are read. */
function sheetPath(model) {
  return `/entities/${model.subject}/sheet/${encodeURIComponent(model.sheet)}`;
}

/** The character's sheet, for its panel in a window of its own: the sheet
 * on the page last opened, or the view's panels where it has none. */
export async function readSheet() {
  const view = await request("/views/character_sheet");
  return { view, model: view.sheet ? await sheetOn(view.sheet) : null };
}

/** What the sheet in its panel can kind: as in the dialog, but a page opened
 * is kept, so drawing the panel again stays on it, and an action is taken
 * where the sheet is. */
export function panelSheetContext(read) {
  return {
    ...sheetContext(),
    printable: true,
    page: async (name) => {
      const model = await request(`${sheetPath(read.model)}/${encodeURIComponent(name)}`);
      read.model = model;
      return model;
    },
    act: (option) => take(option),
  };
}

/** What a sheet on the page can kind: read its pages, explain its values, take
 * actions and write notes. */
export function sheetContext() {
  return {
    page: (name, m) => request(`${sheetPath(m)}/${encodeURIComponent(name)}`),
    ask: (cell, m) =>
      cell.attribute
        ? request(`/entities/${cell.entity}/explain/${encodeURIComponent(cell.attribute)}`)
        : request(`${sheetPath(m)}/explain/${cell.path.split("/").map(encodeURIComponent).join("/")}`),
    why: { button: whyButton, box: whyBoxView, close: closeWhys },
    art: (image) => `art/${encodeURIComponent(session.summary.system)}/${encodeURIComponent(image)}`,
    act: session && !session.gm ? (option) => {
      dialog.close();
      take(option);
    } : null,
    write: async (attribute, text, m) => {
      accepted(await request(`/entities/${m.subject}/attributes/${encodeURIComponent(attribute)}`, {
        method: "PUT",
        body: { value: text },
      }));
    },
    head: sheetHead,
    detail: (sheetName, entity) => request(`/entities/${entity}/sheet/${encodeURIComponent(sheetName)}`),
    gives: (entity) => request(`/entities/${entity}/gives`),
    command: session?.gm ? sheetCommand : null,
    // A bar a sheet says `bands = true` of is a traffic light for the GM, in
    // Chosen's sheet and an open sheet as in the forms of a line, so the
    // two bars of one number agree
    bands: session?.gm === true,
    gmAsk: session?.gm ? (offer, subject, label, title) => askDialog(`${label}: ${title}`, [offer], [subject]) : null,
  };
}

/** What sits beside a sheet's title: its subject's portrait, if it has one,
 * and Portrait... for whoever may set it, its player or the GM (see A
 * character's portrait in PAGE.md). */
function sheetHead(model) {
  const portrait = Media.portraitOf(model.subject, "sheet-portrait");
  const mine = session.summary.player === model.subject;
  const may = session.gm || mine;
  if (!portrait && !may) {
    return null;
  }
  // Back to this sheet once chosen, unless it is a window's panel
  const back = session.window
    ? null
    : () => (mine ? sheet() : lookAt({ id: model.subject, name: model.title }));
  return h(
    "div",
    { className: "sheet-portrait-box" },
    portrait,
    may ? hbutton("Portrait...", () => Media.choosePortrait(model.subject, model.title, back), "small") : null,
    // A scenario's own character is its player's to rename, as the GM may
    // any (see Choosing who to play in PAGE.md)
    mine && !session.gm ? hnamed(hbutton("Rename...", () => renameMine(model.subject, model.title, back), "small"), `Rename ${model.title}`) : null,
  );
}

/** The player names the character their seat plays: a `renamed` entry by
 * them, which the GM can rename again (see Rename an entity in ENGINE.md). */
function renameMine(subject, title, back) {
  const name = el("input", { required: true, value: title, maxLength: 100, "aria-label": "Name" });
  const said = el("p", { className: "said error", role: "alert" });
  show(
    `Rename ${title}`,
    el(
      "form",
      {
        className: "edit",
        onsubmit: async (event) => {
          event.preventDefault();
          said.textContent = "";
          try {
            // Refused, it says why, and the name stays to put right
            accepted(await request(`/entities/${subject}/name`, { method: "PUT", body: { name: name.value } }));
            session.summary = await request("");
            await refresh();
            if (back) {
              await back();
            } else {
              dialog.close();
            }
          } catch (e) {
            said.textContent = e.message;
          }
        },
      },
      el("p", { className: "hint" }, "Your name for your character: everyone at the table reads it, on the Timeline as yours. What the rules read of it stays as the scenario made it."),
      el("label", {}, "Name ", name),
      said,
      el("button", { type: "submit", className: "main" }, "Rename"),
    ),
  );
  name.focus();
  name.select();
}

/** A dialog which asks for `params`, and sends them as `main` is pressed:
 * `send` is given the values by name. It stays open, with what was typed and
 * why, if one is missing or what was sent is refused. `more` goes with the
 * fields, and `above` and `below` are what the form says around them. */
export function askValues(title, { table, params, more = [], above = null, below = null, main, send }) {
  const made = params.map((p) => paramField(table, p));
  const said = el("p", { className: "said error", role: "alert" });
  const fields = el("div", {}, ...made.map((m) => m.control), ...more);
  show(
    title,
    el(
      "form",
      {
        className: "edit",
        onsubmit: (event) => {
          event.preventDefault();
          if (wanting(made, said, fields)) {
            return;
          }
          const values = Object.fromEntries(params.map((p, i) => [p.name, made[i].read()]));
          act(async () => {
            const answer = await sent(send(values));
            if (!stays(answer, said, fields)) {
              dialog.close();
            }
            return answer;
          });
        },
      },
      above,
      fields,
      below,
      el("button", { type: "submit", className: "main" }, main),
    ),
  );
}

/** A GM's command from a sheet, on its subject alone. Its params, the
 * sheet's defaults filled in, are asked in a dialog, so a notice redrawing
 * the screen cannot lose what the GM types (see Sheets in
 * DSL.md). */
function sheetCommand(offer, subject, label, title) {
  const secret = el("input", { type: "checkbox" });
  askValues(`${label}: ${title}`, {
    table: session.table,
    params: offer.params,
    below: secretBox(secret),
    main: label,
    send: (values) =>
      request("/commands", {
        method: "POST",
        body: { command: offer.command, on: [subject], values, secret: secret.checked },
      }),
  });
}

export async function lookAround() {
  try {
    const { entities } = await request("/nearby");
    if (entities.length === 0) {
      problem("There is nothing here to look at.");
      return render();
    }
    show(
      "Look at what?",
      h(
        "div",
        { className: "choices" },
        ...entities.map((e) => hbutton(`${e.name} (${e.whereabouts})`, () => lookAt(e))),
      ),
    );
  } catch (e) {
    problem(e.message);
    render();
  }
}

export async function wholeLog() {
  try {
    // A page of entries at a time, as the Timeline is read
    const lines = [];
    let after = 0;
    while (after != null) {
      const page = await request(`/log?after=${after}&limit=1000`);
      lines.push(...page.lines);
      after = page.next;
    }
    show("Event Log", hlines(lines));
  } catch (e) {
    problem(e.message);
    render();
  }
}

/** The Timeline, the GM's, which follows play while it is open: what comes
 * is read from the last entry shown, and shown at the foot. A reader at the
 * foot is carried down with it; one who has scrolled up is not moved, and
 * is told how many are new, with a way down. To the end goes down at any
 * time (see The Timeline in PAGE.md). */
export async function timeline() {
  const entries = [];
  // How many came while the reader was above the foot, and not yet read
  let unread = 0;
  let opened = false;
  // Whether the program's own record is shown: every entry, in its words
  let everything = false;
  const readNew = async () => {
    let after = entries.at(-1)?.id ?? 0;
    while (after != null) {
      const page = await request(`/timeline?after=${after}&limit=1000`);
      entries.push(...page.entries);
      after = page.next;
    }
  };
  // The dialog's body scrolls, under its title bar, not the dialog itself
  // (see Dialogs in PAGE.md)
  const body = () => document.getElementById("dialog-body");
  const atEnd = () => body().scrollTop + body().clientHeight >= body().scrollHeight - TIMELINE_SLACK;
  const toEnd = () => {
    body().scrollTop = body().scrollHeight;
    if (unread > 0) {
      unread = 0;
      return rereadDialog();
    }
  };
  const read = async () => {
    const before = entries.length;
    await readNew();
    const added = entries.length - before;
    // Only a Timeline already shown has a reader to keep still
    const following = !opened || atEnd();
    if (opened && added > 0) {
      if (following) {
        requestAnimationFrame(toEnd);
      } else {
        unread += added;
      }
    }
    opened = true;
    // What happened, as the table says it. What changes nothing the table
    // would name is folded, and shown on asking, as nothing may be lost.
    const quiet = entries.filter((entry) => entry.quiet).length;
    const shown = everything ? entries : entries.filter((entry) => !entry.quiet);
    // Only the latest roll can be decided (see Deciding a roll in PAGE.md)
    const latestRoll = entries.findLast((entry) => entry.kind === "roll")?.id;
    return [
      h(
        "div",
        { className: "timeline-bar" },
        hbutton("To the end", toEnd, "small"),
        quiet > 0
          ? hbutton(
              everything ? "Show what happened" : `Show everything (${quiet} more)`,
              () => {
                everything = !everything;
                return rereadDialog();
              },
              "small",
            )
          : null,
        unread > 0 ? h("span", { className: "timeline-new", role: "status" }, `${unread} new ${unread === 1 ? "entry" : "entries"} below`) : null,
      ),
      h(
        "div",
        { className: "lines" },
        // A roll which threw dice has the chances of its dice (see The dice
        // pool builder in MVP44.md).
        ...shown.map((entry) => h(
          "p",
          { key: entry.id, className: entry.quiet ? "quiet" : null },
          everything ? entry.text : (entry.words ?? entry.text),
          entry.chances
            ? hnamed(hbutton("Chances", () => DicePanel.rollChances(entry.id, timeline), "small"), `Chances of entry ${entry.id}`)
            : null,
          entry.id === latestRoll
            ? hnamed(hbutton("Decide", () => decideRoll(entry.id, timeline), "small"), `Decide the roll of entry ${entry.id}`)
            : null,
        )),
      ),
    ];
  };
  try {
    await showLive("Timeline", read);
    // The reader who reaches the foot has read what was new
    const reading = live;
    const onScroll = () => {
      if (live !== reading) {
        dialog.removeEventListener("scroll", onScroll);
      } else if (unread > 0 && atEnd()) {
        unread = 0;
        rereadDialog();
      }
    };
    dialog.addEventListener("scroll", onScroll);
  } catch (e) {
    problem(e.message);
    render();
  }
}

/** The GM decides how the roll at Timeline entry `id`, the latest, came
 * out: success or failure, or a grade where the game grades it. Its tick is
 * undone and the action taken again with it (see Deciding a roll in
 * docs/engine/gm.md). `back` is where it was opened from. */
async function decideRoll(id, back) {
  let offer;
  try {
    offer = await request(`/rolls/${id}/decide`);
  } catch (e) {
    problem(e.message);
    return render();
  }
  const to = back ? [button("Back to the Timeline", back, "small")] : [];
  if (!offer.can) {
    show("Decide the roll", ...to, el("p", {}, offer.why));
    return;
  }
  const decide = (body) => {
    dialog.close();
    return act(() => request(`/rolls/${id}/decide`, { method: "POST", body }));
  };
  const choices = offer.grades.length
    ? offer.grades.map((g) => button(g.label, () => decide({ grade: g.grade }), "small"))
    : [button("Make it a success", () => decide({ succeeded: true }), "small"), button("Make it a failure", () => decide({ succeeded: false }), "small")];
  show(
    "Decide the roll",
    ...to,
    el("p", {}, "The roll's dice stay as they were thrown. The action is undone, and taken again with the outcome you choose, and the rules go on from it. What came after it is undone too."),
    el("div", { className: "buttons" }, ...choices),
  );
}

/** How far from the foot a reader may be, in pixels, and be at it. */
const TIMELINE_SLACK = 24;

document.getElementById("dialog-close").onclick = () => dialog.close();
