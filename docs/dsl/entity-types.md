# Entity types and attributes

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

```hcl
entity_type "<name>" {
  extends  = <entity type>          # optional; inherits everything from the parent
  abstract = true                   # optional; no entities of this type can be created
  label    = "Dungeon room"         # optional; its name as said to people, its key spoken if none: `dungeon_room` as "Dungeon room"
  short    = "Somewhere to explore."   # optional; one line, always shown where the type is chosen
  help     = "A fight is played out on its map."   # optional; more, shown on request
  party_store = true                # optional; what the party holds together, as a fifth edition game's treasure: the GM's Party tab shows it and gives to it as to a character
  commanded_by = self.OWNER         # optional; who gives its entities their orders (see Commanded entities in docs/dsl/maps.md)
  companion = true                  # optional; its entities go with whoever commands them: a library character carries them (see Companions in docs/dsl/choice-processes.md)
  visible  = !self.CONCEALED        # optional; who can see these entities, besides the GM (see Who can see)
  attributes_visible = false        # optional; who can see their attributes, unless an attribute says
  acts     = !self.STUNNED          # optional; whether one can act now, for its actions and reactions (see Who cannot act)
  defaults = { SIDE = "monsters" }  # optional; its own defaults for attributes it inherits (see Defaults of a type's own)

  attribute "<name>" {
    type    = number                # number, string, bool, point, region, status, enum, an entity type (e.g. being), definition, definition(<entity type>), set(<type>), list(<type>)
    values  = ["a", "b"]            # enum, or set(string) or list(string): the only values it may hold (see Fixed values)
    default = 0                     # optional; attributes without a default must be set on every entity. An entity type's may be null
    label   = "Display name"        # optional
    hidden  = true                  # optional; not shown in views
    visible = viewer == self        # optional; who can see it, besides the GM (see Who can see)
    logged  = true                  # optional; changes are shown in the Event Log. A condition, read as `visible` is, says who is told, besides the GM: `logged = self.SIDE == "party"`
    seat    = true                  # optional; it belongs to the seat, so a library character brings no value for it (see Decks and making entities in docs/engine/decks.md)
    written_by = "player"           # optional; text its player may write, as well as the GM, e.g. notes, in a world and on a library character's sheet (see Sheets in docs/dsl/sheets.md)
    short   = "Keeps you standing."  # optional; one line, always shown where it is chosen (see Choice processes in docs/dsl/choice-processes.md)
    help    = "Each point adds 2 Stamina."  # optional; more, shown on request
    section = "Abilities"           # optional; the section of the editor's form it is in (see Forms derived from the game system in MVP44.md). It changes nothing in play
    folded  = true                  # optional; the editor's form folds it, with the rest of its section if all are folded, until opened: a rare field. It changes nothing in play
    max     = self.MAX_COOL         # optional, a number's; the most and least it may be, read on the entity
    min     = 0
    unpaid  = "${self.name} has no Mana left."   # optional; a template, read on the entity which pays, said when a cost of it cannot be paid, in place of "Mana: needs 2, has 1" (see Costs in Abilities)
    refill {                        # optional; a budget, which fills again
      on = [engine.turn_started, round_passes]   # events sent to it, or to every entity
      to = self.SPEED               # optional; else its max, else its default
    }
  }

  derived "<name>" {
    value  = <expression>           # recalculated automatically; cannot be changed by effects
    label  = "Display name"
    hidden = true                   # optional; not shown in views, e.g. a value used only to work out others
    visible = false                 # optional; who can see it, besides the GM (see Who can see)
    short   = "..."                   # optional, as on an attribute
    help    = "..."
  }

  slot "<name>" {                   # holds at most one entity, e.g. a hand
    label = "Main hand"             # optional; said wherever the slot is said; its key spoken if none, `main_hand` as "Main hand"
    holds = <entity type>
    contents_visible = viewer == self   # optional; who sees what is in it, as for a container
    record   = true                 # optional; it holds what an entity was made by, not what it carries (see below)
    spans    = each.TWO_HANDED ? ["off_hand"] : []   # optional; the other slots what is put in it also fills (see Filling several slots in docs/dsl/containers.md)
  }

  container "<name>" {              # holds any number of entities, e.g. an inventory
    label    = "Pack"               # optional; as a slot's
    holds    = <entity type>
    ordered  = true                 # optional; it has a top and a bottom, e.g. a deck (see Decks in docs/dsl/containers.md)
    capacity = 5                    # optional; the most it can hold, with `self` as the entity which has it
    size     = each.SLOTS           # optional; how much of `capacity` each takes, `each` the one held; 1 if not said (see Sizes in docs/dsl/containers.md)
    overfill = true                 # optional; it may be filled past `capacity`, and is then over it (see Sizes in docs/dsl/containers.md)
    contents_visible = true         # optional; who sees what is in it, with `self` as the entity which has it
    grants   = true                 # optional; what it holds grants, as a slot's does, e.g. classes (see Advancement in docs/engine/characters.md)
    record   = true                 # optional; as a slot's
  }
}
```

