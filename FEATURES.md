# Charming: the features

Charming is an engine for playing tabletop role-playing games in a browser: a virtual tabletop and a manager of characters, for any game system written in its game language, whose rules work out their numbers as a spreadsheet does. This page says what it does, and the principles every feature is held to.

Elsewhere:
* **The language** a game system is written in, and what `charming-rpg check` holds content to: DSL.md
* **How a world runs**, whatever the game system: ENGINE.md
* **The web page**, and the engine in the browser: PAGE.md
* **Running Charming**: the command line, the terminal, the server, signing in and the stack: SERVER.md
* **The HTTP API**, for anyone building a client: docs/API.md
* **Gaps found and not yet scheduled**: BACKLOG.md

## The sections

1. [Principles at the Table](docs/features/principles.md): Every feature is held to these.
2. [Core Concepts](docs/features/core-concepts.md): The words the design uses: game system, scenario, entities and the rest.
3. [Evaluation](docs/features/evaluation.md): Recalculation, Watchers, suspension, termination and concurrency.
4. [Time and Turns](docs/features/time.md): Game Time, who moves it, and turns.
5. [Visibility and Permissions](docs/features/visibility.md): Who sees what, roles and other players' characters.
6. [Maps](docs/features/maps.md): Grids, layers, areas and Map Triggers.
7. [Dice and Randomness](docs/features/dice.md): The random generator, real dice and custom dice.
8. [Communication](docs/features/communication.md): Chat and voice, through what a group already uses.
9. [Safety at the Table](docs/features/safety.md): Tools and agreements for a table's comfort.
10. [Notes](docs/features/notes.md): Writing, attaching, sharing and finding notes.
11. [Assets](docs/features/assets.md): Pictures and sounds: scopes, loading, browsing and audio.
12. [Characters](docs/features/characters.md): Creation, Choice Processes, drafts and quick NPCs.
13. [Inventory and Equipment](docs/features/inventory.md): Activation States, slots, containers, currency, trading and shops.
14. [Combat](docs/features/combat.md): Encounters, actions, damage, statuses, targeting and the GM's tools.
15. [Abilities](docs/features/abilities.md): Kinds, access, costs, recovery, effects and views.
16. [Persistence and History](docs/features/persistence.md): The Timeline, its integrity, debugging and balance analysis.
17. [Content Management](docs/features/content-management.md): Content Layers, patches, order and checking.
18. [Rulebook Rendering](docs/features/rulebook.md): A rulebook made from the definitions.
19. [Authoring Tools](docs/features/authoring-tools.md): Explain, the editor and the rule debugger.
20. [Architecture](docs/features/architecture.md): What Charming is built of.
21. [UI](docs/features/ui.md): The abstract view model, and the AI GM assistant.
22. [To Review Later](docs/features/to-review.md): Multi-player and session management, and other things to look at again.
23. [Open Questions](docs/features/open-questions.md): Questions on rule order, Prompts and Reactions.

## Every section

