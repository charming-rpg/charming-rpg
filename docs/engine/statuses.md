# Statuses

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A status is a definition, and each time one is applied, an **instance** is made, on what it affects, with a source and an end. The language is in Statuses in docs/dsl/statuses.md; this is how the engine keeps and runs them, whatever the game. In Rust a status's definition is a `StatusDef` and an instance an `Instance`. Older code comments call a status with `values` an Overlay.

A status with `values` or `stores` sits over an entity and changes what its values read as for a while, a **form**: a character cursed into a sheep, shapechanged into a bear, turned undead. The entity underneath is not touched, and everything which points at it still does.

* **Nothing is lost**: when a status ends, for any reason, the entity underneath is as it was, apart from what the status's own `on_end` carries over
* **Every read agrees**: rules, derived attributes, views, sight, movement and the map all see the same value
* **What a form replaces, keeps or combines is content.** The engine knows no form: a sheep may keep nothing, and a bear may keep the character's mind
* **Writing to an attribute a status replaces** (in `values`) is refused, as for a derived attribute, and `charming-rpg check` reports it where it can see it. A game which wants changes uses `stores`
* **A restart** resets statuses with everything else

Not built:
* Suppressing, extending, copying, moving or transferring an instance
* `renew`, sustaining each turn as such (written with `ends_on` and an action), and upkeep costs (a rule can spend an attribute)
* Bonuses on anything but numbers, e.g. adding a damage type
* New slots, as distinct from closing them
* Perception, illusion and disguises: a status which reads differently to different viewers. A status applying to perception needs a viewer in every read
* Statuses adding or taking away rules. A rule's `when = has_status(...)` does this, and the set of rules stays fixed during a tick
* Statuses the GM makes up on the page. The GM can start any the game defines

## Instances

A status is a concept of its own, with a fixed shape. Inside the engine an instance is stored as an entity, a row in `entities` like any other, so ids, attributes, Visibility, the Timeline and GM edits need nothing new. In the language it is not a character or a thing, and cannot be used as one.

* **Its type** is its status. There is no engine type above every status, so a selector finds the instances of one status, not of all
* **It is located on its target**, in a place of its own, `Location::On`, which is not a slot or a container. It moves wherever its target goes: into a chapter, onto another map, into a container. A world file keeps it as held in its target, and reading the world puts each instance back `On` (`World::settle_locations`), or `instance.status` would find no attribute
* **It is not met by accident.** `On` is not a place anything is in, so `contents`, selectors, views of what is somewhere, the map's tokens, a library's character and a chapter's carried things never reach an instance. Walks over every entity in the world use one filter shared by all of them (`World::things`), not a check at each place; `World::instances` lists the instances. Instances are met by asking: `statuses(x)`, or a selector of a status
* **Its shape is fixed.** It holds nothing, and stands on no map. Only `status`, `end_status`, `end_sustain`, a GM's edit and its own end start, end or change it, with `set`, `change` and `reset` on what it stores. `charming-rpg check` refuses one named where a thing goes wherever it can see one (see Statuses in docs/dsl/statuses.md). One it cannot see, e.g. through `default(...)` or an attribute, the engine refuses in play: `move`, `remove`, `walk`, `face` and `play` halt the tick, and so do the GM's move, remove and place edits. A `create` or `draw` could reach an instance only through a `to` or `from` naming its slot, which is refused
* **What the engine keeps** on it: its source (entity and name, so a source which has gone is still named), the action or rule which made it, its use, when it started and when it is due, its sustain, and the bonuses it worked out. `stacks`, `charges` and its `stores` are stored attributes of the instance. `stacks` and `charges` are stored only where its status stacks or has charges; any other reads one stack, and `null` charges
* **Its id** is never used again, as for any entity
* **Reading values**: values are worked out when read (see Recalculation in docs/engine/ticks.md), and which instances are on an entity is part of what a read depends on, so starting or ending one changes the values it touches at once
* **`instance` in `on_start` and `on_end`** is the instance's values. Only what the hook reads as `instance.<name>` is worked out, or all of it if it reads `instance` whole, e.g. to pass to a procedure, so one which fails halts the tick with why, and one it does not read does no harm
* **Its target removed** removes it, with no `on_end`, and the Timeline says so
* **Its source removed**: it keeps that source, named, unless the source sustained it, when it ends with the use. One which ends on that source's turn then waits, as the turn never comes, until it ends some other way
* **Events**: a turn's events, `engine.turn_started` and `engine.turn_ended`, are sent when a status ends on them or a status's rule hears them, as well as when a rule is on them. A status's rule on `engine.moved` makes the engine send it for any entity of the status's `applies_to` type, with the status or without

