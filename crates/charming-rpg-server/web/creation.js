// Making a character (see Creation in docs/engine/characters.md). Like the rest of the page it knows no
// game: it shows what the API sends, and the rules are the server's. What a
// choice would do comes from the engine itself, built for the browser
// (creation.wasm), so the page never does a game's sums. Text from a game
// system is only ever set as text.
import { accepted, api, app } from "./app.js";
import { pointAt, previewOff } from "./creationpreview.js";
import { bringMade, go, keepSeat, leave, open, seatNote, seatsFor, send } from "./creationsend.js";
import { announced, budgetsPane, changesStrip, side } from "./creationsheet.js";
import { ADDRESS, act, current, designOf, handedOn, part, path, plural, ui } from "./creationstate.js";
import { assignStep, chooseStep, helpButton, left, longHelp, pictureStep, reviewStep, rollStep, textStep } from "./creationsteps.js";
import { begin } from "./measure.js";
import { Prose } from "./prose.js";
import { h, keysOf, render as paint } from "./vdom.js";
import { possessive } from "./words.js";

// A row taken away under the pointer tells nobody when the pointer goes,
// so a preview or a mark left behind goes as soon as it has moved away.
addEventListener("pointermove", (e) => {
  if (e.pointerType !== "mouse" || !ui.draft) {
    return;
  }
  if (ui.preview && !e.target.closest?.("button")) {
    previewOff();
  }
  if (ui.pointing && !e.target.closest?.(".wz-opt, .wz-pick-row")) {
    pointAt(null);
  }
});

// The bar across the top.

function bar() {
  const d = ui.draft;
  const words = { saved: "Saved", saving: "Saving", lost: "Not saved. Trying again." }[ui.status];
  // A change to a character already in the design: throwing it away
  // leaves the character there as it was
  const entity = ui.draft?.state?.design?.entity;
  const inDesign = designOf() && entity ? (d.character ?? entity) : null;
  return h(
    "header",
    { className: "wz-bar", id: "wz-bar" },
    h(
      "h1",
      {},
      d.editing ? `${d.name}: Editing ${d.editing.name}` : `${d.name}: ${d.character ?? "a new character"}`,
      designOf() ? h("span", { className: "wz-for" }, ` · For ${handedOn.designName ?? "the design"}`) : null,
      // A party of a higher level is levelled at Review, which a GM
      // making one should know before the first step
      designOf() && !inDesign && d.adds_levels
        ? h("span", { className: "wz-for" }, " · Made at the first level: add levels at Review")
        : null,
    ),
    // With a sheet of the game's own, the budgets are always in sight here.
    ui.form ? part("budgets", budgetsPane) : null,
    h(
      "div",
      { className: "buttons" },
      h(
        "span",
        {
          className: `wz-status ${ui.status}`,
          role: "status",
          title: "Each choice is saved as you make it. Leave at any time: Carry on, on the first screen, brings you back.",
        },
        words,
      ),
      // Leaving is safe, which one word does not say.
      ui.status === "saved" ? h("span", { className: "wz-status-note" }, "Leave at any time: it is kept.") : null,
      ui.confirming
        ? h(
            "span",
            { className: "buttons" },
            inDesign ? `Throw these changes away? ${inDesign} stays in the design as it was.` : "For good?",
            act(inDesign ? "Yes, throw the changes away" : "Yes, throw away", async () => {
              await api(path(), null, { method: "DELETE" }).catch(() => null);
              leave(inDesign ? `The changes are thrown away. ${inDesign} is in the design as it was.` : undefined);
            }),
            act(inDesign ? "Keep the changes" : "Keep it", () => {
              ui.confirming = false;
              render();
            }),
          )
        : act(inDesign ? "Throw away changes" : "Throw away", () => {
            ui.confirming = true;
            render();
          }),
      act("Leave", () => leave()),
    ),
  );
}

/** What is left of each budget the step spends, large, with the step:
 * gold while buying, as the bar's figure is easy to miss (A human QA pass,
 * 25). */
function spendsLine(s) {
  const spent = (s.spends ?? []).map((id) => ui.draft.budgets.find((b) => b.id === id)).filter(Boolean);
  if (!spent.length) {
    return null;
  }
  return h(
    "p",
    { className: "wz-spends" },
    ...spent.flatMap((b, i) => [
      i ? " · " : "",
      h("span", { className: "wz-spends-label" }, `${b.label} left `),
      h("strong", { className: Number(b.left) < 0 ? "wz-below" : "" }, left(b)),
      h("span", { className: "wz-of" }, ` of ${b.total_shown ?? b.total}`),
    ]),
  );
}

