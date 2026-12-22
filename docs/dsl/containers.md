# Lists and Containers

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

There are two different kinds of list, and they behave differently

| | Container or slot (e.g. `inventory`, a backpack's contents) | List attribute (e.g. `EXITS`, `TAGS`) |
|---|---|---|
| Holds | Entities physically inside it | Values, or references to entities |
| Can one entity be in several? | No; every entity has exactly one `location` | Yes; the Cave can be in several places' `EXITS` |
| Changed by | `move` only, which changes the moved entity's `location` | `set` (and `add_value` and `remove_value`, if added; see Lists, containers and messages in BACKLOG.md) |
| Part of the location tree | Yes, so events propagate through it, and later it counts towards carried load | No |
| Naming | Lower case: `self.inventory` | Capitals: `self.EXITS` |

The engine rejects `set` or `change` on a slot or container at load time, with an error suggesting `move`.

A container can also be an item, which nests containers in the location tree (e.g. a stone in a backpack in Uugh's inventory, where the stone's `location` is the backpack)

```hcl
entity_type "backpack" {
  extends = item

  container "contents" {
    holds = item
  }
}
```

`contents(e)` returns only what is directly inside `e`. Everything inside, at any depth, is not built (see Lists, containers and messages in BACKLOG.md).

## Who sees into a container

A slot or container can say who sees into it, as an entity type says who sees its attributes. A hand is its holder's, and a discard pile everyone's:

```hcl
container "hand" {
  holds            = card
  contents_visible = viewer == self   # self is the entity with the hand
}
container "discard" {
  holds            = card
  ordered          = true
  contents_visible = true
}
```

* An entity in a slot or container which has `contents_visible` is seen by those the container lets see in, and by those its own `visible` lets see it, if its type has one. Elsewhere, its own `visible` alone decides
* An ordered container's order is still only shown as `order_by` allows (see Cards and decks on the page in docs/page/playing.md)
* `contents_visible` is read for each viewer as `visible` is, so how Visibility is worked out is unchanged (see Visibility in docs/engine/visibility.md)

## Decks

A deck is a container with `ordered = true`, and its cards are ordinary entities (see Decks and making entities in docs/engine/decks.md).

```hcl
entity_type "card" {}

entity_type "character" {
  container "deck" {
    holds   = card
    ordered = true                # it has a top and a bottom
    discard = self.discard        # optional; where a card drawn goes
  }
  container "discard" {
    holds   = card
    ordered = true
    contents_visible = true       # everyone sees the discard pile
  }
  container "hand" {
    holds    = card
    capacity = 5 + self.EXTRA_CARDS  # at most this many
    contents_visible = viewer == self
  }
}

# The start of a run: everything back in the deck, shuffled, and a new hand
rule "start_run" {
  applies_to = character
  on         = event.run_started

  effect "shuffle" {
    container = self.deck
    gather    = [self.hand, self.discard]
  }
  effect "draw" {
    from   = self.deck
    to     = self.hand
    until  = 5
    refill = self.discard
  }
}
```

* **`discard`**, of an ordered container alone, names another ordered container which holds the same cards, with `self` the entity which has the deck, as `capacity` reads it. A card the GM asks a player to draw goes onto it (see The GM's own asks in docs/engine/gm.md), and the deck is gathered again from it, shuffled, when it runs out. A `draw` from the deck with no `refill` refills from its `discard`, as if it named it, unless the draw's `to` is the discard itself. `charming-rpg check` refuses a `discard` on a container which is not ordered, one naming what is no ordered container, e.g. "`discard` must be an ordered container, and `hand` is not", and one naming the deck itself
* `self.deck` lists the cards top first, so `self.deck[0]` is the top card, and `length(self.deck)` is how many are left
* A card moved in goes to the bottom, so a discard pile lists its oldest card first. Cards which start in an ordered container, at the start of a scenario, are in creation order until it is shuffled
* `contents()` and selectors keep to creation order (see Ordering in docs/dsl/language-rules.md), so an author who wants a deck in order names the container
* Only containers can be ordered. A slot holds one entity, so it has no order
* `self.deck[0]` of an empty deck is an error, as for any list. Use `first(self.deck)` where it may be empty
* A table deck is a container on an entity which belongs to no character. Picking a chosen card from a discard pile is an action whose `input` lists the pile and which uses a `move`

`capacity` is how much a container holds, worked out each time something goes in: by default, a number of entities, and with a `size`, a total of sizes (see Sizes). It is an expression, with `self` as the entity which has the container, so an item can change it. It must give a whole number, 0 or more. A `move` into a full container fails, and a `draw` stops. A GM's edit into a full container is refused, as a `move` is, unless the container may be overfilled. If `capacity` falls below what is held, nothing is removed. A scenario which starts a container over a `capacity` written as a plain number, with no `size` or `overfill`, is an error from `charming-rpg check`; a `capacity` which reads `self`, or a container which counts by size or may be overfilled, is worked out in play, and is not checked against what a scenario starts with.

A Derived Attribute which reads a slot or container's contents is recalculated whenever an entity moves into or out of it (see Dependency analysis in docs/dsl/load-time-checks.md).

## Sizes

A container can count what it holds by how much each thing takes, a weight or a number of slots, in place of counting things. `size` is an expression, read for each thing held, with `self` as the entity which has the container and `each` as the one held. It gives a whole number, 0 or more, and 1 where the container says none.

```hcl
entity_type "item" {
  attribute "SLOTS" {
    type    = number
    default = 1
  }
}

entity_type "mouse" {
  container "pack" {
    holds    = item
    capacity = 6                  # six slots' worth
    size     = each.SLOTS         # a coil of rope takes two
    overfill = true               # a mouse may carry more, and is then encumbered
  }
  derived "ENCUMBERED" {
    value = over(self, "pack")
  }
}
```

* **`capacity` is then a total of sizes.** A `move` into the container, a GM's edit and a `draw` are refused when what is held and what comes in would take more than `capacity`: "`pack` of Pip holds at most 6: it holds 5, and Rope takes 2 more". A thing which alone takes more than `capacity` never fits. A thing of size 0 always does
* **A size is read when it is asked for**, not stored, so a thing which grows takes more of its container at once. Nothing is moved out when it does, as when `capacity` falls
* **`overfill = true`** says the game lets the container be filled past its `capacity`, where being over it is a state, not a refusal (e.g. an encumbered mouse can still pick things up). Nothing is refused for room, whatever the sizes. `charming-rpg check` refuses `overfill` on a container with no `capacity`, as there would be nothing to be over
* **Reading how full it is**: `used(e, "pack")` is the sum of the sizes of what `e`'s container holds; `capacity_of(e, "pack")` is its `capacity`, or `null` if it has none; `over(e, "pack")` is whether it holds more than that. The container is named in quotes, and `charming-rpg check` holds the name to a container of the entity's type. They read the contents and each size as a Derived Attribute reads them, so `ENCUMBERED` above is recalculated when something moves in or out, when a thing's `SLOTS` changes, and when `capacity` does
* `size` on a container with no `capacity` is warned of by `charming-rpg check`, as nothing counts it against a limit; `used` still reads it
* The page shows a container's fullness where the GM's list groups what a thing holds, "Pack: 7 of 6 (over)", and each thing's size beside it (see The GM's table on the page in docs/page/gm-screen.md). A sheet shows it with a `stat` which reads `used` and `capacity_of`

## Filling several slots

A thing may fill more than one slot of its holder: a two-handed weapon both hands, light armour a body slot and the off hand. The slot it goes in says which others it also fills, with `spans`, an expression read with `self` as the entity which has the slot and `each` as the thing put in. It gives a list of the names of other slots of the same entity, in quotes, and an empty list for a thing which fills only the one.

```hcl
entity_type "mouse" {
  slot "main_paw" {
    holds = item
    spans = each.TWO_HANDED ? ["off_paw"] : []
  }
  slot "off_paw" {
    holds = item
    spans = each.TWO_HANDED ? ["main_paw"] : []   # the same weapon, held the other way about
  }
  slot "body_1" {
    holds = item
    spans = each.ARMOUR == "heavy" ? ["body_2"] : each.ARMOUR == "light" ? ["off_paw"] : []
  }
  slot "body_2" {
    holds = item
  }
}
```

* **One location.** The thing is located in the slot it was put in, and nowhere else. The others it fills read as taken by it: `self.off_paw` is the axe while the axe is in `main_paw`, so a condition `self.off_paw == null` is false, a sheet's figure shows it in both, and `contents(self)` lists it once
* **A move in takes them all, or none.** A `move` (or a GM's edit or drag, which are checked as a move is) into the first slot is refused if any other slot it fills holds something, or something else fills it, is closed by a status, or does not hold the thing's type. The reason names both: "Axe fills `off_paw` as well as `main_paw`, and Pip's `off_paw` already holds Shield". Nothing is put out of the way for it: an action which should swap a shield for an axe moves the shield out first, in an earlier `move` of the same action. The GM can move the shield out, and the axe in, as two edits
* **A move into a slot which another thing fills** is refused the same way, "Pip's `off_paw` is filled by Axe, which is in `main_paw`"
* **A move out frees them all**, whatever moves it: a `move`, a GM's edit, a thing removed from the world. A move from one slot to another is checked afresh for the new slot
* **What it fills is worked out as it goes in**, with `each`'s values as they are then, and kept until it is moved. A change to the thing afterwards does not change what it fills
* A slot may name only slots of its own entity's type, not itself and not a container. `charming-rpg check` reports a name which is not a slot of the type, "`spans` names `off_hand`, but a mouse has no slot of that name" with the slots listed, and a `spans` which is not a list. Names which are only worked out in play, e.g. a text attribute, are held to the same in play, with an error on the Timeline
* **What starts in a slot** in a scenario fills the others as it would have been moved in. `charming-rpg check` does not hold a scenario's start to them: two things which start in slots one of them fills are both kept, each reading in the slot
* **Only the slot it is put in must hold the thing's type.** The slots it fills as well are only taken, so a shield slot may span a hand slot which holds weapons. A slot which a thing of another type fills reads as that thing, so a rule which reads it as the type it holds should narrow it first (a fifth edition game's `off_weapon` reads the off hand as a weapon only if it is one and is not the main hand's)
* A fifth edition game uses it for hands: a two-handed weapon in `main_hand`, and the `shield` slot, fill `off_hand`
