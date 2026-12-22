# Maps

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A map is an entity, of a type with `is_map = true` (see Maps in docs/dsl/maps.md for what can be written). A map is a square grid, a hex grid, open ground measured in the game's own units, or a map with no positions at all, `grid = "none"`, which is what a place is. Characters, mobs and scenery stand on it as circles. The GM builds the map and places things on it, players move through the rules, and what a character can see decides what its player is sent. A map is built up from layers, so the GM can have an overlay of their own, and a character with darkvision or heat vision sees a different picture from one without. How the page draws a map is in Maps on the page in PAGE.md.

* **Three kinds of map, one set of tools**: square, hex and measured maps play the same way on the page, in the rules and in the API
* **Exact**: every distance, path and line of sight is worked out with exact numbers, so it is the same on every computer and in every replay (see Stable maths in AGENTS.md). This holds for hex grids too
* **The GM can always say what is so**: anything can be placed or moved at any time, and that sets nothing off (see GM edits in docs/engine/gm.md), but for a reminder (see Reminders change nothing)
* **One location tree**: a map is an entity, and a position is part of where something is, so there is one answer to "where is it?"
* **Players move through the rules**: dragging a token takes an action, so costs, reactions and traps all work, unless free move is on, which always warns
* **Secrets are not sent**: what a character cannot perceive never reaches its player's browser (see Who sees what)
* **Layers are pictures, not rules**: a layer changes what someone is shown, and never what is so. Senses decide what a character perceives, and rules can read those
* **The engine knows no game**: feet, diagonals, speed, doors and light levels come from content
* **Nothing changes until content asks**: a map with no positions plays as a place does

## Kinds of map

### Coordinates

| | Square | Hex | Measured |
|---|---|---|---|
| A position is | A column and row, whole numbers | Axial `q` and `r`, whole numbers | `x` and `y` in the system's unit, to 3 decimal places |
| `point(a, b)` means | Column, row | `q`, `r` | `x`, `y` |
| Size is given by | `columns`, `rows`, `scale` | `columns`, `rows`, `scale`, `orientation` | `width`, `height`, `step` |
| `scale` or `step` | Units per cell | Units per cell | Length of one step of a walk, and of a fog cell |
| Fog and sight are by | Cell | Cell | A hidden square lattice of `step` |

* `(0, 0)` is the north-west corner, and `y` grows southwards
* A hex map must have `orientation = "flat"` or `"pointy"`, and is a rectangle of cells, in odd-row or odd-column offset on screen. A wall on a hex map gives edges, `[q, r, side]`, and side 0 faces `q + 1`, so the sides go east first when pointy, and south-east first when flat
* An entity's position is the north-west cell of its footprint on a square map, its middle on a hex map, and its centre on a measured map
* `unit` is `"unit"` if `space` does not say. A game's `larger` units of distance say a whole one in words, "1 mile", not "5280 feet" (see Maps in docs/dsl/maps.md); the map the engine sends carries them as `larger`, for the module and the page to say the same

**Why hex is exact**: a hex centre is at an irrational distance from its neighbours on screen, as `sqrt(3)` appears. The engine never uses screen positions. Whether two segments cross is unchanged by the skew between axial and screen coordinates, so it is worked out from whole numbers. Hex corners are at thirds of a cell, so hex geometry multiplies axial coordinates by 3. Lengths use `q*q + q*r + r*r`, also a whole number. Only the page converts to the screen, with floating point, for drawing alone (see Stable maths in AGENTS.md).

### Footprints

A `token`'s `size` is how large it is.

| | Square | Hex | Measured |
|---|---|---|---|
| Size `n` covers | `n` by `n` cells | 1, 2 or 3 give 1, 3 or 7 cells, always the same way up | A circle `n` units across |

* On a grid a size rounds up, and is at least 1. On a hex map a size above 3 counts as 3

### Distance

The game system says how distance works, in its `space` block (see Maps in docs/dsl/maps.md). **`diagonals`** is the cost of each diagonal step along a line, in cells, repeating, on square maps alone. No game is named:

| Style | `diagonals` |
|---|---|
| Every diagonal is one step, e.g. a fifth edition game | `[1]`, the default |
| One, then two, repeating, e.g. another d20 game | `[1, 2]` |
| Diagonals are two steps, or forbidden in effect | `[2]` |

* **Square**: `distance` is straight steps, plus the diagonals' costs, times `scale`
* **Hex**: the number of steps between cells, times `scale`
* **Measured**: the straight line, rounded to 3 decimal places. The root is found in whole numbers, half away from zero, so it is the same everywhere. Comparing against a limit uses the squares, so `within` needs no rounding
* **Between two tokens**, distance is between their nearest cells, or between their circles' edges on a measured map, at least 0. Adjacent is at most one `scale`. A game wanting centres uses `distance(a.position, b.position)`. With a `height` it counts that too (see Height below)
* **Carried things**: a thing inside a character or container is where its holder is
* **Off one map**: anything with no place on the map, such as a character the GM has moved to a map and not yet placed, or one on another map, has no distance: `distance` is `null`, and `in_range` is false. `charming-rpg check` warns of a `distance` compared with nothing to say what `null` means
* **Not comparable**: `distance` gives `null` if either is not on a map, or they are on different maps. Selectors skip those. Elsewhere use `default(...)` (see Null in docs/dsl/language-rules.md)
* **A walk is felt on its own map**: a reaction on `engine.moved` is not offered to anything on another map than the walker's, so a creature on another map takes no opportunity attack on a walker whose old cell is where it stands on its own map. `trigger.from` and `trigger.to` are points, with no map of their own
* **Measuring with corners** measures each leg alone, so the `diagonals` pattern starts again at a corner

### Height

A `token` can say how far above the ground it is (`height`, see The `token` block in docs/dsl/maps.md). It is a number the game keeps in an attribute and changes by its own rules, so nothing is stored beside it, and the map the engine sends has `height` on a token only when it is not 0.

* **Between two entities** on a grid the distance is the larger of the distance across the map and the height between them. Height is counted as cells are: the gap is from the top of the lower token (its `height` plus its size less one cell, in the unit) to the foot of the higher, so one standing on another is one `scale` away, and a size-2 token is two cells tall, and shares its space with what is at its height. A diagonal in the air is one step, as it is on the ground (SRD 5.2.1, Ranges: "count by the shortest route"). On a measured map it is the straight line in three dimensions, in whole numbers as the flat one is: the squares added, and the root found half away from zero, and the circles' edges are measured from the centres' height. So a creature 30 feet up is 30 feet from the one below it, which an attack of reach 5 cannot reach
* **A point has no height**, and what is measured to a point is across the map, as `distance(self.position, ...)` is: a place an action chooses is on the ground, and a bare point stands for a place, not for the air above it
* **What does not read it**: walls and sight (a wall is as high as the sky, and a line is across the map), senses and light, a route's search, the cells a walk steps through, and an area, which is a column. A game which wants a sphere, or a creature in the air missed by a spread of fire on the ground, asks each one's `HEIGHT` in a selector's `where` or a zone's `who`
* **Walking does not change it**: a walk goes across the map at the walker's height, and a game changes height with its own effect (`set` or `change` of its attribute), so a flyer's rise costs what the game says it costs. What a token's `blocks` and `crowds` say of a mover's height, and who is in the way, is the game's
* **In the browser**, the module reads the height each token was sent with, so a preview of a range agrees with the server's

### Walls and sight

* `stops` holds `"move"` and the names of senses (see Senses and light), so a window is `["move"]` and a curtain is `["sight"]`. With `"move"` and `"heat"`, glass lets light through and stops heat vision
* **Line of sight** goes between the centres of cells, or of tokens on a measured map. Between tokens, it is clear if any cell of one sees any cell of the other
* **A line is blocked** where it crosses a wall. A line touching only the end of a wall is not blocked, unless walls leave that point on both sides of the line, so nothing sees through a corner where two walls meet. A wall leaves a point on a side of the line only if its other end is off the line
* **A wall which a line runs along** does not stop the line, and nor does one the line starts or ends on
* **A token's `stops`** is lines across each of its cells, corner to corner, so a line through is stopped, and a line ending in the middle, as `can_see` of the pillar itself is, is not. `"move"` in it counts as `blocks` for every mover. On a measured map the lines are as wide as the token
* **`line_clear`** reads walls, barriers and tokens' `stops`, but no `blocks`, as a push has only those to stop it. `can_see` is a plain line, by the same