* [Principles at the Table](docs/features/principles.md)
* [Core Concepts](docs/features/core-concepts.md)
  * [Common to all entities in the game](docs/features/core-concepts.md#common-to-all-entities-in-the-game)
* [Evaluation](docs/features/evaluation.md)
  * [Recalculation](docs/features/evaluation.md#recalculation)
  * [Watchers](docs/features/evaluation.md#watchers)
  * [Suspension](docs/features/evaluation.md#suspension)
  * [Termination and Safety](docs/features/evaluation.md#termination-and-safety)
  * [Concurrency](docs/features/evaluation.md#concurrency)
* [Time and Turns](docs/features/time.md)
* [Visibility and Permissions](docs/features/visibility.md)
  * [Other Players' Characters](docs/features/visibility.md#other-players-characters)
* [Maps](docs/features/maps.md)
  * [Map Triggers](docs/features/maps.md#map-triggers)
* [Dice and Randomness](docs/features/dice.md)
  * [Custom Dice and Pool Results](docs/features/dice.md#custom-dice-and-pool-results)
* [Communication](docs/features/communication.md)
* [Safety at the Table](docs/features/safety.md)
* [Notes](docs/features/notes.md)
  * [Writing Notes](docs/features/notes.md#writing-notes)
  * [Attaching Notes](docs/features/notes.md#attaching-notes)
  * [Visibility and Sharing](docs/features/notes.md#visibility-and-sharing)
  * [GM Notes](docs/features/notes.md#gm-notes)
  * [Player Notes](docs/features/notes.md#player-notes)
  * [Finding Notes](docs/features/notes.md#finding-notes)
  * [Notes and the AI GM Assistant](docs/features/notes.md#notes-and-the-ai-gm-assistant)
  * [Export](docs/features/notes.md#export)
* [Assets](docs/features/assets.md)
  * [Scopes](docs/features/assets.md#scopes)
  * [Imported and Linked](docs/features/assets.md#imported-and-linked)
  * [Metadata](docs/features/assets.md#metadata)
  * [Loading](docs/features/assets.md#loading)
  * [Browsing](docs/features/assets.md#browsing)
  * [Managing](docs/features/assets.md#managing)
  * [Audio Play](docs/features/assets.md#audio-play)
  * [Queues](docs/features/assets.md#queues)
  * [Designing With Assets](docs/features/assets.md#designing-with-assets)
  * [Secrets and Assets](docs/features/assets.md#secrets-and-assets)
* [Characters](docs/features/characters.md)
  * [Character Creation](docs/features/characters.md#character-creation)
    * [Choice Processes](docs/features/characters.md#choice-processes)
    * [Dependencies between Choices](docs/features/characters.md#dependencies-between-choices)
    * [Budgets](docs/features/characters.md#budgets)
    * [Generation Methods](docs/features/characters.md#generation-methods)
    * [Starting Equipment](docs/features/characters.md#starting-equipment)
    * [Draft Characters](docs/features/characters.md#draft-characters)
    * [GM Approval](docs/features/characters.md#gm-approval)
    * [Scenario and House Rule Overrides](docs/features/characters.md#scenario-and-house-rule-overrides)
    * [Higher Level Creation](docs/features/characters.md#higher-level-creation)
    * [Quick NPC Creation and Templates](docs/features/characters.md#quick-npc-creation-and-templates)
* [Inventory and Equipment](docs/features/inventory.md)
  * [Activation States](docs/features/inventory.md#activation-states)
  * [Equipment Slots](docs/features/inventory.md#equipment-slots)
  * [Containers and Capacity](docs/features/inventory.md#containers-and-capacity)
  * [Encumbrance](docs/features/inventory.md#encumbrance)
  * [Quantities, Consumables and Charges](docs/features/inventory.md#quantities-consumables-and-charges)
  * [Item Definitions and Instances](docs/features/inventory.md#item-definitions-and-instances)
  * [Currency](docs/features/inventory.md#currency)
  * [Transfers and Trading](docs/features/inventory.md#transfers-and-trading)
  * [Shops and Economy](docs/features/inventory.md#shops-and-economy)
  * [Inventory Views](docs/features/inventory.md#inventory-views)
* [Combat](docs/features/combat.md)
  * [Encounter Lifecycle](docs/features/combat.md#encounter-lifecycle)
  * [Actions and Action Economy](docs/features/combat.md#actions-and-action-economy)
  * [Resolution Pipelines](docs/features/combat.md#resolution-pipelines)
  * [Damage, Healing and Mitigation](docs/features/combat.md#damage-healing-and-mitigation)
  * [Statuses and Effect Stacking](docs/features/combat.md#statuses-and-effect-stacking)
  * [Targeting](docs/features/combat.md#targeting)
  * [Movement and Position](docs/features/combat.md#movement-and-position)
  * [Defeat, Dying and Death](docs/features/combat.md#defeat-dying-and-death)
  * [GM Combat Tools](docs/features/combat.md#gm-combat-tools)
* [Abilities](docs/features/abilities.md)
  * [Ability Kinds and Definitions](docs/features/abilities.md#ability-kinds-and-definitions)
  * [Access: Acquired, Ready and Usable](docs/features/abilities.md#access-acquired-ready-and-usable)
  * [Costs and Resources](docs/features/abilities.md#costs-and-resources)
  * [Recovery Periods](docs/features/abilities.md#recovery-periods)
  * [Requirements](docs/features/abilities.md#requirements)
  * [Options and Scaling](docs/features/abilities.md#options-and-scaling)
  * [Use, Failure and Mishaps](docs/features/abilities.md#use-failure-and-mishaps)
  * [Extended and Cooperative Use](docs/features/abilities.md#extended-and-cooperative-use)
  * [Effect Instances](docs/features/abilities.md#effect-instances)
  * [Sustained Effects](docs/features/abilities.md#sustained-effects)
  * [Zones](docs/features/abilities.md#zones)
  * [Temporary Entities](docs/features/abilities.md#temporary-entities)
  * [Overlays](docs/features/abilities.md#overlays)
  * [Perception and Illusion](docs/features/abilities.md#perception-and-illusion)
  * [Control Effects](docs/features/abilities.md#control-effects)
  * [Freeform Abilities](docs/features/abilities.md#freeform-abilities)
  * [Ability Views](docs/features/abilities.md#ability-views)
* [Persistence and History](docs/features/persistence.md)
  * [Timeline](docs/features/persistence.md#timeline)
    * [Completeness](docs/features/persistence.md#completeness)
    * [Entries](docs/features/persistence.md#entries)
    * [Integrity](docs/features/persistence.md#integrity)
    * [Debugging](docs/features/persistence.md#debugging)
    * [Game Balance Analysis](docs/features/persistence.md#game-balance-analysis)
* [Content Management](docs/features/content-management.md)
  * [Content Layers and Patches](docs/features/content-management.md#content-layers-and-patches)
    * [Patch operations](docs/features/content-management.md#patch-operations)
    * [Order and conflicts](docs/features/content-management.md#order-and-conflicts)
    * [Checking and history](docs/features/content-management.md#checking-and-history)
* [Rulebook Rendering](docs/features/rulebook.md)
  * [Content](docs/features/rulebook.md#content)
  * [Variants](docs/features/rulebook.md#variants)
  * [Layout](docs/features/rulebook.md#layout)
* [Authoring Tools](docs/features/authoring-tools.md)
* [Architecture](docs/features/architecture.md)
* [UI](docs/features/ui.md)
* [To Review Later](docs/features/to-review.md)
* [Open Questions](docs/features/open-questions.md)
