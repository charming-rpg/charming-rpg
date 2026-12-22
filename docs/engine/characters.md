# Characters

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A character's life in Charming: it is made by choices, in a user's library, with no GM; it is brought to a seat in a world; it is edited in play, as its player revisits a choice; and it gains levels. Throughout, a character made by choices is its **choices**, and everything else is worked out from them, so the same code makes a character, edits one, and levels one. Libraries, and offering a character to a seat, are in Users and their libraries in docs/server/users.md; the page's side is Making a character in PAGE.md.

## Creation

A signed-in user can make a character for any game system with a `choice_process` (see Choice processes in docs/dsl/choice-processes.md), with no help from a GM, and find it in their library, ready to bring to a seat. The page knows no game: everything it shows comes from the game system, through the server, and the server decides. The page has no rules of its own, what it shows ahead of time comes from the engine's own code, and a finished character is known to have followed them.

* **In the library, before any world.** A character comes to a world by an offer from that world's list of seats, as any library character does (see Library characters in seats in docs/engine/characters.md). A GM still accepts each offer, and sees whether the character was checked
* **A process is steps of five kinds**: `text`, `choose`, `assign`, `roll` and `picture` (see Kinds of step in PAGE.md). A new kind is a change to the page, so `charming-rpg check` refuses any other
* **The last step is the engine's**, Review, so every process has one, and a game cannot forget it (see Review and finishing)
* **The name comes from the game's own `text` step**, so a game can ask for more, or something else. A process with no required step giving the character a name is an error, as the library needs one
* **A finished character cannot be changed by the wizard.** It can be edited (see Editing a character in play), and `PUT /api/v1/characters/{id}` makes it Not checked
* **The hand-made way in** stays for clients and tests: `POST /api/v1/characters` adds a character which is Not checked. The page has no form for it
* **Rolls can be fished for**: throwing a draft away and starting again is allowed, as a library has no GM. A GM can refuse an offer
* **A generation method chosen by the GM**, such as point buy or rolling, is a `choose` step, with `when` on what follows
* **A picture on an option and on a sheet's value.** An option of a `choose` step whose options are definitions has `image`, its definition's own (see Definitions in docs/dsl/definitions.md), and a sheet's cell, of a `row` or a `stat`, whose value is an entity made from a definition with an `image` has it too (`Cell`'s `image`): a file in the game system's `art` folder, left out where there is none. The engine draws nothing; the page does (see Making a character in PAGE.md)
* **An option drawn by its game's card.** Each option of a `choose` step whose options are definitions has `card`, a form model, where the sheet of its type has a `card` form: the form is drawn in the place `"option"` of the definition, which is read as an entity made from it would be (see A form of a definition in DSL.md). An option whose type has no sheet or no `card` has none, and is shown from its short help. The cards are made for the page of options asked for (at most 24) and not for the whole step: they are drawn in one world, with one entity made from each definition, which the form's `subject` reads through, and one reading of it. A fifth edition game's spell step, 24 cards of three parts, took about 2 ms more than its 8.5 ms a page, and the page's answer grew from 17 KB to 43 KB (a release build, measured on 2026-12-02). The card changes how an option is said, never whether it is offered, its cost or its reasons The GM's pickers of definitions, Give an item, Add to the world and an ending's rewards, draw the same card for the definition pointed at or chosen, so the GM reads what an item does before giving it: `option_card` makes it alone, as `definition_card` makes the workshop's, and gives none for a type with no `card` (see Definitions drawn as options in docs/API.md).

## A character's portrait

A character's portrait is its own: asked for as it is made, kept with it in a library, brought into a world's seat as the seat's portrait and taken back with it (the user, 2026-12-15).

* **A `picture` step asks for it** (see Choice processes in docs/dsl/choice-processes.md). Its answer is `Choice::Picture`, the id of one of the player's own library pictures, or of one of the game system's own which the step offers (below), put to the engine as `Request::Picture`, with `asset` left out for later. The engine knows a library picture by its id alone, as it knows a world's by its number: whether it is the player's, and a picture, the server checks as the choice is made and again as the character is finished. It is always optional, writes no attribute, reads in no expression, and is no problem to finish without. `Finished` has `portrait`, the id its step chose, if the step is in the draft now
* **The game's own pictures** (`of` and `art` of the step, see Choice processes in docs/dsl/choice-processes.md): the step's view has `offered`, each a `PictureOffer` with `id`, `image` and `label`, worked out as the draft is now (the pictures of what `of` names, then the `art` files, each once). The id is `art:` and the file's name, which no library picture's id can be (those are random hex). The engine refuses an `art:` id the step does not offer, and finishing keeps one only while it is still offered, so a class put back leaves the portrait off, and the view shows none chosen. Such a portrait is a reference, not a file: it costs the player no room in their library and needs none of their files, so a newcomer in no world, who may keep none, may choose it (see Limits for those signed in in docs/server/api-server.md). It is stored as that string wherever a library picture's id would be: the draft's choice, the library character's `portrait`, `Finished`'s `portrait`
* **It is the character's, not its choices'**: a library keeps the choices a character was made from without the picture (`Draft::without_pictures`), as an id of one library's means nothing in another, and keeps the portrait beside them, `portrait` of the library character. So making a character again from its choices, an archive's check of it and a design's `choices` (which cannot answer a `picture` step) never meet it. An archive carries none
* **An edit does not change it**: its `picture` step is fixed, as one with `revisit = "never"` is, since an edit changes what the rules read. The portrait is changed from the library character's card, or in a world, where it is the world's own (below)
* **Into a seat**: a library character with a portrait is seated as before, and its picture comes into the world as the world's own copy (see Assets in a world in docs/server/api-server.md), the seat's portrait, with no entry of its own on the Timeline: the one which says the character takes the seat covers it, as the character's name and values are. A copy of the same library picture which the world already has is reused. One the library has lost, or which the world has no room for, is left out, never a reason for the character not to be seated. A library character with none leaves the seat with none, as the seat's own character's portrait is not the new one's. `seat_library_character` is given the number of the world's picture and its label
* **Back to the library**: `returned_character` has `portrait`, the number of the world's picture which is the seat's portrait, whoever chose it, its player or the GM: what the world last said is what the character remembers, so Portrait... in a world still works, and its choice is kept. The server finds the library's picture for it: the one it came from, or one of the library's with the same file, or a new one of the world's copy (as a portrait the GM set, or one whose library copy was removed, has none), if the library has room, and keeps what the character had if it has not. A character with none in the world comes back with none
* **Not while in a world**: a library character's portrait, like its other values, is not changed from the library while it is in a world

