# Maps

Part of [Charming: the features](../../FEATURES.md), which lists every section.

Maps in docs/engine/maps.md specifies what is built of this. In it a map is an entity and a location: every entity is on a map, held by something, or on the Off Map, and what were places are maps with no positions.

Players move through the rules, as Actions. Free move lets them drag their own token instead, as a setting of the game system and scenario which the GM can override, and which warns when a move breaks the rules.

* Grid types: square, hex (flat and pointy topped) and gridless
* Distance measurement using the game system's rules (e.g. diagonal movement costs)
* Line of sight and line of effect, blocked by walls, doors and terrain
* Lighting and vision: light sources, darkness, darkvision and other senses defined by the game system
* Layers, e.g. background, terrain, objects, tokens, GM-only notes, effects. A map can be built from layers shown by sense, e.g. visible light, darkvision or heat vision, and GMs can have an overlay of their own (see Maps in docs/engine/maps.md)
* Tokens representing mobs and items, with size, facing and elevation
* Movement with path finding, movement cost by terrain, and enforcement of movement allowance. Movement is a path of steps, each of which emits an event (see Combat)
* Area of effect templates (cone, sphere, line, cube), which can be used as a Reference to select the entities they cover
* Transitions between maps (e.g. stairs, doors, portals) which move mobs and parties from one map to another
* Map assets (images, tiles) imported from files or Content Packs

## Map Triggers

A Map Trigger watches for something happening on a map, and then does something. It is specified in Triggers in docs/engine/maps.md.

* **Where**: a region, cells, an area, or around an entity, so it can move with a guard or an idol
* **When**: a character enters, leaves, stops in or steps through it, starts a turn in it, first perceives something, or takes a particular action, e.g. picks up the idol
* **Who**: any player's character by default, or anyone, or a condition, e.g. "only the thief"
* **How often**: once, each time, or once per character. The GM can switch one off or set it again
* **What happens**: any mixture of
  - **A reminder**: a note shown only to the GM, e.g. "When they reach the well, the ghost asks for Boris by name". It changes nothing in the game. The GM decides what to do about it
  - **Stopping a move**, so the GM can step in before a player walks past
  - **Effects**, written by an author in the game definition language, e.g. a trap which rolls and does damage
* **A GM can add one in moments, in play**: choose a spot or token, say when, type a note. The players never know
* Reminders wait until the GM deals with them, and never hold up the game unless asked to stop a move
