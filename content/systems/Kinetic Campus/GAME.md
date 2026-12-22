# Kinetic Campus

A college game about building card decks, pulling off parkour runs and avoiding bullies

This is a test system for Charming maps and card decks

# System Mechanics

## Players

* For 2 to 4 competing players
* In a solo game, a GM or an automatic builder stands in for a rival

## Gameplay

* Gain, lose and spend Cool whilst playing "Stunt" and "Trick" cards to navigate obstacles and avoid or fight bullies
* Purchase additional cards for a deck with Moxie (deck building)
* Purchase clothes and accessories with Moxie to change max Cool, skills and other stats
* Fight bullies with card battles
* Make parkour runs through campus areas matching cards to obstacles and playing trick cards for bonuses
* Complete quests like "Deliver Homework", "Steal Test Key"

## Cards

* Card types
   - Stunt - a stunt card is a basic action, like leap, run, climb or "Study"
   - Trick - a trick card is a stunt modifier played on top of a stunt, e.g. "Somersault". Its cost is paid either way, and it only takes effect if the stunt succeeds, building Cool up to the max. It has no roll of its own, and a failed stunt counts as failing its tricks
   - Obstacle - a card applied to a location on the map
   - Trap - an obstacle modifier card like "Oiled" or "Tripwire"
   - Penalty - a card like "Caught Cheating", "Item Confiscated" etc
   - Attack - a bully's move in a card battle, like "Shove"

* Card Attributes
   - Tags
   - Rarity - common, uncommon or rare, which sets its price and Course Credit threshold
   - Base cost to play (tricks)
   - Success chance (stunts, inc. "Automatic")
   - Trick max (stunts) - how many tricks it can carry, e.g. "Wall Run" has 2. Each trick over this costs double and takes 15 off the stunt's success chance, with "Automatic" counting as 100
   - Difficulty (Trap and obstacle cards)
   - Notice range (Traps), e.g. "Tripwire" 1, "Oiled" 3
   - Effect

* Card tags
   - Academic - e.g. "Study"
   - Physical - e.g. "Leap"
   - Extracurricular - e.g. "Music", "Theatre"

* Decks
   - Each character has their own deck
   - Table decks are shared, and each has a discard pile
   - Cards can be picked from table decks and their discard piles

* Placing obstacles
   - Stock - part of the scenario's map
   - Antagonist - a patrol reaching a marked waypoint places the top Trap card on the nearest face-down obstacle
   - Player - placed by a player. Without a map, this can make a bad chain better by adding an obstacle in the middle
   - Chain - each player builds their own chain of obstacles for rivals to run. On a map, the runner may replace one stock obstacle per run, on the path they are on, with one of their own obstacle cards of the same tag, if it suits their hand better. A builder's cards cannot be replaced
   - Chain rewards - a player gains 1 Moxie each time a rival fails one of their obstacles, and nothing for failing their own

## Key attributes

* Cool: The main character "pool" attribute
    - Base max Cool is 10, and characters start with 5. Cool is kept between runs
    - Cool of exactly 0 is safe
    - Increased by succeeding in pulling off tricks, defeating bullies
    - Max Cool changed by accessories and clothing
    - Decreased by failing tricks, pratfalls, getting hit by bullies
    - If max Cool drops below Cool, Cool drops to the new max
    - Can be spent to power tricks
* Moxie: Secondary pool
    - Increased by completing quests, and by specific cards or actions
    - Pays for cards, clothing and accessories
    - Can be used for things like redraw card, avoid consequence
    - Has no maximum, so it can be saved up
* Course Credit: A level, which is never spent
    - Gain by completing quests: small 1, normal 2, big 3. Parkour runs give none
    - Unlocks cards, clothing and accessories for purchase at set thresholds: common 0, uncommon 2, rare 5
    - Only increases *except* for "Caught Cheating" or "Double Special Probation" which can reduce it; purchased items remain even if it drops below the purchase threshold  
* Probation: How close to being expelled a character is
    - Runs from 0 to 5. Reaching 5 means being expelled
    - Increases by 1 for "Caught Cheating", "Probation" cards or being caught by a teacher, and by 2 for fighting a teacher
    - Reduced by 1 by choosing "Detention" or "Social Work" during a break, which is free but costs the character their next run
* Skills: Skills modify cards
    - A character starts with one skill, from a short list set by their In-Group
    - More cost 10 Moxie each: a second at Course Credit 2, and a third at Course Credit 5
    - Three at most. Each gives +10 to its cards, and two skills on one card do not stack
    - Examples:
        - Track and Field - boosts running cards
        - Acrobatics - boosts jumping and falling cards
* In-Group: Effectively character class, fixed at creation
    - The 8 stunts of its starting deck lean towards its tag: 5 of its own, and 3 of the others
    - Examples:
        - Swot - +10 on Academic cards
        - Jock - +10 on Physical cards
        - Theatre Kid - +10 on Extracurricular cards
        - Loser - +2 max Cool, with an even mix of stunts in the starting deck