Not built:
* A portrait for a game system's ready-made characters and a scenario's party, which are made by `choices` from no library
* GM approval as a flow of its own, returning a character with comments; an offer stands in for it, and can be sent back with a reason (see Sending back what a player brings). A GM can change a character once seated (see GM edits in docs/engine/gm.md)
* Starting equipment packages, beyond a `choose` of a definition which holds others, or a step with `all`
* Steps which repeat, and lifepaths such as a career-term game's
* Templates and quick NPCs
* A sheet to play from on paper, with empty boxes to fill in. Printing a sheet, and saving it as a PDF, is built (see Printing a sheet in PAGE.md)
* Creation in the TTY, or in `charming-rpg remote`. The API is enough to build one
* A scenario or Content Layer changing one key of a step (they replace whole blocks, or add a `character_rule`: see Fitting a scenario)

## Drafts

A Draft Character (see Draft Characters in docs/features/characters.md) is a **list of choices**, and everything else is worked out from them. So there is no stored sheet to go stale, nothing to refund, and a new version of a game system simply gives a new result.

* A draft has an id, its user, its game system and version, the choices, the rolls, the steps reached, a revision number, and when it was made and changed
* Drafts are kept in PostgreSQL with the library (see Users and their libraries in docs/server/users.md). Only the owner can reach one; anyone else gets `404`
* **Rolls come from the draft's own seeded generator**, with a fixed algorithm (see Determinism in AGENTS.md). The seed comes from the operating system as the draft is made, as a draft is not yet part of any world, and is kept in the draft, with the generator's state, so replacing a choice cannot change what the dice would have said. The browser is never sent the seed or the generator
* **A roll is made once.** It is not made again by going back, changing a choice, reloading or a second tab. A game system may allow `rerolls`, each logged. If a later change alters a roll's dice, the old result stays, the step needs attention, and the player keeps the result or takes one more roll, and must say which before finishing. That is the only way to get another
* **A draft's log** is append-only: each roll with its dice, and each reroll. It stays with the finished character, so a roll can be audited (see The Timeline is complete in AGENTS.md)
* A draft's rules do not run, it emits no events and takes no part in a tick
* **Revisions**: each change names the revision it was made from. A change from an old revision is refused, so two tabs on one draft cannot both change it
* **A new version of the game system**: a draft begun under an older one opens under the new version, and says so. Choices which no longer exist need attention, as any other problem. A draft whose game system has left the server stays, listed, and cannot be opened
* Up to 20 drafts for a user, not counting a design's, which are limited to 10 for each design (see For a design in PAGE.md), kept by the store as each is started, so two at once cannot both pass. A draft unchanged for a year is cleared as the server starts, but for an edit waiting for the GM (see Clearing in docs/server/users.md)

## Working out a draft

* **A draft is worked out as a character in no world**, with its derived attributes, costs and conditions. The evaluator reads a `World`, so a draft is a short-lived `World` holding that one character and its items, never stored. This is one piece of code, in `crates/charming-rpg-engine/src/draft/`, which needs no storage or clock, and both the server and the browser's module use it, so they cannot differ (see The page and the module in PAGE.md)
* **A game system alone**: `load_system` loads and checks one without a scenario, which is all a draft needs
* **Making a character from a draft** applies the choices to a new entity, and makes its items from their definitions
* **Rolls outside a world** use the world's generator and roll records, and no Timeline
* **A library character brings its items to a seat**, and takes back those it still has
* **Modifiers do not simply add up**, so the module holds the expressions, not a list of bonuses. In Dicey alone, a weapon changes Attack bonus by which attribute it swings on, Fencing gives a point at rank 2 but advantage at rank 3, Tumbling needs Prowling, and every price depends on Haggling

## Options judged

A step taking `all`, a step's `default`, and the groups a step's options are filtered by, judge each option the step offers, as `this.option`, before any is taken (see Choice processes in docs/dsl/choice-processes.md).

