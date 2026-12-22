# Charming: the features

Charming is an engine for playing tabletop role-playing games in a browser: a virtual tabletop and a manager of characters, for any game system written in its game language, whose rules work out their numbers as a spreadsheet does. This page says what it does, and the principles every feature is held to.

# Principles at the Table

What the GM and players can count on, which every feature is held to. Each MVP checks its features against them, as it does against the Language limits in docs/dsl/language-rules.md.

1. **A GM never has to ask a player for an attribute value.** The GM sees every entity's sheet and stored values, what it can see and do, and Explain on any number (see The GM's screen in docs/page/gm-screen.md, Explain in docs/engine/explain.md and The GM's table on the page in PAGE.md)
2. **Critical information at a glance, deep information quickly.** A creature's `line`, `card` and `badge` show what matters in a tracker, on a token and in a list; its sheet, Explain and Edit values are one click further (see The GM's table on the page in docs/page/gm-screen.md)
3. **All the options there are, well organised.** What a character can do, the game's commands, the statuses it can start, conditions first, and what waits for the GM, each in one place, by the GM's panels (see The GM in docs/engine/gm.md and The GM's table on the page in PAGE.md). Not yet: adding a monster to the map and into turns in one step (see Suggestions in docs/REVIEW_GM.md)
4. **The GM can change or override anything.** Edits of any value, entity or map, commands, statuses started and ended, acting for any character, and undo of the last 20 ticks, each recorded on the Timeline (see GM edits in docs/engine/gm.md and The GM in ENGINE.md). Not yet: changing a roll or a result as it is made (The GM in docs/engine/gm.md, Excluded)
5. **The GM never has to leave Charming to look something up.** What a creature is and does is its sheet and stat block, and a definition's is shown by its name (see The GM's table on the page in docs/page/gm-screen.md). Not yet: the game system's rules text, and a search of all its definitions, such as every monster or spell, outside a world
6. **Players can enter their own roll for any roll they are asked to make**, with real dice, in place of the random number generator (see Physical dice in Dice and Randomness, and BACKLOG.md). Built for every roll a player's character makes, when its seat rolls its own dice, and for an ask, each throw stopping for its faces, with the GM accepting each throw if a world wants, in the engine, the API, the page and `charming-rpg remote play` (see Real dice and Own dice in docs/engine/randomness.md). Not a roll of what the GM runs secretly, as being asked would say it happened
7. **Every change to a world is stored as soon as it is made.** Each tick is committed to the world's file as it ends, and a tick stopped at a Prompt keeps in the world how to run it again; edits, layouts and drafts are stored as they are sent. Nothing a game reads is kept only in memory (see Persistence and History)

# Core Concepts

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

# Evaluation

* Game world runs in Ticks
* External events (submitted by Users, or scheduled on the Queue) are only admitted at the start of a tick, never part way through
* Within a tick, the engine runs Passes until the world settles, so that a chain of consequences (damage -> hp drops -> character dies) resolves completely within the tick in which it started
* Views are only updated with the settled state at the end of a tick, so Users never see an intermediate state (e.g. a character at -100 hp who has not yet died)
* A tick may be suspended part way through while waiting for a Prompt or Pending Decision (see Suspension). It resumes from the same point, and is still committed as a single tick

Each tick the game engine, assuming there are events to process (if there are none, just bump tick count)
* Moves any events scheduled for this tick from the Queue onto the event queue, along with any events submitted by Users since the last tick
* Records the start of tick state of every Watcher condition, which the first Pass compares against
* Runs a Pass:
  - Examines each event, and propagates it through the entity tree, evaluating at each entity if there is an active rule triggered by the event. Rules which are not active in the entity's current Activation States are skipped
      - Events percolate down the location tree by default
      - Events may also propagate up (e.g. an item event notifying its holder), to siblings (e.g. party-wide buffs), or by area (e.g. an aura affecting every mob within range on a map)
      - Enqueues all event triggered rules (with their associated event and entity) on the world rule queue
  - Event queue is now empty
  - Evaluates all active rules attached to the world and entities which do not have a specific event trigger and which specify "ALWAYS"
      - Enqueues them onto the world rule queue
  - Sorts the world rule queue by priority
  - Executes each rule in turn against in the world rule queue
      - Executes the logic associated with the rule, emits a conflict, or raises a Prompt and suspends the tick until it is answered
      - Updates the state of the world as a result, recalculating Derived Attributes so that later rules see consistent values (see Recalculation)
      - Enqueues any event on the event queue for the next Pass
      - Enqueues any new rules on the rule queue
      - Removes any rules from the rule queue which reference entities which no longer exist
  - Expires any Game Effects whose Duration has ended, enqueuing an event for each
  - Automated conflict resolution runs over all the conflicts using Conflict Resolution Rules
  - Remaining conflicts become Pending Decisions for the GM, suspending the tick until they are resolved (e.g. rule #234 on player "Boris" states that he is fireproof, rule #456 states weapon _always_ does fire damage, no conflict resolution rule found)
  - Evaluates Watchers against the settled state at the end of the Pass (see Watchers)
      - Watchers which fire enqueue their events for the next Pass
      - Watchers which require GM confirmation become Pending Decisions instead
* If the event queue is not empty, runs another Pass, up to the per-tick Pass limit (see Termination and Safety)
* Appends all processed events, and the state changes they caused, to the Timeline as a single committed tick (see Timeline)
* Pushes the settled state to view models

## Recalculation

* Derived Attributes form a dependency graph, like cells in a spreadsheet
* Recalculation is pure: it computes values only, and never executes rules, emits events or changes stored attributes. Turning a change in value into a consequence is the job of Watchers
* When an attribute changes, all Derived Attributes which depend on it (directly or transitively) are marked out of date, and are recalculated in dependency order before they are next read
* Circular dependencies are detected when rules are loaded, and reported as errors with the full cycle (e.g. "AC -> DEX modifier -> Armour penalty -> AC")
* Attribute Modifiers from rules which are not active in their entity's current Activation States are excluded from recalculation (e.g. a +1 sword's bonus while the sword is in a backpack)
* A change of Activation State marks every Derived Attribute affected by the entity's modifiers as out of date, in the same way as an attribute change
* "ALWAYS" rules which only read attributes should be converted to Derived Attributes where possible, so they are recalculated on change instead of every Pass
* Game system schemas must state whether each attribute is stored or derived. Values which are changed by play (e.g. current hp) are stored; values calculated from other attributes (e.g. max hp) are derived. Adjusting a stored value when a derived value changes (e.g. clamping current hp when max hp drops) is done by a visible rule or Watcher, never silently by recalculation

## Watchers

* A Watcher has a condition over the world state (using Reference syntax) and an outcome (events to emit)
* Watchers are only evaluated at the end of a Pass, against the settled state, never while rules are executing. Intermediate states within a Pass do not trigger them (e.g. a rule removes a +CON amulet and a later rule equips a better one in the same Pass; the temporary drop in max hp is never seen)
* Watchers are edge triggered: they fire when their condition goes from false to true since the Watcher was last evaluated (the end of the previous Pass, or for the first Pass the start of the tick), not on every Pass or tick for which it remains true (e.g. a character at -100 hp does not "die" again each Pass or tick)
* A Watcher may be marked as requiring GM confirmation (e.g. death, level drain). Instead of firing, it raises a Pending Decision showing the condition, the values involved and the event chain which caused it; the GM can confirm it, change the outcome, or dismiss it
* Explain (see Authoring Tools) shows which Watchers fired in a tick and the attribute changes which caused them