* **`record = true`** says a slot or container holds what an entity was made by, not what it carries: a character's background, species, class, skills chosen, weapon masteries and kit choices, where `pack` and `main_hand` hold gear. It is `false` unless written. It changes nothing in play. The GM's Give an item lists what carried holders hold first, and what record holders hold after, under a heading of their own: still given, so a GM can give a feat or a boon, but not among the gear (see Give an item in PAGE.md). A holder which a GM would give things to as things, such as a school of Duel's boons, is left unmarked. `charming-rpg check` refuses `record` on an `ordered` container, a deck, which is played with and records nothing

Every entity also has these built-in attributes
* `name` - display name (string, may be a text template; see Text Templates)
* `description` - optional descriptive text (string, may be a text template; defaults to empty)
* `location` - the entity it is located in (a place, or the entity whose slot or container holds it)
* `type` - its entity type
* `definition` - the definition it was made from, or `null` for one made from a type alone. No effect changes it, and a status cannot replace it
* `position`, `map` and `facing` - where it stands on a map, which map that is, and which way it faces, changed only by `move`, `walk` and `face` (see Reading a map in docs/dsl/maps.md)

Slots and containers are available as attributes: `self.hand` is the entity in the hand slot (or `null` if it is empty), and `self.inventory` is the list of entities in the inventory.

* **`label`, `short` and `help`** say what a kind of thing is, where a GM chooses one: the Kind of a new place when a game has more than one type of place (see Adding a place in docs/page/gm-screen.md), Add to the world, and a trigger's Who. Each is text in quotes, and optional. `label` is the type's name as said to people, as a slot's is, and its key spoken where there is none. `short` is one line, always shown where the type is chosen, and `help` more, shown on request, as an attribute's are (see Choice processes in docs/dsl/choice-processes.md). **Inherited through `extends`, each on its own: the nearest on the chain applies**, so a type which says nothing is called what its parent is called, and a type which says its own `short` has the parent's `help` still. A type which says none of them is shown as before, by its key spoken, with nothing said of it. `charming-rpg check` holds each to text in quotes, and the engine does nothing with them
* **`party_store = true`** marks a type whose entities are what the party holds together, e.g. a fifth edition game's treasure. The GM's Party tab shows each, drawn by its sheet's `card` in the place `"party"`, and offers the commands which are marked `party` and run on it, as it does for a character, so a GM giving after a fight can give an item or gold to the party's treasure as to a character. Inherited through `extends`

## Fixed values

A `set(string)` or `list(string)` attribute may say `values`, the only items it may hold, e.g. a creature's skills:

```hcl
attribute "SKILLS" {
  type   = set(string)
  values = ["Acrobatics", "Animal Handling", "Arcana"]   # and the rest
}
```

