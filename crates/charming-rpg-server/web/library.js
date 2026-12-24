// The first screen and the library: signing in or joining, a player's and a GM's start,
// their worlds and characters, new worlds, and the workshop's designs.
import { endScenario, refresh } from "./actions.js";
import { api, apiAll, lockedTo, joinShelves, app, ask, button, tellApart, byInvitation, canSignIn, worldTokens, dialog, el, helpLink, kindTag, named, readAgainWhenBack, session, setSession, tell, trying, waysIn } from "./app.js";
import { Creation } from "./creation.js";
import { levelsPart, show } from "./dialogs.js";
import { closeWhys, whyBoxView, whyButton } from "./explain.js";
import { GmPage } from "./gm.js";
import { GraphView } from "./graph.js";
import { showKeys } from "./keys.js";
import { Media } from "./media.js";
import { removalControls } from "./removal.js";
import { render } from "./play.js";
import { Sheet } from "./sheet.js";
import { account, forgetAccount, signIn, signOut } from "./signin.js";
import { plainProse, proseNodes } from "./prose.js";
import { nodes } from "./vdom.js";
import { UsersPage } from "./users.js";
import { WelcomePage } from "./welcome.js";
import { justJoined } from "./seatcards.js";
import { Workshop } from "./workshop.js";
import { aimed } from "./maptriggers.js";
import { triggersInHand } from "./maptoolbar.js";
import { enter, info, request } from "./world.js";
import { possessive } from "./words.js";

// What a world is, said where the word is first met (see Words said where
// they are met in PAGE.md)
const WORLD_WORDS = "A world is one game being played, made from a scenario, the adventure.";

