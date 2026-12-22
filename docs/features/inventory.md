# Inventory and Equipment

Part of [Charming: the features](../../FEATURES.md), which lists every section.

## Activation States

Activation States are defined in the game definition language, not built into the engine, so each game system can describe its own (e.g. a fifth edition game's attunement, armour which must be donned, a cyberware implant which must be powered). The draft specification is in STATES.md.

* A game system defines, for each entity type which needs them
  - The Activation States, e.g. stowed, carried, held, worn, attuned
  - Whether states are exclusive (an item is either stowed or carried) or can be combined (an item can be worn and attuned at the same time)
  - The transitions between states, each with
      - Prerequisites, as conditions in the game definition language (e.g. "attuned requires worn", "held requires a free hand")
      - Costs, as an Action or against a Budget (e.g. drawing a weapon costs a free interaction, attuning costs one of three attunement slots)
      - A Duration where the transition takes time (e.g. donning heavy armour takes 10 minutes, attuning takes a short rest), in which case the transition is an Extended Action (see Abilities)
      - Whether the transition can be blocked by a rule (e.g. a cursed item cannot leave the worn state)
  - The default state of new instances (e.g. carried)
* Rules, Attribute Modifiers, Actions and Watchers attached to an entity declare which Activation States they are active in, as a condition over the entity's states (e.g. "active when worn and attuned")
* Rules which declare no Activation States use a default defined by the game system for that entity type (e.g. item rules default to "active when equipped")
* Activation conditions may also refer to the holder or the world, using Reference syntax (e.g. "active when worn and holder is raging")
* Activation States are not limited to items: skills, features and statuses may use them too (e.g. a fighting stance which is toggled on and off, a rage which is active or inactive)
* Every transition is an event, so rules and Watchers can react to it (e.g. "when a cursed item becomes worn, EMIT curse revealed")
* Location and Activation State are related but separate: being in an Equipment Slot puts an item in the equipped state, but an item can also change state without moving (e.g. attuning a ring which is already worn)

Illustrative syntax (the game definition language syntax is not yet defined):

```
states item
  stowed | carried | held | worn      # exclusive
  attuned                             # combinable
  transition attuned
    requires worn
    costs budget attunement 1
    takes short rest

item RingOfProtection based on Ring
  slot ring
  modifier AC +1 active when worn and attuned
  modifier saving_throws +1 active when worn and attuned
```

## Equipment Slots

* Equipment Slots are defined by the game system per entity type (e.g. a humanoid has head, body, cloak, two ring slots, main hand and off hand; a horse has saddle and barding)
* Items declare which slots they can occupy, and how many (e.g. a two-handed weapon occupies main hand and off hand)
* Slot conflicts and limits are checked when equipping, e.g. only one suit of armour, at most three attuned items (using a Budget)
* Equipping and unequipping are Activation State transitions, so they can have costs and Durations and can be blocked (e.g. cursed items)
* Statuses and features can add or remove slots (e.g. a creature with extra arms, a polymorphed character who cannot wear armour)

## Containers and Capacity

* Containers can be nested (e.g. a pouch in a backpack in a cart)
* Capacity is measured in a way defined by the game system: weight, volume, item slots, or a combination
* Containers may change how their contents count, e.g. a bag of holding whose contents weigh nothing to the carrier
* Storage away from the character, e.g. a stash at an inn, a mount's saddlebags, a ship's hold. Items in remote storage do not count towards encumbrance and cannot be used until retrieved
* Items in a container are usually stowed, and rules for stowed items are inactive unless they declare otherwise

## Encumbrance

* Carried load is a Derived Attribute, calculated from the items a character carries, including nested containers and the container rules above
* The game system defines encumbrance thresholds, implemented as Watchers which apply and remove statuses (e.g. encumbered, heavily encumbered)
* Encumbrance is optional per game world, as many tables do not track it

## Quantities, Consumables and Charges

* Stackable items have a quantity (e.g. 20 arrows, 3 healing potions), and stacks can be split and merged. Only items from the same Item Definition with identical attributes can stack
* Consumables are used up by Actions, e.g. one arrow per ranged attack, one ration per day
* Charges are a Budget on the item, refilled by events (e.g. a wand with 7 charges which regains 1d6+1 at dawn)
* Items which run down over time (e.g. torches, lamp oil, spell components with a limited life) use Durations, and light sources tie into map lighting (see Maps)
* Durability, breakage and repair, for game systems which use them

## Item Definitions and Instances

* Item Definitions are part of the game system or scenario; Item Instances are created from them in the game world
* Definitions may be based on other definitions and add or override attributes and rules (e.g. "Flame Tongue Longsword" based on "Longsword")
* Changes to an Item Definition (e.g. a game system update) apply to all instances, unless an instance has its own override for that attribute (see Content Management for migrations)
* Unique named items (e.g. "Sting") and interchangeable items (e.g. a copper piece) are both supported; interchangeable items are usually stacks
* Each instance keeps a history from the Timeline: who has held it, where it was found, what it has been used for

## Currency

* The game system defines currencies and denominations with conversion rates (e.g. 10 copper = 1 silver, 10 silver = 1 gold)
* Coins may have weight, depending on the game system
* Making change and converting between denominations automatically, optionally with a fee (e.g. a money changer)
* Personal purses for characters, and a shared treasury for parties

## Transfers and Trading

* Items can be given, dropped on the map, picked up, looted from containers or defeated NPCs, and stolen
* Permissions control who can move which items, e.g. a player may take items from their own character's inventory and from party storage, but not from another player's character without consent
* Trades between characters are atomic: both sides choose what they are offering, both confirm through a Prompt, and either everything changes hands or nothing does
* Moving an item out of an Equipment Slot first transitions it out of its equipped Activation States, applying any costs and blocks
* Loot splitting for parties: by GM decision, by rolls, by turns (round robin), or by need and greed; currency can be split evenly
* In-world ownership is separate from possession, e.g. the party's tent is carried by Boris but owned by the party; stolen items remember their rightful owner

## Shops and Economy

* Merchant NPCs with stock, buy prices and sell prices, which can be generated from the game system's item prices and the scenario's settings
* Prices may be modified by rules, e.g. haggling checks, reputation, location
* Merchants have limited funds and stock, which can restock over time
* Crafting recipes, turning items, currency and time into new items, for game systems which have them

## Inventory Views

* Inventory View Panels show items grouped by container and Equipment Slot, with drag and drop between containers, slots, characters, party storage and the map
* Sorting and filtering, e.g. by type, weight, value, or "usable now"
* Carried load and slot use shown against their limits
* The Inventory Item Panel shows the item's Activation States and which of its rules are currently active or inactive, and why
* Equip, unequip, attune and use controls, which submit the corresponding Activation State transitions or Actions as events
