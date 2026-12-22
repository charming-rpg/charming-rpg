// The pool builder on the GM's screen, and the chances of a roll made (see
// The dice pool builder in MVP44.md). The server counts every chance
// exactly; this only draws what it sends. It knows no game: every die and
// symbol is the game's. Text is only ever set as text, and every element is
// made one at a time.
import { api, ask as askSure, button, dialog, el, named, session, trying } from "./app.js";
import { askForDialog, cardFigure } from "./asks.js";
import { show } from "./dialogs.js";
import { commandsFor } from "./entities.js";
import { account } from "./signin.js";
import { startPreparedNamed } from "./fights.js";
import { svg } from "./mapgeometry.js";
import { request } from "./world.js";

export const DicePanel = (() => {
  // How long the pool must stop changing before it is counted.
  const WAIT_MS = 250;
  // Dice every game has, beside its own.
  const PLAIN = [4, 6, 8, 10, 12, 20, 100];
  const CHART_HEIGHT = 140;
  const BAR_GAP = 1;
  // The width the chart is drawn at, which the browser scales to fit.
  const CHART_WIDTH = 480;

  // What outlives every redraw of the page: the panel's elements, so what
  // is being typed is kept, and what the world offers.
  let pane = null;
  let parts = null;
  let offered = null;
  let world = null;
  let pools = [];
  let waiting = null;
  let asked = 0;
  // The last entry who asked lately and the decks were read at, so they are
  // read again only once the world has moved on
  let lateAt = null;

  /** A chart of `bars`, each `{label, chance, at_least, at_most}`, its
   * height its chance: the part surely so solid, and the part which may be,
   * when it is a range, lighter above it. `marked` is the label of a bar to
   * mark, e.g. a total thrown. */
  function chart(bars, { marked = null, title = "" } = {}) {
    const most = Math.max(1, ...bars.map((b) => b.chance.high));
    const width = CHART_WIDTH / Math.max(1, bars.length);
    const drawn = svg("svg", {
      class: "dice-chart",
      viewBox: `0 0 ${CHART_WIDTH} ${CHART_HEIGHT + 18}`,
      role: "img",
      "aria-label": title,
    });
    bars.forEach((bar, i) => {
      const x = i * width;
      const height = (n) => (n / most) * CHART_HEIGHT;
      const sure = height(bar.chance.low);
      const may = height(bar.chance.high) - sure;
      const said = `${bar.label}: ${bar.chance.shown}; at least ${bar.label}: ${bar.at_least.shown}; at most ${bar.label}: ${bar.at_most.shown}`;
      const group = svg("g", { class: bar.label === marked ? "bar marked" : "bar", tabindex: 0 }, svg("title", {}));
      group.firstChild.textContent = said;
      // The whole column, so a bar of no height can still be pointed at.
      group.append(svg("rect", { class: "bar-hit", x, y: 0, width, height: CHART_HEIGHT }));
      if (may > 0) {
        group.append(svg("rect", { class: "bar-maybe", x: x + BAR_GAP / 2, y: CHART_HEIGHT - sure - may, width: Math.max(0.5, width - BAR_GAP), height: may }));
      }
      group.append(svg("rect", { class: "bar-sure", x: x + BAR_GAP / 2, y: CHART_HEIGHT - sure, width: Math.max(0.5, width - BAR_GAP), height: sure }));
      group.onmouseenter = group.onfocus = () => {
        drawn.dispatchEvent(new CustomEvent("bar", { detail: said }));
      };
      drawn.append(group);
    });
    // The first and last labels, and the one marked, under the bars.
    const label = (i, anchor) => {
      const text = svg("text", { x: i * width + width / 2, y: CHART_HEIGHT + 14, "text-anchor": anchor, class: "bar-label" });
      text.textContent = bars[i].label;
      return text;
    };
    if (bars.length) {
      drawn.append(label(0, "start"));
      if (bars.length > 1) {
        drawn.append(label(bars.length - 1, "end"));
      }
      const at = bars.findIndex((b) => b.label === marked);
      if (at > 0 && at < bars.length - 1) {
        drawn.append(label(at, "middle"));
      }
    }
    return drawn;
  }

  /** A chart, with a line under it saying what the bar pointed at is. */
  function charted(bars, options) {
    const said = el("p", { className: "hint dice-said" }, "Point at a bar for its chances.");
    const drawn = chart(bars, options);
    drawn.addEventListener("bar", (e) => {
      said.textContent = e.detail;
    });
    return el("div", { className: "dice-charted" }, drawn, said);
  }

  /** What a report says: the summary, the totals' chart, and each symbol's. */
  function reportOf(report, marked = null) {
    const out = [];
    if (report.numbered) {
      const most = report.most ?? "none, as dice explode";
      out.push(el("p", {}, `Least ${report.least}, most ${most}, average ${report.average.shown}`));
    }
    if (report.beyond) {
      out.push(el("p", { className: "hint" }, `Each die is followed to ${report.explosions} explosions; ${report.beyond.shown} of the ways go further, so some chances are ranges, drawn lighter.`));
    }
    if (report.counted_in > 1) {
      out.push(el("p", { className: "hint" }, `Too many results to count one total at a time: counted in bins of ${report.counted_in}, so each chance is a range, drawn lighter.`));
    }
    if (report.bars.length) {
      if (report.bar_width > 1) {
        out.push(el("p", { className: "hint" }, `Each bar is ${report.bar_width} totals.`));
      }
      out.push(charted(report.bars, { marked, title: `Chances of each total of ${report.notation}` }));
    }
    const counts = (chart) => chart.counts.map((c) => ({
      label: String(c.count),
      chance: c.chance,
      at_least: c.at_least,
      // Of a count, at most is what at least the next leaves.
      at_most: { shown: "" },
    }));
    for (const s of report.symbols) {
      out.push(el("h4", {}, symbolName(s.symbol)));
      out.push(charted(counts(s), { title: `Chances of each count of ${s.symbol}` }));
    }
    if (report.less) {
      out.push(el("h4", {}, `${symbolName(report.less.symbol)} less ${symbolName(report.less.less)}`));
      out.push(charted(counts(report.less), { title: `${report.less.symbol} less ${report.less.less}` }));
    }
    return out;
  }

  function symbolName(name) {
    return offered?.symbols.find((s) => s.name === name)?.label ?? name;
  }

  /** The notation with one more, or one fewer, of a die: its term's count
   * changed, keeping what follows it, e.g. `kh1`, or a term added. */
  function changed(notation, die, by) {
    const terms = notation.split("+").map((t) => t.trim()).filter(Boolean);
    const index = terms.findIndex((t) => {
      const m = /^(\d+)[dD](.+?)((?:k[hl]\d+)?(?:!!?(?:>=-?\d+)?)?)$/i.exec(t);
      return m && m[2].toLowerCase() === die.toLowerCase();
    });
    if (index < 0) {
      return by > 0 ? [...terms, `1d${die}`].join(" + ") : notation;
    }
    const m = /^(\d+)[dD](.+?)((?:k[hl]\d+)?(?:!!?(?:>=-?\d+)?)?)$/i.exec(terms[index]);
    const count = Number(m[1]) + by;
    if (count <= 0) {
      terms.splice(index, 1);
    } else {
      // Keeping more dice than there are is no keeping.
      const keep = /^k[hl](\d+)/i.exec(m[3]);
      const rest = keep && Number(keep[1]) > count ? m[3].slice(keep[0].length) : m[3];
      terms[index] = `${count}d${m[2]}${rest}`;
    }
    return terms.join(" + ");
  }

  /** Counts the pool typed, once it stops changing. */
  function ask() {
    clearTimeout(waiting);
    waiting = setTimeout(count, WAIT_MS);
  }

  async function count() {
    const dice = parts.notation.value.trim();
    const mine = ++asked;
    if (!dice) {
      parts.result.replaceChildren(el("p", { className: "hint" }, "Add dice, or type them, e.g. 2d20kh1."));
      return;
    }
    const less = parts.one.value && parts.other.value ? `&less=${encodeURIComponent(`${parts.one.value},${parts.other.value}`)}` : "";
    parts.result.setAttribute("aria-busy", "true");
    try {
      const report = await request(`/chances?dice=${encodeURIComponent(dice)}${less}`);
      if (mine === asked) {
        parts.result.replaceChildren(...reportOf(report));
      }
    } catch (e) {
      if (mine === asked) {
        parts.result.replaceChildren(el("p", { className: "error" }, e.message));
      }
    } finally {
      if (mine === asked) {
        parts.result.removeAttribute("aria-busy");
      }
    }
  }

  /** Asks a player to roll the pool typed. */
  function askPool() {
    const dice = parts.notation.value.trim();
    if (!dice) {
      parts.said.textContent = "Add dice to ask a player for them.";
      return;
    }
    askForDialog({ kind: "dice", dice }, dice);
  }

  function setPool(notation) {
    parts.notation.value = notation;
    ask();
  }

  /** A button for each die, adding one, and one taking one away. */
  function dieButtons() {
    const dice = [
      ...(offered?.dice ?? []).map((d) => ({ die: `[${d.name}]`, label: d.label })),
      ...PLAIN.map((m) => ({ die: String(m), label: `d${m}` })),
    ];
    return el(
      "div",
      { className: "dice-buttons" },
      ...dice.map(({ die, label }) => el(
        "span",
        { className: "dice-die" },
        named(button(`+ ${label}`, () => setPool(changed(parts.notation.value, die, 1)), "small"), `Add a ${label}`),
        named(button("−", () => setPool(changed(parts.notation.value, die, -1)), "small"), `Take away a ${label}`),
      )),
    );
  }

  function symbolChoice(first) {
    const choose = el("select", {}, el("option", { value: "" }, first));
    for (const s of offered?.symbols ?? []) {
      choose.append(el("option", { value: s.name }, s.label));
    }
    choose.onchange = ask;
    return choose;
  }

  /** The GM's saved pools, on this game system, with Open, Rename and
   * Remove, and Save. Only a signed-in GM has a library. */
  function poolsPart() {
    if (!account) {
      return el("p", { className: "hint" }, "Sign in to save pools in your library.");
    }
    const list = el(
      "ul",
      { className: "dice-pools" },
      ...pools.map((p) => el(
        "li",
        {},
        el("span", { className: "dice-pool-name" }, p.name),
        " ",
        el("code", {}, p.dice),
        " ",
        named(button("Open", () => setPool(p.dice), "small"), `Open ${p.name}`),
        named(button("Rename", () => renamePool(p), "small"), `Rename ${p.name}`),
        named(button("Remove", () => removePool(p), "small"), `Remove ${p.name}`),
      )),
    );
    const name = el("input", { type: "text", maxLength: 100, required: true });
    name.setAttribute("aria-label", "Pool's name");
    return el(
      "div",
      {},
      el("h4", {}, "Saved pools"),
      pools.length ? list : el("p", { className: "hint" }, "None saved yet."),
      el(
        "form",
        {
          className: "dice-save",
          onsubmit: (event) => {
            event.preventDefault();
            savePool(name.value);
          },
        },
        el("label", {}, "Name ", name),
        el("button", { type: "submit" }, "Save pool"),
      ),
    );
  }

  async function readPools() {
    if (!account || !offered) {
      pools = [];
      return;
    }
    const said = await api(`/pools?system=${encodeURIComponent(offered.system)}`).catch(() => ({ pools: [] }));
    pools = said.pools;
  }

  async function redrawPools() {
    await readPools();
    parts.pools.replaceChildren(poolsPart());
  }

  async function savePool(name) {
    const dice = parts.notation.value.trim();
    if (!dice) {
      parts.said.textContent = "Add dice to save a pool.";
      return;
    }
    await trying(parts.said, async () => {
      await api("/pools", undefined, { method: "POST", body: { system: offered.system, name, dice } });
      parts.said.textContent = `Saved ${name.trim()}.`;
      await redrawPools();
    });
  }

  /** Renames a pool, in the page's dialog. */
  function renamePool(pool) {
    const name = el("input", { type: "text", maxLength: 100, required: true, value: pool.name });
    const said = el("p", { className: "error", "aria-live": "polite" });
    show(
      `Rename ${pool.name}`,
      el(
        "form",
        {
          className: "edit",
          onsubmit: async (event) => {
            event.preventDefault();
            await trying(said, async () => {
              await api(`/pools/${encodeURIComponent(pool.id)}`, undefined, { method: "POST", body: { name: name.value } });
              dialog.close();
              await redrawPools();
            });
          },
        },
        el("label", {}, "Name ", name),
        el("button", { type: "submit" }, "Rename"),
        said,
      ),
    );
  }

  async function removePool(pool) {
    if (!(await askSure(`Remove the saved pool ${pool.name}?`, "Remove it", "Keep it", { danger: true }))) {
      return;
    }
    await trying(parts.said, async () => {
      await api(`/pools/${encodeURIComponent(pool.id)}`, undefined, { method: "DELETE" });
      await redrawPools();
    });
  }

  /** Roll on a table: the game's and the scenario's random tables with a
   * label, found by typing, each rolled with a button, in the open or, with
   * Secret, for the GM alone; what it chose is said here and in the Log
   * (see Random tables in docs/dsl/tables.md), with Start beside it for each prepared
   * encounter its row names, e.g. on a table of wandering creatures.
   * Nothing if there are none. */
  function tablesPart(tables) {
    if (!tables.length) {
      return null;
    }
    const secret = el("input", { type: "checkbox" });
    const said = el("p", { className: "table-roll-said", "aria-live": "polite" });
    const starts = el("div", { className: "buttons table-roll-starts" });
    const list = el("ul", { className: "table-roll-list" });
    const find = el("input", {
      type: "search",
      placeholder: "Find a table",
      autocomplete: "off",
      oninput: () => draw(),
    });
    find.setAttribute("aria-label", "Find a table");
    // A table whose roll does something (`rolled_by`, see Random tables in
    // docs/dsl/tables.md): its Roll opens the command which rolls it and does
    // it, for the places where the party is, as any command's dialog does
    async function rollByCommand(t) {
      said.textContent = "";
      starts.replaceChildren();
      await trying(said, async () => {
        const offered = (await request("/commands")).commands.find((c) => c.command === t.command.name);
        if (!offered) {
          said.textContent = `${t.command.label} is not offered now.`;
          return;
        }
        commandsFor(session.table, { command: offered, on: t.command.on, secret: secret.checked });
      });
    }
    async function roll(t) {
      said.textContent = "";
      starts.replaceChildren();
      await trying(said, async () => {
        const answer = await request(`/tables/${encodeURIComponent(t.name)}/roll`, {
          method: "POST",
          body: { secret: secret.checked },
        });
        if (answer.kind !== "accepted" || !answer.rolled) {
          said.textContent = answer.reason ?? "The table could not be rolled.";
          return;
        }
        const hidden = secret.checked ? " (secret)" : "";
        // A row which rolls another table: each row it went on to choose
        const then = (answer.rolled.then ?? []).map((n) => ` Then ${n.label}: ${n.total}. ${n.said}`).join("");
        said.textContent = `${t.label}: ${answer.rolled.total}. ${answer.rolled.said}${then}${hidden}`;
        starts.replaceChildren(
          ...(answer.rolled.encounters ?? []).map((e) =>
            named(button(`Start ${e.label}`, () => startPreparedNamed(e.name), "small main"), `Start ${e.label}, which the roll chose`)),
        );
      });
    }
    function draw() {
      const words = find.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      const shown = tables.filter((t) => words.every((w) => t.label.toLowerCase().includes(w)));
      list.replaceChildren(
        ...shown.map((t) => el(
          "li",
          {},
          named(button(`Roll ${t.label}`, () => (t.command ? rollByCommand(t) : roll(t)), "small"), `Roll on ${t.label}, ${t.dice}`),
          " ",
          // The bare roll stays to hand, which does nothing but say the row
          t.command ? named(button("Roll alone", () => roll(t), "small"), `Roll on ${t.label} alone, without ${t.command.label}`) : null,
          t.command ? " " : null,
          // A player rolls it, as the GM asks (see The GM's own asks in docs/engine/gm.md)
          named(button("Ask...", () => askForDialog({ kind: "table", table: t.name }, `a roll on ${t.label}`), "small"), `Ask a player to roll on ${t.label}`),
          el("span", { className: "hint" }, t.command ? ` ${t.dice}, runs ${t.command.label}` : ` ${t.dice}`),
        )),
      );
      if (!shown.length) {
        list.append(el("li", { className: "hint" }, "No table's name has those words."));
      }
    }
    draw();
    return el(
      "div",
      { className: "table-roll" },
      el("h4", {}, "Roll on a table"),
      // Typing to find one is worth it only for a long list
      tables.length > 6 ? find : null,
      el("label", { className: "table-roll-secret" }, secret, " Secret: only you see the roll and what it chose"),
      list,
      said,
      starts,
    );
  }

  /** Ask a player to draw: each deck which declares its discard (see Decks
   * in DSL.md), with how many cards it has, and Ask... beside it, which
   * asks a player to draw one onto its discard. Nothing if there are none. */
  function decksPart(decks) {
    if (!decks.length) {
      return [];
    }
    return [
      el("h4", {}, "Ask a player to draw"),
      el(
        "ul",
        { className: "table-roll-list" },
        ...decks.map((d) => el(
          "li",
          {},
          named(button("Ask...", () => askForDialog({ kind: "card", deck: d.entity, container: d.container }, `a card from ${d.label}`), "small"), `Ask a player to draw from ${d.label}`),
          ` ${d.label}`,
          el("span", { className: "hint" }, ` ${d.cards} ${d.cards === 1 ? "card" : "cards"}, ${d.discarded} discarded`),
        )),
      ),
    ];
  }

  /** What one answer came to: the number, the row it chose, or the card. */
  function cameTo(l) {
    if (l.card) {
      return l.card.name;
    }
    if (l.what.kind === "card") {
      return "nothing, as the deck was empty";
    }
    return l.said ? `${l.total}: ${l.said}` : String(l.total ?? "");
  }

  /** Asked lately: who answered the GM's own asks, newest first, each with
   * who, what was asked, what it came to, its card small, who saw it where
   * not everyone did, when, and the reason under it (see The GM's own asks
   * in docs/engine/gm.md). Nothing before anyone has. */
  function latelyPart(lately) {
    if (!lately.length) {
      return [];
    }
    const seen = { player: " (the player and you)", gm: " (secret)" };
    return [
      el("h4", {}, "Asked lately"),
      el(
        "ol",
        { className: "asked-lately" },
        ...lately.map((l) => {
          const when = new Date(l.time);
          return el(
            "li",
            {},
            el("span", { className: "asked-who" }, l.who),
            ` · ${l.asked}: `,
            el("strong", { className: "asked-came" }, cameTo(l)),
            l.card ? cardFigure(l.card, true) : null,
            el("span", { className: "hint" }, seen[l.seen] ?? ""),
            " ",
            el("time", { className: "hint", dateTime: when.toISOString() }, when.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })),
            l.reason ? el("div", { className: "hint asked-reason" }, l.reason) : null,
          );
        }),
      ),
    ];
  }

  /** Reads who asked lately and the decks again, once the world has moved
   * on since they were last read, as an answer or a draw comes. */
  async function readLately() {
    const at = session.summary?.last_entry ?? null;
    if (!parts || at === lateAt) {
      return;
    }
    lateAt = at;
    const path = world;
    const [lately, decks] = await Promise.all([
      request("/asks/lately").then((r) => r.lately).catch(() => []),
      request("/decks").then((r) => r.decks).catch(() => []),
    ]);
    if (world !== path || !parts) {
      return;
    }
    parts.lately.replaceChildren(...latelyPart(lately));
    parts.decks.replaceChildren(...decksPart(decks));
  }

  /** Builds the panel for `path`, the world it is open on, reading its
   * dice, its random tables and the GM's saved pools. */
  async function build(path) {
    world = path;
    offered = await request("/dice").catch(() => ({ system: "", dice: [], symbols: [] }));
    const tables = await request("/tables").then((r) => r.tables).catch(() => []);
    await readPools();
    const notation = el("input", {
      type: "text",
      placeholder: "e.g. 2d20kh1 or 3d[ability] + 2d[difficulty]",
      spellcheck: false,
      autocomplete: "off",
      oninput: ask,
    });
    notation.setAttribute("aria-label", "Dice");
    const one = symbolChoice("Count");
    const other = symbolChoice("less");
    one.setAttribute("aria-label", "A symbol");
    other.setAttribute("aria-label", "Less a symbol");
    parts = {
      notation,
      one,
      other,
      result: el("div", { className: "dice-result", "aria-live": "polite" }),
      said: el("p", { className: "hint", "aria-live": "polite" }),
      pools: el("div", {}),
      lately: el("div", { className: "asked-lately-part", "aria-live": "polite" }),
      decks: el("div", { className: "deck-ask" }),
    };
    lateAt = null;
    parts.pools.replaceChildren(poolsPart());
    // Filled in place, as the page may already show it.
    if (world !== path) {
      return;
    }
    pane.replaceChildren(...[
      el("h3", {}, "Dice"),
      // Who rolled or drew lately first, to be read at a glance
      parts.lately,
      dieButtons(),
      el("label", {}, "Pool ", notation),
      // A player rolls the pool, as the GM asks: a fate die, say (see The
      // GM's own asks in docs/engine/gm.md)
      el("p", { className: "dice-ask" }, named(button("Ask a player to roll it...", askPool, "small"), "Ask a player to roll the pool")),
      offered.symbols.length ? el("p", { className: "dice-less" }, one, " ", other) : null,
      parts.result,
      parts.pools,
      parts.said,
      tablesPart(tables),
      parts.decks,
    ].filter(Boolean));
    count();
    readLately();
  }

  /** The panel, made once for each world and kept through redraws. */
  function element() {
    if (world !== session.path) {
      pane = el("section", { className: "view-panel dice-panel" }, el("h3", {}, "Dice"), el("p", { className: "hint" }, "Reading the game's dice..."));
      world = session.path;
      build(session.path);
    } else {
      readLately();
    }
    return pane;
  }

  /** The chances of the roll at Timeline entry `id`, in the dialog, with
   * `back` to where it was opened from. */
  async function rollChances(id, back = null) {
    try {
      if (!offered) {
        offered = await request("/dice").catch(() => null);
      }
      const report = await request(`/timeline/${id}/chances`);
      const thrown = report.thrown;
      const fixed = report.fixed !== "0" ? ` (with ${report.fixed} beside the dice)` : "";
      show(
        `Chances: ${report.name}`,
        ...(back ? [button("Back to the Timeline", back, "small")] : []),
        el("p", {}, `${thrown.total} on ${report.notation}${fixed}: at least ${thrown.total}, ${thrown.at_least.shown}; at most ${thrown.total}, ${thrown.at_most.shown}`),
        el("p", { className: "hint" }, "The chances of the dice as they were thrown, before anything changed the roll."),
        ...reportOf(report, thrown.total),
      );
    } catch (e) {
      show("Chances", el("p", { className: "error" }, e.message));
    }
  }

  return { element, rollChances, chart };
})();