/** The code in an invitation's link, `#join/CODE`, which the address holds, or null. */
export const invitedBy = () => location.hash.match(/^#join\/([\w-]+)$/)?.[1] ?? null;

/** Opened by an invitation's link, signed in: asks, then joins by the code as
 * the first screen's form does. Signed out, the first screen says to sign in,
 * and the address is kept, so signing in comes back here. */
export async function joinByLink(code, problem) {
  const leaveAddress = () => history.replaceState(null, "", location.pathname);
  if (!account) {
    return showStart(problem, "You are invited to a world. Sign in, and you will be asked to join it.");
  }
  leaveAddress();
  const joined = await joinAsked(code);
  if (joined.said) {
    return showStart(joined.said);
  }
  if (joined.declined) {
    return showStart(null, "Not joined. The invitation's code still works, once, until it lapses.");
  }
  try {
    await enterJoined(joined.world, el("p"));
  } catch (e) {
    showStart(sentence(e.message));
  }
}

/** Asks which world a code is to, by its name, and whether to join it, as an
 * invitation's link does and the code typed in does too (see Invitations in
 * docs/server/roles.md). Gives `{ world }` once joined, `{ declined }` if the one asked
 * said no, or `{ said }` for a code which would not join, in words. */
async function joinAsked(code) {
  // Which world, by its name, before it is joined; a code which would not
  // join says so now
  let invited;
  try {
    invited = await api("/join/check", null, { method: "POST", body: { code } });
  } catch (e) {
    return { said: sentence(e.message) };
  }
  // The character it is for, if it names one: "as a player, to play Wren"
  const as = invited.role === "gm" ? "as a GM" : `as a player${invited.seat_name ? `, to play ${invited.seat_name}` : ""}`;
  if (!(await ask(`You have an invitation to ${invited.name}, ${as}. Join it?`, `Join ${invited.name}`, "Not now", { title: "Invitation" }))) {
    return { declined: true };
  }
  try {
    const joined = await api("/join", null, { method: "POST", body: { code } });
    return { world: joined.world };
  } catch (e) {
    return { said: sentence(e.message) };
  }
}

/** Opens a world just joined: an invitation used shows who to play as cards
 * (see Choosing who to play in PAGE.md). */
async function enterJoined(world, said) {
  justJoined(world);
  await enter(world, null, said);
}

export function showStart(problem, told) {
  setSession(null);
  // `told` is what was done, e.g. a design removed, which is not a problem
  const said = told ? el("p", { className: "said", role: "status" }, told) : el("p", { className: "said error", role: "alert" }, problem);
  const world = el("input", { required: true, autocomplete: "off", spellcheck: false });
  // An invitation code is shown as it is typed or pasted, to be checked; a
  // world's token stays hidden, as it is the world's for good
  const token = el("input", { required: true, type: account ? "text" : "password", autocomplete: "off", spellcheck: false });
  // What went wrong is said in the form, beside what was typed
  const joinSaid = el("p", { className: "said error", role: "alert" });
  const open = el(
    "form",
    {
      className: "join",
      onsubmit: async (event) => {
        event.preventDefault();
        joinSaid.textContent = "";
        const [id, given] = [world.value.trim(), token.value.trim()];
        if (!account) {
          return enter(id, given, joinSaid);
        }
        // The world is named and asked about first, as a link's is
        const joined = await joinAsked(given);
        if (joined.said) {
          joinSaid.textContent = joined.said;
        } else if (joined.declined) {
          joinSaid.textContent = "Not joined. The code still works, once, until it lapses.";
        } else {
          await enterJoined(joined.world, joinSaid);
        }
      },
    },
    el("h2", {}, account ? "Join a world" : "Open a world"),
    account ? el("p", { className: "hint" }, "Your GM makes you an invitation code in their world, and gives it to you.") : null,
    account ? null : el("label", {}, "World", world),
    el("label", {}, account ? "Invitation code" : "Token", token),
    joinSaid,
    el("button", { type: "submit", className: "main" }, account ? "Join" : "Open"),
  );
  // Making worlds is for the server's GMs (see Operators and GMs in
  // docs/server/signing-in.md), and making scenarios too (see Who may design in MVP44.md)
  const gm = account && account.user.gm !== false;
  app.replaceChildren(
    el(
      "main",
      { className: account ? `start start-wide ${gm ? "start-gm" : "start-player"}` : "start landing" },
      el("h1", {}, "Charming"),
      said,
      // Signed in, Sign out is last in the Tab order, and first by sight
      account ? null : who(said),
      account ? null : el("p", { className: "hint" }, "New to Charming? ", helpLink("start", "What it is, and how it works", "help-words")),
      ...(gm
        ? gmStart(said, open)
        : account
        ? playerStart(said, open)
        : [
            // Someone to sign in has one thing to do. A token still works.
            // Where the server takes no world tokens, there is no such form
            canSignIn
              ? worldTokens
                ? el("details", { className: "panel" }, el("summary", {}, "Have a world token?", el("span", { className: "hint" }, "A code which opens one world without an account.")), open)
                : null
              : open,
            canSignIn ? null : newWorld(said),
            // A scenario's secrets are its GM's: with no one signed in,
            // only the server's token opens its graph
            canSignIn
              ? null
              : el("details", { className: "panel graph-for-operator" }, el("summary", {}, "Have the server's token? A scenario's graph"), graphOf(said)),
          ]),
      account ? who(said) : null,
    ),
  );
}

/**
 * Buttons which each unfold a form below them, one at a time, and fold it
 * again: what a GM makes is asked for, not open all the time. Each item is
 * `{ label, form }`, and `main` for the screen's one filled button, filled
 * while its form is folded. Gives the bar of buttons, the drawer the forms
 * are in, and `open(i)`, which unfolds one.
 */
function drawers(items) {
  const drawer = el("div", { className: "drawer" });
  // The form the page opened of itself, unseen perhaps, below the fold: the
  // first press of its button shows it, as it says, and does not shut it
  let byPage = null;
  const buttons = items.map((item, i) => {
    const b = button(
      item.label,
      () => {
        if (byPage === i) {
          byPage = null;
          drawer.children[i].scrollIntoView?.({ block: "center" });
          drawer.children[i].querySelector("input, select, textarea")?.focus();
          return;
        }
        byPage = null;
        toggle(i);
      },
      item.main ? "main" : "",
    );
    b.setAttribute("aria-expanded", "false");
    item.form.hidden = true;
    drawer.append(item.form);
    return b;
  });
  // By place, not by the form: a form may put what it made in its place,
  // e.g. New world, the world's tokens
  // Opened by the page, not a click, it does not scroll to its field, as on
  // a phone that took the page half way down
  const toggle = (i, open = buttons[i].getAttribute("aria-expanded") !== "true", scroll = true) => {
    [...drawer.children].forEach((node, j) => {
      const shown = open && i === j;
      node.hidden = !shown;
      buttons[j].setAttribute("aria-expanded", String(shown));
    });
    if (open) {
      drawer.children[i].querySelector("input, select, textarea")?.focus({ preventScroll: !scroll });
    }
  };
  return {
    bar: el("div", { className: "drawer-bar" }, ...buttons),
    drawer,
    open: (i, { scroll = true } = {}) => {
      byPage = scroll ? null : i;
      toggle(i, true, scroll);
    },
    any: () => buttons.some((b) => b.getAttribute("aria-expanded") === "true"),
  };
}

/**
 * A GM's first screen (see The first screen in docs/page/playing.md): what they come for
 * in the wide column, their worlds, with New world and Join a world
 * unfolding above them, their characters, then the Workshop, the characters
 * under it while there is no world; their pictures and sounds on the left of them.
 */
function gmStart(said, join) {
  const made = drawers([
    { label: "New world", form: newWorld(said), main: true },
    { label: "Join a world", form: join },
    { label: "Import…", form: importArchive(said) },
  ]);
  const characters = library(said, { first: false });
  const workshop = workshopOf(said);
  const worlds = yourWorlds(said, {
    tools: [made.bar, made.drawer],
    // Under the Workshop while there is no world, so its New design is in
    // sight for a GM starting out, and under Your worlds once there is one
    // (the worlds are read after the page is drawn, so `main` is there)
    loaded: (list) => (list.length === 0 ? main.append(characters) : main.insertBefore(characters, workshop)),
    // No world yet: said once, in words, the buttons being the way to
    // each. Nothing opens of itself, so the Workshop's New design is in
    // sight too (three reviews found New world, open, pushed it out)
    none: (lead) => {
      lead.replaceChildren(
        el(
          "p",
          {},
          // What a world is, in the same sentence, not a line of its own,
          // which would push New design below a laptop's screen
          el("span", { className: "world-words" }, WORLD_WORDS),
          " None yet. New world starts one from one of this server's scenarios; Join a world takes an invitation code from another GM. To write a scenario of your own, start a New design in the Workshop below.",
        ),
      );
    },
  });
  // New world is a GM's filled button, not Make a character
  const main = el("div", { className: "start-main" }, worlds, characters, workshop);
  return [
    helpCard(true),
    // First in the page, as on the left, so the Tab order follows the eye
    el("div", { className: "start-side" }, account ? Media.librarySection() : null),
    main,
  ];
}

/** Where this browser keeps that the help card was hidden. */
const HELP_CARD = "charming.helpCard";

/**
 * The guides, as a card at the head of the first screen, across it, above
 * Your worlds and Your characters (see Guides in docs/page/module.md): those a GM reads, or a player, each opening in a
 * tab of its own. Hidden, it stays hidden in this browser, and Help beside
 * Sign out still opens them.
 */
function helpCard(gm) {
  const guides = [
    ["start", "What Charming is", "what it is, and what a world, a scenario and a seat are"],
    ["player", "The player's guide", "joining a world, making a character, and playing it"],
    ...(gm
      ? [
          ["gm", "The GM's guide", "running a world: the GM's screen, the map, time and fights"],
          ["design", "Scenario design", "how a scenario is designed, step by step, and written well"],
          ["workshop", "Designing a scenario", "making your own in the workshop, with no programming"],
          ["maps", "Painting maps", "tile sets: grounds and walls on square and hex maps"],
          ["language", "The game definition language", "writing a game system or a scenario as text"],
          ["cookbook", "The cookbook", "recipes to copy and change: an item, a rule, a trap, a deck"],
        ]
      : []),
  ];
  const card = el(
    "section",
    { className: "panel help-card", ariaLabel: "Help", hidden: localStorage.getItem(HELP_CARD) === "hidden" },
    el("h2", { tabIndex: -1 }, "New to Charming?"),
    el("p", {}, "Short guides, each opening in a tab of its own:"),
    el("ul", {}, ...guides.map(([guide, title, what]) => el("li", {}, helpLink(guide, title, "help-words"), ` ${what}`))),
  );
  card.append(
    button("Hide this", () => {
      localStorage.setItem(HELP_CARD, "hidden");
      card.hidden = true;
      // Back to where it comes back from
      document.querySelector(".who .help-button")?.focus();
    }, "small"),
  );
  return card;
}

/** Help beside Sign out: the card again, shown from then on in this
 *  browser, and in sight, with the focus on it. */
function showHelpCard() {
  const card = document.querySelector(".help-card");
  if (!card) {
    return;
  }
  localStorage.removeItem(HELP_CARD);
  card.hidden = false;
  card.scrollIntoView({ block: "nearest" });
  card.querySelector("h2")?.focus();
}

/**
 * A player's first screen (see The first screen in docs/page/playing.md), in the order a
 * player wants it: the worlds they play in, with Join a world at their
 * head, open while they have none, then their characters.
 */
function playerStart(said, join) {
  const joining = drawers([{ label: "Join a world", form: join, main: true }]);
  const worlds = yourWorlds(said, {
    tools: [joining.bar, joining.drawer],
    none: (lead) => {
      lead.replaceChildren(el("p", {}, "None yet. A world is a game your GM runs here. Got an invitation code from your GM? Join their world with it, below."));
      if (!joining.any()) {
        joining.open(0, { scroll: false });
      }
      // The form is open, under its button: its own heading, the same words, is
      // said once more for a screen reader and no longer seen
      joining.drawer.classList.add("opened-by-page");
    },
  });
  return [helpCard(false), el("div", { className: "start-main" }, worlds, library(said, { first: false }), account ? Media.librarySection() : null)];
}

/** A message from the server as a sentence: its first letter a capital,
 * and a full stop at its end. */
export function sentence(text) {
  const said = String(text ?? "").trim();
  if (!said) {
    return said;
  }
  const up = said.charAt(0).toUpperCase() + said.slice(1);
  return /[.!?]$/.test(up) ? up : `${up}.`;
}

/** Who is signed in, or the way to sign in. */
function who(said) {
  if (account) {
    const name = account.user.name || account.user.email || "you";
    // Operator functions, for the server's operators alone (see Operator
    // functions in docs/page/playing.md)
    const users = account.user.admin ? button("Operator functions", () => UsersPage.open()) : null;
    // What a GM owns, and their players (see The GM page in docs/page/playing.md)
    const gm = account.user.gm !== false ? button("GM page", () => GmPage.open("scenarios")) : null;
    const removal = canSignIn ? removalControls() : null;
    return el(
      "p",
      { className: "who" },
      `Signed in as ${name} `,
      gm,
      gm ? " " : null,
      users,
      users ? " " : null,
      // What Charming does for their safety and privacy, to read again (see
      // The first sign-in page in MVP62.md)
      canSignIn ? button("Safety and privacy", () => WelcomePage.open()) : null,
      canSignIn ? " " : null,
      // The keys they sign their tables' agreements with (see Agreements
      // recorded and signed in MVP62.md)
      canSignIn ? button("Your keys", () => showKeys()) : null,
      canSignIn ? " " : null,
      // Asking the operator to remove the account, and where the request
      // is said (see Asking the operator to remove an account in
      // docs/server/signing-in.md)
      removal?.ask ?? null,
      canSignIn ? " " : null,
      button("Sign out", signOut),
      " ",
      button("Help", showHelpCard, "help-button"),
      removal?.status ?? null,
    );
  }
  if (!canSignIn) {
    return null;
  }
  const buttons = waysIn.length
    ? waysIn.map((way, i) =>
        button(`Sign in with ${way.label}`, () => signIn(said, way.id), i === 0 ? "main" : ""),
      )
    : [button("Sign in", () => signIn(said), "main")];
  return el(
    "div",
    { className: "ways-in" },
    ...buttons,
    // Who may sign in, and how a world is joined (see The first screen in
    // docs/page/playing.md): a server's list of emails, or anyone with an account at
    // the providers it names
    whoMaySignIn() ? el("p", { className: "who-may" }, whoMaySignIn()) : null,
    el("p", { className: "joining" }, "A world is joined by an invitation from its GM."),
  );
}

/** Who may sign in here, in a sentence: only those the operator has listed, or
 * anyone with an account at one of the providers offered. */
function whoMaySignIn() {
  if (byInvitation) {
    return "By invitation only. Ask whoever runs this server to add your email.";
  }
  const named = waysIn.filter((way) => way.id !== "local").map((way) => way.label);
  // Email, Dex's own passwords, is for the accounts the operator made, not
  // anyone's: said beside the providers, so it is not taken for one of them
  const email = waysIn.find((way) => way.id === "local")?.label;
  const mine = email ? `${email} is for accounts whoever runs this server has made.` : "";
  const keeps = "Charming keeps your name and email, and no password.";
  if (named.length === 0) {
    return mine ? `${mine} ${keeps}` : "";
  }
  const list = named.length > 1 ? `${named.slice(0, -1).join(", ")} or ${named[named.length - 1]}` : named[0];
  return [`Anyone with a ${list} account may sign in.`, mine, keeps].filter(Boolean).join(" ");
}

/** The worlds the signed-in user belongs to, a row each, with Open. A
 * GM's has `tools` above the list, and `none` says what to do with none,
 * above them. */
/** Removes a world its GM has listed, asking first, as People does. */
async function removeListed(id, name, row, said) {
  if (!(await ask(`Remove ${name} for good? This cannot be undone. Its whole history goes, and everyone in it loses it. Characters from libraries go back as they were, with nothing from this world.`, "Remove the world", "Keep it", { danger: true }))) {
    return;
  }
  await trying(said, async () => {
    await api(`/worlds/${encodeURIComponent(id)}`, null, { method: "DELETE" });
    row.remove();
    said.textContent = `${name} is removed.`;
  });
}

/** Draws Your worlds again, as a world is made or imported, so it is listed
 * at once (a play-test, 2026-11-30, found it missing until a reload). */
let reloadWorlds = null;
/** The ids of the worlds listed to this user, which a new world's id must not
 * be, and the New world form's reading of them again once they are known. */
let knownWorldIds = new Set();
let worldIdsChanged = null;
// The panel of Your worlds which was drawn last, to read it again as a
// session starts or ends in one, if it is still shown
let worldsPanel = null;

/** A session started or ended in one of the user's worlds: Your worlds, if
 * it is shown, is read again, so it says which are in session (see Told
 * of a session starting in PAGE.md). */
export function worldsChanged() {
  if (worldsPanel?.isConnected) {
    reloadWorlds?.();
  }
}

function yourWorlds(said, { tools = [], none = null, loaded = null } = {}) {
  const lead = el("div", { className: "world-lead" });
  const list = el("div", { className: "world-list" });
  // What a world is, said where the word is first met (see Words said
  // where they are met in PAGE.md)
  const words = el("p", { className: "hint world-words" }, WORLD_WORDS);
  const panel = el("section", { className: "panel worlds" }, el("h2", {}, "Your worlds"), words, lead, ...tools, list);
  worldsPanel = panel;
  const load = () => api("/me").then(
    ({ worlds }) => {
      knownWorldIds = new Set(worlds.map((w) => w.id));
      worldIdsChanged?.();
      loaded?.(worlds);
      if (worlds.length === 0) {
        if (none) {
          none(lead);
          // Said in the lead's own sentence, if it says it
          if (lead.querySelector(".world-words")) {
            words.remove();
          }
        } else {
          list.replaceChildren(el("p", {}, "None yet: join one with an invitation code from its GM."));
        }
        return;
      }
      // Made from says what each world was made from, for every row alike
      const lastPlayed = (ms) => new Date(ms).toLocaleDateString("en-GB", { dateStyle: "medium" });
      list.replaceChildren(
        el(
          "table",
          { className: "world-table" },
          el(
            "thead",
            {},
            el(
              "tr",
              {},
              el("th", {}, "World"),
              el("th", {}, "You are"),
              el("th", {}, "Made from"),
              el("td", {}),
            ),
          ),
          el(
            "tbody",
            {},
            ...worlds.map(({ id, name = id, role, creator, design, scenario, character, last_played, opens, system_name, session: sitting, next_session: next }) => {
              const what = role === "gm" ? "GM" : "player";
              // Named in full for a screen reader, as "old-mill (GM)", and a
              // world made from one of their designs says which (see
              // Play-testing in MVP44.md)
              const open = named(button("Open", () => enter(id, null, said)), `${name} (${what}${design ? `, testing ${design.name}` : ""})`);
              // Its GM removes it from here, even one this version cannot
              // open, as in People (see The first screen in docs/page/playing.md)
              // Only the GM who made it, or the server's operator, removes a
              // world (see Who is who in a world in docs/server/roles.md)
              const removable = role === "gm" && (creator || account.user.admin);
              const remove = removable
                ? named(button("Remove", () => removeListed(id, name, row, said), "small remove"), `Remove ${name}`)
                : null;
              const row = el(
                "tr",
                {},
                // A world is named as its GM named it, and Made from says
                // its scenario
                el(
                  "td",
                  { className: "world-id" },
                  name,
                  // A world in session says so, for whoever opens Charming
                  // after the GM started it (see Attendance
                  // in docs/engine/seats.md)
                  sitting?.open ? el("span", { className: "world-session" }, `Session ${sitting.number} is being played`) : null,
                  // When the group next meets, in its own calendar, opened
                  // with nothing of Charming's passed to it
                  next ? el("a", { className: "world-next", href: next, target: "_blank", rel: "noopener noreferrer", ariaLabel: `Next session of ${name}` }, "Next session") : null,
                  last_played ? el("span", { className: "world-key quiet" }, `Last played ${lastPlayed(last_played)}`) : null,
                  opens === false
                    ? el(
                      "span",
                      { className: "world-broken" },
                      removable
                        ? "This world will not open. Remove it, or ask whoever runs the server."
                        : role === "gm"
                        ? "This world will not open. Tell the GM who made it, or whoever runs the server."
                        : "This world will not open. Tell its GM.",
                    )
                    : null,
                ),
                el("td", {}, role === "gm" ? "GM" : character ? `Player: ${character}` : "Player"),
                el("td", { className: "world-scenario" }, [design ? `Testing ${design.name}` : scenario, system_name ? `on ${system_name}` : null].filter(Boolean).join(", ")),
                // Open at the end of each row, in the same place down the list
                el("td", { className: "world-do" }, open, remove),
              );
              return row;
            }),
          ),
        ),
      );
    },
    (e) => {
      if (e.status === 401) {
        forgetAccount();
        return showStart("Your session has ended. Sign in again.");
      }
      said.textContent = e.message;
    },
  );
  load();
  reloadWorlds = load;
  readAgainWhenBack("worlds", list, load);
  return panel;
}

/** A library character on its game system's sheet, to read: nothing on it
 * can be taken or explained, and nothing the rules read changed, but what
 * its player writes, such as its notes, is written here, as on a world's
 * sheet (see Markdown in notes in docs/page/module.md). */
async function openCharacter(c, system, said) {
  said.textContent = "";
  const at = `/characters/${encodeURIComponent(c.id)}/sheet`;
  try {
    const model = await api(`${at}/-`);
    dialog.classList.add("with-sheet");
    show(
      c.name,
      // In a world, the rest is as it was when it went in
      c.world
        ? el("p", { className: "hint in-world-sheet" }, `${c.name} is in a world: what its player writes here is written there, and the rest is as it was when it went in.`)
        : null,
      ...nodes(Sheet.draw(model, {
        printable: true,
        page: (name) => api(`${at}/${encodeURIComponent(name)}`),
        art: (image) => `art/${encodeURIComponent(system)}/${encodeURIComponent(image)}`,
        write: async (attribute, text) => {
          await api(`/characters/${encodeURIComponent(c.id)}/attributes/${encodeURIComponent(attribute)}`, null, {
            method: "PUT",
            body: { value: text },
          });
        },
      })),
    );
  } catch (e) {
    said.textContent = e.status === 404 ? `${possessive(c.name)} game has no sheet to show.` : e.message;
  }
}

/** A character's Show to my GMs: ticked, the GMs of the worlds its owner
 * plays in see it on their GM page, and read its sheet, in a world or not;
 * nobody else does (see Who can reach a character in docs/server/users.md). */
function showToGms(c, said, told, load) {
  const tick = el("input", { type: "checkbox", checked: c.shown_to_gms === true });
  tick.onchange = async () => {
    said.textContent = "";
    told.textContent = "";
    try {
      await api(`/characters/${encodeURIComponent(c.id)}/shown`, null, { method: "PUT", body: { shown: tick.checked } });
      told.textContent = tick.checked
        ? `The GMs of your worlds now see ${c.name}, and can read its sheet. They cannot change it.`
        : `${c.name} is hidden from your GMs again.`;
    } catch (e) {
      tick.checked = !tick.checked;
      said.textContent = sentence(e.message);
    }
    load();
  };
  tick.setAttribute("aria-label", `Show ${c.name} to my GMs`);
  const label = el("label", { className: "show-to-gms" }, tick, " Show to my GMs");
  label.title = "The GMs of the worlds you play in see it on their GM page, and read its sheet. They cannot change it.";
  return label;
}

/** Words as a list, the last after "and": "notes and backstory". */
function andList(words) {
  return words.length > 1 ? `${words.slice(0, -1).join(", ")} and ${words.at(-1)}` : words[0];
}

/** Saves bytes as a file the browser downloads. */
function saveFile(bytes, name) {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/zip" }));
  const a = el("a", { href: url, download: name });
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** A character's archive, named as the server names it: its name in lower
 * case with _ between words, e.g. sable.charm. */
function archiveName(name) {
  const id = name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
  return `${/^[a-z]/.test(id) ? id : `scenario_${id}`.replace(/_+$/, "")}.charm`;
}

/** Redraws the characters on the page, once the library is drawn. */
let reloadLibrary = null;

/** How many of a game system's characters its shelf shows until Show all is
 * pressed: two rows of three on a large screen, so a long library does not
 * push the Workshop out of sight (see The first screen in docs/page/playing.md). */
const SHELF_FIRST = 6;

/** Where this browser keeps that every shelf is shown whole, as Show all
 * left it, as the help card's Hide this is kept. */
const SHELVES_WHOLE = "charming.shelves";

/** The signed-in user's characters, by game system, with those being made
 * (see Creation in docs/engine/characters.md). They belong to no world, so they stay here whatever happens
 * to a world. */
function library(said, { first = true } = {}) {
  // The character just made is marked, and brought into sight
  const fresh = Creation.takeMade();
  const making = el("div", { className: "making" });
  // What was done to one, such as showing it to the GMs
  const told = el("p", { className: "said", role: "status" });
  const unfinished = el("div", {});
  // Until the library is read, which takes a moment, it says so, as the
  // designs do
  const shelves = el("div", {}, el("p", { className: "hint loading", role: "status", "aria-busy": "true" }, "Loading characters…"));
  // The characters whose levels the reader has opened, kept as the cards are
  // drawn again, as when the window is come back to
  const folds = new Set();
  const load = async () => {
    await trying(said, async () => {
      const [{ systems }, { drafts: every }, { worlds = [] }] = await Promise.all([
        apiAll("/characters", undefined, joinShelves),
        api("/drafts"),
        // A world is named as its GM named it, as Your worlds names it
        api("/me").catch(() => ({})),
      ]);
      const names = new Map(worlds.map((w) => [w.id, w.name ?? w.id]));
      // A design's drafts are its own, in the workshop (see For a design in
      // docs/page/making-a-character.md)
      const all = every.filter((d) => !d.design);
      // An unfinished edit of a library character shows on its card, not as
      // a second character among the unfinished
      const editOf = new Map(all.filter((d) => d.edits).map((d) => [d.edits, d]));
      const drafts = all.filter((d) => !d.edits || !systems.some((s) => s.characters.some((c) => c.id === d.edits)));
      // Each shelf shown as Show all, on any of them, has left them all
      const shows = [];
      shelves.replaceChildren(...systems.map((shelf) => shelfOf({ shelf, shows, fresh, editOf, said, told, load, names, folds })));
      if (systems.length === 0) {
        // Under an unfinished one, "No characters yet" reads as a
        // contradiction (a play-test of a fifth edition game)
        shelves.replaceChildren(el("p", {}, drafts.length
          ? "No finished characters yet: carry on with an unfinished one, or make another here."
          : "No characters yet. A character is who you play: make one here to bring to a world, or when you join one."));
      }
      unfinished.replaceChildren(
        ...(drafts.length
          ? [
              el("h3", {}, "Unfinished"),
              el("p", { className: "shelf-note" }, "Kept as you left them, every choice saved. Carry on takes you back to the furthest step you reached."),
              // A row each, as Your worlds are, not a card
              el("div", { className: "drafts" }, ...drafts.map((d) => unfinishedRow(d, said, load))),
            ]
          : []),
      );
      // Once Unfinished, which is above the shelves, has made its room: before,
      // the card was in sight until it pushed it down to the screen's foot
      shelves.querySelector(".fresh")?.scrollIntoView({ block: "nearest" });
    });
  };
  offerMaking(said, first, making);
  load();
  reloadLibrary = load;
  readAgainWhenBack("characters", shelves, load);
  const news = Creation.takeNews();
  // Said before it is met: what the server keeps of one in no world yet
  const locked = el("p", { className: "hint lock-before-a-world", hidden: true });
  lockedTo().then((most) => {
    if (!most) return;
    locked.textContent = `You can keep ${most} characters, with any you are making, until you join a world: ask your GM for an invitation. No pictures or sounds are kept until then.`;
    locked.hidden = false;
  });
  return el(
    "section",
    { className: "panel characters" },
    el("h2", {}, "Your characters"),
    locked,
    news ? el("p", { className: "said", role: "status" }, news) : null,
    told,
    making,
    el("div", { className: "character-shelves" }, unfinished, shelves),
  );
}

/** One game system's characters, as cards, its first SHELF_FIRST shown and
 * the rest behind Show all, which this browser keeps for every shelf; the
 * shelf with the character just made is whole. */
function shelfOf({ shelf, shows, fresh, editOf, said, told, load, names, folds }) {
  const name = shelf.name ?? shelf.system;
  const cards = shelf.characters.map((c) => characterRow({ c, shelf, fresh, editOf, said, told, load, names, folds }));
  const made = shelf.characters.some((c) => c.id === fresh);
  const toggle = cards.length > SHELF_FIRST && !made
    ? button("", () => {
      if (localStorage.getItem(SHELVES_WHOLE) === "all") {
        localStorage.removeItem(SHELVES_WHOLE);
      } else {
        localStorage.setItem(SHELVES_WHOLE, "all");
      }
      shows.forEach((each) => each());
    }, "small shelf-all")
    : null;
  const show = () => {
    const all = made || localStorage.getItem(SHELVES_WHOLE) === "all";
    cards.forEach((card, i) => {
      card.hidden = !all && i >= SHELF_FIRST;
    });
    if (toggle) {
      toggle.textContent = all ? `Show the first ${SHELF_FIRST}` : `Show all ${cards.length} ${name} characters`;
      toggle.setAttribute("aria-expanded", String(all));
    }
  };
  shows.push(show);
  show();
  return el(
    "div",
    {},
    el("h3", {}, name, el("span", { className: "shelf-count" }, ` (${cards.length})`)),
    el("div", { className: "shelf" }, ...cards),
    toggle,
  );
}

/** One of a shelf's characters: who it is, and what may be done with it, as
 * a card, with its levels folded. */
function characterRow({ c, shelf, fresh, editOf, said, told, load, names, folds }) {
  // Copies of one name are named by what tells them apart, in each button
  // and question
  const label = tellApart(c, shelf.characters);
  // A world by its name, as Your worlds names it
  const world = c.world ? (names.get(c.world) ?? c.world) : null;
  const advancing = c.advances && !c.world;
  const levels = () =>
    levelsPart(c.name, c.levels ?? [], true, `/characters/${c.id}`, async (path) => {
      said.textContent = "";
      await trying(said, async () => {
        const draft = await api(path, null, { method: "POST" });
        Creation.open(draft.id);
      });
    });
  // Each level gained, then Gain a level
  const levelRows = advancing ? levels() : [];
  const gain = levelRows.pop() ?? null;
  // What is said of it, on the card
  const words = () => [
    // Its portrait, if it has one (see A character's portrait in docs/engine/characters.md)
    c.portrait_url ? el("img", { className: "character-portrait", src: c.portrait_url, alt: `${possessive(c.name)} portrait`, loading: "lazy", decoding: "async" }) : null,
    c.name,
    c.id === fresh ? el("span", { className: "new-mark" }, " New") : null,
    // Who it is, as its sheet says, so two of one name
    // can be told apart
    c.summary ? el("span", { className: "summary" }, ` ${c.summary}`) : null,
    world ? el("span", { className: "in-world" }, ` ${c.offered ? "Offered to" : "In"} ${world}`) : null,
    // What it was checked against is the usual case, so the card says only
    // what is not
    c.checked
      ? null
      : el("span", { className: "checked unchecked" }, " Not checked: the game's rules did not make it as it is, so a GM is told so when it is offered to a seat."),
    // Copies of one name, told apart by when each was made
    shelf.characters.filter((o) => o.name === c.name).length > 1 && c.created
      ? el("span", { className: "made" }, ` Made ${new Date(c.created).toISOString().slice(0, 19).replace("T", " ")} UTC`)
      : null,
    // Made with house rules, which a world may not have
    // (see Content Layers in docs/dsl/content-layers.md)
    c.house_rules?.length
      ? el("span", { className: "house-rules" }, ` House rules: ${c.house_rules.map((h) => h.name).join(", ")}`)
      : null,
    // Download takes the library's copy, which a world's play does not change
    c.world && !c.offered
      ? el("span", { className: "in-world-note hint" }, ` Download is the library's copy, as it was before it went into ${world}, not what it has become in play.`)
      : null,
  ];
  const notes = () => [
    editOf.has(c.id)
      ? el("span", { className: "editing-note" }, ` An edit is unfinished${editOf.get(c.id).at ? `, at ${editOf.get(c.id).at}` : ""}: nothing changes until it is applied.`)
      : null,
    c.sent_back && !c.world
      ? el("span", { className: "sent-back" }, ` Sent back by the GM of ${c.sent_back.world}: ${c.sent_back.reason}`)
      : null,
    // What its player writes is written in the world's copy, the one played,
    // from this sheet or there (see Markdown in notes in docs/page/module.md)
    c.world && !c.offered && c.writes?.length
      ? el(
        "span",
        { className: "written-in-world" },
        ` Its ${andList(c.writes.map((w) => w.toLowerCase()))} ${c.writes.length > 1 ? "are" : "is"} written in ${world}, where it is played: from View here, or there; what you write comes back with it. `,
        named(button(`Open ${world}`, () => enter(c.world, null, said), "small"), `Open ${world} to write ${possessive(label)} ${c.writes[0].toLowerCase()}`),
      )
      : null,
  ];
  const card = el(
    "p",
    { className: `who${c.id === fresh ? " fresh" : ""}` },
    el("span", { className: "who-what" }, ...words()),
    el(
      "span",
      { className: "who-acts" },
      c.world && c.offered ? null : named(button("View", () => openCharacter(c, shelf.system, said)), `View ${label}`),
      named(button("Download", async () => {
        said.textContent = "";
        await trying(said, async () => {
          saveFile(await api(`/characters/${encodeURIComponent(c.id)}/download`, null, { binary: true }), archiveName(c.name));
        });
      }), `Download ${label}`),
      c.world || !c.editable || editOf.has(c.id) ? null : named(button("Edit", async () => {
        said.textContent = "";
        await trying(said, async () => {
          const draft = await api(`/characters/${c.id}/edit`, null, { method: "POST" });
          Creation.open(draft.id);
        });
      }), `Edit ${label}`),
      editOf.has(c.id) && editOf.get(c.id).available
        ? named(button("Carry on editing", () => Creation.open(editOf.get(c.id).id)), `Carry on editing ${label}`)
        : null,
      editOf.has(c.id)
        ? named(button("Throw the edit away", async () => {
          if (await ask(`Throw away the unfinished edit of ${label}? ${c.name} stays as it is.`, "Throw the edit away", "Keep it", { danger: true })) {
            await api(`/drafts/${editOf.get(c.id).id}`, null, { method: "DELETE" }).catch(tell(said));
            load();
          }
        }), `Throw away the edit of ${label}`)
        : null,
      c.world ? null : named(button("Remove", async () => {
        if (await ask(`Remove ${label} for good?`, "Remove it", "Keep it", { danger: true })) {
          await api(`/characters/${c.id}`, null, { method: "DELETE" }).catch(tell(said));
          load();
        }
      }, "remove"), `Remove ${label}`),
    ),
    ...notes(),
    // Levels, in the library at the owner's word (see Advancement in
    // docs/engine/characters.md), folded to how many and the last, as a character of many
    // levels made its card, and its row, screens tall
    levelRows.length
      ? levelsFold(c.id, folds, el("summary", {}, `Levels gained (${levelRows.length}) · last: Level ${levelRows.length + 1}: ${c.levels[c.levels.length - 1]}`), el("span", { className: "levels" }, ...levelRows))
      : null,
  );
  card.append(el("span", { className: "card-foot" }, showToGms(c, said, told, load), gain));
  return card;
}

/** A character's levels, folded, and open if the reader opened them and the
 * cards were drawn again since. `folds` holds the ids opened. */
function levelsFold(id, folds, ...parts) {
  const fold = el("details", { className: "levels-fold" }, ...parts);
  fold.open = folds.has(id);
  fold.addEventListener("toggle", () => {
    if (fold.open) {
      folds.add(id);
    } else {
      folds.delete(id);
    }
  });
  return fold;
}

/** One unfinished character, a row: who, in what game and where it was
 * left, and what to do with it. */
function unfinishedRow(d, said, load) {
  return (
    el(
      "p",
      { className: "who" },
      el(
        "span",
        { className: "who-what" },
        el("span", { className: "draft-name" }, d.editing ? `Editing ${d.editing}` : d.character ?? "Unnamed"),
        el("span", { className: "draft-where" }, d.available ? ` ${d.name} · at ${d.at}` : ` ${d.system} is not on this server`),
      ),
      el(
        "span",
        { className: "who-acts" },
        d.available ? button("Carry on", () => Creation.open(d.id)) : null,
        button("Throw away", async () => {
          if (await ask(`Throw away ${d.character ?? "this draft"} for good?`, "Throw it away", "Keep it", { danger: true })) {
            await api(`/drafts/${d.id}`, null, { method: "DELETE" }).catch(tell(said));
            load();
          }
        }),
      ),
    )
  );
}

/**
 * "Take a ready-made one": the party of a scenario on the server, each
 * character a card saying what it is, as its game's card for a character
 * does, to copy into the library as it is (see Ready-made characters in
 * PAGE.md). A player chooses the scenario where there are several.
 */
function takeReady(game, scenarios, said, making, back) {
  const cards = el("ul", { className: "ready-made" });
  const which = el("select", { "aria-label": "Whose characters" }, ...scenarios.map((r) => el("option", { value: r.scenario }, r.name)));
  const draw = () => {
    const party = scenarios.find((r) => r.scenario === which.value);
    cards.replaceChildren(
      ...party.characters.map((c) =>
        el(
          "li",
          { className: "ready-card" },
          el("h3", {}, c.name),
          c.summary ? el("p", { className: "ready-summary" }, c.summary) : null,
          named(button(`Take ${c.name}`, async () => {
            said.textContent = "";
            await trying(said, async () => {
              await api("/ready-made", null, { method: "POST", body: { scenario: party.scenario, seat: c.seat } });
              back();
              reloadLibrary?.();
              said.textContent = `${c.name} is in your library. Change it as you like.`;
            });
          }, "main"), `Take ${c.name} of ${party.name}`),
        ),
      ),
    );
  };
  which.onchange = draw;
  draw();
  making.replaceChildren(
    el("p", {}, `Ready-made ${game.name} characters: take one as it is, and change it later as any of yours.`),
    scenarios.length > 1 ? el("label", {}, "From ", which) : null,
    cards,
    el("div", { className: "buttons" }, button("Cancel", back)),
  );
  making.scrollIntoView({ block: "nearest" });
}

/** The buttons to make a character, or bring one, which fill `making` with the game to choose. */
function offerMaking(said, first, making) {
  // With the house rules ticked, a Content Layer each (see Content Layers in
  // DSL.md)
  const start = (system, picked = () => []) => async () => {
    said.textContent = "";
    await trying(said, async () => {
      const layers = picked();
      const body = layers.length > 0 ? { system, layers } : { system };
      const draft = await api("/drafts", null, { method: "POST", body });
      Creation.open(draft.id);
    });
  };
  const offer = button("Make a character", async () => {
    // Reading the games can take seconds: say so, in place of the buttons
    making.replaceChildren(el("p", { className: "making-loading", role: "status" }, "Loading the games…"));
    const back = () => making.replaceChildren(...[offer, bring].filter(Boolean));
    await trying(said, async () => {
      const [{ systems, layers = [] }, ready] = await Promise.all([api("/content"), api("/ready-made").catch(() => ({ scenarios: [] }))]).catch((e) => {
        back();
        throw e;
      });
      // The parties a game system's scenarios have ready, to take as they are
      const readyOf = (id) => ready.scenarios.filter((r) => r.system === id);
      const games = systems.filter((s) => s.creation && !s.errors);
      // A house rule for any scenario on the game, which the player may tick
      const rulesOf = (id) => layers.filter((l) => l.system === id && !l.scenario && !l.errors);
      if (games.length === 1 && rulesOf(games[0].id).length === 0 && readyOf(games[0].id).length === 0) {
        return start(games[0].id)();
      }
      if (games.length === 0) {
        making.replaceChildren(el("p", {}, "No game on this server has character creation yet."));
        return;
      }
      // Each game by name, with what it is, so a player who knows none of
      // them can choose.
      const card = (g) => {
        const ticks = rulesOf(g.id).map((l) =>
          el("label", {}, el("input", { type: "checkbox", value: l.id }), ` ${l.name ?? l.id}${l.description ? `: ${plainProse(l.description)}` : ""}`),
        );
        const picked = () => ticks.map((t) => t.querySelector("input")).filter((i) => i.checked).map((i) => i.value);
        return el(
          "li",
          { className: "game-choice" },
          el("h3", {}, g.name, kindTag(g) ? el("span", { className: "game-kind" }, kindTag(g)) : null),
          g.description ? el("div", { className: "game-about" }, ...proseNodes(g.description, { fold: true })) : null,
          ticks.length > 0 ? el("fieldset", { className: "house-rules" }, el("legend", {}, "House rules (optional)"), ...ticks) : null,
          button(`Make a ${g.name} character`, start(g.id, picked), "main"),
          readyOf(g.id).length > 0
            ? button(`Take a ready-made ${g.name} one`, () => takeReady(g, readyOf(g.id), said, making, back))
            : null,
        );
      };
      // The games to play first, the small examples and fixtures after, under Examples
      const real = games.filter((g) => !kindTag(g));
      const rest = games.filter((g) => kindTag(g));
      making.replaceChildren(
        el("p", {}, "Which game?"),
        ...(real.length ? [el("ul", { className: "games" }, ...real.map(card))] : []),
        ...(rest.length ? [el("h3", { className: "games-examples" }, "Examples"), el("ul", { className: "games" }, ...rest.map(card))] : []),
        el("div", { className: "buttons" }, button("Cancel", back)),
      );
      // The picker may open below an open form: go to it
      making.scrollIntoView({ block: "nearest" });
    });
  // Filled only where nothing else is: a GM's is New world, a player's Join
  }, first ? "main" : "");
  // A GM's first screen has Import beside New world; a player's is here
  const bring = first
    ? null
    : button("Import a character", () => {
      making.replaceChildren(importArchive(said), el("div", { className: "buttons" }, button("Close", () => making.replaceChildren(...[offer, bring].filter(Boolean)))));
    });
  making.replaceChildren(...[offer, bring].filter(Boolean));
}

/** The form for a new world, filled in from the server's content. */
/**
 * A list of the server's scenarios to choose from, each saying its game
 * system, as "<scenario> · <game system>", with an optional filter by game
 * system. Until the content comes it is disabled and says it is loading;
 * with none, it says so. `changed` is told of each new choice.
 */
function scenarioChooser(changed = () => {}) {
  const system = el("select", {});
  const scenario = el("select", { required: true });
  // What the scenario chosen is, and what it holds, which a table may want
  // to know before playing it (see Content notes in docs/dsl/scenarios.md)
  const about = el("div", { className: "scenario-about", role: "status" });
  // Said when a scenario chosen is not offered any more, as the list is read again
  const gone = el("p", { className: "hint", role: "status" });
  // What the list was made from, so one read again the same is left alone
  let made = "";
  let listed = [];
  let systems = new Map();
  // What each game system is for, as a tag: none for a game to play
  let kindOf = new Map();
  const say = (text) => {
    scenario.replaceChildren(el("option", { value: "" }, text));
    scenario.disabled = true;
    system.disabled = true;
  };
  const show = (quiet = false) => {
    const was = scenario.value;
    const shown = listed.filter((s) => !system.value || s.system === system.value);
    if (shown.length === 0) {
      say(listed.length === 0 ? "This server has no scenarios" : "No scenarios for this game system");
      system.disabled = listed.length === 0;
    } else {
      // Nothing chosen until it is, and each game system's scenarios
      // together, under its name
      // A GM's own, published from the workshop, said to be theirs
      const yours = (s) => (s.design ? " (yours, from the Workshop)" : "");
      const option = (s) => el("option", { value: JSON.stringify([s.system, s.id]) }, `${s.name}${yours(s)} · ${systems.get(s.system) ?? s.system}`);
      const groups = [...new Set(shown.map((s) => s.system))];
      scenario.replaceChildren(
        el("option", { value: "" }, "Choose a scenario…"),
        ...(groups.length > 1
          ? groups.map((g) => el("optgroup", { label: systems.get(g) ?? g }, ...shown.filter((s) => s.system === g).map(option)))
          : shown.map(option)),
      );
      scenario.disabled = false;
      system.disabled = false;
      if (shown.some((s) => JSON.stringify([s.system, s.id]) === was)) {
        scenario.value = was;
      }
    }
    tell();
    if (!quiet) {
      changed();
    }
  };
  const tell = () => {
    const s = listed.find((l) => JSON.stringify([l.system, l.id]) === scenario.value);
    about.replaceChildren(
      ...(s?.description ? [el("div", { className: "hint" }, ...proseNodes(s.description, { fold: true }))] : []),
      ...(s?.content_notes?.length ? [el("p", { className: "content-notes" }, el("strong", {}, "Content notes: "), s.content_notes.join(", "))] : []),
      // The least age it suits, which the world starts with (see Age in MVP62.md)
      ...(s?.min_age ? [el("p", { className: "content-notes" }, el("strong", {}, "For: "), `${s.min_age} and older`)] : []),
    );
  };
  system.onchange = show;
  scenario.onchange = () => {
    tell();
    changed();
  };
  say("Loading scenarios…");
  return {
    fields: [
      el("label", {}, "Game system (optional)", system),
      // Each word said where it is met (see Words said where they are met in PAGE.md)
      el("p", { className: "hint game-system-words" }, "A game system is the rules a game is played by: its dice, its characters, and how a fight goes. Each scenario is written for one."),
      el("label", {}, "Scenario", scenario),
      el("p", { className: "hint scenario-words" }, "A scenario is the adventure the world plays: its places, people, maps and how it can end."),
      about,
      gone,
    ],
    scenario,
    /** A part of the form which holds nothing typed, for it to be read again by. */
    node: about,
    /** The scenario chosen, as the server lists it, or undefined. */
    chosen: () => listed.find((s) => JSON.stringify([s.system, s.id]) === scenario.value),
    /**
     * The list made from `content`. With `again`, it is read again as the
     * window is come back to: the game system and the scenario chosen stay
     * so, if they are still offered, and nothing is drawn if the list is as
     * it was. A scenario no longer offered is said to be.
     */
    fill(content, again = false) {
      const next = JSON.stringify([content.systems, content.scenarios]);
      if (again && next === made) {
        return;
      }
      made = next;
      const [wasSystem, wasScenario] = [system.value, scenario.value];
      const wasChosen = listed.find((l) => JSON.stringify([l.system, l.id]) === wasScenario);
      systems = new Map(content.systems.filter((g) => g.name).map((g) => [g.id, g.name]));
      // By what the list shows, not by id
      // By what the list shows: by game system, then by name
      const by = (id) => systems.get(id) ?? id;
      // The games to play first, then the examples and fixtures, each by name
      kindOf = new Map(content.systems.map((g) => [g.id, kindTag(g)]));
      const real = (id) => (kindOf.get(id) ? 1 : 0);
      listed = content.scenarios
        .filter((s) => s.system)
        .sort((a, b) => real(a.system) - real(b.system) || by(a.system).localeCompare(by(b.system), "en-GB") || a.name.localeCompare(b.name, "en-GB"));
      const used = [...new Set(listed.map((s) => s.system))].sort((a, b) =>
        real(a) - real(b) || (systems.get(a) ?? a).localeCompare(systems.get(b) ?? b, "en-GB"),
      );
      const optionOf = (id) => el("option", { value: id }, systems.get(id) ?? id);
      const games = used.filter((id) => !kindOf.get(id));
      const rest = used.filter((id) => kindOf.get(id));
      system.replaceChildren(
        el("option", { value: "" }, "All game systems"),
        ...(games.length ? [el("optgroup", { label: "Games" }, ...games.map(optionOf))] : []),
        ...(rest.length ? [el("optgroup", { label: "Examples" }, ...rest.map(optionOf))] : []),
      );
      if (!again) {
        gone.textContent = "";
        show();
        return;
      }
      system.value = used.includes(wasSystem) ? wasSystem : "";
      show(true);
      // Chosen still, or not: a choice which has gone is said to have
      const lost = Boolean(wasScenario) && scenario.value !== wasScenario;
      gone.textContent = lost && wasChosen ? `${wasChosen.name} is not offered any more. Choose another scenario.` : "";
      if (lost) {
        changed();
      }
    },
    wait: () => say("Loading scenarios…"),
    failed: () => say("The scenarios could not be listed"),
  };
}

/**
 * Import: an archive chosen, what it says of itself, what it needs and
 * what it would become shown before anything is taken, then taken as the
 * GM chooses (see Archives in docs/server/api-server.md).
 */
function importArchive(said) {
  const file = el("input", { type: "file", accept: ".charm,.zip,application/zip" });
  const shown = el("div", { className: "import-shown", role: "status" });
  const form = el(
    "form",
    { className: "import-archive", onsubmit: (e) => e.preventDefault() },
    el("h2", {}, "Import"),
    el("p", { className: "hint" }, "A scenario, house rules, a character or a world, as an archive from Charming, e.g. the_old_mill.charm. A zipped folder with no manifest goes in through Import a folder, in the Workshop. Nothing is taken until you say."),
    el("label", {}, "Archive", file),
    shown,
  );
  // Nothing is taken until a choice is made, so Cancel only forgets it
  const cancel = () => {
    file.value = "";
    bytes = null;
    shown.replaceChildren();
  };
  let bytes = null;
  /** A world taken in, as a new one, with the id the GM chose. */
  const takeWorld = async (id) => {
    try {
      const made = await api(`/archives?as=world&id=${encodeURIComponent(id)}`, null, { method: "POST", bytes });
      shown.replaceChildren(
        el("p", {}, `Imported as a new world, ${made.id}, which you run. Its seats are free, and its tokens are new.`),
        ...playedBy(made.seats),
        button(`Open ${made.id}`, () => enter(made.id, null, said), "main"),
      );
      file.value = "";
      reloadWorlds?.();
    } catch (e) {
      shown.replaceChildren(el("p", { className: "error" }, e.message));
    }
  };
  const take = async (as) => {
    try {
      const made = await api(`/archives?as=${as}`, null, { method: "POST", bytes });
      if (made.character) {
        const name = made.character.name;
        shown.replaceChildren(
          el("p", {}, `${name} is in your library, under Your characters.`),
          made.checked
            ? el("p", { className: "hint" }, "The game's rules made it again from its choices, and it is checked.")
            : el("p", { className: "error" }, `Not checked: ${made.not_checked}. A GM is told so when it is offered to a seat, and decides.`),
        );
        file.value = "";
        reloadLibrary?.();
        return;
      }
      const name = made.design.name;
      // Given an id of its own where another scenario here had its id
      const renamed = made.renamed
        ? ` Another scenario here went by its id, ${made.renamed.from}, so it goes by ${made.renamed.to}.`
        : "";
      const words = made.published
        ? `Imported and published: New world offers ${name} (yours, from the Workshop).${renamed}`
        : as === "next"
          ? `Imported as the next version of ${name}.`
          : `Imported as a new design, ${name}.`;
      shown.replaceChildren(
        el("p", {}, words),
        button(`Open ${name}`, () => openDesign(made.design.id), "main"),
      );
      file.value = "";
      // Listed in the Workshop at once, as a design made there is
      Workshop.reload();
    } catch (e) {
      shown.replaceChildren(el("p", { className: "error" }, e.message));
    }
  };
  file.onchange = async () => {
    const chosen = file.files[0];
    shown.replaceChildren();
    if (!chosen) {
      return;
    }
    shown.append(el("p", { className: "hint" }, "Reading it…"));
    try {
      bytes = await chosen.arrayBuffer();
      const seen = await api("/archives/look", null, { method: "POST", bytes });
      const [first, ...rest] = seen.words;
      const lines = rest.filter((l) => !l.startsWith("Plays with") && !l.startsWith("With house rules") && !l.startsWith("For the scenario") && !l.startsWith("Needs the "));
      shown.replaceChildren(
        el("p", { className: "import-what" }, first),
        ...lines.map((l) => el("p", { className: "hint" }, l)),
        el("ul", {}, ...seen.needs.map((n) => el("li", { className: n.found ? "" : "error" }, n.said))),
      );
      if (!seen.takes) {
        shown.append(el("p", { className: "error" }, "It cannot be taken until this server has what it needs."));
        return;
      }
      if (seen.becomes.world) {
        const id = el("input", {
          required: true,
          autocomplete: "off",
          spellcheck: false,
          pattern: "[a-z0-9_\\-]{1,64}",
          title: "Lower case letters, digits, _ and -, up to 64 characters",
          value: seen.becomes.id,
        });
        shown.append(
          el("label", {}, "World id", id),
          el("p", { className: "hint" }, "Its tokens, members and invitations stay behind: you are its GM, every seat is free, and you invite its players again."),
          ...playedBy(seen.becomes.seats),
          el("div", { className: "buttons" }, button("As a new world, which you run", () => takeWorld(id.value.trim()), "main"), button("Cancel", cancel)),
        );
        return;
      }
      const choices = el("div", { className: "buttons" });
      if (seen.becomes.character) {
        choices.append(button("Into your library", () => take("character"), "main"), button("Cancel", cancel));
        shown.append(choices);
        return;
      }
      if (seen.becomes.next) {
        choices.append(button(`As the next version of ${seen.becomes.next.name}`, () => take("next"), "main"));
      }
      choices.append(button("As a new design", () => take("new"), seen.becomes.next ? "" : "main"));
      if (seen.becomes.publish) {
        choices.append(button("Import and publish", () => take("publish")));
      }
      choices.append(button("Cancel", cancel));
      // What each does, as the buttons alone do not say
      shown.append(
        choices,
        el("p", { className: "hint" }, seen.becomes.next
          ? "The next version replaces your design's files with these, kept as a new version you can go back from. A new design is a copy of its own. Publishing makes it a scenario New world offers you."
          : "A new design is yours to change in the workshop. Publishing makes it a scenario New world offers you too."),
      );
    } catch (e) {
      shown.replaceChildren(el("p", { className: "error" }, e.message));
    }
  };
  return form;
}

/** Who played each seat of a world taken in, for the GM to invite them again. */
function playedBy(seats) {
  const played = (seats ?? []).filter((s) => s.played_by);
  if (!played.length) {
    return [];
  }
  return [
    el("p", { className: "hint" }, "It was played by:"),
    el("ul", { className: "import-seats" }, ...played.map((s) => el("li", {}, `${s.name}: ${s.played_by}`))),
  ];
}

function newWorld(said) {
  const serverToken = el("input", { type: "password", autocomplete: "off" });
  const id = el("input", {
    required: true,
    autocomplete: "off",
    spellcheck: false,
    pattern: "[a-z0-9_\\-]{1,64}",
    title: "Lower case letters, digits, _ and -, up to 64 characters",
  });
  // Made from the world's name as it is typed, e.g. friday-at-the-burrow,
  // or the scenario's while no name is, e.g. the-crypt, until an id is typed
  let idTyped = false;
  id.oninput = () => {
    idTyped = id.value.trim() !== "";
    idChecked();
  };
  const idFrom = (name) => name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 64);
  // The id made is the first free one, numbered where it is taken by a world
  // of this user's: the-dinner-bell, the-dinner-bell-2. A name with nothing
  // an id may hold, such as one in another alphabet, gives the scenario's
  const freeId = (name) => {
    const base = idFrom(name) || idFrom(choose.chosen()?.name ?? "") || "world";
    let n = 1;
    let free = base;
    while (knownWorldIds.has(free)) {
      n += 1;
      free = `${base.slice(0, 64 - String(n).length - 1)}-${n}`;
    }
    return free;
  };
  // A clash is said before Create, not after, in words beside the id
  const idSaid = el("p", { className: "said error", role: "status" });
  // What the page calls the world, in place of its id (see A world's name in
  // docs/page/world-name.md): the scenario's name where it is left empty
  const title = el("input", { autocomplete: "off", maxLength: 60, placeholder: "The scenario's name" });
  const seed = el("input", { autocomplete: "off", inputMode: "numeric" });
  // Who the creator is in it (see A world with an automatic GM in docs/server/roles.md).
  // The server makes the creator of one with an automatic GM a player; one
  // of the server's GMs, signed in, is asked, the GM chosen to begin with.
  const role = el(
    "select",
    {},
    el("option", { value: "gm" }, "The GM, who runs it and sees its secrets"),
    el("option", { value: "player" }, "A player, who takes a character"),
  );
  const gmSaid = el("p", { className: "hint" });
  const choice = el("label", {}, "You will be", role);
  const showGm = () => {
    const chosen = choose.chosen();
    const auto = chosen?.gm === "auto";
    gmSaid.textContent = auto
      ? "This scenario has an automatic GM, the game's own rules standing in for a person, so you can play in it. Or run it yourself as its GM."
      : "This scenario has a GM, who runs it.";
    role.value = auto && account?.user?.gm === false ? "player" : "gm";
    // Only a world with an automatic GM can be made with no GM: only a GM
    // can invite another (see A world with an automatic GM in docs/server/roles.md).
    choice.hidden = !auto;
  };
  const create = el("button", { type: "submit", className: "main", disabled: true }, "Create");
  const idChecked = () => {
    const taken = knownWorldIds.has(id.value.trim());
    idSaid.textContent = taken ? `You are already in a world with the id ${id.value.trim()}. Choose another id.` : "";
    create.disabled = !choose.chosen() || taken;
  };
  // What the id is made from: the name typed, else the scenario's
  const idSource = () => title.value.trim() || choose.chosen().name;
  worldIdsChanged = () => {
    if (choose.chosen() && !idTyped) {
      id.value = freeId(idSource());
    }
    idChecked();
  };
  title.oninput = worldIdsChanged;
  // House rules: the Content Layers on the chosen scenario's game system,
  // each ticked to use, under the scenario or over it (see Content Layers in
  // DSL.md). One for this scenario alone goes over it
  let layersListed = [];
  const houseRules = el("fieldset", { className: "house-rules", hidden: true });
  const showLayers = () => {
    const chosen = choose.chosen();
    const fit = layersListed.filter(
      (l) => !l.errors && chosen && l.system === chosen.system && (!l.scenario || l.scenario === chosen.id),
    );
    houseRules.hidden = fit.length === 0;
    houseRules.replaceChildren(
      el("legend", {}, "House rules (optional)"),
      el("p", { className: "hint" }, "Changes to the game or the scenario, made by this server's GMs, or by you in the Workshop. Under the scenario, they change the game it is played on; over it, the scenario too."),
      ...fit.map((l) => {
        const use = el("input", { type: "checkbox", value: l.id });
        const where = el(
          "select",
          { hidden: true, ariaLabel: `Where ${l.name ?? l.id} goes` },
          el("option", { value: "under" }, "under the scenario"),
          el("option", { value: "over" }, "over the scenario"),
        );
        if (l.scenario) {
          where.value = "over";
          where.disabled = true;
        }
        use.onchange = () => {
          where.hidden = !use.checked;
        };
        const version = l.version ? ` ${l.version}` : "";
        // A GM's own, made in the workshop, said to be theirs
        const yours = l.design ? " (yours, from the Workshop)" : "";
        return el(
          "div",
          { className: "house-rule" },
          el("label", {}, use, ` ${l.name ?? l.id}${version}${yours}`),
          where,
          l.description ? el("div", { className: "hint" }, ...proseNodes(l.description)) : null,
        );
      }),
    );
  };
  /** The layers ticked, under the scenario and over it, in their order. */
  const layersChosen = () => {
    const under = [];
    const over = [];
    for (const row of houseRules.querySelectorAll(".house-rule")) {
      const use = row.querySelector("input");
      if (use.checked) {
        (row.querySelector("select").value === "over" ? over : under).push(use.value);
      }
    }
    return { under, over };
  };
  // Tells of a choice only once the content has come, so after it is made
  const choose = scenarioChooser(() => {
    showLayers();
    if (choose.chosen()) {
      showGm();
      title.placeholder = choose.chosen().name;
      if (!idTyped) {
        id.value = freeId(idSource());
      }
    }
    idChecked();
  });
  // What went wrong is said in the form, beside what was typed
  const madeSaid = el("p", { className: "said error", role: "alert" });
  const form = el(
    "form",
    {
      className: "new-world",
      onsubmit: async (event) => {
        event.preventDefault();
        said.textContent = "";
        madeSaid.textContent = "";
        const [system, name] = JSON.parse(choose.scenario.value);
        const body = { id: id.value.trim(), system, scenario: name };
        if (title.value.trim()) {
          body.name = title.value.trim();
        }
        if (seed.value.trim()) {
          body.seed = seed.value.trim();
        }
        if (account) {
          body.role = role.value;
        }
        const { under, over } = layersChosen();
        if (under.length > 0) {
          body.under = under;
        }
        if (over.length > 0) {
          body.over = over;
        }
        try {
          const made = await api("/worlds", serverToken.value.trim(), { method: "POST", body });
          const shown = tokensShown(made, said, body.role);
          form.replaceWith(shown);
          // The form was taller than what replaces it, and the worlds listed
          // again move what is above it: the page is not left a screen down
          // with the confirmation out of sight (see The first screen in
          // docs/page/playing.md)
          const bringIn = () => shown.isConnected && shown.scrollIntoView({ block: "nearest" });
          bringIn();
          reloadWorlds?.();
          setTimeout(bringIn, 600);
        } catch (e) {
          madeSaid.textContent = sentence(e.message);
        }
      },
    },
    el("h2", {}, "New world"),
    account ? null : el("label", {}, "Server token, if the server has one", serverToken),
    ...choose.fields,
    gmSaid,
    account ? choice : null,
    el("label", {}, "World name", title),
    el("p", { className: "hint" }, "What you and your players call it, up to 60 characters, e.g. Friday at the Cellar. You can change it later. Left empty, it is the scenario's name."),
    el("label", {}, "World id", id),
    el("p", { className: "hint" }, "The world id is the short name this server knows the world by, in its addresses, made from the world's name, or the scenario's while it has none, which you can change: small letters, digits, - and _, e.g. friday-at-the-burrow. It cannot be changed later."),
    idSaid,
    houseRules,
    // What a newcomer need not know, folded away
    el("details", { className: "more-options" }, el("summary", {}, "More options"), el("label", {}, "Seed (optional)", seed), el("p", { className: "hint" }, "The seed is the number the dice start from. The same seed and the same choices give the same rolls. Leave it empty for new ones.")),
    madeSaid,
    create,
  );
  const load = async () => {
    choose.wait();
    try {
      const content = await api("/content", serverToken.value.trim());
      layersListed = content.layers ?? [];
      choose.fill(content);
    } catch (e) {
      choose.failed();
      // With no server token yet, the form waits for one.
      if (e.status !== 401 || serverToken.value) {
        said.textContent = e.message;
      }
    }
  };
  serverToken.onchange = () => {
    said.textContent = "";
    load();
  };
  load();
  // As the window is come back to, the scenarios are read again, as they may
  // have been published since, with what is chosen and typed kept (see
  // Reading again in docs/page/module.md). Only the list is touched, and its own part of
  // the form is the part it is read by, so a field being typed in is not
  // what stops it
  readAgainWhenBack("new-world", choose.node, async () => {
    const content = await api("/content", serverToken.value.trim());
    const was = JSON.stringify(layersListed);
    layersListed = content.layers ?? [];
    choose.fill(content, true);
    if (JSON.stringify(layersListed) !== was && choose.chosen()) {
      // House rules offered again, with those ticked kept
      const ticked = new Map(
        [...houseRules.querySelectorAll(".house-rule")]
          .filter((r) => r.querySelector("input").checked)
          .map((r) => [r.querySelector("input").value, r.querySelector("select").value]),
      );
      showLayers();
      for (const row of houseRules.querySelectorAll(".house-rule")) {
        const use = row.querySelector("input");
        if (ticked.has(use.value)) {
          use.checked = true;
          use.dispatchEvent(new Event("change"));
          row.querySelector("select").value = ticked.get(use.value);
        }
      }
    }
  });
  return form;
}

/** Where Leave goes from the world open now, if not the first screen:
 * the design a test world was opened from. */
export let leaveTo = null;

/** Says where Leave goes from the world open now (see `leaveTo`). */
export function setLeaveTo(to) {
  leaveTo = to;
}

/** The design a test world was opened from, kept in this tab, so a test
 * world opened again after the page is reloaded still goes back to it. */
function rememberDesignOf(world, from) {
  try {
    sessionStorage.setItem(`charming.design-of.${world}`, JSON.stringify(from));
  } catch {
    // Without storage, a reload leaves to the first screen
  }
}

/** Whether this tab opened `world` to draw its design's maps in. */
export function drawingIn(world) {
  try {
    return Boolean(JSON.parse(sessionStorage.getItem(`charming.design-of.${world}`))?.drawing);
  } catch {
    return false;
  }
}

/** Back to the design a test world came from, if this tab opened it
 * from one, as Leave does after the page is reloaded. */
export function designLeaveTo(world) {
  let from = null;
  try {
    from = JSON.parse(sessionStorage.getItem(`charming.design-of.${world}`));
  } catch {
    return null;
  }
  if (!from?.id) {
    return null;
  }
  return () => openDesign(from.id, from.drawing ? world : null, null, null, false, from.tab ? { tab: from.tab, path: from.path ?? null } : null);
}

/** The Workshop, a GM's designs (see The workshop in MVP44.md). */
function workshopOf(said) {
  return Workshop.panel({
    el,
    api,
    button,
    said,
    drawers,
    // What a scenario's blocks touch, with the scenarios it serves
    tools: [{ label: "A scenario's graph", form: graphOf(said) }],
    open: (id, { guide = false } = {}) => openDesign(id, null, null, said, guide),
  });
}

/** A design open in the workshop, from its list, or coming back to it
 * from the character maker with `told` to say (see For a design in docs/page/making-a-character.md). */
export function openDesign(id, drawn = null, told = null, said = null, guide = false, at = null) {
  said ??= el("p");
  // The design's address, which it keeps while open, gone as it is left
  const unaddressed = () => history.replaceState(null, "", location.pathname);
  return Workshop.open({
      app,
      el,
      api,
      button,
      back: (message) => {
        unaddressed();
        showStart(undefined, message);
      },
      // A world made from the design, opened as any of the designer's is,
      // and left back to the design
      // A world made to draw its maps in comes back offering to take them,
      // and opens on `map`, by its key, where the GM asked for one
      enter: async (world, drawing = false, then = null, tab = null, map = null, path = null) => {
        unaddressed();
        // Back from drawing, the tab it was left from is shown again, and the file open in it
        leaveTo = () => openDesign(id, drawing ? world : null, null, said, false, tab ? { tab, path } : null);
        rememberDesignOf(world, { id, drawing, tab, path });
        await enter(world, null, said);
        if (session && then?.split(":")[0] === "end" && session.keeper) {
          await endScenario(then.includes(":") ? then.slice(4) : null);
        }
        if (session && drawing) {
          // The Endings tab asked for a trigger which ends the scenario
          const toEnd = then?.startsWith("trigger:") ? then.slice(8) : null;
          aimed.ending = toEnd;
          // A design with no map has no tools to show, so it says how to
          // make one
          const { maps } = await request("/maps").catch(() => ({ maps: [] }));
          const how = "Draw the maps with the map's tools: Walls, Doors, Land, Areas and Light. Overlay switches on what only you see, each area's name, as Regions is here, walls, terrain, triggers and light. Back to the design takes them into it.";
          info(maps.some((m) => m.grid !== "none")
            ? how
            : `The design has no map with a grid yet, so there is nothing to draw on. Add a map..., under The world, makes a place with its grid, columns, rows and scale. ${how}`);
          // The map asked for, by its id in this world, which the server
          // says by its key, as a place made in play is shown
          const chosen = map ? await request(`/maps/${encodeURIComponent(map)}`).catch(() => null) : null;
          if (chosen) {
            session.mapId = chosen.id;
            session.tab = "map";
            await refresh();
          }
          render();
          if (toEnd) {
            triggersInHand();
            info("Right-click a cell, a region or a token, or click it with the Triggers tool: Add a trigger has End the scenario chosen with your ending. Save, then Back to the design.");
            render();
          }
        }
        if (!session) {
          leaveTo = null;
        }
      },
      id,
      drawn,
      told,
      guide,
      at,
      why: { button: whyButton, box: whyBoxView, close: closeWhys },
      // The GM page's tab opens another design, or a world
      openDesign: (other, where) => {
        unaddressed();
        openDesign(other, null, null, said, false, where);
      },
      openWorld: (world) => {
        unaddressed();
        enter(world, null, said);
      },
    });
}

/** Has the character maker go back to where it was opened from, for a
 * design: the guide's step, or the Party. Called once every file is loaded
 * (see `main.js`). */
export function returnFromMaker() {
  Creation.backToDesign(backFromMaker);
}

/** Back to where the character maker was opened from, for a design. */
function backFromMaker(id, told, draft) {
  let at = null;
  try {
    const key = `charming.maker.${draft}`;
    at = JSON.parse(sessionStorage.getItem(key));
    sessionStorage.removeItem(key);
  } catch {
    // No memory of it: the Party, as before
  }
  return openDesign(id, null, told, null, false, at);
}

/** The way into a scenario's graph, for those who may make worlds: what
 *  its blocks read, change and set off (see The graph in MVP44.md). */
function graphOf(said) {
  // Without an account, the server's token is needed, whether or not the
  // server keeps one: a scenario's graph shows its secrets
  const serverToken = el("input", { type: "password", autocomplete: "off", required: !account });
  const showGraph = el("button", { type: "submit", disabled: true }, "Show its graph");
  const choose = scenarioChooser(() => {
    showGraph.disabled = !choose.chosen();
  });
  const form = el(
    "form",
    {
      className: "graph-of",
      onsubmit: (event) => {
        event.preventDefault();
        said.textContent = "";
        const chosen = choose.chosen();
        const [system, name, title] = [chosen.system, chosen.id, chosen.name];
        const token = serverToken.value.trim();
        GraphView.open({
          app,
          el,
          api: (path) => api(path, token),
          show,
          back: () => showStart(),
          system,
          scenario: name,
          name: title,
        });
      },
    },
    el("h2", {}, "A scenario's graph"),
    el("p", { className: "hint" }, "A scenario's graph is a map of how its parts connect: what each block reads, changes and sets off, what can affect a roll, and what may be wrong."),
    account ? null : el("label", {}, "Server token", serverToken),
    ...choose.fields,
    showGraph,
  );
  const load = async () => {
    choose.wait();
    try {
      choose.fill(await api("/content", serverToken.value.trim()));
    } catch (e) {
      choose.failed();
      if (e.status !== 401 || serverToken.value) {
        said.textContent = e.message;
      }
    }
  };
  serverToken.onchange = () => {
    said.textContent = "";
    load();
  };
  load();
  return form;
}

/** A new world's tokens, which the server will never show again. */
function tokensShown(made, said, role) {
  if (account) {
    return el(
      "section",
      { className: "panel new-world" },
      el("h2", {}, `World ${made.name ?? made.id} created`),
      el("p", {}, role === "gm"
        ? "You are its GM: Open shows the GM's screen."
        : "You are a player in it: Open, and take a character."),
      el("p", {}, "To invite someone, open People in the world, and give them an invitation code."),
      button("Open", () => enter(made.id, null, said)),
    );
  }
  const row = (label, token) =>
    el(
      "div",
      {},
      el("h3", {}, label),
      el("p", { className: "token" }, token),
      button(`Play as ${label}`, () => enter(made.id, token, said)),
    );
  return el(
    "section",
    { className: "panel new-world" },
    el("h2", {}, `World ${made.name ?? made.id} created`),
    el("p", {}, "Copy these tokens now. They are shown only once."),
    row("player", made.tokens.player),
    made.tokens.gm ? row("GM", made.tokens.gm) : null,
  );
}
