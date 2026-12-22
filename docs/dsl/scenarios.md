# Scenarios

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

```hcl
scenario "<id>" {
  extends            = "<id>"       # optional; a scenario in a folder beside it, which this is built from
  name               = "Display name" # optional; the id if left out
  version            = "0.1.0"    # optional; shown when content is listed
  description        = "..."      # optional; what is going on, in a sentence or two, shown with its name where a GM chooses a scenario
  system             = <system id>
  min_system_version = "0.1.0"    # optional; the least version of the game system it needs, in semver; "^0.1.0" keeps below the next breaking version too
  content_notes      = ["horror", "spiders"]  # optional; what it holds which a player may want to know before playing (see Content notes)
  min_age            = 16         # optional; the least age it suits, a whole number from 1 to 99 (see Content notes)
  player             = <entity>   # the character played; or players = [<entity>, ...], for several, but not both (see Players and seats in docs/engine/seats.md)
  gm                 = "auto"       # optional; auto (the default) or manual. Who answers requests for time at first (see Time in docs/dsl/time.md)
  free_move          = true       # optional; players can drag their own tokens with no action. The GM can overrule it, and it overrules `space` (see Free move in docs/engine/maps.md)
  starting_level     = 3          # optional; the level its characters start at, a whole number from 1 (see Characters fitting a scenario)
  follows            = { scenario = "duel_night", endings = ["red_wins", "a_draw"] }  # optional; the scenario it is written to follow as a chapter, and the endings of it it reads (see Endings)
}
```

A scenario with **`extends`** is built from another, in a folder beside its own: it has every block of the other except the other's `scenario` block, adds its own, and its own replace the other's of the same kind and name, e.g. `entity "ren"`. So Kinetic Campus's `campus_crowd` is `campus_rivals` with two more runners, and its first two runners' chains halved. The other can itself be built from another, but not from this one (see MVP36.md).

```hcl
entity "<name>" {
  type       = <entity type>         # one of type, definition and choices
  definition = <definition>
  name       = "Display name"
  location   = <entity>              # not needed for places
  holder     = "deck"                # optional; the slot or container of `location` it starts in
  at         = point(2, 7)           # optional; where it stands, on a map with positions (see Maps in docs/dsl/maps.md)
  facing     = 90                    # optional; whole degrees clockwise from north, with `at`
  <attribute> = <value>
}
```

* **`holder`** names the slot or container of `location` an entity starts in, so a scenario can deal a starting deck. `charming-rpg check` reports a holder which the location does not have, one which does not take the entity, and a slot given two entities. A location carried over from an earlier chapter is not known at load time, so it is not checked
* **`description`** says what the scenario is, in a sentence or two, as a game system's does (see Top-level blocks in docs/dsl/top-level-blocks.md). It is shown with the scenario's name in the list of scenarios a GM chooses from (`description` in List content in docs/API.md), and is left out of the list if the scenario says nothing
* **`min_system_version`** is the least version of the game system the scenario needs, e.g. because it uses an action added in 0.2.0. Both it and the system's `version` must then be in semver (major.minor.patch, e.g. `"1.4.0"`), and are compared by semver's rules: `0.10.0` comes after `0.9.0`, and a pre-release such as `1.0.0-beta` comes before `1.0.0`. A game system which is too old is a load error, at the line of `min_system_version`: "scenario `morning_bonk` needs game system `uugh` 0.2.0 or later, and this is 0.1.0". Written plainly it is a minimum only: any later version will do, even a new major version. **With `^`**, e.g. `"^1.4.0"`, it is a minimum which also keeps below the next version semver says may break it, as Cargo means `^`: `^1.4.0` takes 1.4.0 or later, before 2.0.0; `^0.2.3` takes 0.2.3 or later, before 0.3.0; and `^0.0.3` takes only 0.0.3. Other kinds of requirement (`~`, `>=`, ranges) are not accepted. Without `min_system_version`, any version will do, and the system's `version` can be any text

Entities may refer to each other in any order, including in both directions (e.g. two places whose exits lead to each other); references between entities are not dependencies for calculation.

## Content notes

**`content_notes`** say what the scenario holds which a player may want to know before they play it, each a few words, e.g. `["horror", "drowning", "harm to children"]`: the content notes, or content warnings, of the table's safety tools (see Safety tools in docs/server/api-server.md). They are shown with the scenario where a GM chooses it in New world, with each design in the workshop's list of designs, with each scenario a next chapter may be, and in the world's Safety setting, each marked where it meets one of the world's lines or veils. Charming knows no game, so they are the scenario's own words, not a list the language knows, and the engine does nothing with them: what is in a scenario is prose and rules, which no check can read for what crosses a line. `charming-rpg check` holds them to text in quotes, each not empty, at most 60 characters, and said once, whatever its case. A scenario built from another with `extends` says its own, as it has its own `scenario` block

