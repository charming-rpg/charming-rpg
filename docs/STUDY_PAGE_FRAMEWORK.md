# Study: the page's code, and whether it needs a framework

PAGE.md decided early: "Not built: a frontend framework and a build step, to be added when the page outgrows plain scripts, not before". This study, of 2026-11-30, looks at whether it has, measured from the code, and says what to do.

In short: the page's global scope has outgrown plain scripts, and its way of drawing again is straining. Its functions have not. Move to native ES modules now, with no build step. Put reading the world again in one place, in the model. Then try Preact, with `htm`, on the one screen which redraws most, and keep it only if it removes more than it adds. Do not take a framework which needs a build step.

## What there is

The page is 32,000 lines of JavaScript in 43 files, 1.2 MB (335 kB gzipped), and 8,850 lines of CSS. It has no packages and no build step, and its files are built into the binary, each named by a stamp of what it holds.

Each function was measured with the Babel parser Playwright carries (`web-tests/node_modules/playwright/lib/transform/babelBundleImpl.js`):

| Measure | Count |
|---|---|
| Functions | 2,006 |
| Over 100 lines of their own (not counting the functions inside them) | 2 |
| Over 60 lines of their own | 25 |
| Cyclomatic complexity over 25 | 16 |
| Cyclomatic complexity over 15 | 68 |
| Runs of eight or more lines repeated | 8, each once |

Function by function, the code is in good order: short, flat, and rarely repeated. The longest are `open` in `workshop.js` (122 of its own lines, building a screen), and `refresh` in `actions.js` (103 lines, complexity 48, reading everything a world shows).

What the measures say is wrong is the shape around the functions:

* **One global scope.** The 43 files are classic scripts, loaded in an order `index.html` gives, with 358 names at the top level shared by all. 23 files wrap themselves in an object (`MapPanel`, `Workshop`, `Picker`). The 19 which were split out of `app.js` do not, and use each other's names 523 times: `play.js` uses 58 names from 17 files, `statuses.js` 36 from 15. `session` is read by 20 files, `el` by 21, `render` by 14. Nothing says what a file needs, so the order of `<script>` tags is the only thing which says what may use what
* **Drawing again by replacing everything.** A screen is built with `el(tag, props, ...children)` (2,275 calls) and put in place with `replaceChildren` (176). What someone was doing goes with the old elements, so it is put back by hand. `keepingPlace` in `play.js` notes the field in focus, its caret, everything typed and not sent, and every scroll position, by where each sits in the tree, draws again, and puts them back. `picker.js`, `creation.js`, `dialogs.js`, `workshop.js`, `editor.js`, `sheet.js`, `gm.js`, `windows.js`, `blocks.js` and `map.js` each keep focus in their own way. 72 comments are about drawing again. Bugs of the kind are in BACKLOG.md: the sheet goes back to its first tab after a give; a token in the encounter builder loses its focus
* **Reading again, by hand.** `refresh` decides what to read after a notice: the summary, the view, pictures, the GM's table, asks, reminders. What is not read again is stale, which is most of "The page and the server in step" in BACKLOG.md: nothing is read again as a window is come back to, the workshop's test worlds, a draft's answer

Two parts of the page are a different matter:

* **The map** (`map.js`, 5,900 lines) draws SVG itself, changing only what changed: a test holds it to not drawing walls again for an edit which leaves them alone. A framework would not draw it better, and would be in the way
* **The model** (`model.js`) runs in a SharedWorker, keeps the account, coalesces reads and sends requests again. It has no DOM, and is the right place for what the page reads and when

## What a framework would and would not fix

| Problem | A UI framework | Something else |
|---|---|---|
| 358 shared globals | Only by bringing modules with it | Native ES modules fix it alone |
| Place lost as a screen is drawn again | Yes: elements kept, so focus, caret, typing and scroll stay | A keyed "morph" of the new tree into the old, as htmx's idiomorph does; but `el` sets handlers as properties, which a morph does not copy, so it is a framework of our own |
| Stale reads | No: it draws what it is given | A data layer in the model: each read kept by what it is, read again on a notice of its kind, on focus, and on reconnecting |
| The map | No, and it would be in the way | Keep it as it is |
| Long or tangled functions | No | There are few, and they can be split where they are |

So a framework fixes one of the three real problems. Modules and a data layer fix the other two, with no framework, and every option below needs them first.

## The options

What any choice must keep: nothing loaded from another site; the security policy, with no `eval` and no `'unsafe-inline'`; text set as text, never as HTML; files built into the binary and stamped; the page working under a base path; the model in a SharedWorker; and the 425 page tests, which drive the page as a user does and stay valid whatever is chosen.

