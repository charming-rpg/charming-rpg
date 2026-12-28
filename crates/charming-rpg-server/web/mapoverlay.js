// The GM's overlay and the triggers shown on the map (see The GM's overlay in docs/page/maps.md).
import { refresh } from "./actions.js";
import { button, el, session } from "./app.js";
import { cellShade } from "./mapaim.js";
import { drawLegend, stretches } from "./mapdraw.js";
import { inRuns } from "./mapfog.js";
import { areaCells, areaName, namesOnMap, propBoxes, svg } from "./mapgeometry.js";
import { edit } from "./mapmoving.js";
import { overlaySwitches, state } from "./mapstate.js";
import { editTrigger } from "./maptriggers.js";

// The GM's overlay (see The GM's overlay in docs/page/maps.md).

/** The GM's switches. */
export function overlayOptions(field) {
  const named = [
    ["hidden", "Hidden things"],
    ["regions", "Regions"],
    ["walls", "Walls and barriers"],
    ["terrain", "Terrain"],
    ["triggers", "Triggers"],
    ["light", "Light"],
    ["senses", "A character's senses"],
  ];
  const switches = named.map(([key, label]) => {
    const box = el("input", {
      type: "checkbox",
      checked: overlaySwitches[key],
      onchange: () => {
        overlaySwitches[key] = box.checked;
        if (key === "senses") {
          refresh();
        }
        drawOverlay();
        drawLegend();
      },
    });
    return field(label, box);
  });
  const who = el(
    "select",
    {
      ariaLabel: "Whose senses",
      onchange: () => {
        session.overlayCharacter = who.value ? Number(who.value) : null;
        refresh();
      },
    },
    ...state.characters.map((t) => el("option", { value: String(t.id) }, t.name)),
  );
  session.overlayCharacter ??= state.characters[0]?.id ?? null;
  who.value = String(session.overlayCharacter);
  return [...switches, field("Whose", who)];
}

const SENSE_MARKS = ["map-sense-a", "map-sense-b", "map-sense-c", "map-sense-d"];

/** What only the GM sees, drawn from what only the GM is sent. */
export function drawOverlay() {
  const data = state.seeAs == null ? session.overlay : null;
  const on = overlaySwitches;
  state.parts.standing.classList.toggle("map-hide-hidden", !on.hidden);
  state.parts.scenery.classList.toggle("map-hide-hidden", !on.hidden);
  // What the names keep off, so they move when a mark or a prop does
  const taken = data && (on.terrain || on.regions) ? propBoxes() : [];
  const drawn = JSON.stringify([state.map.grid, data, on, session.triggers, taken]);
  if (drawn === state.drawnOverlay) {
    return;
  }
  state.drawnOverlay = drawn;
  const shapes = [];
  // The names are drawn over the walls, in a layer of their own
  const names = [];
  if (!data) {
    state.parts.overlay.replaceChildren();
    state.parts.overlayNames.replaceChildren();
    return;
  }
  // A name kept off the other areas shown, as a square's off its well
  // A region written as an area, a circle or a square, by its cells
  const cellsOf = (area) => (area.cells?.length ? area.cells : areaCells(area.area));
  const shown = [...(on.terrain ? data.terrain : []), ...(on.regions ? data.regions : [])];
  const others = (area) => shown.filter((other) => other !== area).flatMap(cellsOf);
  if (on.terrain) {
    for (const land of data.terrain) {
      const cells = land.cells ?? [];
      shapes.push(...cells.map((c) => cellShade(c, "map-overlay-land")));
      if (cells[0]) {
        names.push(areaName(cells, land.label, "map-overlay-name", others(land), taken));
      }
    }
  }
  if (on.regions) {
    for (const region of data.regions) {
      const cells = cellsOf(region);
      const kind = region.visible ? "map-overlay-region" : "map-overlay-region map-overlay-secret";
      shapes.push(...cells.map((c) => cellShade(c, kind)));
      if (cells[0]) {
        names.push(areaName(cells, region.label, "map-overlay-name", others(region), taken));
      }
    }
  }
  if (on.triggers) {
    shapes.push(...(session.triggers ?? []).flatMap((t) => triggerMark(t)));
  }
  if (on.light) {
    const levels = Object.keys(data.light).map(Number);
    const most = Math.max(1, ...levels);
    for (const [level, runs] of Object.entries(data.light)) {
      for (const cell of inRuns(runs)) {
        const shade = cellShade(cell, Number(level) > 0 ? "map-overlay-lit" : "map-overlay-dark");
        shade.style.opacity = String(Number(level) > 0 ? 0.25 + (0.4 * Number(level)) / most : 0.35);
        shapes.push(shade);
      }
    }
  }
  if (on.senses && data.senses) {
    Object.entries(data.senses).forEach(([sense, runs], i) => {
      const mark = SENSE_MARKS[i % SENSE_MARKS.length];
      shapes.push(...inRuns(runs).map((cell) => {
        const shade = cellShade(cell, `map-overlay-sense ${mark}`);
        shade.dataset.sense = sense;
        return shade;
      }));
    });
  }
  if (on.walls) {
    const strokes = (line, kind) => stretches(line).map(([from, to]) =>
      svg("line", { x1: from.x, y1: from.y, x2: to.x, y2: to.y, class: kind })
    );
    const kindOf = (stops) => {
      const move = stops.includes("move");
      const see = stops.some((s) => s !== "move");
      return `map-overlay-wall${move ? " stops-move" : ""}${see ? " stops-senses" : ""}`;
    };
    for (const wall of data.walls) {
      shapes.push(...strokes(wall, kindOf(wall.stops)));
    }
    for (const barrier of data.barriers) {
      const secret = barrier.hidden ? " map-overlay-secret-door" : "";
      shapes.push(...strokes(barrier, `${kindOf(barrier.stops)}${secret}`));
    }
  }
  state.parts.overlay.replaceChildren(
    svg("svg", { class: "map-overlay-marks", width: state.shape.width, height: state.shape.height }, ...shapes),
  );
  state.parts.overlayNames.replaceChildren(...names);
  namesOnMap(state.parts.overlayNames);
}

