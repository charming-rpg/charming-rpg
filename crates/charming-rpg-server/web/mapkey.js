// What a map's drawing says by a line or a colour, and the key which says it (see The GM's overlay in docs/page/maps.md).

/** What a wall of a map stops, as it is drawn: `"both"` (solid), `"move"`
 * (dashed: a rail or a low wall, seen over) or `"sight"` (dotted: a curtain,
 * walked through). */
export function wallKind(stops) {
  const move = (stops ?? []).includes("move");
  const sight = (stops ?? []).some((s) => s !== "move");
  return move && sight ? "both" : move ? "move" : "sight";
}

/** The map's key to what its drawing says apart by a line or a colour, for
 * the GM and the workshop (players are told what they may know): the walls
 * drawn otherwise than solid, the areas players do not see, and the names
 * of the land, each with its colour. The areas are said only while they are
 * drawn (`areasShown`). */
export function mapKey(map, areasShown = true) {
  const kinds = new Set((map.walls ?? []).map((w) => wallKind(w.stops)));
  const walls = kinds.size === 0 || (kinds.size === 1 && kinds.has("both"))
    ? ""
    : `Walls: ${[
      kinds.has("both") ? "solid stops movement and sight" : "",
      kinds.has("move") ? "dashed stops movement only" : "",
      kinds.has("sight") ? "dotted stops sight only" : "",
    ].filter(Boolean).join(", ")}`;
  const secret = areasShown && (map.regions ?? []).some((r) => r.visible === false);
  return {
    walls,
    areas: secret ? "Areas with a dashed edge are the GM's alone" : "",
    land: (map.terrain ?? []).filter((t) => t.name && t.cells?.length).map((t) => ({ name: t.label || t.name, color: t.color })),
  };
}

/** The key's words as nodes, the land's names each by a swatch of its
 * colour, as the GM's map and the workshop's drawing show them, made with
 * `h`, the page's `el` or the workshop's own. `null` where it has nothing to say. */
export function keyNodes(key, h) {
  const swatch = (c) => (c.color && /^#[0-9a-fA-F]{6}$/.test(c.color)
    ? [h("span", { className: "key-swatch", style: `background: ${c.color}` })]
    : []);
  const land = key.land.length
    ? [
      h("span", { className: "key-land" }, "Land: ", ...key.land.flatMap((c, i) => [
        i ? ", " : "",
        h("span", { className: "key-land-name" }, ...swatch(c), c.name),
      ])),
    ]
    : [];
  const lines = [key.walls, key.areas].filter(Boolean);
  return lines.length || land.length ? [...lines.map((t) => h("span", { className: "key-line" }, t)), ...land] : null;
}