## Uses

A **use** is everything one `status` effect made at once, e.g. a Bless on three targets is three instances sharing one use, ending together when the use ends. A sustained status joins the use its act already started, of the same sustain from the same source, in the same tick, though another effect starts it, e.g. a spell each target saves against in a rule of its own, so a limit of 1 keeps every target and not only the last (see Sustaining in docs/dsl/statuses.md). What one `create` with `sustain` or `lasts` makes is a use too (see Keeping up what was made in docs/dsl/statuses.md). A use is a record of the engine, not an entity: its fields are fixed, and content cannot add any.

| Field | What it is |
| --- | --- |
| `id` | What `end_status` and `end_sustain` find it by |
| `source` | The source of its instances |
| `sustain` | The sustain it counts towards, if any |
| `started`, `due` | When it was made, and when its `lasts` ends it |
| `instances` | Its instances still going, in the order of its targets |
| `made` | What a `create` made and keeps up |

* Its id is the number of the Timeline entry which started its first instance
* `instance.use` reads it, and `sustaining(e)` lists those `e` keeps up, as the same record. `null` fields are those it has none of, e.g. `sustain`
* `end_status` with `use = instance.use` ends all of its instances, each with its `on_end`, so a dispel can end a Bless on every target, sustained or not
* A use with no instances left has ended: `use ended` on the Timeline, caused by its last instance's end, however that ended
* A target named twice in one effect restarts its instance within the same use, which has not ended

## Reading a value

* `Eval::attribute` asks the statuses first, top down, then reads what is stored or derived. A derived attribute is worked out from `self`, so it follows its inputs with no change: whatever is worked out from `STR` uses the sheep's
* `under.HIT` is worked out as if this status and those above it were not there, and `underlying(self).HIT` as if there were none. `underlying` does this only when an attribute is read from it directly, as `underlying(x).y`. Written alone, it gives the entity, which reads as usual
* **Every read goes through the statuses.** `change` and `spends` (`game/walk.rs`) find the status to change, the sheet (`view.rs`) shows the value through the statuses, and every write goes through `change_attribute`, which chooses the status: the top status which stores the attribute, or with none, the entity. A status above it which replaces the attribute refuses the write, and the tick halts
* `Entity::stored` is what is underneath, so a direct read says so. Copying a character to a library, carrying it through a chapter, and the API's raw entity record read it on purpose
* A known size in `%size` is only ever in the copy of a world made for a preview, so it does not hide a form's
* A form's size and senses are ordinary values, so a form can change them, and what its player can see changes with them
* Bonuses and finals are read after a form, in stages (see Bonuses and final values in docs/dsl/statuses.md, and What an explanation holds)

## How a status ends

The ways one ends are listed in How one ends in docs/dsl/statuses.md.

* **`lasts` is held by the instance, not by a scheduled event**, which a key is needed to cancel, so one which ended early cannot end the next by mistake
* `lasts` runs out as time passes, **before the events scheduled for then**. It counts from when the effect happens, so the unit of an action which starts it counts: where an action takes a round, `lasts = 6` gives 5 rounds after that one
* `on_end` runs at once, as part of the effect which ended it, and not in a later Pass, so its effects land on what is underneath. `instance` holds the values as they read at this status, with any above it not counting
* **A form replacing another**: the old `on_end` finishes before the new form starts, so a sheep's damage reaches the character and not the bear
* `end_status` on an entity without the status does nothing, as a rule may well get there second
* **The entity's own end**: an entity removed takes its statuses with it, with no `on_end`, and the Timeline says so. A status on something else which refers to it stops it being removed, as an attribute would
* `on_start` is where a game moves things: a `move` drops what the form cannot carry, so "dropped" needs nothing new. As `on_start` runs with the status on, a closed `self.hand` reads as empty there, so it names `underlying(self).hand`. "Worn if it fits" is a `when` on that `move`
* **Closed slots and containers** read as empty for rules, views and the page, and `contents` leaves out what is in them. What is in them stays, so it comes back with nothing to do. While closed, their roll modifiers do not apply, and nothing can be moved into them, by a rule or by the GM
* **Actions**: an action a status removes is not offered. Sent anyway, it is refused, and the refusal is on the Timeline. The entity's type must be able to take an action a status adds, while `removes` may name an action of a narrower type

