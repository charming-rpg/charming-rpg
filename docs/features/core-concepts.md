# Core Concepts

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* Game System - a set of rules and schemas to describe how a game works, e.g. Uugh!, Pipsqueak or a fifth edition game
* Game Scenario - a set of rules and descriptions, settings, items, maps and constraints (e.g. starting characters). A scenario is specific to a game system
* Game Master (GM) aka Storyteller - the person adjudicating the game and controlling NPCs
* User - a person connected to the game world, who has one or more Roles
* Role - the capacity a User acts in, e.g. GM, Player, Passive Viewer (spectator, streamer overlay), Co-GM. Roles determine permissions and visibility
* Game Map - a set of terrain, building, interiors, spawn locations, items, lighting, props, flora and fauna, with active mobs on it. A game map is specific to a scenario
* Game Mob - a set of mobile entities which can exist on and move around a map and may change location on that map or move off it completely
* Off Map - a special map whose purpose is to hold mobs and items which are not on any other map
* Game Item - a static or collectable entity which can exist on a map or in the inventory of a mob or party
* Item Definition - the game system's description of a kind of item (e.g. "Longsword"), from which Item Instances are created. Definitions may be based on other definitions (e.g. "+1 Longsword" is "Longsword" plus a modifier)
* Item Instance - a specific item in the game world, created from an Item Definition, with its own attributes, history and notes
* Container - an item or entity which holds other items, with a capacity (e.g. a backpack, a chest, a bag of holding, a mount's saddlebags)
* Equipment Slot - a named place on an entity where an item can be equipped, defined by the game system (e.g. head, body, main hand, ring 1, ring 2)
* Activation State - a named state of a rule-bearing entity, defined in the game definition language, which controls which of its rules are active (e.g. an item which is stowed, carried, held, worn or attuned; a feature which is toggled on, such as a stance or a rage)
* Game Party - a collection of mobs which may exist on or off a map, and may be "Active" (in game) or "Parked" (out of game), has an inventory
* Character - a playable or non-playable (NPC) mob which has attributes and/or inventory and/or skills
* Choice Process - a specification in the game definition language of an ordered set of steps, each offering options with prerequisites, pick counts and costs against budgets. Used for character creation, advancement (levelling up) and retraining
* Choice - a single decision made in a Choice Process step, e.g. "Ancestry: Elf", recorded with the step it was made in so it can be revisited
* Budget - a pool of points or currency spent by Choices or Actions, e.g. point buy points, skill points, starting gold, actions per turn, movement per turn. A Budget may be refilled by an event (e.g. "start of turn")
* Draft Character - a character being created or advanced which is not yet part of the game world
* Character Template - a partial or complete set of Choices which can be applied to quickly create a character, e.g. an NPC stat block, a pregenerated character, a "Town Guard" template
* Attribute - a typed characteristic value associated with a character, map, item, skill, which has an in-game meaning. Types include number, text, boolean, enum, list, reference and dice expression (e.g. "2d6+STR")
* Derived Attribute - an Attribute which is calculated from other Attributes, e.g. saving throw modifiers in a fifth edition game
* Attribute Modifier - a calculation attached to an attribute which results in a Derived Attribute
* Event - a propagated indicator that something has changed in the database, or the world. Events may target an individual entity, group of entities or type of entity using the game definition language DSL reference syntax
* View - a presentation to a User (player or game master or passive viewer) that shows information from the game database
* View Description - a specification in the view DSL which describes the layout and contents of a view
* View Panel - a sub-section of a view with a specific data schema and purpose, e.g. "Attribute Panel", "Inventory List Panel", "Inventory Item Panel"
* Dialog - a modal pop-up container for a view
* Mouse Over - a transient pop-up container for a view
* Editor - a view which allows user interaction
* Game Database - everything the game engine knows about the game world
* Game world - a set of instanced scenarios, one of which is currently active
* Game rule - a specification in the game definition language which is executable within the game world, may be attached to anything in game, including the world, may define attribute modifier clauses, event triggers, consume or generate events, has a priority to resolve conflicts
* Conflict - raised when two or more rules produce incompatible outcomes for the same entity in the same tick
* Conflict Resolution Rule - a game rule which matches a class of conflicts and decides the outcome automatically, e.g. "immunity beats always-hits"
* Watcher - a game rule triggered by a condition on the world state rather than by an event, e.g. "WHEN hp <= 0 EMIT dies". Watchers fire on the transition of their condition from false to true, and may require GM confirmation before firing
* Pending Decision - an outcome waiting for the GM, either an unresolved conflict or a watcher which requires GM confirmation. A Pending Decision suspends the tick until it is resolved
* Prompt - a point part way through a tick where the engine needs a decision from a specific User (e.g. "Wizme: cast Shield?"). A Prompt suspends the tick until it is answered or times out
* Action - something an entity can do, e.g. Attack, Cast a Spell, Dash, Grapple. Defined by the game system with costs, targets, prerequisites and a Resolution Pipeline
* Reaction - an Action which is taken in response to an event, possibly outside the entity's own Turn, usually offered to its Controller through a Prompt
* Resolution Pipeline - the ordered stages a game system uses to resolve an Action, e.g. declare, target, attack roll, hit or miss, damage roll, mitigation, apply. Each stage emits an event
* Status - a reusable Game Effect defined by the game system which describes a state, e.g. prone, stunned, grappled, bloodied. Each time one starts it is an Effect Instance, with a source (see Statuses in docs/dsl/statuses.md). Earlier documents call it a Condition
* Stacking Group - a label on Game Effects which controls how effects combine, e.g. only the highest bonus in the "armour" group applies
* Note - a piece of free text written by a User, which may be attached to an entity, map location, event or session, and has its own Visibility
* Encounter - a structured time period (usually combat) with a set of participants, an Initiative order, and a start and end
* Game definition language - a DSL which is used to describe all game entities, attributes and their relationships as well as rules, calculations and Activation States
* Game Effect - a rule which modifies something in the game world, e.g. a spell firing or a weapon doing damage. Each application of a Game Effect which lasts beyond the moment it is applied is an Effect Instance
* Ability - something an entity can use which is defined by the game system rather than the engine, e.g. a spell, psychic power, combat technique, prayer, hacking program or monster trait. The game system names its own kinds of Ability
* Ability Definition - the game system's description of an Ability: its attributes, requirements, costs, options, use procedure and effects. Definitions may be based on other definitions
* Effect Instance - an entity representing a lasting Game Effect in the world, with a source, targets, Duration and Visibility, which can itself be targeted, inspected, suppressed or ended
* Zone - an Effect Instance with a shape and position on a map, whose rules trigger on entities entering, leaving or remaining inside it
* Temporary Entity - an entity created by an Effect Instance (e.g. a summoned creature, a conjured item), whose existence is tied to that Effect Instance
* Overlay - a layer of attribute replacements and rules applied over an entity by an Effect Instance, which can be removed to restore the underlying entity (e.g. shapechanging, disguises, possession)
* Recovery Period - a game system defined event which refills Budgets and allows changes to which Abilities are ready, e.g. a rest, dawn, the end of a scene or the end of a session
* Extended Action - an Action which takes more than one Turn or tick to complete, has progress, and can be interrupted
* Random Table - a table of outcomes selected by a roll, defined in the game definition language, e.g. a mishap table, a random encounter table
* Duration - how long a Game Effect lasts, expressed in ticks, rounds, game time or until a condition is met (e.g. "until end of target's next turn", "until dispelled")
* Skill (aka feat) - a rule which is attachable to a Character
* Timeline - the persistent, append-only record of everything that has happened in the game world, used for history, debugging, undo, replay and analysis (see Timeline under Persistence and History)
* Queue - an ordered sequence of future events in the game world, each scheduled for a specific tick or game time
* Minion - a secondary Character attached to a primary character, such as a pet or hireling
* Pool - a collection of dice or cards active in play, e.g. a damage roll
* Deck - a definition of the dice or cards which may be drawn into a pool, e.g. a tarot deck or a dice bag
* Hand - a collection of dice or cards drawn from a deck and held by an entity but not yet in play
* Die - a specification for a rollable generator, whose faces may be numbers, symbols, blanks, or combinations of these
* Card - an item with a set of rules and attributes which is specifically used for player or non-player actions and may be held in a deck
* Tick - an atomic unit of time in the game world
* Pass - one round of rule execution within a tick. A tick runs as many passes as needed for the world to settle; passes are a unit of calculation, not of game time
* Round - a unit of structured game time made of one or more Turns, e.g. a 6 second combat round in a fifth edition game
* Turn - the portion of a Round in which a specific entity (or side) may act
* Phase - a named sub-division of a Turn or Round, e.g. "Movement", "Action", "End of Turn"
* Initiative - the ordering of Turns within a Round, calculated by game system rules
* Time Mode - how game time currently advances: structured (rounds and turns, e.g. combat) or free (narrative, exploration, downtime)
* Game Time - in-world calendar and clock time, mapped from ticks according to the current Time Mode
* Snapshot - a saved copy of the full game world state at a specific tick
* Content Pack - a distributable bundle of game system, scenario, map or asset content, with version and licence metadata
* Content Layer - a set of overrides (e.g. house rules, homebrew) applied on top of a base game system or scenario without copying it
* Asset - an image or audio clip known to Charming by name, either imported (Charming holds the file) or linked (Charming holds its address), and belonging to a game system, scenario or game world
* Asset Library - everything a User may browse and use in a given game world, gathered from the game system, scenario and world
* Audio Channel - a named stream of sound with its own volume, e.g. music, ambience, effects. Defined by the game system, or a default set
* Play Queue - an ordered list of Assets waiting to be played on an Audio Channel or shown to players. Not the Queue, which holds future events in the game world
* Scene Preset - a saved, named set of what to show and play together, e.g. "Tavern at night": a map or image, ambience and music
* Reference - a specification in the game definition language which references an attribute or other entity, either a generic selector, group selector, or a specific instance, e.g. "All items in the inventory of character X", or "All NPCs within 30 feet of a point with less than 10 HP who are asleep". Written in the DSL as selectors (see Selectors in docs/dsl/selectors.md)

## Common to all entities in the game

* Owner - player, GM. All entities must be owned by a player or the GM. Ownership may change during play (e.g. a charmed character, a traded item), and ownership changes are events
* Controller - the User currently allowed to submit actions for the entity, which may differ from the Owner (e.g. GM temporarily controlling a player's character)
* Deputy - a User a player has named, for a while, to make their decisions (e.g. answer Prompts) while they are away. The GM can always make any player's decision (see Acting for a player)
* Location - where the entity is currently parented, e.g. a character in a party, a party on a map, an item in character's inventory
* Visibility - which Roles and Users may see the entity and each of its attributes (e.g. GM-only attributes, hidden items, unidentified magic items)
* Event queue - events received this tick which need to be processed
* Rules - Ordered tree of rules bound to this entity, may have group nodes or leaf nodes. Each rule or group may declare the Activation States in which it is active
* Activation States - the entity's current Activation States, if its type defines any (see Activation States)