### Doors are entities

The engine has no doors. An entity can have a `barrier`, a wall which rules can change (see Maps in docs/dsl/maps.md). So opening a door is an action with a `set`, a locked door is an attribute and a `require`, and a secret door has `visible`. A portcullis, a drawbridge and a wall of ice are the same block.

* **A barrier is no token**: it stands on no cell, is left out of what stands on the map, and so takes no room. Its line is kept in the map's barriers, by entity, and its `at` is where the line starts, so `distance` to a door is to that cell
* **Locked is what the type says**: a `barrier`'s `locked`, an expression over `self` which must be true or false, is worked out with `stops` whenever the map is read, and sent as `locked` in the map's barriers, and kept with a remembered one. The engine reads nothing into it: it is for the page's padlock
* **Placing one**: `place` on one which has a line moves the line with it, keeping its shape. On one which has none, e.g. made in the tray, it is refused, saying to use the `barrier` edit, as a point says no side of a cell (new in 1.171.0; before, it was given the grid's short line, one cell along a cell's north side)
* **Standing one along a line** is the GM's `barrier` edit: one there is, or one made of a type or definition, as Create makes one, on a map, along corners or, on a hex map, edges, standing where the line starts, as a scenario's `at` says. A thing whose type has no `barrier`, or a line off the map, is refused, and nothing is made. One made with no key is given one from its name, numbered if it is taken, e.g. `back_door_2`, so it can be written into a scenario (see Exporting a map). One made is made with `values`, as Create's, in place of its type's or definition's, e.g. a door locked, and one its type does not have, or of the wrong kind, is refused. What a GM sets on one, and what is asked of one made, is `GameDefinition::settable_attributes`: each attribute with a `label`, not `hidden`, not its player's to write, of true or false, a number, text, one of a list or an entity. It is how the map's Doors tool puts a door, and turns and lengthens one (see Tools for the GM in PAGE.md)
* **A wall under a door blocks it open**, as `charming-rpg check` warns. So the `barrier` edit with `clear_walls` takes what of the map's walls lies along the line out from under it: a wall all along it is removed, and one partly along it is cut, each part left a wall of its own, with the stops and look it had (`charming_rpg_dsl::geometry::cut`). On a hex map an edge is taken out of a wall whichever cell's side it is written as. A line which crosses a wall, or touches it at a point, takes nothing. Each wall is `wall removed` and `wall added` on the Timeline, after the `edited` entry and the door's `moved`, and the map's `map changed` says its line was set (`crates/charming-rpg-engine/tests/barriers.rs`)
* **Finding a barrier**: it stands on no cell, so it is found by the cells beside it, or a shut door would hide itself

### Terrain

* Terrain is a name on cells or shapes, and has no meaning of its own. `terrain_at(point)` gives the names there, and path costs read them (see Paths)
* Where shapes overlap, all the names apply, in the order written
* A terrain's `ground` says how its cells are drawn, and nothing else (see Tile sets)

### Tile sets

**A map's grounds and walls' looks are presentation**, as layers are (see Layers, and Tile sets in docs/dsl/maps.md). A ground is a name on cells, of a tile set the map names; the world keeps the names, and no set. No rule, route, sense or `distance` reads them, and a game works the same with every ground taken away.

* **A cell has one ground**: the `ground` edit painting one takes any other off the cells it paints, and one painted on no cell is gone
* **What a player is sent** of the grounds is what they are sent of terrain: in a fog, only the cells of each they know, so the grounds say nothing of the rest of the map. The map's `tilesets`, `base` and `wall_look` are sent to anyone shown the map, as a picture of grass says nothing of where grass is
* **The engine knows no set**, and holds a ground's name only to being a name. The server holds an edit to the sets it has and the map names (see Tile sets in SERVER.md)
* `Known` carries the grounds, limited as terrain is, so there is one place what a viewer is told of a map comes from; nothing worked out from it reads them

### Regions

A region is a named set of cells or an area. `engine.entered` and `engine.left` are sent to whatever crosses its edge (see Events on a map), and `regions_at(point)` lists those there. A trap, an alarm and a reminder for the GM are rules or triggers on these. A region with `visible = false` is for the GM alone. Regions are fixed: a moving area is a zone (see Zones in play).

### Sites

A site is a place drawn on a map which leads to another map (see Sites in docs/dsl/maps.md). Going in and coming out are a tick each, started by a player or the GM, as an action is, with a `site entered` or `site left` entry, then a move by the rules for each who goes (`Game::go_in`, `Game::come_out`).

* **Who goes**: for a player, their character and each character in a seat on its cell; for the GM, everyone on the cell, or on the site's cell when no character is named. A thing which is a map, or is held, does not go
* **The way back**: the world keeps the site each went in by, `came_in_by`, so a map more than one site leads to is left by the one it was entered from. It is forgotten as they come out, or go in elsewhere
* **Found**: the world keeps, for each fog group, the sites sight has found on each map, as `found` on the map, worked out from the fog's memory after each tick, so a site is found as a cell is seen. With `fog = "manual"`, a site is found when its cell is revealed, and with `fog = "off"`, always. A site found is a `site found` entry, for the GM alone, so the GM sees when the party found it
* **What a player is sent**: a map's view lists the sites visible and found, with their cell, icon, label and note, and never `to`; the GM's lists them all. A site hidden or not found is as if it were not there to a player: Go in by its name is refused as for a site which does not exist
* **Edits**: adding, setting, moving, finding, hiding and removing a site are each a `site` edit. Each raises the map's `version`, but one of a site hidden before and after, which is for the GM alone. Forgetting that a site was found takes it from every group's `found`

## Every entity is on a map

**The location tree has one root.** Everything is in one of three states:

| Where | Means | Example |
|---|---|---|
| **On a map** | Directly on a map, with a position if the map has them | Uugh, at (2, 7) in the Cave |
| **Held** | In an entity, or its slot or container | The Stone, in Uugh's hand |
| **Off Map** | On no map, and in nothing | Something taken out of play for now |

* **`self.location` gives the map**, as it gives a place, so events, `contents`, `in` and `self.location.EXITS` work on a map as on a place. A map holding hundreds of things has them all in `contents`
* **A map is an entity like any other**: rules read and change its attributes, and it can be the target of an event. It has no `location`, and cannot be moved or held. **A map on a map** is not allowed: a town on a world map is an entity with a way in
* **`grid = "none"` is a place**: things are on it with no position, `position` is `null`, and `distance` gives `null`. The page shows no map for it
* **`entity` with a type which has `is_map`** is a map with `grid = "none"`. A scenario's `location` must name a map or a holder
* **A world holds its own copy** of each map, made when the world is created, as the GM can edit it, and it must outlast its scenario (see Maps through chapters). A dungeon can be a map of each floor, joined by `EXITS`, and a world can mix all four kinds
* **The Off Map** is built in, as `off_map`, and is not an entity, so nothing's id or order changes. `effect "move"` with `to = off_map` puts something there, and `self.map` is then `null`. It takes no part in events by location. Only the GM sees what is on it
* **Not placed**: something on a map with positions may have no position. It waits in the GM's tray. It is on that map to the rules, as its `location` says, and has no `position`
* **A kind can change**: the GM can give a `none` map a grid, and everything on it goes in the tray. Going back to `none`, or changing between kinds, also clears positions, after the GM confirms. Each is an edit (see Edits of a map)

## Placing on a map

What `move` with `at` does is in Moves in docs/dsl/language-rules.md. Beyond it:

* **`at` on `move`** places directly, even on top of something. Only an `entry` looks for the nearest free cell, searching by distance, then `y`, then `x`. A cell counts as taken if anything stands on it, unless its type's `token` says when it `crowds`: then it is taken only if that `crowds`, or its `blocks`, says so of what arrives. So a fifth edition game's dead take no cell, and on a region, where a hex is miles across, a party is placed on one hex together, while a game which says nothing of crowding is placed one to a cell. A cell past a wall counts as near. **Arriving by the rules does not put anyone where a trigger would send them on**: where the `entry` is taken, a cell which an enabled `"enter"` trigger of the map with an `effect` would fire on for the one arriving (its `who` holds, and it is not spent for them) is passed over for the nearest which none would, so a door written as a trigger on each side does not send someone straight back from beside its `entry`. If every free cell is one, the nearest is used. The `entry`'s own cell is the author's, and used as written (`charming_rpg_engine::maps::arrival`). Where the map has no `entry`, one arriving by the rules, a chapter or Bring everyone here is placed near the fight (see below)
* **A GM's move** onto a map leaves what moved in the tray, and does not use an `entry`
* **Bring everyone here**, a GM's edit, puts each seat's character on a map beside a seat's character already standing there, on the nearest free cell to them which no trigger would fire for them on (where the one who went came out, so the others are not set down at the map's way in for the map they left, which on a hex map may be miles off), and, where none is there, at an `entry`, and sets nothing off. Each one's companions go with it, as in any move to another map (see Companions in docs/engine/worlds.md). Where the map has no `entry`, each is placed on the nearest free cell to the fight, by the rule of an entry (a cell no trigger of the map would fire for them on is passed over): the fight is what already stands on the map beside the seats' characters, the one of them with the least distance in all to the others (the lowest `y`, then `x`, of equals), or, with none, the middle of the map (`charming_rpg_engine::maps::arrival_near_fight`). A map with no positions has no cell, and leaves them in the tray. A fight started with the party in it (a test world's Play it) brings them so, and an encounter's own start places no one. A move by a rule, a trigger or a site, and a chapter carrying a seat on, place one on a map with no `entry` the same way (`arrival_near_fight`); the GM's own Move, and an encounter's start, do not. Bring everyone here may name some to leave out (`leave_out`), as the page's Bring the others does for whoever stays

## Paths

What a route is, how it is searched for, and `through`, are in Inputs from a client in docs/dsl/actions.md. Beyond it:

* A square map with `diagonals` of more than one entry counts diagonals along the route, so the search keeps the place in the pattern as part of its state
* **The route is searched on the server**, or in the module on the same code (see Map previews in PAGE.md), by lowest cost, then fewest steps, then fewest changes of direction (so, among routes of equal cost, a straight line is kept to, not a zigzag), then the lowest `y`, then the lowest `x` of the first step at which routes differ, so it is the same everywhere. A route is chosen so at each cell as it is reached, so the fewest changes is of the route to that cell, which is the fewest of all where the way is open
* **The search never goes past what is known to block**, whatever `through` says. `through` is for a route the client sends. A leg of a measured route through a known wall is refused whatever it says
* **A measured map has no search**. A route is the corners the player clicks, each leg cut into steps of `step`, with the last one shorter
* **`crowds`** refuses only the last step, so a route can pass through such a cell. `reach` marks it `can_stop = false`
* **Reach** gives, for each cell, `previous`, the cell before it on the way. With a `diagonals` of several entries a route can pass through a cell reached the worse way, which one `previous` for each cell cannot say, so such a cell also has `route`, the whole of it. A client uses `route` where there is one, and follows `previous` otherwise, and gets what `ReachModel::route_to` gives
* **A route of more than 200 steps** is not found, even where it would be the cheapest, so a cell may be left out which a dearer route of fewer steps could reach
* **What is blocked for a route is only what the mover can know** (see Moving into what cannot be seen)

## The `walk` effect

What can be written, and what each step does, are in Walking in docs/dsl/maps.md. This is how a walk runs.

* **A walk on the Timeline** has two entries around its steps: `walk`, which says what was asked and causes each step, and `walk ended`, which says why it stopped. `forced` and `spends` are worked out as the walk starts
* **Steps and Passes**: each step which something answers moves the point the Pass limit counts from, so each gets 100 Passes for what it sets off. A step with no listener uses no Pass, and a trigger on that step is a listener. A walk has at most 200 steps, and a tick can start at most 100 walks, so a tick stays finite
* **`spends`** stops the walk if a step would take the attribute below 0. The steps not taken are not paid for
* **Walking together**: the `walk` entry names those its `with` takes, and those left out as not on the walker's cell. The walk keeps who is still with it. After each step of the walker, each companion takes the same step, in order, one at a time, each a step as the walker's is, so what answers one comes before the next steps. A companion's step is recorded as a move caused by the `walk` entry, with no cost. `walked` keeps each companion's place too, so a viewer part way sees the party where each has got to. Each walker, companion or not, has its own `walk ended` entry
* **A walk costs what it costs**: what a viewer is told is worked out from the known map, and the walk itself reads the world, so it can cost more than `reach` said, or stop with `trigger.stopped` of `"spent"`, by what the mover pays. This is no refusal, and says what walking there says
* **What a reaction part way sees**: a Prompt commits nothing, and a tick reruns from its start, so the world still has the walker where it started. A stopped tick keeps how far each walk had got, in `walked`, stored with it, and the position shown, and everything drawn from it, reads that, so a viewer sees the walker where it has got to, even after the server restarts. A viewer who finds the walker where the world has it, but not where it has got to, is shown it where the world has it, as it must not appear on a cell they do not know. No rule reads it, and what can be done is judged on the world. Only the position is shown part way: a panel reading `self.position`, or what the steps have paid so far, still shows the world as it was, until the tick is done
* **An opportunity attack** is a reaction on `engine.moved` which may `stop_walk` (see Events on a map)

## Free move

A player can be allowed to drag their own token with no action, as at a table which does not count squares. It is off unless something turns it on, and it is resolved in this order (the GM's switch is the world's, so it holds on every map, and where it says nothing a map's own `free_move` holds on that map, over the scenario's and the game's):

| Who | How | Example |
|---|---|---|
| **The GM** | A switch on the page, or an edit. On, off, or back to what the scenario says | "Just walk round the town" |
| **The map** | `free_move = true` or `false` in its `map` block | An overland map, a hex a mile or more across, whose distances pass time: `false`, so a player's drag walks by the rules and asks for the time it takes, where the rest of the scenario is on free move |
| **The scenario** | `free_move = true` or `false` in its `scenario` block | A social scenario |
| **The game system** | `free_move = true` in `space` | A game with no movement rules |

The GM's choice is kept in the world, is on the Timeline, and lasts through chapters until they change it.

**It is always in the GM's reach** (the user, 2026-12-17: "free move should always be available as an option"): the page's switch is in the map's heading, in a fight too, and says plainly to everyone when it is off. **Reverses:** the documented behaviour that the free move which "Turn free move off as it starts" in Start a fight left off stayed off, with nothing to say so: it still is not turned on by itself, but the dialog of the fight's end says it is off and turns it on in one press, and the GM's switch sits beside the map's name while it is off (see Maps in docs/page/maps.md).

**What a free move is**

* A player moves their own character's token to any cell they know of, in one jump. Moving onto a cell the viewer does not know of is refused, as there is nothing there to aim at
* It takes no action, costs nothing, ignores walls and turns, and asks for no time. **It sets nothing off**, as a GM's edit does: no `engine.moved`, no rules, no reactions, and the random generator does not move. A reminder fires, as for a GM's drag (see Reminders change nothing)
* It cannot be made while a Prompt waits, as an edit cannot
* It is a tick, by the player: `moved` with `free move`, recorded and replayed like an edit

**How it warns**

* **While it is on**, the map says so to everyone, and what it means: "Free move is on. Moving does not use the rules: doors and traps do not go off." The GM's says it is for everyone, players too: it is the world's, not their drags' alone, so a player who stands on a door is not taken through it. The GM's switch says "for everyone"
* **Before a move the rules would not have allowed**, the mover is told why, and can go on or cancel, e.g. "That is 40 feet, and Uugh has 30 left", "This is not Uugh's turn" or "That is through a wall". It is worked out with **the first `path` action** which can be taken, or else the first, from what the viewer knows, so it never mentions something hidden. A cell with no route is "That is N feet, and Red has M left" by plain distance if that is past the limit, and otherwise "That is through a wall", which is also what something closing the way is called. A game with no `path` action has nothing to compare, and shows only the first warning
* **The GM is told of each move the rules would not have allowed**, in the Reminders panel, with what it broke. The GM's view uses the full map, so it can say what the mover could not know, e.g. a hidden wall. It stops nothing, and the GM can put the token back. A reminder from a free move has no trigger, so **Remind me again** answers that there is nothing to set again
* `check` on `POST /free-move`, and the module's `warnings`, are how a client asks before moving (see Free move in docs/API.md)

## Events on a map

The events themselves are in The engine's events in docs/dsl/naming.md. Beyond it:

* **A GM's edit sends none of them**, and a `becomes` on what it changes is taken as already true (see An edit sets nothing off in docs/engine/gm.md)
* **`engine.moved`** of a placement by the rules has `trigger.step` of 1
* **`engine.entered` and `engine.left`** go by where an entity stands, not every cell of a large one. They are sent for a walk's steps and a `move` with `at`, within a map. Arriving from another map sends none. Their entries are by `engine`, caused by the step. A reaction cannot be on them (see Reactions on entering a cell in BACKLOG.md)
* **A reaction on `engine.moved`** works as one on a roll does: the depth limit and the Prompt are the same, and it can `stop_walk`. On a map with fog it is offered only to an actor who finds the walker where it has stepped, as a Prompt would tell them it is there. `unseen = true` offers it anyway, e.g. a ward or tripwire. With `fog = "manual"`, the walker's cell must be revealed
* A held action on `engine.moved` is offered at each step too (see Readied actions in docs/engine/turns.md)

## Senses and light

A game system's `sense` blocks, and a token's `sees`, `appears` and `light`, are in DSL.md. This is what they mean.

The engine has no darkvision: a game system declares its senses.

* A system with no senses has one called `sight`, with `light = true`, and everything with no `sees` has it, with no limit. So the simplest game writes none of this
* A wall's or barrier's `stops` names senses, or `"senses"` for all of them. By default a wall stops `"move"` and every sense. A wall with its own `stops` lists all it stops, so a curtain written `["sight"]` lets heat vision through
* **Light** is a number, so a game chooses its own levels, e.g. 0 dark, 1 dim and 2 bright. A map has an `ambient` level, 2 by default
* A token's `light` gives `level` within `radius`, blocked by what stops `sight`, or the sense named by `stopped_by`. The highest level at a cell wins. A token may have several `light` blocks, each its own level and radius from the token (not "an additional" distance: a lamp's Bright Light in 15 feet and Dim Light for 30 feet more is a `light` of level 2 and radius 15, and another of level 1 and radius 45), so a cell takes the highest of them
* **A held light does not shine**: `light` is in a `token`, and what is held has none. A character gives the light of what it carries through its own `light`, reading an attribute
* **A cell is found by a sense** if the character has that sense, with a clear line to the cell for that sense, in its `range`, and, for a sense with `light = true`, with light above 0
* **An entity is found by a sense** if a cell it covers is, and its `appears` block for that sense, if any, does not say otherwise. So a ghost has `appears "heat" { when = false }`, and a cold statue the same. A creature hiding in the dark is found by `dark` and not by `sight`
* `light_at` lets a game's rules read light, e.g. disadvantage in dim light
* **How sight is worked out** (`crates/charming-rpg-engine/src/sight/`): once for each fog group and sense, at the end of a tick, only if a position, barrier, light or map has changed. Lines of sight are kept by where they start, the walls and the range, in `Game.sight`, which is never stored, and only those whose start or walls changed are worked out again. Senses stopped by nearly the same walls share one set, narrowed for each sense. `can_see` is a lookup in the group's results

## Layers

What can be written in a `layer` is in DSL.md. This is what it means.

A layer is a picture over the ground. A map is built up from any number of them, in the order written, later over earlier.

| Argument | Meaning |
|---|---|
| `label` | The name shown in **Layers** |
| `image` or `from` | Its picture, or another layer's. A layer may have neither, and hold only marks |
| `sense` | Optional. The layer shows only in cells this viewer's characters find by that sense. With none, it shows in every cell known to them |
| `visible` | Optional. Who may see it, besides the GM, as for any entity (see Visibility in docs/engine/visibility.md). `viewer` and `self`, the map, can be read, so a layer can go to those who hold a copy of it |
| `opacity`, `tint`, `filter` | How it is drawn. They are for drawing alone, and no game result reads them |
| `above` | Over tokens instead of under them |
| `mark` | A note on the layer: `at`, `text`, and optional `icon`, or a shape from `area` |

**What is seen in each cell**:

* Layers are drawn in the order written, each clipped to the cells where this viewer may see it. So in a cave with `lit`, a grey `dark` and a `heat` layer, a lit cell shows `lit`, a dark cell in range of darkvision shows the grey ground, and a warm cell also takes the heat picture
* With `fog = "off"` or `"manual"`, a sense layer is shown across all known cells to anyone whose character has that sense, as nothing is working out sight on such a map
* A player with no sense but `sight` is told nothing of `heat`: it is not listed, and no part of it is sent
* **A token** is drawn in a cell's top layer's sense if it was found by that sense, using `appears`'s colour if there is one. If a viewer turns a layer off, the page uses the next sense which found it
* Scenery, walls and barriers follow the same rule as tokens: only what a sense has found is sent

**Layers are not game state**. Rules cannot read them, they have no meaning to `distance`, walls or terrain, and a game works the same with every layer removed. Walls, terrain and regions stay on the map itself. What rules need goes in senses, attributes or regions. A viewer's senses on the map are all switched on, with switches of their own to turn them off. A game where changing vision costs something uses attributes in `sees`'s `when`.

## Who sees what

**`fog`** on a map says what players are sent:

| `fog` | Meaning |
|---|---|
| `"off"` | Everyone sees the whole map |
| `"manual"` | Players see the cells the GM has revealed |
| `"sight"` | Players see what their characters see now, and what they have seen before |

* A cell is **unseen** (black), **remembered** (dim, with the ground and walls as seen, and no tokens) or **visible**, for each sense
* **A remembered cell shows the layers of the senses which found it.** A cell seen only by heat is remembered in heat, and has no lit picture
* **Remembered cells are in the world**, one set for each sense, updated at the end of each tick. They are worked out from positions, so a replay gives the same ones. They do not change any game result. They are kept as runs of cell numbers, not points, as eight senses on 200 by 200 cells would otherwise be megabytes for each tick. A resized map forgets its fog, as cells are kept by number
* **A remembered door** is as each fog group last saw it, name and all, in `Fog.barriers`, which is in the world, so a replay gives the same. With `fog = "manual"` nothing sees, so a barrier beside a revealed cell is as it is now
* **Sight is shared** by the `fog_group` of `space`, an expression over a character, e.g. `self.SIDE`. By default each seat has its own. A group is named `seat {id}`, or `group {value}` with a `fog_group`, for a reset
* **The GM's Fog** is an edit: with `fog = "manual"` it reveals and hides cells, and with `fog = "sight"` it changes what each group remembers. **Resetting** one group is an edit too
* `can_see` in `view.rs` has a test: on a map with `fog`, an entity is seen only if a character of the viewer perceives it, as well as passing `visible`. So action inputs, `nearby`, the Event Log and every list follow it
* The Event Log names something unseen "Something", or "Something unseen" or "An unseen creature" as the sentence goes (see What is filtered in docs/engine/visibility.md)
* **What is sent**: to a player, only cells known to them, by sense, walls bordering them, tokens they see, and the layers and marks they may see. A layer they may not see is not named. The size of the map is not secret. The GM still sees everything, and uses **See as** to check what a player sees
* **What borders a known cell**: walls on a square map are cut at each step, and hex walls by edge. A wall across cells at a slant is cut at each cell along its longer side, with a corner inside a cell to the nearest thousandth. A wall on a measured map is cut into lengths of about a `step`, and a length is sent if it is within a `step` of a known cell, so a wall which stops someone's view is drawn, and a player learns at most a step more of it
* **`stops`** is sent to anyone but the GM with only `"move"`, `"senses"` and senses they have, so a wall stopping only a sense they lack has none left, and is still drawn. The known map holds the same, so what the module works out agrees with what the server does
* **Numbers on a map**: anyone but the GM is sent an `id` of a wall or mark made by `maps::opaque_id` from what is sent of it, as numbers in order would count what is hidden. It tells nothing more than what comes with it, and stays the same while that does, so a wall known further along has another `id`, as does a part of a wall from another part. A drawing's `id` is made in the same way, for everyone, the GM included. **See as** shows what a player is sent, with the real numbers, by `Viewer::gm_as`, as the GM keeps their tools. Entity ids are still numbered in order, so they count what is hidden
* **A player knows of** the map their character is on, and any their `play` view's `map` panels show (`Game::knows_map`). A map they have left is not sent to them, though what their fog group remembers of it stays with the map, for when they come back
* **What waits in the tray** is told to no player, with fog or without, nor what it holds, as `can_see` would otherwise give its name from `nearby` and `look`
* **A layer's picture** under fog is sent only as tiles a viewer knows a cell of (see Pictures on layers in docs/server/api-server.md). A layer the viewer may not see at all is never served to them
* **What must hold** is what an honest player sees on the page (see Visibility in docs/engine/visibility.md)

### Moving into what cannot be seen

The reach and route a player gets must not give away a hidden wall, door or creature. So they are worked out from the **known map**: exactly what `GET /maps/{map}` sends that viewer, in the browser and on the server alike (see Map previews in PAGE.md). If a walk meets something unseen, it stops there, with what the character paid so far, and `then` says `trigger.stopped = "blocked"`. It is not a refusal, as that would tell a player what is there before the character found it.

**Feeling your way**: a mover may also step on cells next to it, known or not, or someone in the dark could never move. `reach` includes them. A route or a point elsewhere is refused with one answer, whatever is there. This tells nothing a walk stopping there would not: everything said of such a cell is worked out from the known map, so a hidden creature, land or wall on it gives the same `reach`, map and warnings (`feeling_a_step_tells_no_more_than_walking_it_would`).

### The known map

What a viewer is told about moving and aiming is worked out under `Eval::knowing`, from `Known`, the map as that viewer knows it:

* **`Known`** holds the cells known, terrain and the regions a viewer may know of, and `unseen`, every entity they cannot see. `line_clear`, `can_see`, `terrain_at` and `regions_at` read it, so a `cost` cannot tell a player what the GM keeps
* **What is unseen is as if it were not there**: an attribute of one is `null`, `distance` to one is `null`, and `contents` and selectors leave it out. So `reach`, `choices`, `area`, free move warnings, a route being judged, and `blocks` and `crowds` on a token do not change when the GM moves it
* **What cannot be worked out** because of that counts as nothing: a step costs its distance, a `limit` or `range` does not limit, and a point or area cannot be chosen
* **`perceives` and `light_at`**: what is not known is not perceived, and light on a cell not known is 0. Light on a known cell is as it is now, even if only remembered, and `perceives` of two things they can see uses real walls
* **`POST /area` and `choices`** run on the known map, with the mover's real position
* What a viewer may see of a character they can see, such as an attribute `visible = false`, is still read, as `reach` gives only the result
* The walk itself reads the world (see The `walk` effect)

## Triggers

What can be written in a `trigger` is in Triggers in docs/dsl/maps.md. How a GM makes one on the page is in Triggers for the GM in PAGE.md.

A trigger watches for something on a map, then does something. Its most common use asks nothing of the rules: the GM wrote themselves a note, and wants it at the right moment.

```hcl
map "cave" {
  # A note to the GM, and nothing else
  trigger "ghost_at_the_well" {
    where  = region.well
    on     = "enter"
    remind = "${trigger.entity.name} reached the well. The ghost asks for Boris by name."
  }

  # When someone does something
  trigger "idol_taken" {
    on     = "action"
    action = action.pick_up
    target = entity.idol
    remind = "The cave starts to shake. Start the countdown."
  }

  # Around something which moves
  trigger "guard_notices" {
    where  = circle(entity.guard, 15)
    on     = "enter"
    who    = !each.SNEAKING
    repeat = "each"
    remind = "The guard calls out to ${trigger.entity.name}."
  }
}
```

* **`repeat`**: `"once"`, the default, fires once, then the trigger is spent. `"each"` fires every time. `"each_entity"` fires once for each entity
* A spent trigger stays on the map, marked spent, for the GM to set again
* **`effect "dart_volley"`** calls a procedure of that name. To send an event, use `effect "emit"`
* **`where`** is by where something stands, as `engine.entered` is, and a token's other cells do not count
* **`"enter"`** also fires for what arrives from another map by the rules, which `engine.entered` does not, as that is what "someone arrives here" means. Who stood inside is compared before and after each step, for the mover, and for everyone with an area around an entity, so a guard walking up sets one off for someone standing still
* **`who`** reads `self`, the map, and `each`, the entity, and `trigger.entity` is the same. `trigger.action` is the action's name
* **`"action"`** looks on the actor's map, and on those of what it was taken on
* **`repeat = "each"` on `"sees"`** fires each time someone starts perceiving it again, which `Spent.seeing` keeps track of
* `charming-rpg check` reports a region, action or entity which does not exist

### Triggers chosen, not written

A trigger made in play by the GM's **Add a trigger** (see Triggers for the GM in PAGE.md) is made of choices, not expressions, and is the trigger its block would be, so it runs by the code which runs a written one:
* **Its key**, in `Game::add_trigger`, is made from its label as a recipe's keys are ("The race" is `the_race`, a second `the_race_2`), so the block Take its maps writes is named; with no label it is `note_` and its number

* **Who**: those in seats, as a trigger with no `who`; one chosen, by its id, as not everything has a key; or **anyone of a type**, e.g. Any creature, which is `who = is_a(each, entity_type.creature)`. Who offers each entity type of something standing on one of the world's maps, and each type it extends
* **What happens**, at most one thing, beside its note and `stop`: **an event the game offers**, one with a `label` (see Events a GM may send in docs/dsl/events.md), sent to whoever set it off; **Move them to** a place which holds a map and which the scenario names, where its `entry` says; **Start an encounter**, one of the scenario's prepared encounters; or **End the scenario with** one of its endings, so a trap, a door or an area ends it, which is how an ending is reached where the GM is automatic. Each is built as the loader builds `effect "emit" { event = trap_sprung  target = trigger.entity  args { ... } }`, `effect "move" { entity = trigger.entity  to = entity.fen }`, `effect "start_encounter" { encounter = encounter.far_hall }` and `effect "end_scenario" { ending = ending.escaped }` (`charming_rpg_dsl::chosen`; an `end_scenario` with a `message` as well is written, not chosen). An event's values are those given, in the order its parameters are declared, and a parameter left out takes its default as the event is sent
* **It is checked as it is added**, as a command's values are: each value is one of the event's parameters, of its type, a number, text, or true or false, among its `options`, worked out in the world as it is, and each parameter with no `default` is given. Then the trigger is checked as `charming-rpg check` checks a scenario's. What is wrong is refused, saying which, e.g. "Bite must be one of 1, 2, 3."
* **A note is no longer needed** when something happens or it stops them: a trap with no note is a trap
* **It is a written trigger**: it fires, waits for a Pass, is an act of the map's (see Origins in docs/dsl/rules.md), and is not set off by a GM's drag (see Reminders change nothing)
* **What it is, for the GM's list and Edit, is read from its fields**, not remembered apart: one whose `who` is none, one or a type, with no `when`, `message` or `target` by key, a note which is text, and none, or one, of those three effects to whoever set it off, could have been made by Add a trigger, and its choices are changed by an edit of who, `on`, `repeat` and what happens, whether it was made so or written in a scenario. Anything else is written in the text, and only switched on and off, and its note, stop and label changed
* Not built: Move them to a place made in play, which has no key for `entity.<key>` to name: a place is offered only if the scenario has it
* **Who by kind** offers each type of something with a position of its own on a map, not one held by it (a background, a skill, an item carried, which stand where their holder does), and each type they extend, and starts at `anyone`, the one type at the top of them all, so a trap made in haste catches whatever side steps there; with two tops it starts at those in seats, as it has no type for all. It is called by the type's name, "Any creature", as entity types have no `label`. It is called by the type's own `label`, with its first letter in lower case ("Any watchman" for a type labelled "Watchman"), or its name spoken, "Any creature", where it has none. A type which would be called "Any character", the game's `character`, is "Any character, seat or not", beside **Any character**, those in seats, so a game whose `character` type is not those in seats can choose it, and the GM's list says each in its own words. Any creature on a map with many creatures is checked as `who` is, once for each mover
* **A value of the wrong kind in a request**, e.g. `{"Number": "high"}`, is refused at reading the request, `400`, and not as an edit which is `halted` with a reason; the page checks a number itself before it sends one. A refusal of the engine's, such as a value not among the options, is a `halted` edit with its reason, as any edit which cannot be done is
* **Effects are built in code**, as `EffectDef`s in `charming_rpg_dsl::chosen`, not by running the loader's reader over text, which needs a `Loader` with the game's names and would bring the HCL parser into the browser's engine. The tests hold a trigger made so equal, effect by effect and in play, to the same trigger loaded from its block (`crates/charming-rpg-engine/tests/triggers.rs`, a test of its own repository)

### When they run

* A trigger is a rule the engine runs on `engine.entered`, `engine.left`, `engine.moved` and so on, on the map, in the order written. It adds no way of running things, only a shorter way of saying this one
* **A note and `stop`** happen where the step is, in the same Pass, with no event, so a trigger with only `remind` changes nothing, not even Pass numbers. **Only `effect`s wait for a Pass**, as a rule's would, after rules of a priority above 0. So a step inside a trigger's reach is listened to, whether or not the trigger is secret, only for `effect`s. Players cannot tell, as a Pass is not shown
* **`"sees"`** is checked after the settled tick, as sight is worked out then, so its reminder or effects come in a following Pass of that tick. It needs `fog = "sight"`, as nothing is worked out otherwise
* **A note whose `who`, `when` or `remind` cannot be worked out** leaves a note saying so, and does not halt the tick, as a trigger with only a note must change no result. One with `stop` or `effect` halts like a rule. **A `where` which cannot be worked out** is the same, for whoever moves or acts on its map, as nobody can say who is within it; a GM's drag is not stopped by it. A `where` of `null` takes in nothing, as in a selector, and is no mistake

### Reminders change nothing

* **A reminder's only effect is a note to the GM.** No rule sees it, no value changes, and the random generator does not move. A trigger with only `remind` can be added or removed, and every game result stays the same. It is recorded on the Timeline, for the GM alone
* **A rule may leave one too**, with the `remind` effect (see `remind` in docs/dsl/effects.md): a game's encounter check, so the encounter or the omen waits for the GM in the Reminders with its words, and **offers a command to run** (`command`, with the button's `label` and who it runs on, `on`), which the page runs from the note as it runs a table's. It is a `Reminded` entry with the tick's act as its cause, for the GM alone, and changes nothing else, so a rule with only `remind` leaves every game result as it was. It has no place (`at`), unless it is about an entity on a map
* It fires in the same way for `gm = auto`. With nobody to read it the note waits
* **`stop` is different**: it changes where a character ends up, so it is a game result, and replays give the same one. The player sees the walk end, with the trigger's `message`, by default just "Uugh stops." The steps not taken are not paid for. It ends the walk, and the tick commits: it does not suspend the tick, as a waiting tick would refuse the GM's edits (see When the GM can edit in docs/engine/gm.md). Once stopped, the player can move on unless the GM says otherwise at the table, so a GM wanting more also holds time or uses turns. A walk stopped by a trigger tells a player something is there, so a GM should know that `stop` shows
* **A GM dragging a token** sets nothing off, as an edit never does. The exception is a reminder: moving a token into a place with a reminder shows the note, as a GM who moves every token by hand wants it most. It is safe only as a reminder changes nothing. It spends no movement either, in a fight or out of one. The page asks whether to walk by the rules, as the creature's own `path` action does, or to place it, where that matters (see Actions on the map in PAGE.md)
* **A GM's drag or a free move** fires notes for `"enter"`, `"leave"`, `"stop"`, `"step"` and `"sees"`, by the final position of all that moved in the edit. `stop` and `effect` do not run: a trigger with them and no `remind` leaves a note that it was not set off, by its label, e.g. "The far hall starts was not set off, as this move sets nothing off: what it does has not happened. To walk them in as the rules do, drag them there and choose to walk, or take their walking action under Act for them.", so the GM can run it by hand. A note left empty on an edit is no note, so the trigger says this too. It spends only a trigger with nothing else to do, so a drag does not use up what a trap does. Such a trap's note can come again on each drag
* **Waiting reminders** are kept in `World.reminders`, each with its entity, place, tick, note, `title`, `when` (Game Time then: "Round 4" where the game has one unit of time, and where it has larger ones, as the header says how long a world has been going, "2 watches and 5 rounds in"; none before any has passed) and `trigger`. A reminder stays until a GM clears it, across a reload, and waits for a GM who is away. Several GMs share one list, and the first to clear it clears it for all. Clearing one is GM housekeeping, and is not on the Timeline. A reminder's note must never appear in a player's Event Log or notices