/** What a choice would take off, asked before it is made: going on
 * takes them off, and keeping things leaves the draft as it was. */
function askingBox() {
  const a = ui.asking;
  if (!a) {
    return null;
  }
  const said = a.takes.map((t) => `${t.chosen.join(", ")} (${t.label})`).join("; ");
  return h(
    "div",
    { className: "wz-asking", role: "alertdialog", "aria-label": "This takes off other choices" },
    h("p", {}, h("strong", {}, "This takes off "), said, ", as they could no longer be chosen."),
    h(
      "div",
      { className: "buttons" },
      act("Change anyway", () => {
        ui.asking = null;
        ui.note = `Taken off: ${said}.`;
        send(a.job);
      }, "main"),
      act("Keep as it was", () => {
        ui.asking = null;
        render();
      }),
    ),
  );
}

// The list of steps.

/** How a step stands, as its mark and in words. Needs attention is for
 * what is no longer valid. A reached step which is merely not done yet has
 * its own mark, not a red one (see Steps in docs/page/making-a-character.md). */
function standing(s, here, next) {
  const [problems, unfinished] = [s.problems.length, s.unfinished.length];
  if (here) {
    return { mark: "›", words: "current step" };
  }
  if (!s.reached) {
    return next ? { mark: "→", words: "next" } : { mark: "", words: "not reached" };
  }
  if (problems > unfinished) {
    return { mark: "!", words: `${problems} to put right` };
  }
  return problems > 0 && problems === unfinished
    ? { mark: "→", words: "not done yet" }
    : { mark: "✓", words: "done" };
}

function stepList() {
  // The first step not reached opens as Next does: once every step before
  // it is finished, or typing waits to be saved (A human QA pass, 20)
  const steps = ui.draft.steps;
  const first = steps.findIndex((x) => !x.reached);
  const opens = first >= 0 && (ui.flush || steps.slice(0, first).every((x) => x.unfinished.length === 0));
  return h(
    "ol",
    { className: "wz-steps" },
    ...steps.map((s, i) => {
      const here = s.id === ui.step;
      const bad = s.reached && s.problems.length > s.unfinished.length;
      const next = i === first && opens;
      const { mark, words } = standing(s, here, next);
      const row = h(
        "button",
        {
          type: "button",
          onclick: async () => {
            if (next && ui.flush) {
              await ui.flush(); // Typing not yet saved counts, as for Next.
            }
            go(s.id);
          },
          disabled: !s.reached && !next,
          "aria-current": here ? "step" : null,
        },
        h("span", { className: "wz-mark", "aria-hidden": "true" }, mark),
        h(
          "span",
          {},
          s.label,
          s.is_new ? h("span", { className: "wz-new", title: "A choice you made brought this step in" }, " Added by your choice") : null,
          h("span", { className: "wz-hidden" }, `: ${words}`),
        ),
        bad ? h("span", { className: "wz-count", "aria-hidden": "true" }, String(s.problems.length)) : null,
      );
      return h("li", { key: s.id, className: bad ? "wz-needs-attention" : "" }, row);
    }),
  );
}

function rail() {
  const i = ui.draft.steps.findIndex((s) => s.id === ui.step);
  return h(
    "nav",
    { className: "wz-pane wz-rail", "aria-label": "Steps" },
    h("div", { className: "wz-wide" }, h("h3", {}, "Steps"), stepList()),
    h(
      "details",
      { className: "wz-narrow", id: "wz-steps-narrow" },
      // Where one is, not a total: choices open steps (a Medic's kit, a
      // spellcaster's spells), so a total grew as the maker was used
      h("summary", {}, `Step ${i + 1}: ${current().label}`),
      h("p", { className: "wz-quiet wz-steps-so-far" }, `${ui.draft.steps.length} steps so far, and a choice may add more.`),
      stepList(),
    ),
  );
}

/** What the bar above a step says of an edit: why the GM sent it back,
 * or that it is waiting for them. */
