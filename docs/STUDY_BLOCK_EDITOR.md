# A study: a block editor for a scenario's HCL

**Status: a prototype is built, and every kind of block has its shape.** This is the feasibility study the backlog asked for, a block editor for a scenario's HCL. It answered its questions with a prototype on one kind, a `rule`, with its `on`, `when` and effects, and ends with a recommendation; the first step of that, a shape for every kind of block, is done (see Every kind of block).

The question: whether a designer who does not write HCL can make the rest of a scenario, its rules, statuses and procedures, by snapping blocks together, in the manner of Scratch or Blockly, while the text stays the source (see Decisions 2 and 10 in MVP44.md).

**The answer: yes, build it in part.** Blocks for rules, statuses, procedures and their effects are worth building. Blocks for whole expressions are not. The cost is not in drawing blocks. It is in declaring the shape of each kind of block once, so the loader and the blocks read the same thing.

# What was built

* **Shapes, declared once**: `crates/charming-rpg-dsl/src/shapes/` declares the shape of every kind of block the language has, in a file to each part of it, as the loader is (see Every kind of block). A shape says each attribute's key, what its expression gives (an event, a condition, a number, an entity and so on), whether it is needed, where it may be (a rule's `of` only in a `status`), the blocks it may hold and the shape each takes, choices such as "`on` or `becomes`, not both", and how it reads as a sentence
* **The loader reads by them**: `Reader::shaped` (`crates/charming-rpg-dsl/src/load/reader.rs`) takes a block's shape. A key the loader reads which the shape does not declare fails a `debug_assert`, so every test, and `scripts/check-content.sh` over all the content, a game system published apart included, checks the loader and the shapes agree. "Did you mean" now offers only what belongs where the block is: a status's rule is no longer offered `becomes`, which it cannot have
* **Tests both ways**: in a debug build the loader records what each shaped block asks for, and `crates/charming-rpg-dsl/tests/shapes.rs` loads every game system and scenario in `content/`, `web-tests/content/` and a game system published apart, with fixtures in `tests/shape_fixtures/` for what no content has, and holds every shape to it: each is met, offers exactly what the loader takes where it is, and has an id of its own. A shape which offers a key the loader does not take, or a key the loader takes which its shape leaves out, fails it. The first shapes' own tests also write every field, and leave out each needed one
* **What the graph knows, served beside them**: `GET /api/v1/designs/{id}/blocks` (see Blocks in docs/API.md) gives the shapes, the events a rule can hear, the attributes, statuses and definitions a block can name, and for each of the design's own blocks, each wire into or out of it, from the design's graph (`Graph::touching` and `Graph::events` in `crates/charming-rpg-dsl/src/graph/mod.rs`)
* **Blocks in the workshop**: `crates/charming-rpg-server/web/blocks.js`, a third view of a file beside Text and Structure: View, Text and blocks, or Blocks. Each rule is a block with a hat, its fields as sockets, its `let`s, and its effects stacked in its mouth, as a C block holds them. Each effect is a block of its own. A status frames its own rules. Any other block with a shape is drawn by it, with the blocks it holds by theirs: an encounter, with each creature a block of its own, added by its name and moved as effects are. Everything else in the file is a block of its text, highlighted as the graph shows it, with Change it in the text
* `web-tests/tests/blocks.spec.js` changes Morning Bonk's rule as blocks, adds an `emit` from its shape, fills what it needs, sees a misfit, moves the effect by the keyboard, sees the blocks follow the text, and takes the effect out; and changes Duel Night's prepared encounter, adding a creature by its name, giving it the definition its shape asks for, and moving it

* **The look of Scratch**: each block reads as a sentence, from its shape's `say`, e.g. `change {attribute} by {by}`, so a block reads "change (self.LIF) by (-1)", with its sockets inline. A rule is a hat over a mouth which holds its effects; an encounter holds its creatures the same way; stacked blocks touch, each notched at its top with a tab at its foot. The colours are the graph's hues made strong enough for white words, each at least 4.6 to 1 (`--kind-rule-strong` and the rest). A comment above a block is a yellow note stuck beside it. A field's ⋯ adds what else a block may say, and emptying an optional socket takes it out, so a block has no × on each field; a stacked block's tools show on hover and with the focus, and Delete takes it out

![A rule as blocks](design/blocks-rule.png)

![An encounter as blocks](design/blocks-encounter.png)

# The questions

## 1. What blocks are made from