* **A. As it is.** No cost now. The globals and the hand-kept places grow with every feature
* **B. Native ES modules, no build.** `<script type="module">` and `import`, which every browser the page supports has. Each file says what it needs, and the global scope is gone. One thing must be got right. A module is known by its address, so `app.js?v=1` and `./app.js` would be two copies with two `session`s, and stamping each import inside a file makes stamps depend on each other, round in circles where files import each other. An import map in the page, `{"imports": {"app": "app.js?v=3f9c…"}}`, stamped as the page is, solves both: files import `"app"`, and the server writes the map. It is an inline script, so the policy names its hash, which the server works out as it writes it. The model can stay a classic script
* **C. Preact with `htm`, vendored, no build.** Preact (MIT, about 4.5 kB gzipped) draws by comparing what it is given with what it drew, so elements are kept. `htm` (about 1 kB) gives it templates from tagged strings, with no build step and no `eval`, so the policy holds. `h(tag, props, ...children)` is almost `el`, so a screen can move by hand, one at a time, each drawn into its own element. What does not move mechanically is code which changes elements after making them: 93 `addEventListener`, 93 `querySelector`, and appends after the fact. Costs: a file of someone else's code kept in the repository, by hash, with its licence; a test which allows the vendored file's own `innerHTML` (for `dangerouslySetInnerHTML`, which the page's own files would be held never to use); and two ways of drawing while it moves
* **D. Lit.** Web components with templates in tagged strings, also without a build. It mixes well with code as it is, but every screen's `el` calls become templates: more rewriting than C for the same gain
* **E. A framework with a build step** (Svelte, Solid, React with Vite). Each needs npm and its packages in the build, a second toolchain beside Cargo in the Dockerfile, and audit of a supply chain the server does not have. It gains nothing over C that the page needs
* **Not possible**: Vue's templates compiled in the browser, petite-vue, and Alpine but for its CSP build, as each makes functions from text, which the policy forbids. Alpine's CSP build allows only simple expressions, and suits pages with a little behaviour, not 32,000 lines of it

## What to do

1. **ES modules now** (B). Done on 2026-11-30: `main.js` is the entry, `model.js` the one classic script, and the server writes the import map. It is the backlog's own item ("The page's files share globals"), it is needed by every other step, and it changes no behaviour. The server writes an import map with its hash in the policy. Each file imports what it uses, and `session`, `render` and the like are exported from the file which owns them
2. **Reading again.** Done on 2026-11-30, in the window rather than the model, as PAGE.md keeps what the server said only while it is asked for: each part of a screen registers how it reads itself again, and is read as its window is come back to, as its world's stream comes back, and as a notice says `behind` (see Reading again in docs/page/module.md). As first proposed: Reads kept by what they read, read again on a notice of their kind, on `visibilitychange` and focus, and on reconnecting. `refresh` becomes a list of what a screen shows. This closes most of "The page and the server in step" and "A page which stays true" in BACKLOG.md, whatever draws the page
3. **Then try C on one screen**: the player's play screen, which `keepingPlace` serves. Keep it if, with its tests passing, it takes away `keepingPlace` and the bugs of its kind, and is no longer than what it replaces. If it does, move the sheet, the picker and the workshop's forms next, as they keep focus by hand; leave the map as it is
4. **Not E**, unless the page's needs change: a public site, or many authors, where a build's type checking repays its cost

Look again at the end of step 3, or if a new screen needs its place kept by hand.

## The trial of Preact

Step 3 was tried on 2026-11-30, on the branch `preact-trial`: the player's first window drawn by Preact 11.2.0, vendored as published (12 kB, 5 kB gzipped, MIT), with no build step. All 428 page tests pass on it.

What it showed:

* **It fits the page as it is.** No build step, no change to the security policy, as Preact makes no function from text, and one file imported by its plain name through the import map. `h(tag, props, ...children)` takes what `el` takes, and Preact sets `className` and `onclick` as `el` does, so most of a helper moves by changing `el` to `h`
* **It keeps the player's place by itself.** The player's first window no longer has `keepingPlace`: what they type of their own dice, the field they are in, and what they had chosen stay as notices come, as Preact keeps the elements. A log following its newest line is the one thing put right by hand, in seven lines
* **What changes an element after making it does not move by itself.** `classList`, `setAttribute`, `dataset`, `append`, `addEventListener`, and a closure keeping the element it made, each became a prop: about a dozen places in this part of the page. The map's `pointable` needed a twin, `pointing`, which gives props
* **Two ways of drawing meet at every helper both use.** A helper which describes, called by one which makes elements, breaks it, and the reverse too: the tests found four, the GM's sound panel, the sheet's Why button, the sheet in a window of its own, and a status line's End button. While both ways are on the page, each is a place where it can break, and `nodes` and `Dom` are written at each
* **Lists need keys.** Preact keeps an element by its place among its siblings unless it is keyed. A button found as "Kindle" was given another action's label and handler as the list changed under the test's click, and took that action. Keyed by what they do, actions, turn slots and modifiers are kept as themselves. Drawing everything again, as the page does now, cannot take the wrong action, but loses a click which lands as the list is replaced
* **It is longer, not shorter, while half done.** The page's own code is 135 lines longer, with `vdom.js` 46 more. `keepingPlace` stays, for the GM's screen, a player's window of its own and the sheet, and so do the ten other ways of keeping focus. Those go only when the GM's screen (`windows.js`, `panels.js`, `fights.js`, `statuses.js`, `entities.js`), the sheet (`sheet.js`), the picker and the workshop's forms are drawn by Preact too

By the test set in step 3, to keep it if it takes away `keepingPlace` and the bugs of its kind and is no longer than what it replaces, the trial alone does not pass: it takes `keepingPlace` from one screen of four, and is longer. Whether to go on is whether to convert the GM's screen and the sheet, which is where it would pass.

**Adopted** on 2026-11-30: the trial is merged, and the GM's screen and the sheet are next (see Drawing with Preact in docs/page/module.md).