## Suspension

* A tick is suspended when a rule raises a Prompt, or when a Pending Decision is raised
* While a tick is suspended
  - Only the answer to the outstanding Prompt or Pending Decision is accepted; all other submitted events are held until the start of the next tick
  - Views show what the game is waiting for and who it is waiting on, e.g. "Waiting for Wizme: cast Shield?", using the settled state from the end of the previous tick plus whatever the waiting User is allowed to see of the current situation (e.g. the attack roll which hit them)
  - The GM can answer any Prompt on a player's behalf, with any answer the player could give, or cancel it (see Acting for a player under Visibility and Permissions)
* Every Prompt has a timeout and a default answer (usually "decline"), so an absent player does not freeze the game. Timeouts are configurable per game world and per Prompt type, and can be switched off
* Players can set standing answers to Prompts which are applied without asking, e.g. "always cast Shield if it turns a hit into a miss", "never use opportunity attacks against allies"
* Pending Decisions for the GM have no timeout by default
* Suspension and resumption are recorded on the Timeline, so replay gives the same answers without asking again

## Termination and Safety

* A configurable limit on Passes per tick and on rule executions per tick, to catch runaway rules and cascades (e.g. two Watchers which keep triggering each other). A budget of steps for each tick, which counts rule runs, effects, values worked out and the size of what they make, is built (see The budget of steps in docs/engine/ticks.md); it is not yet configurable
* When a limit is hit the tick is halted and its state changes are not committed, and the GM is shown the offending rules and the event chain which triggered them. The halted tick and its diagnostics are still recorded on the Timeline
* Rules written by users run in a sandbox with CPU, memory and I/O limits, and cannot access anything outside the game database

## Concurrency

* Events submitted by Users while a tick is running are held until the start of the next tick, so they never interleave with a cascade of consequences
* Events submitted by several Users at once are ordered deterministically by the server (e.g. by arrival order, then by Initiative when in structured time)
* Clients may show the expected result of an action immediately, and correct it when the server confirms or rejects the event
* Events submitted by a User who is not allowed to act (e.g. not their Turn, not the Controller) are rejected with a reason

# Time and Turns

* The game world switches between Time Modes, e.g. entering combat switches to structured time, ending combat switches back to free time
* In structured time, the engine tracks the current Round, Turn and Phase, and generates events at each boundary (e.g. "start of turn", "end of round") which rules can trigger on
* Initiative is calculated by game system rules, can be re-rolled or manually reordered by the GM, and supports ties, delays and readied actions. Reordering, delaying and rolling each round are built (see The GM in docs/engine/gm.md), and readied actions (see Turns and Encounters in docs/engine/turns.md)
* Game Time is advanced by Rounds in structured time, and by GM or rule controlled jumps in free time (e.g. "8 hours pass")
* **The GM controls when time advances.** The engine never advances Game Time by itself, and real time never advances it. Rules may say when time would advance (e.g. a round ends once everyone has acted, or a rest takes 8 hours), but the GM can always hold time, advance it, or skip ahead. A player asking to wait is a request to the GM
* Game Effects with a Duration expire automatically when Game Time reaches their end, and show their remaining duration in views

# Visibility and Permissions

