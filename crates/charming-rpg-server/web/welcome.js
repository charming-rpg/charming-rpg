// Safety and privacy, the first sign-in page (see The first sign-in page in
// MVP62.md): what Charming does for a user's safety and privacy, who sees
// what, and where the group talks, with the operator's own words marked as
// theirs. A signed-in user who has not read it as it is now is shown it
// before anything else, and goes on where they were going once they have;
// it is kept to read again from Safety and privacy, beside Sign out.
import { api, app, button, canSignIn, el, setSession } from "./app.js";
import { sentence, showStart } from "./library.js";
import { Markdown } from "./markdown.js";
import { account, signOut } from "./signin.js";
import { h, nodes } from "./vdom.js";

export const WelcomePage = (() => {
  const when = (ms) => new Date(ms).toLocaleString("en-GB", { dateStyle: "medium", timeStyle: "short" });

  /** The page as the server has it for the signed-in user, if they must
   * read it before going on, or null: they have read it as it is, or
   * there is no one signed in, or it cannot be read now, which keeps
   * nobody from their game. */
  async function due() {
    if (!canSignIn || !account) {
      return null;
    }
    const page = await api("/welcome").catch(() => null);
    return page && !page.current ? page : null;
  }

  function section(s) {
    return el(
      "section",
      { className: `panel welcome-section${s.changed ? " welcome-changed" : ""}`, id: `welcome-${s.id}` },
      el("h2", {}, s.title),
      s.by === "operator" ? el("p", { className: "welcome-by" }, "From this server's operator") : null,
      s.changed ? el("p", { className: "welcome-mark" }, "Changed since you last read this") : null,
      ...nodes(h(Markdown, { text: s.text })),
    );
  }

  /** Draws the page. With `next`, it is shown before anything else, and
   * reading it goes on with `next`; without, it is read again from the
   * first screen, with Back. */
  function draw(page, next, problem) {
    const said = el("p", { className: problem ? "said error" : "said", role: "status" }, problem ?? "");
    const gate = !page.current;
    const age = page.min_age
      ? el("input", { type: "checkbox" })
      : null;
    const read = button("I have read this", async () => {
      if (age && !age.checked) {
        said.className = "said error";
        said.textContent = `This server is for people aged ${page.min_age} and older. Tick the box to say you are, or sign out.`;
        age.focus();
        return;
      }
      read.disabled = true;
      try {
        await api("/welcome/read", null, { method: "POST", body: { version: page.version, ...(age ? { age: page.min_age } : {}) } });
      } catch (e) {
        read.disabled = false;
        if (e.status === 409) {
          // The operator changed it as it was read: shown again, as it is now
          const now = await api("/welcome").catch(() => page);
          draw(now, next, "This page changed as you read it. Here it is as it is now.");
          return;
        }
        said.className = "said error";
        said.textContent = sentence(e.message);
        return;
      }
      if (next) {
        next();
      } else {
        showStart();
      }
    }, "main");
    const back = button("Back to your worlds", () => {
      history.pushState(null, "", location.pathname);
      showStart();
    });
    const changed = page.read && !page.current;
    app.replaceChildren(
      el(
        "main",
        { className: "start start-wide welcome-page" },
        el("div", { className: "users-head" }, el("h1", {}, "Safety and privacy"), next ? null : back),
        el(
          "div",
          { className: "panel" },
          el(
            "p",
            { className: "welcome-lead" },
            changed
              ? `This page has changed since you read it on ${when(page.read.at)}. What changed is marked.`
              : gate
              ? "Before you play, please read what this server does for your safety and privacy."
              : `You read this on ${when(page.read.at)}.`,
          ),
        ),
        ...page.sections.map(section),
        gate
          ? el(
              "div",
              { className: "panel welcome-read" },
              age ? el("label", { className: "welcome-age" }, age, ` I am ${page.min_age} or older`) : null,
              said,
              el("div", { className: "buttons" }, read, button("Sign out", signOut)),
            )
          : said,
      ),
    );
  }

  /** Opens the page: `page` as the server gave it, if it was read already,
   * and `next`, where to go once it is read, if it is shown first. */
  async function open(page = null, next = null) {
    setSession(null);
    if (!next && location.hash !== "#welcome") {
      history.pushState(null, "", "#welcome");
    }
    let shown = page;
    if (!shown) {
      try {
        shown = await api("/welcome");
      } catch (e) {
        showStart(sentence(e.message));
        return;
      }
    }
    draw(shown, next);
    window.scrollTo(0, 0);
  }

  const fromAddress = () => location.hash === "#welcome";

  return { due, open, fromAddress };
})();