**Derived from the language, but the language had nothing to derive them from.** The loader knew each block's shape only as code: a `Reader` asked for one key at a time, with rules such as "`on` or `becomes`, not both" written as `if`s around it. The checker's types (`Shape` in `check/shapes.rs`) say what an expression gives, but are private to the checker, and say nothing of a block's keys.

So the first step was a declared shape, which the loader reads by. It is a small change to the loader (a reader is given its shape; nothing else moves), and it pays for itself: the loader's "did you mean" improved, and the shapes are tested against the loader rather than kept in step by hand.

What a shape does not yet hold:
* **Rules the loader still writes as code**, e.g. `set` takes `attribute` and `value`, or `entity` and a `values` block. The shape says this as a choice of `attribute` or `values`, and `value` as optional, which is looser than the loader. The loader stays the judge; the blocks only offer
* **What an expression gives, from the checker**: a shape says a socket takes a condition, by hand. The checker works out what an expression actually gives, and could say so at the socket, if its `Shape` were made public and served

**Cost to finish**: done. The loader reads blocks in 104 places, now all through their shapes but for procedure calls, whose shape is the procedure's parameters, which only the loaded game knows, so they are to come from the design's graph, not from `shapes/`. The prototype shaped four kinds by hand, and the rest were shaped part by part, each held by the same test, with no change to the page beyond drawing any shape (see Every kind of block).

## 2. The text stays the source

**It does, at no cost.** Every change a block makes is one of the Structure view's edits (`set_value`, `add_attribute`, `add_block`, `move`, `remove`), made by the workshop's module, so comments and layout are kept, undo goes through one history, and the blocks follow the text as the structure does. No new edit was needed.

What blocks cannot show is a block of its text, as the study proposed. An attribute a shape does not declare is kept and shown, with "takes no `x` here", so nothing written by hand is lost from view.

## 3. Expressions as blocks

**Not as trees of blocks: as text in sockets shaped by what they give.** A fifth edition game rule's condition is often `trigger.roll.total >= self.DC && contains(trigger.target.TAGS, "undead")`. As blocks, that is seven, two deep, wider than the page, and slower to read than the line. Scratch's own users meet this at about two levels deep.

So expressions stay text, in sockets which:
* **Are shaped by what they take**: a condition pointed, a number round, text square, an event or status rounded at one end, as Scratch's are
* **Offer what can go there**: an event's socket lists the engine's events and the game's; an attribute's, each of the game's as `self.X`; a status's, the game's statuses; an entity's, `self`, `trigger.target`, `trigger.source` and `each`
* **Say at once what cannot fit**, from the text alone: a number or text where a condition goes, text where an attribute goes, plain words where any value goes ("Text goes in quotes, e.g. "A pit opens""). Each is said under its block, so it names the field and the block it is about, e.g. "event of effect emit of rule bonk: An event, by its name goes here, by its name, not text". Plain words are told, not quoted for the author, as one word may be meant as a name; an edit with them is refused, saying the same. The check of the whole design, on keeping, says the rest at the block which made it, e.g. "`when` must be true or false, but this is text"
* **Write a name as the language reads it**: a field which is one of a few names lists them, and says whether they are bare, e.g. `type = number`, or text, e.g. `grid = "square"`; a socket for text shows one without its quotes and writes it with them, so a name chosen from its list is one the language takes

The next step for expressions is the checker's own types at the socket (see 1), not blocks for operators.

## 4. Library or our own

**Our own.** The blocks are the structure the module already reads, laid out as nested HTML in the page's own manner, with no drawing library, no layout engine and no second model of the content. `blocks.js` is 576 lines, and adds no third-party code to a page which has none. Blockly would bring its own workspace model to keep in step with the HCL, which is the drift Decision 2 of MVP44 rules out, and would need wrapping to keep comments and layout.

## 5. Mistakes at their block

**They are, from the same check.** The workshop's check gives each error a file and line; the blocks put it under the innermost block whose lines hold it. A needed field which is missing is drawn as an empty socket marked needed; a choice not made says so ("It needs `on` or `becomes`").

## 6. Scale and reach

