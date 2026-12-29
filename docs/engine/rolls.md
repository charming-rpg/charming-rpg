# Rolls

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A roll is made in three parts: **before**, when roll modifiers gather flags, dice and additions (see Before the roll: roll modifiers in docs/dsl/rolls.md); **the roll's moment**, when the dice are thrown, the outcome is worked out, and rules and reactions may change it; and **after**, when the action, rule or procedure goes on with the final roll. The language is in Roll Modifiers, Reactions and Held Actions in docs/dsl/rolls.md. This is how the engine runs a roll, keeps its record, and stops for a player's answer.

## The roll's moment

The language for it is in The roll's moment, Changing a roll and Reactions in docs/dsl/rolls.md. Making a roll has these steps:

1. **Gather** the roll modifiers, dice and additions
2. **Roll** the dice
3. **`engine.roll_made`**: rules and reactions on it run at once, and may change the roll
4. **Outcome**: `succeeds`, or the grades, are worked out, and recorded
5. **`engine.roll_resolved`**: rules and reactions on it run at once, and may change the roll again, after which the outcome is worked out again. If they change something else instead, the outcome is worked out again too, and kept if it differs, with the first outcome recorded as a step: Shield's +5 AC, including against the attack which set it off, turns that hit into a miss when the attack is less than the new AC, with no change to the roll
6. **`engine.roll_settled`**: rules and reactions on it run at once, with the final roll and outcome, and cannot change it, e.g. to give back what was spent on a change which did not turn the outcome
7. The action, rule or procedure continues, with `roll.<name>` holding the final roll and outcome

* `engine.roll_made`, `engine.roll_resolved` and `engine.roll_settled` are the engine's own events, in the `engine` namespace, always written in full (see The engine's events in docs/dsl/naming.md). A game system does not declare them. Their target is the roller, and rules read the roll as `trigger.roll`: the same values as `roll.<name>`, with its `name`, its `roller`, and `against`, the entity the roll is against, if any
* **At once** means before the action continues, not in the next Pass. Rules on these events run in priority order, as in a Pass, then reactions are offered (see Offering reactions)
* **Changes are seen at once.** What rules and reactions do during the roll's moment (e.g. spending a reaction) is applied straight away, so the rest of the action sees it, and a cost paid cannot be spent twice in one action. This is the one exception to an action's single moment (see When effect arguments are evaluated in docs/dsl/language-rules.md), and is limited to the roll's moment. An `emit` there is processed in the next Pass, as usual
* The same happens for a roll in a procedure, called from an action or a rule
* **Listing actions makes no rolls**, so it sends no roll events
* A roll in a rule or reaction run at a roll event (e.g. a reaction which rolls) has its own moment, nested. More than 10 levels halts the tick, as the Pass limit does
* **A game system with no rule or reaction on a roll event** does not send it: one with none on any of them makes and records its rolls with no roll events
* A change at `engine.roll_made` is made before anyone knows the outcome. After a change at `engine.roll_resolved`, the outcome is worked out again, and recorded again; `engine.roll_resolved` is not sent a second time
* **`engine.roll_settled` hears the roll as the action will see it**, every change and its source in `parts`, so a cost paid for a change can be given back when the outcome stayed the same, e.g. a fifth edition game's Tactical Mind, whose Second Wind is not spent if the check still fails. A change there is a load error, and one made through anything else halts the tick, so it is sent once and nothing it does can call for it again
* Each die keeps its earlier faces (`rerolls`), so "only once" is a condition on the die, e.g. `dice = length(each.rerolls) == 0`
* The roll record gains an `outcome` step only when the roll is changed after its outcome, so the first outcome can still be explained

## Graded outcomes

How the engine works out and keeps a roll's grade, extras and margin (see Outcomes in docs/dsl/rolls.md):