## Zones in play

The language is in Zones in docs/dsl/maps.md, Walls in docs/dsl/maps.md, Commanded entities in docs/dsl/maps.md and Keeping up what was made in docs/dsl/statuses.md.

| Name | Meaning |
|---|---|
| **Zone** | A `zone` block on an entity type or a status: an area, who it reaches, and what it does to them |
| **Bearer** | The entity whose zone it is: the entity of that type, or the target of the status |
| **Commanded entity** | An entity whose type has `commanded_by`, while that reads as an entity |
| **Commander** | The entity which `commanded_by` reads as. The seat playing it takes the commanded entity's actions and turns |

* **When triggers fire**: after moves and walks, as a walk stops, and as a turn starts or ends. `"appear"` fires for a zone whose bearer was not on the map before a move, or whose status has started. A turn ending runs what its triggers set off before the next turn starts
* **A zone's `status` is kept in step at the end of each Pass**: given, with the zone's source, to each one it reaches who has not had it since coming in, and ended, as `Left`, for those it no longer reaches
* **Kept in the world**: `repeat` counts for each zone's trigger, by bearer, or by instance for a status, and by entity; an `"each_turn"` count is cleared as each turn starts. What zones gave is kept too, and a use's `made` list with the use
* **On the Timeline**: a firing is a `ZoneFired` entry, for the GM alone, named by its zone and trigger, e.g. `moonbeam.burn`, with what set it off as its cause. A status a zone gave ends as `Left` when its taker leaves. What a kept-up `create` made goes as `EntityRemoved`, with its use's `UseEnded`, and an event scheduled for it as `ScheduledDropped`: "Moonbeam goes, as Ilse stops concentrating"
* **Going** of something kept up: it leaves the order of turns, what it holds is put where it stood, and an attribute anywhere which names it is set to `null` or loses it from a list, each a change on the Timeline. So a kept-up summon never halts a tick on going
* Not built:
  * Height of an area: a cylinder 40 feet high is a circle, and flying over a zone is the game's, by asking each one's height in `who`
  * Darkness lowering the light: a zone stops senses, but does not change `light_at`. Darkness is a zone which stops the senses it names
  * Moving a zone by a direction, such as a cloud drifting away from its caster. There is no adding to a point, so the GM drags it
  * Seeing through a summon's senses, as a familiar allows: the GM's, or a `play` for a while (see Swap and possession in docs/engine/seats.md)
  * A seat playing several entities: a seat plays one, and commands others
  * Mounted combat
  * Zones in the browser's previews of an action: a preview shows what an action does, not what a zone it walks into does