* Every entity and attribute has a Visibility, defaulting from the game system schema (e.g. NPC hit points are GM-only)
* View models are filtered per User, so hidden information is never sent to a client which cannot see it
* Fog of war per player or per party, based on what their characters can see on the map
* Secret rolls whose result is visible only to the GM, or to the GM and the rolling player. An ask or command the GM runs secretly, its rolls and what it works out for the GM alone, is built (see Secret rolls in docs/engine/visibility.md)
* Partial knowledge, e.g. an item shown as "Unidentified sword" until identified
* Permissions control which Users may submit which events, and which entities they may edit
* The GM may reveal hidden entities or attributes to some or all players
* **Acting for a player**: wherever a player is asked for a decision (a Prompt, a reaction, a choice inside an effect such as which re-roll to keep, a held action's trigger, or a choice in character creation), someone else can make it for them, e.g. when the player has stepped away
  - **Deputies**: a player can name another User as their deputy for a while. The deputy is then asked the player's decisions as well as the player, and the first answer counts. A deputy can be limited to some of the player's characters
  - **Temporary**: a deputy acts until the player or the GM ends it, e.g. when the player returns. Naming and ending a deputy are recorded on the Timeline
  - **The GM can always** make any player's decision, without being named, with any answer the player could give
  - A deputy makes decisions only. Taking the character's turns is a change of Controller, which a player can also hand over for a while
  - A deputy cannot name a deputy of their own
  - A deputy sees what the player would see to make the decision (e.g. the Prompt and the roll it is about), but not everything else only the player can see, such as their private notes
  - Every decision is recorded with who made it and for whom, e.g. "Bob answered yes for Uugh (deputy for Alice)" or "GM answered yes for Uugh", and the player sees it when they return. It has the same effect whoever makes it: costs are paid by the character, and replay uses it in the same way
  - Standing answers still apply first, without asking anyone
* Visibility can also be granted or changed by Effect Instances, e.g. detection effects, illusions and disguises (see Perception and Illusion)

## Other Players' Characters

* Whether a player can see other players' character sheets is a per-game-world setting
  - Full: players can see every other player character's full sheet
  - Public only: players see only the attributes the game system marks as public (e.g. name, portrait, appearance, visible statuses such as "bleeding"), and nothing else
  - None: players see only what their own character can perceive in the game world, e.g. the token on the map
* The setting may differ for members of the same party and for everyone else (e.g. full for party members, public only for others)
* The GM can override the setting for a specific character or attribute, e.g. a secret role attribute in a werewolf style game which stays hidden even when sheets are otherwise visible
* Changing the setting part way through a game applies from the next tick, so a player never sees a sheet they were not allowed to see at the time of an earlier event (e.g. in the Timeline or combat log)

# Maps

Maps in docs/engine/maps.md specifies what is built of this. In it a map is an entity and a location: every entity is on a map, held by something, or on the Off Map, and what were places are maps with no positions.

Players move through the rules, as Actions. Free move lets them drag their own token instead, as a setting of the game system and scenario which the GM can override, and which warns when a move breaks the rules.

* Grid types: square, hex (flat and pointy topped) and gridless
* Distance measurement using the game system's rules (e.g. diagonal movement costs)
* Line of sight and line of effect, blocked by walls, doors and terrain
* Lighting and vision: light sources, darkness, darkvision and other senses defined by the game system
* Layers, e.g. background, terrain, objects, tokens, GM-only notes, effects. A map can be built from layers shown by sense, e.g. visible light, darkvision or heat vision, and GMs can have an overlay of their own (see Maps in docs/engine/maps.md)
* Tokens representing mobs and items, with size, facing and elevation
* Movement with path finding, movement cost by terrain, and enforcement of movement allowance. Movement is a path of steps, each of which emits an event (see Combat)
* Area of effect templates (cone, sphere, line, cube), which can be used as a Reference to select the entities they cover
* Transitions between maps (e.g. stairs, doors, portals) which move mobs and parties from one map to another
* Map assets (images, tiles) imported from files or Content Packs

## Map Triggers

A Map Trigger watches for something happening on a map, and then does something. It is specified in Triggers in docs/engine/maps.md.

* **Where**: a region, cells, an area, or around an entity, so it can move with a guard or an idol
* **When**: a character enters, leaves, stops in or steps through it, starts a turn in it, first perceives something, or takes a particular action, e.g. picks up the idol
* **Who**: any player's character by default, or anyone, or a condition, e.g. "only the thief"
* **How often**: once, each time, or once per character. The GM can switch one off or set it again
* **What happens**: any mixture of
  - **A reminder**: a note shown only to the GM, e.g. "When they reach the well, the ghost asks for Boris by name". It changes nothing in the game. The GM decides what to do about it
  - **Stopping a move**, so the GM can step in before a player walks past
  - **Effects**, written by an author in the game definition language, e.g. a trap which rolls and does damage
* **A GM can add one in moments, in play**: choose a spot or token, say when, type a note. The players never know
* Reminders wait until the GM deals with them, and never hold up the game unless asked to stop a move

# Dice and Randomness

* Seeded random number generation, with every roll recorded in a roll log so results can be audited and replayed
* Dice expressions in the game definition language, e.g. "4d6 drop lowest", "1d20 + STR", exploding and rerolled dice. Declared dice with numbers, symbols or both, several terms in one roll, and exploding are built (see Dice notation in docs/dsl/dice.md)
* Roll modifiers defined by the game system, e.g. advantage/disadvantage, bonus dice, rerolls
* Graded outcomes: a roll comes out as one of an ordered set of grades the game system names (e.g. miss, partial, full), with extras beside them (e.g. a glitch, or how much a skill improves) and a margin (see Outcomes in docs/dsl/rolls.md)
* Physical dice: a User may enter the result of a real roll instead of using the random number generator, optionally requiring GM approval
* Secret rolls (see Visibility and Permissions)
* Card decks support shuffle, draw, discard, return to deck and deal to hands
* Random Tables, whose entries may be text, events, Game Effects or other Random Tables, and which can be rolled on by rules (e.g. a mishap when an Ability use fails) or by the GM

## Custom Dice and Pool Results

Many game systems use dice which do not produce a single number (e.g. a symbol-dice game and its narrative dice). Dice and Pools must not assume that a roll is a number to be added up.

MVP 16 built custom dice, with faces of numbers, symbols or both, pools of several kinds of dice, and reading a pool's symbols, with cancelling, counting and side results in a game's outcomes (see Dice notation in docs/dsl/dice.md, Dice in a roll in docs/dsl/rolls.md and Outcomes in docs/dsl/rolls.md). Building pools by rules is done by functions which write the notation. Players' own pools, spending results after the roll, and showing dice as pictures are not built.

* Custom dice are defined in the game definition language, with any number of faces, where each face shows zero or more symbols or numbers (e.g. a face with two "success" symbols, a face with one "success" and one "advantage", a blank face)
* A Pool's result is the collection of everything rolled, not a total. The game system defines how to interpret it, e.g.
  - Sum the numbers (e.g. "2d6 + 3")
  - Count dice meeting a threshold (e.g. a hit on each 5 or 6)
  - Cancel opposing symbols (e.g. each "failure" cancels one "success")
  - Several independent results from one roll (e.g. whether the action succeeded, and separately whether there were side benefits or complications)
  - Special symbols which count as other symbols and also have their own effect (e.g. a symbol which counts as a success and also triggers a critical effect)
  - Results based on patterns, e.g. doubles, a majority of ones counting as a glitch
* Pool building before the roll is defined by rules, e.g. the number of dice from an attribute, upgrading a die to a stronger type, downgrading, adding or removing dice for circumstances, and opposing dice added by the GM or the target
* Players build their own sets of customised dice pools or card folios, kept and reused for their rolls (exact meaning to be worked out)
* Spending results after the roll, e.g. a player choosing what to do with surplus side-benefit symbols, using a Prompt with options defined by the game system
* Views show dice with their actual faces and symbols, both while building the Pool and in the result, along with how the result was interpreted (e.g. which symbols cancelled)

# Communication

* Chat, voice and video are never built here: a group talks where it already does, e.g. Discord, and Charming integrates with it, obviously, easily and documented for GMs (see Chat and voice: integrated, never built, in BACKLOG.md). Building them is not what Charming is for, would grow without end, and carries the legal weight of keeping what people say
* Roll results, rule outcomes and important events posted into the chat automatically
* Handouts: text, images and documents the GM can reveal to some or all players (see Assets)
* Journal and notes for players and GMs (see Notes)
* Session log generated from the Timeline, readable as a summary of what happened in a session

# Safety at the Table

The tools tables use so that everyone, a newcomer among people they do not know too, can say what they will not play, and stop what is happening, without having to explain or be named. Charming offers them and the table decides: content is prose and rules, which nothing can read for what crosses a line, so it enforces none (see Safety tools in docs/server/api-server.md and PAGE.md).

* **Lines and veils for each world**, set by the GM and added by anyone, anonymously if they wish, seen by everyone and by the GM at a glance (Principle 2), never with who asked; kept at once (Principle 7), but off the Timeline, where a boundary could never be taken back, and in nothing a backup or an archive gives to read
* **The X-card and Pause**, one tap for a player, which the GM hears at once with no name, in their GMs' Discord channel too, and with an automatic GM, everyone at the table does; nothing is kept of who. It changes nothing in the world: the GM can change anything (Principle 4), and decides what happens
* **Content notes**, a scenario's own words for what it holds, shown where a GM chooses it, in the workshop's list of designs, and as the next chapter, and marked where they meet a world's lines (see Content notes in docs/dsl/scenarios.md)
* **The pages tables use**, linked where their makers publish them, never copied

# Notes

Notes are free text written by players and GMs. They are not part of the game rules: rules cannot read or change them, and they do not take part in the tick loop.

## Writing Notes

* Notes are written in Markdown, and may include images and attachments
* Notes can link to entities using Reference syntax (e.g. "@Boris", "@Rusty Dagger"), shown as links which open the entity's view, with a mouse over showing a summary
* Notes record who wrote them, when (real time) and when in the game world (Game Time and tick), and keep a history of edits
* Notes can be tagged (e.g. "quest", "rumour", "loot") and pinned

## Attaching Notes

A note may be standalone, or attached to
* An entity, e.g. a character, NPC, item, party or map ("Shopkeeper overcharged us")
* A location on a map, shown as a pin on the map layer for those who can see the note
* An event on the Timeline, e.g. a note on a specific roll or combat
* A session, as session notes or a recap
* Notes attached to an entity follow it when it moves (e.g. a note on an item stays with the item when it is traded), but remain visible only to those allowed to see the note

## Visibility and Sharing

* Each note has a Visibility, using the same system as entities (see Visibility and Permissions)
  - Private: only the author can see it
  - Shared with specific Users
  - Party: shared with all members of a party, and editable by any of them (e.g. a shared quest log)
  - Everyone in the game world
  - GM only
* Player notes are private by default
* Whether the GM can read private player notes is a per-game-world setting, off by default. When it is on, players are told that the GM can read their private notes, both in the game world's settings and when writing a private note
* The GM can reveal a GM-only note to some or all players, e.g. revealing prepared lore when the party discovers it. Revealed notes can be partial, with GM-only sections kept hidden
* Several Users can edit a shared note at the same time

## GM Notes

* Prep notes for sessions and scenarios, which can be included in a scenario and shipped in a Content Pack
* Secret notes on NPCs, items and locations (e.g. "the innkeeper is the cult leader"), shown alongside the entity in GM views
* Notes on rulings made during play, so the same ruling can be applied consistently later
* Reminders triggered by game state, e.g. "remind me when the party enters the crypt", which show the note only to the GM and do not change the game world. On a map these are Map Triggers (see Maps). Elsewhere they are a Watcher with the same outcome

## Player Notes

* Personal journal per character
* Notes on NPCs met, places visited and items found, attached to those entities
* Shared party notes, e.g. quest log, loot list, list of NPCs met

## Finding Notes

* Search across all notes the User can see, by text, tag, author, entity, location or Game Time
* An entity's view shows all notes attached to it which the User can see, in a Notes View Panel
* A Notes view lists notes as a journal, ordered by Game Time or real time

## Notes and the AI GM Assistant

* The AI GM assistant can read notes within the Visibility of the User it acts for, and can draft session recaps from the Timeline and session notes
* The assistant never reveals a note to a User who cannot see it

## Export

* Notes can be exported as Markdown or PDF, per User, per party or per session

# Assets

Images and audio clips which a game uses: map backgrounds, portraits, handouts, music, ambience and sound effects. Built: pictures and sounds in a library for each user, linked assets, a world's assets, handouts shown to players, portraits and sound on three channels, kept in a file store (see Assets in a world in docs/server/api-server.md). The rest, such as assets in content and mixing, is not built (see What MVP 52 left in BACKLOG.md).

**Producing assets is out of scope.** Charming does not draw, generate, record or edit images or audio. It assumes they exist, and imports or links them. Settings such as a crop, a start and end point or a volume belong to where an Asset is used, and never change its file.

Assets are presentation. They never take part in a game result, so rules and replays work the same with every Asset missing (see Stable maths and Determinism in AGENTS.md).

## Scopes

* An Asset belongs to one of
  - A game system: shared by every scenario and world using it, e.g. token portraits, combat sounds
  - A scenario: e.g. its maps, handouts and music
  - A game world: added by its GM, e.g. a portrait a player sent, a track for one campaign
* A name is looked up in the world, then the scenario, then the game system, so a world can replace the scenario's "tavern_theme" with its own, without copying or changing the scenario. The GM can see what has replaced what
* Content Layers can add and replace Assets in the same way
* An Asset used in a game world stays available when its scenario ends, so a campaign does not lose a picture at the next chapter (see Chapters in docs/engine/worlds.md)

## Imported and Linked

* **Imported**: the file is held by Charming, in the content directory for a game system or scenario, or in the world's storage for one added in play. It always works, and travels in Content Packs
* **Linked**: only the address is held, e.g. a file on a shared drive or a licensed library. It needs no storage, and can break
  - The server fetches linked Assets and serves them on, so players' browsers load nothing from any other site, and an address is not revealed to players
  - It fetches only from `http` and `https` addresses outside its own network, with limits on size and time. A server's operator can limit which sites are allowed
  - What it fetches is kept in a cache, so a game carries on when the site is down. Clearing the cache never loses an Asset
  - A link which has stopped working is reported to the GM, with where the Asset is used
  - A linked Asset can be turned into an imported one with one action, if its licence allows
* Identical files are stored once, found by their content's hash
* File types are checked by their contents, not their names. Images: WebP, PNG, JPEG and SVG with any scripts removed. Audio: Opus, Ogg, MP3, WAV and FLAC. Size limits are per server and per world

## Metadata

Each Asset has
* A name, unique in its scope, and a label shown to people
* Kind (image or audio), tags (e.g. "forest", "combat", "calm"), and a description, which is also the alternative text for screen readers
* Facts read from the file: width and height, or duration, size, format and hash
* Attribution and licence, using the same metadata as Content Packs, shown to Users, and kept on export
* Who added it and when
* A Visibility, using the same system as entities. An Asset is GM only by default in a world until something shows it

## Loading

* **Importing**: drag and drop or choose files in the page, singly or by the folder, or place them in a content directory. A batch shows the progress of each file, and one failure does not stop the rest
* **Linking**: paste an address, or a list of addresses
* **Assets in the DSL**: `charming-rpg check` reports a reference to a missing file or unknown Asset, with file and line. Unused Assets are a warning. Illustrative syntax (to be specified in DSL.md):

```hcl
asset "tavern_theme" {
  file    = "audio/tavern.opus"       # or link = "https://..."
  label   = "Tavern theme"
  tags    = ["music", "calm"]
  licence = "CC-BY-4.0"
  credit  = "A. Composer"
}
```

* **Preloading**: when the GM prepares a Scene Preset or Play Queue, clients fetch what is next before it is needed, so a reveal does not stall. The GM sees who has it ready. Players on slow connections are not held up: a client which is not ready joins when it is
* Each image has smaller versions made by the server for browsing and for phones. This changes how it is delivered, not the Asset

## Browsing

* A library view in the page for GMs and authors, with thumbnails for images and a play button with a waveform or length for audio
* Search by name, tag, description, kind, licence and scope. Filters can be saved
* Previewing audio plays only to the person browsing, on their own device, and never to the table
* Folders are not needed: tags and saved filters do that job, and a shared collection can be pinned, e.g. "Session 4"
* Players browse only what has been shown to them, e.g. a gallery of revealed handouts
* The same browser opens as a picker wherever an Asset is asked for, already filtered, e.g. to images when setting a map's background

## Managing

* Rename, retag, and change the description and licence, singly or in bulk. References use a stable id, so renaming breaks nothing
* **Where used**: each Asset lists every map, layer, token, Scene Preset and rule which uses it
* **Replacing** a file keeps its name and its uses, e.g. a better copy of the same map. Old versions are kept until removed
* **Removing** something in use is refused, listing those uses, unless the GM chooses a replacement. Files in a game system or scenario are managed in its content, not from a world
* Storage used, per world and per server, with what is largest and what is unused
* Promoting an Asset from a world to a scenario or game system, for those authoring on the same server
* Export with Content Packs, with licences kept. Linked Assets are exported as links, and one whose licence forbids copying is never exported as a file

## Audio Play

* The GM plays, pauses, stops and fades sound for the table, from a mixer showing each Audio Channel
* A game system can declare Audio Channels. Otherwise there are three: music, ambience and effects
* Several sounds can play at once on a channel, e.g. rain and a fire. Each has a volume, can loop, and can have a start and end point. Ambience can be several clips layered, with random gaps between one-shot sounds. Randomness here uses no game seed, as it affects nothing
* Everyone has their own volume for each channel, and a mute. These are kept per User and change nothing for others
* Clients stay in time using the server's start time, closely enough for music, without claiming to match sample for sample. A client joining late starts part way through
* Browsers refuse sound until someone has used the page, so a player is asked once to turn it on, and the GM can see who has not
* Sound can be limited to some Users, using Visibility, e.g. a whisper only one character hears
* Voice and chat stay with whatever a group already uses (see Communication). Charming's sound is meant to play alongside them, and output from the browser can be sent to those tools by the group's own setup

## Queues

* A Play Queue for each Audio Channel: add, reorder, remove and skip. It can repeat, shuffle or stop at its end, and move to the next with a crossfade
* Playlists are saved Play Queues, which can belong to a game system, scenario or world
* An image queue holds what the GM intends to show next, e.g. handouts in order for a session, revealed with one click. The GM sees the next one before the players
* Ambience or music can be tied to a place, so arriving somewhere can suggest it. The GM decides whether it plays or waits for approval

## Designing With Assets

* **Maps**: backgrounds and layer pictures, which can be aligned to the grid by dragging, setting scale and offset (see Maps in docs/engine/maps.md)
* **Tokens and portraits**: an image for an entity type, definition or entity, replacing a plain circle, with the circle as the fallback. A portrait can show on a character sheet and in a View Panel
* **Handouts**: an image shown to some or all players, which they can keep in a gallery. Part of an image can be revealed, by a crop on the showing, not on the file
* **Scene Presets**: a saved set of a map or backdrop image, ambience, music and volumes, changed with one click, and able to crossfade from the current one. A scenario can ship them
* **Views**: `image` and `audio` arguments for panels and items, in the View Description, shown with their description for screen readers. A View shows its text if the Asset is missing
* **Rules**: a game system can show or play an Asset from a rule, e.g. a sting on a critical hit, or a door creaking
  - This is an effect which only asks clients to present something. It is recorded on the Timeline like any other effect, and never changes a game value or the random generator. A replay records the same request without sound
  - The GM can turn rule-driven sounds off, by channel or for the game world
  - An Asset played by a rule must not tell players a secret: a sound follows the Visibility the rule gives it
* **Rulebooks and Content Packs**: Assets can be used as artwork in a rulebook (see Rulebook Rendering)
* **Fallbacks**: every use of an Asset works without it. A missing image shows its description or a placeholder, a missing sound is silent, and the GM is told once

## Secrets and Assets

* An Asset's file, name and tags are sent only to those who may see it, following Visibility in docs/engine/visibility.md. An image for a surprise villain must not be found by browsing, or by guessing an address: asset addresses need the viewer's permission and do not contain the Asset's name
* File names can give things away (e.g. `betrayal_reveal.opus`). Only labels go to players, and a label can differ from the name
* Metadata written into a file (e.g. the location in a photo) is removed from what players are sent

# Characters

* Character creation wizard driven by the game system's creation Choice Process (see Creation in docs/engine/characters.md) and the scenario's constraints (see Character Creation). A scenario's constraints are built as `character_rule`s and a `starting_level` (see Characters fitting a scenario in docs/dsl/scenarios.md)
* Advancement (levelling up), using the game system's advancement Choice Process for new attributes, skills and choices
* Retraining, using a Choice Process to revisit earlier Choices where the game system allows it. Built (see Editing a character in play in docs/engine/characters.md): a step says whether it may be revisited, always, with the GM's approval, or never, and the change is applied to the character as play left it
* Validation, showing which game system or scenario rules a character breaks and why
* Export of a character sheet to print or PDF. Built in the page: Print opens the browser's print dialog, whose Save as PDF makes the file (see Printing a sheet in docs/page/sheets-and-themes.md)
* Import and export of characters between game worlds using the same game system. A user's library of characters, by game system and outside any world, is built (see Users and their libraries in docs/server/users.md), and one can fill a seat of a world and go back with what it gained (see Library characters in seats in docs/engine/characters.md)

## Character Creation

The first of this is built (see Creation in docs/engine/characters.md, and Making a character in PAGE.md), which say what is and is not: steps, budgets, drafts, dependencies between Choices, help, and rolled steps, for a library. Editing a finished character, and the GM's approval of an edit or an offer, are built (see Editing a character in play in docs/engine/characters.md). Generation methods as a GM's choice, overrides, higher level creation and templates are not.

### Choice Processes

* A game system defines character creation as a Choice Process, e.g. choose ancestry, then class, then background, then ability scores, then skills, then equipment
* Each step defines
  - Its options, which may be a fixed list or a Reference (e.g. "all spells of level 1 on the Wizard list")
  - How many options may or must be picked (e.g. "choose 2 skills from this list")
  - Prerequisites for each option, as conditions in the game definition language (e.g. "Paladin requires STR 13 and CHA 13")
  - Costs against Budgets, if any
  - Whether the step is required, optional, or only shown when a condition is met (e.g. "choose a Fighting Style" only for Fighters)
* Steps may add further steps based on earlier Choices (e.g. choosing a class adds a "choose subclass" step at level 3)
* The wizard shows each option's prerequisites and costs, and explains why an option is unavailable

### Dependencies between Choices

* The engine tracks which later Choices depend on each earlier Choice (through prerequisites, option lists and Budgets)
* When an earlier Choice is changed, dependent Choices which are no longer valid are flagged for review rather than silently removed, and the player must confirm or replace them before the character is complete
* Choices which are still valid are kept

### Budgets

* Budgets and the costs of each option are defined by the game system (e.g. a point buy cost table), and may be changed by the scenario or a Content Layer
* Spending is checked as the player makes Choices; a Budget may not go below zero unless the game system allows it
* Unspent Budget is shown, and the game system can state whether it must be fully spent, can be carried over, or is lost

### Generation Methods

* A game system may offer several methods for a step, e.g. ability scores by point buy, standard array, or rolling
* The scenario or GM chooses which methods are allowed
* Rolled values use seeded, logged rolls (see Dice and Randomness), so results can be audited
* The GM may require rolls to be made live in a session or witnessed, limit rerolls, or set a minimum total (e.g. "reroll if total modifiers are below +2")

### Starting Equipment

* Equipment packages to choose from, defined by class, background or scenario
* Alternatively, buying equipment from a starting gold Budget using the game system's item prices
* The scenario can restrict or add items available at creation

### Draft Characters

* A character being created or advanced is a Draft Character, which is outside the game world
* Recalculation applies to a Draft Character, so the sheet updates live as Choices are made
* A Draft Character's rules do not run and it emits no events; it does not take part in the tick loop
* A Draft Character enters the game world through a single "character created" (or "character advanced") event, which applies all of its Choices at once
* Drafts are saved, so a player can leave the wizard and return later

### GM Approval

* A completed Draft Character may be submitted to the GM for approval, if the scenario or GM requires it
* The GM can approve it, return it with comments, or edit it directly. Built (see Editing a character in play in docs/engine/characters.md), for a library character offered to a seat and for an edit of a seated one: the GM accepts or applies, sends back with a reason, or makes GM edits once it is seated
* The GM can override any rule for a specific character (e.g. allow an option the player does not meet the prerequisites for); overrides are recorded on the character and shown by Validation and Explain

### Scenario and House Rule Overrides

* Scenarios and Content Layers can restrict options (e.g. "no gunslingers in this campaign"), add new options (e.g. homebrew ancestries), change prerequisites, change Budgets, and change which generation methods are allowed
* Scenario constraints include the starting level, starting wealth and any required Choices (e.g. "all characters are members of the Thieves' Guild")

### Higher Level Creation

* Creating a character above the starting level runs the creation Choice Process followed by the advancement Choice Process once for each extra level, so creation and levelling up use the same rules
* The wizard may present these as a single flow

### Quick NPC Creation and Templates

* GMs can create NPCs from Character Templates without going through the full wizard
* Templates may leave some Choices open to be filled in by the GM or generated randomly (e.g. random name, random ancestry from a weighted list)
* Random NPC generators defined by the game system or scenario
* Scenarios can provide pregenerated characters, which players can pick and optionally customise

# Inventory and Equipment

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

# Combat

Combat is built from the general engine features (Encounters, Time and Turns, Actions, Resolution Pipelines, Prompts, Game Effects and Watchers) rather than being a separate subsystem, so game systems which are not combat focused can use the same mechanisms for chases, social conflicts or heists.

## Encounter Lifecycle

* Starting an Encounter: the GM (or a rule, e.g. an ambush trigger) selects participants, determines surprise, and rolls Initiative. The game world switches to structured time
* Participants may join or leave part way through, e.g. reinforcements arriving, a character fleeing off the map. Built, with the GM or the rules choosing who takes part (see The GM in docs/engine/gm.md)
* Ending an Encounter: by the GM, or by a rule (e.g. "no hostile participants remain"). The game world switches back to free time, and Game Effects with an "until end of encounter" Duration expire
* Initiative variants defined by the game system: individual, side (all players then all enemies), group (identical NPCs share a Turn), card drawn, re-rolled each Round, or simultaneous declaration then resolution
* Delaying, readying an Action for a trigger (e.g. "attack the first enemy that comes through the door"), which is implemented as a temporary Watcher or event triggered rule

## Actions and Action Economy

* The game system defines Actions, each with
  - Costs against per-turn Budgets, e.g. action, bonus action, reaction, movement, free actions, action points
  - Prerequisites, e.g. "requires a melee weapon", "not while grappled"
  - Targeting rules (see Targeting)
  - A Resolution Pipeline
* Action Budgets are refilled by events, e.g. actions at the start of the entity's Turn, reactions at the start of each Round
* Skills, items, spells and statuses can add, remove or change Actions, e.g. a feat granting an extra attack, a stunned status removing all Actions
* Views show each character's available Actions, with unavailable ones greyed out and the reason shown (e.g. "No bonus action remaining", "Target out of range")

## Resolution Pipelines

* Each game system defines one or more Resolution Pipelines as an ordered list of stages, e.g. declare, target, attack roll, compare to defence, hit or miss or critical, damage roll, mitigation, apply
* Every stage emits an event, so rules and Reactions can act at the right moment, e.g. a Shield spell after the hit is known but before damage is rolled, resistance at mitigation
* Rules may change the outcome of a stage, e.g. turn a hit into a miss, add damage dice, reroll
* Pipelines must support a range of resolution styles
  - Roll plus modifiers against a target number (e.g. d20 systems)
  - Roll under a value (e.g. d100 systems)
  - Dice pools counting successes
  - Graded results (e.g. 2d6 with miss, partial success and full success)
  - Opposed rolls, where both sides roll
  - No roll, e.g. automatic hits or resource spending
* Multiple targets: each target resolves its own stage where required (e.g. each creature in a fireball makes a saving throw). The game system states whether targets roll automatically or are Prompted, and all targets' results are resolved before damage is applied

## Damage, Healing and Mitigation

* Damage types defined by the game system, e.g. fire, slashing, psychic
* Damage in parts: one hit is one roll, whose terms and what is added to it are its parts, each with its own tags, e.g. a damage type, and its source, e.g. a weapon, Sneak Attack or Hunter's Mark, so resistance applies to a part and the log says where each came from (see A roll's parts in docs/dsl/rolls.md)
* Mitigation applied in an order defined by the game system: immunity, resistance, vulnerability, flat reduction, temporary hit points, absorption
* Healing, temporary hit points and maximum hit point changes as distinct operations
* Stored versus derived values follow Recalculation, e.g. current hp is stored and changed by damage, maximum hp is derived

