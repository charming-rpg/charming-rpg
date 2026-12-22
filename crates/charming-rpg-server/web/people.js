// People and seats: who belongs to the world, its tokens, invitations, and the characters
// brought to seats.
import { act, awaySession, refresh, sessionTitle, whoIsHere } from "./actions.js";
import { accepted, api, ask, button, dialog, el, herePhrase, named, save, session, tellApart, worldName } from "./app.js";
import { Creation } from "./creation.js";
import { lines, show } from "./dialogs.js";
import { Sheet } from "./sheet.js";
import { nodes } from "./vdom.js";
import { valueParts } from "./entities.js";
import { begin } from "./measure.js";
import { render } from "./play.js";
import { account } from "./signin.js";
import { info, leave, libraryCharacters, problem, request } from "./world.js";
import { seatName } from "./table.js";
import { ageLine } from "./safety.js";
import { choosing, seatCards } from "./seatcards.js";
import { possessive } from "./words.js";

/** New tokens, shown once. A GM using a token keeps playing with the new one. */
async function newTokens(keepMembers) {
  const warning = keepMembers
    ? "Replace this world's tokens? The old ones stop opening it, so anyone who opens it by a token needs the new one. Members stay."
    : "Replace this world's tokens, and turn out everyone who joined with one? The old ones stop opening it, and only you, its creator, stay a member.";
  if (!(await ask(warning, "Replace the tokens", "Keep the old ones", { danger: true }))) {
    return;
  }
  await replaceTokens(keepMembers);
}