## Drawings and pings

Like Notes, drawings and pings are not part of the game rules: rules cannot read them, and they do not take part in the tick. The Timeline stays complete for the game, as they are not changes to the game world.

* **A drawing** has an author, can be for everyone or the GM alone, and belongs to its map. They are kept in the world, in `Map.drawings`: `line`, `arrow`, `box`, `circle` and `text`, at most 500 on a map, each with text of at most 500 characters, plain as a note is (`written::plain_text_within`). A point is a cell, or a tenth of a unit on a measured map. They go to everyone who knows of the map, or the GM alone, and fog does not limit them, as they are what someone chose to show the table. Two drawings exactly the same have the same `id`, and removing it takes one
* **A ping** flashes a point for everyone who knows of the map, and the GM's can move their view there. It is limited by real time, for each token or session. Its notice carries no new entry

## Edits of a map

The edits themselves are in Editing the world and Maps in docs/API.md.

Every GM tool on a map is one or more edits, so each is on the Timeline with `GM` as its cause, and each is refused while a Prompt waits (see When the GM can edit in docs/engine/gm.md). A `batch` is one tick and one `edited` entry, and all of it happens or none does.

* **Changing `grid`** also drops walls, terrain, regions and barriers' lines, which mean nothing on another grid, and the page asks first
* **`paint`** keeps all a terrain's painted cells in one entry. Cells on a measured map are its lattice's, which a `Coverage::Cells` then matches by the lattice cell a point is in, though `cells` may not be written in HCL on one. `paint` takes no `area`, so a shape on a measured map is painted cell by cell
* **`region`** replaces all its cells
* **`site`** adds one, says all of one again, moves, finds, hides or removes it (see Sites)
* **`ground`** paints a ground of the map's tile sets on cells, or takes it off, as `paint` does terrain; a cell has one ground. **`map`** sets the map's `tilesets`, `base` and `wall_look`, an empty name for none, and a wall's `look` comes with the wall (see Tile sets)
* **A layer the GM adds** starts with `visible = false`, as a GM's new layer is for their own notes until shown. `visible` in an edit is `true` or `false`, and replaces any expression the layer had, as a GM's edit says what is so now
* **A map's `version`** rises with each edit of the map. Moving tokens leaves it alone, as the map has not changed. **A trigger's edits** do not raise it, as a player can read it, and the whole tick is for the GM alone (see Numbers a player is told in docs/engine/visibility.md). **Nor do edits of a layer** with `visible = false` which stays so, and of its marks, by `kept_from_players`. A layer whose `visible` is an expression counts as seen, and one shown or hidden is what happened for the table
* **Triggers made by edits** have only fixed choices, with no expressions: where (cells, a region, or around an entity), `on`, `who` (characters in seats, or one entity), the note, `stop` and `label`. Made this way, `action` can be left out, for "does something to this"