* **Each option is a stand-in**: an entity made from its definition, apart from any world, so its values are its definition's and its type's, and none reads the character. The draft's world finds it by its id, as `this.option`, but it is no part of that world: no selection lists it, it holds nothing and nothing holds it, and it has no abilities. What is taken is then made for the character as any choice is, in its world
* **They are made once while a draft is worked out**, for each type a step chooses from, and kept until it is (`stand_ins` in `crates/charming-rpg-engine/src/draft/work.rs`), so a preview of a step's options makes them once for them all: they were made for each step which offers them, in a copy of the draft's world, every time the draft was worked out. A fifth edition game's 27 spells, previewed after a choice, worked the draft out 28 times, each making its 503 weapons twice, for Weapon's `default` and Kit weapons, and its 109 armours twice: 275 ms in a release build, and 489 ms in the browser's module, almost all of it the kit. Made once, it took 115 ms, the same previews to the byte; with a fifth edition game's steps choosing from the weapons and armour of its tables alone (`plain_weapon` and `plain_armour`, of 40 and 12), not each magic one too, 38 ms, and about 110 ms in the browser's module, now in a worker of its own (see Sheets in the module in PAGE.md)
* The options a step lists for the page, and their cards, are still made in a world of their own, as they are a page of them, not all (see An option drawn by its game's card)

## Steps which come and go

A step can apply only while its `when` holds, e.g. "choose a Fighting Style" only for Fighters.

* A step which stops applying leaves the list, and its choices are taken off, as any choice a change leaves impossible is (see Changing your mind)
* A step which starts to apply appears in its place, needing attention if it is required, and the page says so, "Fighting Style, added by your choice", with a note that a choice made brought it in

## Changing your mind

* Any reached step can be opened and changed. Later choices are kept, but for those the change leaves impossible
* **A change which leaves a later choice impossible takes it off, and asks first.** Impossible means its step no longer applies, its option can no longer be chosen, or a value given there no longer meets what it needs, e.g. a lineage of the old species, or Haggling once Charm is too low for it. Before the change is made, the player is told what it would take off, "This takes off Drow (Lineage), as they could no longer be chosen.", and goes on or keeps things as they were. Kept, nothing changes. Changed, they are taken off, the player is told which, and their steps ask again. Taking one off can make another impossible, and so on: all are listed together. A fixed step's choice is never taken off
* `draft::choose` takes them off and says which, and `draft::takes_off` says what would go without changing anything. The API answers such a choice with `409` and `takes_off`, until it is sent again with `"confirm": true` (see Drafts in docs/API.md)
* **A step's `default` is never taken off**, as it is not stored: it is worked out again from the draft, so a kit's shield given back with the kit leaves the arm with no question, and another kit's is there instead (see Choice processes in docs/dsl/choice-processes.md). What the player chose, even none, is kept and checked as any choice is
* A step which learns or readies what another step learnt, or gains a level, is left to its problems: what the change breaks there stays chosen, and is listed until it is put right
* **Writing a character as its `choices` writes only the steps which apply to it**, at creation and in each level, so a draft which still holds a step's choices after a change of class, as the line above leaves them, is written without them, and `charming-rpg check` does not refuse a step which does not apply (a monk made in the Party after a wizard)
* **Budgets**: a step cannot overspend what it spends itself, so `+` is disabled at the limit. Any other change can, e.g. lowering Wits after buying skills, and the overspent budget is then a problem like any other, marked with what caused it
* Review lists every problem as a link to its step, in the game's words: "Maul needs Brawn 3", "2 skill points overspent"

## Characters made before the rules changed

A character's choices were made from the options there were. When a world's rules then change, as its Content Layers do (see Changed in play in docs/dsl/content-layers.md), or a library character is brought to a world with other rules, what it chose is not touched: **nothing a player chose is taken silently**. `draft::reaching` sets the character's choices beside the rules as they were and as they are, step by step, whatever the game system, and says what reaches it:

* **A new option**, one of a step's options which the game did not have (`added`) or which the character could not take and now can (`opened`), and not already chosen. "The house rules add Sylvan: you may choose it under Languages." The character keeps what it chose, and takes it up by editing the step (see Changing your mind), held to the step's count: where the character has all the step allows, the line says "taking it gives up another", unless the rules also allow more
* **A step's count** (`min` or `max`) which changed: said with how many the character has. One now past the most allowed is a problem the character keeps, as any change leaves one (see Changing your mind), "Only 1 can be chosen now: take 1 off", and is put right when the step is next edited
* **A step it never answered**, which the rules bring in, or whose `when` now holds: "Oath: The house rules give you a new choice, which you have not made." It is a problem of the character until answered, as in any draft
* **A choice the rules no longer allow**, an option removed, or its `where` or `require` no longer true of it, or a budget overspent or left unspent: kept, and said in the draft's own words, "Elvish cannot be chosen now", "2 points still to spend"; an option the rules took away is named as its player knew it, "Elvish is no longer in this game", not by its key. A step which no longer applies keeps what it chose in play
* **A step with `revisit = "never"`** is the GM's to change, as in any edit, and the line says so
* **A value worked out from the choices** follows, as a value still as the definitions gave it does (see Changed in play in docs/dsl/content-layers.md): where a class's Hit Die changes, a seated character's maximum hit points, if play has not changed them since its finish worked them out, go to what the finish gives under the new rules; one play has changed stays. It is listed in the report's `changed`

Nothing is stored for this: the engine works it out from the choices the world already keeps (see Where a character's choices live), the rules as the world has them, and the game the character was made by (its game system and layers, `Draft.layers`), so it holds for a character made before and for a library character brought in. A character which edits and finishes is then made by the new rules, and its player is no longer told of what it took, though one it did not take is still offered.

* **The GM is told before changing**: the preview of a change of house rules lists each seated character it reaches, `characters` in the report (see House rules in docs/API.md and The GM's house rules in docs/page/gm-screen.md)
* **The player is told as it happens**: a player in the world whose seated library character the change reaches is told in the Meanwhile line, "the house rules changed, and they reach Sable. Open Sheet to read how", from that check (`web-tests/tests/house-rules-reach.spec.js`); one whom it reaches in nothing hears "the house rules changed" alone
* **A game system updated since the character was made** is said by its versions, "The game's rules changed, from version 1 to 2.", first among the check's lines, from the `system_version` the character was made at against the version the server has now. Only the current version of a game system is kept, so what changed is not known and no step is named; a character with no version recorded says nothing, and any character stays takeable
* **The player is told**: a library character's player is told in its sheet, by the check of taking it back, `house_rules` (see People in docs/page/playing.md), with Edit beside it, which opens the draft under the new rules. A character the scenario wrote as its `choices` is told to the GM alone, in the preview
* **A step which cannot be worked out** under either rules is said in a line of its own for that character, and no other is lost

## Review and finishing

The last step is the engine's, not the game system's, so every process has one.

* The whole sheet, as the game system's view shows it, and as finishing leaves it (see The sheet in character creation in docs/engine/sheets.md)
* Every budget with anything unspent, saying what happens to it: it must be spent, is lost, or is carried over
* Every problem. **Finish** cannot be pressed until there are none, and says how many there are. The server refuses every problem the page shows, whatever a client sends
* **What was spent is worked out before `finish` changes anything.** So a score bought at 15 and raised to 17 by a race costs what 15 costs, not what 17 would
* **Finish** asks for nothing else, adds the character to the library, removes the draft, and shows the character in **Your characters**

## A finished character

A character made by choices carries, in the library:

* **`checked`**: the game system and version it was checked against, or `null`. A character made by choices has it. One made by `POST /api/v1/characters` does not, and `PUT` clears it, as anything could then be in it. A GM sees "Checked against Dicey 0.1.0" or "Not checked" on an offer
* **`items`**: which of the game system's definitions it holds, and in which slot or container. Only a game system's own definitions, so a scenario's custom items do not arise (see Content Layers in docs/dsl/content-layers.md). Coming to a seat makes those items. Taking the character back keeps those it still has
* **`entity_type`**: what the process creates, so a seat of another type says so, rather than leaving things out one by one
* **`choices` and the log**, kept for editing and advancement (see Editing a character in play and Advancement)
* **Open**: in the library, a character opens on its game system's sheet, to read. Nothing on it explains itself, is written or is taken, and opening it leaves no draft, as Edit would. A game system with no sheet says so

## Abilities chosen as a character is made

The language is in Choice processes in docs/dsl/choice-processes.md and Abilities in docs/dsl/abilities.md: a `choose` step whose `from` is an Ability Kind learns what is chosen, with a `source`, and a step with `ready` chooses which are readied first. This says what the engine does with them.

**In a draft**

* A draft has its abilities as a world has them: `abilities(self)` and `ready_abilities(self)` read them, in a step's `require`, in `finish`, and on the sheet, where `abilities` blocks list them
* **A draft readies them as a seat does**: in the order chosen, after any a step with `ready` chose, as far as each kind's `limit` allows. It is read on the character as `finish` leaves it, or as it is while it cannot be finished yet. So the sheet shows which spells start prepared. While a step with `ready` has fewer chosen than its `min`, nothing more of its kind is readied by order: only what is learnt ready, what was ready before, and what it has chosen so far, so the draft does not guess the player's choice, as four of a cleric's spells once looked prepared before any was
* **A draft has what its items grant**: something chosen into a slot grants its definition's `grants`, always ready, with it as their source, as in play. So a class's features show while the character is made, and a step's `require` can read them. They are not listed with the finished character's items: they come with what grants them
* **What a slot grants is granted once.** What is had already from the same source is not granted again, in a draft or in a world, so adding an entity to a draft, or a chapter adding its entities to a world, does not grant twice what a slot holds
* **The same ability from the same source cannot be chosen twice**, as a seat could not learn it twice. Another step's choice of it is unavailable, "You have Fire Bolt already, from Wizard.", and one chosen in both, as a new version of the game might leave it, is a problem to put right
* The same ability can be chosen in two steps with two sources, e.g. Fire Bolt as a wizard's cantrip and as a high elf's. They are two abilities, as two grants are (see Abilities in docs/engine/abilities.md)
* **A `forget` step takes away what the character has learnt**: in the draft the ability, and the entity it is, are gone from the step on, so the steps after it, the sheet, the finished character and the next level see the character without it, and a step after it counts how many were forgotten (`this.forgot`). The step's options are the abilities the draft had when it was reached, not those granted, judged as the entities they are, so its `where` can read `this.option.SPELL_LEVEL`. A step which learns after it cannot learn the same ability from the same source again, as that forgets nothing. The choice is stored as a `choose` step's is, the definitions forgotten, so a level replays and is revised and taken back as any; one the character no longer has, as an earlier step changed, is a problem: "Sleep is not one you have"
* A `ready` step's options are what the character has learnt of the kind. One chosen and no longer learnt, as an earlier step changed, is a problem: "Feather Fall is not one you have"

### A finished character's abilities

* **A finished character lists its abilities with its items**, so the library, the API, offers and edits carry them with no list of their own. An ability is **held by its kind**, e.g. `{"definition": "fire_bolt", "holder": "cantrip", "from": "class"}`
* `from` is the slot or container its source is held in, if it has one. In a container, `from_item` says which, by its definition, the first of it found. A source the character does not hold, e.g. a scroll used up, goes by its name alone, `from_name`. `used` is the uses spent, if any
* **Two are the same ability** if they differ only in `from_name` and `used`, which are its state, not which it is. So an edit sees a spell with a use spent as the spell it chose
* The abilities a step with `ready` chose are listed first among its abilities, so nothing new is stored or sent
* A library stores them with its items, so nothing new is stored
* An item a library character brings is named by its definition, as the name reads on the item, e.g. a feather named `"${self.COLOUR} feather"` comes to a seat as "red feather"

### Abilities taking a seat

* **A seat learns each ability** as `learn` does, after its values and items, so a source held in a slot is there to be its source. It is a GM edit, on the Timeline with the seat taking it
* **As many as the kind's `limit` allows are ready**, in the order they were chosen, as abilities a scenario lists are (see Abilities in docs/dsl/abilities.md), after any a step with `ready` chose. Abilities learnt by creation and by each level are carried in that order. Each level orders them as: those it learnt ready, those already ready before it, those its `ready` steps chose (of what it learnt, and of what earlier processes learnt and left unready), then the rest. The player changes which are ready in play, by the game's own actions The `limit` counts the ability being learnt too, so one a feat gives on top of what a class allows is ready even where the class allows none, as a rogue's Magic Initiate spell
* An ability the seat cannot have, as its holder type is another, is left out, and the offer says so, as for an item
* **Going back to the library**, a character takes the abilities it learnt, in play or as it was made, and not those granted: those come back with what grants them. It takes the uses spent too, as a library has no time to recover them in. A seat taken again has them spent still, recorded with its learning on the Timeline: "Warding from Witch, ready, 1 used"
* **A source is named as it is now**, as long as it is in the world, and by the name it last had once it has gone, or where only its name came with a library character

### Abilities in an edit

* An edit's change lists abilities as it lists items: "Magic Missile taken away, Sleep added", as a level which forgets a spell and learns another does. In a world, applying it forgets and learns, as one GM edit, and the Timeline says which was lost, as `forget` does
* One forgotten in play since is a note, "Magic Missile is no longer there", as an item is
* **An ability whose source the edit replaces follows it**: a spell from Wizard, when the class in that slot becomes another, is learnt again from the new one, keeping whether it is ready and the uses spent. It is on the Timeline as lost and gained, caused by the edit

## Companions

A companion goes with a character: a hireling, a familiar, a ranger's beast, a steed kept between sessions. The language is in Companions in docs/dsl/choice-processes.md and Commanded entities in docs/dsl/maps.md. It is an entity of its own, of a type with `companion = true`, commanded by its character (see Commanded entities in docs/dsl/maps.md), so the seat playing the character takes its actions and turns. This says what the engine does with it.

**In a draft**

* A `choose` step with `companion = true` makes an entity of each definition chosen in the draft's world (`make_companion` in `draft/work.rs`), with the attribute its type's `commanded_by` names set to the character, and what its definition `holds`. It is in no slot, and has no place: the draft is in none. `commanding(self)` reads it, so a `finish`, a `require` and the sheet beside the steps and Review see it
* A `roll` step `on` it sets an attribute of the companion, from the draft's own roll as any roll is, with the same rerolls and "Not rolled yet". Such a step is live only while its companion step has made one, so the page does not show a roll for nobody, and `draft::roll` refuses it
* Its cost, if the step has one, is spent as the choice is made, and each option is judged, with `this.option`, as for any `choose` step

**A finished character**

* Lists each companion with its items, as a `HeldItem` with `companion` true and an empty `holder`: its `definition`; its `values`, those which differ from a new entity of the definition, so its rolled strength and hit points, and its wages if play changed them; `of_holder`, the attribute which names the character, whatever its name; and `inside`, what it holds, each in its own slot or container, and so in turn. The companion is not one of the character's own items, held in nothing, so it is not counted by a slot or a container of the character, and `held()` of an edit reads its `holder` of `""`
* A library stores it as it stores items, in the one list, so the store has nothing new, and an archive carries it with the character. A game's `choices` for a scenario's character are worked out into entities, `<key>_companion_1`, beside the character, commanded by it, with what each holds, as `<key>_pack_1` is (see Characters made by choices in docs/dsl/scenarios.md)

**Taking a seat**

* `fit_character` lists a companion with the items which fit: its definition is in this world, its type has `companion = true`, and its attribute can hold the seat. Otherwise it is left out, in words, with its reason, "Beetle is not a companion in this world". What it holds is fitted as an item's contents are
* `fill_seat` makes each companion after the character's items (`make_companion` in `game/library.rs`): from its definition, with its own values, commanded by the seat, in the seat's place and, on a map, at the nearest free cell to it, and what it held, each a change on the Timeline caused by the entry which seats the character. The seat's own companions, those it commands of a `companion` type, go with its own character as its things do, and the offer says so, "Brannoc's companions go: Beetle"
* **A commanded creature which is no companion** is the world's, and stays when its commander is taken back

**Going back, and being let go**

* `returned_character` lists what the seat commands directly, of the types which are companions, as `Finished` does, with the values it has now and what it holds. So a hireling hired in play by `create` with the commander's attribute set, one made with the character, and one it was given, are all kept, as is its pay if it is a value of it. One which came from no definition is left behind, in words. A companion which the GM or a rule removed is not there to keep: letting one go, by `remove` or by the GM, is all it takes
* **A companion which commands another** is not followed: a chain of commanders is for orders, not for keeping
* An edit of a character in the library or in a world changes its companions as it changes its items: one no longer chosen is removed, with what it holds, and one newly chosen is made, from the draft's roll. A value a companion's roll gave is the roll's, so changing a roll in an edit does not change a companion which stays (the edit lists the companion as the same)

**The next chapter** moves each companion of a seat the scenario moves to the seat's new place, at the nearest free cell to it (`move_companion` in `game/chapter.rs`), on the Timeline as the seat's own move is, and keeps its values and what it holds. A seat which does not move leaves its companions. A companion is not keyed, so the new scenario's entities do not name it; what the scenario needs of it, it finds by `commanding(...)`

Not built: wages paid as days pass, which are a game's rule, not the engine's (see Hirelings for player characters in BACKLOG.md); and the encounter builder counting companions with the party.

## Library characters in seats

A player can bring a character from their library into a seat, and take it back afterwards (see Users and their libraries in docs/server/users.md, and Bring a library character in docs/API.md). A library character is of the world's game system, and is in **one world at a time**: the library shows which, and it cannot be changed or brought into another world until it is back, as two copies would each gain something and one would be lost. Its place is the `placements` table in PostgreSQL, whose key is the character's id, which is what keeps it to one world. Nothing about the person is in the world file (see Who acted in docs/engine/timeline.md): which library character is in a seat is recorded with the membership.

### Bringing a library character into a seat

* **A library character fills a seat. It does not add one.** The seat keeps its key, so `entity.uugh` in the scenario's rules still finds it, and the character brings its name and attributes
* **It replaces the seat's own character whole** (`fill_seat` in `game/library.rs`). The seat keeps only what is the world's, not the character's: its key, its place on the map, its values marked `seat = true` (see Entity types and attributes in docs/dsl/entity-types.md), the statuses on it and what it plays, and anything it holds which is not from a definition, a thing of the world's own, which a library could not hold and which stays behind when a character goes back. Everything else of the pre-made character goes: what it holds from a definition, with whatever is inside that, is removed from the world; what it learnt is forgotten; and the choices it was made by give way to the character's own, or to none. It is one edit on the Timeline, as an edit is, and sets nothing off. So Hob in Brannoc's seat in a fifth edition scenario has Hob's kit, skills, languages, feats and Armor Class, none of Brannoc's, and gains a level on his own choices
* **A value the character has not** is what a new entity of the seat's type would have, its definition's or its type's default, not the pre-made character's; one with neither, which the scenario must write, keeps the seat's. A character from a library brings every value it had, as one taken back from a world holds them all, so for a game of attributes alone, such as Uugh!, this changes little. One written by hand through the API with only some values gets the type's defaults for the rest, so Grok with only Throw has Sneak 1, not Uugh's 30. What the scenario gives a seat for whoever plays it belongs on the seat, as a `seat = true` value or a thing of the world's own, or comes by a rule
* **What does not fit is listed**: an attribute the seat's type does not have, a derived attribute, or a value of the wrong type. What fits is used. `fit_character` gives `defaults` and `replaced`, in words, which an offer shows, so the GM sees before accepting what of the seat's own character goes: "Brannoc's things go: Fighter, Human, ..., Shield, Longsword +1", "The choices Brannoc was made by go", and the values going back to their defaults, "Sneak 30 → 1". An entity's new name is a `Renamed` entry
* **An older character** follows the table in When definitions have changed (see Chapters in docs/engine/worlds.md). Offered to a world whose Content Layers under its scenario differ from those it was made with, the offer says what differs, and the GM decides (see Content Layers in docs/dsl/content-layers.md)
* **An offer**: a signed-in player offers a character when they claim a seat. The GM accepts it, refuses it or sends it back, and sees whether it was checked (a character made by a choice process is, one added through the API is not); in a world with an automatic GM it is accepted at once. A player with a library character in a world takes it back before claiming another seat. A world with one seat shares it, so it has no seat to bring a character to
* **A restart** loses what a library character gave a seat if it took that seat in the chapter being restarted, so the server gives it again from the library, which cannot have changed, replacing the pre-made character the restart brought back as it did the first time. A character seated in an earlier chapter is in that chapter's start already

### Fitting a scenario

A scenario may require or prefer things of its characters, and give a starting level (see Characters fitting a scenario in docs/dsl/scenarios.md).

* **A draft made for a seat has its world** (`Draft.world`, set by `POST /api/v1/drafts` with `world`, as an edit's is), and the server works it out under the world's own game, as it does an edit (`game_of`): so the world's patches, house rules and `character_rule`s all reach the maker. A draft with no world is the game system's alone. The module is given the same by `GET .../creation?world=`. `world` is cleared as the draft finishes, so a library character is in no world, and is kept apart from the world's `layers`
* **A rule is a `requires` of its step, or a preference.** `ChooseStep.rules` keeps each (`FitRuleDef`, with `required`), and the loader also adds a required one's condition and reason to `requires`, so the options list, choosing, takes-off, Review and Finish refuse it with no code of their own. A preferred option has `preferred`, the reason, in its `OptionView`, and a step's options list those first (a stable sort)
* **`fit`** (`draft/fit.rs`) says what a draft or a library character's replayed choices do not meet: `needs`, a required option chosen against, or too few levels, and `against`, a chosen option no preference of its step suits. A character with no choices kept says nothing. `DraftView.against` is the second, for Review; a level problem is a `Problem` with `level`, which adding a level does not wait for
* **An offer** says both, `not_fit` and `against`, beside `layers_differ`; an automatic GM's world refuses `not_fit` (`409`), as the maker would, and a human GM may accept it, as a GM can overrule anything. The Timeline says it in the seating's reason: "..., against what this scenario asks: ...". No entry of a new kind, so a world stores nothing more of it
* **Not built**: a rule on a step which is not a `choose` step, or an advancement's; weights between preferences

### Taking a character back

* Its holder takes it back at any time, except while a Prompt waits (`returned_character` in `game/library.rs` says what goes back, and `UserStore::take_back` stores it and gives up the seat in one statement, on the world's thread, so nothing the character does falls between reading it and storing it). Its name and stored attributes replace those in the library, and its `system_version` becomes the world's, so it moves to the newer version by being played
* **Only what a library can hold goes back.** A value naming an entity is left behind, in words, and one its type has not, or cannot hold, is left out when the seat is filled; the player is told what is left behind before they confirm. What the library held and the seat could not use is kept, rather than lost, as it was never in the world. What it learnt goes back as its abilities, and is not said to be left behind. An item's own values go back with it (`HeldItem.values`: those which differ from a new one of its definition, `ATTUNED` and its charges among them; and `of_holder`, the attributes which named the character holding it, which name its new seat, as `ATTUNED_TO` does), so an attuned item comes back attuned, to its character, and what an item holds inside it goes back with it (`HeldItem.inside`, see Leaving a world in docs/engine/statuses.md). Items a scenario made, and a character's own, stay in the world
* The entity stays in the world. It is part of the story now, and its seat is free for someone else
* **Leaving a world**, being taken out, the GM freeing the seat, or the tokens being replaced takes the character back first, as its holder would, with what it gained, so nothing played is lost. While a Prompt waits, or a status ending asks something, it cannot, and nor can the seat be freed or its player taken out: answer it first. The world removed releases it unchanged, as there is nothing left to take back; so does a chapter which drops its seat, so what it gained in that world does not go back
* Taking a character back is the world giving back what was played, and the world writes nothing else to a library

## Editing a character in play

A player can go back to the wizard with a finished character, change the choices the game system allows (see Editing a character in docs/dsl/choice-processes.md), and have the change applied to the character as play has left it: at once in their library, or in a world at once or when the GM approves, as the steps changed say. An edit is a draft, with the same wizard, sheet, previews and problems as making a character. Play is never undone: hit points lost, coin spent and items found stay so.

* Only a character made by a choice process has choices to edit. One made any other way, e.g. a scenario's own seat or one added by `POST /api/v1/characters`, is changed by GM edits
* **An edit sets nothing off**: it is applied as a GM edit, so no rules run, no event is emitted, no time passes, and a `becomes` does not fire. The GM runs any consequence
* An edit changes choices, so it leaves a character's statuses alone
* **No undo of an applied edit**: a second edit, or GM edits, put it right
* The GM does not edit a player's draft or edit, nor override the rules in one: the GM sends it back, or applies it and then makes GM edits. A scenario's limits on edits, e.g. no retraining in a dungeon, are the GM's, by sending back
* **On the Timeline**, an edit applied in a world is a GM edit tick (see Edits on the Timeline in docs/engine/gm.md)

### Starting an edit

* A character made by a choice process has **Edit**: in the library for its owner, and in a world for its player
* Edit makes a draft from the character's stored choices and rolls, its `made_from` (see `crates/charming-rpg-storage/src/users/types.rs`). The draft says which character it edits, and is listed with the user's drafts. Throwing it away changes nothing; left, it waits, as any draft does
* A character has at most one change at a time, an edit or a level. Edit on a character with one carries on with it
* A character placed in a world, seated or offered, is edited in the world, not the library, as the world's copy is the one being played
* The draft is worked out under the version of the game system the character is now played by: the world's, in a world, or the newest on the server, in the library. **Both finishes use the same version**, so a change of rules between versions is never mistaken for a change of choices. Choices the version no longer has need attention, as in any draft (see Drafts)
* **Every step is reached** in an edit, Review too, as a finished character has been through every step, however it was made

### How an edit is worked out

The engine works out two characters, as a draft is worked out: the **old finish**, from the stored choices, and the **new finish**, from the edit's. Each is the character as `finish` would leave it, with its items. Neither is the character in play. **The change** is what differs between them, values and items, and it is the change, not the new finish, which is applied to the character as it is now, each stored attribute as its edit policy says (`on_edit`, see Editing a character in docs/dsl/choice-processes.md).

* **A clash**, under `"replace"`: play has changed the value since, e.g. the GM renamed Red. Review shows "Name: was Red when made, is Scarlet now, the edit gives Rouge", and the player chooses which to keep, `now` or `edit`. An edit with a clash not answered cannot be finished
* **`"keep"`** is shown where the new finish differs, so nothing is changed silently: "Coin: kept at 2 (the edit would have made it 0)"
* **`"raise"`** sets the value to the new finish's where it is below it, and never lowers it. Where the edit would lower it, e.g. a level taken back, Review says so: "XP: kept at 260, as an edit never lowers it (it would have been 0)". It is for a running total which play adds to and a level makes at least a threshold, such as a fifth edition game's experience: under `"add"`, a level gained after 300 XP awarded added the 300 its replay gained from 0, and made it 600
* **Items**: an item chosen and no longer chosen is removed, if the character still holds one of that definition in that slot or container. If not, e.g. the sword was lost in play, nothing is removed, and Review says so. An item newly chosen is made in its slot or container, as finishing makes items. Removing follows GM edits: in a world an item holding something is refused, saying why, and the whole edit with it (see What cannot be removed in docs/engine/gm.md). In the library, items hold nothing
* **A value the type refuses**, e.g. an enum value the version no longer has: in a world the GM edit refuses it, as any GM edit does, and nothing is applied. In the library nothing checks a value against its type beyond what the two finishes work out
* **Each line's cause**: a value `finish` sets names the changed choices its expression reads, through derived values, e.g. "Life 9 → 11, from Grit 3 → 4". Any other value not chosen directly names every changed choice
* **An edit which changes nothing** cannot be finished: "this edit changes nothing yet"
* **Order**: the change is applied values first, by attribute name, then items removed, then items made, each in the order of their steps
* The change is worked out again when it is applied, from the character as it is then, so play which happened while the edit was open is counted

### In the library

* Apply changes the library's character, and keeps it Checked, against the version the edit was worked out by. Its stored choices and rolls become the edit's
* Nothing in the library needs the GM, even a `"gm"` step, as there is no GM there
* **Each applied edit is kept on the character**, append-only: when, the steps changed, and the change, as Review showed it

### Edits on an offer

* An offer of a library character lists every edit made in the library since the character was last taken back from a world, or since it was made, if it has never played: each with its steps and its change, "Skills: Fencing 2 → 0, Lore 0 → 2". An offer with none says "Not edited since it last played". The GM reads them before accepting, and can send the offer back
* Accepting the offer records the list on the Timeline, in the `edited` entry of the character taking its seat, so a world's Timeline says what the character was when it came (see Edits on the Timeline in docs/engine/gm.md)
* Edits applied in a world go back to the library with Take back, with the world named, and count as played, so a later offer does not list them again

### In a world: the GM's approval

* An edit which changes only `"always"` steps applies itself at once. Otherwise finishing it sends it to the GM, as an **edit request**: the character, the player, the steps changed, and the change as it would apply now
* The GM can **apply** it: the change is worked out again from the character as it is, and applied as one GM edit (see Edits on the Timeline in docs/engine/gm.md). The world's copy of the character's choices becomes the edit's
* Or **send it back**, with a reason the player sees: "Not mid-dungeon. Ask again at the inn." The edit reopens for the player as a draft, with the reason, to change and send again, or throw away
* While a request waits, the player cannot change the edit, but can take it back, which reopens it
* An automatic GM applies a request at once, as it accepts offers
* Applying is refused while a Prompt waits, as a GM edit is. The GM is told to answer the Prompt first

### Sending back what a player brings

An offer of a library character can be sent back with a reason, as an edit request can, as well as accepted or refused:

* The player sees the reason beside the character in the library, "Sent back by the GM of yard: Red needs a weapon for this one.", as the offer itself has gone. Offering it again clears it
* The character is still theirs, in the library, where they can edit it and offer it again
* Refusing without a reason stays, as Withdraw does for the player
* A reason is plain text, from 1 to 500 characters

So the GM can approve, send back with comments, or edit directly by GM edits once the character is seated.

### Rolls in an edit

* A roll kept at creation stays kept. An edit makes no roll unless a step which is not fixed asks for one: its dice changed and the player rolls again, as in creation, or a roll step applies now which did not before
* **An edit rolls from the draft's own generator**, carried on from the state stored with the character, as creation does, and its log goes on with the stored log, so every roll a character was made by is in one log. An edit thrown away and begun again gives the same rolls, so it cannot be used to fish for a better one
* In a world, each roll is recorded on the Timeline with the edit when it is applied, its dice and its result, so a roll the edit made can be explained from the Timeline alone

### Where a character's choices live

* In the library: the character's `made_from`. PostgreSQL's characters also keep `edits`, `edits_played` and `sent_back`
* **In a scenario**: an entity written as its `choices` (see Characters made by choices in docs/dsl/scenarios.md) is worked out from them as the world is made, by `draft::work_out_choices` before the world is built, into its values, an entity for each thing it holds and the abilities it learnt, so a restart or a chapter makes it the same way, and its choices are kept beside it as a seated library character's are, so it can be edited and levelled in play. What the scenario writes beside its choices, a value which wins or an entity it holds, is kept through an edit or a level in play, as the edit applies only what changes between what the choices gave before and after, as it keeps wounds (tested in `crates/charming-rpg-engine/tests/choices.rs`)
* **In a world**: a seated character's choices are copied into the world when it is seated, in place of those of the character the scenario made for the seat, which goes whole with what it held and learnt (see Bringing a library character into a seat in docs/engine/characters.md), kept in the world file as `choices` beside its entities, and taken back with it, as its attributes and items are. An edit in a world reads and replaces the world's copy. So the world file holds everything an edit needs, its chapters keep it, and an edit is never worked out from a library which has moved on

## Advancement

The language is in Advancement in docs/dsl/choice-processes.md, Choice processes in docs/dsl/choice-processes.md and Abilities in docs/dsl/abilities.md. This says how a level runs.

| Name | Meaning |
|---|---|
| **Advancement** | A choice process which adds to an existing character, run once for each level gained |
| **A level** | One run of it, kept as its own record: the class it raised, its choices and rolls |
| **Progression** | A class's declared table of what each of its levels gives |
| **Class level** | A class's level: a value of the character, one for each class, which the class's progression reads; the character's level is their sum |

* **A character is worked out by replay**: its creation's choices, then each level's record in order. A run works it out twice, without and with the new level, and **the difference is applied** under the `on_edit` policies, the advancement's before creation's, as an edit is (see How an edit is worked out). So a level is an edit, worked out and applied by the same code, previewed on the sheet, its change listed ("Fighter 4: Ability Score Improvement, Strength +2; hit points 10 more"), and applied as one GM edit, with the level as its cause
* **An advancement never removes** what creation or an earlier level gave, but for what a `forget` step takes away: an ability the character learnt, which the player chose to forget (see Choice processes in docs/dsl/choice-processes.md). It starts from a character made by creation
* **A level's steps see the level before it.** The advancement's `finish` raises the class's level, so while its steps are chosen, what a class or subclass grants by its progression is what it granted before the level. A step which reads granted abilities, e.g. to leave out a domain's spells, reads them by the subclass chosen
* **What a level readies is applied as chosen**: a draft says, of each ability it finishes with, whether it is ready, and an edit says which the change readies or puts away (`readied` in its change), those the character holds and those it learns. So in a world a level's Prepared spells step readies the spells it chose, of those held before the level or learnt at it, and not the first which fit the `limit`, as learning them would. It is a general rule, of any Ability Kind with a `ready` `limit`. Readiness is worked out as the level's draft readies, from creation's choices, not read from play: a character whose player changed what is prepared after a Long Rest gains the level's difference on what is prepared now. Putting away comes first, so what is readied fits the limit; a spell gone in play since, or one the limit would not allow after play changed it, is left
* **A class's level is a value of the character**, so a level goes wherever a character's values go already: the library, the API, a seat, taking a character back, and an edit, where a number gains its difference. A finished character's items carry no values and nothing held inside them, so a class reads its level from its holder, `self.location.FIGHTER_LEVEL`
* **A GM's edit of a class's level** gives and takes its progression's features at once, as granting is worked out at the end of every Pass and after a GM's edit. So a character the advancement cannot run on still levels, by the GM
* **Hit points** are steps, by the game's own rule: rolled, fixed, or the player's choice of either. A roll is kept in the level's record and never rolled again. The gain is applied as `"add"`, so a wounded character gains hit points without healing
* **A list attribute**, such as a pool of spell slots, is replaced by a level applied as an edit, as an edit does any value but a number, so a level gained in play refills its slots
* **`approval`**: in a world, `"none"` applies a level gained, revised or taken back at once, and `"gm"` makes it a request the GM applies or sends back, as an edit of a step with `revisit = "gm"` is. In a library a level always applies at once
* **`available`** is read on the character in a world: a player can start a level only while it is true, and the page says "A level is due". The summary lists the seats with a level due, every one for the GM and their own for a player, so neither has to open a sheet to find one. A mistake in `available` is told to the GM, in the summary's `errors` and on the seat, not taken as "no level is due". A level which cannot start for such a mistake, as its player presses Gain a level, is told to the player, and recorded on the Timeline as an error naming whose level it was and why, which only the GM reads
* **A character made without a choice process**, e.g. a scenario's own seat written as its values, has no choices to replay, so it cannot run the advancement, as it cannot be edited. It levels by the GM's edits: raising a class's level gives its progression's features at once, and the GM makes any choice the level asks by edits
* **Levels are gained one run at a time**, by the character's player, never by a rule: the game says a level is available, and the player runs it
* Not built: a level gained by a rule, e.g. as experience crosses a threshold; a run which repeats until the player stops, as a career-term game's terms do; losing a level by the rules (energy drain), for which the GM takes one back or edits; taking back a level other than the last (revise it, or take back the levels after it first); progression shared across classes beyond what content works out by a function, e.g. fifth edition's multiclass spell slots; the GM starting a level for a character, rather than its player (see Advancement: what is left in BACKLOG.md); levels in the TTY and `charming-rpg remote`

### Several classes

* A character's classes are held in a container with `grants = true`, and their subclasses in another, each granting by its own progression, reading the class's level from the character. So a fighter 3 / wizard 2 has both classes' features to their levels. A one-class game may keep a slot
* A subclass's progression reads its class's level, so a Champion's row 3 grants Improved Critical as the fighter level reaches 3
* **No `advance` step**: a game whose characters have no classes, as a game of mice may have none, writes an advancement with none (see Advancement in docs/dsl/choice-processes.md). The character itself gains the level: every step applies from the first, its `finish` raises a level attribute of the character, and a level is said by its number alone in the library and on the sheet. Replay, edits, revision, taking back, `approval` and `available` are as for classes
* **An `advance` step** chooses which class gains the level: one held in its `to` is the class, and one not held is added there, as a new class. A class held is never held twice
* Which classes a character may take, and on what scores, is the game's: the `advance` step's `require`

### A level's record

* **Each level is kept as its own record**, beside creation's choices: which class it raised, its choices and rolls. A library keeps them. A seated character's are copied into the world beside creation's choices, and taken back with it
* **A level being gained has no fixed steps**: every step of it is new, so a step with `revisit = "never"`, such as its hit points, is rolled. Once the level is kept, such a step is fixed
* **Any level can be revised**: an edit of its record, worked out on the character as the levels before it left it, with the levels after it replayed. A roll with `revisit = "never"` keeps its value, so revising never rolls again. What a later level chose because of it, e.g. a feat which needed a score, is flagged, as a broken choice is in an edit: "The 3rd level gained, Boon: Choose 1 more". It is listed at review, and stops the revision being applied until it is put right
* **The last level can be taken back**: its record dropped, and the difference applied, with the same approval. Its change lists that level's steps as gone. Play since is kept, as for any edit: Life lost stays lost

### Made at a higher level

* A character can be made at a higher level, in the library or by the API: creation, then a level for each level above the first, finished once (see Higher Level Creation in docs/features/characters.md). A creation draft with nothing to put right becomes a level's draft on top of it, and further levels go on top of that. Finishing makes the character with every level, each kept as if gained in play
* Not built: a scenario saying the level its characters start at (see Advancement: what is left in BACKLOG.md)
