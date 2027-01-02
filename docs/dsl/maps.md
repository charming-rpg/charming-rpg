# Maps

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A map is an entity of a type with `is_map = true`. ENGINE.md says what each part means in play (see Maps in docs/engine/maps.md), and this section what can be written.

A game system says how distance and senses work in a `space` block, all of it optional:

```hcl
system "s" {
  space {
    unit      = "foot"       # for views and the ruler; "unit" if it does not say
    units     = "feet"       # by default with an s
    diagonals = [1, 2]       # the cost of each diagonal step along a line, in cells, repeating; [1] if it does not say
    free_move = true         # players can drag their own tokens, with no action
    fog_group = self.SIDE    # who shares what they have seen; each seat its own if it does not say
    larger "mile" {          # optional, as time has them: each a whole number of the unit below, smallest first
      of    = 5280         # 2 or more
      units = "miles"      # by default with an s
    }
    sense "sight" {          # at most 8. A system with none has `sight`, with `light = true`
      label = "Sight"
      light = true           # needs light above 0
    }
  }
}
```

**Larger units** are for saying a distance in words, as `larger` units of time are for time (see Time in words in docs/dsl/time.md): a game whose unit is the foot and which declares a `larger "mile" { of = 5280 }` says "3 miles" where it would say "15840 feet", in the map's heading, the ruler, a walk's cost and distance, a sheet's distance and what the rules say of a move which is too far. Each `larger` is a name and an `of` of 2 or more, of the unit just below it, so `larger "foot" { of = 12 }` then `larger "mile" { of = 5280 }` after an inch makes a mile 63,360 inches. A whole distance is said in the two largest units which are not nought, "1 mile and 20 feet", "1 foot and 6 inches", "5 feet"; a distance with a fraction, "7.5 feet", is said in the unit alone, so no figure is ever rounded. A name cannot be the unit's or another `larger`'s, and `charming-rpg check` refuses an `of` below 2, or none. This is only how a distance is said: positions, `scale`, `step`, `distance(...)`, costs, limits and every stored value keep counting the unit, so a rule never sees a mile (**Language limits** 6 and 7: a declared form, which a checker reads without running anything, and which the engine, the page and the workshop say the same way).

`diagonals` has at most 64 numbers, each a whole number from 1 to 1,000,000, and `charming-rpg check` refuses one with more or larger. It repeats, so a short list is enough, and the limit keeps a distance far from the largest number the engine holds. The geometry itself never overflows, whatever a stored world holds: a distance too big to hold is the largest there is, or none.

A sense cannot be called `move` or `senses`. An entity type says how its entities stand on a map in a `token` block (see The `token` block).

An entity type can have a `barrier`: a wall which rules can change, so a door, a portcullis or a wall of ice is an entity with attributes, actions and `visible`. It is inherited through `extends`.

```hcl
entity_type "door" {
  attribute "OPEN" {
    type    = bool
    default = false
  }
  barrier {
    stops  = self.OPEN ? [] : ["move", "senses"]   # optional; "move" and every sense if it does not say
    locked = self.LOCKED                           # optional; true or false, never locked if it does not say
  }
}

entity "cell_door" {
  type     = door
  location = cave
  at       = [point(6, 3), point(7, 3)]           # corners, or on a hex map [[q, r, side], ...]
}
```

`locked` is for the page: an expression over `self`, true or false, which says whether the barrier is locked now, so a locked door is drawn with a padlock and a heavier line, apart from a shut one and an open one. It changes nothing in the game, which locks a door by its own attributes and rules; the engine does not know what a lock is, and a game says it here. A barrier which does not say is never drawn locked, and `charming-rpg check` reads `locked` as any expression over `self`.

`self.position` of a barrier is where its line starts. With one point for `at`, it runs along the north side of that cell, or side 0 on a hex map. A barrier stands on no cell, so it is in nothing's way there.

A map's own `wall` under a barrier still blocks, open or not, so a door's wall leaves a gap where the door stands (see the wall of `duel_dark_square` and its gate). `charming-rpg check` warns of a barrier along a wall.

A scenario writes a map in place of an `entity`, in the same list, so it can live in its own file. Files in a `maps` folder inside a scenario or game system directory are read too, and `charming-rpg fmt` lays them out.