## How long a status has left

* **`instance.left`** is the units of Game Time a status's instance has left before it ends by itself (see How a status ends), or `null` for one which lasts until it is ended, by `until`, `ends_on`, `end_status` or the GM. It is read wherever an instance is: in a form, a page, a rule, or a `chips` of `statuses(subject)`, e.g. `"${each.name} (${each.left})"`
* **A duration counted in turns**, as `ends_on` gives, has no count to read. The status's own `description` says it
* **The GM starting a status** gives how long it lasts, as an edit can (`lasts`): until it is ended, or a number of the game's units of Game Time. In a game with turns it may also say `until`: `turn_start`, `turn_end` or `next_turn_end`, a turn of the status's target, as a status's own `ends_on` says (`next_turn_end` is `turn_end` with `next = true`). The instance keeps it beside those its status declares, and the first to happen ends it. A game with no turns refuses it, saying so. It may also say who the status is from (`source`), which the status reads as it reads an effect's `source`, e.g. the save DC of whoever cast Sanctuary; left out, it is from nobody, and the status's `source` reads as nothing. `charming-rpg check` does not say which statuses read a source, so content which does says what it is from nobody, e.g. `default(source, self)`
* **Conditions**: a status with `condition = true` is listed first among those the GM can start (see Statuses in docs/dsl/statuses.md)

## Rules which watch a value

* Starting or ending a status changes what values read as, so a `becomes` is checked after it, as after any other change. If a form's `LIF` starts at 0, or the character's is at 0 when it ends, a rule watching it fires: a character with 1 Life who is bonked as a sheep and carries 3 over goes down when they change back
* Whether a rule watching a value means the form's or the one beneath is the game's to choose, rule by rule. "Uugh!" bonks a being when `underlying(self).LIF <= 0`, which is the same with no status
* **A status started or ended by the GM is an edit**, and sets nothing off (see An edit sets nothing off in docs/engine/gm.md): no `on_start` or `on_end` runs, so nothing carries over. A GM who wants that sets the value by hand. An edit still keeps to `group`, so forms cannot stack by mistake. The GM starts and ends statuses from the entity's detail

## Sustaining in play

How the engine runs a `sustain` (see Sustaining in docs/dsl/statuses.md):

* The engine's `end_sustain` action names a use by its first instance, as an action's inputs are entities, e.g. `{"action": "end_sustain", "inputs": {"use": 14}}`
* A sustained use's end is its own Timeline entry, `sustain ended`, saying why, and its instances' ends are caused by it
* `while`, and a `limit` reading less than the uses kept up, are read at the end of each Pass. A GM's edit sets nothing off, so a `while` made false by one is read at the end of the next Pass
* `"choose"` asks a yes or no Prompt about each use in turn, oldest first, as Prompts have only those answers; every no refuses the new use (see Prompts with options in BACKLOG.md)
* The source removed ends what it sustains

## Who sees a status

* **`visible` on a status** says who is told it is there, and defaults to everyone (see Visibility in docs/engine/visibility.md). Other players see a form as far as `visible` lets them
* **Fog and the tray hide a status as they hide what it is on.** An instance is on no map, so it follows its target: a player who is not told of a monster in fog, or in the tray, is not told of its statuses either
* **A hidden instance still changes the value.** Its `bonus` or form reads as changed all the same, so an honest player can tell something is wrong, not what. A hidden curse needs its value hidden as well, and a hidden form needs Perception and Illusion (see docs/features/abilities.md), which are not built
* **An instance's effect on a value** shows to whoever can see the value
* **The value beneath** a status is shown in an attributes panel only to the GM and to whoever plays the entity, and to them only while they are told of a status on it. Nobody else sees it, so a hidden status gives nothing away (see Views in docs/API.md). Explain shows a form's beneath-value on the same terms (see Who sees an explanation in docs/engine/explain.md)
* **The source** is shown only to those who can see the source. A status's `description` is plain text, though, so a source's name written into it is shown to anyone who sees the status

## Statuses on the Timeline

