# Charming MVP 58 - Stamps: one thing drawn on a map

**Parked until after shipping**, at the feature freeze of 2026-12-10: what is built of it stays, and no more of it is built before the MVP ships but what a numbered priority under Shipping the MVP in BACKLOG.md names.

**Status: draft.** It builds the stamps half of what the backlog called Stamps, and grounds which face a way, as the user chose on 2026-12-04: option (a), a picture declared in a tile set and placed by a map's `stamp` block, for the eye alone. Grounds which face a way, the other half, stay in BACKLOG.md.

A map in Charming is painted with grounds from tile sets (Tile sets in docs/dsl/maps.md). A ground is a fill across cells, drawn the same way up everywhere. Painting a fifth edition scenario's maps found what no ground can be:

* **A hearth** is one thing in one place, not a fill. The village stands round a fire it cannot draw
* **Stairs** have a top and a foot. The temple's stair down is drawn as plain floor
* **A forest, a farm or a road** wants trees, a broken wagon, crates, a well, a boulder: each one thing, here, turned this way

The nearest thing today is a scenery entity given a picture (see Assets in a world in docs/server/api-server.md). That is right for a chest the party opens or a wagon they hide behind, as it is a thing in play: it can be looked at, targeted and moved. It is wrong for a tree drawn into a wood, which would then be an entity on the Timeline, in the GM's lists of what to choose, and sent to players by sight. Forty trees make the GM's list useless.

This adds **stamps**. A tile set declares a stamp: a picture of one thing, its size in cells, and whether it turns. A map places stamps, each at a point and facing a way, drawn over the grounds and under the tokens. A stamp is presentation, as a ground is: no rule, route or sense reads it, and a game plays the same with every stamp taken away.

As ever, the engine knows no game: a stamp is a name at a point, the same for every game system.

# Goals

* **A GM dresses a map with things**, in the page, with no picture of their own: trees in a wood, a hearth in a village, stairs going down, a broken wagon on a road
* **A scenario ships its maps dressed**, in HCL, as it ships them painted
* **Square and hex maps alike**: every stamp works on a square map and on flat and pointy hex maps, turned by the grid's own steps
* **What a player is sent of the stamps is what they know of the map**, as for grounds, so a stamp says nothing of a room they have not seen
* **The GM can hide a stamp**, so a stamp is never how a secret gets out

# Features

## A stamp in a tile set

```hcl
tileset "plains" {
  # ... grounds, order and walls, as now (see Tile sets in docs/dsl/maps.md)

  stamp "oak" {
    label   = "Oak tree"                       # optional; the name, if it does not say
    image   = ["oak.webp", "oak_2.webp"]       # one or more, the variants; each with a transparent edge
    size    = [2, 2]                           # optional; cells across and down, unturned; [1, 1] by default
    turn    = true                             # optional; whether it may be turned. True by default
    grids   = ["square", "hex"]                # optional; the grids it is drawn for; all by default
    licence = "CC0-1.0"                        # optional; a stamp of another source
    credit  = "..."                            # optional
  }
}
```

* **A picture** is a file of the set's folder, named as art is, as a ground's is. It is seen from above, as the grounds are, with a transparent edge, not seamless
* **`size`** is in cells, each from 1 to 16. On a hex map it is the picture's size in hexes across and down
* **`grids`** says which grids it is drawn for. A stair drawn for square cells, whose steps run along a cell's side, looks wrong on a hex map, so it says `grids = ["square"]`, and a set may have a stair of its own for hexes
* `charming-rpg check` holds a stamp to its form: every picture there, `size` in range, `grids` of known grids, a licence on the set or on the stamp, and no stamp of the same name as a ground or wall of the set

## Stamps on a map

```hcl
map "village" {
  grid     = "square"
  columns  = 24
  rows     = 16
  tilesets = ["plains", "buildings"]

  stamp "hearth" {                 # a stamp of the map's sets; any number, of any name
    at = point(12, 8)
  }

  stamp "oak" {
    at      = point(2, 3)
    facing  = 90                   # optional; whole degrees, clockwise; 0 by default
    variant = 2                    # optional; which of its pictures; by default chosen by its place
  }

  stamp "trapdoor" {
    at      = point(6, 6)
    visible = false                # optional; drawn for the GM alone, until shown
  }
}
```

* **Where it is** follows tokens (see Footprints in docs/engine/maps.md): on a square map `at` is the north-west cell of its footprint, as it lies once turned; on a hex map, the hex at its middle; on a measured map, the point at its middle
* **Which way it faces**: on a square map a multiple of 90 degrees, turned about its footprint, a 2 by 1 stamp turned 90 becoming 1 by 2; on a hex map a multiple of 60; on a measured map any whole degree. A stamp with `turn = false` faces 0. `charming-rpg check` refuses any other
* **Its variant**, where it gives none, is chosen from its place and the map's id, so a wood of oaks varies with no work, and is the same on every screen and every time it is drawn
* **Hidden**: `visible = false` draws it for the GM alone, as a layer the GM adds is. A trapdoor, a hidden stair, a secret altar is placed hidden and shown when it is found
* **Several of the same name** are several stamps. Each a map holds is numbered, in the order written and then as they are added, so an edit can name one
* `charming-rpg check` refuses a stamp none of the map's sets has, suggesting the nearest name; one not drawn for the map's grid; `at` off the map; a `variant` it has not got; and stamps on a map with no `tilesets`

