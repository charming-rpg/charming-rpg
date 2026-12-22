# Combat

Part of [Charming: the features](../../FEATURES.md), which lists every section.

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