## Statuses and Effect Stacking

* Statuses are Game Effects defined by the game system, with Durations, and may add or remove Actions, change attributes and grant advantage or disadvantage
* Stacking Groups control how Game Effects combine, as defined by the game system
  - Same effect from the same source does not stack, only the most recent or strongest applies
  - Only the highest bonus within a Stacking Group applies (e.g. armour bonuses)
  - Bonuses in different Stacking Groups add up
  - Some effects replace others (e.g. a new polymorph ends the previous one)
* Sustained effects: an Effect Instance may depend on its source sustaining it, and ends when the source stops (see Sustained Effects under Abilities)
* Views show all active statuses and effects on an entity, with their source and remaining Duration

## Targeting

* Actions define valid targets: self, single creature, multiple creatures, area of effect template, point on the map, item, Effect Instance (e.g. ending or countering another effect), Zone, or an Ability use in progress
* Range, reach, line of sight and line of effect are checked using the map (see Maps)
* Cover levels calculated from the map, with effects defined by the game system
* Target filters, e.g. "enemies only", "willing creatures", "creatures that can hear you"

## Movement and Position

* Movement is a path of steps, not a teleport. Each step emits an event, so opportunity attacks, traps, auras and difficult terrain can act part way through a move
* Movement may be interrupted by a rule (e.g. an opportunity attack knocks the mover prone), which stops the remaining path
* Forced movement (push, pull, teleport) is distinguished from voluntary movement, as many game systems treat them differently
* Positional rules defined by the game system, e.g. flanking, zones of control, reach, facing, elevation
* Theatre of the mind mode for games without a map: abstract positions such as engaged, near, far and range bands, with the same Actions and targeting rules applied to them

