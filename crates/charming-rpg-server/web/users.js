// Operator functions, for the server's operators alone (see Operator
// functions in docs/page/playing.md): who has signed in, making one a GM, blocking them, removing
// them, every world and removing one, and what the operators did. The server checks every request; the
// page only leaves out what it would refuse.
import { api, app, button, dialog, el, named, readAgainWhenBack, setSession } from "./app.js";
import { show } from "./dialogs.js";
import { sentence, showStart } from "./library.js";
import { Markdown } from "./markdown.js";
import { account } from "./signin.js";
import { h, hbutton, nodes } from "./vdom.js";
import { WelcomePage } from "./welcome.js";

export const UsersPage = (() => {
  const when = (ms) => new Date(ms).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });
  const nameOf = (u) => u.email || u.name || u.id;

  // The list as last read, and how it is searched and sorted
  const ui = { users: [], acts: [], worlds: [], listsGms: true, search: "", sort: "last_seen", down: true };

  const COLUMNS = [
    { key: "name", label: "Name", text: (u) => u.name || "" },
    { key: "email", label: "Email", text: (u) => u.email || "" },
    { key: "first_seen", label: "First signed in", text: (u) => u.first_seen },
    { key: "last_seen", label: "Last seen", text: (u) => u.last_seen },
    { key: "roles", label: "Roles", text: (u) => rolesText(u) },
    { key: "worlds", label: "Worlds", text: (u) => u.worlds.length },
    { key: "welcome", label: "Read", text: (u) => readText(u) },
  ];

  /** Whether they have read Safety and privacy as it is now (see Reading
   * it recorded in MVP62.md). */
  function readText(u) {
    return { current: "Current", older: "An older version" }[u.welcome] ?? "Never";
  }

  function rolesText(u) {
    return [u.operator ? "Operator" : null, u.gm ? "GM" : null, u.blocked ? "Blocked" : null, u.removal_asked ? "Asked to be removed" : null].filter(Boolean).join(" ");
  }

  /** What the server's settings say of a user, which only they change. */
  function settled(u) {
    if (u.id === account?.user.id) {
      return "You";
    }
    if (u.operator) {
      return "Operator by the server's settings";
    }
    if (u.named_gm) {
      return "GM by the server's settings";
    }
    return null;
  }

  function roles(u) {
    const chip = (text, title, extra = "") => {
      const c = el("span", { className: `user-role ${extra}` }, text);
      c.title = title;
      return c;
    };
    const gmWhy = u.operator
      ? "Every operator is a GM"
      : u.named_gm
      ? "Named by --oidc-gms, in the server's settings"
      : u.made_gm
      ? "Made a GM by an operator"
      : "This server keeps no list of GMs, so everyone is one";
    return [
      u.operator ? chip("Operator", "Named by --oidc-admins, in the server's settings") : null,
      u.gm ? chip(u.made_gm && !u.operator && !u.named_gm ? "GM, made" : "GM", gmWhy) : null,
      u.blocked ? chip("Blocked", "Cannot sign in, and their sessions have ended", "blocked") : null,
      u.removal_asked ? chip(`Asked to be removed, ${when(u.removal_asked)}`, "They asked for their account to be removed from their first screen. Remove… does it; Turn down says no", "asked") : null,
    ].filter(Boolean);
  }

  function worldsOf(u) {
    return u.worlds.length
      ? u.worlds.map((w) => `${w.id}${w.role === "gm" ? " (GM)" : ""}`).join(", ")
      : "None";
  }

  /** Changes a user, and shows them as the server now has them. */
  async function change(u, path, body, done, said) {
    try {
      const now = await api(`/users/${encodeURIComponent(u.id)}/${path}`, null, { method: "PUT", body });
      ui.users = ui.users.map((x) => (x.id === now.id ? now : x));
      said.className = "said";
      said.textContent = done;
      await reread(said, false);
    } catch (e) {
      said.className = "said error";
      said.textContent = sentence(e.message);
    }
  }

  function actions(u, said) {
    const fixed = settled(u);
    if (fixed) {
      return [el("span", { className: "quiet" }, fixed)];
    }
    const who = nameOf(u);
    return [
      ui.listsGms
        ? named(
            button(u.made_gm ? "Take GM away" : "Make a GM", () =>
              change(u, "gm", { gm: !u.made_gm }, u.made_gm ? `${who} is no longer a GM.` : `${who} is a GM: they can make worlds and designs now.`, said), "small"),
            `${u.made_gm ? "Take GM away from" : "Make a GM of"} ${who}`,
          )
        : null,
      named(
        button(u.blocked ? "Unblock" : "Block", () =>
          change(u, "blocked", { blocked: !u.blocked }, u.blocked ? `${who} can sign in again.` : `${who} is blocked: their sessions have ended, and they cannot sign in. Their worlds and library are kept.`, said), "small"),
        `${u.blocked ? "Unblock" : "Block"} ${who}`,
      ),
      u.removal_asked
        ? named(button("Turn down", () => turnDown(u, said), "small"), `Turn down the request of ${who}`)
        : null,
      named(button("Remove…", () => askRemove(u, said), "small"), `Remove ${who}`),
    ].filter(Boolean);
  }

  /** Says no to a user's request to be removed: they are told on their
   * first screen. */
  async function turnDown(u, said) {
    const who = nameOf(u);
    try {
      await api(`/users/${encodeURIComponent(u.id)}/removal-request/turn-down`, null, { method: "POST" });
      said.className = "said";
      said.textContent = `You turned down the request of ${who}. They are told on their first screen.`;
      await reread(said, false);
    } catch (e) {
      said.className = "said error";
      said.textContent = sentence(e.message);
    }
  }

  /** Says what removing a user takes, and removes them only on a second
   * press; refused, it says why. */
  async function askRemove(u, said) {
    const who = nameOf(u);
    let what;
    try {
      what = await api(`/users/${encodeURIComponent(u.id)}/removal`);
    } catch (e) {
      said.className = "said error";
      said.textContent = sentence(e.message);
      return;
    }
    const count = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;
    const body = [
      h("p", {}, `Removing ${who} takes away for good:`),
      h(
        "ul",
        {},
        h("li", {}, `their library: ${count(what.characters, "character")}, ${count(what.drafts, "unfinished character")}, ${count(what.designs, "design")} and ${count(what.pools, "saved dice pool")}`),
        h("li", {}, what.worlds.length
          ? `their places in ${count(what.worlds.length, "world")}: ${what.worlds.map((w) => `${w.id}${w.role === "gm" ? " (GM)" : ""}`).join(", ")}. A character of theirs seated in a world stays there, for its GM`
          : "no places in worlds: they belong to none"),
      ),
      h("p", { className: "hint" }, "It cannot be undone. They can still sign in again, as a new user with nothing; to keep them out, block them instead."),
    ];
    if (what.refused) {
      show(`${who} cannot be removed yet`, h("p", { className: "said error" }, sentence(what.refused)), ...body.slice(0, 2), h("div", { className: "buttons" }, hbutton("Close", () => dialog.close())));
      return;
    }
    const remove = hbutton(`Remove ${who}`, async () => {
      try {
        await api(`/users/${encodeURIComponent(u.id)}`, null, { method: "DELETE" });
        dialog.close();
        said.className = "said";
        said.textContent = `${who} is removed.`;
        await reread(said, false);
      } catch (e) {
        dialog.close();
        said.className = "said error";
        said.textContent = sentence(e.message);
      }
    }, "main danger");
    show(`Remove ${who}?`, ...body, h("div", { className: "buttons" }, remove, hbutton("Cancel", () => dialog.close())));
  }

  function sorted() {
    const words = ui.search.trim().toLowerCase();
    const found = ui.users.filter((u) =>
      !words || [u.name, u.email, u.id, rolesText(u), worldsOf(u), readText(u)].some((t) => (t ?? "").toLowerCase().includes(words)),
    );
    const column = COLUMNS.find((c) => c.key === ui.sort) ?? COLUMNS[3];
    return found.sort((a, b) => {
      const [x, y] = [column.text(a), column.text(b)];
      const order = typeof x === "number" ? x - y : String(x).localeCompare(String(y), "en-GB");
      return (ui.down ? -order : order) || a.id.localeCompare(b.id);
    });
  }

  function table(said) {
    const head = el(
      "tr",
      {},
      ...COLUMNS.map((c) => {
        const on = ui.sort === c.key;
        const th = el("th", {}, button(`${c.label}${on ? (ui.down ? " ↓" : " ↑") : ""}`, () => {
          ui.down = on ? !ui.down : c.key.endsWith("_seen") || c.key === "worlds";
          ui.sort = c.key;
          draw(said);
        }, "sort"));
        th.setAttribute("aria-sort", on ? (ui.down ? "descending" : "ascending") : "none");
        return th;
      }),
      el("th", {}, el("span", { className: "wz-hidden" }, "What to do")),
    );
    const rows = sorted().map((u) =>
      el(
        "tr",
        { className: u.blocked ? "user-blocked" : "" },
        el("td", { className: "world-id" }, u.name || "—"),
        el("td", {}, u.email || "—"),
        el("td", {}, when(u.first_seen)),
        el("td", {}, when(u.last_seen)),
        el("td", {}, ...roles(u)),
        el("td", { className: "user-worlds" }, worldsOf(u)),
        el("td", { className: u.welcome === "current" ? "" : "quiet" }, readText(u)),
        el("td", {}, el("div", { className: "user-do" }, ...actions(u, said))),
      ),
    );
    return el(
      "div",
      { className: "users-list" },
      el("table", { className: "world-table users-table" }, el("thead", {}, head), el("tbody", {}, ...rows)),
      rows.length ? null : el("p", {}, ui.search ? "Nobody matches the search." : "Nobody has signed in yet."),
    );
  }

  /** Who belongs to a world, as the users' list says, the GM marked. */
  function peopleIn(id) {
    return ui.users.flatMap((u) =>
      u.worlds.filter((w) => w.id === id).map((w) => `${nameOf(u)}${w.role === "gm" ? " (GM)" : ""}`),
    );
  }

  /** Every world on the server, whoever made it, each with Remove…: an
   * operator removes one whose GM has gone, or one this version of
   * Charming cannot open. */
  function worldsTable(said) {
    const rows = ui.worlds.map((id) => {
      const people = peopleIn(id);
      return el(
        "tr",
        {},
        el("td", { className: "world-id" }, id),
        el("td", { className: "user-worlds" }, people.length ? people.join(", ") : "Nobody signed in belongs to it"),
        el("td", {}, el("div", { className: "user-do" }, named(button("Remove…", () => askRemoveWorld(id, people, said), "small"), `Remove the world ${id}`))),
      );
    });
    return rows.length
      ? el(
          "table",
          { className: "world-table users-table" },
          el("thead", {}, el("tr", {}, el("th", {}, "World"), el("th", {}, "Who belongs"), el("th", {}, el("span", { className: "wz-hidden" }, "What to do")))),
          el("tbody", {}, ...rows),
        )
      : el("p", {}, "There are no worlds on this server.");
  }

  /** Says what removing a world takes, and removes it only on a second
   * press. */
  function askRemoveWorld(id, people, said) {
    const remove = hbutton(`Remove ${id}`, async () => {
      try {
        await api(`/worlds/${encodeURIComponent(id)}`, null, { method: "DELETE" });
        dialog.close();
        said.className = "said";
        said.textContent = `${id} is removed.`;
        await reread(said, false);
      } catch (e) {
        dialog.close();
        said.className = "said error";
        said.textContent = sentence(e.message);
      }
    }, "main danger");
    show(
      `Remove ${id}?`,
      h("p", {}, `Removing ${id} takes away for good its whole history, its tokens, and everyone's place in it${people.length ? `: ${people.join(", ")}` : ""}. Characters from libraries go back as they were, with nothing from this world.`),
      h("p", { className: "hint" }, "It cannot be undone."),
      h("div", { className: "buttons" }, remove, hbutton("Cancel", () => dialog.close())),
    );
  }

  function acts() {
    return ui.acts.length
      ? el("ol", { className: "operator-acts" }, ...ui.acts.map((a) =>
          el("li", {}, el("span", { className: "quiet" }, `${when(a.at)}, ${a.operator_name ?? "an operator"}: `), a.said)))
      : el("p", { className: "quiet" }, "Nothing yet. What an operator changes here, or does to a world, is listed.");
  }

  /** Safety and privacy, as the operators change it (see The operator's
   * part in MVP62.md): Charming's words for each section, or theirs; their
   * own section; and the server's least age. Saved together, so the page
   * changes once, and everyone reads it again at their next sign-in. */
  async function welcomeEditor(box, told) {
    let said;
    try {
      said = await api("/welcome/words");
    } catch (e) {
      box.replaceChildren(el("p", { className: "said error" }, sentence(e.message)));
      return;
    }
    // Each section's words as they are being changed: theirs, or null for
    // Charming's
    const theirs = new Map(said.sections.map((s) => [s.id, s.theirs ?? null]));
    // Not `said`, which is the list's, above
    const status = el("p", { className: told ? "welcome-said error" : "welcome-said", role: "status" }, told ?? "");
    const contact = el("input", { type: "text", id: "welcome-contact", maxLength: 300, value: said.contact ?? "" });
    const age = el("input", { type: "number", min: 1, max: 99, inputMode: "numeric", id: "welcome-min-age", value: said.min_age ?? "" });
    age.placeholder = "None";

    function sectionBox(s) {
      const words = theirs.get(s.id);
      const own = s.id === "own";
      const area = el("textarea", { rows: 8, spellcheck: true });
      area.value = words ?? "";
      area.setAttribute("aria-label", `Your words for ${s.title}`);
      area.addEventListener("input", () => theirs.set(s.id, area.value));
      const part = el("div", { className: "welcome-edit" }, el("h3", {}, s.title));
      if (own) {
        part.append(
          el("p", { className: "hint" }, "Your own words, after Charming's: your group's rules, a code of conduct, who to contact to report a problem. Leave it empty to say nothing."),
          area,
          el("div", { className: "buttons" }, button("Start from Charming's example", () => {
            area.value = said.example;
            theirs.set(s.id, area.value);
          }, "small")),
        );
      } else if (words !== null) {
        part.append(
          el("p", { className: "welcome-by" }, "Your words, in place of Charming's"),
          area,
          el("div", { className: "buttons" }, button("Back to Charming's", () => {
            theirs.set(s.id, null);
            part.replaceWith(sectionBox(s));
          }, "small")),
        );
      } else {
        part.append(
          el("div", { className: "quiet" }, ...nodes(h(Markdown, { text: s.charming ?? "" }))),
          el("div", { className: "buttons" }, named(button("Use my own words", () => {
            theirs.set(s.id, s.charming ?? "");
            part.replaceWith(sectionBox(s));
          }, "small"), `Use my own words for ${s.title}`)),
        );
      }
      return part;
    }

    const save = button("Save the page", async () => {
      const words = {};
      for (const [id, text] of theirs) {
        if (text !== null && !(id === "own" && !text.trim())) {
          words[id] = text;
        }
      }
      const least = age.value.trim() ? Number(age.value) : null;
      try {
        const now = await api("/welcome/words", null, { method: "PUT", body: { words, version: said.version, ...(least ? { min_age: least } : {}), ...(contact.value.trim() ? { contact: contact.value } : {}) } });
        status.className = "welcome-said";
        status.textContent = now.version === said.version
          ? "Nothing changed."
          : "Saved. Everyone is shown the page again the next time they sign in, with what changed marked.";
        said = now;
        await reread(document.querySelector(".users-page .said"), false);
      } catch (e) {
        if (e.status === 409) {
          // Changed meanwhile: theirs are shown, to make the change on
          await welcomeEditor(box, "Another operator changed Safety and privacy since you read it. Their words are shown now: make your change on them.");
          return;
        }
        status.className = "welcome-said error";
        status.textContent = sentence(e.message);
      }
    }, "main");

    box.replaceChildren(
      el("p", { className: "hint" }, "What everyone reads the first time they sign in, and again whenever it changes. Charming's words are a starting point, not legal advice: have them reviewed for your server, and keep your own true. Your words are marked as yours."),
      el("div", { className: "buttons" }, button("See the page", () => WelcomePage.open(), "small")),
      el(
        "div",
        { className: "welcome-edit" },
        el("h3", {}, "How to reach you"),
        el("label", { htmlFor: "welcome-contact" }, "Your contact"),
        contact,
        el("p", { className: "hint" }, "An email address, or words such as \"ask Sam on the group's Discord\". It is shown where the page says to ask the operator, and where your own words say [how to reach the operator]. Leave it empty, and the page says that no contact is given, and that Remove my account… on a user's first screen still reaches you."),
      ),
      ...said.sections.map(sectionBox),
      el(
        "div",
        { className: "welcome-edit" },
        el("h3", {}, "Who this server is for"),
        el("label", { htmlFor: "welcome-min-age" }, "Least age, from 1 to 99"),
        age,
        el("p", { className: "hint" }, "Everyone is asked to confirm they are this age or older, and nobody is checked. Leave it empty to say nothing of age."),
      ),
      status,
      el("div", { className: "buttons" }, save),
    );
  }

  /** Draws the list again where it is, keeping the search box's focus. */
  function draw(said) {
    document.getElementById("users-list")?.replaceChildren(table(said));
    document.getElementById("worlds-list")?.replaceChildren(worldsTable(said));
    document.getElementById("operator-acts")?.replaceChildren(acts());
    const count = document.getElementById("users-count");
    if (count) {
      const shown = sorted().length;
      count.textContent = shown === ui.users.length ? `${ui.users.length} users` : `${shown} of ${ui.users.length} users`;
    }
  }

  async function reread(said, sayProblem = true) {
    try {
      const [read, worlds] = await Promise.all([api("/users"), api("/worlds")]);
      ui.users = read.users;
      ui.acts = read.acts;
      ui.listsGms = read.lists_gms;
      ui.worlds = worlds.worlds;
    } catch (e) {
      if (sayProblem) {
        said.className = "said error";
        said.textContent = sentence(e.message);
      }
    }
    draw(said);
  }

  /** Opens the page, at its own address, so a reload comes back to it. */
  async function open() {
    setSession(null);
    if (location.hash !== "#users") {
      history.pushState(null, "", "#users");
    }
    const said = el("p", { className: "said", role: "status" });
    const search = el("input", { type: "search", autocomplete: "off", spellcheck: false });
    search.addEventListener("input", () => {
      ui.search = search.value;
      draw(said);
    });
    const back = button("Back to your worlds", () => {
      history.pushState(null, "", location.pathname);
      showStart();
    });
    app.replaceChildren(
      el(
        "main",
        { className: "start start-wide users-page" },
        el("div", { className: "users-head" }, el("h1", {}, "Operator functions"), back),
        el(
          "section",
          { className: "panel" },
          el("h2", {}, "The server's users"),
          el("p", { className: "hint" }, "Everyone who has signed in to this server. Roles the server's settings give, by --oidc-admins and --oidc-gms, are marked, and only those settings change them."),
          el("p", { className: "hint", id: "users-gms" }),
          said,
          el("div", { className: "users-tools" }, el("label", {}, "Search", search), el("span", { className: "quiet", id: "users-count" })),
          el("div", { id: "users-list" }, el("p", { className: "quiet" }, "Reading the server's users…")),
        ),
        el(
          "section",
          { className: "panel" },
          el("h2", {}, "The server's worlds"),
          el("p", { className: "hint" }, "Every world on this server, whoever made it. Remove one whose GM has gone, or one made by an older version of Charming, which it can no longer open."),
          el("div", { id: "worlds-list" }, el("p", { className: "quiet" }, "Reading the server's worlds…")),
        ),
        el("section", { className: "panel" }, el("h2", {}, "What operators did"), el("div", { id: "operator-acts" })),
        el(
          "section",
          { className: "panel" },
          el("h2", {}, "Safety and privacy page"),
          el("div", { id: "welcome-words" }, el("p", { className: "quiet" }, "Reading the page's words…")),
        ),
      ),
    );
    welcomeEditor(document.getElementById("welcome-words"));
    // Read again as the window is come back to, unless someone is typing
    // in the search box (see Reading again in docs/page/module.md)
    readAgainWhenBack("users", app.querySelector(".users-page"), () => reread(said, false));
    await reread(said);
    const gms = document.getElementById("users-gms");
    if (gms) {
      gms.textContent = ui.listsGms
        ? "Anyone made a GM here can make worlds and designs, as those the settings name can."
        : "This server keeps no list of GMs, so everyone is one: start it with --oidc-gms to choose who.";
    }
  }

  const fromAddress = () => location.hash === "#users";

  return { open, fromAddress };
})();
