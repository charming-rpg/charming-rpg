# Files

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A game system or scenario is a directory of `.charmrpg` files. All files in a directory are loaded together, so their order and names do not matter, and blocks may refer to blocks in other files.

Inside, a `.charmrpg` file is HCL, version 2. Only its name is Charming's, so that nothing takes it for another tool's HCL, such as Terraform's. The extension is matched whatever its case, as are a table's `.csv` and a text's `.txt`. A file ending `.hcl`, as content files were before, is not read, and a design uploaded with one is refused, with a message to rename it. An editor highlights `.charmrpg` as HCL when told to: the repository's `.gitattributes` says so for GitHub (`linguist-language=HCL`), and an editor maps it with a file association, e.g. VS Code's `"files.associations": {"*.charmrpg": "hcl"}`.

```
systems/uugh/
  system.charmrpg     # system block
  types.charmrpg      # entity types, attributes, derived attributes
  items.charmrpg      # item definitions
  events.charmrpg     # events
  actions.charmrpg    # actions
  rules.charmrpg      # rules and watchers
  views.charmrpg      # panels and views
scenarios/morning_bonk/
  scenario.charmrpg   # scenario, places, starting entities, scenario rules
```

## Where tables go

A table's `source` may be a file beside the `.charmrpg` files or in a folder inside the directory (see [Tables](tables.md)). Charming makes nothing of the folders, so where tables go is the author's choice. A reader finds their way round a game more easily, on GitHub as anywhere, where they go as other games' do:

* **A small game**, with a handful of tables, keeps them beside the `.charmrpg` files which read them, as Uugh! does with its one. A folder would only be another click
* **A larger game** puts the tables its rules are built on in folders by subject, such as `classes/`, `spells/`, `monsters/` and `items/`, as [Fifth](https://github.com/charming-rpg/charming-rpg-system-fifth) does
* **The GM's tables**, rolled at the table, such as reactions, encounters, settlements or trinkets, go in `tables/`, at any size, so a GM has one place to look for them, as Pipsqueak's do (`content/systems/pipsqueak/tables/`). Tables the rules roll as time passes, such as the weather, stay with the rules which roll them

```
systems/mygame/
  system.charmrpg
  spells.charmrpg      # reads spells/spells.csv
  spells/spells.csv
  monsters/monsters.csv
  tables/reactions.csv # a GM's table
```

## Publishing content in a repository

Content published apart from Charming, in a repository of its own, is named `charming-rpg-<kind>-<name>`. The name then says the repository is content for Charming, a role-playing game engine, and sorts it beside the rest of its kind:

* `<kind>` is the kind of content, in the language's own words: `system`, `scenario`, `layer`, `theme` or `tileset`
* `<name>` is what the content is called, in lower case with hyphens between the words. A scenario or layer is named for itself, not for the game system it needs: its README says which system that is

| Repository | What it holds |
|---|---|
| [`charming-rpg-system-fifth`](https://github.com/charming-rpg/charming-rpg-system-fifth) | A fifth edition game system, with the scenarios played in it |
| `charming-rpg-scenario-cellar` | A scenario alone |
| `charming-rpg-layer-myhouserules` | A Content Layer of house rules |
| `charming-rpg-tileset-coastline` | A tile set |

A repository holding several kinds is named after the main one: a game system published with scenarios for it is `charming-rpg-system-…`.

Inside, the repository is laid out as a content directory is, with the same folders, `systems/`, `scenarios/`, `layers/`, `themes/` and `tilesets/`, and each piece of content in a folder named by its id. So it is used the same way, whatever its name or what it holds:

```
charming-rpg-system-mygame/
  README.md
  NOTICE.md
  .gitattributes
  systems/mygame/
  scenarios/mygame_cellar/
  scenarios/mygame_attic/
```

Its `.gitattributes` holds `*.charmrpg linguist-language=HCL`, as Charming's does, so GitHub shows the content highlighted as HCL. Its tables, in CSV, GitHub shows as tables already.

Its README says what the content is, which game system a scenario or layer needs, and which revision of Charming it was last tested with. Its licence says what others may do with it. Where it adapts another's work, it gives the attribution that work's licence asks for, word for word.

**A game system's attributes and tables are what others write to.** A scenario adds rows to a table of the game system with `adds_to`, its file having every one of the table's columns (see Rows a scenario adds to a table in MVP44.md); a definition of one of its types sets the type's attributes by name; and other people's scenarios and house rules, and what GMs make in the workshop and download, do the same where the game system's maker cannot reach them. So a game system published for others changes them with care:

* Adding an attribute, with a default which keeps every definition as it was, is safe for a definition, but a column added to a table needs adding to every file which adds rows to it
* Removing or renaming one breaks everything which names it: only for a reason, with what a scenario elsewhere must do said where the change is published, e.g. in its pull request and release notes
* Changing one's type, default or meaning loads cleanly and quietly changes every row and definition elsewhere: the same care
* Re-ordering a table's columns breaks no file which adds rows to it, as a file's columns are read by name, in any order (see Strict columns in docs/dsl/tables.md); but it rewrites every line of a long table and moves a spreadsheet's columns under whoever edits it

A game system's own rules for this, e.g. [a fifth edition game's](https://github.com/charming-rpg/charming-rpg-system-fifth/blob/trunk/AGENTS.md), say how it keeps them.

**What a group makes is theirs to share**, as long as it is free of anyone else's copyright. A GM makes a scenario, or house rules for a game (New design's **House rules for the game**), in the workshop, and **Download** saves it as an archive with who made it, its licence and its attribution, which another group takes in with **Import…** (see Archives in docs/server/api-server.md). Anyone may also write content as files and publish it as this section says. To keep it free to share:

* It uses only the game system's material, as that game's licence allows, and the maker's own work: story, maps, characters, text and pictures
* It copies nothing from a published adventure, book, website, app or video game: no text, names, places, characters, maps or pictures, and no close paraphrase. A kind of story, such as "a haunted mill", is anyone's
* Where it includes material under a licence which asks for attribution, as a game built on an open reference document does, it gives that attribution word for word. A game system published apart says what its own asks, e.g. [a fifth edition game's](https://github.com/charming-rpg/charming-rpg-system-fifth#making-your-own-scenarios-and-house-rules)
* It names a licence: Download offers CC BY 4.0, CC BY-SA 4.0 and CC0
* Its pictures are the maker's own, or made with a tool whose licence lets them be shared
* It names no trademark, and claims no endorsement

This is guidance, not legal advice: what is unsure is left out.

The `charming-rpg-` prefix says the content is for Charming, not that Charming's makers endorse it. GitHub topics, such as `charming-rpg-system` and `charming-rpg-scenario`, help people find it.

Not built: Charming's repository listing the game systems published apart which it links to.
