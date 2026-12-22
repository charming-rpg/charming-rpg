# Content Management

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* Game systems and scenarios are versioned
* When a game system or scenario used by a running game world is changed, a migration updates existing entities (e.g. renamed attributes, new required attributes), and reports anything it could not migrate
* Content Layers allow house rules and homebrew to override a base game system or scenario, and can be switched on and off per game world
* Import and export of Content Packs, for sharing game systems, scenarios, maps and characters
* Licence metadata on Content Packs (e.g. SRD, OGL, Creative Commons, proprietary) which is shown to users and kept on export

## Content Layers and Patches

Content Layers change a base game system or scenario with patch operations, rather than by copying and replacing whole definitions (an approach used by RimWorld's XML patches). A house rule which makes stones hit harder changes the Stone's `BONK`, and nothing else, so it keeps working when the base game system is updated, and several layers can change different parts of the same definition.

### Patch operations

Each patch targets a block by reference (e.g. `definition.stone`, `entity_type.being`, `action.throw`, `entity.rabbit`, `table.items["stone"]`), and applies one or more operations
* **Set**: change attribute values, arguments or defaults (e.g. the Stone's `BONK` to 2, an action's `label`)
* **Add to / remove from a list**: add or remove items of a list or set, without replacing the rest (e.g. add the tag "wet", remove an exit)
* **Add a block**: add a new nested block (e.g. a new attribute on an entity type, a new `require` on an action, a new effect)
* **Remove a block**: remove a nested block or a whole definition (e.g. remove the Rabbit from a scenario, remove an action's `require`)
* **Replace a block**: replace a nested block entirely, for changes too large to express as smaller operations
* **Add, change and remove table rows**: patches to a table's rows apply before definitions are generated from it, so everything generated from the row stays consistent

Illustrative syntax (to be specified in DSL.md)

```hcl
patch "harder_stones" {
  target = definition.stone

  set {
    BONK = 2
  }
}

patch "slippery_when_wet" {
  target = definition.stone

  add {
    TAGS = ["wet"]
  }
}

patch "angry_creatures" {
  target = entity_type.creature

  add_block "attribute" "ANGER" {
    type    = number
    default = 0
  }
}

patch "no_rabbit" {
  target = entity.rabbit
  remove = true
}
```

### Order and conflicts

* Layers are applied in a defined order: the base game system, then the Content Layers the GM puts under the scenario, then the scenario, then the Content Layers the GM puts on top of it, each in the order chosen for the game world. A layer under the scenario is a house rule for the whole campaign, and stays when a chapter changes the scenario; one on top can also change what the scenario says (see Content Layers in docs/dsl/content-layers.md). A layer can declare layers it must come after, and layers it cannot be used with
* Patches within a layer apply in the order of their file path, then their position in the file
* Two layers setting the same value is allowed (the later layer wins), but is reported to the GM as an overlap when the layers are enabled, so surprising combinations are visible
* A patch can be conditional on another Content Pack being present (e.g. a compatibility patch which only applies when a particular homebrew pack is enabled)
* A patch whose target does not exist is an error, unless the patch is marked optional (e.g. a patch for a definition another, optional layer adds)

### Checking and history

* The whole game system is checked after all patches are applied, with the same load-time checks as unpatched content, so a patch which breaks a reference or creates a circular dependency is reported like any other error, naming the patch which caused it
* Patching happens when a world is created (or when layers are changed), and the patched definitions are stored in the world file, so play never re-reads or re-applies patches
* Every value records which layer last set it, so Explain can answer "why is the Stone's BONK 2?" with "set by the 'harder_stones' patch in the House Rules layer"
* The Timeline records which layers, and which versions of them, were enabled, and when they were changed