**`min_age`** says the least age the scenario suits, a whole number from 1 to 99, e.g. `min_age = 16`, shown with its content notes wherever they are. It is a number, not a rating on a scale, which would need naming and its owner's leave; the content notes say why in the scenario's own words. A world starts with its scenario's least age, which its GM may change, never below the server's (see Age in MVP62.md). Charming asks and records ages, and never checks one. `charming-rpg check` holds it to a whole number from 1 to 99. A scenario built from another with `extends` says its own, as it has its own `scenario` block

## Characters made by choices

An entity can be written as the choices the game's character maker made it by, in a `choices` block, rather than as its values. The workshop's Party makes and changes it with the character maker (see For a design in docs/page/making-a-character.md). The engine works out the rest from the choices as the scenario loads, by the same code which finishes a character in the character maker. So a design's party is made, changed and levelled with the character maker, and comes to its seat able to be edited and levelled in play, as a library character does:

```hcl
entity "brannoc" {
  location = fen
  at       = point(21, 34)
  HP       = 12                       # optional; a value written beside the choices wins, as the scenario's start

  choices {
    version = "0.1.0"                 # the game system's version they were made by

    step "name" { text = "Brannoc" }                     # a `text` step
    step "class" { chosen = [fighter] }                  # a `choose` step: its options, by name, bare or in quotes
    step "roll" { rolled = [16, 15, 13, 13, 12, 10] }    # a `roll` step: each total, in the order thrown
    step "rolled_scores" { values = { STR = 16, DEX = 13 } }  # an `assign` step: a number to each option

    level {                           # a level gained, by the game's advancement, in order
      step "class" { chosen = [fighter] }
      step "hp_roll" { rolled = [7] }
    }
  }
}
```

* **The entity's type** is what the game's `choice_process` creates, so `type` is not written; a `type` of another, or a `definition`, is an error
* **What they give**: the entity's name, if `name` is not written; the values of its type's attributes which the entity does not write; an entity for each thing it holds, each made from its definition and keyed by the character and its holder, e.g. `brannoc_classes_1` and `brannoc_pack_2`, which a rule can name; and the abilities it learnt, each from what it holds in the slot it came from, ready as far as each kind's `limit` allows. A value which names an entity is not given, as for a library character
* **What is written beside them** is the scenario's: `location`, `at`, and any attribute, which wins over what the choices give. An entity written with `location` set to the character is held too. Both are kept when the character is edited or levelled in play, as an edit changes only what the choices change (see Where a character's choices live in docs/engine/characters.md), and the workshop's Party writes them (Given by the GM, in For a design in docs/page/making-a-character.md)
* **Abilities beside them**: `abilities = [feint]` beside `choices` teaches the character those too, after what its choices learnt, each ready as far as its kind's `limit` allows, in that order, as an entity's `abilities` are (see Abilities in docs/dsl/abilities.md); the workshop's Party writes it with **Teach an ability…** (see Given by the GM in PAGE.md). `abilities_learnt = [fire_bolt]` teaches one which is known and not ready, as `learn` leaves one in play, after those: it takes no place in its kind's `limit`, and stays so until it is prepared. It is for the kinds with a `ready` block, as one of a kind with none is always ready, and an ability is in one list or the other, which `charming-rpg check` holds it to; the workshop's **Teach an ability…** offers "ready" or "learnt" where the game has abilities which can be either. An entity of the scenario which is not made by choices may have it too
* **Rolls** are the totals written: nothing is rolled as the scenario loads. They may be what the character maker threw, or what was thrown at the table
* **Worked out once**, as the world is made, or as a chapter adds the entity; the choices are kept with the seat, as a library character's are (see Where a character's choices live in docs/engine/characters.md)
* **What `charming-rpg check` refuses**: `choices` in a game with no `choice_process`, or levels in one with no advancement; a step the process does not have, with "did you mean...?"; a step given twice, or given none or more than one of `text`, `values`, `chosen` and `rolled`; and everything the character maker would not finish, at the step it is in, in the game's words, as Review lists it, e.g. "`brannoc`'s Skills: 2 skill points still to spend". It also refuses a step which does not apply to the character, as its other choices are
* **Another version**: choices made by an older version of the game system are worked out by the one loaded, as a draft begun under an older version is, and only what no longer holds is refused. `version` says which they were made by, and the character maker writes the version it made them by