* **When**: at step 4 of a roll's moment, where `succeeds` is worked out: the margin first, then every grade's condition and every extra, not only until one holds, so the Timeline can say why each grade was or was not reached. A roll changed after its outcome has its margin, grade and extras worked out again, and recorded again with what changed, as `succeeded` is
* **On the Timeline**: a roll's entry has its `grade`, `extras` and `margin` beside `succeeded`. `graded_reads` records what each condition read, by name: `margin`, then `grade.<name>` and `extra.<name>`, each in the outcome's order, however the roll writes them (see Ordering in docs/dsl/language-rules.md). `outcome_reads`, which the entry's text gives, holds what every grade's condition read, for a graded roll
* **The entry's text** gives the grade in place of "succeeded" or "failed", then the extras which are true or not 0, in the outcome's order, then the margin: "steady 2d6 = 5 partial (from this.total = 5, self.SALT = 2)"; "check 1d100 = 12 special, improves 0.5, margin 63"
* **Stored**: the roll record in a world file has `grade`, `extras` and `margin`
* Who sees them: see Dice and symbols in docs/engine/visibility.md

## A die's record

A roll record holds every die thrown, kept or not, each with what it showed, so the Timeline can explain any of them, and outcomes can read symbols as they read numbers.

| Read | Gives |
| --- | --- |
| `this.rolled` | The number each die showed, kept or not, explosions included, in the order thrown. A face with no number gives 0 |
| `this.faces` | The same, for kept dice only. A die which compounds gives its sum |
| `this.natural` | The sum of `faces` |
| `this.symbols.<name>` | How many of the symbol the kept dice show |
| `this.terms.<name>` | A term's own record |
| `this.dice` | The notation thrown, as text |

Each die in the record has, beside its sides, face, whether it is kept and its earlier faces:
* `die`: the declared die it is, or `null` for `NdM`
* `symbols`: the symbols its face shows, in the order the face writes them
* `no_number`: for a face with no number, whose `face` is 0
* `parts`: for a die which compounds, each face it showed, e.g. `[8, 8, 2]`; its `face` is their sum
* `exploded_from`: for a die which `!` added, the die it came from
* `term`: the term it belongs to, for a roll with `term` blocks
* `group`: which term of the roll's notation it was thrown for, so which dice are kept can be worked out again after a re-roll
* `dropped`: for a die no longer part of the roll

A rule reads the record of a die of the roll's own, still part of it, as one of the roll's `rolled_dice`, or as `each` in a `reroll`'s `dice` condition. Both have its `place` in `rolled`, `sides`, `face`, `kept`, `rerolls`, `die`, `symbols` and `parts`, so a game can re-roll a blank face, a die which did not explode, or the dice a player chose. The `place` is worked out as the record is read, and is not stored.

A world file keeps every die's record, and a game's dice and symbols are part of its stored definitions.

## A roll's parts

The language is in A roll's parts in docs/dsl/rolls.md; this is how a world makes and keeps the parts.

A roll's total is made of **parts**. Each is a piece of the total with its own tags and source, so one roll carries a whole hit, whoever adds to it, and the target takes it as one: concentration, death saves and damage which kills outright read one hit, its total, and whether it was a critical hit.

| Name | Meaning |
|---|---|
| **Part** | A piece of a roll's total: one of its terms, or something added to it, with its own tags and source |
| **Term** | A part a roll is written with: dice or a number, named, with tags (see Dice in a roll in docs/dsl/rolls.md) |
| **Part's tags** | The roll tags a part gives, e.g. `[fire]`, or `[piercing, magical]`. A game decides what they mean |
| **Source** | Where a part came from: nothing for a term, the holder of a roll modifier, or the `source` of an `add_to_roll` |

