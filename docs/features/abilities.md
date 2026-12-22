# Abilities

Part of [Charming: the features](../../FEATURES.md), which lists every section.

The engine has no built-in notion of spells, powers or any other kind of special ability. Abilities are a generic construct in the game definition language, and each game system defines its own kinds, names, attributes and resource models (e.g. one system's "spells" with ranks and schools, another's "psychic disciplines" with strain, another's "stunts" bought with drama points). Examples below are drawn from a range of game systems and are illustrations, not built-in concepts.

## Ability Kinds and Definitions

* A game system defines one or more Ability Kinds, each with its own name and attribute schema (e.g. a "spell" kind with rank and tradition attributes, a "maneuver" kind with a stance attribute)
* Each Ability Definition specifies
  - Its Ability Kind and attributes
  - Requirements for using it (see Requirements)
  - Costs (see Costs and Resources)
  - Options chosen at the time of use (see Options and Scaling)
  - The Action used to perform it, with its time to use, targeting and Resolution Pipeline
  - The Game Effects it applies, including any Effect Instances, Zones, Temporary Entities or Overlays it creates
* Ability Definitions can be based on other definitions, adding or overriding parts, in the same way as Item Definitions
* The engine does not interpret Ability attributes such as rank, tradition or school; they are ordinary attributes which rules, prerequisites and Stacking Groups can refer to
* Built in MVP 21 (see Abilities in docs/dsl/abilities.md): kinds and definitions, acquired and ready with a limit, abilities granted by what is held in a slot, uses, costs on any action, Recovery Periods, and the list of abilities on a character's sheet. Budgets as a declared form, changing ready abilities through a Choice Process, options with their own costs, and the rest below are not built

## Access: Acquired, Ready and Usable

* The game system decides how an entity gains access to an Ability, using three generic tiers which it can name as it likes
  - Acquired: the entity has the Ability available to it at all (e.g. learned, known, recorded in a book, granted by a patron)
  - Ready: the Ability can currently be used (e.g. prepared, memorised, slotted, attuned). Readiness is an Activation State of the entity's Ability, so its rules are only active while it is ready
  - Usable now: the Ability is ready and its Requirements and Costs can currently be met
* Game systems which do not distinguish tiers can make every acquired Ability always ready
* Changing which Abilities are ready is a Choice Process, which the game system can restrict to certain events (e.g. only after a Recovery Period) and to limits (e.g. a number of ready Abilities per tier)
* Sources: an Ability may be acquired through character progression, an item, a status or a template. The entity's Ability records its source, and loses access when the source is removed or becomes inactive (e.g. an item which grants an Ability only while worn)
* Item-granted Abilities may use the item's own Budgets (e.g. charges) instead of the user's

## Costs and Resources

* Costs are expressions in the game definition language, paid from any combination of
  - Budgets, which may be single pools (e.g. power points) or tiered pools (e.g. a separate pool per rank)
  - Limited uses of the Ability itself (e.g. "3 per Recovery Period")
  - Expending the Ability, so it is no longer ready until readied again
  - Attributes (e.g. health, sanity, stress, corruption)
  - Items consumed or required (see Requirements)
  - Time
  - A roll whose result sets the cost (e.g. strain or drain resisted after use)
* Game system rules define which Budgets can pay which costs (e.g. a higher tier pool can pay for a lower tier Ability)
* The capacity of a Budget may be a Derived Attribute, e.g. combined from several character classes or sources
* The game system defines when costs are paid (usually when the use is declared) and whether they are refunded if the use is countered, interrupted or fails

## Recovery Periods

* The game system defines its Recovery Periods, e.g. short and long rests, dawn, end of scene, end of session, end of round
* Each Recovery Period defines
  - Prerequisites, e.g. a minimum duration, a safe location, food and water, not being interrupted
  - Which Budgets it refills and by how much, which Abilities it makes ready again, and which statuses it removes
  - Whether it opens a Choice Process to change ready Abilities
  - What happens if it is interrupted, e.g. no benefit, partial benefit, or continue later
* Recovery Periods may apply to an individual, a party, or the whole game world, and can be started by players (subject to the GM's approval, if required) or by the GM

## Requirements

* Requirements are conditions in the game definition language on the user, the target and the world, checked when an Ability is declared and optionally throughout its use. The game system names them (e.g. "verbal", "somatic", "material" components, "line of sight", "must be touching the target")
* Examples of conditions a game system might define
  - The user can speak, gesture or move (e.g. not gagged, not restrained)
  - The user has a free hand, or holds a specific item (using Equipment Slots and Activation States)
  - The user has an item of at least a given value, which may be consumed on use
  - The user is not inside a Zone which suppresses this Ability Kind
* A focus item may satisfy some requirements in place of others, as defined by the game system

## Options and Scaling

* An Ability may offer options chosen when it is declared, each with its own requirements and extra cost, e.g. which tier of Budget to spend, extra targets, a larger area, a modifier bought with additional resources
* Options may be enumerated or free parameters (e.g. "radius between 5 and 30 feet")
* All of an Ability's numbers (damage, Duration, range, number of targets, difficulty) may be expressions over its options, the user's attributes and the world, so Abilities scale without separate definitions for each level of power
* The use dialog previews the total cost and outcome range before the player commits

## Use, Failure and Mishaps

* Using an Ability is an Action with a Resolution Pipeline, so all resolution styles are available, including Abilities which always succeed, which need a roll, or which are opposed by the target
* The game system may define graded outcomes for the user's roll, including failure costs and mishaps (e.g. backlash damage, a roll on a Random Table)
* Reactions can respond to an Ability use in progress at any pipeline stage, including countering it before it takes effect

## Extended and Cooperative Use

* An Ability (or any Action) may be an Extended Action, taking several Turns, rounds or a period of Game Time
* While in progress, the user has an in-progress Activation State, with progress shown in views
* The game system defines interruption conditions (e.g. taking damage, moving, losing a requirement) as Watchers or event triggered rules, and what happens on interruption: costs lost, partial effect, or progress kept to resume later
* An Ability may have alternative modes of use with different times and costs (e.g. a slower ceremonial mode which costs no resources)
* Cooperative use: several entities may contribute to one use, each paying part of the cost or adding to the roll, as defined by the Ability

## Effect Instances

* Every lasting result of an Ability (or any Game Effect) is an Effect Instance entity, recording its source Ability, user, targets, options used, Duration, Stacking Group and Visibility
* Effect Instances can be targeted by Actions and rules: ended, suppressed (temporarily inactive while their Duration continues), extended, copied, moved or transferred
* Effect Instances appear in views on the entities they affect, with source and remaining Duration, subject to Visibility (e.g. a hidden curse is not shown to its victim)
* Ending an Effect Instance ends everything which depends on it, e.g. its Zones, Temporary Entities and Overlays, generating an event for each

## Sustained Effects

* An Effect Instance may require its user to sustain it. The game system defines the sustain mechanism, using generic building blocks
  - A limit on how many effects an entity can sustain at once, as a Budget
  - An upkeep cost paid on an event (e.g. each round, each hour)
  - Break conditions, as Watchers or event triggered rules (e.g. a check when the user takes damage, ending automatically when the user is incapacitated)
* The user can choose to stop sustaining an effect at any time, which ends it
* Views show each entity's sustained effects, with a control to end each one

## Zones

* A Zone has a shape (using area of effect templates), a position on a map, and a lifetime tied to its Effect Instance
* Zones may be fixed, or attached to an entity so they move with it (e.g. an aura)
* Zone rules trigger on entering, leaving, starting or ending a Turn inside, or each movement step through it
* Zones may change the map: block movement or line of sight, change movement cost, add or remove light, suppress certain Ability Kinds
* Zones have Visibility, so they can be hidden (e.g. a trap or a ward the players have not detected)

## Temporary Entities

* Effect Instances can create entities (creatures, items, map objects) which exist only while the Effect Instance lasts
* The Ability defines the Temporary Entity's Owner and Controller (e.g. owned by the user's player, controlled by the GM until bound)
* Temporary creatures can join an Encounter, taking a place in Initiative as defined by the game system
* When the Effect Instance ends, its Temporary Entities are removed wherever they are (e.g. a conjured item vanishes from whichever inventory holds it), unless the Ability marks them as permanent

## Overlays

* An Overlay replaces, keeps or combines each of an entity's attributes, rules, Abilities, Actions and Equipment Slots, as specified by the Ability (e.g. take the new form's physical attributes, keep the original's mental attributes)
* Several Overlays can apply to one entity, applied in an order defined by the game system
* Changes to stored attributes while an Overlay is active are applied to the Overlay or to the underlying entity, as the Overlay specifies (e.g. damage taken in another form)
* Removing an Overlay restores the underlying entity, applying the Overlay's carry-over rules (e.g. damage beyond the form's health carries over to the original)
* What happens to equipped items when an Overlay removes or changes Equipment Slots is defined by the Overlay (e.g. merged into the new form, dropped, or worn if they fit)
* Overlays are also used for disguises, possession and temporary templates (e.g. becoming undead)
* A character can instead be swapped for another entity for a while, with its seat moving to the form and the character set aside (e.g. two characters exchanging bodies). Overlays are built as statuses, as far as Statuses in docs/dsl/statuses.md says (Statuses in docs/engine/statuses.md's Overlays were replaced), and swap is built, as far as Swap and possession in docs/engine/seats.md says

## Perception and Illusion

* An entity may be marked as not real (an illusion), and each character has a belief state towards it: deceived, suspicious or disbelieving
* Views are filtered by the beliefs of the characters a User controls, so a player whose character is deceived sees the illusion as real
* Interacting with an illusion is resolved by the game system's rules (e.g. an attack passes through it and prompts a check to disbelieve)
* Disguises present different attribute values to different observers (e.g. a different name, appearance or apparent allegiance), using an Overlay which applies only to perception
* Detection effects grant a character Visibility of hidden entities, attributes or Effect Instances for their Duration (e.g. sensing magic, seeing invisible creatures, reading surface thoughts)
* The GM always sees what is real, with markers showing illusions, disguises and who believes what

## Control Effects

* An Effect Instance can change an entity's Controller, or restrict which Actions it can take, for its Duration, without changing its Owner
* Partial control (e.g. a compulsion to follow a single command) is a Prompt to the original Controller with restricted options, or an Action chosen by the controlling entity's User
* When the effect ends, control returns to the previous Controller, generating an event

## Freeform Abilities

* For game systems where players describe the effect they want, a freeform Ability lets the User describe their intent in text
* The game system can provide guidance rules (e.g. a cost or difficulty table), and the GM sets the cost, difficulty and effect through a Pending Decision
* The GM can build the resulting Effect Instance from existing Game Effects, and optionally save it as a new Ability Definition for reuse

## Ability Views

* Ability list grouped by kind and source, showing acquired, ready and usable status, with the reason any Ability is unusable (e.g. "Requires a free hand", "No tier 3 points remaining")
* Resource trackers for every Budget used by Abilities
* Ready-set management through the Choice Process wizard
* Use dialog with options, cost preview and target selection, including placing Zones and area templates on the map
* Lists of active Effect Instances: those affecting an entity, and those an entity is sustaining