/** Replaces the tokens, and shows the new ones. */
async function replaceTokens(keepMembers) {
  try {
    const tokens = await request(`/tokens?keep_members=${keepMembers}`, { method: "POST", body: {} });
    if (session.token && tokens.gm) {
      session.token = tokens.gm;
      save(session.world, session.token);
    }
    // A keeper who is a player is not given the GM's, which opens every secret.
    show(
      "New tokens",
      el("p", {}, "Copy these now. They are shown only once."),
      el("h3", {}, "Player"),
      el("p", { className: "token" }, tokens.player),
      ...(tokens.gm ? [el("h3", {}, "GM"), el("p", { className: "token" }, tokens.gm)] : []),
    );
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

/** Said where a button would be, to those who may not press it: removing a
 * world, replacing its tokens and removing another GM are for its creator and
 * the server's operator alone (see Who is who in a world in docs/server/roles.md). */
const OWNER_ONLY = "Only the GM who made this world, or the server's operator, can";

async function removeMember(member, { owner, tokensOn }) {
  const who = member.email ?? member.name ?? member.id;
  const question = [`Take ${who} out of this world?`];
  // A token they had still opens the world, as a person is not told apart by
  // it (see People in docs/page/playing.md): with tokens off there is none to say
  let replace = null;
  if (tokensOn && owner) {
    replace = el("input", { type: "checkbox", checked: true });
    question.push("A world token they had still opens it, and any free seat, until the tokens are replaced.", el("label", {}, replace, " Replace the world's tokens too. Members stay."));
  } else if (tokensOn) {
    question.push("A world token they had still opens it, and any free seat, until the world's creator replaces the tokens.");
  }
  if (!(await ask(question, "Take them out", "Keep them", { danger: true }))) {
    return;
  }
  const replaced = replace?.checked === true;
  try {
    await request(`/members/${encodeURIComponent(member.id)}`, { method: "DELETE" });
    if (replaced) {
      await replaceTokens(true);
    } else {
      await people();
    }
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

/** A button which cannot be pressed, saying why. */
function disabled(node, why) {
  node.disabled = true;
  node.title = why;
  node.setAttribute("aria-description", why);
  return node;
}

/** An invitation which can still be used, with its end, and a way to take it back. */
function inviteLine(invite, seats = []) {
  const kind = invite.role === "gm" ? "GM" : "Player";
  const until = new Date(invite.expires).toLocaleDateString("en-GB", { dateStyle: "medium" });
  // The seat it is for, if it names one, by the character's name
  const forSeat = invite.seat ? seatName(seats, invite.seat) : null;
  return el(
    "li",
    {},
    `${kind}${forSeat ? ` for ${forSeat}` : ""}, until ${until} `,
    named(button("Take back", () => takeBackInvite(invite)), `Take back the ${kind.toLowerCase()} invitation${forSeat ? ` for ${forSeat}` : ""} until ${until}`),
  );
}

/** An invitation no one has used, taken back so its code stops working. */
async function takeBackInvite(invite) {
  try {
    await request(`/invites/${encodeURIComponent(invite.id)}`, { method: "DELETE" });
    await people();
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

/** What the GM calls the world, in a field to change, with Save (see A
 * world's name in docs/page/world-name.md). */
function nameForm() {
  const name = el("input", { value: worldName(), maxLength: 60, autocomplete: "off", ariaLabel: "World name" });
  const said = el("p", { className: "said", role: "status" });
  const keep = el("button", { type: "submit" }, "Save the name");
  return el(
    "form",
    {
      className: "world-name",
      onsubmit: async (event) => {
        event.preventDefault();
        said.className = "said";
        said.textContent = "";
        try {
          const kept = await request("", { method: "PUT", body: { name: name.value } });
          name.value = kept.name;
          said.textContent = `Named ${kept.name}.`;
          await refresh();
        } catch (e) {
          said.className = "said error";
          said.textContent = e.message;
        }
      },
    },
    el("h3", {}, "World name"),
    el("p", { className: "hint" }, "What you and your players call this world, up to 60 characters. Its id, which its address holds, stays."),
    el("label", {}, "Name ", name),
    el("div", { className: "buttons" }, keep),
    said,
  );
}

/** Where the group says when it next meets: a link to its calendar or its
 * next event, which members open as Next session, for the GM to set, change
 * or take off (see When the group next meets in PAGE.md). */
function nextSessionForm() {
  const now = session.summary?.next_session ?? "";
  const link = el("input", { type: "url", value: now, maxLength: 2000, autocomplete: "off", placeholder: "https://", ariaLabel: "Next session link" });
  const said = el("p", { className: "said", role: "status" });
  const keep = async (body) => {
    said.className = "said";
    said.textContent = "";
    try {
      const kept = body
        ? await request("/next-session", { method: "PUT", body })
        : await request("/next-session", { method: "DELETE" });
      link.value = kept.next_session ?? "";
      said.textContent = kept.next_session ? "Kept. Everyone in the world sees Next session." : "Taken off.";
      await refresh();
    } catch (e) {
      said.className = "said error";
      said.textContent = e.message;
    }
  };
  return el(
    "form",
    {
      className: "next-session",
      onsubmit: (event) => {
        event.preventDefault();
        keep({ link: link.value });
      },
    },
    el("h3", {}, "Next session"),
    el("p", { className: "hint" }, "A link to your group's calendar, or to its next session there, such as a Discord event. Everyone in the world sees Next session beside it, which opens it. Charming reads nothing from it, so keep it up to date there."),
    el("label", {}, "Link ", link),
    el(
      "div",
      { className: "buttons" },
      el("button", { type: "submit" }, now ? "Change the link" : "Keep the link"),
      now ? named(button("Take it off", () => keep(null)), "Take the next session's link off") : null,
    ),
    said,
  );
}

/** The world as an archive, which another server's Import takes in as a new
 * world: its whole Timeline and pictures, none of its tokens or members. */
async function downloadWorld() {
  try {
    const bytes = await request("/download", { binary: true });
    const url = URL.createObjectURL(new Blob([bytes], { type: "application/zip" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = `${session.world}.charm`;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    // Said, as a browser may save it with no sign (a play-test, 2026-11-30)
    info(`Downloaded ${session.world}.charm, ${worldName()}: Import… on the first screen, here or on another server, takes it in as a new world.`);
    render();
  } catch (e) {
    problem(e.message);
  }
}

async function removeWorld() {
  const sure = `Remove ${worldName()} for good? This cannot be undone. Its whole history goes, and everyone in it loses it. Characters from libraries go back as they were, with nothing from this world.`;
  if (!(await ask(sure, "Remove the world", "Keep it", { danger: true }))) {
    return;
  }
  await deleteAndLeave("");
}

async function leaveWorld() {
  if (!(await ask("Leave this world for good? You will need a token to come back.", "Leave the world", "Stay", { danger: true }))) {
    return;
  }
  await deleteAndLeave(`/members/${encodeURIComponent(account.user.id)}`);
}

/** Asks for something of the world to go, and leaves if it did. */
async function deleteAndLeave(path) {
  try {
    await request(path, { method: "DELETE" });
    dialog.close();
    leave();
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

/** A new invitation, whose code is shown only now: its link first, as
 * nobody types 64 letters, then the code; for one seat if it names one, which
 * whoever joins with it takes. Closing it comes back to People. */
async function newInvite(role, seat = null) {
  try {
    const made = await request("/invites", { method: "POST", body: seat ? { role, seat: seat.character } : { role } });
    const code = el("p", { className: "token" }, made.code);
    const copied = el("span", { className: "hint", role: "status" });
    // The code, to be pasted into a message where a link will not do
    const copy = button("Copy the code", async () => {
      try {
        await navigator.clipboard.writeText(made.code);
        copied.textContent = "Copied.";
      } catch {
        // Without the clipboard, the code is selected to copy by hand
        getSelection().selectAllChildren(code);
        copied.textContent = "Selected: copy it with Ctrl+C.";
      }
    });
    // An address which joins: opened signed in, it asks to join; signed out,
    // it signs in first. The code is in the address's fragment, which a
    // browser does not send anywhere
    const link = `${new URL(document.baseURI).href.split("#")[0]}#join/${made.code}`;
    const copyLink = button("Copy the link", async () => {
      try {
        await navigator.clipboard.writeText(link);
        copied.textContent = "Copied the link.";
      } catch {
        copied.textContent = `Copy this link by hand: ${link}`;
      }
    }, "main");
    show(
      seat ? `Invitation for ${seat.name}` : "Invitation",
      el(
        "p",
        {},
        seat
          ? `Give this link to the one who plays ${seat.name}. It works once, and lasts a week. It is shown only now.`
          : "Give this link to one person. It works once, and lasts a week. It is shown only now.",
      ),
      el("div", { className: "buttons" }, copyLink, copied),
      el("p", { className: "hint" }, "Or the code, for a message where a link will not do:"),
      code,
      el("div", { className: "buttons" }, copy),
    );
    // Closing it comes back to People, to invite the next
    dialog.addEventListener("close", () => people(), { once: true });
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

async function claimSeat(seat, library) {
  // From Play to the world shown with its map
  const done = begin("seat");
  try {
    // A world token has no account to record a claim against: its holder's
    // choice goes with their requests, and is kept in this window (see A
    // player's world token in SERVER.md)
    if (session.token && !session.gm) {
      // Asked as that seat first: another holder may play it, which the
      // server says, and nothing is changed
      const before = session.seatKey;
      session.seatKey = seat.character;
      try {
        session.summary = await request("");
      } catch (e) {
        session.seatKey = before;
        throw e;
      }
      try {
        sessionStorage.setItem(`charming.seat.${session.world}`, seat.character);
      } catch {
        // Reloading will ask again
      }
      // Its stream is told the seat, so its notices are the seat's
      session.followed?.seat(seat.character, session.shown);
      dialog.close();
      await refresh();
      return;
    }
    const body = library ? { library } : {};
    const claimed = accepted(await request(`/seats/${encodeURIComponent(seat.character)}`, { method: "POST", body }));
    // House rules which differ, said by the server too (see Content
    // Layers in docs/dsl/content-layers.md)
    const differ = [
      claimed.layers_differ ? ` House rules: ${claimed.layers_differ}.` : "",
      ...(claimed.not_fit ?? []).map((text) => ` Does not fit this scenario: ${text}`),
      ...(claimed.against ?? []).map((text) => ` ${text}`),
    ].join("");
    if (claimed.offered) {
      info(`Offered. The GM will say.${differ}`);
      dialog.close();
      return render();
    }
    if (differ) {
      info(`Seated.${differ}`);
    }
    session.summary = await request("");
    dialog.close();
    await refresh();
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  } finally {
    done();
  }
}

/** The player takes back what they offered, which the GM has not answered. */
async function withdrawOffer(character) {
  try {
    await request(`/offers/${encodeURIComponent(character.id)}`, { method: "DELETE" });
    info(`${character.name} is back in your library.`);
  } catch (e) {
    problem(e.message);
  }
  await people();
}

async function freeSeat(seat) {
  try {
    await request(`/seats/${encodeURIComponent(seat.character)}`, { method: "DELETE" });
    await people();
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

/** Answers an offer, and shows who is where now. */
async function answerOffer(path, method) {
  // A new answer: what the last one said is no longer news
  answerSaid = null;
  try {
    accepted(await request(path, { method, body: method === "POST" ? {} : undefined }));
    await people();
    await refresh();
  } catch (e) {
    await answerFailed(e);
  }
}

/** What an answer to an offer or an edit says of itself when it failed, e.g.
 * as another GM answered it first: said where it was asked, with People read
 * again, so it lists what is waiting now and not what was. It stays while
 * People is open, as a notice of the other GM's answer draws People again
 * a moment later, and goes as it closes. */
let answerSaid = null;

async function answerFailed(e) {
  answerSaid = e.message;
  dialog.addEventListener("close", () => {
    answerSaid = null;
  }, { once: true });
  try {
    await people();
    await refresh();
  } catch {
    // People could not be read again either: said on the page, as before
    answerSaid = null;
    problem(e.message);
    dialog.close();
    render();
  }
}

/** A character offered for a seat, as the GM chooses by: its name and its
 * sheet's line, what differs, and its sheet one click away, with the
 * answers first. The values it brings, which few decide by, are folded under
 * Details (see Offers in People in docs/page/playing.md). */
function offerLine(offer, seats) {
  const path = `/offers/${encodeURIComponent(offer.id)}`;
  const values = Object.entries(offer.used).map(([name, value]) => `${name}: ${valueParts(value).text}`);
  return el(
    "div",
    { className: "offer" },
    el(
      "p",
      { className: "offer-head" },
      el("strong", {}, offer.name),
      offer.summary ? el("span", { className: "summary" }, ` ${offer.summary}`) : null,
    ),
    el("p", { className: "hint" }, `For ${seatName(seats, offer.seat)}, from ${offer.from}`),
    el(
      "div",
      { className: "buttons" },
      button("Accept", () => answerOffer(`${path}/accept`, "POST")),
      button("Send back", () => sendBack(`${path}/send-back`, offer.name)),
      button("Refuse", () => answerOffer(path, "DELETE")),
      named(button("Read its sheet", () => readOfferSheet(offer)), `Read ${possessive(offer.name)} sheet`),
    ),
    // What the game could not use of it
    offer.left_out.length ? lines(offer.left_out.map((why) => `Left out: ${why}`)) : null,
    // What of the seat's own character it replaces, which goes (see Bringing
    // a library character into a seat in docs/engine/characters.md)
    offer.replaced?.length ? lines(offer.replaced) : null,
    // Made under other house rules than this world's (see Content Layers in docs/dsl/content-layers.md)
    offer.layers_differ ? el("p", { className: "layers-differ" }, `House rules: ${offer.layers_differ}.`) : null,
    // What the scenario requires of its characters, which this one does not
    // meet, for the GM to accept or not; and what it prefers (see
    // Characters fitting a scenario in docs/dsl/scenarios.md)
    offer.not_fit?.length ? el("div", { className: "offer-not-fit" }, lines(offer.not_fit.map((text) => `Does not fit this scenario: ${text}`))) : null,
    offer.against?.length ? el("div", { className: "offer-against" }, lines(offer.against)) : null,
    // Whether the game's rules made it as it is
    offer.checked
      ? null
      : el("p", { className: "checked unchecked" }, "Not checked: the game's rules did not make it as it is."),
    // What its player changed away from the table (see Editing a character in play in docs/engine/characters.md).
    offer.edits.length
      ? lines(offer.edits.map((e) => `Edited since it last played: ${changeText(e.change)}`))
      : el("p", { className: "checked" }, "Not edited since it last played."),
    values.length ? el("details", { className: "offer-details" }, el("summary", {}, "Details"), lines(values)) : null,
  );
}

/** An offered character's sheet, to read, in the dialog, with a way back to People. */
async function readOfferSheet(offer) {
  const at = `/offers/${encodeURIComponent(offer.id)}/sheet`;
  try {
    const model = await request(`${at}/-`);
    dialog.classList.add("with-sheet");
    show(
      `${offer.name}, offered`,
      button("Back to People", () => {
        dialog.classList.remove("with-sheet");
        return people();
      }),
      ...nodes(Sheet.draw(model, {
        printable: true,
        page: (name) => request(`${at}/${encodeURIComponent(name)}`),
        art: (image) => `art/${encodeURIComponent(session.summary.system)}/${encodeURIComponent(image)}`,
      })),
    );
  } catch (e) {
    answerSaid = e.status === 404 ? `${offer.name} has no sheet to read here.` : e.message;
    await people();
  }
}

/** An edit's change in one line, e.g. "Skills, Lore 0 → 2". */
function changeText(change) {
  return [
    ...(change.steps.length ? [change.steps.join(" and ")] : []),
    ...change.values.map((v) => `${v.label} ${v.was} → ${v.will}`),
    ...change.removed.map((i) => `${i.label} taken away`),
    ...change.added.map((i) => `${i.label} added`),
  ].join(", ");
}

/** The GM sends back what a player brought, saying why. */
async function sendBack(path, name) {
  const reason = prompt(`Why send ${name} back? Their player sees this.`);
  if (reason == null) {
    return;
  }
  answerSaid = null;
  try {
    await request(path, { method: "POST", body: { reason } });
    await people();
    await refresh();
  } catch (e) {
    await answerFailed(e);
  }
}

/** An edit of a seated character, waiting for the GM (see Editing a character in play in docs/engine/characters.md). */
function editRequestLine(edit, seats) {
  const path = `/edit-requests/${encodeURIComponent(edit.id)}`;
  const said = edit.change ? changeText(edit.change) : edit.problem;
  return el(
    "div",
    { className: "offer" },
    el("p", {}, `${edit.name}, in ${seatName(seats, edit.character)}, from ${edit.from}`),
    lines([said]),
    ...(edit.change?.notes ?? []).map((n) => el("p", { className: "checked" }, n)),
    button("Apply", () => answerOffer(`${path}/apply`, "POST")),
    button("Send back", () => sendBack(`${path}/send-back`, `${possessive(edit.name)} edit`)),
  );
}

/** The world's characters, in a world with several. */
async function seatList() {
  const seats = await request("/seats");
  const library = await libraryCharacters();
  const shelf = library.filter((c) => c.world == null);
  // One library character at a time is seated in a world, as the server
  // holds (see Bring a library character in docs/API.md)
  const seated = library.find((c) => c.world === session.world && !c.offered);
  // One offered here, which the GM has not answered
  const offeredHere = library.find((c) => c.world === session.world && c.offered) ?? null;
  const making = await creationLabel();
  // One character is shared by everyone, so there is only something to do
  // here with a character of their own to bring to it, or to make.
  const shared = seats.length < 2;
  // The invitations waiting, for a keeper where people sign in: each seat
  // says whom it is for, and can be invited for (see Invitations in docs/server/roles.md)
  const invites = session.keeper && !shared
    ? await api("/auth").then((a) => (a.sign_in ? request("/invites") : null)).catch(() => null)
    : null;
  // Its player, everyone in a shared world, or the GM says whether a seat
  // rolls its own dice (see Own dice in docs/engine/randomness.md).
  const ownDice = (seat) =>
    seat.yours || shared || session.gm
      ? button(seat.own_dice ? "Own dice: on" : "Own dice: off", () => setOwnDice(seat))
      : null;
  // A player who has just joined chooses a character, not a seat (see
  // Choosing who to play in PAGE.md)
  if (choosing(account, seats)) {
    // Who the world is for, said before a seat is taken, as below
    const forWhom = ageLine(session.safety);
    const age = forWhom ? el("p", { className: "hint seat-age" }, forWhom) : null;
    return seatCards({ seats, shelf, make: making, age, claim: (seat) => claimSeat(seat), bring: bringTo, makeFor, waiting: offeredHere, withdraw: withdrawOffer });
  }
  if (shared && (seats[0]?.taken || (shelf.length === 0 && !making))) {
    return seats.length ? [el("h3", {}, "Characters"), el("p", {}, `${seats[0].name} `, ownDice(seats[0]))] : [];
  }
  const line = (seat) => {
    // One set of words for a seat everywhere: free to play, played by
    // someone, or played by you (see Who plays which seat in docs/server/roles.md)
    const here = herePhrase(seat);
    // Someone with a world token has no account to be listed by: the GM
    // is told which seat it played, and when (see A player's world token in SERVER.md)
    const token = seat.token_last ? `played with a world token, ${herePhrase({ last_here: seat.token_last })}` : null;
    const by = seat.yours ? "you play it" : seat.taken ? (seat.held_by ? `played by ${seat.held_by}` : "played") : (token ?? "free to play");
    // Set aside by the GM, its player keeping it (see A seat set aside in
    // docs/engine/seats.md)
    const invited = seat.taken ? null : invites?.find((i) => i.seat === seat.character);
    const waiting = invited ? `invited until ${new Date(invited.expires).toLocaleDateString("en-GB", { dateStyle: "medium" })}` : null;
    const held = [by, waiting, here, seat.aside ? "set aside" : null].filter(Boolean).join(", ");
    // A character of their own goes in a free seat, or in place of the one
    // in their own (see Who plays which seat in docs/server/roles.md).
    const open = account && !session.token && !session.gm && (!seat.taken || seat.yours);
    return el(
      "li",
      { className: "seat-line" },
      `${seat.name} (${held}) `,
      // What it is in the game's own words, as a library character's card
      // says it, so a seat is chosen by more than its name
      seat.summary ? el("span", { className: "seat-about" }, seat.summary) : null,
      offeredHere?.seat === seat.character ? el("span", { className: "seat-waiting", role: "status" }, `${offeredHere.name} waits for the GM. `) : null,
      el("span", { className: "seat-buttons" },
        offeredHere?.seat === seat.character ? named(button("Withdraw", () => withdrawOffer(offeredHere)), `Withdraw ${offeredHere.name} from ${possessive(seat.name)} seat`) : null,
        account && !shared && !session.token && !session.gm && !seat.taken ? button("Play", () => claimSeat(seat)) : null,
        // A world token's holder changes who they play as they like
        session.token && !session.gm && !shared && !seat.taken && seat.character !== session.seatKey ? button("Play", () => claimSeat(seat)) : null,
        ...(open && !seated && !offeredHere ? shelf.map((c) => button(`Put ${tellApart(c, shelf)} here`, () => bringTo(seat, c, shelf))) : []),
        open && !seated && !offeredHere && making ? named(button(making, () => makeFor(seat)), `${making} for ${possessive(seat.name)} seat`) : null,
        invites && !seat.taken ? named(button(invited ? "Invite again" : "Invite", () => newInvite("player", seat)), `Invite someone to play ${seat.name}`) : null,
        seat.yours || (session.gm && (seat.taken || seat.token_last))
          ? named(
            // What it does, not a price or a state: the player gives their own up, the GM frees one
            button(seat.yours ? "Give up the seat" : "Free the seat", () => freeSeat(seat)),
            `${seat.yours ? "Give up the seat" : "Free the seat"}: ${seat.name}`,
          )
          : null,
        ownDice(seat),
        session.gm ? button(seat.aside ? "Bring back" : "Set aside", () => changeSeat(seat, seat.aside ? "back" : "aside")) : null,
      ),
    );
  };
  // Who the world is for, said before a seat is taken (see Age in MVP62.md)
  const forWhom = ageLine(session.safety);
  return [
    el("h3", {}, "Characters"),
    forWhom ? el("p", { className: "hint seat-age" }, forWhom) : null,
    el("ul", {}, ...seats.map(line)),
    session.gm ? addSeatForm() : null,
    // Said where the buttons would be, rather than offered and refused
    seated && shelf.length > 0 ? el("p", { className: "hint" }, `${seated.name} is your library character in this world. Take it back to bring another.`) : null,
  ];
}

/** Sets a seat aside or brings it back, as the GM, and shows People again
 * (see A seat set aside in docs/engine/seats.md). What the world says against it is
 * said at the head of People, as a failed answer to an offer is. */
function changeSeat(seat, change) {
  return seatEdit({ kind: "seat", entity: seat.character, change });
}

/** Sends an edit of the seats, and shows People again, with what the
 * world said against it, if it did. */
async function seatEdit(body) {
  answerSaid = null;
  try {
    const outcome = await request("/edits", { method: "POST", body });
    if (outcome.kind !== "accepted") {
      return answerFailed(new Error(outcome.reason));
    }
    await people();
    await refresh();
  } catch (e) {
    await answerFailed(e);
  }
}

/** The GM's form for a new seat, for a player joining part way: a name,
 * and a character of the seats' type made for it beside the party, which
 * a player takes and fills as any other seat (see A seat added in play in
 * docs/engine/seats.md). */
function addSeatForm() {
  const name = el("input", { type: "text", maxLength: 60, required: true });
  return el(
    "form",
    {
      className: "seat-add",
      onsubmit: (event) => {
        event.preventDefault();
        return seatEdit({ kind: "seat", change: "add", name: name.value });
      },
    },
    el("label", {}, "A new seat, for someone joining part way: ", name),
    " ",
    el("button", { type: "submit" }, "Add a seat"),
  );
}

/** Who came to each session: for the GM, each player, the characters they
 * played, the sessions they came to and how many they have missed in a row,
 * and Who is here while a session is being played; for a player, their own
 * (see Attendance in docs/engine/seats.md). Nothing before the first session. */
async function attendanceList() {
  const now = session.summary.session;
  if (!now) {
    // Before the first session there is nothing to show, but the GM may
    // record one played away
    return session.gm
      ? [el("h3", {}, "Attendance"), el("p", {}, button("A session played away...", awaySession)), el("p", { className: "hint" }, "Who came is kept from the first session on.")]
      : [];
  }
  const record = await request(session.gm ? "/attendance?gms=true" : "/attendance");
  const sessions = new Map();
  for (const r of record) {
    for (const s of r.sessions) {
      sessions.set(s.session, s.started);
    }
  }
  const of = sessions.size;
  const line = (r) => {
    if (r.gm) {
      // The GM's own: the sessions they ran, not ones they came to
      const ran = r.sessions.map((s) => sessionTitle(s.session, s.started));
      return el(
        "li",
        { className: "attend-gm" },
        `${r.name}, GM: ran ${r.came} session${r.came === 1 ? "" : "s"}`,
        el("span", { className: "seat-about" }, ran.join("; ")),
      );
    }
    const played = r.characters.length ? ` (${r.characters.join(", ")})` : "";
    const missed = r.missed_in_a_row > 0 ? `, missed the last ${r.missed_in_a_row === 1 ? "one" : r.missed_in_a_row}` : "";
    const who = session.gm ? r.name : "You";
    const came = r.sessions.filter((s) => s.here !== "away").map((s) => sessionTitle(s.session, s.started));
    return el(
      "li",
      { className: "attend-line" },
      `${who}${played}: came to ${r.came} of ${r.sessions.length}${missed}`,
      came.length ? el("span", { className: "seat-about" }, came.join("; ")) : null,
    );
  };
  return [
    el("h3", {}, "Attendance"),
    session.gm && now.open ? el("p", {}, button(`Who is here at session ${now.number}...`, whoIsHere)) : null,
    session.gm && !now.open ? el("p", {}, button("A session played away...", awaySession)) : null,
    record.length
      ? el("ul", {}, ...record.map(line))
      : el("p", { className: "hint" }, of ? "Nobody's attendance has been said." : "Who came is kept from the first session on."),
  ];
}

/** Turns a seat's own dice on or off, and shows People again. */
async function setOwnDice(seat) {
  await act(() =>
    request(`/seats/${seat.character}/own-dice`, { method: "PUT", body: { on: !seat.own_dice } })
  );
  people();
}

/** What making a character is called in this world's game system, e.g.
 * "Make a character", or nothing if it has no choice process or this
 * person has no library to make one in. */
async function creationLabel() {
  if (!account || session.token || session.gm) {
    return null;
  }
  const { systems } = await api("/content").catch(() => ({ systems: [] }));
  return systems.find((s) => s.id === session.summary.system)?.creation ?? null;
}

/** Brings a library character into a seat, once its player has said so, as
 * it plays in place of whoever the seat had. */
async function bringTo(seat, character, shelf = [character]) {
  if (!(await ask(`Put ${tellApart(character, shelf)} in ${possessive(seat.name)} seat? ${character.name} plays there in place of ${seat.name}.${houseRulesDiffer(character)}`, `Put ${character.name} in the seat`, "Not now"))) {
    return;
  }
  await claimSeat(seat, character.id);
}

/** What differs between the house rules a library character was made
 * with and the world's under its scenario, said before it is brought, or
 * nothing (see Content Layers in docs/dsl/content-layers.md). */
function houseRulesDiffer(character) {
  const world = session.summary.layers ?? [];
  const made = character.house_rules ?? [];
  const missing = made.filter((h) => !world.includes(h.id)).map((h) => h.name);
  const lacking = world.filter((id) => !made.some((h) => h.id === id));
  const said = [];
  if (missing.length) {
    said.push(`It was made with ${missing.join(", ")}, which this world does not have, and keeps what it chose.`);
  }
  if (lacking.length) {
    said.push(`It was made without this world's house rules.`);
  }
  return said.length ? `\n\n${said.join(" ")}` : "";
}

/** Makes a character for a seat: the game's own steps, and the character
 * made is brought into it (see Making a character for a seat in PAGE.md). */
async function makeFor(seat) {
  try {
    // Made as the world plays the game: its house rules and its scenario's
    // rules for its characters (see Content Layers in
    // docs/dsl/content-layers.md, and Characters fitting a scenario in
    // docs/dsl/scenarios.md)
    const body = { system: session.summary.system, world: session.world };
    const draft = await api("/drafts", null, { method: "POST", body });
    dialog.close();
    Creation.open(draft.id, null, { world: session.world, seat: seat.character, name: seat.name });
  } catch (e) {
    problem(e.message);
    dialog.close();
    render();
  }
}

// People being drawn, and whether the world's seats or offers changed while
// it was read: a notice which comes between its requests is not lost, as an
// offer made as People opens (see Offers, live in PAGE.md)
let peopleDrawing = 0;
let peopleStale = false;

/** Who belongs to the world, and the GM's tokens; `again`, read again as the
 *  world changed, shown only if People is still open. */
export async function people(again = false) {
  peopleDrawing += 1;
  try {
    await drawPeople(again);
  } finally {
    peopleDrawing -= 1;
  }
  if (peopleStale && peopleDrawing === 0) {
    peopleStale = false;
    await people(true);
  }
}

/** The toast of an offer made, "The GM will say", goes when the GM does, and
 * the player is told the answer: seated, sent back with the reason, or
 * refused. */
async function offerAnswered() {
  const told = session?.message?.offer;
  if (!told || !account) {
    return;
  }
  const mine = (await libraryCharacters().catch(() => [])).find((c) => c.id === told.id);
  if (!mine || (mine.world === session.world && mine.offered) || session.message?.offer !== told) {
    return;
  }
  if (mine.world === session.world) {
    info(`The GM said yes: ${mine.name} plays in ${possessive(told.seat)} seat.`);
  } else if (mine.sent_back) {
    info(`The GM sent ${mine.name} back: ${mine.sent_back.reason}`);
  } else {
    info(`The GM did not take ${mine.name} for ${possessive(told.seat)} seat. ${mine.name} is in your library.`);
  }
  render();
}

/** The world's seats or offers changed: People, open or being drawn, is
 *  drawn again. */
export function peopleChanged() {
  offerAnswered();
  if (peopleDrawing > 0) {
    peopleStale = true;
  } else if (dialog.open && document.getElementById("dialog-title").textContent === "People") {
    people(true);
  }
}

async function drawPeople(again) {
  const { gm, keeper, token } = session;
  const parts = await seatList().catch((e) => {
    problem(e.message);
    return [];
  });
  parts.push(...(await attendanceList().catch(() => [])));
  const auth = await api("/auth");
  const signIn = auth.sign_in;
  // World tokens are always there without sign-in, which has no other way in
  const tokensOn = !signIn || auth.world_tokens === true;
  // Who made the world, or runs the server, alone remove it, replace its
  // tokens and remove another GM; without sign-in, no one is told apart
  let owner = !signIn;
  if (keeper && signIn) {
    try {
      const members = await request("/members");
      owner = Boolean(account) && (account.user.admin === true || members.some((m) => m.creator && m.id === account.user.id));
      const offers = await request("/offers");
      // A seat is told by its name, never its key
      const seats = await request("/seats");
      if (offers.length > 0) {
        // First, as the GM comes here to answer them, in sight of the buttons
        parts.unshift(el("h3", {}, "Offers"), ...offers.map((o) => offerLine(o, seats)));
      }
      const edits = await request("/edit-requests");
      if (edits.length > 0) {
        parts.push(el("h3", {}, "Edits"), ...edits.map((e) => editRequestLine(e, seats)));
      }
      const invites = await request("/invites");
      parts.push(
        el("h3", {}, "Members"),
        el(
          "ul",
          {},
          ...members.map((member) =>
            el(
              "li",
              {},
              `${member.email ?? member.name ?? member.id} (${member.role === "gm" ? "GM" : "player"}${herePhrase(member) ? `, ${herePhrase(member)}` : ""}) `,
              member.creator ? null : member.role === "gm" && !owner ? disabled(button("Remove", () => {}), `${OWNER_ONLY} remove another GM.`) : button("Remove", () => removeMember(member, { owner, tokensOn })),
            ),
          ),
        ),
        el("p", {}, "Someone removed needs a new invitation to come back."),
      );
      if (invites.length > 0) {
        parts.push(
          el("h3", {}, "Invitations"),
          el("ul", {}, ...invites.map((i) => inviteLine(i, seats))),
        );
      }
    } catch (e) {
      problem(e.message);
      render();
      return;
    }
  }
  if (keeper && signIn) {
    parts.push(button("Invite a player", () => newInvite("player")));
  }
  if (gm && signIn) {
    parts.push(button("Invite a GM", () => newInvite("gm")));
  }
  if (keeper && tokensOn) {
    // What a token is, and what each does to whom, before either is pressed;
    // folded where people sign in and join by invitation, as few use them
    // (see People in docs/page/playing.md)
    const tokens = [
      el("p", { className: "hint" }, "A world token opens this world without signing in. Its tokens were given when it was made. New ones stop the old ones working, as when one has been shared too widely."),
      owner
        ? el(
          "div",
          { className: "buttons" },
          named(button("New tokens, keep members", () => newTokens(true)), "New tokens, keep members: old tokens stop working, members stay"),
          named(button("New tokens, turn everyone out", () => newTokens(false)), "New tokens, turn everyone out: old tokens stop working, everyone who joined with one is turned out"),
        )
        : el("p", { className: "hint" }, `${OWNER_ONLY} replace them.`),
    ];
    parts.push(signIn
      ? el("details", { className: "tokens" }, el("summary", {}, "World tokens"), ...tokens)
      : el("section", { className: "tokens" }, el("h3", {}, "World tokens"), ...tokens));
  }
  if (gm) {
    parts.push(nameForm(), nextSessionForm());
  }
  if (gm) {
    parts.push(button("Download this world", downloadWorld));
  }
  // What takes something away looks it, apart from the rest, as Remove does
  // on the first screen
  if (keeper) {
    parts.push(owner ? button("Remove this world", removeWorld, "remove") : el("p", { className: "hint" }, `${OWNER_ONLY} remove this world.`));
  }
  if (account && !token) {
    parts.push(button("Leave this world", leaveWorld, "remove"));
  }
  // Read again as the world changed, it stays only if People is still open
  if (again === true && !(dialog.open && document.getElementById("dialog-title").textContent === "People")) {
    return;
  }
  // What the last answer said, if it failed, at the head
  const told = answerSaid;
  show("People", ...(told ? [el("p", { className: "said error", role: "alert" }, told)] : []), ...parts);
}