```hcl
map "<name>" {
  type    = <entity type>    # with is_map; `name`, `description` and attributes as for any entity
  grid    = "square"         # "square", "hex", "measured" or "none", the default
  columns = 20               # "square" and "hex"
  rows    = 14               # "square" and "hex"
  scale   = 5                # "square" and "hex": units per cell
  orientation = "flat"       # "hex": "flat" or "pointy"
  width   = 100              # "measured"
  height  = 50               # "measured"
  step    = 5                # "measured": the length of one step, and of a fog cell
  ambient = 2                # optional; the light where nothing else gives any, 2 by default
  free_move = false          # optional; whether a player may drag their own token with no action here: `false` for a map whose distances pass time (a hex a mile across), so a drag walks by the rules and asks for it. The GM's switch overrides it; the scenario's and the system's `free_move` hold where it is not said
  fog     = "sight"          # optional; "off" (the default), "manual" or "sight"
  image   = "maps/cave.webp" # optional; relative to the scenario. A first layer called `image`, with no sense
  tilesets  = ["plains"]     # optional; the tile sets its grounds and walls are drawn from, lowest first
  base      = "grass"        # optional; a ground of those sets, on every cell painted with none
  wall_look = "stone"        # optional; how a wall which names no look is drawn, a wall of those sets

  layer "<name>" {           # any number, in the order drawn
    label   = "Heat vision"  # optional
    image   = "maps/h.webp"  # or `from`, naming a layer with an `image`. Optional
    sense   = "heat"         # optional
    visible = false          # optional; who may see it, besides the GM. Can read `viewer`, and `self`, the map
    opacity = 0.8            # optional; from 0 to 1
    tint    = "#ff5a1f"      # optional
    filter  = "grey"         # optional
    above   = true           # optional; over tokens
    mark {                   # any number
      at   = point(12, 3)    # or `area`
      text = "Pit trap."
      icon = "danger"        # optional; pin, note, danger, door, stairs or treasure
    }
  }

  entry {                    # any number
    from = <map>             # optional
    at   = point(2, 7)
  }

  wall {
    points = [point(4, 2), point(9, 2)]  # corners. On a hex map, edges: [[q, r, side], ...], with `side` from 0 to 5, clockwise, 0 facing q + 1
    stops  = ["move", "senses"]          # optional, and the default; "move", senses by name, and "senses" for all of them
    look   = "timber"                    # optional; a wall of the map's tile sets it is drawn with
  }

  terrain "<name>" {
    label  = "Mud"           # optional
    color  = "#6b5a3a"       # optional
    ground = "mud"           # optional; a ground of the map's tile sets, drawn on its cells where none is painted
    cells  = [point(3, 3), rect(point(4, 3), point(6, 5))]  # or `area`. A measured map has only `area`
  }

  ground "<name>" {          # a ground of the map's tile sets, any number; for the eye alone
    cells = [rect(point(3, 4), point(5, 4))]  # or `area`, as for terrain
  }

  region "<name>" {
    label   = "The crypt"    # optional
    cells   = [point(5, 5)]  # or `area`, as for terrain
    visible = false          # optional; the GM only
  }

  site "<name>" {            # a place drawn on the map, leading to another map (see Sites)
    at      = point(4, 9)    # one cell
    to      = entity.millford  # a map, of any kind, not this one
    icon    = "town"         # optional; city, town, village, keep, tower, cave, dungeon, ruin, temple, camp, lair or pin, the default
    label   = "Millford"     # optional; the name of the map it leads to, if it does not say
    note    = "Market on Thursdays"  # optional; a line shown with it
    found   = true           # optional; known to the players from the start. false by default
    visible = false          # optional; hidden from the players until the GM shows it
  }

  trigger "<name>" { ... }   # see Triggers in docs/engine/maps.md
}
```

* **`cells` is a list of points and rectangles**: `rect(from, to)` is every cell between two corners, both included, whichever is the upper left, so ground of several rectangles, a fen's edges or a graveyard, is a line each. It is read as the cells it is, each once, in the order written, so `terrain`, `ground` and `region` take it the same, and a cell painted twice is one. The corners are whole cells on the map, on a hex map a `q` and `r` each (the rectangle is every `q` and `r` between them); `charming-rpg check` says which corner is off the map, or which entry is neither a point nor a `rect`, for every one written. `rect` is read only here, and is not an expression to use elsewhere. A measured map has no cells, so no `rect`, as it has no `point` in `cells`
* Points, cells and areas here are fixed numbers, because they are read before any game runs. A trigger's `where` is the exception, because an area around an entity follows it. It is a region of this map, written `region.<name>`, or any expression giving an area
* **A region is a reference**, `region.<name>`, wherever an expression is, as a status or a definition is: `charming-rpg check` holds it to a region some map declares, where any map declares one (a game system checked alone has none), suggests one for a misspelling, and refuses comparing it with text, which is never equal. An attribute can be `type = region`, its value written `region.roof_1`, and `null` for none. A region of one name is the same on every map which declares one of it (see MVP36.md)
* `grid = "none"`, or an `entity` of a type with `is_map`, is a place with no positions, and takes none of these. `at` is refused on one
* `at` must be on the map. It is a column and row, whole axial `q` and `r`, or a measured `x` and `y`. On a hex map `facing` is a multiple of 60, and `orientation` is required
* `at` and `facing` cannot be the names of attributes
* A world copies a map when it is made, so a GM can change it and it outlasts its scenario. `charming-rpg check` holds a map to the limits in Storage and the world in docs/engine/maps.md

## Sites

A **site** is a place drawn on a map, by a marker and its name, that leads to another map: a town on a region, a cave on a moor, a cellar under a ruin. A player stands on it and goes in, and comes out onto the same cell.

```hcl
map "greywater" {
  type        = region
  name        = "The Greywater Fens"
  grid        = "hex"
  orientation = "flat"
  columns     = 30
  rows        = 20
  scale       = 3
  fog         = "sight"

  site "millford" {
    at    = point(4, 9)
    to    = entity.millford
    icon  = "town"
    found = true
  }
}
```

* **Going in** takes a character standing on the site's cell, and each character in a seat standing with it, to the map `to` names, where that map's `entry { from = <this map> }` places them, or its first `entry`, or the GM's tray if it has none. The GM's Go in takes everyone on the cell. **Coming out** takes a character standing on an `entry` of that map which is a way out, and those in seats with it, back to the site's cell; on a map with no positions, from anywhere. The map they come out onto is the one whose site they went in by, or for one who came another way, the first site leading there, in the order maps are declared. **A way out** onto that map is an `entry` with no `from`, or whose `from` is that map: one from another map is the way in from there, so Sesk's Hollow's entries from the temple's door and from the culvert are not ways back to the Greywater Fens, and only the causeway's is. A map whose every entry is from another map is left by any of them, so none is left with no way out
* **Each is a move by the rules**, so `engine.left`, `engine.entered` and a trigger on the cell they stand on are sent, as for any `move`, and takes no time. **`engine.site_entered`** and **`engine.site_left`** are then sent to each who went, with `trigger.site`, the site's name, and `trigger.from` and `trigger.to`, the maps. A game which wants going in to take time, or to cost a toll, asks for it in a rule on these
* **`found`** says whether the players know of it as the world starts. One not found is sent to a player once a cell of it is seen: with `fog = "sight"`, by the fog group which saw it, with `fog = "manual"`, once the GM reveals its cell, and with `fog = "off"`, always. Once found, it stays found. **`visible = false`** keeps it from players, found or not, until the GM shows it. A player is never told where a site leads before going in
* `charming-rpg check` refuses a site whose `to` is not a map or is its own, one off its map, an unknown `icon`, two sites of one name, and two on the same cell, and warns of a site leading to a map with no `entry`, as everyone going in is then placed near the fight, not where the author means
* **At most 200 sites** on a map, which `charming-rpg check` and the GM's adding hold it to: more than any region has places to go, and few enough that each player is sent the ones found. In play, a site's key is plain text of at most 100 characters, and its `label` and `note` plain text of at most 500 (see Text users send in docs/server/api-server.md)
* A site is the GM's to add, move, find, hide and remove in play (the `site` edit, in Editing the world in docs/API.md)

