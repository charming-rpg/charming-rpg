// A design's versions, its test worlds, and publishing it.
import { ask } from "./app.js";
import { show as showDialog } from "./dialogs.js";
import { Engine } from "./engine.js";
import { PlacesTab } from "./placestab.js";
import { Problems } from "./problems.js";
import { Component, h, hbutton, hnamed } from "./vdom.js";
import { restoreVersion, summaryOf, when } from "./workshop.js";

/** One change a version made, by name, e.g. "Added guard to Ovin's sermon";
 * a file which no name says is said as itself. */
function changeSaid(c) {
  const done = { added: "Added", changed: "Changed", removed: "Removed" }[c.change] ?? "Changed";
  const held = { added: "to", removed: "from" }[c.change] ?? "in";
  return `${done} ${c.name ?? c.file}${c.in ? ` ${held} ${c.in}` : ""}`;
}

/** The most changes a version's line says, the rest under its Details. */
const ON_THE_LINE = 3;

/** A version's line: its first changes by name, or, where the server can
 * name none, its files and lines. */
function lineOf(v) {
  if (!v.changes?.length) {
    return summaryOf(v);
  }
  const more = v.changes.length - ON_THE_LINE;
  return v.changes.slice(0, ON_THE_LINE).map(changeSaid).join(", ") + (more > 0 ? `, and ${more} more` : "");
}

/** One version in the Versions dialog, with going back to it and naming it. */
class VersionRow extends Component {
  naming = false;
  detailed = false;
  typed = null;

  async setName(w, v, name) {
    try {
      const answer = await w.api(`/designs/${w.design.id}/versions/${v.revision}/name`, null, { method: "PUT", body: { name } });
      Object.assign(v, { name: answer.name ?? null });
      this.naming = false;
      this.typed = null;
      this.setState({});
    } catch (e) {
      w.fail(e);
    }
  }

  componentDidUpdate() {
    // The field just opened takes the focus
    if (this.naming && !this.wasNaming) {
      this.input?.focus();
    }
    this.wasNaming = this.naming;
  }

  render({ w, v }) {
    return h(
      "li",
      { className: v.name ? "named" : "" },
      // One line: what it is, then its buttons, the words cut short and not
      // the buttons, which a form under it for a name does not move
      h(
        "span",
        { className: "ws-version-label", title: `Revision ${v.revision}, ${when(v.saved)} · ${lineOf(v)}` },
        v.name ? h("strong", null, `${v.name} · `) : null,
        h("span", { className: "ws-version-when" }, `Revision ${v.revision}, ${when(v.saved)}`),
        h("span", { className: "hint ws-version-said" }, ` · ${lineOf(v)}`),
      ),
      " ",
      v.changes?.length
        ? h(
            "button",
            {
              type: "button",
              className: "small",
              "aria-expanded": String(this.detailed),
              "aria-label": `Details of revision ${v.revision}`,
              onclick: () => {
                this.detailed = !this.detailed;
                this.setState({});
              },
            },
            "Details",
          )
        : null,
      v.changes?.length ? " " : null,
      v.revision === w.design.revision
        ? h("span", { className: "hint" }, "(now)")
        : hnamed(hbutton("Go back to this", () => restoreVersion(w, v)), `Go back to revision ${v.revision}`),
      " ",
      hnamed(
        hbutton(v.name ? "Rename" : "Name it", () => {
          this.naming = !this.naming;
          this.setState({});
        }, "small"),
        `${v.name ? "Rename" : "Name"} revision ${v.revision}`,
      ),
      v.name ? " " : null,
      v.name ? hnamed(hbutton("Take the name off", () => this.setName(w, v, null), "small"), `Take the name off revision ${v.revision}`) : null,
      h(
        "form",
        {
          className: "ws-version-name",
          hidden: !this.naming,
          onsubmit: (event) => {
            event.preventDefault();
            this.setName(w, v, this.typed ?? v.name ?? "");
          },
        },
        hnamed(
          h("input", {
            maxLength: 100,
            autocomplete: "off",
            placeholder: "e.g. Before the wight",
            value: this.typed ?? v.name ?? "",
            ref: (input) => {
              this.input = input;
            },
            oninput: (event) => {
              this.typed = event.target.value;
            },
          }),
          `Name of revision ${v.revision}`,
        ),
        " ",
        h("button", { type: "submit" }, "Keep"),
      ),
      this.detailed && v.changes?.length
        ? h(
            "div",
            { className: "ws-version-changes" },
            h("ul", null, ...v.changes.map((c) => h("li", null, changeSaid(c)))),
            h("p", { className: "hint" }, `Files and lines: ${summaryOf(v)}`),
          )
        : null,
    );
  }
}