* **`status started`** records the instance, the entity, the cause, what the instance holds and stores, and when it is due. Its source, use and sustain are on the instance
* **`status ended`**, with the instance and how it ended: by `end_status`, started again, by another in its group, by `lasts`, removed with its entity, or `Left`, as its taker left a zone (see Zones in play in docs/engine/maps.md)
* The effects of `on_start` and `on_end` are caused by those entries, and their actor is the status, e.g. `status sheep`
* `status longer`, when a `"longest"` status lands again later, with when it was due and when it is now
* Stacks added and lost, and a charge spent, are `AttributeChanged`, on the instance, as is any change to what it stores
* `sustain ended`, saying why, with its instances' ends caused by it (see Sustaining in play)
* `use ended`, once a use's last instance has ended, with its status, source and sustain
* A read of a value records each status's part, and each which did not count because of `stacking`, in the text of what it read, not as entries of their own: "DEFENCE of Hero = 15 (12 + 1 Blessed (not counted) + 2 Heroism - 1 Cursed + 2 Shield)". This is what Explain reads
* A status's rule is named with its status, e.g. `poisoned.sting`
* **The Event Log** shows only what the content's own `message` says, and `logged` attributes. A line for a logged attribute uses the entity's own name, with the status's label if it held the value, e.g. `Uugh (Sheep)'s life went from 3 to 1.`. The log is worked out when it is read, from the name as it is now

## Leaving a world

* **Back to a library**: every status on the character ends first, as a tick, with its `on_end`, so the library gets the underlying character with what carried over. A library never holds one. It is refused while a Prompt waits, like an edit. If an `on_end` itself stops at a Prompt, nothing has gone back: answer it, and take the character back again. Asking what would go back lists the statuses, as `ending`, and shows the values before they carry anything over
* **An item's own values go back with it**: each item a character holds from a definition goes back with the values it holds which a new one of its definition would not, as the game declares them (`HeldItem.values`: whether it is attuned, its charges, a bonus it was given), whatever the game, and the next world makes it with them, as one edit, setting nothing off. A value which names the character holding it (a fifth edition game's `ATTUNED_TO`) goes back as that (`of_holder`) and names its new seat. A value which names any other entity is left behind, in words ("Cloak of Protection's BOUND_TO, which is the goblin"), and one the seat's item type has not, or cannot hold, is left out with the reason. So SRD 5.2.1's Attunement, which ends only as its rules say, is not ended by a character going back and coming in again
* **What is inside an item goes back with it**: a bag's contents are recorded as `HeldItem.inside`, each with the slot or container of the bag it is in as its `holder`, its own values, and what is inside it in turn, and the next world makes them again inside the bag it makes. A thing of the world's own inside a bag, with no definition, is left behind, in words ("Lucky tooth, in Backpack"), as it is outside one; so is one whose definition the game system has not, and what was inside that. Taking it back says so before it goes, to the GM and the player, as it says everything left behind. In a seat, what the bag's type cannot hold (no such container, or one which holds no thing of its type) is left out, with the reason and where it was, and a bag which is left out takes what was in it, each said. An item made from a definition in a seat is not given what its definition `holds`, so a bag comes in with what it went back with and no more
* **Taken back by others**: freeing the seat, taking its player out, replacing the world's tokens, and its player made GM by an invitation take a library character back first, as its holder would, with what it gained. Should the library fail to keep it once its statuses have ended, their ending is undone, so it is still in its seat as it was
* **Which library character is in a seat** the world keeps, by its id in the users' store, which says nothing of whose it is, from the tick it takes the seat until the tick it goes back, "Grok goes back to its library". The users' store says where each character is, so the server holds it to the world wherever the two disagree, on the world's own thread: after an undo or a restart, before what is offered is read, accepted, refused or sent back, and before a character is taken back. An offer the world has seated, as when a request is cut short, is seated in the store too. A character the store has seated and the world has not, as after an undo past its seating, is seated again, as the library has it. A seat whose character the store has back, as after an undo past its going back, keeps the entity, as the world's own: "Grok stays, as the world's own: its library has it back". So an undo never leaves a character in two places, and taking one back never gives a library what is not that character
* **Into a chapter**: a status the new definitions have stays, on its target. One they do not have ends first, as a tick, with its `on_end`, while the old definitions are there to run it. The chapter preview lists it under `statuses_ended` and `gone`, and its values are before anything carries over. A chapter which cannot start touches nothing. An `on_end` which stops or fails stops the chapter from starting, though what ended stays ended
