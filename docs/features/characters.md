# Characters

Part of [Charming: the features](../../FEATURES.md), which lists every section.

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
