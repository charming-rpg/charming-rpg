// The GM's tray: a chip dragged onto the map becomes a token there.
import { lineAt } from "./mapdoors.js";
import { edit, later, trayZone } from "./mapmoving.js";
import { state } from "./mapstate.js";
import { onDrawing } from "./mapview.js";

// The GM's tray: a chip dragged onto the map becomes a token there.

export function grabChip(event, item) {
  event.preventDefault();
  const dot = event.currentTarget.querySelector(".map-dot").cloneNode(true);
  dot.classList.add("map-ghost");
  document.body.append(dot);
  state.press = { chip: item, ghost: dot, dragging: false, startX: event.clientX, startY: event.clientY };
  state.heardAt = Date.now();
  state.press.abandon = () => end();
  const end = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", up);
    removeEventListener("pointercancel", cancel);
    const done = state.press;
    state.press = null;
    done?.ghost.remove();
    return done;
  };
  const move = (e) => {
    state.heardAt = Date.now();
    // No button down: the release went elsewhere, so the chip goes back.
    if (e.buttons === 0 && e.pointerType !== "touch") {
      cancel();
      return;
    }
    moveGhost(e);
    if (state.press) {
      state.press.dragging = true;
    }
  };
  const up = (e) => {
    dropChip(end(), e);
  };
  const cancel = () => {
    end();
    later();
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", up);
  addEventListener("pointercancel", cancel);
  moveGhost(event);
}

function moveGhost(event) {
  const ghost = state.press?.ghost;
  if (ghost) {
    ghost.style.left = `${event.clientX}px`;
    ghost.style.top = `${event.clientY}px`;
  }
}

function dropChip(done, event) {
  if (!done?.dragging) {
    return;
  }
  const entity = done.chip.id;
  const zone = trayZone(event);
  if (zone === "off_map" && done.chip.place !== "off_map") {
    return edit({ kind: "move", entity, to: "off_map" });
  }
  const box = state.parts.stage.getBoundingClientRect();
  const over = event.clientX >= box.left && event.clientX <= box.right
    && event.clientY >= box.top && event.clientY <= box.bottom;
  const point = onDrawing(event);
  // A door goes along the side of the cell nearest the drop, as the
  // Doors tool puts one, taking the wall there out from under it
  if (over && done.chip.barrier) {
    const line = lineAt(point);
    return line ? edit({ kind: "barrier", entity, map: state.map.id, ...line, clear_walls: true }) : null;
  }
  const at = over ? state.shape.at(point.x, point.y) : null;
  if (at) {
    edit({ kind: "place", entity, map: state.map.id, at });
  }
}