* **The order of parts** is the roll's terms as written, then what roll modifiers added, in the order they were found, then what was added after the roll, in the order it was added. A roll with `dice` has one part, named `dice`, with no tags
* **The sum of the parts' totals** is the roll's `total`
* **Each die says which part it belongs to**, so a `reroll` changes its part's total. A die re-thrown stays in its part. `reroll`, `replace_roll` and `set_outcome` add no part. `replace_roll` gives its number to the first term with dice, and the other terms' dice then read 0
* **A term which is a number** throws nothing, and counts in `total`, not `natural`. A roll whose terms are all numbers keeps an empty notation, and `reroll` leaves it alone
* **A part's own record** keeps its name, notation, total, tags, source, a number it adds beside its dice, and whether its dice are the roll's own (which `natural` counts)
* **Matching**: a roll's `tags` include its terms', so modifiers, rules and reactions find a roll by a term's tag. Tags which added parts bring are not matched, as modifiers are found before anything is added
* **The engine knows nothing of damage.** A part is a piece of a roll, as a term is. Which tags are damage types, what resistance does, and in what order mitigation goes, are the game's (see Damage, Healing and Mitigation in docs/features/combat.md). A game with no types has one part and no tags
* **One roll split between targets**, such as Magic Missile's darts aimed as the caster likes, is not one roll: each target's damage is its own roll

**On the Timeline**, a roll's steps show a part's tags after its dice, each step with its source, e.g. `weapon 1d8 [piercing]: 3`, and a term which is a number as an added step, e.g. `ability -1 [piercing]`. A roll with `dice` and nothing added reads as it always has:

```
damage 1d8 [piercing]: 3 + 2 [piercing] + 1d6 [force] (Hunter's Mark): 4 + 3d6 [piercing] (Sneak Attack): 11 = 20
```

**Storage**: the roll record in a world file keeps each part, as it keeps each die. The Timeline's payload is the record as JSON, so nothing else is stored for parts. In the API a `Roll`'s `record` has `parts` (see docs/API.md).

**On the page**: the page shows no roll records of its own. Players read the Event Log, whose messages can list the parts, as content writes them, e.g. "Red cuts: 6 steel, 2 fire (Aflame).", and the GM reads the Timeline, which shows each part's tags and source.

Not built: Explain of a part, and changing one part alone (see Damage in parts in BACKLOG.md).

## Changing a roll of declared and exploding dice

* **`reroll`** throws a die again, explosions and all. A die which compounds is re-thrown whole, and gives a new sum. A die which `!` added is re-thrown alone. Dice which a re-thrown die added are no longer kept (`dropped`), and stay in the record, as an earlier face does
* A `reroll` skips a die which an earlier die in the same `reroll` has just dropped, e.g. an explosion of a 6 thrown again
* A die re-rolled with `keep = "higher"` or `"lower"` which keeps its old face records the new throw's explosions as dropped
* **`add_to_roll`** adds any notation, with its explosions and symbols
* **`replace_roll`** replaces the total. A roll's symbols are not replaced
* The outcome is worked out again after each

## Offering reactions

The `reaction` block is in Reactions in docs/dsl/rolls.md.

* A reaction is offered after the rules on the same event, to each seat's character of its `actor` type for which `actor_is` and `when` are true and every `require` holds, in seat order. An actor who cannot act (see Who cannot act in docs/dsl/entity-types.md) is offered none, unless the reaction says `unable`; the Timeline records nothing for it, as for a `when` which is false. A character no seat plays is offered nothing, unless the reaction says `unplayed` (see Reactions for creatures nobody plays in docs/engine/turns.md)
* **Costs** are taken from the actor's attributes when the answer is yes, before the effects, and recorded as a `change` is. A cost which cannot be paid (the attribute would go below 0) makes the reaction unavailable, as a `require` does, so a cost is not repeated as a requirement
* `self` is the actor, and `trigger` the event, as in a rule. `label` and `when` can read `trigger.roll`
* On a yes, its `message`, if it has one, is written to the Event Log before its effects
* A no does nothing, and is recorded
* Reactions on other events work the same way: on `engine.moved` (see Events on a map), on a turn's start or end (see Reactions for creatures nobody plays in docs/engine/turns.md), on `engine.action_started` (see An action's start), and on an event the game declares, after the rules on it in its Pass, as a turn's are

Example: "Uugh!"'s Duck. When a bite is rolled against Uugh, and he has his reaction for the round, he can duck: +20 to the bite's roll, where lower is better. It leaves him off balance until the next round.

