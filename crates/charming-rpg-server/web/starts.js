// Where a character of a design's party starts (see Where the party starts
// in For a design in docs/page/making-a-character.md): a map chosen, then a cell of its picture,
// drawn as the encounter builder draws a place's map to mark cells on. The
// form is the Party's; this draws the picture and says which cell is chosen.

import { drawScenery } from "./designmap.js";
import { MapPanel } from "./map.js";
import { svg } from "./mapgeometry.js";

const same = (a, b) => a != null && b != null && String(a[0]) === String(b[0]) && String(a[1]) === String(b[1]);

export const Starts = (() => {
  /** Whether a map can be drawn to choose a cell on. */
  const drawable = (map) => Boolean(map?.grid && MapPanel.shapeOf(map.grid)?.cells().length);

  /**
   * The map's picture, with `chosen` marked, and `onPick([x, y])` called with
   * the cell clicked. `who` is the name of the one being placed, whose own
   * token is left out of those standing there now. Returns `{ node, mark }`:
   * `mark(cell)` draws another cell as chosen.
   */
  function picture(map, { chosen = null, who = "", onPick }) {
    const shape = MapPanel.shapeOf(map.grid);
    const pad = 4;
    const drawing = svg("svg", {
      class: "en-map st-map",
      viewBox: `${-pad} ${-pad} ${shape.width + pad * 2} ${shape.height + pad * 2}`,
      role: "img",
      "aria-label": `Map of ${map.name ?? "the place"}, to choose where they start on`,
    });
    const outline = (at) => shape.outline(at).map(([x, y]) => `${x},${y}`).join(" ");
    const others = (map.tokens ?? []).filter((t) => t.name !== who);
    drawScenery(drawing, shape, { ...map, zones: [], tokens: others }, shape.unitWidth * 0.38);
    const picked = svg("g", {});
    const mark = (cell) => {
      picked.replaceChildren(...(cell ? [svg("polygon", { points: outline(cell), class: "rc-picked" })] : []));
    };
    mark(chosen);
    drawing.append(picked);
    drawing.addEventListener("click", (event) => {
      const m = drawing.getScreenCTM();
      if (!m) {
        return;
      }
      const at = new DOMPoint(event.clientX, event.clientY).matrixTransform(m.inverse());
      const cell = shape.at(at.x, at.y);
      if (cell) {
        mark(cell);
        onPick(cell.map(String));
      }
    });
    return { node: drawing, mark };
  }

  return { drawable, picture, same };
})();