## Characters fitting a scenario

A scenario may say what it asks of the characters made for it: some it **requires**, which a character cannot have, and some it **prefers**, which the maker offers first and marks. Each is a `character_rule`, a block of the scenario's folder, as an `ending` is, for one `choose` step of the game's `choice_process`:

```hcl
character_rule "no_dear_wares" {
  step    = "wares"                       # a `choose` step of the game's creation process
  require = this.option.COST <= 0.5       # refused, with its reason, as a step's own `require` refuses
  reason  = "The warden lets in nothing dear."
}

character_rule "a_candle" {
  step   = "wares"
  prefer = this.option.name == "Candle"   # offered first, marked "Suits this scenario"; nothing is refused
  reason = "The cellar is dark: this scenario suits a candle."
}
```

* **One of `require` and `prefer`**, a condition read as a step's `where` and `require` are, with `this.option` and the draft as `self`; and a `reason`, plain text, which is said wherever the rule is said: the maker, Review, an offer and the Timeline
* **Required** is a `require` of the step the loader adds, so what already judges an option judges this: the option is listed greyed with the reason, choosing it is refused, and Finish is refused if the character has it
* **Preferred** decides nothing. An option which meets it is listed first, in the order the game gives otherwise, marked with the reason, and the step says the reasons beside its instruction. Review says, quietly, what the player chose which the scenario does not prefer, and that the GM will see it. Finish is allowed
* **The GM only sees a preference**: it is the author's advice, and a table whose GM says yes to each offer sees it on the offer. A requirement is refused for an automatic GM's world, as the maker refuses it; a human GM sees "Does not fit this scenario" on the offer and may accept it all the same, as the GM can overrule anything
* **Starting level** is a number, not a condition on an option, so it is a key of the `scenario` block, as `min_age` is: `starting_level = 3`. A character made for the scenario's seats has a problem on Review until it has that many levels, which adding a level answers; the game must have an advancement if it is over 1
* **Starting wealth** is no new form: a patch of the game's budget (`replace_block "budget" ...`) says it, and it reaches the maker, as a patch of any definition does
* **How a draft reaches it**: a character made for a seat is made as its world plays the game, so the scenario's patches, and its rules, are in the maker (`POST /api/v1/drafts` with `world`, see Drafts in docs/API.md; the module gets them as `GET /api/v1/systems/{system}/creation?world=`). A character made in the library has the game alone, and none of this. Once finished, a character is in the library and in no world
* **A library character offered to a world** is replayed under the world's game: the offer says what does not fit (a chosen option the scenario requires against, or fewer levels than it starts at) and what is against what it prefers, as it says which house rules differ. A character whose choices were not kept cannot be told
* **The Timeline**: a character seated against what the scenario prefers, or asks, says so in the seating's reason: "Moth takes this seat, against what this scenario asks: Rope (Wares) is not what this scenario suits. ..."
* **What `charming-rpg check` refuses**: a `step` which the creation process does not have (with "did you mean...?"), or which is not a `choose` step; none or both of `require` and `prefer`; no `reason`; a condition which a step's `where` could not hold; a rule in a game system's own folder, which has no scenario; `starting_level` below 1, in a game with no `choice_process`, or over 1 with no advancement
* **Not built**: a rule for a step which is not a `choose` step, or for an advancement's; a patch which sets one key of a step (a rule says "this option, unless" which a patch cannot); weights between preferences (a number of priorities is the open-ended number Language limit 7 warns of: an option is preferred or not); house rules changing characters already made

Language limits 6 and 7: a declared form with declared keys, which `charming-rpg check` holds, and which steps it touches and why are read without running anything.

## Endings

A scenario lists the ways it can end. Each has what the GM reads out, its rewards, and the effects which give them through the game's own rules, so experience and treasure reach the sheets. A fifth edition scenario has three (a game system published apart), of which this is the first:

```hcl
ending "sesk_freed" {
  label      = "Sesk freed, the eggs returned"   # what the GM and the players call it
  read_aloud = "The village gathers at the fire, and ${entity.wren.name} is thanked."   # optional; a template; for the GM to read out as it ends
  notes      = "Ovin is the village's to judge."      # optional; a template; the GM's alone
  rewards    = "300 XP each, and a guide"           # optional; a template; what it gives, in words
  likely     = entity.sesk.SIDE == "party"          # optional; marks it for the GM, and decides nothing

  effect "change" {                                  # its rewards, as a rule's effects
    for_each  = seated()
    attribute = each.XP
    by        = 300
  }
}
```