## Parkour runs

* A run goes across a campus map, with three paths to choose from, and junctions to switch between them
* Junctions form a triangle, e.g. left to middle, middle to right, and right to left by a tunnel or footbridge, so every path has exactly two and none is more flexible
* Junctions come at different stages of the run, e.g. one early, one halfway and one late
* Central routes pay for their convenience with long sight lines and patrols crossing them
* Which theme is in the middle changes between scenarios
* Choosing a path lets a character avoid obstacles and bullies which do not suit their deck
* Each path has a theme, favouring one card tag, e.g. Rooftops (Physical), Library (Academic), Theatre (Extracurricular)
* Each path has four obstacle spots: two for its own tag and two for the other tags, so no single tag can clear a run. A card placed on a spot must match its tag
* Spots are regions of the map. A character entering one stops and has to resolve it
* Obstacle cards start face down, and turn over once the runner can see them
* Each player fills four of the twelve spots, or two with four players, across any of the three paths, and stock obstacles fill the rest
* Failing an obstacle costs Cool, and the run carries on
* All players run together on one map, taking turns within the round
* A run uses turns, with one move and one card play each, so patrols move in step with the runner
* A runner clearing every obstacle on the path they took gains 2 Cool
* Paths are about 20 cells long, and a runner moves 4 cells per turn
* The bell goes at turn 7, and each further turn costs 1 Cool

### Seeing obstacles and Traps

* Obstacle, not yet seen: nothing shows, or a face-down marker at the spot
* Obstacle, seen: it turns face up and stays so. A Trap on it stays hidden
* Trap, noticed: a runner within its Notice range, with line of sight, reveals it for everyone
* Trap, sprung: it applies to the first runner to attempt that obstacle, then goes to the discard pile
* A player always knows their own Traps
* A Trap placed by a patrol has no owner: nobody knows of it until it is noticed, and failing it pays no one

### Playing a stunt

* Roll 1d100, and succeed at or under: stunt chance - Difficulty - Trap modifiers + bonuses
* The chance stays between 5 and 95, unless the stunt is "Automatic"
* Bonuses: skill +10, In-Group +10
* A stunt whose tag does not match the obstacle takes -25
* Common stunt: chance 80, Trick max 1
* Risky stunt: chance 65, Trick max 2 or 3
* "Automatic" stunt: Trick max 0
* Obstacle Difficulty: easy 10, normal 20, hard 30
* Normal trick: costs 1 Cool, builds 3
* Strong trick: costs 2 Cool, builds 5
* A failed stunt is a Pratfall: it costs 2 Cool, and any tricks on it are lost
* Cool cannot be spent if there is not enough of it
* With no stunt in hand at an obstacle, a character takes a Pratfall by choice, for 2 Cool, and the obstacle counts as failed
* "Automatic" counts as 100 once it is over its Trick max, and Difficulty, tag and the limits of 5 and 95 then apply as for any stunt

### Decks and hands

* Starting deck: 12 cards, 8 stunts and 4 tricks
* A deck can never have fewer than 10 cards
* Draw 5 cards at the start of a run, and back up to 5 after each obstacle, cleared or not
* Reshuffle everything at the start of a run, and the discards if the deck runs out during one
* Redraw: discard one card from the hand and draw one

### Table decks

* Obstacle: all tags, picked by each player during a break
* Trap: picked by each player during a break, and drawn by patrols during a run
* Penalty: drawn when a teacher catches a character. Its effect applies at once, and it goes to the discard pile
* Attack: one for each type of bully, drawn each battle round
* A discard pile reshuffles into its deck when the deck runs out
* Discard piles are always public. Decks and hands are hidden

### The break before a run

1. Each player draws 6 Obstacle cards, and keeps as many as they have spots to fill
2. They may swap one draw for any card in the Obstacle discard pile, for 1 Moxie
3. They draw 2 Trap cards and keep 1, to place on one of their own obstacles
4. In turn, they place their cards face down, matching each spot's tag
5. Cards they do not keep go to the discard pile

## Bullies

* Bullies and teachers patrol the map. Walls hide a character from them
* If one sees a character, it goes on alert and chases them. A character it reaches is caught
* Bullies: a character who is caught goes into a card battle. Being hit costs Cool, and defeating one gains Cool
* Teachers are a class of bully: being caught adds Probation, then the character draws a Penalty card
    - Fighting a teacher instead is serious misconduct, a major Probation penalty
    - Moxie can bypass a teacher, at the price of avoiding a minor consequence

### Patrols

A patrol is a fixed, repeating route which a player can learn and time. It has no randomness

* Waypoints: an ordered list of positions on the map
* Pattern: a loop, or back and forth
* Speed: cells per turn, e.g. bullies 3, teachers 2
* Sight: a range and a forward cone, e.g. bullies short and wide, teachers long and narrow
* Alert: on seeing a character it leaves its route and chases for 2 turns, then returns to its nearest waypoint