* **Size**: the blocks draw one file, and only its rules as blocks. Morning Bonk's file draws at once. A fifth edition game file of 2,000 lines would draw every rule's blocks on each read of the text; one rule at a time, from a list, is the way to keep that quick
* **The keyboard**: everything is a field, a button or a menu, in reading order. A block's head takes the focus, and Alt+↑ and Alt+↓ move it, as its buttons do. There is no drag and drop of blocks, which is where block editors usually fail the keyboard and the screen reader; a list's items are dragged by their grips as well as moved by Alt+← and Alt+→, to the same text and focus. Every block and socket is named for a screen reader, e.g. "when of effect emit of rule rabbit_bonked"
* **A phone**: a field's key goes above its socket, so a rule reads down the page. It is usable for a change to a value; making a rule there is slow

## 7. Where it lives

**A view of a file, for now.** The study recommended the editor's form for kinds the forms cannot show, e.g. opening rule `bones_rise` from the editor's list of blocks only in the text. That list is not built (see The text and the structure in MVP44.md), so the prototype is a third view of a file, beside Text and Structure. Opening a rule as blocks from the editor, and from its node in the graph, waits for them.

# What the graph gives the blocks

The graph (see D. The graph in MVP44.md) and the blocks are two views of one analysis, and share more than was expected:

* **What a block touches**: each wire of the design's graph records the line which wrote it. `Graph::touching` gives a block's wires, and the blocks draw them as chips: a rule "hears bonked", an effect "changes LIF", a creature "makes goblin". A wire's line is the effect's, not its attribute's, so a chip is on the effect, which is where it reads best. An encounter's wires were all at its own line, so the graph now writes each `makes` at the creature which makes it. A creature moved in from the scenario has no chip, as the graph has no node for a scenario's entities
* **What a socket offers**: the graph's event, attribute and status nodes are the pick lists, with no second walk of the content
* **The colours**: a block takes the colour of the graph's node for what it is or changes: a rule the graph's rule, a status effect the status's, a change the attribute's. The colours are now shared custom properties (`--kind-rule` and the rest in `style/00-colours-and-controls.css`), so the two cannot drift
* **The text of what has no shape**: drawn by the graph's own highlighting (`GraphView.highlight`, now exported)
* **A design with mistakes**: the design's graph falls back to its game system's alone while the design does not load, so its rules would lose what they touch just as a designer is mending them. The blocks keep what they last knew until it loads again

Not yet shared, and worth doing:
* **From a node to its blocks**: the graph's node for a rule opening it as blocks, and a chip opening its node in the graph (step 12 of MVP44)
* **One layout of nodes**: the graph lays out in Rust and draws in SVG; the blocks need none, being nested. Nothing more to share there
* **Procedure calls**: a call's shape is its procedure's parameters, which the graph's procedure node could carry, so `deal` and `save` become shaped blocks without a line in `shapes.rs`

# Every kind of block

Every kind of block the language has, all 37 kinds a file may hold at its top and what each holds, about 150 shapes in all, is declared in `crates/charming-rpg-dsl/src/shapes/`, a file to each part of the language: `behaviour.rs` (rules, actions, commands, asks, watchers, reactions, functions, procedures, inputs, abilities), `effects.rs` (every built-in effect, and a parameter), `system.rs` (the system, entity types and their attributes, definitions, events, tables, making characters), `rolls.rs` and `statuses.rs`, `maps.rs` (maps and all they hold, space, tokens), `scenario.rs` (the scenario, entities, encounters, endings), `sheets.rs` (panels, views, sheets and all their parts) and `themes.rs`.

Each shape has an `id`, e.g. `rule`, `effect.walk` or `entity_type.attribute`, and says whether it may be at the top of a file; a child names the shape it takes, so one type of block may be different things in different blocks, e.g. a status's own `roll_modifier`, which has no `applies_to`, or a sheet's `group` beside a roll's. The workshop's blocks find a block's shape through its parent's, so they draw every kind: lets and effects stacked in any block which holds them, as a rule's are, a status's own rules as rules, and a block of attributes of any name, such as an entity, with each of its own and a way to add another. A long file, of more than twelve blocks, is in tabs by what each block is, an entity by its sort as its colour is (Characters, Monsters, Items), any other by its type (Rules, Encounters, Maps), each with how many, with Find by name or id among a tab's; and what a tab shows is drawn folded, each block to one line until it is opened, if it is still more than twelve. An entity whose `location` is another entity of the same file is drawn inside that entity's block, stacked in its mouth as an encounter's creatures are, each tagged with the `holder` it is held by, e.g. Brannoc's block holding "Classes · Fighter" and "Main hand · Longsword plus 1", so a fifth edition scenario's characters fold to "Brannoc, character: brannoc, and 14 things"; it is drawn there whatever the tab or find, and at the top, marked "In Brannoc's main hand", only where its holder is not drawn, e.g. among Items. It stays where it is written in the text: changing its `location` in its block moves it. A block with no name is titled, folded, by what it is made from, e.g. "Fighter, class: brannoc_class".