## Defeat, Dying and Death

* Defeated states defined by the game system, e.g. unconscious, dying, stable, dead, fled, surrendered
* Transitions between states are Watchers (e.g. "WHEN hp <= 0 EMIT falls unconscious"), and the game system or GM chooses which require GM confirmation
* Death saves and similar mechanics as Prompts or automatic rolls at the start of the dying character's Turn
* Defeated NPCs may become lootable containers on the map, with their inventory visible to players

## GM Combat Tools

* Encounter builder: choose participants and placement on a map, with difficulty estimates from rules in the game system. Choosing participants is built (see The GM in docs/engine/gm.md), and difficulty, from a function the game system names (see Turns and Encounters in docs/engine/turns.md); placing them on a map as it starts is not
* Group control of NPCs: group Initiative, mass rolls, "apply damage to all selected", "all selected make a Dexterity save". Commands a game system offers the GM, run on a selection through its own rules, are built (see The GM in docs/engine/gm.md), and group Initiative (see Turns and Encounters in docs/engine/turns.md)
* NPC automation: simple behaviour rules for minor NPCs (e.g. "attack the nearest enemy"), optionally driven by the AI GM assistant via MCP. The GM hands any character to the rules, which take its turns through the game's own rule on the turn event, and switches between an automatic and a manual GM (see The GM's hands free in docs/engine/gm.md); behaviour rules are content
* Manual overrides: apply damage or healing directly, change any roll or result, add or remove statuses, skip a Turn. Overrides are recorded on the Timeline and shown by Explain. Damage and healing from a creature's line, by the game's own commands in its sheet, are built (see The GM's table on the page in docs/page/gm-screen.md)
* Approximate visibility of NPC state for players, e.g. "unhurt", "bloodied", "near death" instead of exact hit points, using Visibility. A sheet's `line`, `card` and `badge` show it, each part to whom its `visible` says (see The GM's table on the page in docs/page/gm-screen.md)
* The GM's table: the turn order as a tracker of each creature's `line`, the chosen creature's stat block, the scene by place, the party, and what the rules did, in panels the GM lays out across windows and monitors, kept on the server, with a table display for the players' screen (see The GM's table on the page in docs/page/gm-screen.md)
* Combat log of every Action, roll and outcome, generated from the Timeline
* Undo of the last Action, using tick undo (see Persistence and History). The GM can undo any of the last 20 ticks, with the dice going back too (see The GM in docs/engine/gm.md)
* View of future timeline events, updates as they are discovered/added and removed as they occur, e.g. player moves, npc attacks, spell effect ends, etc

# Abilities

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

# Persistence and History

* Autosave of the game world, and manual Snapshots at any tick
* Undo of the last tick(s), restoring state from the Timeline and Snapshots. Undo is recorded on the Timeline as a reversal; it never deletes history. The GM can undo up to 20 ticks, back to a restart or a chapter's start, from the world kept before each (see The GM in docs/engine/gm.md)
* Replay of the Timeline from a Snapshot, which gives the same results because rolls are seeded
* "What if" branches, which run from a Snapshot without changing the main game world, and can be discarded or merged
* Backups and restore of the full game database

## Timeline

The Timeline is a complete, persistent history of the game world. It must be possible to answer "what happened, and why?" for any moment in any game, both for debugging rules and for analysing game balance.

### Completeness

Everything which happens in the game world is recorded, including
* Events submitted by Users, including rejected submissions with the reason (e.g. "not your Turn", "target out of range")
* Events emitted by rules, Watchers, Resolution Pipeline stages, Duration expiry and the Queue
* Every rule execution, with the rule, its entity and the event which triggered it
* Every state change: attribute values before and after, entity moves, Activation State transitions, entities created and removed, ownership and Controller changes
* Every roll, with the dice, seed, faces rolled and interpreted result, including physical dice results entered by Users
* Every value an action or rule works out on the way to a result (e.g. each modifier, the final chance, whether a check succeeded), with the values it was worked out from, so any roll can be explained from the Timeline alone
* Prompts and Pending Decisions, who answered them, their answer, and whether it was a timeout, a standing answer or a GM override
* Conflicts, and how each was resolved
* Halted ticks, with the diagnostics shown to the GM, even though their state changes were not committed
* Changes made outside the tick loop: GM edits and overrides, game world setting changes, Content Layers switched on or off, game system and scenario versions loaded, migrations run
* Session boundaries, and Users joining and leaving
* Undo, as a reversal entry referring to the ticks undone

Derived Attribute values are not recorded on every change, as they can be recalculated from stored values; the Derived Attributes shown to Users at the end of each tick may be recorded for convenience.

### Entries

Each entry records
* Tick, Pass and sequence number within the Pass
* Real time and Game Time
* Who or what caused it: a User (with their Role), a rule, a Watcher, the engine, or the GM
* Its cause: the entry which led to it, so the full chain of causes for any change can be followed back to the User action or scheduled event which started it
* The entities involved
* The game system, scenario and Content Layer versions in effect, so entries remain meaningful after content changes
* Its Visibility, inherited from the entities and rolls involved

### Integrity

* The Timeline is append-only: entries are never edited or deleted during normal operation. Corrections, undo and GM overrides are new entries
* The Timeline, together with Snapshots, is sufficient to reconstruct the state of the game world at any tick
* The Timeline is kept in full by default. A GM may archive old sessions to separate storage, but history is never discarded silently

### Debugging

* Show the state of the game world at any past tick
* Show the difference between any two ticks
* Follow the chain of causes for any entry, forwards ("what did this lead to?") and backwards ("why did this happen?")
* Explain and the rule debugger can be used on past ticks as well as the current one
* Replay a range of ticks against a changed game system (e.g. a fixed rule), and compare the results with the original

### Game Balance Analysis

* The Timeline can be queried and exported in a structured form for analysis outside the engine
* Built-in summaries, e.g.
  - Success rates of Actions and Abilities, by user, target, and game system version
  - Damage and healing per Round, per Encounter and per character
  - How often each Ability, item and Action is used, and how often each is never used
  - Resource spending and recovery, e.g. how much of each Budget is left at each Recovery Period
  - Encounter length, outcome, and defeat rates
  - Distributions of roll results compared with the expected distribution, to check dice definitions
* Comparison between game system versions, using the versions recorded on each entry
* Analysis across several game worlds using the same game system, for game system designers, only with the agreement of each game world's GM and with User identities removed
* Exports and analysis respect Visibility: players only see entries they are allowed to see, and only the GM can export the full Timeline

# Content Management

* Game systems and scenarios are versioned
* When a game system or scenario used by a running game world is changed, a migration updates existing entities (e.g. renamed attributes, new required attributes), and reports anything it could not migrate
* Content Layers allow house rules and homebrew to override a base game system or scenario, and can be switched on and off per game world
* Import and export of Content Packs, for sharing game systems, scenarios, maps and characters
* Licence metadata on Content Packs (e.g. SRD, OGL, Creative Commons, proprietary) which is shown to users and kept on export

## Content Layers and Patches

Content Layers change a base game system or scenario with patch operations, rather than by copying and replacing whole definitions (an approach used by RimWorld's XML patches). A house rule which makes stones hit harder changes the Stone's `BONK`, and nothing else, so it keeps working when the base game system is updated, and several layers can change different parts of the same definition.

### Patch operations

Each patch targets a block by reference (e.g. `definition.stone`, `entity_type.being`, `action.throw`, `entity.rabbit`, `table.items["stone"]`), and applies one or more operations
* **Set**: change attribute values, arguments or defaults (e.g. the Stone's `BONK` to 2, an action's `label`)
* **Add to / remove from a list**: add or remove items of a list or set, without replacing the rest (e.g. add the tag "wet", remove an exit)
* **Add a block**: add a new nested block (e.g. a new attribute on an entity type, a new `require` on an action, a new effect)
* **Remove a block**: remove a nested block or a whole definition (e.g. remove the Rabbit from a scenario, remove an action's `require`)
* **Replace a block**: replace a nested block entirely, for changes too large to express as smaller operations
* **Add, change and remove table rows**: patches to a table's rows apply before definitions are generated from it, so everything generated from the row stays consistent

Illustrative syntax (to be specified in DSL.md)

```hcl
patch "harder_stones" {
  target = definition.stone

  set {
    BONK = 2
  }
}

patch "slippery_when_wet" {
  target = definition.stone

  add {
    TAGS = ["wet"]
  }
}

patch "angry_creatures" {
  target = entity_type.creature

  add_block "attribute" "ANGER" {
    type    = number
    default = 0
  }
}

patch "no_rabbit" {
  target = entity.rabbit
  remove = true
}
```

### Order and conflicts

* Layers are applied in a defined order: the base game system, then the Content Layers the GM puts under the scenario, then the scenario, then the Content Layers the GM puts on top of it, each in the order chosen for the game world. A layer under the scenario is a house rule for the whole campaign, and stays when a chapter changes the scenario; one on top can also change what the scenario says (see Content Layers in docs/dsl/content-layers.md). A layer can declare layers it must come after, and layers it cannot be used with
* Patches within a layer apply in the order of their file path, then their position in the file
* Two layers setting the same value is allowed (the later layer wins), but is reported to the GM as an overlap when the layers are enabled, so surprising combinations are visible
* A patch can be conditional on another Content Pack being present (e.g. a compatibility patch which only applies when a particular homebrew pack is enabled)
* A patch whose target does not exist is an error, unless the patch is marked optional (e.g. a patch for a definition another, optional layer adds)

### Checking and history

* The whole game system is checked after all patches are applied, with the same load-time checks as unpatched content, so a patch which breaks a reference or creates a circular dependency is reported like any other error, naming the patch which caused it
* Patching happens when a world is created (or when layers are changed), and the patched definitions are stored in the world file, so play never re-reads or re-applies patches
* Every value records which layer last set it, so Explain can answer "why is the Stone's BONK 2?" with "set by the 'harder_stones' patch in the House Rules layer"
* The Timeline records which layers, and which versions of them, were enabled, and when they were changed

# Rulebook Rendering

Generate a readable rulebook for a game system or scenario, as HTML for reading on screen and PDF for printing, from the same definitions the engine plays. The rulebook can then never disagree with the rules as implemented.

## Content

* Generated from the definitions
  - Entity types and their attributes, with labels, descriptions and how Derived Attributes are calculated (e.g. "Hit Bonk = Strength + the Bonk of a weapon in hand")
  - Item, Ability and creature definitions, as stat blocks and tables (e.g. a weapons table generated from the weapons Table)
  - Actions, with their requirements and the reasons shown when they cannot be taken
  - Rules, states, Choice Processes (e.g. character creation step by step) and Random Tables
* Written by authors
  - Rules text and explanations attached to definitions (e.g. a `rules_text` argument on any block), for things the generated text cannot express well
  - Chapters and sections (e.g. "Introduction", "Playing the Game", "Running the Game"), written in Markdown files referenced from the DSL, which place the generated content within them
  - Artwork and handouts from the Content Pack
* Generated text is plain and consistent, and authors can replace it for any block with their own wording

## Variants

* Player's and GM's editions of the same rulebook, using Visibility: GM-only rules, secret NPC notes and scenario spoilers appear only in the GM's edition
* Rulebooks with Content Layers applied, e.g. "Uugh! with House Rules", marking where house rules change the base game
* Scenario booklets: places, NPCs, items, maps, handouts and GM notes for one scenario
* Change lists between two versions of a game system or scenario, generated from the differences between their definitions

## Layout

* Table of contents, index and cross references (e.g. "see Throw, page 12"), generated automatically
* Layout themes, including a print friendly theme and a screen reader friendly HTML version
* Page size and format options for print (e.g. A4, US Letter, A5 booklet)
* Rendering is part of `charming-rpg` (e.g. `charming-rpg book <dir>`), so it can run in a build or release process for a Content Pack

# Authoring Tools

* Explain: for any Derived Attribute, show how its value was calculated, listing each attribute, modifier and rule which contributed (e.g. "Why is my AC 17?"). Built in MVP 17 as attribute provenance: a value's explanation, with each read and each status's part, and for a stored value its history of changes, on the sheet, the GM's screen, character creation and the TTY (see Explain in docs/engine/explain.md)
* Explain for events: show which rules an event triggered, and why other rules did not trigger
* Explain for inactive rules: show rules which would apply but are not active, and which Activation State is missing (e.g. "Ring of Protection +1 AC: inactive, ring is worn but not attuned")
* Game definition language editor with syntax highlighting, completion and validation
* Rule debugger, which can step through a tick Pass by Pass and rule by rule, and inspect the world rule queue and Watcher states
* Unit tests for game systems and scenarios: set up a world state, submit events, and check the resulting state
* A sandbox game world for trying out rules without affecting a real game

# Architecture

The architecture consists of
* A persistent game database, including the Timeline
* A game engine which runs a tick loop
* An abstract game state model in memory
* A set of View models (e.g. one or more per player, one or more for GM) which are abstract definition trees in the game server
* An API which supports:
   * Query the View models
   * Query the game state
   * Submit an event
   * Request using a pool to calculate an outcome and submit an event ("Player Wizme rolled 4D4 Magic Missile damage")
   * Subscribe to changes to View models and game state, with updates pushed to clients (e.g. over WebSockets or Server Sent Events)
   * Explain a Derived Attribute or event (see Authoring Tools)
   * Query and export the Timeline, subject to Visibility (see Timeline)

The API exists as an HTTP server, `charming-rpg serve` (see The API server in docs/server/api-server.md, and docs/API.md for clients). It queries view models and game state, submits actions, answers Prompts and the GM's requests for time, pushes notices of changes as Server Sent Events, and pages through the Timeline. Requests carry a player or GM token per world, or a signed-in user's session (see Signing in in docs/server/signing-in.md). Views show each player what the game system lets them see (see Visibility in docs/engine/visibility.md), and the Timeline and raw game state stay GM only. Each member of a world can play their own character (see Players and seats in docs/engine/seats.md). It explains any value, with what each part read (see Explain in docs/engine/explain.md), and rolls pools of several kinds of dice (see Dice in a roll in docs/dsl/rolls.md). Its clients so far are `charming-rpg remote play`, line by line, and the web page (see The page and the module in docs/page/module.md).

# UI

* UI is an abstract View model in the game server
* Various concrete views, e.g. web browser, phone app, plain TTY, MCP server may use the abstract view API
* Concrete UIs should allow players to inspect the views, use dialogs and editors, and submit events via trigger widgets like buttons or dialogs
* AI GM assistant via the MCP server, e.g. to summarise sessions, suggest rulings for conflicts, or run NPCs, limited to what the GM's Role may see and do

# To Review Later

* Multi-player and session management, after the MVP. FEATURES.md currently covers Users, Roles, Visibility and Concurrency, but not how people actually get into and out of a game, e.g.
  - Accounts and authentication: built, through OpenID Connect (see Signing in in docs/server/signing-in.md)
  - Creating game worlds, inviting players, and joining and leaving a game: creating and joining are built; leaving is not
  - Sessions: starting and ending a play session, attendance, and what happens to absent players' characters (see Sessions in docs/engine/seats.md). Scheduling sessions is a calendar's, integrated and never built (see Scheduling sessions: integrated, never built, in BACKLOG.md)
  - Presence (who is online), disconnection and reconnection part way through a tick or Prompt
  - Hosting: a central server, a GM-hosted server, or both

# Open Questions

* When a new rule is added to the rule queue during execution, is the queue re-sorted by priority, or does the new rule run after all current rules?
* How are rules with equal priority ordered?
* Can several Prompts be outstanding at once (e.g. six targets of a fireball each deciding whether to use a Reaction)? If so, are they answered in parallel, or in Initiative order so that later players can see earlier answers? (Proposed: one at a time, in Initiative order; see Roll Modifiers, Reactions and Held Actions in docs/dsl/rolls.md)
* Can a Reaction itself trigger further Reactions (e.g. a counterspell against a counterspell), and is there a depth limit? (Proposed: yes, limited by each reaction's costs and a depth limit of 10; see Roll Modifiers, Reactions and Held Actions in docs/dsl/rolls.md)
* Should Watchers which become true within the same Pass fire in a defined order (e.g. by priority), and can one Watcher's outcome cancel another's before either fires?
* What is the difference between a mob on the Off Map and a mob in a "Parked" party? Can a party be parked on a map?
* Who owns a Minion: the Owner of its primary character, or can it be owned separately? What happens to a Minion when its primary character is removed?
* Is in-world ownership of items (the party owns the tent) a game system attribute, or should it use the Owner field? Owner currently means the User who controls an entity, which is a different thing
* How do Skills (aka feats) relate to Abilities? Should Skill be limited to passive rules, with anything a character actively uses being an Ability?
* When a User controls several characters with different beliefs about an illusion (e.g. a player with a companion, or the GM's NPCs), which character's beliefs does their view use?
* Can an Effect Instance be partially ended (e.g. removing one target from a multi-target effect), or must it be split into one Effect Instance per target?