```hcl
reaction "duck" {
  actor    = character
  actor_is = "rolled_against"
  on       = engine.roll_made
  rolls    = [bite]
  when     = !self.BONKED

  costs {
    REACTIONS = 1
  }

  label   = "Duck? ${trigger.target.name} rolled ${trigger.roll.total} to bite."
  message = "${self.name} duck!"

  effect "add_to_roll" {
    roll   = trigger.roll
    add    = 20
    source = self
  }
  effect "status" {
    status = off_balance
    target = self
    lasts  = 1
  }
}
```

An automatic change is a rule on a roll event, e.g. "Uugh!"'s lucky shell re-rolls any of a skill roll's own dice of 96 or more, once: `dice = each.face >= 96 && length(each.rerolls) == 0`.

## An action's start

The language is `announces` on an action, an Ability Kind or a reaction, `on = engine.action_started` on a rule or reaction, and the effect `stop_act` (see Stopping an act in docs/dsl/rolls.md).

An action which announces sends `engine.action_started` to its actor as it begins: after its costs are paid and its ability's use is spent, before its rolls, `let` values, message and effects. The act is the action's own (see Origins in docs/engine/timeline.md), so a rule or reaction reads it as `trigger.origin`, with its action, its `source` and its actor, and the inputs it was taken with as `trigger.input`. Nothing is sent, or recorded, for an action which does not announce, or when no rule or reaction is on the event, so a game which does not use it runs as before. The same goes for a held action as it fires, and for a reaction which announces, once it is answered yes and its costs are paid, before its message and effects; its act's `source` is its own `source`, if it says one.

* The event is processed at once, within the act: its rules run, the reactions on it are offered, as for a roll, and each effect they cause, and each rule on what those emit, runs before the act goes on. Only what it sets off is run then: events already waiting for the next Pass, and a walk part way, wait for the act, so a Shield cast in the middle of a walk does not walk on. A Prompt stops the tick, and the tick is run again with its answers, as it is for a reaction to a roll (see How a stopped tick is kept: replay)
* **`stop_act`** marks the act stopped, and the action, once its event is done, does nothing more: no rolls, no `let` values, no message and none of its effects, so no event it would have sent. Its costs stay paid, as does its ability's use. The time it takes is still asked for, and the turn's count of actions includes it, but a map's trigger on the action does not fire, as it did not happen. The effect puts back what it is told to, by `refund`, and the Timeline records both
* **Refunding** reads the Timeline of the tick: the attributes the act's own payment changed are put back to what they were before it, the first change of each. An attribute no one paid is left alone. The change is its own entry, caused by the stopping
* **On the Timeline**: an `act stopped` entry, caused by the effect which stopped it, with the act's entry number and the attributes given back. Explain of the act's costs, and of what was not done, finds it by its cause. Origins are as for any act: the reaction is its own act, so what it rolls and does is the counterspeller's
* **Only once**: an act is stopped once. A second `stop_act` for it does nothing, and records nothing
* **Where it is not sent**: a command, an ask's answer or a turn the rules take is an act, but does not announce (not built)

## A choice in a reaction

The language is `input` on a reaction (see Reactions in docs/dsl/rolls.md); the API is in Prompts in docs/API.md.

```hcl
reaction "divine_strike" {
  actor    = character
  actor_is = "rolling"
  on       = engine.roll_resolved
  rolls    = [attack]
  when     = trigger.roll.succeeded && !self.STRUCK

  input "kind" {
    label        = "Which damage?"
    options      = ["radiant", "necrotic"]
    option_label = "1d8 ${each}"
  }

  label = "Divine Strike on ${trigger.roll.against.name}?"

  effect "deal" {
    target = trigger.roll.against
    dice   = "1d8"
    kind   = input.kind
  }
}
```