## Exporting a map

A map changed in play becomes a scenario's by writing it back as a `map` block (`Game::map_hcl`, from `charming_rpg_dsl::map_hcl`), which the GM takes from the Maps dialog on the page (see Maps in PAGE.md and docs/API.md), e.g. to paste into a design in the workshop:

* **What it writes**: the map's key, type and name, its grid, `ambient`, `fog`, its `tilesets`, `base` and `wall_look`, entries, walls with their `stops` and `look`, terrain, grounds, regions and sites, as they are now, formatted as `charming-rpg fmt` would. Cells are written in as few entries as `rect(from, to)` can make them: each run along a row, and runs of the same columns on rows one after another, as one rectangle, and a lone cell as a `point`, in order of row, then column, so a map drawn on the page and taken back is a line for each rectangle, not a point for each cell Loaded again, they are the same map, which `crates/charming-rpg-dsl/tests/maps.rs` tests on a square map and a hex one
* **What it leaves out**: its layers and triggers, which hold expressions a world does not keep as text, and its doors, which are entities; the scenario keeps them as it has them. Where something stands is the scenario's entities', not the map's
* **A trigger made on the page** holds only what Add a trigger chose, so one a scenario can say the same of, on a region, on `"enter"`, `"leave"` or the like, is written as a `trigger` block when a map is taken back into a design (`map_hcl::trigger_block`, `Game::map_hcl_taken`): anyone of a type as `who = is_a(each, entity_type.creature)`, one chosen as `who = each == entity.ovin`, and what it does as its `effect` block (see Triggers chosen, not written), each value of an event left at its default not written. One on cells is written on a region of those cells, hidden as a trap is, labelled and named from the trigger's label. One of the scenario's is written again only if it was changed in the world and the page can say it (`Game::map_hcl_taken`). One around a token, for one entity with no key, or on something done or seen names what a scenario names otherwise, so it is left out, and the GM is told why
* A map with no grid has nothing to write, and asking for one is `None`
* **Taken back into a design** from one of its test worlds, in one step (see Taking maps back in docs/API.md, and Test worlds in MVP44.md): each `map` block's geometry is replaced in the text, by `charming_rpg_dsl::structure::take_map`, and the rest of the block, and the comments on what is still there, a terrain or region by its name and a wall or entry by where it is, and a value by its name, are kept as written. A value which is the usual, `ambient = 2`, `fog = "off"` and a wall's `stops = ["move", "senses"]`, is left out unless the design wrote it already, so a map taken back unchanged is the text it was. Each door's `at` is set where it runs now (`Game::map_doors`, `structure::set_entity_at`), and a door the scenario has no block for, as one the Doors tool made in the test world, is written after its map, with its type or definition, the name the GM gave it, its map and where it runs (`Game::map_door_blocks`). What the GM set on a door is written too, where it is not what its block, definition or type gives it: in a new door's block, and in one the design has, by `structure::set_entity_value` (`Game::map_door_values`). What the GM set is the value of the GM's last change to it since the world last restarted, or for a door made in the test world, the value it was made with; what play changed, a door opened by walking through it, is not written, as the design says how its scenario starts. Only what a GM sets (`settable_attributes`) is written, each as a scenario writes it, an entity as `entity.<key>`. The triggers made on the page which can be written are added to the block, each replacing one of its name. A trigger of the design's which the world no longer has, taken out there with the Triggers tool, is taken out of the block (`Game::map_triggers_removed`, `structure::take_map_without`), so one made again is not there twice, and a map with one taken out is not "as written". A hidden area only such a trigger used goes with it (`Game::map_areas_removed`: the design's own, kept from players, no remaining trigger on it), as it is no one's now, unless the design names it elsewhere, e.g. an entity's `SPOT = region.pit`, when the map's block keeps every area (`Game::map_hcl_taken_keeping_areas`), so a design never names an area which is gone. A layer of the design's which the world has taken off is taken out of the block (`Game::map_layers_removed`, `structure::take_map_removing`), and a door of the design's which the GM took up with the Doors tool and did not put again, or which is gone, has its `entity` block taken out (`Game::map_doors_removed`, `structure::remove_entity`); anything which names a door taken out is for the check to say, as it is for any block taken away. A map with any of these taken out is not "as written". The party's characters, the scenario's `player` and `players`, standing on a map where the scenario does not say, are written with `location` and `at` (`Game::party_places`, `structure::set_entity_value`), and the GM is told whose. A map still as its scenario had it, its geometry, doors and triggers (`Game::map_as_written`), is not written back, so its text is kept as it is, and nothing taken saves no version. A map the design has no block for is added in a file of its own, with a key from its name if it was made in play (`Game::maps_by_key`). Tested in `crates/charming-rpg-server/tests/signin.rs` The workshop's Draw the maps uses this to draw a design's maps (see Drawing a design's maps in MVP44.md)

## Maps on the Timeline

* **Each step** is an entry, `moved` with the from, to and cost, caused by the `walk`. `to` is `null` for the Off Map. **The Event Log** shows only the action's message, as a walk of 12 steps is one thing to a player
* A route refused, and a walk stopped, say why
* **Inputs** are recorded in full: path, point or area, with the map's version. On the Timeline and in the action list they are a type of their own, `Input`, not a `Value`, so an entity stays a bare id. A stopped tick holds the `Value`s the rules read, and what goes on the Timeline. An area is recorded with the point it was chosen at
* A GM's map edit is `edited`, caused by `GM`, and says what changed, with `map changed`, `wall added`, `wall removed`, `layer shown` and the like after it. A layer's edits are recorded, though it means nothing to the rules, as the GM showing players something is part of what happened
* **Going into a site** is `site entered`, and coming out `site left`, naming the site, the map, and who went with the first, caused by the player or the GM, with each move after it (see Sites). The Event Log says "Mara went into Millford, with Bryn and Tolan." A site found is `site found`, for the GM alone
* A trigger firing is `trigger fired`, with the entity and what caused it, then what it did. Its note, and every trigger edit, are entries only the GM can see
* Ruler use, reach, area previews, pings, drawings, and anyone's switches for layers are not recorded. They change nothing in the game (see Drawings and pings)

## Maps through chapters

* A map stays through a chapter (see Chapters in docs/engine/worlds.md), edits, fog and triggers included. A trigger which runs `effect` needs what the old scenario defined, so it is switched off if those have gone, and the chapter's preview says so. Reminders always carry on
* If the new scenario declares a map whose key the world has, the world's stays, as for any carried entity. If the world's has `grid = "none"`, it takes the new grid, and what is on it goes in the tray. A chapter's preview says which
* A seat placed by a new chapter uses that scenario's `at`, or an `entry`
* A character going back to a library loses its position. A library character brought to a seat waits in the tray, or takes `at`

## Storage and the world

* **`Location` is an enum**, as a position belongs to it, and `location: Option<Location>` on `Entity` is `None` for a map, or the Off Map for anything else. A status's instance is `On` its target (see Instances in docs/engine/statuses.md), and so is an ability, on its holder:

```rust
pub enum Location {
    /// Directly on a map, with a position if it has one.
    Map { map: EntityId, at: Option<Placement> },
    /// In an entity, or in one of its slots or containers.
    Held { parent: EntityId, holder: Option<String> },
    /// A status's instance, on what it affects.
    On { target: EntityId },
}
```

* `Placement` holds the position and `facing`. **A position is stored** as JSON beside the `location_id` and `location_holder` columns, under the `world` key `placements`
* **The `map` block** is kept on its `EntityDef`, in `map`, and copied to `World.maps: BTreeMap<EntityId, Map>`, stored under the `world` key `maps`. It holds only maps which have a grid, so `none` maps store nothing. Each `Map` holds geometry, layers and their marks, barriers' lines, drawings, a version, fog by group and sense, and triggers with which are spent, for each entity where `repeat` says. A spent trigger is changed only by a firing or an edit, so a replay gives the same
* `World` also has `reminders`, those waiting, and `free_move: Option<bool>`, the GM's choice, `null` until they make one
* `Value` has `Point` and `Area`. `AttrType` has `Point`
* **Indexes** by map and cell are built when a world is opened and kept in memory, and never stored. So is sight, kept in memory for reads
* **A mistake in working out sight**, such as a light's `radius` which fails, stops nothing, as sight changes no result. What each seat remembers is left as it was, all of it, and the tick, restart, undo or chapter has an error entry saying why
* **A seer whose senses cannot be worked out**, such as a sense's `range` which fails, sees nothing, and no more. Every other seat sees as it did, and the same error entry says who is blind and why, at each tick, restart, undo or chapter while it lasts
* **The sight of one with no seat**, as when the GM looks as a mob, is worked out when first asked for, and kept for the world as it stands, as a seat's is. One which fails is kept as failed, seeing nothing, and is not worked out again until something happens
* **Opacity** is a `number` like any other, and goes to the page as text. Only the page turns it into a floating point value, for drawing
* **Limits**, checked by `charming-rpg check` and on editing: 500 cells a side, 2,000 walls, 2,000 entities on a map, 8 senses in a system, 16 layers, 500 marks and 200 sites on a map. A `range` is not held to the size of the map: `sees` is on an entity type, and an action can be taken on any map, so neither knows which map it is for, and a `range` past the edge of a map does no harm

## Speed

A 200 by 200 map with 200 tokens must keep an action under 50 ms on the server. `crates/charming-rpg-engine/tests/speed.rs` measures it, in a release build:

* On 200 by 200 cells with 200 tokens, 1,000 walls, and `blocks`, `crowds` and a `cost` reading terrain, a walk of 20 steps takes about 3.3 ms. `reach` of 6,817 cells, a limit of 50 steps out, takes about 100 ms. It is a preview, not an action, runs once for each drag, and in the browser for most viewers. Walls are indexed for `reach`, by 64 buckets at most for each
* With 201 lights, `ambient = 0`, 11 seats and 8 senses, no two with the same walls, an action of a walk of 50 steps, with sight and memory for all, takes 33 ms. `can_see` of all 201 entities takes 1.5 ms, and the map for a player 1.6 ms. Making that world, with every line worked out, takes 190 ms

`crates/charming-rpg-storage/tests/fight_speed.rs` plays 15 turns of a fight in a fifth edition game's crypt, with five seats each asking for their page after every action and turn's end, in a release build. Measured on 2026-12-06, the best of three, before and after pages were kept (see Pages kept in docs/engine/ticks.md) and an `Eval` worked out each entity's layers once:

| | Before | Pages kept | And layers once |
| --- | --- | --- | --- |
| The fight | 1,006 ms | 535 ms | 493 ms |
| The acting seat choosing | 27 ms | 2.1 ms | 2.0 ms |
| 150 refreshes: actions | 255 ms | 187 ms | 169 ms |
| sheets | 282 ms | 66 ms | 62 ms |
| maps | 22 ms | 14 ms | 13 ms |
| turn order lines | 186 ms | 68 ms | 67 ms |
| The GM's lines and badges | 74 ms | 29 ms | 27 ms |

A seat's actions are kept least, as choosing targets reads every entity. Finding an entity by its key takes 34 ns, where it took 14, as it notes what it read

## Not built on maps

None of these is built:

* **A picture for a token from content**, so every goblin a game defines has its own. A portrait, one of the world's pictures set on an entity by its player or the GM, is built, and drawn in its token's circle (see Assets in a world in docs/server/api-server.md); a definition cannot give one, so a creature with none is its letters. `token` can gain `image` with no other change
* Facing arcs drawn on the page, and rotating with the mouse. `face` works in actions
* **A position in three axes**, a route search through the air, and walls with a height of their own (a wall which a flyer goes over, a ceiling). Height is a number on a token (see Height), which `distance` counts and the page draws; each floor of a building is still a map. See Movement: what is left in BACKLOG.md
* Search on measured maps. Players click corners
* **A map on a map**, and parties as entities on a map. A town on a world map is an entity with a rule or `EXITS` leading to the town's own map (a site on a map leads to another, and a party travels together, see Sites and Walking together; nothing draws one map inside another, see What MVP 61 left in BACKLOG.md)
* Cover (Targeting in docs/features/combat.md), though `can_see` from each cell gives content what it needs
* Durations on light, so a torch running down is a rule
* Senses which are not about a line and a range, e.g. hearing round corners, or smell by the wind. A sense stopped by nothing comes close
* Illusions, and a layer's picture changing with time or by the rules. A rule can only read and change attributes, which `visible` can read
* Different walls, terrain or regions on different layers
* Map assets from Content Packs, and tile sets in a library (see What MVP 53 left in BACKLOG.md)
* Reminders away from a map, e.g. at a time or for an attribute. Watchers can do these in content
* A trigger playing a sound or showing a layer
* Weather and animated scenery
* Assets in content, mixing sound, and the rest of Assets in docs/features/assets.md (see What MVP 52 left in BACKLOG.md)
* Player vision shared by a Controller change, Minions, and deputies' views
* Notes as pins on a map. Drawings with text cover part of this
* Map pictures in the terminal
