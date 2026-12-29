// The workshop: a GM's designs, scenarios being made on a game system, and
// each of a design's files as its text and as its structure, each following
// the other as the designer types (see The workshop and The text and the
// structure in MVP44.md). The structure is read, and edits to it made, by
// the workshop's module, in the browser; the server keeps each file as it
// is changed, and checks it. It knows no game: every name is the design's.
// Text only ever goes in as text, and every element is made one at a time.
import { ask, el, gamesFirst, kindTag, openGuide, readAgainWhenBack } from "./app.js";
import { Blocks } from "./blocks.js";
import { blocksOf } from "./designtext.js";
import { Creation } from "./creation.js";
import { show as showDialog } from "./dialogs.js";
import { Editor } from "./editor.js";
import { Encounters } from "./encounters.js";
import { Endings } from "./endings.js";
import { Engine } from "./engine.js";
import { GmPage } from "./gm.js";
import { GraphView } from "./graph.js";
import { Guide } from "./guide.js";
import { MapPictures } from "./mappictures.js";
import { begin } from "./measure.js";
import { Party } from "./party.js";
import { PlacesTab } from "./placestab.js";
import { Problems } from "./problems.js";
import { Prose } from "./prose.js";
import { Recipes } from "./recipes.js";
import { Component, Dom, h, hbutton, hnamed, keyed, render } from "./vdom.js";
import { possessive } from "./words.js";
import { choose, draw, edit, fileList, goTo, read, showBlocks, typed, undo, undoFile, undoKeys } from "./workshopfiles.js";
import { cameBackFromDrawing, cannotPlay, drawMaps, isLayer, newVersionInput, play, publish, readTestsAgain, removeTest, replaced, takeLeft, takeMaps, testWorlds, unpublish, versions } from "./workshoptests.js";

/** Lists the designs on the first screen again, e.g. once one is
 * imported, so it is there at once. */
let reloadList = null;

// How long typing rests before the structure is read again, and before
// the file is kept
export const READ_AFTER_MS = 250;
const KEEP_AFTER_MS = 800;
// Rows of a CSV file shown at first, before Show all
export const ROWS_AT_FIRST = 100;

export const when = (ms) => new Date(ms).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });

