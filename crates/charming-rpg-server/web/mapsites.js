// Sites: places drawn on a map which lead to other maps, going in and
// coming out, the party drawn as one, and the GM's Sites tool (see Sites in
// DSL.md, and Sites in PAGE.md).
import { button, dialog, el, session } from "./app.js";
import { show } from "./dialogs.js";
import { CELL, fromServer, markBoxes, namesOnMap, svg, tokenCircles, wayOutPlace } from "./mapgeometry.js";
import { pointIn } from "./mapinput.js";
import { edit } from "./mapmoving.js";
import { unpick } from "./mappicked.js";
import { state } from "./mapstate.js";
import { problem } from "./world.js";

/** The icons a site may have, as a mark drawn in its circle, and words a
 * screen reader says (see Sites in docs/dsl/maps.md). */
export const SITE_ICONS = {
  city: ["▦", "City"],
  town: ["⌂", "Town"],
  village: ["⌂", "Village"],
  keep: ["♜", "Keep"],
  tower: ["♖", "Tower"],
  cave: ["◠", "Cave"],
  dungeon: ["▼", "Dungeon"],
  ruin: ["▚", "Ruin"],
  temple: ["△", "Temple"],
  camp: ["⋀", "Camp"],
  lair: ["✶", "Lair"],
  pin: ["●", "Place"],
};

const sameCell = (a, b) => Boolean(a && b && String(a[0]) === String(b[0]) && String(a[1]) === String(b[1]));

/** A site's words: its label, what it is, and its note. */
function siteWords(site) {
  const kind = SITE_ICONS[site.icon]?.[1] ?? "Place";
  const hidden = site.visible === false ? ", hidden from players" : site.known === false ? ", not found by the party" : "";
  return `${site.label}, a ${kind.toLowerCase()}${hidden}${site.note ? `. ${site.note}` : ""}`;
}

/** Each site the viewer knows of: a marker on its cell, with its label
 * under it. For the GM, one the party has not found is faint, and one
 * hidden from players is dashed. */
export function drawSites() {
  const sites = state.map.sites ?? [];
  // Over the fog, so a site the party knows of in land it has not seen is
  // shown, and over what stands there: the mark at the top of its cell and
  // the name at its foot, so a party standing on it covers neither
  const r = Math.max(6, CELL * 0.18);
  const marks = sites.map((site) => {
    const middle = state.shape.centre(site.at);
    const centre = { x: middle.x, y: middle.y - CELL * 0.3 };
    const [glyph] = SITE_ICONS[site.icon] ?? SITE_ICONS.pin;
    const classes = ["map-site", `map-site-${site.icon}`];
    if (site.known === false) {
      classes.push("map-site-unfound");
    }
    if (site.visible === false) {
      classes.push("map-site-hidden");
    }
    return svg(
      "g",
      { class: classes.join(" "), "data-site": site.name, transform: `translate(${centre.x} ${centre.y})` },
      svg("title", {}, siteWords(site)),
      svg("circle", { r, class: "map-site-mark" }),
      svg("text", { class: "map-site-icon", "text-anchor": "middle", "dominant-baseline": "central", "font-size": r * 1.2 }, glyph),
      svg("text", { class: "map-site-name", "text-anchor": "middle", y: CELL * 0.3 + CELL * 0.42 }, site.label),
    );
  });
  // Where a map a site leads to is left from, for Come out: larger than a
  // site's mark, as it stands alone on a map drawn to the foot, at the foot
  // of its cell, with where it leads under it
  // as large as an area's name, kept off the marks and on the map
  const marked = markBoxes();
  const blocked = tokenCircles();
  const exits = (state.map.way_out ? state.map.way_out_at ?? [] : []).map((at) => {
    const leads = `To ${state.map.way_out}`;
    const { mark, r: out, size, label } = wayOutPlace(at, leads, marked, blocked);
    const name = svg("text", { class: "map-way-out-name", x: label.x, y: label.y, "text-anchor": "middle" }, leads);
    name.style.fontSize = `${size}px`;
    name.style.strokeWidth = `${size / 4}px`;
    return svg(
      "g",
      { class: "map-way-out" },
      svg("title", {}, `The way out, to ${state.map.way_out}: stand here to come out`),
      svg("circle", { cx: mark.x, cy: mark.y, r: out }),
      svg("text", { x: mark.x, y: mark.y, "text-anchor": "middle", "dominant-baseline": "central", "font-size": out * 1.2 }, "⇱"),
      name,
    );
  });
  state.parts.sites.replaceChildren(...marks, ...exits);
  namesOnMap(state.parts.sites, ".map-way-out-name");
}