## Tile sets

A tile set is a folder in `content/tilesets/<name>`, beside `content/systems`, with a `tileset.charmrpg` and its pictures. Any map can draw from it (see Tile sets in docs/engine/maps.md):

```hcl
tileset "buildings" {
  label   = "Buildings"                  # optional; the name, if it does not say
  licence = "CC0-1.0"                    # an SPDX identifier; on the set or on every ground
  credit  = "Made for Charming with MOSS Image"   # optional
  source  = "https://example.org/sets"   # optional; where it came from

  ground "cobbles" {
    label   = "Cobbles"                  # optional
    image   = ["cobbles.webp", "cobbles_2.webp"]  # one or more, each seamless; the first is drawn
    span    = 3                          # optional; how many cells one picture covers, 4 by default
    turn    = false                      # optional; whether it may be turned and mirrored
    color   = "#817d73"                  # optional; drawn where its picture is not
    licence = "CC0-1.0"                  # optional; a ground of another source
    credit  = "..."                      # optional
  }

  order = ["cobbles", "planks"]          # every ground once, lowest first

  wall "stone" {
    label = "Stone"                      # optional
    image = "stone_wall.webp"            # seamless
    width = 0.25                         # how thick it is drawn, above 0 and at most 1 cell
    span  = 2                            # optional; how many cells one picture covers, 2 by default
  }
}
```

* **A ground is presentation**, as a layer is: no rule, route or sense reads it, and a game plays the same with every ground taken away. A map's `ground` blocks, its `base` and a terrain's `ground` say only how its cells look
* **The order grounds are drawn in** is the map's `tilesets`, each set's `order` in turn, so the first set's grounds are lowest, and where two sets have a ground of the same name, the first's is used
* **A picture** is a file of the set's folder, named as art is: lower case, digits, `_` and `-`, ending `.webp`, `.png` or `.jpg`. `charming-rpg check` refuses one which is not there, a set in a folder of another name, a ground missing from `order` or named twice, no licence on the set or on a ground, a `span` outside 1 to 64 and a `width` outside its range
* **A map is held to its sets**: `charming-rpg check` refuses a set the content does not have, and a ground, `base`, a terrain's `ground`, a wall's `look` or `wall_look` which none of the map's sets has, suggesting the nearest name, and grounds or looks on a map with no `tilesets`. A design in the workshop is not held to them, as it has no sets with it
* **A small copy** of a ground's picture, the same picture 256 pixels a side, may be kept in the set's folder `small/`, named as the picture is, `small/cobbles.webp`. Where every picture of a ground has one, the page draws it where a picture is drawn small, as in the workshop's pictures of a design's maps and the Land tool's little picture of a ground, and fetches the whole picture only for the map itself. A set needs none. `scripts/tile-art.py keep` writes them for Charming's own sets
* **A fifth edition game's sets** are found from its folder, as the tile sets of `content/` are linked into its folder, as its themes are; on the stack it is mounted inside `content/`, and finds them there
* **Sets come with content, as themes do**: no user sends one to the server. A world keeps only the names its maps give, and the server reads the sets when it is asked for them, so an improved set reaches every world, and when a set is taken away, its grounds are drawn in their colour, or not at all
* **The names of a shared set, and of its grounds and walls, are relied on by content published apart.** A game system in a repository of its own, such as a fifth edition game, names shared sets (`tilesets = ["dungeon"]`) and their grounds and walls, and its archive says which sets in its manifest (see Archives in docs/server/api-server.md); `charming-rpg install` refuses an archive whose sets the content lacks. So a set, a ground or a wall in `content/tilesets/` is renamed or removed only as a breaking change, recorded in the API changelog in docs/API.md with the version bump the API's rules ask for. A test pins them (`crates/charming-rpg-dsl/tests/shared_names.txt`, run by `crates/charming-rpg-dsl/tests/shared_names.rs`): it fails, naming each, if a pinned name is gone from `content/`, and does not fail for a name added; `CHARMING_WRITE_TILESET_NAMES=1 cargo test -p charming-rpg-dsl --test shared_names` adds new names to the list, and a name is removed from it by hand, on purpose. The shared themes in `content/themes/` are pinned in the same list
* Not built: variants and turning, which are read and kept; the archive's manifest saying which grounds and walls of a set a game relies on, so a renamed ground is found only when the archive is checked, not as the manifest is read; a set as a default for a scenario or a game system; a set in a user's library (see What MVP 53 left in BACKLOG.md)

## The `token` block

How an entity type stands on a map. With no block, an entity gets a circle of size 1, labelled from its name.

