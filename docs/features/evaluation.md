# Evaluation

Part of [Charming: the features](../../FEATURES.md), which lists every section.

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
