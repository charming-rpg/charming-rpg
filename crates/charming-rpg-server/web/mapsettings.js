// The Maps dialog: the GM's maps, their settings and tile sets.
import { refresh } from "./actions.js";
import { button, dialog, el, session } from "./app.js";
import { ordinal, show } from "./dialogs.js";
import { fromServer } from "./mapgeometry.js";
import { addMap } from "./entities.js";
import { dropChoice, edit, keepDropChoice } from "./mapmoving.js";
import { state, tiles, view } from "./mapstate.js";
import { groundsOf, looksOf, tileSets } from "./maptiles.js";

/** Choosing a map, and its settings (see Tools for the GM in docs/page/maps.md). */
export function openMaps() {
  const all = session.allMaps ?? [];
  const picker = el("select", {}, ...all.map((m) => el("option", { value: String(m.id) }, `${m.name} (${m.grid})`)));
  picker.ariaLabel = "Which map";
  picker.value = String(session.mapId ?? all[0]?.id ?? "");
  const body = el("div", { className: "map-settings" });
  picker.onchange = () => fill();
  const fill = async () => {
    const id = Number(picker.value);
    written.replaceChildren();
    const held = await fromServer(`/maps/${id}`);
    body.replaceChildren(mapSettings(held));
  };
  // The map as it is now, as a `map` block, to take into a scenario (see
  // Exporting a map in docs/engine/maps.md)
  const written = el("div", { className: "map-hcl" });
  const asHcl = button("As text for a scenario", async () => {
    const id = Number(picker.value);
    const name = all.find((m) => m.id === id)?.name ?? "map";
    try {
      const text = new TextDecoder().decode(await fromServer(`/maps/${id}/hcl`, { binary: true }));
      const box = el("textarea", { readOnly: true, rows: 12, value: text });
      box.ariaLabel = "The map as text for a scenario";
      const file = `${name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_|_$/g, "") || "map"}.charmrpg`;
      written.replaceChildren(
        el("p", { className: "hint" }, "Its grid, light, fog, tile sets, entries, walls, terrain, grounds and regions, to paste into a scenario's map. Its layers, triggers and doors are kept as the scenario has them."),
        box,
        button("Copy", () => navigator.clipboard?.writeText(text), "small"),
        button("Download", () => {
          const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
          const a = el("a", { href: url, download: file });
          document.body.append(a);
          a.click();
          a.remove();
          setTimeout(() => URL.revokeObjectURL(url), 1000);
        }, "small"),
      );
    } catch (e) {
      written.replaceChildren(el("p", { className: "problem" }, e.message));
    }
  }, "small");
  // Where the GM may add one, as The world tab allows (the same form)
  const add = session.table?.place_types?.length ? button("Add a map...", addMap, "small") : null;
  // What a drop of the GM's does where a walk would matter, kept for this
  // world in this browser (see Actions on the map in PAGE.md)
  const drops = el(
    "select",
    {},
    el("option", { value: "ask" }, "Ask me"),
    el("option", { value: "walk" }, "Walk it by the rules"),
    el("option", { value: "place" }, "Place it, spending no movement"),
  );
  drops.ariaLabel = "When I drop a token in a fight or on a trigger";
  drops.value = dropChoice();
  drops.onchange = () => keepDropChoice(drops.value);
  show(
    "Maps",
    el("label", { className: "map-option" }, "Map", picker),
    body,
    el("label", { className: "map-option" }, "When I drop a token in a fight or on a trigger", drops),
    add,
    asHcl,
    written,
  );
  fill();
}