```hcl
entity_type "being" {
  token {
    size     = self.SIZE           # optional; default 1
    height   = self.HEIGHT         # optional; how far above the ground, in the game's unit; default 0
    color    = "#b5482c"           # optional; a colour in #rrggbb
    label    = "Ug"                # optional; a short text, drawn smaller past three letters; by default the first letters of its name, of up to two words
    scenery  = false               # optional; drawn as scenery
    down     = self.LIF <= 0       # optional; out of the fight, e.g. dead: drawn crossed, beneath the rest
    blocks   = mover.SIDE != self.SIDE && !self.BONKED  # optional; a mover cannot enter here
    crowds   = !self.BONKED        # optional; a mover cannot stop here
    stops    = ["senses"]          # optional; a pillar stops senses through its cells

    bar "life" {                   # optional; any number
      value   = self.LIF
      max     = self.MAX_LIF       # optional where `value` is an attribute with a `max` (see MVP36.md)
      visible = viewer == self     # optional; who can see it, besides the GM
    }
    badge "raised" {               # optional; any number; a short mark on the circle
      text    = "${self.HEIGHT}"
      when    = self.HEIGHT > 0
      visible = true               # optional; who can see it, besides the GM
    }
    light {                        # optional; any number; see Senses and light in docs/engine/maps.md
      level      = 2
      radius     = self.LAMP_ON ? 20 : 0
      stopped_by = "sight"         # optional; the sense whose walls stop this light. Default sight
    }
    light {                        # a second `light` is another ring: the Dim Light beyond a lamp's Bright Light
      level  = 1
      radius = self.LAMP_ON ? 50 : 0
    }
    sees "sight" {                 # optional; any number, one for each sense
      range = null                 # optional; null is no limit
    }
    sees "dark" {
      range = self.DARKVISION      # 0 or null in `when` leaves the sense out
      when  = self.DARKVISION > 0  # optional
    }
    appears "heat" {               # optional; any number; how this looks to a sense
      when  = self.WARM            # optional; false means that sense does not find it
      color = "#ff5a1f"            # optional
    }
  }
}
```

* `token` is inherited through `extends`, as other parts of a type are. Each argument is an expression over `self`, and `blocks` and `crowds` also read `mover`, the entity moving. Both default to `false`
* **`size`** is its footprint (see Footprints in docs/engine/maps.md)
* **`height`** is how far it is above the ground, in the game's unit, a number which can have a fraction, or be below 0 (a swimmer under the water). `distance`, `in_range` and `adjacent` between two entities count it, and so does a selector's `range` or `within`'s `in_range`, the page's ruler and its previews (see Height in docs/engine/maps.md). It is an expression over `self`, worked out when read, so a game keeps the number in an attribute of its own, `HEIGHT`, which its rules change, and the change is on the Timeline like any other: a flyer rising, a climber on a wall, a creature levitated, a bat on the ceiling. Nothing about it is stored beside the attribute, and a game which does not say has every token on the ground. `charming-rpg check` holds it to a number over `self`. Not carried by height: walls, sight and light (a wall is as high as the sky), a route's search, and an area (a `circle` reaches up and down as a column, so a game which wants a sphere asks `who` or `where` of each one's height). It is a declared form on the token, read without running anything (**Language limits** 6 and 7), and a game has no movement "modes" in the language: a creature which flies has a speed of its own, which a game says as an attribute, and an action of its own with its own `cost`
* **`down`** says it is out of the fight, e.g. dead or at 0 hit points. The map draws it pale and crossed, beneath everything standing, so a body never hides the living, and says "down" with its name. It is only drawn that way: what it blocks, crowds and can do is still the game's, by `blocks`, `crowds` and its rules. Anyone who sees the token sees that it is down, as anyone at a table can see who has fallen
* **`stops`** says what a token stops through its cells: `"move"` blocks every mover, and a sense stops lines across its cells, though a line can still reach it, so a pillar can be seen and hides what is behind it
* **`bar` and `badge` are like panels**: what they read is shown, so a secret needs a `visible` (see What is not filtered in docs/engine/visibility.md). One with `visible = false` is for the GM's eyes, e.g. a mob's Life. A sheet's `badge` form, where it has one, takes their place (see Forms in docs/dsl/sheets.md)
* **Characters, mobs and scenery** are all ordinary entities. **Scenery** is one with `scenery = true`: a tree, a cart, a statue. It can be looked at, targeted and moved, and it is on the Timeline. The GM's Add lists the types of the game system, so a game wanting scenery declares a type for it.

## Reading a map

Every entity has these, and they change only through `move`, `walk` and `face`:

| Name | Meaning |
|---|---|
| `self.position` | The point it stands on, or its holder's, or `null` |
| `self.map` | The map it is on, directly or through what holds it, or `null` on the Off Map. A map is its own |
| `self.facing` | Whole degrees clockwise from north, or `null` |

| Function | Result |
|---|---|
| `distance(a, b)` | The distance between entities or points, by the game's rules, or `null` if they are not on one map (see Distance in docs/engine/maps.md). Between two entities it counts their `height`; to a point it is across the map |
| `in_range(a, b, n)` | Whether they are on one map and at most `n` apart, by `distance`, e.g. `[for e in foes_of(self) : e if in_range(self, e, 30)]`. False if either has no place on the map, where `distance(a, b) <= n` fails. So use it to ask "within range", as a creature can always be somewhere else |
| `adjacent(a, b)` | Whether they are at most one `scale` apart |
| `direction(a, b)` | Whole degrees clockwise from north, from `a` to `b`, or `null` for one point |
| `terrain_at(point)`, `regions_at(point)` | What is there, as lists: terrain by its name, regions as regions, e.g. `contains(regions_at(self.position), region.tunnel_top)`. Either takes an entity for a point, the cell it stands on, on its own map: `contains(regions_at(entity.sesk), region.bone_cage)` says whether Sesk is in the bone cage, and is false for one on another map or on none, whose list is empty. Where someone is is also `entity.sesk.map == entity.fen`, and `entity.sesk.map == null` for none |
| `line_clear(a, b)` | Whether nothing stops movement between them |
| `can_see(a, b)` | Whether `a` has a clear line of sight to `b`, ignoring light. `can_see(a, b, "heat")` uses what stops that sense |
| `perceives(a, b)` | Whether `a` finds `b` by any of its senses, with their range and light. `perceives(a, b, "heat")` by that sense alone |
| `light_at(point)` | The light level there: the highest of the map's `ambient` and the lights reaching it |

