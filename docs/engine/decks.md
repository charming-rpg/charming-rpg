# Decks and making entities

Part of [How a World Runs](../../ENGINE.md), which lists every section.

The language is in Decks in docs/dsl/containers.md, Effects in docs/dsl/effects.md and Expressions in docs/dsl/expressions.md.

* **A deck is a container**: an ordered container of ordinary entities, so rules, views, selectors, statuses and the Timeline already work on its cards. It is not a new kind of thing with storage of its own
* **Decks are stable**: a shuffle uses only the world's seeded generator, and gives the same order on every computer, every run and every replay
* **Every shuffle can be explained**: the Timeline holds the order each one gave
* **Secrets stay secret**: the order of a deck and what is in a hand never reach a player who may not see them (see Who sees a deck)
* **Nothing changes until content asks**: a container which does not say `ordered` or `capacity` works as any container does
* **A card moved in goes to the bottom**, always. A deck's order is read only through the container, as `self.deck`: `contents()` and selectors keep to creation order
* **Table decks** are containers on an entity which belongs to no character. Such an entity can stand on a map because nobody chooses from it directly: what is on a map with no position is in the GM's tray, and a player cannot choose it
* **Capacity**: a GM's edit which would put something in a full container is refused, as a `move` into one fails. Capacity counts by `size` where the container says, and a container may be `overfill`ed, and slots may be filled together by one thing (see Sizes and Filling several slots in docs/dsl/containers.md). A move which fills several slots is recorded as one `moved` entry, for the slot it was put in, and the world keeps the others it fills in `spans`; a refusal is the tick's `halted` reason, or the edit's refusal, naming what holds the slot

Not built:
* Putting a card on top of a deck, or at a chosen place in it. A `place = "top"` on `move` could be added without changing what is built
* Peeking and reordering, e.g. looking at the top three: `slice(self.deck, 0, 3)` in a panel only that player can read does it, until a game needs more
* A shuffle other than a fair one
* Dice pools, which docs/features/dice.md puts with decks. They are not entities
* Sharing a deck's order with a client, so a draw could be worked out in the browser. The server draws

## `shuffle`

* The shuffle is Fisher-Yates, from the last card to the first, using the die roll of the world's generator. The algorithm is written out in `crates/charming-rpg-engine/src/rng.rs`, and pinned by a test, like the dice (see Random numbers in docs/engine/randomness.md)
* With `gather`, everything in the slots and containers named moves into the deck first, in order, each with its own `moved` entry, then it is shuffled
* The Timeline gets one `shuffled` entry with the full order, and the generator's state before and after

## `draw`

* Each card goes from the top of `from` to `to` as a `move`, so it is recorded as one, and sets off what a `move` sets off
* **`until` counts as the effect runs.** Other arguments are worked out before any of the action's effects (see When effect arguments are evaluated in docs/dsl/language-rules.md), so `count = 5 - length(self.hand)` in an action which has just discarded a card would be one short. `until` is not, so "draw back up to 5" is one line
* **With `refill`**, when `from` runs out, everything in `refill` moves into `from`, which is shuffled, and the draw goes on. With none, the deck's own `discard` is its refill, if it declares one and the draw's `to` is not it (see Decks in docs/dsl/containers.md). A game whose discard pile does not go back into its deck leaves both out
* **A draw is never an error for running out**: it stops when there is nothing to draw and nothing to refill from, or when `to` is full, as running out is ordinary play. The Timeline gets a `drawn` entry, saying how many were asked for, how many came, and why it stopped
* `until` and `count` together are a load error. `from`, `to` and `refill` must all be different, or the draw would never end; that is an error too

## `create`

```hcl
effect "create" {
  definition = definition.leap
  to         = self.deck
  then       = card_bought

  values {
    WORN = true
  }
  args {
    buyer = self
  }
}
```

* **`then` is how rules find it.** Effect arguments are worked out before any effect runs, and values are set once (see Language limits 2 in docs/dsl/language-rules.md), so an action cannot name what it has just made. The new entity is the event's target, and is `self` in a rule with `applies_to`
* **It is made, then moved**, by the same `move` as ever: what a container holds, `capacity`, a closed slot, its place in a deck, and anything listening for a move. If that fails, the tick halts and rolls back, so nothing is left behind
* **`becomes`**: a condition already true of a new entity does not fire, as at world creation (see Watchers at world creation in docs/dsl/language-rules.md). It fires when it next goes from false to true. So `then` is also for what is true from the start, e.g. a stock obstacle made in plain sight, which otherwise stays face down
* **It has no key.** Rules cannot name it as `entity.<key>`: only a scenario's entities have one. It is numbered after everything which exists, so the same on every run. Carried with a character into the next chapter (see Chapters in docs/engine/worlds.md), it goes too, as anything the character holds does
* **Its name and description** are the definition's, written as templates, so they are worked out when read
* **Its abilities and equipment** come from the definition, as for a scenario's entity (see Abilities in docs/dsl/abilities.md, and Definitions in docs/dsl/definitions.md)
* **A limit**: one tick can make 1000 (`MAX_CREATED`). Rules which go on setting each other off are stopped by this or the limit on Passes, and the tick halts
* A definition is needed. An entity type with no definition has nothing to name it, and a game can always write one
* **How it differs from a GM's edit**: a GM's `Edit::Create` sets nothing off (see An edit sets nothing off in docs/engine/gm.md). A `create` is an effect like any other, and sets off what its `move` and `then` set off. Both make the entity in the same code, and both record `EntityCreated`, with the definition and values
* **What a `create` keeps up**, with `sustain` or `lasts`, is a use, and goes when the use ends (see Uses in docs/engine/statuses.md, and Zones in play in docs/engine/maps.md)
* **`remove`** uses the same code as a GM's removal, so the same things stop it, and the tick halts (see What cannot be removed in docs/engine/gm.md). Whatever refers to an entity has to let go of it first, e.g. by a rule with a higher priority

## Who sees a deck

* **A card's `visible`** decides who can see it, as for any entity (see Visibility in docs/engine/visibility.md). A container's `contents_visible` lets those it names see what is in it, as a hand is its holder's (see Lists and Containers in docs/dsl/containers.md)
* **A deck's order** is not a value on any card. It is held apart from the entities, and no view, sheet or entity record sends it. A card's id says nothing of it, so seeing a card tells nothing of where it was
* **`self.deck` in a panel or view** lists what it lists, as `self.inventory` does. Anyone who can see a card can see that it is there, so a view of a deck shows its cards **in order, top first**, to whoever may see them. To show a player their own deck without its order, a list uses `order_by`, e.g. by name. A deck's cards are normally visible to nobody, and a view shows its `length`
* **The Timeline's order** is only in `shuffled`, and the raw Timeline is for the GM. `shuffled` and `drawn` are not `for_gm_alone`, as a table sees someone shuffling and drawing, and each adds to the numbers a player can see
* `route` reads what is hidden, as `distance` does. A card which shows a route gives that away, and that is for the author to mind

## Decks on the Timeline

* `shuffled`: the container, the order given, and the generator's state before and after
* `drawn`: the two containers, how many were asked for, how many came, and why it stopped, if it stopped short
* `moved` as ever, for each card
* `EntityCreated`: the entity, its definition and the values it was given

## Where a deck's order is kept

`World::places` maps an entity to its place in the ordered container it is in. It is one more key in the `world` table, and `Entity` and the SQL tables do not change. An entity with no place sorts first, then by creation, which is what a scenario's starting order needs: what starts in a deck is in creation order until it is shuffled. Leaving an ordered container clears the place, so what is stored stays small.
