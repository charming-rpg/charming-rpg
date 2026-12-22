# Visibility

Part of [How a World Runs](../../ENGINE.md), which lists every section.

What a player sees depends on who they are, so a game can have secrets (see Visibility and Permissions in docs/features/visibility.md). The game system says who can see what, with `visible` (see Entity types and attributes in docs/dsl/entity-types.md, and The viewer in docs/dsl/language-rules.md); the engine knows nothing of hit points or stealth. Without `visible`, everyone sees everything.

The engine's side is `Viewer` in `crates/charming-rpg-engine/src/view.rs`, with `Game::can_see`, `view_for`, `look_for`, `render_for` and `event_log_after_for`.

Secrecy means what an honest player sees on the page and in the clients Charming ships. A player reading API answers, the module, tiles or numbers to cheat is not defended against, so a detail only reachable that way is not a bug. What is built to keep such things back stays.

Not built: the Other Players' Characters setting of a world (see Other Players' Characters in docs/features/visibility.md; a game system can say it with `visible`); messages only some can read (see Messages only those present can read in BACKLOG.md); partial knowledge, e.g. "Unidentified sword"; a button for revealing something (the GM edits an attribute).

## Who can see what

* **The GM sees everything**
* **Everyone can see themselves**, as an entity. Their attributes still follow `visible`
* **A `visible` which fails while playing shows nothing**, so a mistake keeps the secret rather than telling it
* **Looking changes nothing**: a `visible` expression only reads, and is worked out once for each thing a viewer is sent. It is not on the Timeline, so what anyone looks at cannot change a result
* **On a map with fog**, an entity is seen only if a character of the viewer perceives it, as well as passing `visible` (see Who sees what in docs/engine/maps.md)

## What is filtered

* **Attribute panels**: only attributes the viewer can see
* **Lists in panels**: only entities the viewer can see
* **`nearby` and `look`**, and a view's `?subject=`, so a player cannot reach an entity they cannot see by its id
* **Action inputs**: a character is not offered a target it cannot see. This is the character's sight, also when the GM acts for it
* **The Event Log**: a logged change of something the viewer cannot see, or of an attribute whose `logged` condition is false for them (see Entity types and attributes in docs/dsl/entity-types.md), is left out, and an entity they cannot see is named "Something", "Something unseen" where it starts a sentence which goes on ("Something unseen yields, and is out of the fight."), or "An unseen creature" where it owns what follows
* **The Event Log, by map**: a line about what happens on a map where the viewer's character is not is left out, so a skeleton's turn in the temple is no news in the yard. A line is of the map its subject, `target` or whose turn it comes, was on as the entry was recorded: each entry says, as it is written, `apart`, which of the seats and what they play were then on another map from it, and `present`, which were not (nothing is filled in later, as the Timeline is append-only). A viewer in neither, a seat or a character in one which did not exist yet, was not there to be told, so a player who joins later reads none of what a map held before they came, wherever they go after: the line's readers are fixed as it was written. So a player who goes to another map reads from then on what happens there, and keeps the lines of the map they left, in the Log's dialog as in the stream, which are worked out by one function (`log_lines`). An entry of a world made before layout 56 has no `apart`, and is read as it was, by where its subject and the viewer are now; a subject on no map, and a viewer whose character is on no map, leave the line in. Going into a site and coming out are told, as they are seen from where they start; and so is what the viewer's character's own action caused, followed by each entry's cause, as a mouse on the table top hears the cat on the floor below stir at its squeak. The GM's Log has every line.
* **Words for the GM alone** in a message, from `for_gm` (see Log messages in docs/dsl/text-templates.md): left out of a player's line, and a message with nothing else is no line for them
* **Everything else in words**: why an action cannot be taken, a refusal, a Prompt, a request for time, turn order and the end of the scenario name an entity the same way (see What a player reads)

## What is not filtered

* **An attribute whose value is an entity** shows that entity's name, so give it `visible` if the name is a secret
* **Text the game system writes.** `"Life ${subject.LIF}"` in a panel, or a `message`, reads what it says, as an expression sees everything. A system with secrets must not write them into text everyone reads, and a panel with such text needs its own `visible`. This is how a rule can use a secret without showing it
* The Timeline and raw entity state are the GM's alone

## Conditions read the world as it is

Every expression an author writes reads the world as it is, as text does: an expression sees everything. So an action list's `when`, `let` and `require`, and a player's free move warnings, read the world as it is, and an action is listed as it would be taken.