function editNotice() {
  const e = ui.draft.editing;
  if (!e) {
    return null;
  }
  // One region for as long as it is an edit, so what it says is read out
  // as it comes, not as an element is put on the page with its words
  return h(
    "div",
    { className: "wz-edit-notice", role: "status" },
    e.requested
      ? h(
          "div",
          { className: "wz-waiting" },
          h("p", {}, "Sent to the GM, and waiting. Take it back to change it."),
          act("Take it back", async () => {
            try {
              ui.draft = await api(`/worlds/${encodeURIComponent(e.world)}/edit-requests/${ui.draft.id}`, null, { method: "DELETE" });
              render();
            } catch (err) {
              // Answered by the GM meanwhile, perhaps: what the draft
              // says now is read again, so the bar stops saying it waits
              try {
                ui.draft = await api(path());
              } catch {
                // The note below is what there is to say
              }
              ui.note = err.message;
              render();
            }
          }),
        )
      : e.sent_back
      ? h("p", { className: "wz-reason" }, `Sent back by the GM: ${e.sent_back}`)
      : null,
  );
}

function nav(s) {
  const d = ui.draft;
  const i = d.steps.findIndex((x) => x.id === s.id);
  const [prev, next] = [d.steps[i - 1], d.steps[i + 1]];
  const why = s.kind === "review"
    ? (d.can_finish ? null : `${plural(d.problems.length, "thing")} to put right first`)
    : s.unfinished[0] ?? null;
  // "Choose one, or none" has no None to press: Next is how.
  const none = !why && s.kind === "choose" && s.min === 0 && s.chosen.length === 0
    ? "None chosen. Next goes on without."
    : null;
  const editing = d.editing;
  const ready = d.can_finish && !editing?.requested;
  const forDesign = Boolean(designOf());
  const label = forDesign ? "Put in the design" : !editing ? "Finish" : editing.applies ? "Apply" : "Send to the GM";
  const finish = act(label, async () => {
    if (!ready) {
      return;
    }
    const done = begin("maker.finish");
    try {
      const made = accepted(await api(path("/finish"), null, { method: "POST" }));
      const seat = seatsFor()[d.id];
      if (forDesign) {
        leave(`${d.character ?? made.entity} is in the design.${made.check?.ok === false ? " The design has errors: Check says what." : ""}`);
      } else if (!editing && seat) {
        keepSeat(d.id, null);
        leave(await bringMade(made, seat), made.id);
      } else if (!editing) {
        leave(`${made.name} is in your library: View shows their sheet. To play them, bring them to a world from its list of seats.`, made.id);
      } else if (made.applied === false) {
        leave(`Sent to the GM. ${possessive(editing.name)} edit waits with your drafts until the GM answers.`);
      } else {
        leave(`${editing.name} is changed.`);
      }
    } catch (e) {
      ui.note = e.message;
      render();
    } finally {
      done();
    }
  }, "main", { key: "finish", "aria-disabled": ready ? null : "true" });
  // Made at a higher level: a level on top of what is chosen, finished
  // with it (see Advancement in docs/engine/characters.md)
  const more = !editing && d.adds_levels
    ? act("Add a level", async () => {
      if (!ready) {
        return;
      }
      const answer = await send(() => api(path("/levels"), null, { method: "POST", body: { revision: ui.draft.revision } }));
      if (answer?.steps?.length) {
        go(answer.steps[0].id);
      }
    }, "", { key: "more", "aria-disabled": ready ? null : "true" })
    : null;
  const onward = act("Next", async () => {
    const done = begin("maker.next");
    // What was chosen last is saved first: it may finish or unfinish the step
    while (ui.sending) {
      await ui.sending;
    }
    if (ui.flush) {
      await ui.flush(); // Typing not yet saved counts.
    }
    if (current().unfinished.length === 0) {
      await go(next.id);
    }
    done();
  }, "main", { key: "next", "aria-disabled": why && !ui.flush ? "true" : null });
  return h(
    "div",
    { className: "wz-nav" },
    prev ? act("Back", () => go(prev.id), "", { key: "back" }) : h("span", { key: "back" }),
    s.kind === "review" ? more : null,
    s.kind === "review" ? finish : onward,
    why || none ? h("span", { className: "wz-why" }, why ?? none) : null,
  );
}