* **Each item must be one of them, exactly, case and all.** `charming-rpg check` reports an item which is not, in a table's CSV cell (at its file, line and column, "`Percepton` is not one of the values of column `SKILLS`", with "did you mean `Perception`?") and in a value written in HCL; it says the values in the message, if there are eight or fewer. `values` of an `enum` is held to the same
* **Each value is listed once**, and is text in quotes. `values` on any other type is an error. It is declared with the attribute; there is no way to name a list once and share it between attributes, so an attribute with the same values repeats the list
* **A table's column** says it as an attribute does. A column which is an attribute of the table's `type` has its attribute's values, so it needs no `column` block
* **In play**, an effect which sets the attribute, or adds to it, to an item not among them halts the tick with the error "`SKILLS` is a set of any of ..., but \"Percepton\" is not one of them", recorded on the Timeline as any other type error is. The same input always gives the same answer, as the values are fixed when the game system is loaded
* **The Editor** offers them: a field for such an attribute is chosen from them, as chips, with completion; an item already in a row which is not among them is marked, with this message, and can be removed

## Defaults of a type's own

An attribute is declared once, on the type which has it first, and the types which extend it inherit it, its default too. A type may give an attribute it inherits a default of its own with `defaults`, so its entities need not each say it, and one made in the workshop with the field left empty takes it. E.g. A fifth edition game's creatures stand with the party, and its monsters with the monsters:

```hcl
entity_type "creature" {
  attribute "SIDE" {
    type    = string
    default = "party"
  }
}

entity_type "monster" {
  extends  = creature
  defaults = { SIDE = "monsters" }
}
```

* **The nearest on the chain applies**: a monster's entity takes "monsters", as does one of a type which extends `monster` and says nothing, and one which gives its own `defaults` takes that. A type may give a default to an attribute which has none, and its entities then need not give a value for it
* **What is written comes first**: a value an entity or its definition gives is its own, as before; the type's default is for what neither gives. It is the default wherever one is read: an entity made as the world starts, by an effect or by the GM, `reset`, a budget's refill to its default, a library character joining, the workshop's form saying what a field left empty takes, and Explain saying where a value came from
* **Written as a default is**: a value which is not worked out, e.g. `"monsters"`, `3` or `false`
* `charming-rpg check` holds each name to an attribute the type inherits, once, refusing one the type declares itself (which gives its `default` in its own `attribute` block), and holds its value to the attribute's type, as an attribute's `default` is held

## Who cannot act

A creature which is stunned, asleep or dead cannot take actions, whatever else is true of it. Write it once on its type, and it need not be repeated in every action's `when`, where a forgotten one is a bug:

```hcl
entity_type "creature" {
  acts = !incapacitated(self)     # optional; whether one of these can act now
}

action "death_save" {
  actor  = creature
  unable = true                   # optional; may be taken by one who cannot act
}
```

* **`acts`** is a condition of `self`, read when an action or reaction is listed, offered or taken. A type which `extends` the type inherits it, and a subtype may give its own. The nearest on the chain applies. With none, every entity of the type can act
* **What answers to it**: every action whose `actor` is of the type, and every reaction of such an entity, whether offered to a seat or taken by the rules for `unplayed`; and a held action when it fires. Not rules, watchers, roll modifiers, statuses' rules or zones: a creature which cannot act still has its armour's value, and its statuses still run. Not the turn itself: `turns { acts = ... }` is separate (see Turns in docs/dsl/turns.md)
* **`stops_acting = true`** on a status (see Statuses in docs/dsl/statuses.md) says its target cannot act while it lasts, for any type, with or without an `acts`. It is what gives the reason: an action of one it stops is listed unavailable as "Nettle cannot act now: Insensible. WIL is zero. It ends when WIL is above zero." (the status's label, then its `description` if that is one line, so a description says how it ends where its game says; a long one, a rule's paragraphs, is read on the status itself, where a sheet shows it), and a status of the game which stops acting shows wherever a sheet shows conditions, by `instance.stops_acting`. `acts` alone, being a condition, says no reason beyond "cannot act now"; a game which wants one marks the statuses in it
* **`unable = true`** on an action or a reaction lets one who cannot act take it, e.g. a reroll the game does not count as an action. Its own `when` and `require` still apply
* **Listed, not hidden**: an action of one who cannot act is listed as unavailable, with the reason "<name> cannot act now", and which statuses stop it where they say (`stops_acting`), before any failing `require`, as in Action availability. A reaction is not offered, and does not fire
* **The GM can override it**: a `command` of the game, and the GM's own tools, do not answer to `acts`. The GM acting for a player is the player's character acting, so `acts` applies to it. A commanded creature (see Commanded entities in docs/dsl/maps.md) answers to its own type's `acts`, not its commander's
* `charming-rpg check` holds `acts` to a condition of `self`