## Drawn on the page

* **Over the grounds and terrain, under the grid**, in the ground canvas, so the grid still reads over a hearth, and a token stands on a tree's roots as on its ground. Drawn once for each change of the stamps, as the grounds are
* **Each picture drawn into its footprint's box**, turned about the box's middle. On a hex map the box is the picture's `size` in hexes, centred on its hex
* **In the order written and added**, later over earlier, so a GM puts a cart over a road's crates by placing it after
* **Where a set, a stamp or a picture is missing**, nothing is drawn: a stamp has no colour of its own to fall back on
* **For a player**, only the stamps they know of, drawn as fog leaves them, so half a hearth in the dark is drawn half
* **Not in the minimap or the workshop's previews**, as grounds are not yet (see What MVP 53 left in BACKLOG.md)

## The GM's tools

* **A Stamp tool**, beside Land on the map's toolbar: a list of the map's sets' stamps drawn for its grid, by label, each with a little of its picture, and **Search** past twelve
* **Place**: click a cell. The stamp under the pointer is shown, faint, before the click, so the GM sees where it lands and which way it faces
* **Turn**: `R`, or the tool's **Turn** button, turns the stamp to be placed, or the one chosen, by the grid's step: 90 degrees on a square map, 60 on a hex map, 15 on a measured map. `Shift+R` turns the other way
* **Choose, move and remove**: with the tool, a click on a placed stamp chooses it; drag moves it; `Delete` removes it; **Next picture** steps its variant; **Hide** and **Show** set `visible`
* **One edit each**: placing, moving, turning, hiding and removing are each one `stamp` edit, so each is on the Timeline and one Undo takes it back
* **Never in the way of play**: a click with the Stamp tool never chooses a token, and with any other tool never chooses a stamp, so a GM moving goblins through a wood does not pick up trees

## Served

* `GET /api/v1/tilesets` gives each set's stamps beside its grounds and walls, with each picture's address, as now
* A stamp's picture is served as a ground's is (`GET /api/v1/tilesets/{set}/{file}`)

# Design

## The language

* `TileStampDef` in `charming_rpg_dsl::model`, read by `load/tilesets.rs` beside grounds and walls, and checked there
* A map's `stamp` blocks, `StampDef { name, at, facing, variant, visible }`, in `MapDef`, with `#[serde(default)]`; held to the map's sets as grounds are; written back by `map_hcl` and taken back by `structure`
* Shapes: `tileset.stamp` and `map.stamp`, and a fixture of a dressed map; `tests/shapes.rs` holds them to the loader

## The engine

* `Edit::Stamp { map, stamp, change }`, where `stamp` is the placed stamp's number and `change` one of: `Place { name, at, facing, variant, visible }`, `Move { at }`, `Turn { facing }`, `Variant { variant }`, `Show { visible }` and `Remove`. A stamp removed keeps its number, so a later edit cannot name the wrong one
* The engine holds a stamp's name only to being a name, its `at` to the map and its `facing` to the grid's steps. The server holds an edit to the sets it has and the map names, as for grounds
* **What a player is sent**: in `Known`, the stamps whose footprint has a cell they know, and none with `visible = false`. On a map with no fog, every visible stamp. The GM is sent all, with `visible`
* A map's `version` rises with each stamp edit, as with any edit of the map, but for edits of a hidden stamp, as for a hidden layer (see Edits of a map in docs/engine/maps.md)

## Storage

* **The world file's layout rises to 17**, for a map's `stamps`. The step from 16 writes nothing, as no map had stamps (see Old worlds in docs/engine/worlds.md), with a world of layout 16 in `old_worlds.rs`, and `layout/v17.txt` given a stamp on purpose, so the list keeps it

## The server

* The sets are read as now, with their stamps. A stamp's picture is served by a name checked as art's is
* An edit naming a stamp none of the map's sets has, or one not drawn for the map's grid, is refused, `422`, naming the stamp and the sets

## The page

* `map.js` fetches each stamp's picture once, as an `ImageBitmap`, and only the stamps a map uses
* Stamps are drawn into the ground canvas after the grounds and terrain, before the grid; drawn again when the stamps, the sets or the fog change
* The Stamp tool is a tool of `maptoolbar.js`, as Land is, with its preview in the tools' layer

## Art

* **`scripts/tile-art.py` makes stamps**: a picture seen from straight above on a plain background, cut out to a transparent edge, its shadow kept soft inside the edge, graded by eye and by `qwen3-vl` as the grounds are, from each set's prompts in `.art/`
* **The first stamps**, each on square and hex maps: in **plains**, `oak`, `pine`, `dead_tree`, `bush`, `boulder`, `well`, `broken_wagon`, `haystack`; in **buildings**, `hearth`, `crates`, `barrels`, `table`, `bed`, `stairs_down`; in **dungeon**, `stairs_down`, `stairs_down_hex`, `altar`, `brazier`, `bone_pile`, `rubble`; in **swamp**, `reeds`, `dead_tree`, `fire_pit`. More as maps need them
* Each set's README lists its stamps and their licence, CC0, as its grounds

