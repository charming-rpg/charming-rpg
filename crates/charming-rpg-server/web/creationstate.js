// What the character maker holds: the draft being made, the step shown, and the
// parts of the page it draws (see docs/page/making-a-character.md).
import { Component, h } from "./vdom.js";

// A pause in typing long enough to save what is typed
export const TYPING_PAUSE_MS = 800;
export const RETRY_MS = 1000;
export const ADDRESS = /^#draft\/([0-9a-f]+)(?:\/([A-Za-z0-9_-]+))?$/;
// What a step says when a search's answer did not come
export const UNSEARCHED = "The search could not be made. Check your connection.";

// A value with its sign, as the sheet writes one: "+2", "+0", "−1".
export const signed = (v) => (String(v).startsWith("-") ? `\u2212${String(v).slice(1)}` : `+${v}`);

// What an option's card is drawn with: no name, which the option has, and
// no explaining or acting, which it is not for
export const OPTION_CARD = { title: false, act: null, ask: null, why: null };

// The draft being made: what the API last said, the step shown, its page of
// options, and what is on screen for the moment.
export const ui = {
  draft: null,
  // The seat a draft is made for, as the world says it (see `seatInfoOf`)
  seatInfo: null,
  step: null,
  options: null,
  query: {},
  status: "saved",
  preview: null,
  // What the preview shows, where it is not choosing: "If you take X off".
  previewNote: null,
  // Whether a roll step's Log is open, so it stays so from one roll to the next
  logOpen: false,
  // An explanation open on the sheet (see Explain in docs/engine/explain.md): the attributes asked
  // about, the latest last, and what was said of the latest.
  why: null,
  pointing: null,
  note: null,
  helpOpen: null,
  confirming: false,
  // How many reads of options and moves between steps there have been, to
  // tell which is the latest.
  optionsAsked: 0,
  names: {},
  goes: 0,
  going: null,
  pending: null,
  sending: null,
  // The player's own pictures, which a portrait is chosen from; null until read
  pictures: null,
  // Choices made while the one before is saving, sent in turn.
  queue: [],
  // Which step the page last started at the top of, and which the sheet
  // last went to the group of.
  stepScrolled: null,
  followed: null,
  // Where the maker is drawn.
  root: null,
  // What was last said to a screen reader of the budgets.
  said: "",
  flush: null,
  before: {},
  // The sheet beside the steps, where the process names one (see
  // The sheet in character creation in docs/engine/sheets.md): the page of it shown, what a choice
  // pointed at would make of it, and how many have been asked for.
  form: null,
  formPage: null,
  formPreview: null,
  formAsked: 0,
  // Counts the pointings and the pointer leaving, so an answer which comes
  // after the pointer has moved is not shown
  pointed: 0,
};
/** What the maker hands on from one draft to the next. */
export const handedOn = {
  // What was just done, for the first screen to say
  news: null,
  // The character just made, for the library to mark
  made: null,
  // How to open a design, for a draft made for one to go back to (see
  // For a design in docs/page/making-a-character.md), and the name of the
  // one the draft open is for
  toDesign: null,
  designName: null,
};
/** The design the draft open is made for, by its id, if it is for one. */
export const designOf = () => ui.draft?.state?.design?.design ?? null;

export const act = (text, onclick, className = "", extra = {}) =>
  h("button", { type: "button", onclick, className, ...extra }, text);
export const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

export const path = (rest = "") => `/drafts/${ui.draft.id}${rest}`;
export const current = () => ui.draft.steps.find((s) => s.id === ui.step) ?? ui.draft.steps[0];

export const needsNote = (needs) =>
  needs?.size ? h("span", { className: "wz-needs" }, `needs ${[...needs].join(" or ")}`) : null;

/** The parts of the page which draw themselves again alone: pointing at
 * an option changes the sheet beside the steps and the rows of an assign
 * step, not the whole page, so the rest is not worked out each time. A
 * part tells where it is as it is made. */
const parts = {};

class Part extends Component {
  componentDidMount() {
    parts[this.props.name] = this;
  }

  componentWillUnmount() {
    if (parts[this.props.name] === this) {
      delete parts[this.props.name];
    }
  }

  render({ draw }) {
    // A part asked to draw after the draft was left has nothing to show.
    return ui.draft ? draw() : null;
  }
}

export const part = (name, draw) => h(Part, { name, draw });
const again = (...names) => names.forEach((name) => parts[name]?.forceUpdate());
export const renderMain = () => again("main");
export const renderBar = () => again("bar");
export const renderSide = () => again("side", "changes", "budgets", "said");
