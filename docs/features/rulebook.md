# Rulebook Rendering

Part of [Charming: the features](../../FEATURES.md), which lists every section.

Generate a readable rulebook for a game system or scenario, as HTML for reading on screen and PDF for printing, from the same definitions the engine plays. The rulebook can then never disagree with the rules as implemented.

## Content

* Generated from the definitions
  - Entity types and their attributes, with labels, descriptions and how Derived Attributes are calculated (e.g. "Hit Bonk = Strength + the Bonk of a weapon in hand")
  - Item, Ability and creature definitions, as stat blocks and tables (e.g. a weapons table generated from the weapons Table)
  - Actions, with their requirements and the reasons shown when they cannot be taken
  - Rules, states, Choice Processes (e.g. character creation step by step) and Random Tables
* Written by authors
  - Rules text and explanations attached to definitions (e.g. a `rules_text` argument on any block), for things the generated text cannot express well
  - Chapters and sections (e.g. "Introduction", "Playing the Game", "Running the Game"), written in Markdown files referenced from the DSL, which place the generated content within them
  - Artwork and handouts from the Content Pack
* Generated text is plain and consistent, and authors can replace it for any block with their own wording

## Variants

* Player's and GM's editions of the same rulebook, using Visibility: GM-only rules, secret NPC notes and scenario spoilers appear only in the GM's edition
* Rulebooks with Content Layers applied, e.g. "Uugh! with House Rules", marking where house rules change the base game
* Scenario booklets: places, NPCs, items, maps, handouts and GM notes for one scenario
* Change lists between two versions of a game system or scenario, generated from the differences between their definitions

## Layout

* Table of contents, index and cross references (e.g. "see Throw, page 12"), generated automatically
* Layout themes, including a print friendly theme and a screen reader friendly HTML version
* Page size and format options for print (e.g. A4, US Letter, A5 booklet)
* Rendering is part of `charming-rpg` (e.g. `charming-rpg book <dir>`), so it can run in a build or release process for a Content Pack