# Principles at the Table check

* **The GM never asks a player for a value**: nothing here asks anyone
* **The GM sees what matters at a glance**: a dressed map reads as a place, and the things in play are still the tokens, with rings, over the stamps
* **The GM has every option to hand and can override anything**: any stamp, anywhere, any way round, hidden or shown, and every one moved or removed
* **The GM never leaves Charming to look something up**, or to dress a map
* **Every change is stored as it is made**: each placing, move, turn and removal is an edit on the Timeline

# Language limits check

A stamp is a declared form in a tile set, `stamp`, and a declared block on a map, which `charming-rpg check` holds content to and the shapes declare for the workshop (Language limits 7 in docs/dsl/language-rules.md). It is not a ground with a footprint: a ground stays a fill across cells, and `cells` keeps one meaning. Nor is it an entity: it has no attributes, takes part in no rule, and needs no Explain. Nothing in it names a game.

# Decisions

1. **A stamp is for the eye alone** (the user, 2026-12-04, option (a)). A thing in play, a chest the party opens or a wagon they hide behind, stays a scenery entity, as now. A stamp is never targeted, moved by a rule, or listed among the GM's choices of what to act on
2. **Placed as a token is**: the same anchor on each grid, so the GM's sense of where a thing stands is the same for stamps and tokens
3. **Turned by the grid's steps**, so a stamp always lines up with the cells it covers. A measured map turns freely
4. **Drawn under the grid**, in the ground canvas, as part of the ground, not over it
5. **Hidden by the GM, not by a rule**, as a layer the GM adds is. A rule which shows a stamp needs a stamp in rules, which is out of scope

# Excluded

* **A tree's canopy over tokens**: a stamp drawn above the tokens, hiding what stands under it. Wanted for woods, but it hides tokens from the GM too, and needs drawing of its own
* **Stamps in the rules**: a stamp which blocks movement or sight, or which a rule shows. A wall, terrain or a scenery entity does that
* **A scenery entity drawn as a stamp**, so a chest in play looks like the set's chest: a later step, as it ties a token to a tile set
* **Grounds which face a way**, the boardwalk: the other half of the backlog item, left there
* **Stamps in a user's library**, uploaded, as for tile sets (see What MVP 53 left in BACKLOG.md)
* **Stamps in the minimap and the workshop's previews**, with the grounds
* **Animated stamps**, a fire's flicker

# Risks

* **Art**: cut-out pictures from an image model often keep a halo of their background, or a shadow cast one way which looks wrong turned. Generating on a flat background unlike the subject, and keeping shadows soft and under the thing, is the plan; a stamp which turns badly says `turn = false`
* **Scale**: a set is used by every game. A tree two cells across is right for 5-foot cells, and a set of 10-foot cells would want it smaller. A map cannot yet scale a stamp; it can be added later as a `scale` on the placing
* **A secret given away**: a stamp placed where a trap is tells players where to look. The GM's Hide, and a fifth edition game's maps placing nothing over a hidden trap, are the answer; the painting guide says so

# Tests

* DSL: a stamp read and checked, each refusal; a map's stamps read, held to the sets and the grid's steps, written back and loaded the same; shapes for each
* Engine: each `stamp` edit, and Undo of each; a stamp's footprint on square, flat hex and pointy hex maps, turned; a player sent only the stamps they know of, and none hidden; a hidden stamp's edit raising no `version`
* Storage: a world of layout 16 opens as 17; the layout list keeps a stamp
* Server: the sets listed with their stamps; an edit naming a stamp no set has, or one for another grid, refused
* Page (`web-tests`): the GM places, turns, moves, hides and removes a stamp with the Stamp tool on a square map and a hex map, flat and pointy, and the ground canvas changes; a player sees a stamp only where they know, and never a hidden one; a click with another tool never chooses a stamp

# Definition of Done

On the local stack, the GM of a fifth edition scenario dresses the village with a hearth, trees and a broken wagon, and puts stairs down at the temple's stair and the undercroft's foot, turned to face the way they go, on the square maps, and a wood of trees on a hex map; a player on a phone sees each only as their character comes to it, and never the GM's hidden trapdoor.

# Implementation Status

Nothing built yet.

# Suggested order

1. The language: a set's stamps and a map's stamps, with `charming-rpg check` and the shapes
2. The engine and storage: the edit, the view and fog, the layout's step
3. The server: the sets with their stamps, edits checked
4. The art: `tile-art.py` cutting out stamps, and the first stamps made and chosen by eye on square and hex maps
5. The page: drawing, then the Stamp tool, with a page test
6. A fifth edition scenario's and Bonk Field's maps dressed, and the live stack rebuilt