// Triggers (see Triggers in docs/engine/maps.md). Only the GM is sent any of this.

/** A trigger's area, and a pin, on the map of `shape`. A spent one, or one
 * switched off, is pale. */
export function triggerMark(trigger, shape = state.shape) {
  const pale = trigger.spent || !trigger.enabled ? " is-spent" : "";
  const shades = trigger.cells.map((c) => cellShade(c, `map-overlay-trigger${pale}`, shape));
  if (!trigger.pin) {
    return shades;
  }
  const { x, y } = shape.centre(trigger.pin);
  const pin = svg(
    "g",
    // Beside the middle of the cell, off whatever stands there, and at
    // its lower left, as a token's badges (Prone, say) are at its upper
    // right and the overlay is drawn above the tokens
    { class: `map-trigger-pin${pale}`, "data-trigger": trigger.id, transform: `translate(${x - 15} ${y + 14})` },
    svg("title", {}, trigger.note ? `${trigger.label}: ${trigger.note}` : trigger.label),
    svg("path", { d: "M0 0 C-8 -9 -8 -20 0 -20 C8 -20 8 -9 0 0 Z" }),
    svg("circle", { cy: -13, r: 3 }),
  );
  return [...shades, pin];
}

const TRIGGER_WHEN = {
  enter: "Someone arrives",
  leave: "Someone leaves",
  stop: "Someone stops",
  step: "Each step",
  turn: "A turn starts",
  turn_end: "A turn ends",
  sees: "Someone sees it",
  action: "Someone does something",
};

/** The **Triggers** tool: every trigger on this map. */
export function triggerOptions() {
  const list = session.triggers ?? [];
  if (list.length === 0) {
    return [el("p", { className: "map-empty" }, "No triggers on this map yet.")];
  }
  const send = (body) => edit({ kind: "trigger", map: state.map.id, ...body });
  const rows = list.map((t) => {
    const standing = !t.enabled ? "off" : t.spent ? "spent" : "on";
    const named = (text, label, onclick) => {
      const b = button(text, onclick);
      b.ariaLabel = `${label} ${t.label}`;
      return b;
    };
    const row = el(
      "div",
      { className: `map-trigger map-trigger-${standing}` },
      el("strong", {}, t.label),
      el("span", { className: "map-trigger-state" }, standing),
      el("span", {}, `${TRIGGER_WHEN[t.on]}, ${t.place || "anywhere"}, ${t.who}${t.stop ? ", stops them" : ""}`),
      t.does ? el("span", { className: "map-trigger-does" }, t.does) : null,
      t.note ? el("span", { className: "map-trigger-note" }, t.note) : null,
      el(
        "div",
        { className: "buttons" },
        named("Edit", "Edit", () => editTrigger(t)),
        named(t.enabled ? "Switch off" : "Switch on", t.enabled ? "Switch off" : "Switch on", () =>
          send({ id: t.id, set: { enabled: !t.enabled } })),
        t.spent ? named("Set again", "Set again", () => send({ id: t.id, rearm: true })) : null,
        named("Remove", "Remove", () => send({ id: t.id, remove: true })),
      ),
    );
    row.dataset.trigger = t.id;
    return row;
  });
  return [el("div", { className: "map-trigger-list" }, ...rows)];
}
