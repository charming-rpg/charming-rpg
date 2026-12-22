# Charming Game Definition Language

The game definition language, in which game systems and scenarios are written. It is based on HCL (HashiCorp Configuration Language, version 2). This document is its reference: the blocks, their arguments, expressions, functions and effects, and what `charming-rpg check` holds content to. Where a part of the language is specified and not built, it says so.

What happens when content runs, whatever the game system, is in ENGINE.md: ticks and passes, the Timeline, rolls, time, turns, visibility, maps and the rest. The web page is in PAGE.md, running Charming (the command line, the API server and the stack) in SERVER.md, and the HTTP API, for clients, in docs/API.md. The vision, and what is still to come, is in FEATURES.md, and gaps found and not yet scheduled are in BACKLOG.md. For authors, docs/TUTORIAL.md teaches the language by building a small game, [docs/GLOSSARY.md](docs/GLOSSARY.md) explains the words, docs/COOKBOOK.md has recipes, and docs/SCENARIO_DESIGN.md says how to write content well. Why the language is built on HCL, and a review of it against other game systems, are in docs/REVIEW_LANGUAGE.md.

The page serves this document and its sections, in the order listed here, as the guide to the language (see Guides in docs/page/module.md), leaving out what is about how Charming is built: a pointer into the repository in brackets, e.g. "(see Walls in ENGINE.md)" or "(`load/maps.rs`)", or a sentence of its own, "How it is shown is in PAGE.md.". Keep such pointers in that form, not inside a sentence which also says something of the language, and say what is specified and not built with "Not built".

This specification is under the Creative Commons Attribution 4.0 International licence (see `LICENSE-CC-BY`), as the game content written in the language is. The code which loads it, `charming-rpg-dsl`, is under MIT (see `LICENSE-MIT`).

## The sections

1. [Files](docs/dsl/files.md): A directory of `.charmrpg` files, loaded together.
2. [Top-level blocks](docs/dsl/top-level-blocks.md): Every block a file may hold, and what each is for.
3. [Scenarios](docs/dsl/scenarios.md): A scenario's places, entities, content notes, characters made by choices, the characters which fit it and endings.
4. [Content Layers](docs/dsl/content-layers.md): House rules and homebrew written over a game system, as patches.
5. [Language Rules](docs/dsl/language-rules.md): The rules every game system is held to: limits, purity, null, ordering.
6. [Errors in game terms](docs/dsl/errors.md): Errors said in the game's own words, with the line.
7. [Naming](docs/dsl/naming.md): Capitals, bare names and the engine's events.
8. [Entity types and attributes](docs/dsl/entity-types.md): Entity types, attributes, derived values, who can see, definitions as values.
9. [Lists and Containers](docs/dsl/containers.md): Lists and sets, containers, decks, sizes and slots.
10. [Expressions](docs/dsl/expressions.md): Operators, functions and the values an expression reads.
11. [Text Templates](docs/dsl/text-templates.md): Text with expressions, prose and log messages.
12. [Dice notation](docs/dsl/dice.md): What a roll's `dice` may say, and declared dice.
13. [Activation States and Text](docs/dsl/activation-states.md): Reserved for Activation States, which are not built.
14. [Definitions](docs/dsl/definitions.md): A kind of entity written once.
15. [Tables](docs/dsl/tables.md): Data in files, random tables and the blocks a table makes.
16. [Events](docs/dsl/events.md): What happens, said as an event, and who hears it.
17. [Actions](docs/dsl/actions.md): What a player or GM can do, with its inputs, settings and modifiers.
18. [Effects](docs/dsl/effects.md): What an action or rule changes.
19. [Rules and watchers](docs/dsl/rules.md): What follows an event or a change, and origins.
20. [Time](docs/dsl/time.md): Game Time: units, requests and scheduled events.
21. [Choice processes](docs/dsl/choice-processes.md): How a character is made, advances and is edited.
22. [Commands](docs/dsl/commands.md): What a game offers the GM to run on a selection.
23. [Asks](docs/dsl/asks.md): Checks put to a player or the GM to roll.
24. [Session questions](docs/dsl/session-questions.md): What the GM settles as an evening starts.
25. [Procedures and Functions](docs/dsl/procedures.md): Patterns written once and used wherever they are needed.
26. [Roll Modifiers, Reactions and Held Actions](docs/dsl/rolls.md): Rolls as records, modifiers, outcomes, reactions and held actions.
27. [Clocks](docs/dsl/clocks.md): The GM's progress tracks.
28. [Statuses](docs/dsl/statuses.md): Something lasting on an entity: its values, ending, immunity, stacking and sustaining.
29. [Abilities](docs/dsl/abilities.md): Ability kinds and their definitions.
30. [Selectors](docs/dsl/selectors.md): Choosing a set of entities by rules.
31. [Turns](docs/dsl/turns.md): Initiative, slots and who may fill them.
32. [Panels and views](docs/dsl/views.md): The panels a view shows.
33. [Sheets](docs/dsl/sheets.md): A sheet's pages, forms and themes.
34. [Maps](docs/dsl/maps.md): What can be written for a map: grids, sites, tile sets, tokens, triggers, walls, zones and routes.
35. [Recipes](docs/dsl/recipes.md): Features a game offers a GM as a few questions, then blocks.
36. [The workshop block](docs/dsl/workshop.md): The kinds of thing the Editor lists.
37. [Load-time Checks](docs/dsl/load-time-checks.md): What `charming-rpg check` holds the blocks to, and dependency analysis.