function main() {
  const s = current();
  const bodies = { text: textStep, assign: assignStep, choose: chooseStep, roll: rollStep, picture: pictureStep, review: reviewStep };
  const key = `step-${s.id}`;
  const broken = s.problems.filter((t) => !s.unfinished.includes(t));
  return h(
    "main",
    { className: "wz-pane wz-step", id: "wz-step" },
    h(
      "div",
      { className: "wz-explained" },
      h("div", { className: "buttons" }, h("h2", { tabIndex: -1 }, s.label), helpButton(key, s.label, s.help)),
      s.short ? h(Prose, { text: s.short, className: "wz-instruction", fold: true }) : null,
      // What the scenario says of this step, whether it requires or prefers it
      s.scenario?.length
        ? h("ul", { className: "wz-scenario-says", id: "wz-scenario-says" }, ...s.scenario.map((reason) => h("li", { key: reason }, reason)))
        : null,
      longHelp(key, s.help),
    ),
    spendsLine(s),
    ui.draft.moved_from
      ? h("p", { className: "wz-quiet" }, `This began under version ${ui.draft.moved_from}, and is now under ${ui.draft.version}.`)
      : null,
    broken.length ? h("ul", { className: "wz-problems wz-reason" }, ...keysOf(broken).map((key, i) => h("li", { key }, broken[i]))) : null,
    editNotice(),
    h("p", { role: "status", className: "wz-note" }, ui.note),
    askingBox(),
    (s.fixed && !(s.kind === "picture" && ui.draft.editing)) || ui.draft.editing?.requested
      ? h(
          "fieldset",
          { className: "wz-fixed", disabled: true },
          h("legend", {}, s.fixed ? "Fixed once made" : "Waiting for the GM"),
          bodies[s.kind](s),
        )
      : bodies[s.kind](s),
    nav(s),
  );
}

// Drawing, by Preact: what is still there is kept as it is, with its
// focus, what is typed in it, what is open and how far it is scrolled.

/** The maker, as it is now. A part which changes alone is a `Part`. */
function Maker() {
  // With a sheet of the game's own: the step, what a choice changes,
  // then the sheet, in one column (see docs/REVIEW_SHEET_LAYOUT.md).
  return h(
    "div",
    { className: `wz${ui.form ? " with-form" : ""}` },
    part("bar", bar),
    seatNote(),
    ui.form
      ? h(
          "div",
          { className: "wz-grid", inert: ui.status === "lost" },
          rail(),
          h("div", { className: "wz-col", id: "wz-col" }, part("main", main), part("changes", changesStrip), part("side", side)),
        )
      : h("div", { className: "wz-grid", inert: ui.status === "lost" }, rail(), part("main", main), part("side", side)),
    part("said", announced),
  );
}

/** Where the maker is drawn: a root of its own in `#app`, made again when
 * another screen has taken its place, so Preact draws it afresh and never
 * compares with what has gone. */
function makerRoot() {
  if (!ui.root?.isConnected) {
    ui.root = document.createElement("div");
    ui.root.className = "maker-root";
    // It is no box of its own, as the page's layout is its first element's.
    ui.root.style.display = "contents";
    app.replaceChildren(ui.root);
  }
  return ui.root;
}

export function render() {
  if (!ui.draft) {
    return;
  }
  paint(h(Maker), makerRoot());
  startStep();
  followStep();
  markMore();
  watchBar();
  // A picture which comes after the draw is taller than its place was
  setTimeout(markMore, 400);
}

// What is held at the top of a phone's screen, the bar and the budgets, when
// last looked at, and where the page was scrolled to
const held = { tall: 0, step: null, scroll: 0 };
const narrow = matchMedia("(max-width: 54rem)");
const barSize = typeof ResizeObserver === "function" ? new ResizeObserver(holdStep) : null;
addEventListener("scroll", () => {
  held.scroll = window.scrollY;
}, { passive: true });

/** How tall the bar is, with the budgets where they are a pane of their own
 * under it, and the gap after them. */
function barHeight() {
  const bar = document.getElementById("wz-bar");
  const budgets = document.getElementById("wz-budgets");
  const own = budgets && !bar?.contains(budgets);
  return (bar?.offsetHeight ?? 0) + (own ? budgets.offsetHeight + (Number.parseFloat(getComputedStyle(budgets.parentElement).rowGap) || 0) : 0);
}

/** Watches the bar's size, and the budgets' where they come and go. */
function watchBar() {
  for (const id of ["wz-bar", "wz-budgets"]) {
    const it = document.getElementById(id);
    if (it) {
      barSize?.observe(it);
    }
  }
  holdStep();
}