function mapSettings(held) {
  const grid = held.grid;
  const number = (label, name, value) => {
    const box = el("input", { type: "text", inputMode: "decimal", value: value ?? "" });
    box.name = name;
    return el("label", { className: "map-option" }, label, box);
  };
  const kind = el(
    "select",
    { ariaLabel: "Kind of map" },
    ...["none", "square", "hex", "measured"].map((k) =>
      el("option", { value: k }, { none: "No positions", square: "Square", hex: "Hex", measured: "Measured" }[k])
    ),
  );
  kind.value = grid.kind;
  const fog = el(
    "select",
    { ariaLabel: "Fog" },
    ...["off", "manual", "sight"].map((f) => el("option", { value: f }, { off: "Off", manual: "By hand", sight: "By sight" }[f])),
  );
  fog.value = held.fog;
  const orientation = el(
    "select",
    { ariaLabel: "Orientation" },
    el("option", { value: "flat" }, "Flat"),
    el("option", { value: "pointy" }, "Pointy"),
  );
  orientation.value = grid.orientation ?? "flat";
  const fields = el("div", { className: "map-fields" });
  const showFields = () => {
    const k = kind.value;
    const same_ = k === grid.kind;
    const inGrid = (name) => (same_ ? grid[name] : undefined);
    fields.replaceChildren(
      ...(k === "square" || k === "hex"
        ? [
          number("Columns", "columns", inGrid("columns")),
          number("Rows", "rows", inGrid("rows")),
          number(`Scale, ${held.units} a cell`, "scale", inGrid("scale")),
        ]
        : []),
      ...(k === "hex" ? [el("label", { className: "map-option" }, "Orientation", orientation)] : []),
      ...(k === "measured"
        ? [
          number("Width", "width", inGrid("width")),
          number("Height", "height", inGrid("height")),
          number("Step", "step", inGrid("step")),
        ]
        : []),
      ...(k === "none" ? [] : [el("label", { className: "map-option" }, "Fog", fog)]),
    );
  };
  kind.onchange = () => {
    showFields();
    looking.hidden = kind.value === "none";
  };
  showFields();
  const looking = tileSetChoice(held);
  looking.hidden = kind.value === "none";
  const set = () => {
    const out = { grid: kind.value };
    for (const box of fields.querySelectorAll("input")) {
      if (box.value.trim()) {
        out[box.name] = box.name === "columns" || box.name === "rows" ? Number(box.value) : box.value.trim();
      }
    }
    if (kind.value === "hex") {
      out.orientation = orientation.value;
    }
    if (kind.value !== "none") {
      out.fog = fog.value;
      Object.assign(out, looking.chosen());
    }
    return out;
  };
  const save = () => {
    const send = () => {
      dialog.close();
      const settings = set();
      // The GM's zoom and place on the map shown stay while it is saved, as
      // a dialog closing changes nothing of the map; another map, or one made
      // another shape, is fitted
      const reshaped = state.map?.id !== held.id || settings.grid !== grid.kind
        || ["columns", "rows", "width", "height", "step", "orientation"].some((k) => k in settings && String(settings[k]) !== String(grid[k]));
      session.mapId = held.id;
      if (reshaped) {
        view.adjusted = false;
      }
      return edit({ kind: "map", map: held.id, set: settings });
    };
    if (grid.kind === "none" || kind.value === grid.kind) {
      return send();
    }
    show(
      "Change the kind of map?",
      el("p", {}, `Everything on ${held.name} goes in the tray, and its walls, land and areas are lost.`),
      el("div", { className: "buttons" }, button("Change it", send), button("Keep it", openMaps)),
    );
    return null;
  };
  return el(
    "div",
    {},
    el("label", { className: "map-option" }, "Kind", kind),
    fields,
    looking,
    el(
      "div",
      { className: "buttons" },
      button("Save", save),
      button("Bring everyone here", () => {
        dialog.close();
        edit({ kind: "bring", map: held.id });
      }),
      grid.kind === "none" ? null : button("Look at this map", () => {
        dialog.close();
        session.mapId = held.id;
        view.adjusted = false;
        refresh();
      }),
    ),
  );
}

/** The Maps dialog's choice of the tile sets a map is drawn from, lowest
 * first, its base ground and its walls' look (see Tile sets in docs/dsl/maps.md).
 * `chosen()` gives them as the `map` edit's settings. */
function tileSetChoice(held) {
  const chosen = [...(held.tilesets ?? [])];
  const box = el("fieldset", { className: "map-tilesets" });
  const base = el("select", { ariaLabel: "Base ground" });
  const look = el("select", { ariaLabel: "Walls' look" });
  let wanted = { base: held.base ?? "", look: held.wall_look ?? "" };
  const show = () => {
    const all = tileSets();
    // In the order the server lists them, always, so a set ticked stays
    // where the pointer is; the order it is drawn in is said on each row
    const sets = all;
    const row = (set) => {
      const at = chosen.indexOf(set.name);
      const tick = el("input", {
        type: "checkbox",
        checked: at >= 0,
        onchange: () => {
          keep();
          if (tick.checked) {
            chosen.push(set.name);
          } else {
            chosen.splice(chosen.indexOf(set.name), 1);
          }
          show();
        },
      });
      tick.ariaLabel = set.label;
      const lower = at > 0
        ? button("Draw lower", () => {
          keep();
          chosen.splice(at - 1, 0, ...chosen.splice(at, 1));
          show();
        }, "small")
        : null;
      const drawn = at >= 0 && chosen.length > 1 ? el("span", { className: "hint" }, at === 0 ? "drawn first, lowest" : `drawn ${ordinal(at + 1)}`) : null;
      return el("div", { className: "map-option map-tileset" }, el("label", {}, tick, ` ${set.label}`), drawn, lower);
    };
    const now = { tilesets: chosen };
    base.replaceChildren(
      el("option", { value: "" }, "None"),
      ...groundsOf(now).map((g) => el("option", { value: g.name }, g.label)),
    );
    base.value = groundsOf(now).some((g) => g.name === wanted.base) ? wanted.base : "";
    look.replaceChildren(
      el("option", { value: "" }, "Plain"),
      ...looksOf(now).map((l) => el("option", { value: l.name }, l.label)),
    );
    look.value = looksOf(now).some((l) => l.name === wanted.look) ? wanted.look : "";
    box.replaceChildren(
      el("legend", {}, "Tile sets"),
      el("p", { className: "hint" }, all.length
        ? "Grounds and walls to paint this map with, with the Land and Walls tools. The first ticked is drawn lowest."
        : "This server has no tile sets."),
      el("div", { className: "map-tileset-list" }, ...sets.map(row)),
      ...(chosen.length ? [
        el("label", { className: "map-option" }, "Base ground", base),
        el("label", { className: "map-option" }, "Walls' look", look),
      ] : []),
    );
  };
  const keep = () => {
    wanted = { base: base.value || wanted.base, look: look.value || wanted.look };
  };
  base.onchange = () => {
    wanted.base = base.value;
  };
  look.onchange = () => {
    wanted.look = look.value;
  };
  show();
  if (!tiles.sets) {
    tileSets();
    tiles.asked.then(show);
  }
  box.chosen = () => (tiles.sets
    ? { tilesets: [...chosen], base: chosen.length ? base.value : "", wall_look: chosen.length ? look.value : "" }
    : {});
  return box;
}
