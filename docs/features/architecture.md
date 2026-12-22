# Architecture

Part of [Charming: the features](../../FEATURES.md), which lists every section.

The architecture consists of
* A persistent game database, including the Timeline
* A game engine which runs a tick loop
* An abstract game state model in memory
* A set of View models (e.g. one or more per player, one or more for GM) which are abstract definition trees in the game server
* An API which supports:
   * Query the View models
   * Query the game state
   * Submit an event
   * Request using a pool to calculate an outcome and submit an event ("Player Wizme rolled 4D4 Magic Missile damage")
   * Subscribe to changes to View models and game state, with updates pushed to clients (e.g. over WebSockets or Server Sent Events)
   * Explain a Derived Attribute or event (see Authoring Tools)
   * Query and export the Timeline, subject to Visibility (see Timeline)

The API exists as an HTTP server, `charming-rpg serve` (see The API server in docs/server/api-server.md, and docs/API.md for clients). It queries view models and game state, submits actions, answers Prompts and the GM's requests for time, pushes notices of changes as Server Sent Events, and pages through the Timeline. Requests carry a player or GM token per world, or a signed-in user's session (see Signing in in docs/server/signing-in.md). Views show each player what the game system lets them see (see Visibility in docs/engine/visibility.md), and the Timeline and raw game state stay GM only. Each member of a world can play their own character (see Players and seats in docs/engine/seats.md). It explains any value, with what each part read (see Explain in docs/engine/explain.md), and rolls pools of several kinds of dice (see Dice in a roll in docs/dsl/rolls.md). Its clients so far are `charming-rpg remote play`, line by line, and the web page (see The page and the module in docs/page/module.md).