* **Reaching one**: a rule's `end_scenario` with `ending = ending.sesk_freed`, or the GM's choice of the endings, or of none, for a story left unfinished (see Ending the scenario in docs/engine/worlds.md)
* **As it ends**, the Event Log says "The scenario ends: Sesk freed, the eggs returned.", then the read-aloud, then "Rewards: " and its `rewards`, then the effects run, each change caused by `ending sesk_freed`, and what they set off happens. Then the scenario ends. An effect which fails halts the tick, and the scenario has not ended, so nothing is half given
* **Its effects** have no `self`; they read the world, as `entity.<key>` and `seated()`
* **After the end**, only an action with `after_end = true` is offered or taken, so a party can share out what it found, as a fifth edition game's party's treasure lets it. No command or ask is run or offered to the GM either (see Commands in docs/engine/gm.md): the GM edits the world, or starts the next chapter
* **Experience in the Log**: a procedure which changes the world says nothing of itself, so a game which wants the Log to say what a reward gave has the procedure emit an event, and a rule on it say it. A fifth edition game's `gain_xp` does, so "Wren gains 100 XP." is a line for each character an ending rewards, as it is for the GM's Award experience
* `label` is required; `read_aloud`, `notes` and `rewards` are templates with no `self`, which read the world as it is when they are shown (see Words read as they are shown, below), and `likely` is a condition. A game system cannot declare an ending: how a story ends is the scenario's
* **What `charming-rpg check` refuses**: an ending with no `label`; `end_scenario` with neither `message` nor `ending`; an `ending` which is not one of the scenario's; an effect reading `self`. It warns of an ending nothing can reach: no rule ends the scenario with it, and with `gm = "auto"` no GM will choose it, saying so first in a GM's words, then what to write
* **Rewards chosen**: an effect which is a call to a procedure with a `label` (see Procedures offered as rewards in docs/dsl/procedures.md), given to each character in a seat, `for_each = seated()` with the entity parameter `= each`, or to one entity, `= entity.<key>`, with the rest of its values written out, is one the page can make with a form, and reads back (`charming_rpg_dsl::chosen::Reward`). An effect which does more, such as one with a `when`, is written in the blocks or the text
* **One of them, the GM's choice**, is no reward: a reward for one character the GM picks goes into the party's treasure, which the party shares out after the end (the user, 2026-12-20)
* **The next chapter reads it**: `previous_ending()` is the key of the ending the chapter follows from, as text, e.g. `"sesk_freed"`: the one the last chapter reached, unless the GM chose another as they started it, or `null` after an ending with none, a chapter started before the last ended, or in the first chapter. So a chapter's rules on `engine.chapter_started` can start it differently for each, as Duel Rematch does after Duel Night (`web-tests/content/scenarios/duel_rematch`):

```hcl
scenario "duel_rematch" {
  # ...
  follows = { scenario = "duel_night", endings = ["red_wins", "a_draw"] }
}

rule "red_is_cheered" {
  on   = engine.chapter_started
  when = previous_ending() == "red_wins"

  message = "The crowd chants Red's name."
}
```

* **`follows`**, optional on the `scenario` block, names the scenario it is written to follow, by its id, and the keys of the endings of it it reads. A chapter's scenario is loaded alone, so a key is text, not a reference, and `follows` is what catches a renamed ending: `charming-rpg check` refuses `previous_ending()` compared with text `follows` does not list, at its line, with those it does, and `charming-rpg check --after` warns of a key `follows` lists which the earlier scenario has no ending of, or of an earlier scenario which is not the one it follows. Without `follows`, nothing is checked. `follows` needs both, the scenario's id in quotes and a list of keys in quotes, each said once
* **The GM's say**: as the next chapter starts, the GM is shown the ending reached, and may choose it to follow another of the old scenario's endings, or one `follows` lists, or none, whatever the last reached, e.g. a table which ends with none and decides afterwards how the story went. The choice is on the Timeline, and choosing changes no reward: the old scenario's rewards were given, or not, as it ended (see Ending the scenario in docs/engine/worlds.md)
* **A world restarted plays its scenario again**, and can end another way. A scenario ends once
* Not built: endings in a game system, asking for an ending as the next chapter starts before the scenario has ended, and the rest (see What MVP 45 left in BACKLOG.md)