**Areas**: `circle`, `ring`, `square`, `line` and `cone` make areas, and `point(a, b)` a point (see the table in Expressions, and Points)
* On a grid, `circle(centre, radius)` is the cells within `radius` by `distance`. `ring(centre, outer, inner)` is the cells in `outer` and not in `inner`, so a ring of fire, a moat or a fairy ring is one area, whose hole is the centre. `cone(from, towards, length, spread)` is as wide as `spread` times the distance along it, so no angle is needed: `spread = 1` is the usual 53 degree cone
* An area on a grid covers a cell when the cell's centre is inside. All tests are in whole numbers, comparing squares
* Areas can pass through walls. `blocked_by = "move"` or a sense on a selector's `within` leaves out what is cut off from the area's origin, as it does on an action's `area`, and as a third argument to `inside` does (see Inputs from a client in docs/dsl/actions.md)
* An area starts at its middle, or for a line or cone at its `from`. **A square may start somewhere else**, on one of its faces, say, as what spreads out from beside whoever makes it does: `square(centre, side, start)`, e.g. `square(each, 15, self)`. Walls then cut off what is past them from `start`, on the map, in the area's question, in `inside` and in a selector alike, as the area itself carries it. `start` may be outside the square
* An area's input covers a token if a cell of it is in the area, or on a measured map if where it stands is. The token standing at a cone's point of origin is not covered, as SRD 5.2.1's Areas of Effect say, so the preview does not list the caster; what the action does to it is the action's to say (a fifth edition game's Burning Hands leaves `each != self` out of its targets)
* **`square` on a hex map** is square on the screen, as it is on other maps: with flat cells, its sides are along columns. It is worked out in whole numbers, as twice a distance and three times a square. It is the one area which is not the same when a hex map is turned round
* `direction(a, b)` is worked out by a fixed table of exact tests, rounded half away from zero

**A cell is found by a sense** if the character has that sense, with a clear line to it, in its `range`, and for a sense with `light = true`, with light above 0. **An entity is found** if a cell it covers is, and its `appears` for that sense does not say otherwise. A barrier stands on no cell, so it is found by the cells beside it. `visible_to` in a selector is `perceives` by any sense, or, on a map with no positions, being on the same map. Something with no `sees` has `sight`, or else the first sense declared, with no limit.

A bare point has no map of its own, so it is on the map of `self`. These work inside a function too, on the map of whoever called it.

## Triggers

A `trigger` in a `map` block watches for something on that map, then does something. See Triggers in docs/engine/maps.md for how a GM uses them.

```hcl
trigger "before_the_crypt" {
  where   = region.crypt_stairs
  on      = "enter"
  stop    = true
  message = "${trigger.entity.name} stops at the top of the stairs."
  remind  = "Read the inscription."
}

trigger "dart_trap" {
  where  = region.dart_hall
  on     = "enter"
  repeat = "each"
  when   = !entity.lever.PULLED
  effect "emit" {
    event  = dart_hit
    target = trigger.entity
  }
}
```

| Argument | Meaning |
|---|---|
| `on` | `"enter"`, `"leave"`, `"stop"`, `"step"`, `"turn"` (a turn starts there), `"turn_end"` (a turn ends there), `"sees"` or `"action"` |
| `where` | `region.name`, or an area. An area around an entity follows it. Not needed for `"action"`, and not allowed for `"sees"` |
| `action`, `target` | For `"action"`, which action and optionally what it is taken on. For `"sees"`, `target` is what is seen |
| `who` | A condition on `each`. By default characters in a seat |
| `when` | A condition read at that moment |
| `repeat` | `"once"`, the default, `"each"`, `"each_entity"`, or `"each_turn"`: each one at most once a turn, in a running Encounter, and `"each"` with no turn running |
| `enabled` | Default `true` |
| `remind` | A note for the GM |
| `stop` | Ends a walk at this step. `then` gets `trigger.stopped = "held"` |
| `message` | What a player reads when `stop` stops them. By default the walker's name and "stops.", e.g. "Uugh stops." |
| `effect` | Any number, run like a rule's, with `self` the map |
| `label` | Its name for the GM |

They read `self`, the map, `trigger.entity` and `trigger.action`. At least one of `remind`, `stop` and `effect` is needed, and the map needs a `grid`. `charming-rpg check` warns of `"sees"` on a map without `fog = "sight"`, and of `remind` with `gm = "auto"`.

A note and a `stop` happen on the step, with no Pass, so a trigger with only `remind` changes no result. If its `who`, `when` or `remind` fails, the note says so and the tick goes on. A GM's drag and a free move fire notes alone, by where things end up.

## Commanded entities

An entity type's `commanded_by` says who gives its entities their orders, e.g. a summoned steed its caster. It is an expression over `self`, giving an entity or `null`, read when needed, and is inherited through `extends`:

```hcl
entity_type "steed" {
  extends      = creature
  commanded_by = self.OWNER
}
```

* **A seat still plays one entity.** It also commands each entity whose commander is what it plays, or whose commander is commanded by that, up to 4 steps; a loop, or a longer chain, means nobody commands it
* **Its actions** are the seat's to take, listed after the seat's own, each labelled with who takes it, "Steed: Hooves on Goblin"
* **Its turns**: in an Encounter, its actions are offered on its own turn, which its commander's seat takes. The rules take it only as they would take its commander's: if its commander is played by the rules, or nobody plays the commander and the GM is automatic
* **Its reactions** are offered to the seat, after the seats' own characters', and asked of it in a Prompt
* **What the seat sees** does not change: `viewer` is what it plays. A commanded entity's sheet and bars show as its `visible` says, e.g. `visible = viewer == self.OWNER`
* `join_encounter` with `after` puts it straight after its commander in the order of turns
* **`companion = true`** on the type says its entities go with whoever commands them: a hireling, a familiar, a steed kept between sessions. Its `commanded_by` must then be `self.OWNER`, an attribute of its own naming the commander, as the engine sets it when it makes the companion again. A companion is made with a character by a step of its choice process (see Companions in docs/dsl/choice-processes.md), or in play by `create` with `values { OWNER = self }`; either way a library character takes it back with it, and seats it again beside it, with the values it has now and what it holds; and a next chapter moves it beside its commander (see Companions in docs/engine/characters.md). A commanded creature which is no companion is the world's, and stays where it is. Inherited through `extends`

## Walls

Walls made in play are barriers, as a door is (see the `barrier` block in Maps):

```hcl
entity_type "wall_of_fire" {
  extends = spell_area

  barrier {
    stops = ["senses"]                   # opaque, and does not stop movement
  }

  zone {
    area = along(self, 10)
    who  = is_a(each, entity_type.creature)

    trigger "burn" {
      on     = ["appear", "enter", "turn_end"]
      repeat = "each_turn"
      effect "zone_save" { ... }
    }
  }
}

action "wall_of_fire" {
  # ...
  input "from" {
    point {
      range = 120
    }
  }
  input "to" {
    point {
      range = 120
      where = distance(each, input.from) <= 60   # reads the input before it
    }
  }

  effect "create" {
    definition = definition.wall_of_fire
    to         = self.location
    at         = [input.from, input.to]
    sustain    = concentration
    lasts      = 10
  }
}
```

* **`create` of a type with a `barrier`** takes `at` as a list of points, the line it runs along, on a square or measured map, as a scenario's barrier does. The line is kept on its map before the barrier arrives, so its zone appears where it runs, and a `MapChanged` entry on the Timeline says where it runs. Removing a barrier forgets its line
* **`along(e, distance)`** is a list of areas within `distance` of a barrier's line, on both sides, one for each stretch of it (see Expressions in docs/dsl/expressions.md). It follows the barrier if the GM drags it
* `zone_save` is a fifth edition game's own procedure, not an effect of the language: a game writes its own (see Procedures in docs/dsl/procedures.md)
* A wall with Hit Points, such as stone or ice, is a barrier with an attribute, and a rule which removes it at 0, as for any door
* **A ringed wall** is a barrier whose line is closed: `at = ring_line(self.position, 15)` (or the point the action chose) is the corners of a wall round the cells of `circle(..., 15)`, as a staircase along their edges, and the same line closed is what a barrier's `along` reaches either side of. A ring of force, a fairy ring and a ring of fire are one `create`, with a zone of `along(self, 5)` if it burns. On a measured map it is a polygon of 32 corners. A hex map's walls follow edges, so `ring_line` is refused there, saying so; list the edges
* Not built: choosing a wall's side, as `along` covers both; a wall which is not straight or round is made of several barriers

## Zones

A `zone` in an entity type is an area which goes where each of its entities goes, its bearer, with triggers on those it reaches, e.g. a beam of moonlight, a cloud, or a glyph. It is inherited through `extends`, and a type has at most one. A `status` can have one too, around its target while it lasts, e.g. an aura or spirits around a priest: then its expressions read `instance` and `source` as well, and each instance is a zone of its own.

```hcl
entity_type "moonbeam" {
  zone {
    label = "Moonbeam"                     # optional; its name on the map
    color = "#c9d6f2"                      # optional
    area  = circle(self, 5)                # an area or a region, or a list of them, read with `self` the bearer
    who   = is_a(each, entity_type.creature)
    visible = true                         # optional; who is shown it
    status  = dazzled                      # optional; had while inside
    terrain = ["difficult"]                # optional; names on every cell it covers, read with `self`
    stops   = ["senses"]                   # optional; "move" and senses, as a barrier's, read with `self`

    trigger "burn" {
      on     = ["appear", "enter", "turn_end"]
      repeat = "each_turn"
      effect "change" {
        attribute = trigger.entity.LIF
        by        = -1
      }
    }
  }
}
```

A zone can be on something an action puts there, which a sustain keeps up, or on a status:

```hcl
action "moonbeam" {
  # ...
  input "there" {
    point {
      range = 120
    }
  }

  effect "create" {
    definition = definition.moonbeam
    to         = self.location
    at         = input.there
    sustain    = concentration           # it goes when the concentration ends
    lasts      = 10                      # or after 1 minute
    values {
      OWNER = self
      DICE  = input.level
    }
  }
}

status "spirit_guardians" {
  applies_to = creature
  label      = "Spirit Guardians"

  zone {
    area   = circle(self, 15)
    who    = is_a(each, entity_type.creature) && each != source && !contains(allies_of(source), each)
    status = guarded_ground              # Speed halved, while inside

    trigger "smite" {
      on     = ["appear", "enter", "turn_end"]
      repeat = "each_turn"

      effect "zone_save" {
        target = trigger.entity
        caster = source
        save   = "WIS"
        dice   = "3d8"
        kind   = "radiant"
      }
    }
  }
}
```

Moving the beam is an action with a `move` effect: the zone goes with it, and anyone it moves onto has entered it. The cast action of Spirit Guardians starts the status with `sustain = concentration`, as Bless does, so the zone ends when the concentration does.

* **Who it reaches**: what stands on the bearer's map in its `area`, which `who` takes in, worked out whenever it is needed. A barrier and what is held are not reached. An `area` of `null` reaches no one, and a bearer not on a map with positions has no zone there. A held thing's zone is around its holder, as its `position` is. A bearer on the Off Map, or on a map but not placed, reaches no one
* **A region as its `area`** is that region's cells on the bearer's map, wherever on it the bearer stands, e.g. a trap's pit, `area = self.WHERE`, where `WHERE` is an attribute of `type = region`. A region the bearer's map has none of covers nothing there. It is still the bearer's zone, so the bearer must be placed on that map, and it is drawn to a viewer as any zone is, once they can see the bearer (see a fifth edition game's `trap`)
* **`area` and `who` are needed.** `who` is a condition on `each`, and the bearer is reached only if `who` says so. `label` is the type's or status's label if it does not say, and `color` is `#rrggbb`
* A type made for each row of a table can have a zone, read from its row
* **Its triggers** are a map's triggers, with `where` and `who` the zone's, so they cannot say them. A zone's `repeat` is `"each"` unless it says, as a zone acts on whoever it reaches, where a map's trigger fires `"once"`. `on` can be one moment or a list, which share one count of `repeat`. `"appear"` is a zone's alone: the zone starts, as its bearer is made or placed on a map, and fires for each one already in it. `"sees"` and `"action"` are a map's alone. A map's trigger has one moment in `on`, as the GM's Triggers tool makes them; only a zone's can have a list. With `repeat = "each_turn"`, a turn is the slot whose turn it is, in a running Encounter. In a status's zone, a trigger's effects read `instance` and `source` as its instance's
* **A zone's triggers are not a status's rules**: they act on others, which is their purpose, so a status with a zone is not held to what Rules of a status allows
* **Its `status`** is given to each one it reaches, with the zone's source (the status's source, or else the bearer), and ends as they leave or the zone ends, with its `on_end`. Each zone gives its own, which lands as the status's `repeat` says. One which ends by itself is not given again until they leave and come back. It is kept in step at the end of each Pass, so the next step of a walk has it. Ending an instance a zone gave removes nothing else. A status given or ended by a zone names the zone as its cause on the Timeline
* **`terrain` and `stops` are expressions** over `self`, as a barrier's `stops` is, so one type can be a cloud or not by its attributes, e.g. `stops = self.OBSCURED ? ["senses"] : []`
* **`terrain`** adds names to every cell it covers: `terrain_at` gives the map's, then each zone's in the order of their carriers, and a walk's `each.terrain` has them too, so path costs read them
* **`stops`** names `"move"` and senses, or `"senses"`, as a wall's does. Nothing it stops goes into, out of or across the cells it covers: a line which starts in, ends in or crosses one is not clear, so what is in a fog neither sees out nor is seen. This is unlike a token's `stops`, which a line can still reach
* **What a viewer is shown**: a zone is drawn to a viewer who can see its bearer, and for a status's zone the status too, as its own `visible` allows, on the cells of it they know. The GM is shown every zone. A route or reach worked out for a player reads the terrain and `stops` of the zones they are shown, and a hidden one is met as a walk meets anything unseen
* **A hidden zone still acts.** The Event Log tells each player what they may see of it, as for any rule. A walk into hidden difficult ground costs what the rules say, and stops when the movement remaining runs out, so nothing hidden is revealed before it is found
* **Moving**: because the area goes with its bearer, moving the bearer onto someone who stands still is their entering it, and taking it away is their leaving
* **In its effects**, `self` is the bearer and `trigger.entity` who set it off. They run as a rule's do, in a Pass of their own, as a map's trigger's do
* **Order**: a map's triggers fire first, then zones, in the order of their bearers, then each zone's triggers in the order written. An entity's own zone comes before the zones of its statuses, which go in the order they started
* **How one ends**: its bearer is removed or leaves the map, is held by something off the map, its `area` reads `null`, or its status ends. Nobody leaves a zone which ends, so `"leave"` is not sent, and the statuses it gave end, each with its `on_end`
* **Appearing**: a zone appears as its bearer is made or placed on a map by the rules, or as its status starts
* A firing is on the Timeline for the GM alone, as a map trigger's is, named by the type with the zone and the trigger, e.g. `moonbeam.burn`, and is the cause of what its effects do
* **At most 100 zones** are in play on one map at once, because each is worked out at every step of a walk: `charming-rpg check` refuses a scenario which starts with more, and a `create` or `status` which would bring one more halts the tick

