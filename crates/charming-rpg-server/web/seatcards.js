// Choosing who to play, as a player who has joined a world and holds no seat
// yet: the scenario's free characters as cards, each with its picture, its
// sheet's line and the scenario's words on it, beside bringing one of their
// own (see Choosing who to play in PAGE.md).

import { button, el, named, session, tellApart, worldName } from "./app.js";
import { proseNodes } from "./prose.js";
import { request } from "./world.js";
import { possessive } from "./words.js";

/** The world an invitation was used for just now, whose People shows the
 * cards until a seat is taken; any other time a seat is chosen from the
 * list (see People in docs/page/playing.md). */
let joined = null;

/** An invitation was used for this world. */
export function justJoined(world) {
  joined = world;
}

/** Whether the asker chooses who to play by cards: a player signed in who
 * has just joined, with no seat yet, in a world of several seats. */
export function choosing(account, seats) {
  if (session.token && !session.gm) {
    // A world token holder has chosen no one until they say so: without,
    // they would play the first free seat (see A player's world token in
    // SERVER.md)
    return seats.length > 1 && !session.seatKey;
  }
  return Boolean(account) && joined === session.world && !session.gm && session.summary?.player == null && seats.length > 1;
}

/** The cards, after `age`, who the world is for, if it says: `claim(seat)`
 * plays one, `bring(seat, c, shelf)` puts a library character in its place,
 * `make` is what making one is called here, if it may be, `makeFor(seat)`
 * starts one for a seat, `waiting` is the library character offered here
 * and not yet answered, if any, and `withdraw(c)` takes the offer back. */
export async function seatCards({ seats, shelf, make, age, claim, bring, makeFor, waiting = null, withdraw = null }) {
  const free = seats.filter((s) => !s.taken);
  // The pictures, read here as the world is not read until a seat is taken
  const { assets = [] } = await request("/assets").catch(() => ({}));
  const portraitOf = (seat) => {
    const asset = assets.find((a) => a.kind === "picture" && a.portrait_of?.includes(seat.id));
    return asset ? el("img", { className: "seat-portrait", src: asset.url, alt: asset.description || asset.label, decoding: "async" }) : null;
  };
  const card = (seat) => {
    const portrait = portraitOf(seat);
    // Only one library character is in a world at a time, so while one
    // waits, nothing else is brought or made, and its seat says so
    const mine = waiting?.seat === seat.character ? waiting : null;
    return el(
      "li",
      { className: "seat-card" },
      portrait ?? el("span", { className: "seat-portrait none", "aria-hidden": "true" }, seat.name.slice(0, 1)),
      el(
        "div",
        { className: "seat-card-words" },
        el("h4", {}, seat.name),
        seat.summary ? el("p", { className: "seat-about" }, seat.summary) : null,
        // The scenario's own words on what it is like to play
        seat.description ? el("div", { className: "seat-pitch" }, ...proseNodes(seat.description, { className: "seat-pitch-text" })) : null,
        mine
          ? el("p", { className: "seat-waiting", role: "status" }, `${mine.name} waits for the GM.`)
          : null,
        el(
          "div",
          { className: "seat-buttons" },
          mine && withdraw ? named(button("Withdraw", () => withdraw(mine), "small"), `Withdraw ${mine.name} from ${possessive(seat.name)} seat`) : null,
          named(button(`Play ${seat.name}`, () => claim(seat), "main"), `Play ${seat.name}`),
          ...(waiting ? [] : shelf.map((c) => named(button(`Put ${tellApart(c, shelf)} here`, () => bring(seat, c, shelf), "small"), `Put ${tellApart(c, shelf)} in ${possessive(seat.name)} seat`))),
          make && !waiting ? named(button(make, () => makeFor(seat), "small"), `${make} for ${possessive(seat.name)} seat`) : null,
        ),
      ),
    );
  };
  const taken = seats.filter((s) => s.taken);
  const name = worldName();
  return [
    // Headed as People's seats are, the question under it
    el("h3", {}, "Characters"),
    el("p", { className: "seat-cards-ask" }, name ? `Who will you play in ${name}?` : "Who will you play?"),
    age,
    el(
      "p",
      { className: "hint seat-cards-hint" },
      shelf.length || make
        ? "Choose one of the scenario's characters, or bring one of your own in its place. The one you choose is yours: you can rename it, and write what its player writes, such as its notes, on its sheet."
        : "Choose one of the scenario's characters. The one you choose is yours: you can rename it, and write what its player writes, such as its notes, on its sheet.",
    ),
    free.length
      ? el("ul", { className: "seat-cards" }, ...free.map(card))
      : el("p", {}, "Every character is played. Ask the GM to free one, or to add one for you."),
    taken.length
      ? el("p", { className: "hint seat-cards-taken" }, `Played already: ${taken.map((s) => s.name).join(", ")}.`)
      : null,
  ];
}
