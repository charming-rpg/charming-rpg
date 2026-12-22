# Open Questions

Part of [Charming: the features](../../FEATURES.md), which lists every section.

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