/** On a phone, a choice which brings a budget makes the bar a line taller,
 * and the cards under it would go down under the finger: the page goes as
 * far the other way, so what was tapped stays where it is (see At phone
 * width in docs/page/making-a-character.md). A browser may have done so
 * itself, where the page was scrolled, which is taken off. */
function holdStep() {
  const tall = barHeight();
  const grew = tall - held.tall;
  if (grew !== 0 && held.step === ui.step && narrow.matches) {
    window.scrollBy({ top: grew - (window.scrollY - held.scroll), behavior: "instant" });
  }
  held.tall = tall;
  held.step = ui.step;
  held.scroll = window.scrollY;
}

/** Says on the step, as `data-more`, that more of it is below what is in
 * sight, so the stylesheet fades the foot of the cards where it is cut,
 * and does not where all of it is in sight or the foot is reached (see
 * Make a character in PAGE.md). */
function markMore() {
  const pane = document.getElementById("wz-step");
  if (!pane) {
    return;
  }
  if (!pane.dataset.watched) {
    pane.dataset.watched = "yes";
    pane.addEventListener("scroll", markMore, { passive: true });
    // A picture drawn late
    pane.addEventListener("load", markMore, true);
    window.addEventListener("resize", markMore);
  }
  pane.toggleAttribute("data-more", pane.scrollHeight - pane.scrollTop - pane.clientHeight > 4);
}

/** The step starts at its top when it is a new one: drawn again, it is
 * where it was, as it is the same element. */
function startStep() {
  if (ui.stepScrolled !== ui.step) {
    ui.stepScrolled = ui.step;
    const pane = document.getElementById("wz-step");
    if (pane) {
      pane.scrollTop = 0;
      // The options come a moment after the step, and a picture drawn late
      // moves the cards: put the chosen one in sight as each arrives,
      // unless the player has scrolled meanwhile
      const step = ui.step;
      let set = showChosen(pane);
      for (const wait of [120, 400, 900]) {
        setTimeout(() => {
          const now = document.getElementById("wz-step");
          if (ui.step === step && now && now.scrollTop === set) {
            set = showChosen(now);
          }
        }, wait);
      }
    }
  }
}

/** A finished step opened again shows the card chosen, not the first
 * three: the first chosen card not wholly in sight is brought to the top
 * of the step (see Make a character in PAGE.md). */
function showChosen(pane) {
  const chosen = [...pane.querySelectorAll(".wz-pick[aria-pressed='true']")][0];
  if (chosen) {
    const at = pane.getBoundingClientRect();
    const box = chosen.getBoundingClientRect();
    if (box.top < at.top || box.bottom > at.bottom) {
      pane.scrollTop = Math.max(0, pane.scrollTop + box.top - at.top - 8);
    }
  }
  return pane.scrollTop;
}

/** The sheet beside the steps scrolls by itself: it goes to the group the
 * step on screen fills when the step changes, and is where it was when
 * it is drawn again. */
function followStep() {
  if (ui.followed === ui.step) {
    return;
  }
  const column = document.getElementById("wz-col");
  const pane = document.getElementById("wz-side");
  if (column) {
    ui.followed = ui.step;
    column.scrollTop = 0;
  } else if (pane && ui.form) {
    ui.followed = ui.step;
    const lit = pane.querySelector(".wz-wide .sheet-group.filled-now");
    pane.scrollTop = 0;
    if (lit) {
      pane.scrollTop = Math.max(0, lit.getBoundingClientRect().top - pane.getBoundingClientRect().top - 8);
    }
  }
}

// The back button moves between steps, or leaves.
addEventListener("popstate", () => {
  const found = location.hash.match(ADDRESS);
  if (found && ui.draft?.id === found[1] && found[2]) {
    go(found[2], { push: false });
  } else if (found) {
    open(found[1], found[2]);
  } else if (ui.draft) {
    leave();
  }
});

export const Creation = {
  open,
  /** How to open a design, for a draft made for one to go back to. */
  backToDesign(open) {
    handedOn.toDesign = open;
  },
  /** What was just done, for the first screen to say, once. */
  takeNews() {
    const said = handedOn.news;
    handedOn.news = null;
    return said;
  },
  /** The id of the character just made, once. */
  takeMade() {
    const id = handedOn.made;
    handedOn.made = null;
    return id;
  },
  /** The draft and step the address names. */
  fromAddress() {
    const found = location.hash.match(ADDRESS);
    return found ? { id: found[1], step: found[2] } : null;
  },
};