/** Saves bytes as a file the browser downloads. */
function download(bytes, name, type = "application/zip") {
  const url = URL.createObjectURL(new Blob([bytes], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** A button which says it is busy, and cannot be pressed again, while
 * what it does is done, e.g. "Checking…". */
class BusyButton extends Component {
  busy = false;

  render({ text, busy, act, className = "", title, hidden, label, disabled = false }) {
    return h(
      "button",
      {
        type: "button",
        className,
        title: title ?? null,
        // Said whole to a screen reader where the words shown are short
        "aria-label": this.busy ? null : label ?? null,
        hidden: hidden ?? false,
        disabled: this.busy || disabled,
        "aria-busy": this.busy ? "true" : null,
        onclick: async () => {
          this.busy = true;
          this.setState({});
          try {
            await act();
          } finally {
            this.busy = false;
            this.setState({});
          }
        },
      },
      this.busy ? busy : text,
    );
  }
}

/** A scenario's id, as the server makes it, for a download's name. */
const folderOf = (name) => {
  const id = name.toLowerCase().replace(/[^a-z0-9]+/g, "_").replace(/^_+|_+$/g, "");
  return /^[a-z]/.test(id) ? id : `scenario_${id}`.replace(/_+$/, "");
};

/**
 * Buttons which each unfold a form below them, one at a time, and fold it
 * again (the first screen's own, `drawers` in `library.js`, are made by
 * `el`). Each item is `{ label, form }`, `form` given whether it is hidden.
 * The one opened takes the focus.
 */
class Drawers extends Component {
  state = { open: -1 };
  drawer = null;

  toggle(i) {
    this.setState(({ open }) => ({ open: open === i ? -1 : i }));
  }

  componentDidUpdate(_, before) {
    if (this.state.open >= 0 && this.state.open !== before.open) {
      this.drawer?.children[this.state.open]?.querySelector("input, select, textarea")?.focus();
    }
  }

  render({ items }, { open }) {
    return [
      h(
        "div",
        { className: "drawer-bar" },
        ...items.map((item, i) => h("button", { type: "button", "aria-expanded": String(open === i), onclick: () => this.toggle(i) }, item.label)),
      ),
      h("div", { className: "drawer", ref: (box) => (this.drawer = box) }, ...items.map((item, i) => keyed(item.form(open !== i), i))),
    ];
  }
}

/** What a game system is, for the select which chooses it: the options of
 * those without errors. */
const systemOptions = (content) => {
  const option = (g) => h("option", { value: g.id }, g.name ?? g.id);
  const usable = content.systems.filter((g) => !g.errors);
  // The games to play first, the small examples and test fixtures after, under Examples
  const real = usable.filter((g) => !kindTag(g));
  const rest = usable.filter((g) => kindTag(g));
  return [
    ...(real.length ? [h("optgroup", { label: "Games" }, ...real.map(option))] : []),
    ...(rest.length ? [h("optgroup", { label: "Examples" }, ...rest.map(option))] : []),
  ];
};

// House rules, a Content Layer over the game system, rather than a
// scenario (see Content Layers in docs/dsl/content-layers.md)
const LAYER = "#layer";

/**
 * The Workshop box on the first screen: the GM's designs, and making one,
 * blank, from a scenario, or from a zipped folder, each folded behind its
 * button, with the `tools` given beside them (each `{ label, form }`, the
 * form an element). Kept as it is typed while the designs are read again.
 */
/** How many designs it takes for the list to have a search. */
const FIND_FROM = 6;

class WorkshopBox extends Component {
  state = {
    designs: null,
    failed: null,
    content: { systems: [], scenarios: [] },
    name: "",
    system: "",
    from: "",
    guided: true,
    making: false,
    zipName: "",
    zipSystem: "",
    find: "",
  };
  list = null;

  componentDidMount() {
    this.props.reading(this.load);
    readAgainWhenBack("designs", this.list, this.load);
    this.load();
  }

  /** The designs and what the server offers, read again: what is chosen
   * stays where it is still offered. */
  load = async () => {
    try {
      const [designs, content] = await Promise.all([this.props.api("/designs"), this.props.api("/content")]);
      const has = (id) => content.systems.some((g) => !g.errors && g.id === id);
      const first = gamesFirst(content.systems.filter((g) => !g.errors))[0]?.id ?? "";
      this.setState(({ system, zipSystem }) => ({
        designs: designs.designs,
        failed: null,
        content,
        system: has(system) ? system : first,
        zipSystem: has(zipSystem) ? zipSystem : first,
      }));
    } catch (e) {
      this.setState({ failed: e.message });
    }
  };

  async make(event) {
    event.preventDefault();
    const { api, said, open } = this.props;
    const { name, system, from, guided } = this.state;
    said.textContent = "";
    // Busy while it is made, which copying a scenario takes a moment
    this.setState({ making: true });
    try {
      const body = { name: name.trim(), system };
      if (from === LAYER) {
        body.kind = "layer";
      } else if (from) {
        body.from = from;
      }
      const made = await api("/designs", null, { method: "POST", body });
      // The guide is a scenario's
      open(made.id, { guide: guided && from !== LAYER });
    } catch (e) {
      said.textContent = e.message;
    } finally {
      this.setState({ making: false });
    }
  }

  async upload(event) {
    event.preventDefault();
    const { api, said, open } = this.props;
    const { zipName, zipSystem } = this.state;
    said.textContent = "";
    try {
      const bytes = await this.zip.files[0].arrayBuffer();
      const query = `name=${encodeURIComponent(zipName.trim())}&system=${encodeURIComponent(zipSystem)}`;
      const made = await api(`/designs/upload?${query}`, null, { method: "POST", bytes });
      open(made.id);
    } catch (e) {
      said.textContent = e.message;
    }
  }

  /** The New design form. What the game system chosen is, and the scenario
   * copied, are said in their own descriptions (a review found the system
   * chosen blind, by name). */
  newDesign(hidden) {
    const { content, name, system, from, guided, making } = this.state;
    const copied = content.scenarios.find((s) => s.id === from);
    const aboutFrom =
      from === LAYER
        ? "Changes to the game, each a patch of one of its things, for a world to play under any scenario."
        : copied ? copied.description ?? "" : "An empty scenario on the game system, to make from the start.";
    return h(
      "form",
      { className: "new-design", hidden, onsubmit: (event) => this.make(event) },
      h("label", {}, "Name", h("input", { required: true, maxLength: 100, autocomplete: "off", value: name, oninput: (e) => this.setState({ name: e.target.value }) })),
      // Each said under its select, outside its label, so the select's
      // name is its label alone
      h(
        "label",
        {},
        "Game system",
        h("select", { required: true, "aria-describedby": "new-design-system-about", value: system, onchange: (e) => this.setState({ system: e.target.value, from: "" }) }, ...systemOptions(content)),
      ),
      h(Prose, { className: "hint new-design-about", id: "new-design-system-about", text: content.systems.find((g) => g.id === system)?.description ?? "" }),
      h(
        "label",
        {},
        "Start from",
        h(
          "select",
          { "aria-describedby": "new-design-from-about", value: from, onchange: (e) => this.setState({ from: e.target.value }) },
          h("option", { value: "" }, "A blank scenario"),
          ...content.scenarios.filter((s) => s.system === system).map((s) => h("option", { value: s.id }, `A copy of ${s.name ?? s.id}`)),
          h("option", { value: LAYER }, "House rules for the game"),
        ),
      ),
      h(Prose, { className: "hint new-design-about", id: "new-design-from-about", text: aboutFrom }),
      // What a copy carries, as the server's copy is: every file of the scenario
      copied ? h("p", { className: "hint new-design-copy" }, `A copy brings all of ${possessive(copied.name ?? copied.id)} files as your own to change: its places and maps, party, encounters, endings and the rest of what it writes. It takes your design's name, and the original stays as it is.`) : null,
      h(
        "fieldset",
        { className: "new-design-then" },
        h("legend", {}, "Then"),
        h("label", {}, h("input", { type: "radio", name: "new-design-then", value: "guide", checked: guided, onchange: () => this.setState({ guided: true }) }), " Guide me, a step at a time"),
        h("label", {}, h("input", { type: "radio", name: "new-design-then", value: "everything", checked: !guided, onchange: () => this.setState({ guided: false }) }), " Show me everything"),
      ),
      h(
        "button",
        { type: "submit", className: "main", disabled: making || !content.systems.some((g) => !g.errors), "aria-busy": making ? "true" : null },
        making ? "Making…" : "Make it",
      ),
    );
  }

  /** The Upload a design form. */
  uploadForm(hidden) {
    const { content, zipName, zipSystem } = this.state;
    return h(
      "form",
      { className: "upload-design", hidden, onsubmit: (event) => this.upload(event) },
      h("p", { className: "hint" }, "A design's folder, zipped, with no manifest. An archive from Charming, a .charm, is taken in by Import… under Your worlds."),
      h("label", {}, "Zip", h("input", { type: "file", accept: ".zip,application/zip", required: true, ref: (input) => (this.zip = input) })),
      h("label", {}, "Name", h("input", { required: true, maxLength: 100, autocomplete: "off", value: zipName, oninput: (e) => this.setState({ zipName: e.target.value }) })),
      h("label", {}, "Game system", h("select", { required: true, value: zipSystem, onchange: (e) => this.setState({ zipSystem: e.target.value }) }, ...systemOptions(content))),
      h("button", { type: "submit" }, "Import"),
    );
  }

  designs() {
    const { open } = this.props;
    const { designs, failed, content } = this.state;
    if (failed) {
      return h("li", { className: "said error" }, failed);
    }
    if (!designs) {
      // Loading, which a screen reader is told, and which looks like
      // waiting, not like the answer
      return h("li", { className: "hint loading", role: "status", "aria-busy": "true" }, "Loading designs…");
    }
    const names = new Map(content.systems.map((g) => [g.id, g.name ?? g.id]));
    // The latest changed first
    const find = this.state.find.trim().toLowerCase();
    const latest = [...designs]
      .filter((d) => !find || `${d.name} ${names.get(d.system) ?? d.system}`.toLowerCase().includes(find))
      .sort((a, b) => b.updated - a.updated || a.name.localeCompare(b.name));
    if (designs.length && !latest.length) {
      return h("li", { className: "hint" }, `No design matches "${this.state.find.trim()}".`);
    }
    return designs.length
      ? latest.map((d) =>
          keyed(
            h(
              "li",
              {},
              h("span", { className: "design-name" }, d.name),
              h("span", { className: "hint" }, `${names.get(d.system) ?? d.system} · changed ${when(d.updated)}`),
              h(
                "span",
                { className: "design-do" },
                hnamed(hbutton("Open", () => open(d.id)), `Open ${d.name}`),
                hnamed(hbutton("Remove", () => this.remove(d), "small remove"), `Remove ${d.name}`),
              ),
              // What its scenario says it holds, before it is published
              // (see Content notes in docs/dsl/scenarios.md)
              d.content_notes?.length ? h("span", { className: "design-notes" }, h("strong", {}, "Content notes: "), d.content_notes.join(", ")) : null,
              d.min_age ? h("span", { className: "design-notes" }, h("strong", {}, "For: "), `${d.min_age} and older`) : null,
            ),
            d.id,
          ),
        )
      : h("li", { className: "hint" }, "No designs yet.");
  }

  /** Removes a design, once asked, from the first screen: its test
   * worlds are read first, as the dialog lists them. */
  async remove(d) {
    const { api, said } = this.props;
    const tell = (text, error) => {
      said.className = error ? "said error" : "said";
      said.setAttribute("role", error ? "alert" : "status");
      said.textContent = text;
    };
    try {
      const design = await api(`/designs/${d.id}`);
      removeDesignDialog(api, design, {
        removed: () => {
          tell(`${d.name} is removed.`, false);
          this.setState(({ designs }) => ({ designs: designs.filter((x) => x.id !== d.id) }));
          // Its test worlds may have gone with it, in the list of worlds
          this.load();
        },
        failed: (e) => tell(e.message ?? String(e), true),
      });
    } catch (e) {
      tell(e.message ?? String(e), true);
    }
  }

  render({ tools }) {
    return [
      h("h2", {}, "Workshop"),
      // Each word a newcomer does not know said where it is met (see Words
      // said where they are met in PAGE.md)
      h("p", { className: "hint workshop-words" }, "Where you make scenarios and house rules of your own. Each is a design for one of the game systems here, the rules a game is played by."),
      h(Drawers, {
        items: [
          { label: "New design", form: (hidden) => this.newDesign(hidden) },
          { label: "Import a folder", form: (hidden) => this.uploadForm(hidden) },
          ...tools.map((t) => ({ label: t.label, form: (hidden) => h(Dom, { node: t.form, hidden }) })),
        ],
      }),
      // A long list is found in, by name or game system
      (this.state.designs?.length ?? 0) >= FIND_FROM
        ? h(
            "label",
            { className: "designs-find" },
            "Find a design",
            h("input", { type: "search", autocomplete: "off", placeholder: "Name or game", value: this.state.find, oninput: (e) => this.setState({ find: e.target.value }) }),
          )
        : null,
      h("ul", { className: "designs", ref: (ul) => (this.list = ul) }, this.designs()),
    ];
  }
}

/** The Workshop on the first screen: an element, `WorkshopBox` drawn in it. */
function panel({ api, said, open, tools = [] }) {
  const box = document.createElement("section");
  box.className = "panel workshop-panel";
  render(
    h(WorkshopBox, {
      api,
      said,
      open,
      tools,
      // `reloadList`, for a design imported
      reading: (load) => (reloadList = load),
    }),
    box,
  );
  return box;
}

/** `node` named for a screen reader, e.g. "Open The Old Mill". */
function named(node, label) {
  node.setAttribute("aria-label", label);
  return node;
}

/** Binds each of `fns` to the workshop `w` as `w.name(...)`, so its parts
 * call one another through the state they share. */
function bindParts(w, fns) {
  for (const [name, fn] of Object.entries(fns)) {
    w[name] = (...args) => fn(w, ...args);
  }
}

/** Says `text` for a while, then it is gone, as it is soon stale; a
 * failure stays until the next thing is said. */
function tell(w, text) {
  clearTimeout(w.quiet);
  w.saying = { error: false, content: text || null };
  w.paint();
  if (text) {
    w.quiet = setTimeout(() => {
      if (w.saying.content === text && !w.saying.error) {
        w.saying = { error: false, content: null };
        w.paint();
      }
    }, 10000);
  }
}

/** Says a failure, which stays. */
function fail(w, e) {
  w.saying = { error: true, content: e.message ?? String(e) };
  w.paint();
}

/** The workshop's module asked, or nothing without it. */
function call(w, name, asked) {
  return w.mod ? Engine.ask(w.mod, name, asked) : null;
}

/** The tab open, kept in the address with the file, so a reload comes
 * back to them (a review found it went to the first screen). */
function address(w) {
  const file = w.tabNow === "files" && w.path ? `/${encodeURIComponent(w.path)}` : "";
  const at = `#design/${encodeURIComponent(w.id)}/${w.tabNow}${file}`;
  // The window's: `history` here is a file's, for undo. Opened from the
  // first screen the workshop is an entry of its own, so Back comes to the
  // screen before, not past it (to the sign-in); a reload or a link to
  // it is already one, and is only moved
  if (location.hash.startsWith("#design/")) {
    window.history.replaceState(null, "", at);
  } else {
    window.history.pushState(null, "", at);
  }
}

/** Keeping: each file changed is sent, one at a time, at the revision
 * last kept; the answer's check is shown. */
async function keep(w) {
  clearTimeout(w.keepTimer);
  if (w.keeping) {
    await w.keeping;
  }
  if (w.unkept.size === 0) {
    return true;
  }
  w.keeping = (async () => {
    while (w.unkept.size) {
      const [p] = w.unkept;
      w.unkept.delete(p);
      w.keptText = "Saving…";
      w.paint();
      const done = begin("workshop.save");
      try {
        const saved = await w.api(`/designs/${w.design.id}/files/${p}`, null, {
          method: "PUT",
          body: { text: w.design.files[p], revision: w.design.revision },
        });
        w.design.revision = saved.revision;
        // Its revision for whoever wants it, not a word a GM must learn
        // Kept as it was written, but not a design which reads: said, not
        // "Saved" alone (see Check)
        w.keptText = saved.check && !saved.check.ok ? "Saved, with errors" : "Saved";
        w.keptTitle = `Revision ${saved.revision}`;
        w.showCheck(saved.check);
        w.keptListeners.forEach((hear) => hear());
      } catch (e) {
        w.unkept.add(p);
        w.keptText = "Not saved";
        w.paint();
        if (e.status === 409) {
          staleSave(w, e);
        } else {
          w.fail(e);
        }
        break;
      } finally {
        done();
      }
    }
  })();
  await w.keeping;
  w.keeping = null;
  return w.unkept.size === 0;
}

/** A save refused as stale, said with the two ways forward: the newer
 * version, or this tab's change kept as a copy. The message stands, and
 * whatever acts on the design stops, until one is taken. */
function staleSave(w, e) {
  w.saying = {
    error: true,
    content: [
      `${e.message}. Your change is still here, and not saved. `,
      hbutton("Take the newer version", async () => {
        if (!(await ask("What you changed here, and did not keep, is dropped.", "Take the newer version", "Cancel", { title: "Take the newer version?", danger: true }))) {
          return;
        }
        try {
          await w.reload();
          w.tell("The newer version is read. What you changed here was dropped.");
        } catch (err) {
          w.fail(err);
        }
      }),
      " ",
      hbutton("Keep mine as a copy", () => {
        const text = [...w.unkept].map((p) => `=== ${p} ===\n${w.design.files[p]}`).join("\n\n");
        download(text, `${folderOf(w.design.name)} - not kept.txt`, "text/plain");
      }),
    ],
  };
  w.paint();
}

/** Keeping after typing rests. */
function keepSoon(w) {
  clearTimeout(w.keepTimer);
  // Drawn once as it changes, not at each key
  if (w.keptText !== "Changed") {
    w.keptText = "Changed";
    w.paint();
  }
  w.keepTimer = setTimeout(w.keep, KEEP_AFTER_MS);
}

/** The problems of a check as list items, each said in words, with where
 * it is, and the loader's own words behind Details (see Problems). */
function problemItems(w, list, kind) {
  const names = Problems.namesIn(w.design.files);
  return list.map((p, i) => h("li", { key: `${i}:${p.file}:${p.line}:${p.message}`, className: kind }, ...Problems.say(p, { files: w.design.files, goTo: (file, line) => w.choose(file, line), show: w.showFault, guided: !isLayer(w.design), names })));
}

/** A check kept to be shown in the Check panel, and told to those who
 * listen. */
function showCheck(w, check) {
  w.checkListeners.forEach((hear) => hear(check));
  w.shownCheck = check;
  w.paint();
}

/** How many errors the design kept has, beside "Saved, with errors", and
 * the way to them: the guide's step which puts one right where Problems
 * knows it (a design with no characters yet: the table), else the Check
 * panel, in Files. Nothing where the design has none. */
function errorsLink(w) {
  const check = w.shownCheck;
  if (!check || check.ok) {
    return null;
  }
  const count = check.errors.length || 1;
  const party = w.noParty();
  const names = Problems.namesIn(w.design?.files);
  const first = check.errors[0] ? Problems.explain(check.errors[0], names) : null;
  const step = party ? "table" : first?.step ?? null;
  return h(
    "button",
    {
      type: "button",
      className: "small kept-errors",
      title: step ? "Go to the step which puts it right" : "Go to the Check, which lists them",
      onclick: () => {
        if (step) {
          const { file, line, message } = check.errors[0] ?? {};
          w.showTab("guide", { step, field: first?.field ?? null, key: first?.key ?? null, file, line, message });
          return;
        }
        w.showTab("files");
        document.querySelector(".ws-check")?.scrollIntoView({ block: "nearest" });
      },
    },
    `${count} error${count === 1 ? "" : "s"}${party && count === 1 ? ": no characters yet" : ""}`,
  );
}

/** The Check panel: what the last check found. */
function checkPanel(w) {
  const check = w.shownCheck;
  if (!check) {
    return [];
  }
  if (check.ok && check.errors.length === 0 && !(check.warnings ?? []).length) {
    return [h("h2", null, "Check"), h("p", { className: "ok" }, "No errors.")];
  }
  return [
    h("h2", null, "Check"),
    check.ok ? h("p", null, "No errors.") : h("p", { className: "error" }, `${check.errors.length || 1} error${check.errors.length === 1 ? "" : "s"}: it is kept, and cannot be played until it has none.`),
    // A design just made: what to do, at once
    w.noParty() ? w.partyFirst("it can be played") : null,
    check.errors.length || !check.ok
      ? h("ul", { className: "ws-problems" }, ...problemItems(w, check.errors, "error"), ...(check.errors.length ? [] : [h("li", { className: "error" }, check.report)]))
      : null,
    // Said apart, so a warning is not read as part of "No errors."
    (check.warnings ?? []).length
      ? h("p", { className: "ws-warnings" }, `${check.warnings.length} warning${check.warnings.length === 1 ? "" : "s"}: ${check.errors.length || !check.ok ? "" : "it can still be played, but "}it may be worth a look.`)
      : null,
    (check.warnings ?? []).length ? h("ul", { className: "ws-problems" }, ...problemItems(w, check.warnings, "warning")) : null,
  ];
}

/** The history of a file: its texts, and which is now. */
function historyOf(w, p) {
  if (!w.histories.has(p)) {
    w.histories.set(p, { texts: [w.design.files[p]], at: 0 });
  }
  return w.histories.get(p);
}

function record(w, p, text) {
  const h = w.history(p);
  if (h.texts[h.at] === text) {
    return;
  }
  h.texts.splice(h.at + 1);
  h.texts.push(text);
  h.at = h.texts.length - 1;
}

/** The text set from the structure, keeping where the designer was. The
 * text pane follows the file, so it is drawn, and the selection and
 * scroll put back, as a field's value set anew loses them. */
function setText(w, text) {
  const t = w.textArea;
  const [start, end, top] = [t.selectionStart, t.selectionEnd, t.scrollTop];
  w.paint();
  t.setSelectionRange(Math.min(start, text.length), Math.min(end, text.length));
  t.scrollTop = top;
}

/** The file's text changed, from either view, or by undo. */
function changed(w, text, { fromText = false, remember = true } = {}) {
  w.design.files[w.path] = text;
  if (!fromText) {
    w.setText(text);
  }
  if (remember) {
    w.record(w.path, text);
  }
  w.unkept.add(w.path);
  w.keepSoon();
}

/** A file set anew, by the editor: kept, with its history, and shown
 * if it is the file open. A new one is added to the list. */
function setFile(w, p, text) {
  const isNew = w.design.files[p] === undefined;
  w.design.files[p] = text;
  w.record(p, text);
  w.unkept.add(p);
  w.keepSoon();
  if (isNew) {
    w.paint();
  }
  if (p === w.path) {
    w.setText(text);
    w.read();
  } else if (!w.path) {
    w.choose(p);
  }
}

/** The form which adds a file, keeping the path typed in it as the
 * workshop is drawn again. */
class AddFile extends Component {
  text = "";

  async add(w) {
    const p = this.text.trim();
    if (w.design.files[p] !== undefined) {
      return w.choose(p);
    }
    if (!(await w.keep())) {
      return null;
    }
    try {
      const text = p.endsWith(".csv") ? "id,name,description\n" : "";
      const saved = await w.api(`/designs/${w.design.id}/files/${p}`, null, {
        method: "PUT",
        body: { text, revision: w.design.revision },
      });
      w.design.revision = saved.revision;
      w.design.files[p] = text;
      this.text = "";
      w.showCheck(saved.check);
      w.choose(p);
    } catch (e) {
      w.fail(e);
    }
  }

  render({ w }) {
    return h(
      "form",
      {
        className: "ws-add",
        onsubmit: (event) => {
          event.preventDefault();
          this.add(w);
        },
      },
      // Its hint says what it is, not a name which reads as a file already there
      h("input", {
        autocomplete: "off",
        spellcheck: false,
        required: true,
        placeholder: "New file, e.g. notes.charmrpg",
        "aria-label": "Path of a new file",
        value: this.text,
        oninput: (event) => {
          this.text = event.target.value;
        },
      }),
      h("button", { type: "submit" }, "Add file"),
    );
  }
}

async function removeFile(w) {
  if (!w.path || !(await ask("It goes from the design. Going back to an earlier version brings it back.", "Remove file", "Cancel", { title: `Remove ${w.path}?`, danger: true }))) {
    return;
  }
  if (!(await w.keep())) {
    return;
  }
  try {
    const saved = await w.api(`/designs/${w.design.id}/files/${w.path}?revision=${w.design.revision}`, null, { method: "DELETE" });
    w.design.revision = saved.revision;
    delete w.design.files[w.path];
    w.histories.delete(w.path);
    w.showCheck(saved.check);
    const first = Object.keys(w.design.files)[0];
    if (first) {
      w.choose(first);
    } else {
      w.path = null;
      w.paint();
    }
  } catch (e) {
    w.fail(e);
  }
}

/** What a version changed, in a few words: each file with its lines
 * added and taken out, e.g. "people.charmrpg +3 −1". */
export function summaryOf(v) {
  if (!v.changed.length) {
    return "nothing changed";
  }
  return v.changed
    .map((f) => {
      const l = v.lines?.[f];
      if (!l) {
        return f;
      }
      return `${f} ${[l.added ? `+${l.added}` : null, l.removed ? `−${l.removed}` : null].filter(Boolean).join(" ") || "±0"}`;
    })
    .join(", ");
}

/** Back to a version: the design restored and read again. */
export async function restoreVersion(w, v) {
  try {
    const saved = await w.api(`/designs/${w.design.id}/versions/${v.revision}/restore`, null, {
      method: "POST",
      body: { revision: w.design.revision },
    });
    document.getElementById("dialog").close();
    await w.reload();
    w.showCheck(saved.check);
    w.tell(`Back to revision ${v.revision}, kept as revision ${saved.revision}.`);
  } catch (e) {
    w.fail(e);
  }
}

async function reload(w) {
  w.design = await w.api(`/designs/${w.id}`);
  w.histories.clear();
  w.unkept.clear();
  w.keptText = "Saved";
  w.keptTitle = `Revision ${w.design.revision}`;
  w.paint();
  // The file the address names, else the one with the scenario, not the
  // first by name (a review found a copy opening on a comment)
  const scenarioFile = Object.keys(w.design.files).find((p) => /^scenario\s+"/m.test(w.design.files[p]));
  const first = w.design.files[w.path] !== undefined ? w.path : scenarioFile ?? Object.keys(w.design.files)[0];
  if (first) {
    w.choose(first);
  }
}

function goToFile(w, p, line) {
  w.showTab("files");
  w.choose(p, line);
}

/** A block of a file, in the Files tab's blocks, as the GM has them, or
 * Blocks and maps where they had only the text: what each tab's Open in
 * the blocks does. */
function openBlocksAt(w, p, line) {
  w.showTab("files");
  w.choose(p);
  if (!w.blocksShown()) {
    w.view = "blocks-maps";
  }
  w.paint();
  w.showBlocks();
  w.goTo(line);
  // Beside the text, the block is shown too, as it was asked for
  if (w.view === "text-blocks") {
    w.blocks.reveal(line);
  }
}

/** Show me: to where a problem is put right (see The check's words in
 * docs/page/gm-screen.md). The guide's step, where its rule names one and
 * the design has a guide; else its block, in the blocks, the field marked;
 * a row of a table has no block, so its line in the file. */
function showFault(w, spec) {
  if (spec.step && !isLayer(w.design)) {
    w.showTab("guide", spec);
    return;
  }
  if (spec.file.endsWith(".csv")) {
    goToFile(w, spec.file, spec.line);
    return;
  }
  openBlocksAt(w, spec.file, spec.line);
  w.blocks.mark(spec);
}

/** A design just made has no one to play it yet, which the check counts
 * as its one error: each view says so in the same words, with the way
 * to put it right, not that the design "has errors". */
function noParty(w) {
  const errors = w.lastCheck?.errors ?? [];
  return errors.length > 0 && errors.every((p) => p.message?.includes("needs `player` or `players`"));
}

/** "No characters yet: <what> once …", with Make a character, or null
 * where the design has other errors. */
function partyFirst(w, what) {
  return w.noParty()
    ? h(
        "p",
        { className: "said error party-first" },
        `No characters yet: ${what} once the design has someone to play. `,
        hbutton("Make a character in the Party tab", () => {
          // From a recipe's dialog too
          document.getElementById("dialog").close();
          w.showTab("party");
        }, "main"),
      )
    : null;
}

/** The graph tab: the design's graph, read again when shown if the
 * design has changed since. */
function graphTab(w) {
  const root = w.el("section", { className: "ws-graph" });
  let drawn = null;
  return {
    root,
    /** Shown: read again if the design has changed; with `step`, `{ focus }`,
     * opened around that block, chosen, as the Editor's Why? asks. */
    async shown(step = null) {
      root.hidden = false;
      await w.keep();
      const focus = step?.focus ?? null;
      if (drawn === `${w.design.revision}` && !focus) {
        return;
      }
      drawn = `${w.design.revision}`;
      GraphView.open({
        focus,
        openEditor: (node) => w.showTab("editor", { node }),
        app: root,
        api: w.api,
        el: w.el,
        show: showDialog,
        design: w.design.id,
        inDesign: (p) => Object.hasOwn(w.design.files, p),
        openBlocks: (p, line) => openBlocksAt(w, p, line),
      });
    },
  };
}

/** The views beside the files, each made when first wanted: the editor,
 * the same files through forms; the encounter builder, by encounter; the
 * party, made with the game's character maker (see For a design in docs/page/making-a-character.md);
 * the endings, made with forms (see Endings in the workshop in docs/page/gm-screen.md); and the scenario guide (see
 * The scenario guide in docs/page/gm-screen.md), whose steps borrow the party, the encounters and the endings;
 * and the graph of the design with its game system (see The graph in
 * MVP44.md). */
function tabMakers(w) {
  const { el, api, button } = w;
  const base = {
    el,
    api,
    button,
    named,
    id: () => w.design.id,
    files: () => w.design.files,
    // Each tab's Open in the blocks
    openBlocks: (p, line) => openBlocksAt(w, p, line),
  };
  const onKept = (hear) => w.keptListeners.push(hear);
  const onCheck = (hear) => w.checkListeners.push(hear);
  return {
    editor: () =>
      Editor.view({
        ...base,
        // A recipe writes into a scenario, which house rules do not have
        recipes: () => (isLayer(w.design) ? [] : w.recipes.known()),
        recipe: (name, onMade) => w.recipes.open(name, { show: false, onMade }),
        setFile: w.setFile,
        call: w.call,
        keep: w.keep,
        goTo: w.goToFile,
        why: w.why,
        noParty: w.noParty,
        system: () => w.design.system,
        showTab: (which) => w.showTab(which),
        // A field's Why? opens the graph around its node
        showGraph: (focus) => w.showTab("graph", { focus }),
        dialog: showDialog,
        inDesign: (p) => Object.hasOwn(w.design.files, p),
        show: w.showFault,
        guided: !isLayer(w.design),
        onKept,
        onCheck,
      }),
    places: () =>
      PlacesTab.view({
        ...base,
        setFile: w.setFile,
        call: w.call,
        keep: w.keep,
        goTo: w.goToFile,
        drawMaps: () => w.drawMaps(),
        told: (text) => w.tell(text),
        // The pictures of the design's maps, as the Files tab draws them
        readMaps: () => MapPictures.read(w),
        picture: (key, open) => MapPictures.one({ w, key, open, where: "places" }),
        picturesStale: () => MapPictures.stale(w),
        // The map tools drawn in the tab, with no world (see Drawing a
        // design's maps in docs/page/gm-screen.md)
        revision: () => w.design.revision,
        mapEntry: (key) => w.maps?.list?.find((m) => m.key === key) ?? null,
        history: (p) => w.history(p),
        undoFile: (p, by) => w.undoFile(p, by),
      }),
    encounters: () =>
      Encounters.view({
        ...base,
        setFile: w.setFile,
        call: w.call,
        // For Give the treasure's New... and New item..., which write at once
        keep: w.keep,
        told: (text) => w.tell(text),
        why: w.why,
        play: w.play,
        showFiles: () => w.showTab("files"),
        goTo: w.goToFile,
        wizarding: (open) => w.views.guide?.wizarding(open),
        onKept,
        onCheck,
      }),
    party: () =>
      Party.view({
        ...base,
        noParty: w.noParty,
        // The tab, and the guide's step, the character maker is opened from
        origin: () => ({ tab: w.tabNow, step: w.tabNow === "guide" ? "table" : null }),
        system: () => w.design.system,
        keep: w.keep,
        reload: w.reload,
        goTo: w.goToFile,
      }),
    endings: () =>
      Endings.view({
        ...base,
        setFile: w.setFile,
        call: w.call,
        keep: w.keep,
        play: w.play,
        drawMaps: (then) => w.drawMaps(null, then),
        told: (text) => w.tell(text),
        goTo: w.goToFile,
        onKept,
        onCheck,
      }),
    // Read again when shown, if the design has changed since
    graph: () => graphTab(w),
    // What the GM owns, across their designs, as the GM page has it,
    // this design's game chosen (see The GM page in docs/page/playing.md)
    things: () =>
      GmPage.view({
        system: w.design.system,
        openDesign: async (id, at) => {
          if (id === w.design.id) {
            w.showTab(at?.tab ?? "files", at?.step ?? null);
            return;
          }
          if (!(await w.keep())) {
            return;
          }
          w.openDesign?.(id, at);
        },
        openWorld: async (world) => {
          if (!(await w.keep())) {
            return;
          }
          w.openWorld?.(world);
        },
      }),
    guide: () =>
      Guide.view({
        ...base,
        name: () => w.design.name,
        setFile: w.setFile,
        call: w.call,
        keep: w.keep,
        goTo: w.goToFile,
        part: (which) => {
          const v = w.viewOf(which);
          v.root.hidden = false;
          v.shown();
          return v.root;
        },
        recipes: (name) => w.recipes.open(name, { show: false }),
        check: () => w.lastCheck,
        noParty: w.noParty,
        play: () => w.play(),
        drawMaps: () => w.drawMaps(),
        showFault: w.showFault,
        // The ending the guide's step is to open, for Show me
        showEnding: (name) => w.viewOf("endings").want(name),
        // The pictures of the design's maps, as the Places and maps tab draws them
        readMaps: () => MapPictures.read(w),
        picture: (key) => MapPictures.one({ w, key, open: (k) => w.drawMaps(k), where: "guide" }),
        everything: (which, step) => w.showTab(which, step),
        told: (text) => w.tell(text),
        onKept,
      }),
  };
}

/** A view, made the first time it is wanted, after the files. */
function viewOf(w, which) {
  if (!w.views[which]) {
    const v = w.makers[which]();
    w.views[which] = v;
    w.slot.append(v.root);
    // The last check, for a view which shows it
    if (w.lastCheck && !["party", "guide", "graph", "places", "things"].includes(which)) {
      w.checkListeners.at(-1)(w.lastCheck);
    }
    if (which === "guide") {
      w.checkListeners.push(() => v.checked());
    }
  }
  return w.views[which];
}

/** Shows one of the workshop's tabs, or the guide, at `step` for the
 * guide, e.g. "places" for Add a place. */
function showTab(w, which, step = null) {
  // From the tab chosen to it shown, with what it reads to show
  const done = begin("workshop.tab");
  let shown;
  try {
    // A tab reads and writes the design's text by the module: chosen before
    // it has come, it was drawn without, and built a form which could not
    // write ("The design has no scenario block yet")
    shown = w.mod
      ? showing(w, which, step)
      : Promise.resolve(w.loadingMod)
          .catch(() => null)
          .then(() => showing(w, which, step))
          .catch((e) => w.fail(e));
  } finally {
    Promise.resolve(shown).finally(done);
  }
}

function showing(w, which, step) {
  if (which !== "files") {
    w.viewOf(which);
  }
  w.tabNow = which;
  w.address();
  // The tabs and the files follow the tab
  w.paint();
  // The views are elements of their own parts, shown and hidden here
  for (const [name, v] of Object.entries(w.views)) {
    // One the guide borrowed comes back beside the files
    if (v.root.parentNode !== w.slot) {
      w.slot.append(v.root);
    }
    v.root.hidden = name !== which;
  }
  const v = w.views[which];
  if (v) {
    const shown = v.shown(step);
    if (which === "editor" && w.lastCheck) {
      w.checkListeners.forEach((hear) => hear(w.lastCheck));
    }
    return shown;
  }
  return undefined;
}

/** The recipes (see Recipes in the workshop in docs/page/gm-screen.md) and the Blocks view, made
 * for the workshop. */
function startBlocks(w) {
  const { api } = w;
  // The game's recipes, each a feature made by a few questions (see
  // Recipes in the workshop in docs/page/gm-screen.md)
  w.recipes = Recipes.maker({
    api,
    id: () => w.design.id,
    setFile: (p, text) => w.setFile(p, text),
    text: (p) => w.design.files[p],
    keep: () => w.keep(),
    closeDialog: () => document.getElementById("dialog").close(),
    addPlace: () => {
      document.getElementById("dialog").close();
      w.showTab("places", "add");
    },
    told: (text) => w.tell(text),
    show: (p, line) => w.goToFile(p, line),
  });

  // The file's rules as blocks (see docs/STUDY_BLOCK_EDITOR.md)
  w.blocks = Blocks.view({
    api,
    id: () => w.design.id,
    edit: w.edit,
    goTo: w.goTo,
    show: (spec) => w.showFault(spec),
    // A new encounter in the blocks opens the encounter wizard
    encounterWizard: async (typedName) => {
      w.showTab("encounters");
      await w.views.encounters.wizard(typedName);
    },
    // A layer has no maps or encounters for a recipe to make
    recipes: () => (isLayer(w.design) ? [] : w.recipes.offered()),
    recipe: (name, typedName, file) => w.recipes.open(name, { typed: typedName, file }),
    // A character's folded `choices` opens the character maker on them,
    // as the Party's Edit does
    editCharacter: async (entity) => {
      try {
        if (!(await w.keep())) {
          return;
        }
        const draft = await api(`/designs/${w.design.id}/drafts`, null, { method: "POST", body: { entity } });
        Creation.open(draft.id);
      } catch (e) {
        w.fail(e);
      }
    },
    // The entities of every file of the design, for a list of them to pick from
    entities: () => blocksOf({ files: () => w.design.files, call: w.call }, "entity").map(({ block }) => block.labels[0]),
    // What each is called, by its name, for a list of them to say
    entityNames: () =>
      Object.fromEntries(
        blocksOf({ files: () => w.design.files, call: w.call }, "entity")
          .map(({ block }) => [block.labels[0], block.body.find((x) => x.kind === "attribute" && x.key === "name")?.value])
          .map(([id, value]) => [id, value ? Editor.unquoted(value) : null])
          .filter(([, name]) => name),
      ),
    // The map cells are picked on, as the design's maps last gave it
    mapOf: (key) => w.maps?.list?.find((m) => m.key === key)?.map ?? null,
  });
  w.keptListeners.push(() => w.blocksShown() && w.blocks.kept());
  // The pictures of the file's maps, and the maps cells are picked on,
  // drawn again from what was kept
  w.keptListeners.push(() => w.blocksShown() && MapPictures.read(w));
  w.checkListeners.push((check) => w.blocks.checked(check));
}

/** Downloading the design as an archive, saying first who made it and on
 * what terms, which its manifest carries (see Archives in docs/server/api-server.md). */
function downloadDialog(w) {
  // What is typed, read when Download is pressed
  const typed = { author: "", licence: "", attribution: "" };
  const field = (name, props = {}) => h("input", { autocomplete: "off", ...props, oninput: (event) => (typed[name] = event.target.value) });
  showDialog(
    `Download ${w.design.name}`,
    h("p", null, "An archive of the design, which another server, or this one, takes in with Import. It says who made it, and on what terms, as you say here."),
    h("datalist", { id: "ws-licences" }, ...["CC-BY-4.0", "CC-BY-SA-4.0", "CC0-1.0"].map((l) => h("option", { key: l, value: l }))),
    h("label", null, "Made by (optional)", field("author", { placeholder: "Your name, as you are signed in" })),
    h("label", null, "Licence (optional)", field("licence", { placeholder: "e.g. CC-BY-4.0", list: "ws-licences" })),
    h("label", null, "Attribution (optional)", field("attribution")),
    h(
      "div",
      { className: "buttons" },
      hbutton("Download", async () => {
        document.getElementById("dialog").close();
        if (!(await w.keep())) {
          return;
        }
        const query = new URLSearchParams();
        for (const [key, value] of Object.entries(typed)) {
          if (value.trim()) {
            query.set(key, value.trim());
          }
        }
        const asked = query.toString() ? `?${query}` : "";
        try {
          download(await w.api(`/designs/${w.design.id}/download${asked}`, null, { binary: true }), `${folderOf(w.design.name)}.charm`);
        } catch (e) {
          w.fail(e);
        }
      }, "main"),
      hbutton("Cancel", () => document.getElementById("dialog").close()),
    ),
  );
}

/** Asking, in the page's own question, whether to remove `design`, and its
 * test worlds with it, by a tick box among its lines (see Test worlds and
 * publishing in docs/page/gm-screen.md). Then `removed` is told, or `failed` with what
 * went wrong. */
async function removeDesignDialog(api, design, { removed, failed }) {
  const tests = design.worlds ?? [];
  const joined = tests.filter((t) => t.joined).map((t) => t.world);
  const withTests = el("input", { type: "checkbox", checked: true });
  const lines = [`${design.name} goes for good, with all its versions.`];
  if (tests.length) {
    lines.push(
      el(
        "label",
        { className: "ws-with-tests" },
        withTests,
        ` Remove its test worlds too: ${tests.map((t) => t.world).join(", ")}`,
        joined.length ? el("span", { className: "hint" }, `. ${joined.join(", ")} ${joined.length > 1 ? "have" : "has"} someone else in, so ${joined.length > 1 ? "they are" : "it is"} kept`) : "",
      ),
    );
  }
  if (!(await ask(lines, "Remove for good", "Cancel", { danger: true, title: `Remove ${design.name}?` }))) {
    return;
  }
  try {
    const query = tests.length && withTests.checked ? "?worlds=remove" : "";
    await api(`/designs/${design.id}${query}`, null, { method: "DELETE" });
    removed();
  } catch (e) {
    failed(e);
  }
}

/** The Check button's work: the design checked and said. */
async function checkDesign(w) {
  if (!(await w.keep())) {
    return;
  }
  try {
    const check = await w.api(`/designs/${w.design.id}/check`, null, { method: "POST" });
    w.showCheck(check);
    // Said, as the Check panel may look as it did
    const warned = (check.warnings ?? []).length;
    const warnings = warned ? `, and ${warned} warning${warned === 1 ? "" : "s"} worth a look, listed under Check` : "";
    w.tell(check.ok ? `Checked: no errors${warnings}.` : `Checked: ${check.errors.length || 1} error${check.errors.length === 1 ? "" : "s"}${warnings}.`);
  } catch (e) {
    w.fail(e);
  }
}

/** The buttons of the header: Check, Versions, Download, the seldom
 * done, and what makes a world. A layer of house rules has no party,
 * encounters, endings, maps or guide, which are a scenario's: their tabs
 * and tools are left out, and the GM is pointed to the Editor, where the
 * game's own are changed (see House rules in the workshop in PAGE.md). */
function headerButtons(w) {
  const layer = isLayer(w.design);
  const published = w.design?.published;
  const worlds = w.design?.worlds ?? [];
  const last = replaced(w);
  const played = worlds.some((t) => t.kind !== "draw");
  // What reads the design waits until it is read: pressed before, it had
  // no files to read, and said so as an error
  const unread = !w.design;
  return h(
    "div",
    { className: "buttons" },
    h("button", { type: "button", hidden: layer, "aria-pressed": String(w.tabNow === "guide"), onclick: () => w.showTab("guide") }, "Guide me"),
    h("a", { href: "help/workshop", target: "_blank", rel: "noopener", className: "help-link", onclick: openGuide }, "Help"),
    h(BusyButton, { text: "Check", busy: "Checking…", act: () => checkDesign(w), disabled: unread }),
    // Published as a scenario New world offers (see Test worlds and
    // publishing in docs/page/gm-screen.md), and said so beside it
    h(BusyButton, {
      text: published ? "Publish again" : "Publish",
      busy: "Publishing…",
      act: () => w.publish(),
      hidden: layer,
      disabled: unread,
      title: "Makes the design as it is now a scenario New world offers you, to play with a group; it goes on changing here until published again",
    }),
    h(
      "span",
      { className: `ws-published${published?.changed ? " ws-changed" : ""}`, role: "status" },
      !published || layer
        ? ""
        : published.changed
          ? `Changed since revision ${published.revision} was published`
          : `Published: New world offers this design (revision ${published.revision})`,
    ),
    hbutton("Versions", () => w.versions()),
    hbutton("Download", () => downloadDialog(w)),
    // What is done seldom, and Remove apart from the rest
    h(
      "details",
      { className: "ws-more" },
      h("summary", null, "More"),
      h(
        "div",
        {
          className: "ws-more-list",
          // Closed as one of its buttons is pressed, not left open behind the dialog it opens
          onclick: (event) => {
            if (event.target.closest("button")) {
              event.currentTarget.closest("details").open = false;
            }
          },
        },
        hbutton("Upload a new version", () => w.versionInput.click()),
        newVersionInput(w),
        h("button", { type: "button", hidden: layer || !published, onclick: () => w.unpublish() }, "Unpublish"),
        // Asked in the page's own dialog, saying what goes
        hbutton("Remove design", () => removeDesignDialog(w.api, w.design, { removed: () => w.back(`${w.design.name} is removed.`), failed: w.fail }), "danger"),
      ),
    ),
    // What makes a world, apart from what only reads or keeps the
    // design, and said to (a review found them looking as harmless)
    h(
      "span",
      { className: "ws-makes-world" },
      h("span", { className: "hint" }, "Test worlds:"),
      h(BusyButton, {
        // Short, so the header stays two rows; the test worlds' list marks
        // the one it replaces, and it is said whole to a screen reader
        text: last || played ? "Play again" : "Play",
        label: last ? `Play again (replaces ${last})` : null,
        busy: "Making a world…",
        act: () => w.play(),
        disabled: unread,
        title: layer
          ? "Makes a test world of one of the game's scenarios with these house rules under it, and opens it"
          : last
            ? `Makes a test world from the design's beginning, to try it, and opens it, replacing ${last}. To try one fight, use Play it on the encounter. To play it with a group, publish it`
            : "Makes a test world from the design's beginning, to try it, and opens it; again, it replaces the last. To try one fight, use Play it on the encounter. To play it with a group, publish it",
      }),
      h(BusyButton, {
        text: "Play in a new world",
        busy: "Making a world…",
        act: () => w.play(undefined, undefined, true),
        className: "small",
        title: "Makes a test world, and keeps the last one too",
        hidden: !last,
        disabled: unread,
      }),
      h(BusyButton, { text: "Draw the maps", busy: "Making a world…", act: () => w.drawMaps(), title: "Makes a test world to draw the design's maps in", hidden: layer, disabled: unread }),
    ),
  );
}

/** The tabs, in the order they are shown, and what each is for. What the
 * quieter tabs are for is said in a line under the tabs (`about`), and on
 * pointing. */
const TABS = [
  { name: "files", label: "Files", quiet: true, title: "The design's files, as text and as blocks", about: "The text of your scenario, as blocks and as text" },
  { name: "editor", label: "Editor", quiet: true, title: "Each kind of thing in the game, as forms", about: "Your monsters, items and more: make and change the design's own, and read the game's own" },
  { name: "places", label: "Places and maps", scenario: true, title: "The design's places and their maps, and Add a place, which is how a map is added" },
  { name: "encounters", label: "Encounters", scenario: true },
  { name: "endings", label: "Endings", scenario: true },
  { name: "party", label: "Party", scenario: true },
  { name: "graph", label: "Graph", quiet: true, title: "The design drawn as a graph of what leads to what", about: "What leads to what in your design, drawn as a graph" },
  { name: "things", label: "Your things", title: "Everything you own, across your designs, and your players, as the GM page has them" },
];

/** How the file shown is shown: a table, which has no blocks or maps, in
 * its text and blocks where the view is Blocks and maps, as before it. */
function shownView(w) {
  return w.view === "blocks-maps" && w.path?.endsWith(".csv") ? "text-blocks" : w.view;
}

/** One file's panes: its text, its structure and its blocks. The text
 * follows the file; the structure and the Blocks are drawn by parts of
 * their own, each an element which stays, so each goes in by `Dom`. */
function filePanes(w) {
  return h(
    "div",
    { className: "ws-panes", "data-view": shownView(w), hidden: w.opening },
    h(
      "div",
      { className: "ws-pane ws-pane-text" },
      h("textarea", {
        className: "ws-text",
        spellcheck: false,
        "aria-label": `Text of ${w.path}`,
        value: w.design?.files[w.path] ?? "",
        ref: w.holdText,
        onkeydown: (event) => undoKeys(w, event),
        oninput: () => typed(w),
      }),
    ),
    h(
      "div",
      { className: "ws-pane ws-pane-structure" },
      h("p", { className: "said error ws-unreadable", role: "status", hidden: w.unreadableText === null }, w.unreadableText),
      h(Dom, { node: w.structureView }),
    ),
    hnamed(
      h(
        "div",
        { className: "ws-pane ws-pane-blocks" },
        h("p", { className: "said error blk-unreadable", hidden: w.unreadableText === null }, w.unreadableText),
        h(Dom, { node: w.blocks.root }),
      ),
      "Blocks",
    ),
    shownView(w) === "blocks-maps"
      ? hnamed(
          h(
            "div",
            { className: "ws-pane ws-pane-maps", role: "region" },
            h(MapPictures.view, { w, keys: MapPictures.keysIn(w.structure), open: (key) => w.drawMaps(key), files: MapPictures.filesWithMaps(w), goTo: (p) => w.choose(p) }),
          ),
          "Maps in this file",
        )
      : null,
  );
}

/** The workshop's page, drawn from `w`: header, tabs, and the files
 * beside the file. It is drawn again whenever `w` changes. */
function shell(w) {
  const layer = isLayer(w.design);
  const content = w.saying.content;
  return h(
    "main",
    { className: "workshop" },
    h(
      "header",
      { className: "ws-header" },
      // Not "Back", as the guide's steps and the encounter wizard have
      // their own (a review found two on one screen)
      hbutton("Leave the workshop", async () => {
        if (!(await w.keep())) {
          return;
        }
        w.back();
      }, "ws-back"),
      h("h1", null, w.design ? `Workshop · ${w.design.name}` : "Workshop"),
      h("span", { className: "kept", role: "status", title: w.keptTitle }, w.keptText),
      errorsLink(w),
      headerButtons(w),
    ),
    h("p", { className: w.saying.error ? "said error" : "said", role: "status" }, content),
    // House rules are changed in the Editor, which a layer's GM is pointed to
    h(
      "p",
      { className: "hint ws-layer-hint", hidden: !layer },
      "These are house rules: changes to the game, not a scenario. Change the game's own things, or add your own, in the Editor: ",
      hbutton("The game's rules, in the Editor", () => w.showTab("editor"), "small"),
    ),
    h(
      "div",
      { className: "ws-tabs" },
      ...TABS.map((t) =>
        h(
          "button",
          {
            key: t.name,
            type: "button",
            // Where house rules are made, so not drawn quieter
            className: t.quiet && (t.name !== "editor" || !layer) ? "ws-quiet-tab" : "",
            title: t.title ?? null,
            hidden: layer && t.scenario,
            "aria-pressed": String(t.name === w.tabNow),
            onclick: () => w.showTab(t.name),
          },
          t.label,
        ),
      ),
    ),
    h("p", { className: "hint ws-tab-about", hidden: !TABS.find((t) => t.name === w.tabNow)?.about }, TABS.find((t) => t.name === w.tabNow)?.about),
    h(
      "div",
      { className: "ws-layout", hidden: w.tabNow !== "files" },
      hnamed(
        h(
          "nav",
          { className: "ws-side" },
          h("h2", null, "Files"),
          fileList(w),
          h(AddFile, { w }),
          hnamed(h("section", { className: "ws-check" }, ...checkPanel(w)), "Check"),
          hnamed(h("section", { className: "ws-tests", ref: w.holdTests }, ...testWorlds(w)), "Test worlds"),
        ),
        "Files",
      ),
      h(
        "div",
        { className: "ws-file", hidden: !w.path },
        h(
          "div",
          { className: "ws-file-bar" },
          h("h2", null, w.path),
          h("label", null, "View", hnamed(
            h(
              "select",
              {
                value: w.view,
                onchange: (event) => {
                  w.view = event.target.value;
                  w.paint();
                  w.showBlocks();
                },
              },
              // The blocks first, the GM's own words, with the file's maps beside
              // them, then with the text; the structure, a programmer's view,
              // last (a review found a GM new to it met two panes of code)
              h("option", { value: "blocks-maps" }, "Blocks and maps"),
              h("option", { value: "text-blocks" }, "Text and blocks"),
              h("option", { value: "blocks" }, "Blocks"),
              h("option", { value: "text" }, "Text"),
              h("option", { value: "both" }, "Text and structure"),
              h("option", { value: "structure" }, "Structure"),
            ),
            "View",
          )),
          hbutton("Undo", () => w.undo(-1)),
          hbutton("Redo", () => w.undo(1)),
          hnamed(hbutton("Remove file", () => w.removeFile()), "Remove this file"),
        ),
        w.opening ? h("p", { className: "hint loading", role: "status" }, "Opening…") : null,
        filePanes(w),
      ),
    ),
    // The tabs' views, each an element of its own part, put in as it is
    // first wanted, and shown or hidden by `showTab`
    h(Dom, { node: w.slot }),
  );
}

/** The tab a design is opened on, as `startWorkshop` shows it. */
function openedOn({ guide, told, at }) {
  if (guide) {
    return "guide";
  }
  if (told != null && !at?.tab) {
    return "party";
  }
  if (at?.tab && at.tab !== "files" && (at.tab === "guide" || TABS.some((t) => t.name === at.tab))) {
    return at.tab;
  }
  return "files";
}

/** The files loaded, and the tab the page was opened on shown. */
async function startWorkshop(w, { drawn, told, guide, at }) {
  try {
    // Kept, for a tab chosen before it has come (see `showTab`)
    w.loadingMod = Engine.load("workshop").then((mod) => (w.mod = mod));
    await Promise.all([w.loadingMod, w.reload()]);
    if (w.path) {
      w.read();
    }
    // The file's text and blocks are not shown until the blocks are drawn
    // (a design opened flashed its text first)
    w.recipes
      .load()
      .then(w.showBlocks)
      .finally(() => {
        w.opening = false;
        w.paint();
      });
    w.showCheck(await w.api(`/designs/${w.design.id}/check`, null, { method: "POST" }));
    if (drawn) {
      // Not offered back while it is being asked about
      w.drawing = drawn;
      await w.cameBackFromDrawing(drawn);
      w.drawing = null;
      w.paint();
    }
    // A design just made, guided from its first step not done; or the
    // tab the address names
    if (guide) {
      w.showTab("guide");
    } else if (at?.tab && at.tab !== "files" && (at.tab === "guide" || TABS.some((t) => t.name === at.tab))) {
      // At what it was opened for, such as one thing in the Editor, from
      // the GM page, unless the character maker says where
      w.showTab(at.tab, told == null ? at.step ?? null : null);
    }
    // Back from the character maker: where it was opened from (the
    // guide's step, or else the party), and what was done
    if (told != null) {
      if (!at?.tab) {
        w.showTab("party");
      } else if (at.step && w.views[at.tab]?.shown) {
        await w.views[at.tab].shown(at.step);
      }
      if (told) {
        w.tell(told);
      }
    }
  } catch (e) {
    w.fail(e);
  }
}

/**
 * A design: its files, each as Text and as Structure, kept as they are
 * changed, and checked. Its parts share `w`, the state of the workshop,
 * which the page is drawn from (`shell`) by `w.paint()`, whenever it
 * changes.
 */
async function open({ app, el, api, button, back, enter, id, why, drawn = null, told = null, guide = false, at = null, openDesign = null, openWorld = null }) {
  const w = {
    app,
    el,
    api,
    button,
    back,
    enter,
    id,
    why,
    openDesign,
    openWorld,
    // Where the page is drawn, in `app`
    root: el("div", { className: "dom" }),
    // Where the views of the tabs are put
    slot: el("div", { className: "dom ws-views" }),
    // Who hears of each file kept, and each check, e.g. the editor
    keptListeners: [],
    checkListeners: [],
    // What is said, which is cleared by the timer `quiet`, unless a failure
    saying: { error: false, content: null },
    quiet: null,
    // How the file stands, as the header says it
    keptText: "",
    keptTitle: null,
    // The last check, as the Check panel shows it
    shownCheck: null,
    design: undefined,
    // Until the first file's blocks are drawn
    opening: true,
    mod: null,
    // The file shown, from the address if it names one
    path: at?.path ?? null,
    // The tab open: the one it is opened on from the first drawing, so the
    // files' blocks are not drawn for a moment before the guide, or the
    // tab, is shown (the way back from the character maker opened on the
    // blocks first)
    tabNow: openedOn({ guide, told, at }),
    // How the file is shown: its blocks, text, structure and maps (the
    // blocks first, with pictures of the file's maps beside them)
    view: "blocks-maps",
    // The design's maps, as last read, for their pictures
    maps: null,
    // What the text cannot be read as, said beside the structure and the
    // Blocks
    unreadableText: null,
    // Each file's history, for one undo through both views
    histories: new Map(),
    // Files changed and not yet kept
    unkept: new Set(),
    keeping: null,
    keepTimer: null,
    readTimer: null,
    structure: null,
    closed: new Set(),
    views: {},
    lastCheck: null,
  };
  bindParts(w, {
    tell, fail, call, address, keep, keepSoon, showCheck, history: historyOf, record, setText, changed, setFile,
    goTo, edit, showBlocks, read, draw, undo, undoFile, choose, removeFile, versions,
    takeMaps, takeLeft, publish, unpublish, cannotPlay, drawMaps, cameBackFromDrawing, removeTest, play, reload, goToFile, showFault, noParty, partyFirst,
    viewOf, showTab,
  });
  w.paint = () => render(shell(w), w.root);
  // The text and the test worlds are drawn by the shell, and held here
  // for what needs the element itself: the caret and scroll of the text,
  // and the test worlds read again as the window is come back to
  w.holdText = (node) => {
    if (node) {
      w.textArea = node;
    }
  };
  w.holdTests = (node) => {
    if (node) {
      w.testsEl = node;
    }
  };

  // The view of one file: the structure, a root of its own for Preact
  w.structureView = el("div", { className: "ws-structure" });
  w.structureView.setAttribute("role", "region");
  // Whether the Blocks view is shown, so drawn and kept up to date
  w.blocksShown = () => w.view.includes("blocks");
  startBlocks(w);

  const undoKeysHere = (event) => undoKeys(w, event);
  w.structureView.addEventListener("keydown", undoKeysHere);
  w.makers = tabMakers(w);

  // The worlds made from it, to play-test it (see Play-testing in
  // MVP44.md), each with Open and Remove
  w.keptListeners.push(() => {
    if (w.design.published && w.design.revision !== w.design.published.revision) {
      w.design.published.changed = true;
      w.paint();
    }
  });
  w.checkListeners.push((check) => {
    w.lastCheck = check;
  });

  // A change not kept is not lost by closing the tab unasked; gone with
  // the workshop's own page
  const unloading = (event) => {
    if (!w.root.isConnected) {
      window.removeEventListener("beforeunload", unloading);
    } else if (w.unkept.size > 0 || w.keeping) {
      event.preventDefault();
      event.returnValue = "";
    }
  };
  window.addEventListener("beforeunload", unloading);

  // Back to the screen before leaves the workshop, as its own button does,
  // keeping first
  const popped = async () => {
    if (!w.root.isConnected) {
      window.removeEventListener("popstate", popped);
    } else if (!location.hash.startsWith("#design/")) {
      window.removeEventListener("popstate", popped);
      if (await w.keep()) {
        w.back();
      } else {
        window.addEventListener("popstate", popped);
        w.address();
      }
    }
  };
  window.addEventListener("popstate", popped);

  app.replaceChildren(w.root);
  w.paint();
  // Another tab may play, remove or publish it meanwhile
  readAgainWhenBack("design", w.testsEl, () => readTestsAgain(w));
  await startWorkshop(w, { drawn, told, guide, at });
}

/** The design, tab and file the address names, as `open` keeps them:
 * `#design/<id>/files/scenario.charmrpg`, or `#design/<id>/party`. */
const fromAddress = () => {
  const found = location.hash.match(/^#design\/([^/]+)(?:\/([a-z]+)(?:\/(.+))?)?$/);
  if (!found) {
    return null;
  }
  const at = { tab: found[2] ?? "files", path: found[3] ? decodeURIComponent(found[3]) : null };
  return { id: decodeURIComponent(found[1]), at };
};

export const Workshop = { panel, open, fromAddress, reload: () => reloadList?.() };
