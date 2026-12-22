// A player's screen on a phone: a header of one row with a Menu, and a dock
// at the foot with the turn's state and a sheet of actions over the lower
// part of the map (see A phone in Playing in docs/page/playing.md).
import { endTurn } from "./actions.js";
import { session } from "./app.js";
import { h, hbutton } from "./vdom.js";

/** The width at which the map takes the screen and the rest folds away. */
export const NARROW = "(max-width: 54rem)";

/** Whether the screen is a phone's, or as narrow. */
export function narrow() {
  return typeof matchMedia === "function" && matchMedia(NARROW).matches;
}

/** Calls `again` when the screen becomes narrow or wide, for it to be drawn
 * in the other layout. */
export function onNarrowChange(again) {
  if (typeof matchMedia === "function") {
    matchMedia(NARROW).addEventListener("change", () => session && again());
  }
}

/** The header on a phone: one row with the title, the stream mark, Sheet and
 * Look, and Menu, which opens the rest as a card over the page, where the
 * header's words of the world are too. */
export function phoneBar({ title, stream, where, primary, rest }) {
  return h(
    "header",
    { className: "bar bar-phone" },
    h("h1", {}, title),
    stream,
    h("div", { className: "buttons bar-primary" }, ...primary),
    h(
      "details",
      {
        className: "bar-menu",
        key: "bar-menu",
        // A button pressed in it has been used: put the card away
        onclick: (event) => {
          if (event.target.closest("button, a")) {
            event.currentTarget.open = false;
          }
        },
      },
      h("summary", {}, "Menu"),
      h("div", { className: "bar-menu-card" }, where, h("div", { className: "buttons" }, ...rest)),
    ),
  );
}

/** Whether the sheet of actions is open: as the player chose, or else
 * while it is their turn. */
export function sheetOpen(mine) {
  return session.actionsOpen ?? mine;
}

/** The dock at the foot of a phone's screen, always in sight: whose turn it
 * is and what is left of it, the button which opens the actions over the
 * map, and End turn on the player's own turn. `left` is the budgets as
 * words, "Actions 1 of 1 · Movement left 30 of 30"; `own` is the player's own
 * line, drawn under the state while the sheet is shut. Each button keeps its
 * place and its width, and End turn's place is kept for it at other times,
 * so no button comes under a thumb as a turn arrives. */
export function turnDock({ mine, told, left, own = null, open, toggle }) {
  return h(
    "div",
    { className: `turn-dock${mine ? " mine" : ""}`, "aria-label": "Your turn" },
    h(
      "p",
      { className: "dock-state" },
      h("strong", {}, mine ? "Your turn" : told ?? "Actions"),
      // What is left of the turn on theirs, else, with the actions shut, their
      // own line, so their hit points are in sight without the sheet
      left ? h("span", { className: "dock-left" }, left) : own ? h("span", { className: "dock-own" }, own) : null,
    ),
    h(
      "div",
      { className: "dock-buttons" },
      h(
        "button",
        { type: "button", className: "dock-actions", "aria-expanded": String(open), onclick: toggle },
        open ? "Hide actions" : "Actions",
      ),
      mine ? hbutton("End turn", endTurn, "dock-end") : h("span", { className: "dock-end dock-end-room", "aria-hidden": "true" }),
    ),
  );
}

const banded = { band: null, observer: null };

/** The band of what waits and what was said is held over the foot of the
 * screen, above the dock, and covers the foot of the sheet of actions, so its
 * last actions could not be scrolled into sight. The sheet is given room at
 * its foot for as much as the band covers of it (`--band`), whatever the
 * band's height, as it grows or shrinks: it keeps its own place and size, so
 * the map is not framed again (see A phone in Playing in docs/page/playing.md). */
export function keepRoomForBand() {
  const root = document.querySelector(".play-root");
  const band = document.querySelector(".notices");
  if (!root) {
    return;
  }
  if (band && typeof ResizeObserver === "function" && banded.band !== band) {
    banded.observer ??= new ResizeObserver(() => requestAnimationFrame(keepRoomForBand));
    banded.observer.disconnect();
    banded.observer.observe(band);
    banded.band = band;
  }
  // Measured with the sheet where it rests, not where the band last put it
  root.style.removeProperty("--band");
  const sheet = root.querySelector(".actions-sheet.open");
  if (!sheet || !band || getComputedStyle(band).display === "none" || band.offsetHeight === 0) {
    return;
  }
  const over = sheet.getBoundingClientRect().bottom - band.getBoundingClientRect().top;
  if (over > 0) {
    root.style.setProperty("--band", `${Math.ceil(over)}px`);
  }
}
window.addEventListener("resize", keepRoomForBand);