## Every section

* [Files](docs/dsl/files.md)
  * [Where tables go](docs/dsl/files.md#where-tables-go)
  * [Publishing content in a repository](docs/dsl/files.md#publishing-content-in-a-repository)
* [Top-level blocks](docs/dsl/top-level-blocks.md)
* [Scenarios](docs/dsl/scenarios.md)
  * [Content notes](docs/dsl/scenarios.md#content-notes)
  * [Characters made by choices](docs/dsl/scenarios.md#characters-made-by-choices)
  * [Characters fitting a scenario](docs/dsl/scenarios.md#characters-fitting-a-scenario)
  * [Endings](docs/dsl/scenarios.md#endings)
* [Content Layers](docs/dsl/content-layers.md)
  * [An encounter's treasure](docs/dsl/content-layers.md#an-encounters-treasure)
  * [The stack](docs/dsl/content-layers.md#the-stack)
  * [Patches](docs/dsl/content-layers.md#patches)
  * [What is checked](docs/dsl/content-layers.md#what-is-checked)
* [Language Rules](docs/dsl/language-rules.md)
  * [Language limits](docs/dsl/language-rules.md#language-limits)
  * [Expressions are pure](docs/dsl/language-rules.md#expressions-are-pure)
  * [Actors and sources](docs/dsl/language-rules.md#actors-and-sources)
  * [Modified values](docs/dsl/language-rules.md#modified-values)
  * [References](docs/dsl/language-rules.md#references)
  * [References to blocks](docs/dsl/language-rules.md#references-to-blocks)
  * [The viewer](docs/dsl/language-rules.md#the-viewer)
  * [The names for context](docs/dsl/language-rules.md#the-names-for-context)
  * [Numbers](docs/dsl/language-rules.md#numbers)
  * [Points](docs/dsl/language-rules.md#points)
  * [Null](docs/dsl/language-rules.md#null)
  * [When effect arguments are evaluated](docs/dsl/language-rules.md#when-effect-arguments-are-evaluated)
  * [Entities as values](docs/dsl/language-rules.md#entities-as-values)
  * [Ordering](docs/dsl/language-rules.md#ordering)
  * [Action availability](docs/dsl/language-rules.md#action-availability)
  * [Watchers at world creation](docs/dsl/language-rules.md#watchers-at-world-creation)
  * [Moves](docs/dsl/language-rules.md#moves)
* [Errors in game terms](docs/dsl/errors.md)
* [Naming](docs/dsl/naming.md)
  * [Bare names](docs/dsl/naming.md#bare-names)
  * [The engine's events](docs/dsl/naming.md#the-engines-events)
* [Entity types and attributes](docs/dsl/entity-types.md)
  * [Fixed values](docs/dsl/entity-types.md#fixed-values)
  * [Defaults of a type's own](docs/dsl/entity-types.md#defaults-of-a-types-own)
  * [Who cannot act](docs/dsl/entity-types.md#who-cannot-act)
  * [Who can see](docs/dsl/entity-types.md#who-can-see)
  * [Explain](docs/dsl/entity-types.md#explain)
  * [Definitions as values](docs/dsl/entity-types.md#definitions-as-values)
* [Lists and Containers](docs/dsl/containers.md)
  * [Who sees into a container](docs/dsl/containers.md#who-sees-into-a-container)
  * [Decks](docs/dsl/containers.md#decks)
  * [Sizes](docs/dsl/containers.md#sizes)
  * [Filling several slots](docs/dsl/containers.md#filling-several-slots)
* [Expressions](docs/dsl/expressions.md)
* [Text Templates](docs/dsl/text-templates.md)
  * [Words read as they are shown](docs/dsl/text-templates.md#words-read-as-they-are-shown)
  * [Prose](docs/dsl/text-templates.md#prose)
  * [Log messages](docs/dsl/text-templates.md#log-messages)
* [Dice notation](docs/dsl/dice.md)
  * [Declared dice](docs/dsl/dice.md#declared-dice)
* [Activation States and Text](docs/dsl/activation-states.md)
  * [Reading states](docs/dsl/activation-states.md#reading-states)
  * [Modified names and descriptions](docs/dsl/activation-states.md#modified-names-and-descriptions)
  * [Transitions and their text](docs/dsl/activation-states.md#transitions-and-their-text)
* [Definitions](docs/dsl/definitions.md)
* [Tables](docs/dsl/tables.md)
  * [Declaring a table](docs/dsl/tables.md#declaring-a-table)
  * [Making blocks from a table](docs/dsl/tables.md#making-blocks-from-a-table)
  * [Lookups](docs/dsl/tables.md#lookups)
  * [Random tables](docs/dsl/tables.md#random-tables)
  * [Example: "Uugh!" items from a table](docs/dsl/tables.md#example-uugh-items-from-a-table)
  * [Load-time checks for tables](docs/dsl/tables.md#load-time-checks-for-tables)
  * [Tables in a world](docs/dsl/tables.md#tables-in-a-world)
* [Events](docs/dsl/events.md)
  * [An event heard as several](docs/dsl/events.md#an-event-heard-as-several)
  * [Events a GM may send](docs/dsl/events.md#events-a-gm-may-send)
* [Actions](docs/dsl/actions.md)
  * [Settings](docs/dsl/actions.md#settings)
  * [Action modifiers](docs/dsl/actions.md#action-modifiers)
  * [Several inputs](docs/dsl/actions.md#several-inputs)
  * [Inputs from a client](docs/dsl/actions.md#inputs-from-a-client)
  * [Let values before and after rolls](docs/dsl/actions.md#let-values-before-and-after-rolls)
* [Effects](docs/dsl/effects.md)
* [Rules and watchers](docs/dsl/rules.md)
  * [Origins](docs/dsl/rules.md#origins)
* [Time](docs/dsl/time.md)
* [Choice processes](docs/dsl/choice-processes.md)
  * [Companions](docs/dsl/choice-processes.md#companions)
  * [Advancement](docs/dsl/choice-processes.md#advancement)
  * [Editing a character](docs/dsl/choice-processes.md#editing-a-character)
* [Commands](docs/dsl/commands.md)
* [Asks](docs/dsl/asks.md)
  * [Asks a player may ask for](docs/dsl/asks.md#asks-a-player-may-ask-for)
* [Session questions](docs/dsl/session-questions.md)
* [Procedures and Functions](docs/dsl/procedures.md)
  * [Functions](docs/dsl/procedures.md#functions)
  * [Procedures](docs/dsl/procedures.md#procedures)
  * [Procedures offered as rewards](docs/dsl/procedures.md#procedures-offered-as-rewards)
  * [Rolls in procedures](docs/dsl/procedures.md#rolls-in-procedures)
  * [Results](docs/dsl/procedures.md#results)
  * [Parameters which are attributes](docs/dsl/procedures.md#parameters-which-are-attributes)
  * [Generating actions and rules from tables](docs/dsl/procedures.md#generating-actions-and-rules-from-tables)
* [Roll Modifiers, Reactions and Held Actions](docs/dsl/rolls.md)
  * [Rolls as records](docs/dsl/rolls.md#rolls-as-records)
  * [Before the roll: roll modifiers](docs/dsl/rolls.md#before-the-roll-roll-modifiers)
  * [A roll scaled](docs/dsl/rolls.md#a-roll-scaled)
  * [A roll's dice maximised](docs/dsl/rolls.md#a-rolls-dice-maximised)
  * [Roll tags and flags](docs/dsl/rolls.md#roll-tags-and-flags)
  * [The roll's moment](docs/dsl/rolls.md#the-rolls-moment)
  * [Outcomes](docs/dsl/rolls.md#outcomes)
  * [Dice in a roll](docs/dsl/rolls.md#dice-in-a-roll)
    * [A roll's parts](docs/dsl/rolls.md#a-rolls-parts)
  * [Changing a roll](docs/dsl/rolls.md#changing-a-roll)
  * [Reactions](docs/dsl/rolls.md#reactions)
  * [Stopping an act](docs/dsl/rolls.md#stopping-an-act)
  * [Held actions](docs/dsl/rolls.md#held-actions)
* [Clocks](docs/dsl/clocks.md)
* [Statuses](docs/dsl/statuses.md)
  * [A status's own params](docs/dsl/statuses.md#a-statuss-own-params)
  * [What a status can say](docs/dsl/statuses.md#what-a-status-can-say)
  * [How one ends](docs/dsl/statuses.md#how-one-ends)
  * [Immunity](docs/dsl/statuses.md#immunity)
  * [Held in place](docs/dsl/statuses.md#held-in-place)
  * [Carried as an item](docs/dsl/statuses.md#carried-as-an-item)
  * [Statuses which set each other off](docs/dsl/statuses.md#statuses-which-set-each-other-off)
  * [A status's own roll modifiers and charges](docs/dsl/statuses.md#a-statuss-own-roll-modifiers-and-charges)
  * [Several at once](docs/dsl/statuses.md#several-at-once)
  * [Bonuses and final values](docs/dsl/statuses.md#bonuses-and-final-values)
  * [Stacking](docs/dsl/statuses.md#stacking)
  * [Sustaining](docs/dsl/statuses.md#sustaining)
  * [Keeping up what was made](docs/dsl/statuses.md#keeping-up-what-was-made)
  * [Rules of a status](docs/dsl/statuses.md#rules-of-a-status)
  * [Statuses as values](docs/dsl/statuses.md#statuses-as-values)
* [Abilities](docs/dsl/abilities.md)
  * [What a definition gives](docs/dsl/abilities.md#what-a-definition-gives)
    * [Conditions a game offers](docs/dsl/abilities.md#conditions-a-game-offers)
    * [Hidden until it is given](docs/dsl/abilities.md#hidden-until-it-is-given)
* [Selectors](docs/dsl/selectors.md)
  * [Syntax](docs/dsl/selectors.md#syntax)
  * [Named selectors](docs/dsl/selectors.md#named-selectors)
  * [Where selectors are used](docs/dsl/selectors.md#where-selectors-are-used)
  * [Example](docs/dsl/selectors.md#example)
  * [Functions used with selectors](docs/dsl/selectors.md#functions-used-with-selectors)
  * [Dependencies](docs/dsl/selectors.md#dependencies)
  * [What is built](docs/dsl/selectors.md#what-is-built)
* [Turns](docs/dsl/turns.md)
* [Panels and views](docs/dsl/views.md)
* [Sheets](docs/dsl/sheets.md)
  * [Forms](docs/dsl/sheets.md#forms)
  * [Themes](docs/dsl/sheets.md#themes)
* [Maps](docs/dsl/maps.md)
  * [Sites](docs/dsl/maps.md#sites)
  * [Tile sets](docs/dsl/maps.md#tile-sets)
  * [The `token` block](docs/dsl/maps.md#the-token-block)
  * [Reading a map](docs/dsl/maps.md#reading-a-map)
  * [Triggers](docs/dsl/maps.md#triggers)
  * [Commanded entities](docs/dsl/maps.md#commanded-entities)
  * [Walls](docs/dsl/maps.md#walls)
  * [Zones](docs/dsl/maps.md#zones)
  * [Walking](docs/dsl/maps.md#walking)
  * [`route(from, to)`](docs/dsl/maps.md#routefrom-to)
  * [`away_from(e, from, steps)` and `towards(e, to, steps)`](docs/dsl/maps.md#away_frome-from-steps-and-towardse-to-steps)
  * [`route_away(e, from, steps)`](docs/dsl/maps.md#route_awaye-from-steps)
* [Recipes](docs/dsl/recipes.md)
* [The workshop block](docs/dsl/workshop.md)
* [Load-time Checks](docs/dsl/load-time-checks.md)
  * [Dependency analysis](docs/dsl/load-time-checks.md#dependency-analysis)