* **Worked out as the Prompt is raised**, with `self` the actor and `trigger` the event: each input's options, their labels and how many it chooses. So they are known before anyone answers, and the Prompt holds them all. Options are in the order given, and inputs in the order written
* **A reaction whose input has too few options is not offered**, as one whose costs cannot be paid is not, e.g. Divine Smite with no slot left
* **Answering**: "no" needs nothing. "Yes" gives a value for each input, from its options, as many as it chooses. An input with `min = 0` may be left out, and is then an empty list. An answer which does not fit is refused, and the Prompt goes on waiting: "Choose 1 for kind, not 2."
* **The effects and `message` read `input.<name>`**, as an action's do. `when`, `require`, `costs` and `label` are worked out before the answer, so they cannot
* **The rules' answer**, for an actor nobody plays (see Reactions for creatures nobody plays in docs/engine/turns.md), chooses the first options, as many as the input needs, at least one where it may choose one, and the first again where there are too few and it may `repeat`, as for an ask
* **The GM can answer for the player**, with a choice, as with a yes or no
* **Replay**: the answer is kept with its choice, and the rerun of the stopped tick uses it. The choice is judged again on the rerun, against the options worked out then, which are the same, as the engine is deterministic
* **On the Timeline**: the `Answered` entry, and the reaction's entry in the completed tick, record what was chosen, so Explain and the Event Log can say "yes: radiant"
* Not built: an input reading another on a reaction, asked one after another (see Prompts with options in BACKLOG.md); a map's inputs (`path`, `point` and `area`) on a reaction; keeping back from an option an entity the player cannot see, as options are worked out in the tick, as rules see the world

## Prompts and stopped ticks

A Prompt stops the tick until it is answered (see Suspension in docs/features/evaluation.md). Reactions, held actions (see Readied actions in docs/engine/turns.md) and real dice (see Real dice) all ask through it.

* **While a tick is stopped**, only the answer is accepted. Actions are refused with what the game is waiting for, e.g. "Waiting for Uugh: Duck? Vorpal Bunny rolled 20 to bite." No time passes, and the automatic GM waits too. A Prompt stops the whole world, as nothing else may happen part way through a tick
* Views show the world as it was before the tick (the settled state), with the question. The question is the reaction's `label`, as the viewer may read it (see What a player reads in docs/engine/visibility.md)
* **Who answers**: only the player of the character, or the GM; anyone else is refused, and told whose decision it is. A Prompt is asked of whoever plays its character when it is answered, not when it was raised (see Turns and Prompts of a body in docs/engine/seats.md)
* The engine's API has `prompt()`, the waiting question, and `answer(yes, by)`, where `by` is who answered: the player, or the GM
* **A Prompt is named** by the Timeline entry which raised it, which no other Prompt shares, even one with the same question in a later round. `prompt_id()` gives it, and `answer_prompt(id, yes, inputs, by)` answers only that Prompt, so a late answer to an old one is refused. `answer` answers whatever waits, for the TTY, where nothing can be late. A Prompt keeps its id across quitting and resuming
* A refused answer is not recorded on the Timeline: it is not an action, and changes nothing
* **The GM can answer for the player**, yes or no, e.g. when the player has stepped away (see Acting for a player in docs/features/visibility.md). The answer has the same effect as the player's: the character pays the costs, and the reaction is the character's. Only who answered is different, and it is recorded. `cancel_prompt()` is the GM answering no
* A reaction can ask for a choice as it is answered yes, from its inputs (see A choice in a reaction)
* **A required Prompt** (see Required reactions in docs/dsl/rolls.md) is answered yes only: a no, and the GM's Cancel, are refused with "This cannot be answered no: it has to be made." and it goes on waiting; the summary says `required`, and the page draws no No for it
* **Time passing**: if a round's tick stops, the rest of the time asked for waits until the Prompt is answered, then passes
* `restart` while a tick is stopped abandons it, and is recorded. So does undoing it (see Undo). A GM's edit is refused while a Prompt waits (see When the GM can edit in docs/engine/gm.md)
* **The world file** holds the state before the tick, and the stopped tick: what started it, its character and who started it, the answers given so far, the waiting question and its key. Nothing from a stopped run is committed
* Not built: deputies, timeouts on Prompts, and standing answers (see Suspension in docs/features/evaluation.md and Acting for a player in docs/features/visibility.md); `timing = "before"` on a reaction; `keep = "choice"` on `reroll` (see Prompts with options in BACKLOG.md); and a `roll` argument other than `trigger.roll`