/** Who goes in or comes out, as the viewer asks: a player's own character,
 * or the GM's chosen one, if it stands on this map. */
function goer() {
  const tokens = state.map.tokens ?? [];
  if (session.gm) {
    return tokens.find((t) => t.id === session.chosen) ?? null;
  }
  return tokens.find((t) => t.yours) ?? null;
}

/** The site the goer stands on, if any. */
function siteHere(token) {
  return token ? (state.map.sites ?? []).find((s) => sameCell(s.at, token.at)) : null;
}

/** Go in and Come out, on the map's bar, where they can be taken, drawn
 * again only when they change, so a button is not taken from under the
 * pointer. */
export function drawSiteButtons() {
  const token = goer();
  const here = siteHere(token);
  const key = JSON.stringify([state.map.id, here?.name, here?.note, token?.id, token?.at, state.map.way_out]);
  if (state.parts.sitesBar.dataset.key === key) {
    return;
  }
  state.parts.sitesBar.dataset.key = key;
  state.parts.sitesBar.replaceChildren(...siteButtons());
}

function siteButtons() {
  const token = goer();
  const out = [];
  const here = siteHere(token);
  if (here) {
    out.push(button(`Go in: ${here.label}`, () => goIn(here, token), "map-go-in"));
    if (here.note) {
      out.push(el("span", { className: "hint map-site-note" }, here.note));
    }
  }
  if (state.map.way_out && token) {
    // A player comes out from a way out, which is marked; the GM from anywhere
    const exits = state.map.way_out_at ?? [];
    if (session.gm || exits.length === 0 || exits.some((at) => sameCell(at, token.at))) {
      out.push(button(`Come out to ${state.map.way_out}`, () => comeOut(token), "map-come-out"));
    } else {
      out.push(el("span", { className: "hint map-come-out-hint" }, `To come out to ${state.map.way_out}, stand on the way out, marked ⇱.`));
    }
  }
  return out;
}

async function goIn(site, token) {
  const body = session.gm ? { character: token.id } : {};
  return sent(`/maps/${state.map.id}/sites/${encodeURIComponent(site.name)}/enter`, body, `Went into ${site.label}.`);
}

async function comeOut(token) {
  const done = `Came out to ${state.map.way_out}.`;
  const path = `/maps/${state.map.id}/leave`;
  if (!session.gm) {
    return sent(path, {}, done);
  }
  // The GM brings out everyone ticked in The world who is on this map, as
  // Go in brings the stack: the one chosen first, and each other only if
  // they did not come out with one before (those on a cell come together)
  const here = new Set((state.map.tokens ?? []).map((t) => t.id));
  const others = [...(session.selected ?? [])].filter((id) => id !== token.id && here.has(id));
  await sent(path, { character: token.id }, done);
  // The ticks were for this alone: those who came out are chosen no longer, so
  // the next drag on the map moves one token
  unpick([token.id, ...others]);
  for (const id of others) {
    try {
      const outcome = await fromServer(path, { method: "POST", body: { character: id } });
      if (outcome?.kind === "rejected" || outcome?.kind === "halted") {
        state.parts.status.textContent = outcome.reason;
      }
    } catch (e) {
      // One who came out with an earlier one is no longer here
      if (!/is not on this map/.test(e.message)) {
        problem(e.message);
      }
    }
  }
}

async function sent(path, body, done) {
  try {
    const outcome = await fromServer(path, { method: "POST", body });
    if (outcome?.kind === "rejected" || outcome?.kind === "halted") {
      state.parts.status.textContent = outcome.reason;
      return;
    }
    state.parts.status.textContent = done;
  } catch (e) {
    problem(e.message);
  }
}

/** The party drawn as one: where two or more characters share a cell, the
 * one in front has how many there are, and their names. */
export function partyCounts() {
  const groups = new Map();
  for (const token of state.map.tokens ?? []) {
    if (token.kind !== "character" || !token.at) {
      continue;
    }
    const key = `${token.at[0]},${token.at[1]}`;
    groups.set(key, [...(groups.get(key) ?? []), token]);
  }
  const marks = [];
  for (const together of groups.values()) {
    if (together.length < 2) {
      continue;
    }
    const centre = state.shape.centre(together[0].at);
    const r = Math.max(7, CELL * 0.18);
    const names = together.map((t) => t.name).join(", ");
    marks.push(svg(
      "g",
      { class: "map-party", transform: `translate(${centre.x - CELL * 0.32} ${centre.y - CELL * 0.32})` },
      svg("title", {}, `Together here: ${names}`),
      svg("circle", { r }),
      svg("text", { "text-anchor": "middle", "dominant-baseline": "central" }, String(together.length)),
    ));
  }
  state.parts.party.replaceChildren(...marks);
}