export async function versions(w) {
  if (!(await w.keep())) {
    return;
  }
  try {
    const listed = await w.api(`/designs/${w.design.id}/versions`);
    showDialog(
      "Versions",
      h("p", { className: "hint" }, `The last ${listed.versions.filter((v) => !v.name).length} saves, and those you named, which are kept however many come after.`),
      h("ul", { className: "ws-versions" }, ...listed.versions.map((v) => h(VersionRow, { key: v.revision, w, v }))),
    );
  } catch (e) {
    w.fail(e);
  }
}

/** Whether a design is a Content Layer of house rules, not a scenario:
 * one of its files has a `layer` block (see Content Layers in docs/dsl/content-layers.md). */
export function isLayer(design) {
  return Object.entries(design?.files ?? {}).some(([path, text]) => path.endsWith(".charmrpg") && /^layer "/m.test(text));
}

/** The scenario a layer is tried under, chosen in a dialog, or null. */
async function scenarioToTry(w) {
  let scenarios = [];
  try {
    scenarios = (await w.api("/content")).scenarios.filter((s) => s.system === w.design.system && !s.errors);
  } catch (e) {
    w.fail(e);
    return null;
  }
  if (scenarios.length === 0) {
    w.fail(new Error("This server has no scenario on this game system to try the house rules under."));
    return null;
  }
  return new Promise((resolve) => {
    let chosen = scenarios[0].id;
    const dialog = document.getElementById("dialog");
    const done = (value) => {
      dialog.removeEventListener("close", cancelled);
      dialog.close();
      resolve(value);
    };
    const cancelled = () => resolve(null);
    dialog.addEventListener("close", cancelled, { once: true });
    showDialog(
      "Try the house rules",
      h(
        "label",
        null,
        "Under the scenario",
        h("select", { onchange: (event) => (chosen = event.target.value) }, ...scenarios.map((s) => h("option", { key: s.id, value: s.id }, s.name ?? s.id))),
      ),
      h("p", { className: "hint" }, "A test world of it, with these house rules under it."),
      hbutton("Play", () => done(chosen)),
    );
  });
}

/** The input which uploads a new version, zipped, which More's button
 * opens. */
export function newVersionInput(w) {
  return h("input", {
    type: "file",
    accept: ".zip,application/zip",
    hidden: true,
    "aria-label": "A new version, zipped",
    ref: (input) => {
      if (input) {
        w.versionInput = input;
      }
    },
    onchange: async (event) => {
      const input = event.target;
      const file = input.files[0];
      if (!file) {
        return;
      }
      if (!(await w.keep())) {
        return;
      }
      try {
        const saved = await w.api(`/designs/${w.design.id}/upload?revision=${w.design.revision}`, null, {
          method: "PUT",
          bytes: await file.arrayBuffer(),
        });
        await w.reload();
        w.showCheck(saved.check);
        w.tell(`Uploaded as revision ${saved.revision}.`);
      } catch (e) {
        w.fail(e);
      }
      input.value = "";
    },
  });
}

/** The test world Play again replaces: the newest made to play, unless
 * someone else is in it (see Test worlds and publishing in docs/page/gm-screen.md). The server may still keep it, if it is open. */
export function replaced(w) {
  const last = (w.design?.worlds ?? []).filter((t) => t.kind !== "draw").at(-1);
  return last && !last.joined ? last.world : null;
}

/** The test worlds listed, each with Open and Remove; one drawn in and
 * left offered back, so what was drawn is taken or thrown away (see Test worlds and publishing in docs/page/gm-screen.md). */
export function testWorlds(w) {
  const worlds = w.design?.worlds ?? [];
  const left = worlds.filter((t) => t.kind === "draw" && t.world !== w.drawing);
  return [
    h("h2", null, "Test worlds"),
    ...left.map((t) =>
      hnamed(
        h(
          "div",
          { key: `left:${t.world}`, className: "ws-drawn-left", role: "group" },
          h("p", null, `Maps drawn in ${t.world} were not taken.`),
          hnamed(hbutton("Take them", () => w.takeLeft(t.world), "small main"), `Take the maps drawn in ${t.world}`),
          " ",
          hnamed(hbutton("Remove it", () => w.removeTest(t.world), "small remove"), `Remove ${t.world}`),
        ),
        `Maps drawn in ${t.world}`,
      ),
    ),
    worlds.length
      ? h(
          "ul",
          null,
          // The newest first
          ...[...worlds].reverse().map((t) =>
            h(
              "li",
              { key: t.world },
              h("span", { className: "ws-test-name" }, t.world),
              t.kind === "draw" ? h("span", { className: "hint" }, " drawing") : "",
              t.joined ? h("span", { className: "hint" }, " others in it") : "",
              // The one Play again takes the place of
              t.world === replaced(w) ? h("span", { className: "hint ws-replaced" }, " Play again replaces this") : "",
              " ",
              hnamed(hbutton("Open", () => w.enter(t.world, t.kind === "draw", null, w.tabNow, null, w.path), "small"), `Open ${t.world}`),
              hnamed(hbutton("Take its maps", () => w.takeMaps(t.world), "small"), `Take the maps of ${t.world}`),
              hnamed(hbutton("Remove", () => w.removeTest(t.world), "small remove"), `Remove ${t.world}`),
            ),
          ),
        )
      : h("p", { className: "hint" }, "None yet. Play makes a world from the design as it is, with you as its GM, to try it. To play it with a group, publish it."),
  ];
}

/** Reads again what another tab may change of a design: its test worlds,
 * and whether it is published. Its files stay as they are here, as the
 * Editor keeps what is not saved. */
export async function readTestsAgain(w) {
  const design = await w.api(`/designs/${w.id}`);
  w.design.worlds = design.worlds;
  w.design.published = design.published;
  w.paint();
}

/** The design's warnings, each with its place, before it is published:
 * whether to publish anyway. A warning is not an error, so it is the
 * GM's to decide; going to one leaves the question, and Publish asks
 * again. */
function publishWarned(w, warnings) {
  return new Promise((done) => {
    const dialog = document.getElementById("dialog");
    let choice = false;
    dialog.addEventListener("close", () => done(choice), { once: true });
    const names = Problems.namesIn(w.design.files);
    const there = (file, line) => {
      dialog.close();
      w.choose(file, line);
    };
    const showMe = (spec) => {
      dialog.close();
      w.showTab("guide", spec);
    };
    showDialog(
      "Publish with warnings?",
      h(
        "div",
        { className: "publish-warnings" },
        h("p", null, `The check has ${warnings.length} warning${warnings.length === 1 ? "" : "s"}. The design can still be published, but they may be worth a look first.`),
        h("ul", { className: "ws-problems" }, ...warnings.map((p, i) => h("li", { key: i, className: "warning" }, ...Problems.say(p, { files: w.design.files, goTo: there, show: isLayer(w.design) ? null : showMe, names })))),
        h(
          "div",
          { className: "buttons" },
          hbutton("Publish anyway", () => {
            choice = true;
            dialog.close();
          }, "main"),
          hbutton("Cancel", () => dialog.close()),
        ),
      ),
    );
  });
}

/** The design as it is now made what New world offers, checked first,
 * and its warnings told before it is. */
export async function publish(w) {
  if (!(await w.keep())) {
    return;
  }
  try {
    const check = await w.api(`/designs/${w.design.id}/check`, null, { method: "POST" });
    w.showCheck(check);
    if (check.ok && (check.warnings ?? []).length && !(await publishWarned(w, check.warnings))) {
      return;
    }
  } catch (e) {
    return w.fail(e);
  }
  try {
    const done = await w.api(`/designs/${w.design.id}/publish`, null, { method: "POST", body: { revision: w.design.revision } });
    w.design.published = { revision: done.revision, scenario: done.scenario };
    w.paint();
    w.tell(`Published: New world offers it as ${w.design.name} (yours, from the Workshop). Worlds already made from it are as they were.`);
  } catch (e) {
    w.fail(e);
  }
}

/** The design taken out of New world; its worlds go on. */
export async function unpublish(w) {
  try {
    await w.api(`/designs/${w.design.id}/publish`, null, { method: "DELETE" });
    w.design.published = undefined;
    w.paint();
    w.tell("Unpublished: New world no longer offers it. Worlds made from it go on.");
  } catch (e) {
    w.fail(e);
  }
}

/** The maps of a world drawn in and left taken into the design, then the
 * world removed once all it had is in it. */
export async function takeLeft(w, world) {
  const taken = await w.takeMaps(world, false);
  if (!taken?.whole) {
    return;
  }
  await w.api(`/worlds/${encodeURIComponent(world)}`, null, { method: "DELETE" }).catch(w.fail);
  w.design.worlds = w.design.worlds.filter((t) => t.world !== world);
  w.paint();
}

/** The maps as they are in a test world, walls, terrain, regions and
 * doors drawn there, taken back into the design (see Exporting a map in
 * docs/engine/maps.md), saying what was taken and what was not; `null` if it was
 * cancelled or refused, and else whether all of it was. */
export async function takeMaps(w, world, asking = true) {
  if (
    asking &&
    !(await ask(
      [
        "Their walls, terrain, regions, light and doors replace the design's.",
        "Triggers made with Triggers are added; one changed is written again.",
        "Where the party stands is kept as where it starts, and what else they say is kept.",
        "You are told of any trigger which cannot be taken.",
      ],
      "Take the maps",
      "Take nothing",
      { title: `Take the maps from ${world}?` },
    ))
  ) {
    w.tell(`Nothing was taken from ${world}: the design is as it was.`);
    return null;
  }
  try {
    if (!(await w.keep())) {
      return null;
    }
    const taken = await w.api(`/designs/${w.design.id}/maps/take`, null, {
      method: "POST",
      body: { world, revision: w.design.revision },
    });
    await w.reload();
    w.showCheck(taken.check);
    const left = taken.left_out ?? [];
    const notTaken = left.length ? ` Not taken, so put in by hand: ${left.join("; ")}.` : "";
    // By the names the design gives them, not their keys (a play-test found
    // "Took the_drowned_temple, sesk_s_hollow")
    const names = Problems.namesIn(w.design.files);
    const called = (key) => names.get(`map.${key}`) ?? names.get(`entity.${key}`) ?? key.replace(/_/g, " ");
    const placed = taken.placed?.length
      ? ` Where ${taken.placed.map(called).join(", ")} ${taken.placed.length === 1 ? "stands" : "stand"} is kept too, as where they start.`
      : "";
    w.tell(taken.maps.length || placed
      ? `Took ${taken.maps.length ? taken.maps.map(called).join(", ") : "where the party stands"} from ${world} into the design.${placed}${notTaken}`
      : `Nothing was drawn in ${world}: its maps are as the design has them, so the design is as it was.${notTaken}`);
    return { whole: left.length === 0 };
  } catch (e) {
    w.fail(e);
    return null;
  }
}

/** A world is made only from a design with no errors, so the page says
 * so in the designer's words, as the server's answer is the whole check. */
export function cannotPlay(w, what) {
  const lastCheck = w.lastCheck;
  if (!lastCheck || lastCheck.ok) {
    return false;
  }
  const count = lastCheck.errors.length || 1;
  // The loader's words for a scenario with no characters in it
  const noParty = lastCheck.errors.some((p) => p.message?.includes("needs `player` or `players`"));
  const said = `${what} makes a world from the design, so the design must have no errors first. It has ${count}, listed under Check.`;
  if (noParty) {
    // Said as a GM says it, with the guide's step which makes them, not the
    // language's `players` (a play-test found "players = [hero]")
    w.saying = {
      error: true,
      content: [`${said} A world needs its party first: the characters who play it. `, hbutton("Make a character", () => w.showTab("guide", { step: "table" }), "main")],
    };
    w.paint();
    return true;
  }
  w.fail(new Error(said));
  return true;
}

/** Drawing the design's maps with the page's map tools: a world made
 * from it for that alone, whose maps are taken back on coming back from
 * it, and which is then removed (see Drawing a design's maps in
 * MVP44.md). `map`, a map's key, is the one shown first, as a picture
 * of it in the Blocks and maps view was clicked. */
export async function drawMaps(w, map = null, then = null) {
  if (!(await w.keep())) {
    return;
  }
  if (w.cannotPlay("Draw the maps")) {
    return;
  }
  try {
    // Whether it has a map is read by the module, which a design just
    // opened may not have yet: without it, a design with maps was said to
    // have none
    w.mod ??= await Engine.load("workshop");
    // A design with no map has nothing to draw on: offered a place first
    // (see Drawing a design's maps in MVP44.md)
    if (!PlacesTab.hasMap({ files: () => w.design.files, call: w.call })) {
      const { place_types: types } = await w.api(`/designs/${w.design.id}/guide`);
      if (types?.length && !(await mapFirst(w))) {
        return;
      }
    }
    const made = await w.api(`/designs/${w.design.id}/play`, null, { method: "POST", body: { draw: true } });
    w.enter(made.id, true, then, w.tabNow, map, w.path);
  } catch (e) {
    w.fail(e);
  }
}

/** Says a design with no map has nothing to draw on, and offers Add a
 * place…, which goes to the Places and maps tab; whether to make the test
 * world anyway. */
function mapFirst(w) {
  return new Promise((done) => {
    const dialog = document.getElementById("dialog");
    let choice = false;
    dialog.addEventListener("close", () => done(choice), { once: true });
    showDialog(
      "Draw the maps",
      h("p", null, "The design has no place with a map yet, so there is nothing to draw on. Add a place makes one, with its grid, columns, rows and scale."),
      h(
        "div",
        { className: "buttons" },
        hbutton("Add a place…", () => {
          dialog.close();
          w.showTab("places", "add");
        }, "main"),
        hbutton("Make a test world anyway", () => {
          choice = true;
          dialog.close();
        }),
      ),
    );
  });
}

/** Back from it, the maps are taken if the designer says so, and the
 * world goes once all it has is in the design; what happened is said. */
export async function cameBackFromDrawing(w, world) {
  if (
    !(await ask([`Take them, and ${world} is removed.`, `Leave them, and nothing is taken: ${world} stays among the test worlds.`], `Take them, remove ${world}`, "Leave them", { title: `Take the maps you drew in ${world}?` }))
  ) {
    w.tell(`The maps drawn in ${world} were not taken: the design is as it was. ${world} is kept among the test worlds, where Take its maps takes them.`);
    return;
  }
  const taken = await w.takeMaps(world, false);
  if (!taken) {
    return;
  }
  if (!taken.whole) {
    w.saying = { ...w.saying, content: `${w.saying.content ?? ""} ${world} is kept among the test worlds, with what was not taken.` };
    w.paint();
    return;
  }
  await w.api(`/worlds/${encodeURIComponent(world)}`, null, { method: "DELETE" }).catch(w.fail);
  w.design.worlds = w.design.worlds.filter((t) => t.world !== world);
  w.paint();
}

export async function removeTest(w, world) {
  if (!(await ask("The test world goes for good.", "Remove for good", "Cancel", { title: `Remove ${world}?`, danger: true }))) {
    return;
  }
  try {
    await w.api(`/worlds/${encodeURIComponent(world)}`, null, { method: "DELETE" });
    w.design.worlds = w.design.worlds.filter((t) => t.world !== world);
    w.paint();
  } catch (e) {
    w.fail(e);
    // It may be gone already, e.g. removed in another window: its row is
    // mended by reading the design's worlds again
    await readTestsAgain(w).catch(() => {});
    // `readTestsAgain` paints, which keeps what was said
  }
}

/** A new world from the design as it is now, replacing the newest play
 * test, unless `fresh` or the server keeps it, and the new one opened.
 * `then` is what to do in it: "end" opens the End dialog, and "end:" and an ending's name
 * opens it with that ending chosen. */
export async function play(w, encounter, then, fresh = false) {
  if (!(await w.keep())) {
    return;
  }
  if (w.cannotPlay(encounter ? "Play it" : "Play")) {
    return;
  }
  // A layer is tried under one of the server's scenarios on its game
  // system (see Content Layers in docs/dsl/content-layers.md)
  const under = isLayer(w.design) ? await scenarioToTry(w) : null;
  if (isLayer(w.design) && !under) {
    return;
  }
  try {
    const body = encounter ? { encounter } : {};
    if (under) {
      body.scenario = under;
    }
    if (!fresh) {
      body.replace = true;
    }
    const made = await w.api(`/designs/${w.design.id}/play`, null, { method: "POST", body });
    if (made.refused) {
      alert(`${made.id} is made, but ${encounter} was not started: ${made.refused}`);
    }
    if (made.kept) {
      alert(`${made.id} is made, and ${made.kept.why}.`);
    }
    w.enter(made.id, false, then, w.tabNow, null, w.path);
  } catch (e) {
    w.fail(e);
  }
}