## Walking

```hcl
effect "walk" {
  entity = self
  path   = input.route           # a list of points
  forced = true                  # optional; a push or pull
  spends = self.MOVE_LEFT        # optional; a stored attribute, paid at each step
  cost   = each.distance * 2     # optional; what a step costs, its distance if it does not say
  then   = arrived               # optional; an event sent when it stops, however it stops
  with   = [for e in contents(self.location) : e if e != self && e.position == self.position]   # optional; those who step with it
}
```

* On a grid, each point of `path` is the next cell. On a measured map each is a corner, and each leg is cut into steps of the map's `step`, with the last one shorter. A walk has at most 200 steps. A route with a gap, or one past the limit, halts the tick
* **Each step**, in order: check it can be entered, pay `spends`, set the position, record it, and send `engine.moved`
* An effect written after `walk` runs first, because the steps come in later Passes, and `charming-rpg check` warns of one which reads `position` or `map` of what walks, or what it `spends`. Use `then`, and read `trigger.steps`, `trigger.stopped`, `trigger.how`, `trigger.from` and `trigger.to`. A game can declare any of these as parameters of the event, and any other parameter needs a default
* **If something answers a step**, the next step waits for it, and any Prompt. A step with no rule or reaction on it uses no Pass. Steps do not count towards the Pass limit, because they are finite. A tick can start at most 100 walks, which stops rules answering each walk with another
* The newest walk goes first, so a push from a rule happens before the next step of the walk it interrupted, and that walk then ends
* A reaction on `engine.moved` is offered to the seats, as one on a roll is, and `self` is the seat. Write `when = self != trigger.target` if the walker should not be asked
* A Prompt part way stops the tick as usual: nothing is committed until the walk is over, and the tick runs again from its start with the answer
* **A step is checked against the world as it is**, so a walk can stop on what its walker did not know of. It pays for what it did, and is not refused
* **`with`** takes others along: a party, a mount and its rider, an escort and a prisoner. It is a list of entities, worked out as the walk starts. Each must stand on the walker's cell. One that does not is left out, stays where it is, and the `walk` entry on the Timeline says so
  * **Each step**, the walker steps first, then each companion in the order of the list, onto the walker's cell. Each is checked, set, recorded and sent `engine.moved` as a walker is, with the walk's `trigger.how`, so an opportunity attack, a trap and a trigger fire for each, as for anyone walking
  * A companion which cannot take a step, or which `stop_walk` or a trigger's `stop` stops, stays where it is and leaves the walk. The walker goes on
  * **`spends` and `cost` are the walker's alone.** A game that wants each companion to pay writes it in a rule on `engine.moved`
  * **`then` is sent to each who walked**, the walker first, then each companion as it leaves or as the walk ends, with its own `trigger.steps`, `trigger.from` and `trigger.to`
  * **Sharing a cell**: a companion steps onto the walker's cell whatever `crowds` says, as a cell shared by those walking together is not a crowd. `blocks` still holds for each