* **Who answers** (new in API 1.308.0): a Prompt's summary says it, so a client need not guess from the character's name. The engine knows the `seat` which plays or commands who it waits on, and says `answers` is `gm` for one no seat plays or commands (a monster's opportunity attack) and for a Prompt of the GM's alone (`gm`). Who holds a seat is the server's to know, not the game's, so the server fills in the rest: `player`, with the holder's `by` name, for a seat a member holds, or a world token has played; `gm` for a seat nobody holds, which the GM plays. Left empty where it is not known, and for a Prompt whose actor the viewer cannot see. The page says "Your answer for Ilse" to the GM who answers, "Waiting for the GM, for Ilse" to a player, and "Waiting for Wren's player, Ann" to the others (see Who answers in PAGE.md). The `waiting` text itself is as before, "Waiting for Ilse: ...", and the terminal, local and `charming-rpg remote play`, reads it as the page does ("Waiting for you: ...", "Your roll for Ilse: ...", "Waiting for the GM, for Ilse: ...", "Waiting for Wren's player, Ann: ...", `waiting_words` in the CLI), where the server or the seat tells who answers, and as the engine wrote it where not

## How a stopped tick is kept: replay

A tick stops part way through the engine's code, so its progress is not saved. Instead the engine saves what started the tick (an action and its inputs, or a unit of time passing) and the answers given so far. When the answer comes, the tick is **run again from its start**, with the answers. As the engine is deterministic (the same world, rules and seed give the same result; see Determinism in AGENTS.md), the rerun reaches the same Prompt, and uses the answer instead of asking. It goes on until the tick completes, or reaches a new Prompt.

* **Each Prompt has a key**: its place in the tick (how many Prompts came before it), the reaction, the actor and the trigger's roll. On a rerun, the Prompt reached must match the saved key
* **A rerun which reaches a different question** (e.g. after an engine upgrade) is abandoned, rather than guessed at: the tick halts with the reason, and nothing is left waiting. Play goes on from the state before it
* A tick which is answered and completes is committed as one tick, as if it had never stopped
* The rerun costs one run of the tick per answer. Ticks take milliseconds, and the depth limit bounds the answers in one tick
* The stopped run's entries are kept in memory (`stopped_run()`), for tests and for showing the moment of the question; they are not saved, as the rerun makes them again
* What a walk had reached when its tick stopped is kept with the stopped tick, so a viewer sees the walker where it has got to (see The `walk` effect in docs/engine/maps.md)
* **On the Timeline**, the Prompt and its answers come before the action which stopped, which is recorded as its tick completes, with the rest of the tick. The Prompt has no cause, as the action's entry is not yet made. A replay from the Timeline finds the action after it (see `crates/charming-rpg-engine/tests/replay.rs`)
* **Abandoned**: a restart or an undo while a Prompt waits abandons its tick, which never completes, so it records `Abandoned` first, caused by the Prompt, with what started the tick, e.g. the action and its inputs. So the Timeline still says what raised the Prompt, and a replay starts the same tick there. One the GM started secretly is the GM's alone. A world with a Prompt still waiting has its tick's start in the world, not yet on the Timeline
* All of this is in one place in the engine, so it can be replaced (e.g. by saving the tick's progress) without changing content or the Timeline

## Rolls, reactions and Prompts on the Timeline

* **Roll events**: `engine.roll_made`, `engine.roll_resolved` and `engine.roll_settled` entries, caused by the roll, and the cause of the rules and reactions they start
* **Changes to a roll**: an entry for each, with its step and source, e.g. `reroll check: 97 -> 41 (keep new) from rule lucky_shell on Shiny shell`
* **Prompts**: while stopped, `waiting for Uugh: <question>` is appended, as a halted tick is; then the answer, with who gave it and for whom: `Uugh answered yes`, or `GM answered yes for Uugh`. The Event Log shows the GM's answers too, so the player sees what was decided for them
* **In the completed tick**, the reaction is where it happened: `reaction duck by Uugh: yes`, caused by the roll event, and the cause of its costs and effects, so a missed bite can be traced from the Duck to the Prompt's answer
* Replaying the Timeline gives the same answers without asking again