## Who can see

`visible` is a condition on an attribute, a derived attribute, an entity type, a panel or a view, saying who can see it besides the GM. What a viewer may not see is never sent to them (see Visibility in docs/engine/visibility.md).

```hcl
entity_type "being" {
  attribute "LIF" {
    type    = number
    visible = false                 # the GM only
  }
  attribute "NOTES" {
    type    = string
    visible = viewer == self        # that character's player, and the GM
  }
}

entity_type "trap" {
  visible = !self.CONCEALED         # until the rules reveal it
  attribute "CONCEALED" {
    type    = bool
    default = true
    hidden  = true
  }
}
```

**Most things are public**: with no `visible`, everyone sees it, as players usually see everything at a table. The usual exception is a whole kind of thing, such as the sheets of enemies, so a type can set the default for its attributes:

```hcl
entity_type "creature" {
  extends            = being
  attributes_visible = false        # its sheet is the GM's

  attribute "SIZE" {
    type    = string
    visible = true                  # but anyone can see this
  }
}
```

* An attribute's own `visible` comes first, then the nearest `attributes_visible` on the type of **the entity**, not of where the attribute was defined. So `LIF` on a shared `being` is private on a `creature` and public on a `character`
* `attributes_visible` covers attributes and derived attributes. It does not hide the entity: the creature is still there, with its name. That is the type's `visible`, which is inherited; the nearest one applies
* A panel or a view says who it is for in the same way, and reads `viewer` and `subject`, e.g. `visible = viewer == subject`. A panel which cannot be seen is left out of its view. A view which cannot be seen is not there: `404`, the same as one which does not exist, and it is not named in the list of views. `look` uses the first view the viewer can see
* **To write a secret into text**, put it in a panel only the GM can see:

```hcl
panel "gm_notes" {
  kind    = "summary"
  text    = "It has ${subject.LIF} Life left."
  visible = false                   # the GM only
}
```

* `self` is the entity, and `viewer` the character looking, or `null` for a player with no character yet. `visible` is checked at load time like any expression
* **The rules change what is visible by changing attributes**, as they change anything else, so revealing something needs no new effect, and it is on the Timeline. The GM exposes a mob's sheet by editing an attribute, e.g. with `attributes_visible = self.REVEALED`
* `hidden` is different: it means no sheet shows it, to anyone, the GM included
* There is deliberately no policy language: `visible` is one expression, with no roles, grants or rule sets of its own. What makes something secret, such as a trap's `CONCEALED`, is the game's own attribute
* What a slot or container lets be seen inside it is its `contents_visible` (see Who sees into a container in docs/dsl/containers.md)

## Explain

Any attribute or derived attribute can be asked why it has its value: what it read, the bonuses and finals of statuses, and for a stored value its changes on the Timeline (see Explain in docs/engine/explain.md). Nothing is added to the language: a game makes its explanations read well with labels, `short`, and formulas in plain steps (see SCENARIO_DESIGN.md).

## Definitions as values

An attribute can hold a definition, so a shop can say what it sells, or a spot what stands there if nobody fills it:

```hcl
attribute "ITEM" {
  type    = definition          # any definition; or definition(card), only of that type
  default = null
}
```

In an entity or definition, the value is written bare, `ITEM = sprint`, or in full, `definition.sprint`, and `charming-rpg check` refuses one of the wrong type. `definition(<entity type>)` takes definitions of that type, or of a type which extends it. A definition compares by identity, and reads as its name in text (see References to blocks in docs/dsl/language-rules.md).