* **`forced`** pays nothing, and `trigger.how` is `"forced"`, so a game can leave opportunity attacks off it. Walls stop it, and so does what blocks it, as for any walk: a goblin pushed into an orc stops beside it, with `trigger.stopped` of `"blocked"`. So does the edge of the map, for any walk whose path goes on past it, as a push's may: it stops on the last cell of the map, which may be the one it started on, and on a measured map at the last whole step before the edge
* `trigger.stopped` is `null` if the route was finished. Otherwise it says why not:

| `trigger.stopped` | Meaning |
|---|---|
| `"blocked"` | A wall, the edge of the map, or a token's `blocks`, or a `crowds` on the last step |
| `"spent"` | A step would take `spends` below 0 |
| `"stopped"` | `stop_walk` |
| `"held"` | A trigger's `stop` (see Triggers) |
| `"moved"` | Something else moved it |
| `"ended"` | The scenario ended |

## `route(from, to)`

`route` is the route search, for rules, e.g. a bully chasing a character. `from` is the entity which would move, and `to` a point or an entity. It gives a list of points, each the next cell, not counting where it starts, which a `walk` can take as its `path`.

```hcl
effect "walk" {
  entity = self
  path   = slice(route(self, self.CHASING), 0, self.SPEED)
}
```

* **It goes by what is so.** The search for a player's route goes by what they may know. `route` is the same search over the real map: every wall, every token, and no fog. It has the same tie-breaks (see Inputs from a client in docs/dsl/actions.md), so it gives the same route on every computer
* **What is chased is not in the way**: an entity named as `to` does not block or crowd its own route, so the route ends on it. The `walk` then goes by what is so, and stops beside it if it blocks, forced or not
* **It is an expression**, and pure, so it works anywhere, and what it gave is on the Timeline with the `walk` or the `let` which used it
* **Each step costs its distance.** It has no `cost`, so terrain does not change the way, and no limit: `slice` cuts it to a turn's move. It gives at most 200 steps
* **No way gives an empty list**: nothing to walk, and `length` is 0. So do `null`, an entity not on a map, and a `to` on another map. A walk given an empty path goes nowhere
* **A point something blocks has no route**, and neither does a point only crowded, as it cannot be stopped on
* **A measured map has no search**, so the route is the point itself, walked as far as it goes
* **A token whose `stops` holds `move`** counts as walls, as well as a token, and those lines stay. So a route can end beside such a token, not on it, and may find no way there
* **It reads what is hidden**, as `distance` does

