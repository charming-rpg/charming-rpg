// A design's map drawn small, to choose on: what the encounter builder and
// Where the party starts both draw under their own marks.
import { svg } from "./mapgeometry.js";

/** What the map shows of itself: its cells, regions, zones and walls, and
 * who stands there now, each a token of radius `r`. */
export function drawScenery(drawing, shape, map, r) {
  const outline = (at) => shape.outline(at).map(([x, y]) => `${x},${y}`).join(" ");
  for (const at of shape.cells()) {
    drawing.append(svg("polygon", { points: outline(at), class: "en-cell", "data-cell": `${at[0]},${at[1]}` }));
  }
  for (const region of map.regions ?? []) {
    for (const at of region.cells ?? []) {
      drawing.append(svg("polygon", { points: outline(at), class: "en-region" }, svg("title", {}, region.label)));
    }
    if (region.cells?.length) {
      const { x, y } = shape.centre(region.cells[0]);
      drawing.append(svg("text", { x, y: y - shape.unitWidth * 0.3, class: "en-region-label", "text-anchor": "middle" }, region.label));
    }
  }
  for (const z of map.zones ?? []) {
    for (const at of z.cells ?? []) {
      const cell = svg("polygon", { points: outline(at), class: "en-zone" });
      // Through the style's object, as the page's policy refuses a style attribute, and
      // only a colour as the language writes one (see Zones in docs/dsl/maps.md)
      if (/^#[0-9a-fA-F]{6}$/.test(z.color ?? "")) {
        cell.style.fill = z.color;
      }
      drawing.append(cell);
    }
  }
  for (const w of map.walls ?? []) {
    if (w.points?.length) {
      const pts = w.points.map((p) => shape.corner(p)).map(({ x, y }) => `${x},${y}`).join(" ");
      drawing.append(svg("polyline", { points: pts, class: "en-wall" }));
    }
  }
  for (const t of map.tokens ?? []) {
    const { x, y } = shape.centre(t.at);
    drawing.append(svg("circle", { cx: x, cy: y, r, class: "en-token" }, svg("title", {}, t.name)));
  }
}