* **Secrets are the author's to keep**, as for text: a condition which reads a secret tells whether the action is there. A game which must not tell does not write the condition, or gives the action to the GM
* **Still filtered**: an input is offered only what the character can see, and names in labels and reasons follow Visibility
* **Still on the known map**: routes, `reach`, `choices`, `area` and a route's `cost`, which run in the browser on only what it is sent (see The known map in docs/engine/maps.md). These are the engine's, worked out from what the client may hold, not an author's condition. `Eval::knowing` is for those alone

## What a player reads

What a player reads is worked out when they read it, as words are kept apart from who is looking. `Game::render` is for the GM and the Timeline, and all else goes through `render_for`:

* `unavailable` and `label` of an action are in its character's own sight, as its inputs are, also for the GM
* `question`, `waiting`, `reasons` and `ended` in the summary, `Outcome::Waiting`, and a refusal are in the viewer's. A refusal is told to whoever asked
* A Prompt for something they cannot see has `actor` of `null` and an empty `reaction`
* **Turn order** shows the slot of something unseen as `An unseen creature`, with no id and no name, and so shows how many there are: a player at a table hears that someone acts, not who. A player is told whose turn it is, and the Event Log names something unseen "Something", "Something unseen" where it starts a sentence which goes on, or "an unseen creature" where it owns what follows, so the log already says `An unseen creature's turn.` once for each. A round cannot wait on a slot nobody is told of

## Numbers a player is told

Numbers a player is told do not count what only the GM may know of. `last_entry`, a Prompt's `id` and `?after=` are counted without entries for the GM alone, and `tick` without ticks holding nothing else, by `timeline::Secrets`, which is worked out from the Timeline and not stored. So nothing rises for a note, a trigger's edit or a secret roll, and a client's numbers still work. A notice holding only such entries does not reach them at all.

## Dice and symbols

* A roll's dice, symbols, terms and parts are seen by whoever can see its faces. A part's source is named to a viewer as the Event Log names a cause to them (see Who sees an explanation in docs/engine/explain.md)
* A roll's grade, extras and margin are seen by whoever can see its outcome
* A secret roll keeps all of these secret, and its Timeline entries hide them as they hide `succeeded`. The Timeline is the GM's alone in the API, so a secret roll's parts are seen by no player, as its faces are not

## Secret rolls

The GM may run any ask or any command secretly, as a referee rolls for what the investigators notice. Content's `secret = true` on an ask only ticks the GM's Secret box to start with; the GM decides as they ask.

* **A secret ask is not put to the player.** Each entity is answered at once, in the tick it was asked in: by the GM with the inputs chosen for it, which are checked before anything runs, or else by the rules with the first options. The GM may choose the inputs before asking, which changes nothing
* **What a secret hides from everyone but the GM**: what it works out. An entry is secret if it starts something run secretly (`Asked` or `Command` with `secret`), or is caused by a secret entry and works something out: a skipped command, the parts of an ask, rolls and changes to them, values, conditions, calls, events, rules run, messages, reactions and errors. These are entries for the GM alone, as an edit of a trigger is, so a player's Event Log has no line for them, and the entry and tick numbers given to players do not count them. What is secret is worked out from the Timeline, not stored
* **The Prompts on its rolls**: no seat is offered a reaction on a secret entry, as one would say the roll was made. Reactions the rules take for actors nobody plays still happen, and are secret too
* **What it does not hide: what changed.** A secret save which poisons Red still poisons Red, and Ann sees the status on Red's sheet, as Visibility says. An entry which changes the world is not secret, so a rule set off by what a secret command changed runs in the open, while one set off by a secret roll is secret. Content which wants the outcome kept from the player keeps it in a value the player cannot see, `visible = false`
* **Counting**: a secret ask or command which changes a value nobody can see still counts in a player's entry and tick numbers, as the change is on the Timeline. One which changes nothing is unseen in every way, and its tick is not counted at all
* **Elsewhere**: Explain names "the GM" for what one changed; an undo of one is not told to players, and an undo of nothing but secret entries is itself secret: no notice, and not counted in a player's numbers; the GM's Timeline marks each secret entry with `secret`; and a notice leaves out the kinds of change only secret entries made, so a player is not told `command` or `ask`, but `edit` if it changed something
* **Rolls a rule makes** are never secret: a rule's roll has no player to ask, its message is content's to leave out, and its reactions are offered as for any roll
* Not built: revealing a secret roll later (see BACKLOG.md); a secret seen by the GM and the rolling player (see Visibility and Permissions in docs/features/visibility.md)
