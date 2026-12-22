# Top-level blocks

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

| Block | Labels | Purpose | Referred to as |
|---|---|---|---|
| `system` | id | Game system name, version and `description` (a sentence or two on what the game is, for a player choosing one), and its Game Time (see Time in docs/dsl/time.md) | |
| `entity_type` | name | A type of entity, with its attributes, derived attributes, slots and containers | `entity_type.<name>` |
| `definition` | name | A reusable definition of an entity, e.g. an Item Definition | `definition.<name>` |
| `event` | name | An event which can be emitted, with its log message | `event.<name>` |
| `action` | name | Something an entity can do | `action.<name>` |
| `action_modifier` | name | What changes an action as it is chosen, for a price, e.g. Metamagic (see Action modifiers in docs/dsl/actions.md) | its name, in an action's `with` |
| `rule` | name | A rule triggered by an event, an action, or a condition becoming true (`becomes`) | |
| `watcher` | name | Emits an event when a condition becomes true | |
| `reaction` | name | A choice offered to a player through a Prompt, in response to an event (see Reactions in docs/dsl/rolls.md) | |
| `command` | name | Something the GM runs on the entities they select, with values they give (see Commands in docs/dsl/commands.md) | its name, in a sheet's `actions` |
| `ask` | name | Something the GM asks of an entity, which its player answers, such as a check (see Asks in docs/dsl/asks.md) | its name, in the API |
| `ready` | name | What a held action can wait for: an event and a condition (see Held actions in docs/dsl/rolls.md) | its name, in the API |
| `roll_modifier` | name | A lasting change to rolls before they are made (see Before the roll: roll modifiers in docs/dsl/rolls.md) | |
| `roll_tag` | name | A kind of roll, which roll modifiers and rules answer (see Roll tags and flags) | `roll_tag.<name>` |
| `roll_flag` | name | A flag a roll modifier gives a roll, which the roll reads (see Roll tags and flags) | `roll_flag.<name>` |
| `outcome` | name | How a kind of roll can come out: ordered grades, e.g. miss, partial and full, and extras beside them (see Outcomes in docs/dsl/rolls.md) | `outcome.<name>.<grade>` |
| `group` | name | A set of statuses of which an entity has one at a time, with an optional `label` (see Statuses in docs/dsl/statuses.md) | |
| `stacking` | name | How numbers from different sources combine: `combine` is `"highest"`, `"sum"` (with an optional `cap`) or `"first"` (see Stacking in docs/dsl/statuses.md) | |
| `status` | name | Something lasting on an entity, e.g. blessed or a sheep. It came from somewhere, and can change what the entity's values read as (see Statuses in docs/dsl/statuses.md) | `status.<name>` |
| `sustain` | name | A kind of effort a source keeps up, e.g. concentration, with a limit (see Sustaining in docs/dsl/statuses.md) | `sustain.<name>` |
| `recovery` | name | A rest or other recovery, which gives back what refills on it (see Abilities in docs/dsl/abilities.md) | `recovery.<name>` |
| `grant` | name | What a definition gives, written apart from it and naming it with `of` (see What a definition gives in docs/dsl/abilities.md) | |
| `symbol` | name | A symbol a game's own dice show (see Declared dice in docs/dsl/dice.md) | `symbol.<name>` |
| `die` | name | A game's own die, with its faces (see Declared dice in docs/dsl/dice.md) | `die.<name>` |
| `clock` | name | A clock of segments, filled towards something (see Clocks in docs/dsl/clocks.md) | `clock.<name>` |
| `table` | name | Rows of data, read by lookups or made into blocks (see Tables in docs/dsl/tables.md) | `table.<name>` |
| `function` | name | A named, pure calculation, used in expressions like a built-in function (see Procedures and Functions in docs/dsl/procedures.md) | `<name>(...)` |
| `procedure` | name | A named group of effects, used like a built-in effect (see Procedures and Functions in docs/dsl/procedures.md) | `effect "<name>"` |
| `panel` | name | A View Panel | `panel.<name>` |
| `view` | name | A View, made of panels | `view.<name>` |
| `sheet` | name | How an entity type's sheet is laid out (see Sheets in docs/dsl/sheets.md) | its name, in a step's `sheet` |
| `theme` | name | A look a game system can name for the page (see Themes in docs/dsl/sheets.md) | |
| `tileset` | name | Grounds and walls drawn with pictures, for maps (see Tile sets in docs/dsl/maps.md) | |
| `choice_process` | name | How a character is made, at most one in a game system (see Choice processes in docs/dsl/choice-processes.md) | |
| `scenario` | id | Scenario name and version, game system (and the least version of it needed) and player character | |
| `entity` | name | A starting entity in a scenario | `entity.<name>` |
| `map` | name | A starting entity which is a map, with its grid, walls and so on (see Maps in docs/dsl/maps.md) | `entity.<name>` |
| `ending` | name | A way the scenario can end, with what the GM reads out and its rewards (see Endings in docs/dsl/scenarios.md) | `ending.<name>` |
| `character_rule` | name | What a scenario requires or prefers of the characters made for it, for one step of the game's creation (see Characters fitting a scenario in docs/dsl/scenarios.md) | none |
| `session_question` | name | What the GM is asked as a session starts, and the command each answer runs for the party (see Session questions in docs/dsl/session-questions.md) | its name, in the API |
| `encounter` | name | A fight the scenario prepares, which the GM or a rule starts (see The `encounter` block in MVP44.md) | `encounter.<name>` |
| `recipe` | name | A feature a game system offers a GM to make in one step: a few typed questions, then the blocks they make (see Recipes in docs/dsl/recipes.md). Only a game system declares one | its name, in the API |
| `workshop` | name | How the workshop's Editor lists the kinds a scenario may add: in groups, each kind with a sentence, those a GM makes often first (see The workshop block in docs/dsl/workshop.md). Play never reads it | its name, in a patch's `target` |

A Content Layer's `layer` and `patch` blocks are in a layer's own folder, not in a game system or a scenario (see Content Layers in docs/dsl/content-layers.md).

Two of these are met in almost every section before their own, Procedures and Functions, which comes after Events, Actions, Effects and Rules, as it builds on them:
* A **function** is a named calculation: it takes parameters, `param.<name>`, and gives a value, and is called in an expression as a built-in one is, e.g. `bonk_of(self.hand, "weapon")`
* A **procedure** is a named group of effects: it takes parameters, may make rolls and give results, and is called as an effect is, e.g. `effect "check" "throw" { chance = self.THROW }`, a call named `throw`. Its results are read by the call's name, e.g. `call.throw.success`. Most of a big game's rules are procedures, e.g. an attack, a saving throw or damage dealt