/** The Sites tool's click: a site there to change, or a new one. */
export function siteAt(point) {
  const at = pointIn(point);
  if (!at) {
    return;
  }
  const site = (state.map.sites ?? []).find((s) => sameCell(s.at, at));
  if (state.movingSite) {
    const name = state.movingSite;
    state.movingSite = null;
    return edit({ kind: "site", map: state.map.id, site: name, at });
  }
  siteDialog(site, at);
}

/** A name for a new site, from its label, not used on this map. */
function nameFor(label) {
  const base = label.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "") || "site";
  const used = new Set((state.map.sites ?? []).map((s) => s.name));
  let name = /^[a-z]/.test(base) ? base : `site_${base}`;
  for (let n = 2; used.has(name); n++) {
    name = `${base}_${n}`;
  }
  return name;
}

function siteDialog(site, at) {
  const maps = (session.maps ?? []).filter((m) => m.id !== state.map.id);
  if (!site && maps.length === 0) {
    return problem("There is no other map for a site to lead to. Add a place with Add... first.");
  }
  const to = el("select", { ariaLabel: "Leads to" }, ...maps.map((m) => el("option", { value: String(m.id) }, m.name)));
  if (site?.to != null) {
    to.value = String(site.to);
  }
  const icon = el(
    "select",
    { ariaLabel: "Icon" },
    ...Object.entries(SITE_ICONS).map(([name, [glyph, words]]) => el("option", { value: name }, `${glyph} ${words}`)),
  );
  icon.value = site?.icon ?? "town";
  const label = el("input", { type: "text", ariaLabel: "Label", value: site?.label ?? "", placeholder: "The name of the map it leads to" });
  const note = el("input", { type: "text", ariaLabel: "Note", value: site?.note ?? "" });
  const found = el("input", { type: "checkbox", checked: Boolean(site?.found) });
  const said = el("p", { className: "said error", role: "alert", hidden: true });
  const line = (text, control) => el("label", { className: "map-option" }, text, control);
  const done = async (body, words) => {
    const outcome = await edit({ kind: "site", map: state.map.id, ...body });
    if (outcome?.kind === "halted" || outcome?.kind === "rejected") {
      said.hidden = false;
      said.textContent = outcome.reason;
      return;
    }
    dialog.close();
    state.parts.status.textContent = words;
  };
  const whole = () => {
    const mapName = to.selectedOptions[0]?.textContent ?? "";
    const named = label.value.trim();
    return {
      at: site?.at ?? at,
      to: Number(to.value),
      icon: icon.value,
      ...(named && named !== mapName ? { label: named } : {}),
      ...(note.value.trim() ? { note: note.value.trim() } : {}),
      found: found.checked,
      visible: site?.visible ?? true,
    };
  };
  const save = () => {
    if (site) {
      return done({ site: site.name, set: whole() }, `Changed ${site.label}.`);
    }
    const sent_ = whole();
    const name = nameFor(sent_.label ?? to.selectedOptions[0]?.textContent ?? "site");
    return done({ site: name, add: sent_ }, `Added ${sent_.label ?? to.selectedOptions[0]?.textContent}.`);
  };
  const more = site
    ? [
      button(site.visible === false ? "Show" : "Hide", () => done({ site: site.name, visible: site.visible === false }, site.visible === false ? `Showed ${site.label}.` : `Hid ${site.label}.`)),
      button("Move", () => {
        state.movingSite = site.name;
        dialog.close();
        state.parts.status.textContent = `Click the cell to move ${site.label} to.`;
      }),
      button("Remove", () => done({ site: site.name, remove: true }, `Removed ${site.label}.`)),
    ]
    : [];
  show(
    site ? `Edit ${site.label}` : "Add a site",
    el(
      "div",
      { className: "map-site-form" },
      line("Leads to", to),
      line("Icon", icon),
      line("Label", label),
      line("Note", note),
      line("Found: the players know of it", found),
      said,
      el("div", { className: "buttons" }, button("Save", save), ...more, button("Cancel", () => dialog.close())),
    ),
  );
  label.focus();
}
