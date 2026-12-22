# "Uugh!"

"Uugh!" is the first game written in the language: a caveman, a stone and a rabbit. Its files, in this folder, have an example of most kinds of block, and the tutorial (docs/TUTORIAL.md) builds a game of the same size a step at a time. This says what its rules are, and how its first scenario, Morning Bonk, plays.

## The Skill Rule

Everything about skills is written in "Uugh!"'s DSL, in its `skill_check` procedure; the engine gives only dice and decimal numbers, so other game systems build their own.

A skill is a percentage, from 1 to 100. When a character uses a skill
* Roll 1d100
* **Success**: the roll is at most the character's chance, which is the skill plus any modifiers (e.g. the item used, or how hard the task is). Rolling exactly the chance succeeds. The chance is never less than 1, so any skill can always be attempted. It has no upper limit, so a roll of 100 succeeds if the chance is 100 or more
* **Improvement**: if the roll succeeds and is also at most 100 minus the skill (the skill itself, without modifiers), the skill goes up by 0.1. This is 0.1 percentage points, not a percentage of the skill
* A skill never goes above 100: at 100 the improvement roll would have to be at most 0
* **Special success**: a success whose `natural` roll is at most a fifth of the skill, rounded down. It is a grade of "Uugh!"'s `skill` outcome, and improvement an extra beside it (see Outcomes in docs/dsl/rolls.md). A beast's special bite, a vorpal bite, bonks twice as hard

Ignoring modifiers, the chance of improving on one attempt is min(skill, 100 - skill) / 100, an S-shaped curve over many attempts:

| Skill | Chance of improving per attempt | Attempts per +1 point (10 improvements) |
|---|---|---|
| 1 | 1% | about 1,000 |
| 10 | 10% | about 100 |
| 25 | 25% | about 40 |
| 50 | 50% | about 20 (fastest) |
| 75 | 25% | about 40 |
| 90 | 10% | about 100 |
| 99 | 1% | about 1,000 |

Untrained skills (at 1%) can be attempted but barely improve on their own; training raises them into the middle, where use improves them quickly; near 100, improvement slows again.

**Modifiers change improvement too**, though the improvement limit uses the skill alone, because improvement needs a success, and success uses the modified chance. The chance of improving on one attempt is really min(chance, 100 - skill) / 100, so easy tasks train a skill faster, and hard ones slower:

| Skill | Modifier | Chance | Chance of improving per attempt |
|---|---|---|---|
| 10 | none | 10% | 10% |
| 10 | +40 (an easy task) | 50% | 50% |
| 10 | -5 (a hard task) | 5% | 5% |
| 80 | +40 | 120% | 20% (limited by 100 - 80) |

**Help counts**: "Uugh!" compares `total` for both success and improvement, so luck and help from others, which add to or re-roll a roll, help a skill grow too. A game which wants improvement only from unaided rolls compares `natural` instead (see Rolls as records in docs/dsl/rolls.md).

In "Uugh!":
* Characters have the skills **Throw** (`THROW`) and **Sneak** (`SNEAK`), and beasts **Bite** (`BITE`): numbers, default 1, `logged`, so improvements appear in the Event Log. Skills are attributes of characters and beasts only, so the Rabbit's sheet has none
* Items have a **Throw modifier**, `THROW_MOD`, default 0. The Stone's is +10
* Throwing at a far creature is -10, at a near one +10. Uugh starts with Throw 40, so his chance against the far Rabbit with the Stone is 40 + 10 - 10 = 40%
* Uugh starts with Sneak 30. A successful sneak brings a far Rabbit near; a failure startles it
* Hit has no skill: it uses the `check` procedure directly, with a chance of 10 times Strength plus 10 times the weapon's Bonk

# Morning Bonk

## Walkthrough

The walkthrough as played now (the engine's test, `crates/charming-rpg-engine/tests/walkthrough.rs`, with seed 0):

1. **Wake up**: Uugh is in the Cave. The view shows the description and what is there
2. **Pick up Tree branch**: Uugh's Hit Bonk goes from 3 to 5
3. **Go to Outside**: the view shows the Stone and the Rabbit. Hit is listed as "Hit Rabbit (50%) (unavailable: Rabbit too far to hit)"
4. **Pick up Stone**: the hand is full, so it goes into the inventory ("Hand full, so Stone go in bag."). **Hold Stone** swaps it with the Tree branch: Hit Bonk goes back to 3, and Throw Bonk from 2 to 3. The "Uugh ready to throw!" watcher fires
5. **Throw Stone at Rabbit (40%)**: the throw rolls 36, a hit. From far away it bonks half as hard, rounded up (3 / 2 = 1.5, so 2), so the Rabbit's Life goes from 2 to 0, and it is Bonked. The roll also improves Throw from 40 to 40.1 (see The Skill Rule). The Stone lands Outside
6. The scenario ends: "Uugh eat tonight!"

Other orders work too, e.g. picking up the Stone first, or never picking up the Tree branch. A miss startles the Rabbit: once, and it hops close enough to hit; twice in three rounds, and it runs away, and the scenario ends "Uugh hungry tonight." Sneaking up on the Rabbit brings it close.

Tests hold the content to this: the walkthrough is played through the engine's API, checking values and locations after each step, and through the TTY, compared with an expected transcript (`crates/charming-rpg-cli/tests/transcripts/morning_bonk.out`, with real time fixed). Another checks the Timeline has a rejected action with its reason, the rule and watcher runs, the Rabbit's Life before and after, and a chain of causes from "Rabbit is Bonked" back to the Throw. "Uugh!"'s files are kept formatted with `charming-rpg fmt`.
