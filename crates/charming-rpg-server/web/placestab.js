// The workshop's Places and maps tab (see Places and maps in PAGE.md): the
// design's places and their maps, each with where it is written, and Add a
// place, which is how a map is added. It lists what the design's files say,
// as the Encounters tab lists encounters, and makes a place by the form the
// guide's third step has (`Guide.placeForm`). Each place with a map has
// its picture, as Blocks and maps draws it (`MapPictures`).
import { DrawPanel } from "./designdraw.js";
import { Guide } from "./guide.js";
import { Dom, Fragment, h, hbutton, hnamed, render } from "./vdom.js";

export const PlacesTab = (() => {
  /** A map block's grid in words, e.g. "Square, 20 by 15, 5 to a cell", or
   * "No map" for a place with none. */
  function gridWords(m) {
    if (!m.grid || m.grid === "none") {
      return "No map";
    }
    const kind = m.grid === "hex" ? `Hex, ${m.orientation ?? "flat"}` : m.grid.charAt(0).toUpperCase() + m.grid.slice(1);
    return `${kind}, ${m.columns} by ${m.rows}${m.scale ? `, ${m.scale} to a cell` : ""}`;
  }

  /** A site on a map, by what it leads to, what it is and where, e.g.
   * "Millford, a town, at 4, 9", the place it leads to a link to its block. */
  function siteItem(ctx, site, places, maps) {
    const to = places.find((p) => p.key === site.to);
    const called = site.label ?? to?.name ?? maps.find((m) => m.key === site.to)?.name ?? site.to ?? site.name;
    const what = site.icon && site.icon !== "pin" ? `, a ${site.icon}` : "";
    const where = site.at ? `, at ${site.at[0]}, ${site.at[1]}` : "";
    return h(
      "li",
      { key: site.name },
      to ? hnamed(hbutton(called, () => ctx.openBlocks(to.path, to.line), "small"), `Open ${called} in the blocks`) : h("span", null, called),
      h("span", { className: "hint" }, `${what}${where}`),
    );
  }

  /** Whether the design has a place with a map, as its files say. */
  function hasMap(ctx) {
    return Guide.mapsOf(ctx).some((m) => m.grid && m.grid !== "none");
  }

  /**
   * The tab. `ctx` has the workshop's `el`, `api`, `id`, `files`, `setFile`,
   * `call`, `keep`, `goTo`, `drawMaps`, `told`, and `readMaps`, `picture`
   * and `picturesStale` for the maps' pictures. It is drawn by Preact into
   * its root, an element the workshop shows and hides.
   */
  function view(ctx) {
    const root = ctx.el("div", { className: "pl-view" });
    root.hidden = true;
    let guide = null;
    // What went wrong in reading where the design is, or null
    let failure = null;
    // The form which adds a place, made once for each reading, so what is
    // typed in it stays as the tab is drawn again
    let made = null;
    // The place whose map is being drawn on here, by its key
    let drawing = null;

    const read = async () => {
      try {
        // The maps' pictures read beside it, so they come with the list
        [guide] = await Promise.all([ctx.api(`/designs/${ctx.id()}/guide`), ctx.readMaps?.()]);
        failure = null;
      } catch (e) {
        failure = e.message ?? String(e);
      }
      made = Guide.placeForm(ctx, guide, async (text) => {
        await ctx.keep();
        await read();
        ctx.told(text);
        draw();
      });
    };

    const open = (key) => {
      drawing = key;
      draw();
    };

    const draw = () => {
      const maps = Guide.mapsOf(ctx);
      const on = drawing ? ctx.mapEntry?.(drawing) : null;
      const places = guide?.steps.find((s) => s.id === "places")?.items ?? [];
      const mappable = (guide?.place_types ?? []).length > 0;
      const rows = places.map((i) => {
        const m = maps.find((x) => x.key === i.key);
        const called = i.name ?? m?.name ?? i.key;
        const picture = m?.grid && m.grid !== "none" ? ctx.picture?.(i.key, (key) => open(key)) : null;
        const seen = m?.description ?? (m ? null : Guide.entityAt(ctx, i.path, i.line)?.description);
        return h(
          "li",
          { key: i.key, className: picture ? "pl-pictured" : undefined },
          h(
            "div",
            { className: "pl-place" },
            hnamed(hbutton(called, () => ctx.openBlocks(i.path, i.line), "small"), `Open ${called} in the blocks`),
            h("span", { className: "hint" }, ` ${m ? gridWords(m) : "No map"}`),
            !m && mappable ? " " : null,
            !m && mappable
              ? hnamed(
                  hbutton(
                    "Draw a map",
                    async () => {
                      try {
                        Guide.withMap(ctx, i.path, i.line, maps.find((x) => x.scale)?.scale ?? "5");
                        await ctx.keep();
                        await read();
                        ctx.told(`${called} has a map now, 12 by 12: draw on it here, or Draw the maps to walk it in a test world.`);
                        draw();
                      } catch (e) {
                        failure = e.message ?? String(e);
                        draw();
                      }
                    },
                    "small",
                  ),
                  `Draw a map for ${called}`,
                )
              : null,
            seen ? h("p", { className: "pl-seen" }, seen) : null,
            m?.sites?.length ? h("ul", { className: "pl-sites", "aria-label": `Sites on ${called}` }, ...m.sites.map((site) => siteItem(ctx, site, places, maps))) : null,
          ),
          picture,
        );
      });
      render(
        h(
          Fragment,
          null,
          h("h2", null, "Places and maps"),
          h("p", { className: "hint" }, "A place is where something happens, and most have a map. Add a place makes a place and its map, and writes it into the design."),
          h("p", { className: failure ? "said error" : "said", role: "status" }, failure),
          h(
            "div",
            { className: "pl-list" },
            h("h3", null, `The design's places (${rows.length})`),
            ctx.picturesStale?.() ? h("p", { className: "hint", role: "status" }, "Pictures as last read: the design has errors, so its maps cannot be read again until it has none.") : null,
            rows.length ? h("ul", { className: "pl-places" }, ...rows) : h("p", { className: "hint" }, "It has no place yet: a scenario happens somewhere."),
            places.some((i) => !maps.some((x) => x.key === i.key)) ? h("p", { className: "hint" }, "A place with no map: its creatures and things stand in no particular spot.") : null,
            h("p", { className: "hint" }, "Draw on a map here: press Open in the map tools under its picture, for walls, land, areas and light, written into the design as you draw, with no test world."),
            h("p", null, hbutton("Draw the maps", () => ctx.drawMaps()), h("span", { className: "hint" }, " Makes a test world to walk the maps in, with doors too, and takes them back into the design.")),
            h("p", { className: "hint pl-triggers" }, "A map's triggers, a reminder, a trap, a door or a fight, are made in a test world, with the Triggers tool: press Draw the maps, then Triggers."),
          ),
          on
            ? h(DrawPanel, { key: drawing, ctx: { ...ctx, redraw: draw }, entry: on, stale: ctx.picturesStale?.(), onClose: () => open(null) })
            : null,
          h("div", { className: "pl-add" }, made ? h(Dom, { node: made.node }) : h("p", { className: "hint" }, "This game has no maps: its places are written in the text, and its creatures and things stand in no particular spot.")),
        ),
        root,
      );
    };

    const shown = async (step = null) => {
      await read();
      draw();
      // The form's first field, where Add a place was asked for
      if (step === "add") {
        made?.focus();
      }
    };
    return { root, shown, hasMap: () => hasMap(ctx) };
  }

  return { view, hasMap };
})();
