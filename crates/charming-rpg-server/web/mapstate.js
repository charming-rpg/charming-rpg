// What the map is doing (see Drawing the map in docs/page/maps.md): its parts, the map shown, the tool in hand, the
// pointer's press and the choices of this viewer, held in one place for every part of the map to read and set.
import { session } from "./app.js";

// What the GM's overlay draws, the first on by default as Maps in docs/engine/maps.md has it.
export const overlaySwitches = { hidden: true, regions: false, walls: false, terrain: false, triggers: true, light: false, senses: false };

// The GM's own Regions switch, kept while a world to draw a design's maps
// in shows the areas' names, or null in any other world
let ownRegions = null;

/** Regions on in a world made to draw a design's maps in, as the designer
 * is placing the areas, and the GM's own choice again in any other (see
 * The GM's overlay in docs/page/maps.md). */
export function overlayWhileDrawing(drawing) {
  if (drawing && ownRegions === null) {
    ownRegions = overlaySwitches.regions;
    overlaySwitches.regions = true;
  } else if (!drawing && ownRegions !== null) {
    overlaySwitches.regions = ownRegions;
    ownRegions = null;
  }
}

/** How long a drag goes unheard before the page stops holding its redraws
 * for it, as a release which never came (see Drawing the page in PAGE.md).
 * A button held still sends nothing, so this is the longest a held drag may
 * be still while the world changes. */
export const HOLD_MS = 4000;

// Each token's element, and where it is drawn, by entity id.
export const tokens = new Map();

// Pan and zoom: `k` times the drawing, then `x` and `y` on the screen.
// `fitted` is how a map was last fitted by `fit`: on what the viewer knows of
// it ("known"), on a player's own token where that is too big for a tap
// ("own"), or whole ("whole"), and null if the whole map is what fits
export const view = { x: 0, y: 0, k: 1, adjusted: false, fitted: null };

// What the GM's Walls tool is doing: where a run has got to, and what it
// stops. `land` and `areas` are what the others paint.
export const drawing = {
  from: null,
  // Whether the run has drawn a wall yet
  drawn: false,
  // The wall the run started on, if it did, which a second click there
  // removes, whatever the run's own line now covers
  startWall: null,
  stops: ["move", "senses"],
  land: { name: "", color: "#6b5a3a", off: false, kind: "terrain", ground: "" },
  // How Land and Areas paint: `brush` drags over cells, `fill` paints what
  // is joined to the cell clicked, `box` a dragged rectangle
  how: "brush",
  // A wall of the map's tile sets new walls are drawn with, or none
  look: "",
  area: { label: "", hidden: false, off: false },
  fog: { revealed: true },
  layer: { name: "", sense: "", above: false },
  mark: { layer: "", text: "", icon: "pin" },
  pen: { kind: "line", color: "#b5482c", text: "", secret: false },
  door: "",
  doorName: "",
  // What is chosen for a new door of each kind, by its kind
  doorValues: {},
  doorNext: "",
  painted: [],
};

export const pinch = new Map();

// What the GM has chosen to act on together, by id: the world list's ticks,
// so a box dragged on the map and a tick box say the same thing.
const alone = new Set();

export const many = {
  get set() {
    return session?.selected ?? alone;
  },
  has: (id) => many.set.has(id),
  add: (id) => many.set.add(id),
  delete: (id) => many.set.delete(id),
  clear: () => many.set.clear(),
  get size() {
    return many.set.size;
  },
  [Symbol.iterator]: () => many.set[Symbol.iterator](),
};

// How to put right the GM's own edits on this page, the last one last.
export const undos = [];

export const UNDO_LIMIT = 50;

// Tile sets (see Tile sets in docs/dsl/maps.md): the server's listing, fetched once
// for the page, and each picture once, as a map uses it. `ready` counts
// what has arrived, so the ground is drawn again as each picture does.
export const tiles = { sets: null, asked: null, pictures: new Map(), ready: 0 };

// How finely a ground's edge is worked out, in pixels to a unit of the
// drawing: a cell's edge is blended over a fifth of a cell, which needs
// no more.
export const MASK_SCALE = 0.5;

export const MASK_PIXELS = 4_000_000;

/** What the map is doing, its parts and its choices, for every part to read and set. */
export const state = {
  // Whether a drag moves one token, though several are chosen
  dragAlone: false,
  // The drawing's elements, which outlive every redraw of the page.
  pane: null,
  parts: null,
  // The map being shown, and the text of it, to tell whether it has changed.
  map: null,
  shape: null,
  /** Whether the numbers which tell things of one name apart are hidden,
   * and each numbered name's plain form (see `numbers` below). */
  numbers: { hidden: false, plain: new Map() },
  drawnText: null,
  // The site the GM's Sites tool is moving, by name, to the next cell
  // clicked
  movingSite: null,
  drawnGround: null,
  drawnWalls: null,
  drawnFog: null,
  drawnLayers: null,
  drawnOverlay: null,
  // This viewer's own choices, which change nothing in the game: which layers
  // are off, and how strongly the GM has each. Kept in this browser.
  layerChoices: { off: {}, opacity: {} },
  layerChoicesOf: null,
  // The GM, looking as this character does (see `?as=` in docs/API.md).
  seeAs: null,
  // The GM's chosen character, and the map they were on at the last read
  chosenOn: null,
  // The GM's table as the last read had it, to say where one just chosen was
  tableThen: null,
  drawnTray: null,
  gridOn: true,
  // What the pointer is doing, if anything.
  press: null,
  // When the pointer was last heard of, by a press (see `HOLD_MS`).
  heardAt: 0,
  // The tool in hand: `select`, `ruler` or `ping`, and the GM's.
  tool: "select",
  // A ruler being laid: its corners, where it ends, and what that measures.
  ruler: null,
  // An action asking for a point, path or area, while one is being chosen.
  aiming: null,
  // What an action pointed at in a list would act on, and the button pointed
  // at, so a list drawn again under the pointer does not leave it marked
  targeted: { ids: new Set(), from: null },
  // The cells of the map by their numbers, for what the server sends as runs.
  numberedCells: null,
  // The characters there are to look as, from the last look as the GM.
  characters: [],
  // The edits sent and not yet answered, which Undo waits for, so an edit
  // undone at once is undone, not missed.
  editing: Promise.resolve(),
  // A chosen token being stepped by the keyboard.
  stepping: null,
  // Whether the map was told something while it was being stepped, which is
  // kept but not yet drawn.
  behind: false,
  // Whether the map is to be fitted to its frame once drawn: a new map, or
  // one of a new size, and not each time something on it moves.
  fitDue: false,
  // Called as the view changes, for what is drawn at the frame's edge
  onView: null,
  // The token keyboard focus was on, to put it back after a redraw.
  focused: null,
  // The world the map shown is of, by its address: another world's map says
  // nothing of the last one's.
  world: null,
  // The moves being animated, which a redraw waits for.
  moving: Promise.resolve(),
  // A map being opened, until it is drawn with its tiles' pictures: what ends
  // the measure of its wait (see `measure.js`).
  opening: null,
  foldedOpen: false,
  /** The marks' notes, over the walls and doors, in a box for each layer
   * which is on, so a layer turned off or faded takes its notes with it, and
   * clear of the tokens, which are drawn again as they move. */
  drawnNotes: null,
  // The notes opened whole by a click, by their words
  openNotes: new Set(),
  carded: null,
  cardBox: null,
};