What a shape cannot say yet, found as they were written, each said in the field's help where it matters, and the loader still the judge:
* **A field needed, or allowed, by another's value**, e.g. a map's `columns` only for a square grid, a step's `min` only for an `assign`, a trigger's `where` by its `on`, `targets` only with a `recover`'s `recovery`: `Place` says only by the parent block
* **"Neither, or one, but not both"**, e.g. a roll's `outcome` and `succeeds`, or `draw`'s `count` and `until`: a choice says at least one
* **What a value is beyond the kinds a socket knows**: an encounter, a roll, a recovery, a seat, a container, an ability, a table or an attribute's type are `any` for now; true or false is `condition`
* **An old form the loader refuses with a message**, e.g. a roll's `terms` block, is in its shape, as the loader asks for it, so the blocks offer it
* **Procedure calls** have no shape (see What the graph gives the blocks)

# What works, and what does not

Works:
* A rule made, changed, reordered and taken apart without typing HCL, and the text the same as hand-written, comments and all
* The loader and the blocks agree, tested, and the loader is the better for it
* What a rule does is said beside it, from the graph

Does not, yet:
* **A new effect starts empty**, its needed fields shown as sockets to fill. Until they are, the design has an error. Adding an effect with its needed fields at once needs an edit which adds a block with attributes, a small change to `structure.rs`
* **Sockets do not know the checker's types**, only the shape's (see 3)
* **Procedure calls are their attributes**, with no shape (see What the graph gives the blocks)
* **What a shape cannot say yet** (see Every kind of block)
* **A file is drawn whole**, which will be slow for a fifth edition game's largest (see 6)
* **Long text was one line**: prose, such as an encounter's `notes` or `read_aloud`, grows to what it holds in the blocks, and opens in a window. The Editor's forms (a value whose shape's `value` is `prose`) and the Structure view open the same window, by a ⤢ beside the field, so a GM writing an encounter's read-aloud meets the same box wherever it is written. So does the Editor's form for a thing of the design's own, for any field it draws as a box for long text (a `description`, and text with `${...}` worked out in it, which the window shows as the language writes it), as no shape says what a game's own column or attribute is (`prosewindow.js`, `web-tests/tests/prose-window.spec.js`)
* **Lists of names and entities** are said in their block's sentence by names, "Ren and Sam" (each entity's `name` where it has one, joined as the page joins words elsewhere, "A, B and C"), and a row of sockets once focused or changed (the sockets stay in the row, out of sight but reached by the keyboard, and shown by focus), each with its × and a +, moved by Alt+← and Alt+→ or dragged by its grip (`⋮⋮`): the text is written as the keyboard's move writes it, and the focus stays on the item moved. A list written over several lines, `[`, an item to a line and `]`, is written back as it was laid out, one to a line, with the indent of the first item and a comma after the last where it had one, as `charming-rpg fmt` keeps it. An entity is offered from every file of the design, not the open file's alone (`web-tests/tests/blocks-lists.spec.js`)

# Recommendation

**Build in part**, as an MVP of its own, after MVP44's editor:

1. ~~**Shapes for every kind of block**~~: done (see Every kind of block). Next, the shape's choices and needs checked by the reader itself, so the loader's `if`s become data where they can, and what a shape cannot say yet said
2. **Procedure calls shaped from the graph**: a procedure's parameters as a call's fields
3. **The checker's types at the socket**: `check::shapes::Shape` served for each expression of a block, so a socket says "this gives a number, and a condition goes here" as it is written, from the design as kept
4. **Effects added whole**: an edit which adds a block with its attributes, so a new effect has its needed fields
5. **Where it lives**: from the editor's list of blocks only in the text, and from the graph's node, one block at a time
6. **Into the reference**: PAGE.md, DSL.md (shapes) and docs/API.md, and the tutorial's chapter on the workshop making Whiskers' rule as blocks

Not to build: blocks for expressions, drag and drop, or a library.

## Language limits check

Blocks add nothing to the language. A shape declares what a block kind already is, and changes nothing a block may say: the loader takes the same content, with the same errors, but for "did you mean", which now offers only what belongs where a block is. It strengthens limit 7: a concept's declared form is now data the engine, the checker and the page each read, not code in the loader alone.
