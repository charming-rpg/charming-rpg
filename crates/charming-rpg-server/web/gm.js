// The GM page (see The GM page in docs/page/playing.md): what a GM owns, in tabs, its
// scenarios and house rules, the things of the game's kinds their designs
// make, such as items and monsters, their prepared encounters, saved dice
// pools and pictures and sounds; and My Players, the players of the worlds
// they run, the seat each holds and the characters each shows their GMs.
// It is a page of its own, at `#gm`, and a tab of the workshop. The page
// knows no game: the kinds' tabs are the game's own types, by their labels.
import { api, ask, app, button, dialog, el, named, readAgainWhenBack, setSession } from "./app.js";
import { show } from "./dialogs.js";
import { openDesign, sentence, showStart } from "./library.js";
import { begin } from "./measure.js";
import { Media } from "./media.js";
import { Sheet } from "./sheet.js";
import { nodes } from "./vdom.js";
import { enter } from "./world.js";
import { possessive } from "./words.js";

export const GmPage = (() => {
  const when = (ms) => new Date(ms).toLocaleDateString("en-GB", { dateStyle: "medium" });

  /** Who a player is, as the page names them. */
  const nameOf = (p) => p.name || p.email || p.id;

  /** The game system's name, or its id where it has left the server. */
  const gameOf = (thing) => thing.system_name ?? thing.system;

  /** A read which may fail on its own, without the rest. */
  const settle = (promise) => promise.then((value) => ({ value }), (error) => ({ error }));

  /**
   * The tabs, in order: the fixed ones, then one for each type the GM's
   * designs make things of, by its label, the same for every kind of it
   * and every game with a type of that name, then the rest. Each with how
   * many it lists, under the game chosen.
   */
  function tabsOf(ui) {
    const designs = shownDesigns(ui);
    const byType = new Map();
    for (const d of designs) {
      for (const t of d.things) {
        byType.set(t.type_label, (byType.get(t.type_label) ?? 0) + t.entries.length);
      }
    }
    const kinds = [...byType.entries()]
      .sort(([a], [b]) => a.localeCompare(b, "en-GB"))
      .map(([label, count]) => ({ id: `kind:${label}`, label, count }));
    const count = (list) => (list ? list.length : null);
    return [
      { id: "scenarios", label: "Scenarios", count: designs.filter((d) => d.kind === "scenario").length },
      { id: "layers", label: "House rules", count: designs.filter((d) => d.kind === "layer").length },
      ...kinds,
      { id: "encounters", label: "Encounters", count: designs.reduce((n, d) => n + d.encounters.length, 0) },
      { id: "pools", label: "Dice pools", count: count(shownPools(ui)) },
      { id: "media", label: "Pictures and sounds", count: null },
      { id: "players", label: "My Players", count: count(ui.players) },
    ];
  }

  /** The designs, of the game chosen, or of every game. */
  function shownDesigns(ui) {
    return (ui.designs ?? []).filter((d) => !ui.game || d.system === ui.game);
  }

  function shownPools(ui) {
    return ui.pools?.filter((p) => !ui.game || p.system === ui.game) ?? null;
  }

  /** Every game the GM has made something on, or a player shows a
   * character of, by name, for the game chooser. */
  function gamesOf(ui) {
    const games = new Map();
    for (const d of ui.designs ?? []) {
      games.set(d.system, gameOf(d));
    }
    for (const p of ui.pools ?? []) {
      games.set(p.system, games.get(p.system) ?? p.system);
    }
    for (const c of (ui.players ?? []).flatMap((p) => p.characters)) {
      games.set(c.system, gameOf(c));
    }
    return [...games.entries()].sort(([, a], [, b]) => a.localeCompare(b, "en-GB"));
  }

  /** A table of rows, with its headings, or what to say when it is empty. */
  function table(heads, rows, none) {
    if (rows.length === 0) {
      return el("p", { className: "hint" }, none);
    }
    return el(
      "div",
      { className: "users-list" },
      el(
        "table",
        { className: "world-table gm-page-table" },
        el("thead", {}, el("tr", {}, ...heads.map((h) => el("th", { scope: "col" }, h)))),
        el("tbody", {}, ...rows),
      ),
    );
  }

  function row(...cells) {
    return el("tr", {}, ...cells.map((c) => (c instanceof Node && c.tagName === "TD" ? c : el("td", {}, c ?? ""))));
  }

  /** The designs of one kind, scenarios or house rules, each with Open. */
  function designsTab(ui, kind) {
    const designs = shownDesigns(ui).filter((d) => d.kind === kind);
    const rows = designs.map((d) =>
      row(
        el("span", { className: "world-id" }, d.name),
        gameOf(d),
        when(d.updated),
        d.loads ? `${d.things.reduce((n, t) => n + t.entries.length, 0)}` : el("span", { className: "said error" }, "Has errors: open it to put them right"),
        d.worlds.length ? d.worlds.map((w) => w.world_name ?? w.world).join(", ") : "None",
        el("td", { className: "world-do" }, named(button("Open", () => ui.openDesign(d.id, null)), `Open ${d.name}`)),
      ),
    );
    const scenario = kind === "scenario";
    return [
      el("p", { className: "hint" }, scenario
        ? "The scenarios you are making in the Workshop, each for one of the game systems here, the rules it is played by."
        : "Your house rules: changes to a game, each a patch of one of its things, for a world to play under any scenario."),
      table(
        ["Name", "Game", "Changed", "Things of its own", "Test worlds", ""],
        rows,
        scenario
          ? "None yet. New design, in the Workshop on your first screen, starts one."
          : "None yet. New design, in the Workshop, with Start from: House rules for the game, starts one.",
      ),
    ];
  }

  /** The things of one type the GM's designs make, each with the design
   * it is in, and Open, which opens it there in the Editor. */
  function kindTab(ui, label) {
    // Which of the game's kinds each is, where the type has several, as
    // A fifth edition game's armour has, plain and magic
    const several = shownDesigns(ui).some((d) => d.things.some((t) => t.type_label === label && t.label !== label));
    const rows = shownDesigns(ui).flatMap((d) =>
      d.things
        .filter((t) => t.type_label === label)
        .flatMap((t) =>
          t.entries.map((e) =>
            row(
              el("span", {}, el("span", { className: "world-id" }, e.name ?? e.key), e.name ? el("span", { className: "hint" }, ` (${e.key})`) : null),
              ...(several ? [t.label === label ? "" : t.label] : []),
              gameOf(d),
              `${d.name}${d.kind === "layer" ? " (house rules)" : ""}`,
              el(
                "td",
                { className: "world-do" },
                named(button("Open", () => ui.openDesign(d.id, { tab: "editor", path: null, step: { kind: t.kind, key: e.key } })), `Open ${e.name ?? e.key} in ${d.name}`),
              ),
            ),
          ),
        ),
    );
    return [
      el("p", { className: "hint" }, `Each ${label.toLowerCase()} your designs make or change, as the Editor of each lists them as yours.`),
      table(["Name", ...(several ? ["Kind"] : []), "Game", "In", ""], rows, "None of these, under the game chosen."),
    ];
  }

  function encountersTab(ui) {
    const rows = shownDesigns(ui).flatMap((d) =>
      d.encounters.map((e) =>
        row(
          el("span", { className: "world-id" }, e.label ?? e.name),
          d.name,
          gameOf(d),
          el("td", { className: "world-do" }, named(button("Open", () => ui.openDesign(d.id, { tab: "encounters", path: null })), `Open the encounters of ${d.name}`)),
        ),
      ),
    );
    return [
      el("p", { className: "hint" }, "The encounters your scenarios prepare, each started by the GM in play, or by a trigger."),
      table(["Encounter", "In", "Game", ""], rows, "None yet. A scenario's Encounters tab, in the Workshop, prepares one."),
    ];
  }

  function poolsTab(ui, redraw) {
    if (ui.failed.pools) {
      return [el("p", { className: "said error" }, sentence(ui.failed.pools))];
    }
    const rows = (shownPools(ui) ?? []).map((p) =>
      row(
        el("span", { className: "world-id" }, p.name),
        p.dice,
        new Map(gamesOf(ui)).get(p.system) ?? p.system,
        el(
          "td",
          { className: "world-do" },
          named(button("Remove", async () => {
            if (!(await ask(`Remove the pool ${p.name} for good?`, "Remove it", "Keep it", { danger: true }))) {
              return;
            }
            try {
              await api(`/pools/${encodeURIComponent(p.id)}`, null, { method: "DELETE" });
              ui.pools = ui.pools.filter((x) => x.id !== p.id);
              ui.said(`${p.name} is removed.`);
            } catch (e) {
              ui.said(sentence(e.message), true);
            }
            redraw();
          }, "small danger"), `Remove ${p.name}`),
        ),
      ),
    );
    return [
      el("p", { className: "hint" }, "Dice you saved by name, from the Dice tab of a world, for any world of their game."),
      table(["Name", "Dice", "Game", ""], rows, "None yet. The Dice tab of one of your worlds saves a pool by name."),
    ];
  }

  /** Where a character a player shows is, in words. */
  function whereabouts(c) {
    if (c.world) {
      const world = c.world_name ?? c.world;
      return c.offered ? `Offered to ${world}` : `In ${world}`;
    }
    return c.elsewhere ? "In a world another GM runs" : "Not in a world";
  }

  /** A shown character's sheet, in the dialog, as its owner's library opens it. */
  async function openSheet(player, c, ui) {
    const at = `/players/${encodeURIComponent(player.id)}/characters/${encodeURIComponent(c.id)}/sheet`;
    try {
      const model = await api(`${at}/-`);
      dialog.classList.add("with-sheet");
      show(
        `${c.name}, ${possessive(nameOf(player))}`,
        ...nodes(Sheet.draw(model, {
          printable: true,
          page: (name) => api(`${at}/${encodeURIComponent(name)}`),
          art: (image) => `art/${encodeURIComponent(c.system)}/${encodeURIComponent(image)}`,
        })),
      );
    } catch (e) {
      ui.said(e.status === 404 ? `${possessive(c.name)} game has no sheet to show.` : sentence(e.message), true);
    }
  }

  /** The players of the worlds the GM runs, each with where they play and
   * the characters they show their GMs, in a world or never in one. */
  function playersTab(ui) {
    if (ui.failed.players) {
      return [el("p", { className: "said error" }, sentence(ui.failed.players))];
    }
    const players = [...(ui.players ?? [])].sort((a, b) => nameOf(a).localeCompare(nameOf(b), "en-GB"));
    const cards = players.map((p) => {
      const characters = p.characters.filter((c) => !ui.game || c.system === ui.game);
      return el(
        "li",
        { className: "gm-player" },
        el("h3", {}, nameOf(p)),
        p.name && p.email ? el("p", { className: "hint gm-player-email" }, p.email) : null,
        el(
          "p",
          { className: "gm-player-worlds" },
          "Plays in ",
          ...p.worlds.flatMap((w, i) => [
            i === 0 ? null : ", ",
            named(button(w.name ?? w.world, () => ui.openWorld(w.world), "small"), `Open ${w.name ?? w.world}`),
            w.seat ? ` as ${w.playing ?? "a character"}` : " (no seat yet)",
          ]),
        ),
        characters.length
          ? el(
              "ul",
              { className: "gm-player-characters" },
              ...characters.map((c) =>
                el(
                  "li",
                  {},
                  el("strong", {}, c.name),
                  c.summary ? el("span", { className: "summary" }, ` ${c.summary}`) : null,
                  el("span", { className: "hint" }, ` ${gameOf(c)} · ${whereabouts(c)}`),
                  c.house_rules?.length ? el("span", { className: "house-rules" }, ` House rules: ${c.house_rules.map((h) => h.name).join(", ")}`) : null,
                  " ",
                  named(button("Sheet", () => openSheet(p, c, ui), "small"), `${possessive(c.name)} sheet`),
                ),
              ),
            )
          : el("p", { className: "hint" }, p.characters.length ? "No characters of the game chosen." : "Shows you none of their characters."),
      );
    });
    return [
      el(
        "p",
        { className: "hint" },
        "Everyone who plays in a world you run. Each chooses which of their characters you see, in a world or not, with Show to my GMs on its card; you read them, and never change them.",
      ),
      cards.length
        ? el("ul", { className: "gm-players" }, ...cards)
        : el("p", { className: "hint" }, "None yet. Invite a player, in People in one of your worlds, and they are here once they join."),
    ];
  }

  /** What one tab shows. */
  function body(ui, id, redraw) {
    if (id === "media") {
      return [Media.librarySection()];
    }
    if (id === "pools") {
      return poolsTab(ui, redraw);
    }
    if (id === "players") {
      return playersTab(ui);
    }
    if (ui.failed.designs) {
      return [el("p", { className: "said error" }, sentence(ui.failed.designs))];
    }
    if (ui.designs === null) {
      return [el("p", { className: "hint", role: "status" }, "Reading what you have made…")];
    }
    if (id === "scenarios" || id === "layers") {
      return designsTab(ui, id === "scenarios" ? "scenario" : "layer");
    }
    if (id === "encounters") {
      return encountersTab(ui);
    }
    return kindTab(ui, id.slice("kind:".length));
  }

  /**
   * The page's tabs and what they show, as a view: `root`, and `shown`,
   * which reads everything again and shows `tab`, or the one last shown.
   * `system` chooses a game to begin with; `openDesign(id, at)` opens a
   * design at a tab, `openWorld(id)` a world; `tabChanged` hears of each
   * tab chosen.
   */
  function view({ system = null, openDesign, openWorld, tabChanged = () => {} }) {
    const said = el("p", { className: "said", role: "status" });
    const ui = {
      designs: null,
      pools: null,
      players: null,
      failed: {},
      game: system ?? "",
      tab: "scenarios",
      openDesign,
      openWorld,
      said: (text, error = false) => {
        said.className = error ? "said error" : "said";
        said.textContent = text;
      },
    };
    const strip = el("div", { className: "gm-tabs", role: "tablist" });
    strip.setAttribute("aria-label", "What you own");
    const panel = el("div", { className: "gm-page-body", role: "tabpanel" });
    const games = el("select", {});
    games.setAttribute("aria-label", "Game");
    games.onchange = () => {
      ui.game = games.value;
      draw();
    };
    const choose = (id) => {
      const done = begin("gm.tab");
      ui.tab = id;
      tabChanged(id);
      draw();
      done();
    };
    strip.addEventListener("keydown", (event) => {
      const all = [...strip.querySelectorAll("[role=tab]")];
      const at = all.indexOf(document.activeElement);
      if (at < 0 || !["ArrowLeft", "ArrowRight"].includes(event.key)) {
        return;
      }
      const next = all[(at + (event.key === "ArrowRight" ? 1 : all.length - 1)) % all.length];
      choose(next.dataset.tab);
      strip.querySelector(`[data-tab="${CSS.escape(next.dataset.tab)}"]`)?.focus();
    });
    function draw() {
      const tabs = tabsOf(ui);
      // A kind's tab with nothing left in it, under the game chosen, gives
      // way to the first
      if (!tabs.some((t) => t.id === ui.tab)) {
        ui.tab = ui.designs === null && ui.tab.startsWith("kind:") ? ui.tab : "scenarios";
      }
      games.replaceChildren(
        el("option", { value: "" }, "Every game"),
        ...gamesOf(ui).map(([id, name]) => el("option", { value: id }, name)),
      );
      // A game chosen which has nothing yet is still offered
      if (ui.game && ![...games.options].some((o) => o.value === ui.game)) {
        games.append(el("option", { value: ui.game }, ui.game));
      }
      games.value = ui.game;
      strip.replaceChildren(
        ...tabs.map((t) => {
          const on = t.id === ui.tab;
          const tab = el(
            "button",
            { type: "button", role: "tab", className: "gm-tab", onclick: () => choose(t.id) },
            t.label,
            t.count === null ? null : el("span", { className: "gm-count" }, ` ${t.count}`),
          );
          tab.setAttribute("aria-selected", String(on));
          tab.tabIndex = on ? 0 : -1;
          tab.dataset.tab = t.id;
          return el("span", { className: on ? "gm-tab-wrap on" : "gm-tab-wrap" }, tab);
        }),
      );
      // Pictures and sounds keep what is being added while other tabs are drawn
      if (ui.tab === "media" && panel.dataset.tab === "media") {
        return;
      }
      panel.dataset.tab = ui.tab;
      panel.replaceChildren(...body(ui, ui.tab, draw));
    }
    async function read() {
      const [things, pools, players] = await Promise.all([settle(api("/things")), settle(api("/pools")), settle(api("/players"))]);
      ui.failed = {
        designs: things.error?.message,
        pools: pools.error?.message,
        players: players.error?.message,
      };
      ui.designs = things.value?.designs ?? [];
      ui.pools = pools.value?.pools ?? [];
      ui.players = players.value?.players ?? [];
      delete panel.dataset.tab;
      draw();
    }
    const root = el(
      "section",
      { className: "gm-page" },
      el("div", { className: "users-tools" }, el("label", {}, "Game", games)),
      said,
      strip,
      panel,
    );
    draw();
    return {
      root,
      async shown(tab = null) {
        root.hidden = false;
        readAgainWhenBack("gm", root, read);
        if (tab) {
          ui.tab = tab;
        }
        delete panel.dataset.tab;
        draw();
        await read();
      },
    };
  }

  /** The tab the address names, `#gm/<tab>`, or null for none. */
  const tabOfAddress = () => {
    const found = location.hash.match(/^#gm(?:\/(.+))?$/);
    return found ? (found[1] ? decodeURIComponent(found[1]) : "scenarios") : null;
  };

  /** Opens the page, at its own address, so a reload comes back to it,
   * at its tab. */
  async function open(tab = tabOfAddress() ?? "scenarios") {
    setSession(null);
    const address = (t) => `#gm/${encodeURIComponent(t)}`;
    if (location.hash !== address(tab)) {
      history.pushState(null, "", address(tab));
    }
    const leave = () => history.replaceState(null, "", location.pathname);
    const v = view({
      openDesign: (id, at) => {
        leave();
        openDesign(id, null, null, null, false, at);
      },
      openWorld: (world) => {
        leave();
        enter(world, null, null);
      },
      tabChanged: (t) => history.replaceState(null, "", address(t)),
    });
    const back = button("Back to your worlds", () => {
      history.pushState(null, "", location.pathname);
      showStart();
    });
    app.replaceChildren(
      el(
        "main",
        { className: "start start-wide users-page" },
        el("div", { className: "users-head" }, el("h1", {}, "GM page"), back),
        el(
          "section",
          { className: "panel" },
          el("h2", {}, "What you own"),
          el("p", { className: "hint" }, "Everything you have made, across your designs, and the players of the worlds you run. Open one to change it where it is made."),
          v.root,
        ),
      ),
    );
    await v.shown(tab);
  }

  const fromAddress = () => tabOfAddress() !== null;

  return { view, open, fromAddress };
})();