### Card battles

A battle plays a stunt against an attack, by the same rules as an obstacle

* Bullies have Nerve, and each type draws attack cards from a shared table deck
    - Minor: Nerve 4, beaten for 2 Cool
    - Normal: Nerve 6, beaten for 3 Cool
    - Tough: Nerve 10, beaten for 5 Cool
* Attack cards have a tag, a Difficulty and a Hit, the Cool lost by failing to block, e.g. "Shove": Physical, Difficulty 20, Hit 2
* Each round:
    1. The bully's top attack card turns face up
    2. The character plays a stunt, with any tricks, or tries to flee
    3. Roll as for an obstacle, against the attack's Difficulty
    4. Success blocks the attack and deals 2 Nerve. Each trick which takes effect deals 1 more Nerve, and builds Cool as usual
    5. Failure loses the attack's Hit, and any tricks on the stunt
    6. Draw back up to 5 cards
* Each round uses a turn of the run, and a character in a battle cannot move
* Patrols keep moving, and a second bully reaching the battle joins it, adding its attack each round
* Win: the bully's Nerve reaches 0. The character gains the Cool, and that bully is out for the rest of the run
* Flee: play any stunt at Difficulty 20, with no tricks. Success moves the character 4 cells away, and the bully goes on alert. Failure loses the attack's Hit
* Give in: always allowed. Hand over 2 Moxie, or lose 2 Cool if they cannot pay, and the bully leaves them alone for the run. This loss stops at 0, so giving in can never end the game
* Teachers: the same rules, but beating one gains no Cool, and it still counts as serious misconduct

## Quests

* A quest is a run with a goal, on the same kind of map, e.g. reaching a place while carrying something
* Some quests are a risky choice, e.g. "Steal Test Key", with a chance of "Caught Cheating"

## Time

* Run: a parkour run or a quest
* Break: the time between one run and the next
* Semester: four runs, with breaks between them

## Clothing and accessories

* Slots: head, body, feet and accessory, with one item in each
* Items can only be changed during a break

## Exchanging Cool and Moxie

Exchanges lose value on purpose, so Cool and Moxie stay separate pools

* Each can be done once per break, and never during a run
* Trade on your reputation: 3 Cool gives 1 Moxie
    - Up to 2 Moxie per break
    - Cool must stay at half of max Cool or above
* Hang out: 2 Moxie gives 1 Cool
    - Up to 2 Cool per break

## Moxie costs

Starting points, to be tested in play

* Starting Moxie: 6
* Quest rewards: small 4, normal 6, big 10
* Cleared parkour run: 4
* Cards: common 5, uncommon 8, rare 12
* Clothing and accessories: each item has its own price, scaled to its benefit
    - As a guide: +1 max Cool costs 8, +2 max Cool costs 12
    - Benefits can be max Cool, skill bonuses or other stats, and an item can have drawbacks, e.g. uncool but fast shoes
* Redraw: 2
* Avoid a consequence: minor 3 (e.g. a Pratfall), major 6 (e.g. "Caught Cheating")
* Each further redraw or avoided consequence in the same run costs 1 more

## Charming changes needed

Kinetic Campus needs these general building blocks, none specific to this game. Decks and making entities in docs/engine/decks.md specifies them all

Built:

* Decks: shuffle from the seeded generator, draw, discard, reshuffle when empty, and hidden deck order and hands
* Table decks: decks and discard piles which belong to no character, and picking a chosen card from a discard pile
* Hand limits: container capacity
* Starting decks: a scenario's entity can start in a container
* Creating entities in play, e.g. a purchased card
* List operations: indexing, slicing and inserting, e.g. adding an obstacle in the middle of a chain played without a map
* `route(from, to)`: the route search, available to rules, e.g. a bully chasing a character

* Adding up a list: `sum`

* Asking of an expression: `inside`, whether something is in an area, and `index_of`, the place of an item in a list

* Reading a list of conditions: `any` and `all`
* Sending an event to many: `targets` on `emit`
* An action ending a turn: `ends_turn`
* Putting a created entity at a point: `at` on `create`

* Taking an entity out of the world: `remove`

Still to build:

* `known_to`: a token option letting named viewers see an entity through fog. A player's own Traps did not need it, as a Trap is held on its obstacle, and is no token, so `visible` says who knows of it

## Lose conditions

* Cool drops below zero
* Be expelled

A player who loses leaves the game, and the others carry on. The game ends when a player meets the scenario's win condition, or only one is left. In a solo game, losing ends the scenario.

## Win Conditions

* Depends on game scenario:
  * Reach X Course Credit
  * Achieve Y Max Cool
  * Survive W Semesters
  * Graduate: survive 2 Semesters, reach the scenario's Course Credit level (8 by default), and have Probation under 3
