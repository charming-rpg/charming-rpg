# Persistence and History

Part of [Charming: the features](../../FEATURES.md), which lists every section.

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