## `away_from(e, from, steps)` and `towards(e, to, steps)`

A path along a straight line, for a `walk`: a push straight back from a blow, or a pull. `e` is the entity which would move, `from` and `to` a point or an entity on its map, and `steps` a whole number of 0 or more.

```hcl
# Push: 10 feet straight away, if Large or smaller. A wall or a creature stops it
effect "walk" {
  when   = param.hit && size_rank(param.target) <= 3
  entity = param.target
  path   = away_from(param.target, self, 2)
  forced = true
}
```

* **`away_from`** is `steps` cells along the line from `from` through `e`, beyond `e`. **`towards`** is the line from `e` to `to`, and stops short of `to`, so it gives fewer cells if `to` is nearer
* **On a square map**, the cell at each step along is the one nearest the line, as a line is drawn on a grid, and a coordinate exactly half way goes away from where the line starts. So each cell is next to the one before, diagonals included
* **On a hex map**, each step goes to the neighbour of the one before nearest the line there, and a tie goes to the first neighbour, clockwise from side 0
* **On a measured map**, one point, `steps` times the map's `step` along the line from `e`, to the nearest thousandth. `towards` goes no further than `to`
* **No line goes more than 1,000 steps**, twice the most cells on a side of a map, as beyond that it is off any map. So a `steps` worked out too large, e.g. `away_from(param.target, self, 1000000000)`, gives a path of 1,000 cells rather than one larger than memory holds
* All of it is worked out in whole numbers, so it is the same everywhere
* **Empty** if either has no position, they are on different maps or the same cell, or `steps` is 0. A `steps` which is not a whole number of 0 or more halts the tick
* **It reads no wall**, and goes past the edge of the map: the walk stops where it cannot go on, as it does for any path. Like `route`, it reads what is hidden

## `route_away(e, from, steps)`

The route to the cell furthest from `from` which `e` can reach and stop on in at most `steps` steps, for fleeing.

```hcl
# A turned monster takes the Dash, as far from the one who turned it as it can
effect "walk" {
  entity = self
  path   = route_away(self, let.turning.source, 2 * floor(self.SPEED / 5))
}
```

* **The same search as `route`**, which goes by what is so: every wall, every token, and no fog. Furthest by `distance`; a tie goes to fewer steps, then the lowest `y`, then the lowest `x`, so with diagonals counting as one step, it may go aslant
* **Empty** if no cell it can reach is further from `from` than where it stands, e.g. in a corner, and for what `route` gives none
* **On a measured map**, as `away_from`, which has no search
