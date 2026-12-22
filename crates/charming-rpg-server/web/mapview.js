// Pan and zoom, which change only a transform, so nothing is drawn again.
import { session } from "./app.js";
import { render } from "./play.js";
import { sizeFinds, CELL, FIT_SAME, KNOWN_LEAST, KNOWN_WHOLE, POINT, TAP, ZOOM_MAX, ZOOM_MIN, ZOOM_STEP } from "./mapgeometry.js";
import { findSeated } from "./mapfind.js";
import { inRuns } from "./mapfog.js";
import { state, view } from "./mapstate.js";
import { drawGround } from "./maptiles.js";

// Pan and zoom change only a transform, so nothing is drawn again.

export function showView() {
  state.parts.world.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.k})`;
  sizeFinds(view.k);
  state.onView?.();
  state.parts.percent.textContent = `${Math.round(view.k * 100)}%`;
}

/** How much of the frame's height shows: all of it, but on a phone with the
 * sheet of actions open over its lower part, only what is above the sheet,
 * where the player's token and what is near it must be (see A phone in
 * Playing in docs/page/playing.md). With the sheet shut, `reserve` keeps
 * the room it will cover on the player's turn, as a map fitted on the token
 * does; without it, all of the frame is the map's. `clearOfBar` counts the
 * zoom bar lifted above the sheet as covering too. */
function shownHigh({ reserve = true, clearOfBar = false } = {}) {
  const { stage } = state.parts;
  const high = stage.clientHeight;
  // The sheet, or where it will come on the player's turn, over the dock's
  // top by 40% of the screen, so a map fitted before the turn has what the
  // sheet will cover left clear, and nothing moves as it comes
  const sheet = document.querySelector(".actions-sheet.open");
  const dock = document.querySelector(".turn-dock");
  const top = sheet ? sheet.getBoundingClientRect().top : dock && reserve ? dock.getBoundingClientRect().top - innerHeight * 0.4 : null;
  if (top === null) {
    return high;
  }
  // The zoom bar is lifted above the sheet (see `liftMapControls` in play.js),
  // so it covers the map's foot: what it covers is not in sight either
  const bar = clearOfBar ? document.querySelector(".map-view-buttons")?.offsetHeight ?? 0 : 0;
  const covered = stage.getBoundingClientRect().bottom - (top - bar - 6);
  // Never so little that the map is a strip
  return covered > 0 ? Math.max(Math.min(high, TAP * 4), high - covered) : high;
}

/** What of the map the viewer knows, with the creatures they see, as a box
 * on the map's own drawing: the cells their side sees now or remembers, for
 * a player, or the GM seeing as a character; for the GM, those the party
 * knows (see `known` in the overlay in docs/API.md). A cell of room about it,
 * and never less than a room's width, so a party in one small chamber is not
 * shown at a cell the size of a door. `null` where the whole map is known,
 * or has no fog, or the box is nearly all of the map: the whole map fits. */
function knownBox() {
  const { shape, map } = state;
  const sight = map.sight;
  let cells;
  if (sight) {
    const all = (key) => Object.values(sight[key]).flatMap(inRuns);
    cells = [...all("visible"), ...all("remembered"), ...inRuns(sight.own)];
  } else if (session.gm && state.seeAs == null && session.overlay?.known) {
    cells = inRuns(session.overlay.known);
  } else {
    return null;
  }
  const creatures = sight ? map.tokens.filter((t) => t.at && t.kind !== "scenery") : [];
  const points = [
    ...cells.flatMap((c) => shape.outline(c).map(([x, y]) => ({ x, y }))),
    ...creatures.map((t) => shape.centre(t.at)),
  ];
  if (points.length === 0) {
    return null;
  }
  const unit = shape.unitWidth ?? CELL;
  const box = {
    left: Math.min(...points.map((p) => p.x)) - unit,
    right: Math.max(...points.map((p) => p.x)) + unit,
    top: Math.min(...points.map((p) => p.y)) - unit,
    bottom: Math.max(...points.map((p) => p.y)) + unit,
  };
  // At least a room's width each way, about the middle of what is known, and
  // not out past the map, which the frame would show as beige
  const least = unit * KNOWN_LEAST;
  for (const [from, to, size] of [["left", "right", shape.width], ["top", "bottom", shape.height]]) {
    const more = Math.max(0, least - (box[to] - box[from])) / 2;
    box[from] -= more;
    box[to] += more;
    const shift = box[from] < 0 ? -box[from] : Math.min(0, size - box[to]);
    box[from] = Math.max(0, box[from] + shift);
    box[to] = Math.min(size, box[to] + shift);
  }
  const wideBy = (box.right - box.left) / shape.width;
  const highBy = (box.bottom - box.top) / shape.height;
  return wideBy >= KNOWN_WHOLE && highBy >= KNOWN_WHOLE ? null : box;
}

export function fit(asked) {
  if (!state.shape || !state.parts) {
    return;
  }
  const { clientWidth: wide, clientHeight: high } = state.parts.stage;
  if (!wide || !high) {
    return;
  }
  // The view as Fit found it, to know whether it is the frame Fit would give
  const was = { x: view.x, y: view.y, k: view.k, fitted: view.fitted };
  const pad = 16;
  const { width: mapWide, height: mapHigh } = state.shape;
  const scaleFor = (box, room) =>
    Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.min((wide - pad) / (box.right - box.left), (room - pad) / (box.bottom - box.top))));
  // The box in the middle of the frame, never so far that the map's edge is
  // in the middle of it with the rest empty
  const place = (box, k, room) => {
    view.k = k;
    view.x = covering(wide / 2 - ((box.left + box.right) / 2) * k, wide, mapWide * k);
    view.y = covering(room / 2 - ((box.top + box.bottom) / 2) * k, room, mapHigh * k);
  };
  const entire = { left: 0, top: 0, right: mapWide, bottom: mapHigh };
  // What the viewer knows of the map is what fits, as the party's own
  // sight is: a cellar of black round a room is not shown whole
  const known = knownBox();
  // Every known cell is in the frame, in the middle of what a sheet of
  // actions over a phone's map leaves of it when it is open, and in the
  // whole frame when it is not
  const room = session.gm ? high : shownHigh({ reserve: false });
  place(entire, scaleFor(entire, high), high);
  const wholeK = view.k;
  // A player's map too big to fit at a size a finger can tap, as a fen on a
  // phone, or a known part which would need cells under it: as big as a tap
  // needs, on their own token. Fit pressed again shows the whole map, cells
  // under a tap's size, and again goes back. Where a part is known and
  // fits at a tap's size or more, it is that part which fits.
  const own = !session.gm && state.map?.grid.kind !== "measured" ? state.map?.tokens.find((t) => t.yours && t.at) : null;
  const cell = state.shape.unitWidth ?? CELL;
  const frame = known ? scaleFor(known, room) : wholeK;
  const target = own && cell * frame < TAP ? "own" : known ? "known" : null;
  if (target === "known") {
    place(known, frame, room);
  }
  if (target === "own") {
    // With a mouse or trackpad the cells may be smaller than a finger's, as
    // far as takes in every creature they see (to POINT pixels, no further),
    // so the whole company is in sight and not the token alone. A touch
    // screen keeps TAP.
    view.k = Math.min(ZOOM_MAX, TAP / cell);
    if (!matchMedia("(pointer: coarse)").matches) {
      const seen = state.map.tokens.filter((t) => t.at).length;
      const floor = Math.max(frame, POINT / cell);
      while (view.k > floor && aroundOwn(own, wide, shownHigh()).members.length < seen) {
        view.k = Math.max(floor, view.k * 0.9);
      }
    }
    // On a phone, what the sheet of actions leaves of the frame is all that
    // shows, and what stands about the token must fit in that
    const shown = shownHigh();
    const { x, y } = aroundOwn(own, wide, shown);
    // Not so far that the map's edge is in the middle of the frame and the
    // rest of it empty, as a token by the map's edge would have it
    view.x = covering(wide / 2 - x * view.k, wide, mapWide * view.k);
    view.y = covering(shown / 2 - y * view.k, shown, mapHigh * view.k);
    // The room kept for the sheet is not the map's own: where the whole map
    // fits the frame at this scale and the sheet is not open, it is shown from
    // its top, not cut there to put its foot at the sheet's top, which left the
    // altar off the screen and 170px of beige below (a fifth edition scenario's
    // table of 2026-12-20, C 21, 35, 40). The sheet, as it comes, brings the
    // token into the part it leaves, as it always did
    if (view.y < 0 && mapHigh * view.k <= high && !document.querySelector(".actions-sheet.open")) {
      view.y = 0;
    }
  }
  // Pressed again, with the view already the frame it would give (to a few
  // pixels, as what is known may have grown since: then it is the new
  // frame), the whole map; and again, the frame
  const already =
    Math.abs(view.k - was.k) <= was.k * 0.01 && Math.abs(view.x - was.x) <= FIT_SAME && Math.abs(view.y - was.y) <= FIT_SAME;
  if (target && asked && was.fitted === target && already) {
    place(entire, wholeK, high);
    view.fitted = "whole";
  } else {
    view.fitted = target;
  }
  if (asked) {
    view.adjusted = false;
  }
  showView();
  if (asked) {
    findSeated();
  }
}

/** The middle of the frame, at the scale `view.k`, for a player's own token
 * and as many of the others they see as it holds, the nearest first: so
 * what stands about the token which came in is in sight, not only the token. */
function aroundOwn(own, wide, high) {
  const room = ((state.shape.unitWidth ?? CELL) / 2) * view.k + 8;
  const at = state.shape.centre(own.at);
  const box = { left: at.x, right: at.x, top: at.y, bottom: at.y };
  const members = [at];
  const others = state.map.tokens
    .filter((t) => t !== own && t.at)
    .map((t) => ({ spot: state.shape.centre(t.at) }))
    .map((o) => ({ ...o, away: Math.hypot(o.spot.x - at.x, o.spot.y - at.y) }))
    .sort((a, b) => a.away - b.away);
  for (const { spot } of others) {
    const next = {
      left: Math.min(box.left, spot.x),
      right: Math.max(box.right, spot.x),
      top: Math.min(box.top, spot.y),
      bottom: Math.max(box.bottom, spot.y),
    };
    if ((next.right - next.left) * view.k + 2 * room > wide || (next.bottom - next.top) * view.k + 2 * room > high) {
      break;
    }
    Object.assign(box, next);
    members.push(spot);
  }
  return { x: (box.left + box.right) / 2, y: (box.top + box.bottom) / 2, members };
}

/** Where a map `size` long starts in a frame `room` long, as near `at` as
 * keeps the frame full of it: where it cannot, the middle. */
function covering(at, room, size) {
  return size <= room ? (room - size) / 2 : Math.min(0, Math.max(room - size, at));
}

/** A player's own token which is about to leave what is in sight as it moves
 * is brought back in by panning as little as does it, each way it is out and
 * no other, to two cells (a third of the frame at most) from the edge, at the
 * same scale, and never past the map's own edge; a move within the frame
 * moves nothing, so the cells stay under the pointer. */
export function keepOwnInSight() {
  if (session.gm || !state.shape || !state.parts) {
    return;
  }
  const own = state.map?.tokens.find((t) => t.yours && t.at);
  if (!own) {
    return;
  }
  const wide = state.parts.stage.clientWidth;
  const high = shownHigh();
  const { x, y } = state.shape.centre(own.at);
  const left = view.x + x * view.k;
  const top = view.y + y * view.k;
  const side = (state.shape.unitWidth ?? CELL) * view.k;
  const half = side / 2;
  // Brought in to a margin, which is a little more than the edge it left by,
  // so the next step does not need it again
  const toward = (at, room) => {
    if (at >= half && at <= room - half) {
      return 0;
    }
    const margin = Math.min(side * 2, room / 3);
    return at < half ? margin - at : room - margin - at;
  };
  const moveX = toward(left, wide);
  const moveY = toward(top, high);
  if (moveX !== 0 || moveY !== 0) {
    view.x = covering(view.x + moveX, wide, state.shape.width * view.k);
    view.y = covering(view.y + moveY, high, state.shape.height * view.k);
    showView();
  }
}

/** As the sheet of actions comes over a phone's map, a player's own token
 * which it would cover, or leave at its edge, is brought to the middle of
 * what is left above it, at the same scale, so they and what is near them are
 * in sight as they choose. A token already in sight, a cell and a half from
 * the edges, moves nothing, so what was under a finger stays under it. */
export function clearOfSheet() {
  if (session.gm || !state.shape || !state.parts) {
    return;
  }
  const own = state.map?.tokens.find((t) => t.yours && t.at);
  if (!own) {
    return;
  }
  const wide = state.parts.stage.clientWidth;
  // Whether they are in sight is judged by what the sheet leaves, as it
  // always was: a token already in sight moves nothing, though the zoom bar
  // lies over the map's foot. Where they are not, they are framed above the
  // bar too
  const high = shownHigh();
  const side = (state.shape.unitWidth ?? CELL) * view.k;
  const margin = Math.min(side * 1.5, high / 3);
  // Their token, and the others which fit about it in what is left, are all
  // in sight, as `fit` frames them
  const { members } = aroundOwn(own, wide, high);
  const { x, y } = aroundOwn(own, wide, shownHigh({ clearOfBar: true }));
  const out = members.some((spot, i) => {
    const left = view.x + spot.x * view.k;
    const top = view.y + spot.y * view.k;
    const edge = i === 0 ? margin : side / 2;
    return left < edge || top < edge || left > wide - edge || top > high - edge;
  });
  if (out) {
    view.x = wide / 2 - x * view.k;
    view.y = high / 2 - y * view.k;
    showView();
  }
}

export function zoomTo(k, cx, cy) {
  const next = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, k));
  view.x = cx - ((cx - view.x) * next) / view.k;
  view.y = cy - ((cy - view.y) * next) / view.k;
  view.k = next;
  view.adjusted = true;
  showView();
}

export function zoomBy(factor) {
  const { clientWidth, clientHeight } = state.parts.stage;
  zoomTo(view.k * factor, clientWidth / 2, clientHeight / 2);
}

export function wheeled(event) {
  event.preventDefault();
  const box = state.parts.stage.getBoundingClientRect();
  const factor = event.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP;
  zoomTo(view.k * factor, event.clientX - box.left, event.clientY - box.top);
}

export function toggleGrid() {
  state.gridOn = !state.gridOn;
  drawGround();
}

export function toggleFold() {
  state.foldedOpen = !state.foldedOpen;
  render();
  // On a phone the panels open below the map: bring them into sight
  if (state.foldedOpen) {
    document.querySelector(".map-side")?.scrollIntoView({ block: "start" });
  }
}

/** Where the pointer is on the drawing. */
export function onDrawing(event) {
  const box = state.parts.stage.getBoundingClientRect();
  return {
    x: (event.clientX - box.left - view.x) / view.k,
    y: (event.clientY - box.top - view.y) / view.k,
  };
}
