# A study: tile sets for maps

**Status: a study, with a prototype of how maps would be drawn, and ten tile sets made for it in `content/tilesets/`. Tile sets in docs/dsl/maps.md is built from its recommendations 2 to 4.** It asks whether a map can be drawn from tiles of standard wilderness, dungeon and town ground, where those tiles should come from (a Creative Commons set, or made with ComfyUI), and how a tile set would be kept: a group of pictures in the asset library, packaged, with a licence attached.

Date: 2026-11-24, on `trunk`.

**The answer: yes, and generate them, mostly.** No Creative Commons set has a painted, top-down look at battle-map size which Charming could ship, so the set Charming ships should be made with MOSS Image on the local ComfyUI, as the card art is, from prompts and seeds kept in the tree. A seamless ground takes one pass and under a minute and a half, with two small ComfyUI nodes which roll the picture at each step. Nine sets are made that way, in `content/tilesets/`: plains, forest, jungle, desert, volcanic, shoreline, swamp, arctic and dungeon, 49 grounds, CC0. Each ground weak at first was fixed by saying in its prompt what matters at a battle map's scale: its colour beside its neighbours, its size, and what must not repeat. A local vision model throws out what is plainly wrong, but does not choose well, so a person chooses from a contact sheet. A tile set is a new kind of asset: a folder, or a `.zip` of one, with a `tileset.charmrpg` naming its pictures and its licence, kept in a library as one asset whose pictures are files in the file store. The page draws each kind of ground as a fill in map space, across cells rather than one picture to a cell, so the same set works on square, hex and measured maps, with edges blended by the page, not drawn as transition tiles.

# What is there now

* **A map's ground is plain.** The page fills each cell with `--map-ground`, then each terrain's cells in its `color` at 45% opacity (`drawTerrain` in `crates/charming-rpg-server/web/map.js`). Anything better is a picture on a layer: one image for the whole map, uploaded or from an asset, cut into tiles of 2 cells a side for fog (see Pictures on layers in docs/server/api-server.md)
* **"Tiles" already means something else.** In SERVER.md a tile is a piece of a layer's picture sent under fog. This study calls the new things **tile sets**, and their pictures **grounds**, to keep the two apart
* **Terrain is a name with no meaning.** `terrain "difficult"` on cells is read by rules (`terrain_at`, a path's `cost`) and drawn as a colour. A name stands for rules, not looks: in a fifth edition scenario's fen, `difficult` covers "Mud, reeds and graves" (a game system published apart), three looks under one rule
* **ENGINE.md excludes tile sets**: "Tile sets, and map assets from Content Packs. Backgrounds are single images" (Not built, under Maps)
* **Assets are single files** (see Assets in a world in docs/server/api-server.md): a picture or a sound, with a label, description, licence and credit, kept once by its SHA-256 in the file store. Assets in docs/features/assets.md has tags, scopes and Content Packs, but no group of assets
* **A hardened `.zip` reader exists**, for uploading a design (`crates/charming-rpg-server/src/zip.rs`), with limits on files and bytes checked as it inflates

# Where the pictures come from

## Creative Commons sets

The sets were looked for on OpenGameArt, Kenney, ambientCG, Poly Haven, the Liberated Pixel Cup, Battle for Wesnoth and the battle-map makers. Charming's code is MIT and its content CC BY 4.0, so what it ships must allow the raw files to be passed on in a repository and an image: CC0 or CC BY, and CC BY-SA only knowingly. OpenGameArt refused automated fetches, so its licences below are from search results, and need checking on each page before use.

| Set | Licence | Look | Size | Grids | Edges between grounds | Covers |
|---|---|---|---|---|---|---|
| [ambientCG](https://ambientcg.com) | CC0 ([licence](https://docs.ambientcg.com/license/)) | photographed textures, seamless | 1K to 8K | any, as fills | none | grass, ground, gravel, rock, sand, snow, mud, paving; no water |
| [Poly Haven](https://polyhaven.com/textures) | CC0 ([licence](https://polyhaven.com/license)) | photographed textures, seamless | 1K to 8K | any, as fills | none | rock, cliff, ground, grass, sand |
| [Kenney](https://kenney.nl/assets) Roguelike RPG, Tiny Dungeon | CC0 | pixel art, top-down | 16 px | square | none | town, dungeon, some wilderness |
| OpenGameArt 16x16 Overworld, Happyland | CC0 (unchecked) | pixel art | 16 and 32 px | square | some | grass, trees, rivers, sea |
| [Liberated Pixel Cup](https://opengameart.org/content/liberated-pixel-cup-base-assets-sprites-map-tiles) | CC BY-SA 3.0 and GPL 3.0 (unchecked) | pixel art, top-down | 32 px | square | yes, RPG Maker style | the widest: grass to lava, dungeon floors and walls |
| [Wesnoth](https://wiki.wesnoth.org/Wesnoth:Copyrights) terrain | GPL 2 or later, or CC BY-SA 4.0, by file | painted, a little three-quarter | 72 px | hex only | yes, many | most wilderness and caves |
| Forgotten Adventures, Tom Cartos, 2-Minute Tabletop, Hex Kit | may not be passed on | painted battle maps | various | various | some | not to ship |

What this says:

* **Nothing free has the painted battle-map look.** The sets which do are commercial, and forbid passing on their files. Wesnoth's is painted but hex only, a little three-quarter, and share-alike file by file
* **Photographed textures are free and good**, but are photographs: rock and gravel look real, and sit oddly beside painted tokens and the page's parchment. There is no water, and no swamp worth having
* **Pixel art is free and complete** (LPC), but share-alike, and 16 or 32 pixels to a cell, which is chunky at a battle map's 100 or more
* **A user may bring any of them**, as a tile set of their own with its licence attached (see A tile set as an asset). What Charming ships is the question here

## Made with ComfyUI

The test: twelve grounds, nine of the wilderness and three of a dungeon, each made by `tiles.py` (kept with this study's prototype, below) from a subject, a shared style and a seed, with MOSS Image on the local ComfyUI, as `scripts/card-art.py` makes card art.

**Making a picture tile.** A picture as made does not repeat cleanly: its left edge does not meet its right. The prototype makes it seamless in a second pass:

1. Make the picture, 1024 pixels a side, from the subject and the style: "seen straight down from directly above, orthographic, flat even daylight, a hand-painted tabletop battle map texture, fills the whole frame edge to edge, uniform density …"
2. Roll it by half its width and half its height, so its four edges meet in a cross through the middle, and its new edges are its old, continuous middle
3. Paint the cross again: encode the rolled picture, mask a band an eighth of the picture wide each side of the cross, with soft edges, and sample again at a denoise of 0.8; then put the new band back over the rolled picture through the same mask

The result repeats with no seam. Measured as the mean step in colour across the wrap, over the mean step between neighbouring pixels inside the picture, a picture as made scores 1.48 for grass, and the tile 1.04: the wrap is as smooth as anywhere else in the picture.

Each ground took about 155 seconds for both passes, on the AMD GPU (ROCm) the card art is made on: twelve in half an hour. Every one repeats cleanly at its edges, by the measure (0.85 to 1.18) but for the flagstones (1.34).

![The wilderness grounds, each repeated 2 by 2](design/tiles-grounds-wild.webp)

![Snow and the dungeon's grounds, each repeated 2 by 2](design/tiles-grounds-deeps.webp)

| Ground | Wrap | What the eye says |
|---|---|---|
| grass | 1.04 | Good. Clover patches repeat like wallpaper across a field |
| forest | 1.18 | Good, but too small: a dozen crowns across, so a tree is a third of a cell at a span of 4 |
| shallows | 0.93 | **The second pass shows**: the cross painted again is pebbles and sand, the rest water, so the ground is a plaid of stripes. The measure cannot see this, as the edges do meet |
| deep | 0.93 | Good |
| dirt | 1.04 | Cart ruts run one way, so it is a road, not a ground. Roads want a line, not a fill |
| sand | 1.03 | Good |
| rock | 0.99 | Good |
| swamp | 0.85 | Good to look at; its patches of moss are big, so they repeat plainly. Wants a longer span or variants |
| snow | 1.10 | Good, nearly plain |
| flagstone | 1.34 | **Failed**: hundreds of slabs, an inch or so each at battle-map size, reading as concrete. Regular things, as dice in the card art, are where the model is weakest |
| cave | 1.07 | Good up close; one crack across it repeats plainly every 4 cells |
| rubble | 1.08 | Good |

So **eight of twelve were usable from one seed**, and the other four failed in ways a person sees at once: two of scale and repetition (forest, swamp, cave too), one of the method (shallows), one of the subject (flagstones). What would fix each:

* **Scale**: say how many things fill the picture in the prompt, and set `span` for each ground (see Repeats)
* **The second pass showing**: a narrower band, a lower denoise, or rolling by a third and painting twice. A ground whose look changes across it, as shallows do, needs the narrowest
* **Regular grounds** (flagstones, cobbles, planks, tiled floors): make them by another means, a pattern drawn by a script, or an ambientCG paving texture under its CC0, in the same set, with its own licence on that ground (see The package). Or generate a single slab at a time, which the model can do, and lay them by script

**Judged by a vision model.** A local `qwen3-vl:30b-a3b-instruct`, in Ollama, was shown each ground repeated 2 by 2, with its subject and the size it should cover, and asked for marks out of 10 for being seen from above, matching its subject, being clean (no text, border, people or buildings), seams, repetition and scale, and its problems in a sentence (`grade.py`). About 12 seconds a ground. What it showed:

* **It catches what is plainly wrong.** The page's backdrop, a landscape with a horizon, given as grass, had 0 for being seen from above and 0 for scale, "includes a horizon and perspective"
* **It cannot see a seam.** The grass as first made, with its seam plain to see when repeated, had 10 for seams, as the tile did. The measure of the wrap stays the judge of that
* **Its marks are kind**, 7 to 10 for every ground made, the four failures included: the shallows' plaid, the flagstones as concrete, the cave's repeating crack and the dirt's ruts all had 9 for matching their subject and 9 for repetition. They sort the plainly wrong from the rest, and nothing finer
* **Its sentences are hit and miss**: unasked, it said the forest's crowns were "more like 10-15 feet in diameter rather than the intended 15-30 feet", which is what the eye saw; but it called the flagstones "about 3-4 feet wide", when they are a few inches

So making a set can run on its own as far as a short list: several seeds for each ground; those whose wrap measures above 1.1 made again; those the model marks below 7 for being seen from above or clean thrown out. Choosing among the rest stays with a person, from a contact sheet such as the ones below (`sheet.py`). The model shown two at once and asked which is better, or asked about one fault at a time ("is there a straight band across this picture?"), may do better, and was not tried.

**Licences.** MOSS Image's weights are Apache-2.0 ([OpenMOSS-Team/MOSS-Image-SFT](https://huggingface.co/OpenMOSS-Team/MOSS-Image-SFT)), which says nothing of what is made with them, as is its text encoder, Qwen3.5-9B. Its decoder is FLUX.2's small decoder, Apache-2.0 ([black-forest-labs/FLUX.2-small-decoder](https://huggingface.co/black-forest-labs/FLUX.2-small-decoder)); the licence of the full `flux2-vae` the workflow loads was not confirmed. Pictures made by a model may carry no copyright at all in some countries, so the honest licence for Charming's set is **CC0**, with a credit saying how it was made, as `content/systems/Kinetic Campus/art/README.md` does for the cards. The prompts name no artist, set or game, as the card art's do.

## The second round: six sets, in one pass

The first round's failures came from two places: the method (the second pass showing, in the shallows) and the prompts (scale, ruts, a crack, slabs). The second round changed both, and made six sets: plains, forest, desert, volcanic, shoreline and dungeon, 31 grounds from 70 pictures. They are in `content/tilesets/`, each with its `tileset.charmrpg` in the form below (see A tile set as an asset), its prompts and seeds in `art/prompts.json`, and the seeds chosen. Charming does not read them yet.

**Seamless in one pass.** Two ComfyUI nodes, `scripts/comfyui/seamless_roll.py`, replace the second pass:

* **`RollingSeamless`** wraps the model, so at each step of sampling the latent is rolled by an offset worked out from the step's timestep, denoised, and rolled back. The edge where the picture wraps is somewhere inside it at every step, so the model heals it as it heals any other part, and the picture comes out periodic. The offset comes from a hash of the timestep, so the same seed gives the same picture
* **`VAEDecodeCircular`** decodes the latent padded with 8 latent pixels of itself on every side, and cuts the padding off, so the decoder sees across the wrap too

Every one of the 70 came out seamless, its wrap between 0.70 and 1.12, in about 80 seconds, half the two passes' time, and with nothing painted twice to show. `scripts/tile-art.py` makes a set's candidates, measures and grades each, draws a contact sheet, and writes the seeds kept as WebP.

**Patchiness, measured.** The shallows' sandbar and the cave's crack were one big feature, which repeats as stripes when tiled. `patchy` measures it: the spread of the brightness of 4 by 4 blocks over the spread of the pixels'. Even grounds are 0.02 to 0.10; the shallows with a sandbar 0.44 in a trial, and the cave floors 0.24 to 0.40, the only ground every seed of which shows a repeat. Above about 0.2 is worth a look. The vision model again passed all 70, with 8 to 10 for being seen from above and clean, and called the seamless shallows the best of all.

**What the prompts changed**: every feature "evenly spread across the whole picture, no large shapes"; how many things across ("about seven slabs across", "about five large round tree crowns"); and what not to show ("no tracks, no ruts", "no sandbars", "no large cracks").

![The ten sets, each ground's first picture, drawn by `overview.py`](design/tiles-sets.webp)

| Failed in the first round | In the second |
|---|---|
| Shallows, a plaid from the second pass | Fixed: even turquoise water, by the one pass and "even depth … no sandbars" |
| Flagstones, as concrete | Fixed: slabs about 3 feet long in a running bond, two of four seeds good. The other two were a square grid, which would be confused with the map's, and small setts |
| Dirt, cart ruts | Fixed: bare earth, "no tracks, no ruts, no lines", three of three good |
| Cave floor, a repeating crack | Fixed in a third round (below): plain stone and grit, "no boulders, no ridges, no cracks", patchiness 0.08 to 0.11, four of four with no repeat. It is plain, close to bare earth |
| Forest, crowns too small | Fixed: four or five crowns across, at a span of 12 a crown is about 20 feet |

**A third round** took the six grounds still weak after the second, with a colour, a shape or a contrast in each prompt, and four seeds each, 24 pictures in 33 minutes:

| Weak after the second round | What the prompt asked | Now |
|---|---|---|
| Cave floor, a ridge repeating | "flat grey-brown stone … grit spread evenly … no boulders, no ridges, no cracks" | No repeat; plain |
| Basalt, nearly black | "the flat hexagonal tops of the columns … thin pale grey joints, clearly lit" | Mid-grey column tops, at a span of 10 |
| Cooled lava, nearly black | "black with a glassy silvery-blue sheen on its coiled folds, brightly lit" | Black ropes with a blue sheen; the blue is stronger than asked, and fantastical, but it is its own ground |
| Scorched ground, nearly black | "scorched brown earth with burnt grass stubble, patches of pale grey ash" | Brown, with ash and a few embers |
| Desert pavement, a pitted surface | "small rounded pebbles in dark brown, black and rust red … every pebble clearly visible" | Pebbles |
| Leaf litter, saturated orange | "muted browns, ochre and dull olive green … not bright orange" | Muted, and apart from the pine needles |

So **the lesson of the second and third rounds**: a ground is weak when its prompt leaves the model to choose what matters at a battle map's scale, its colour beside its neighbours, its size, or what must not repeat. Saying it fixed every one at the first try, in four seeds. A set is best seen as a whole, side by side, before its grounds are chosen: the volcanic set's grounds were each good alone, and one black together.

**Drawn as maps**, by `maps.py` from the sets as they are, at 48 pixels a cell, blended, and in the dungeon never across a wall:

![A coast: sea, shallows, wet sand, beach, rock pools, shingle, grass, a path and the forest's edge](design/tiles-map-coast.webp)

![Badlands: dunes, sandstone, hardpan, scrub, ash, scorched ground, basalt, and a river of lava in cooled lava](design/tiles-map-badlands.webp)

![A forest floor: pine needles, leaf litter, moss, ferns and a path](design/tiles-map-woods.webp)

![The dungeon again, with the new flagstones and cave floor, blended inside the walls and out apart](design/tiles-map-dungeon.webp)

The coast reads as a place at a glance. In the dungeon, blending stopped at the walls leaves no wisps across them. In the badlands, after the third round, ash, scorched ground, cooled lava, basalt and the lava river are each plain to see; after the second, the black grounds around the river were one.

**A seventh set, swamp**, was made after, with the third round's lesson in every prompt from the start: murky water "dark olive green and brown", duckweed "bright green", lily pads on "dark swamp water", reeds "green and tan", mud "glossy dark brown", and peat "reddish-brown sphagnum moss with low tufts of pale dry grass". All six grounds were good from four seeds each, 24 pictures in 33 minutes, with no round after. What was left out: two duckweeds whose dark gaps came in clusters that repeat, and reeds whose blades ran in stripes.

![A swamp: peat and mud round murky water, with reeds, lily pads and duckweed, and grass beyond](design/tiles-map-swamp.webp)

**Arctic and jungle** came next, the same way, 48 pictures in 65 minutes. Ten of the twelve grounds were good from the first four seeds. Two were not, and each took two more tries of four:

* **Icy water** came out as round white dots in rows, snowballs more than ice. Asked for "flat plates … with sharp straight edges", it came out half ice, pack ice rather than sea. Asked for "mostly open … water", floes "covering only a quarter of it", "of many sizes", it was right
* **The jungle river**, "opaque muddy tan-brown … small even ripples", came out a flat tan, which on the map read as a dirt road. Asked to be "darker than the red clay banks", it painted the banks, a strip of red earth down the middle which repeats plainly (`patchy` 0.23 to 0.43). Asked for "open river water only, filling the whole picture edge to edge … no banks, no land", with streaks of current, it read as water

So naming a neighbour in a prompt can bring the neighbour into the picture; say what the ground is, and what it is not. Left out besides: tundra whose patches of snow fell in a grid, and a canopy of crowns too small for the scale asked.

![Arctic: icy water, ice and slush along the shore, and snow with tundra and frozen rock](design/tiles-map-arctic.webp)

![A jungle: a river through broadleaf and canopy, a clearing of leaf floor and laterite, and an old mossy stone floor](design/tiles-map-jungle.webp)

**Buildings** came last: a town's grounds, and the first walls. Nine grounds, four floors (floorboards, a herringbone brick floor, marble, and earth strewn with rushes), four roofs (thatch, slate, clay tiles and wooden shingles) and cobbles for the street; and two walls, rubble stone and dark timber, made as grounds are, their pictures under `walls` in `prompts.json`. 44 pictures in an hour, and four more for marble:

* **Eight of the nine grounds were good from the first four seeds.** Each prompt said how many things across ("about twenty-five cobbles", "about fourteen columns" of tiles) and which way rows run, as roofs and floorboards have a direction and are not turned. What was left out: square setts among the cobbles, which would be taken for the map's grid; a floor of boards lighter at one side (`patchy` 0.57); rushes in clumps; tiles in wavy columns; and slates and shingles too fine to read, or with a seam (wrap 1.3 to 1.6)
* **Marble** came out nearly white, its joints too faint to see, one seed a grid of squares. Asked for "white and pale grey … dark grey veins … clearly visible dark grey joints", it was right, though its slabs are larger than asked, so its span is 3
* **A roof is drawn as a fill**, as any ground is: the surface of its tiles or thatch over the building's cells, with no ridge, hips or eaves. On the map it reads as a roof, as its courses run across and the walls bound it, but a gabled roof's two slopes would need a picture of its own or the page to draw a ridge, as it draws doors
* **A wall's picture** is drawn as a stroke filled with its pattern, at its `width`, with a dark edge so it reads against a pale floor. A wall's picture needs its own `span`, as the size of its stones is not the width of the wall, so the form below has one. Walls with no direction suit any line: rubble stone does; timber's grain runs across a wall drawn up the map, which at a fifth of a cell does not show

![A village: a cobbled street, a tavern and its kitchen, a temple and a cottage cut away to their floors, and houses roofed with thatch, slate, clay tiles and shingles](design/tiles-map-village.webp)

**Size**: the second and third rounds' 41 pictures kept are 7.3 MB in WebP at quality 75, which looks the same as the PNG; at 85 they were 10.8 MB.

# How a map is drawn from a tile set

## Grounds are fills, not stamps

**Each ground is drawn as a fill across the map, in map space**, clipped to the cells which have it: the canvas's `createPattern`, its picture spanning a few cells (`span`, 4 by default), filled through the outline of all those cells at once. A cell is never one picture:

* **Any grid**: a hex is filled as a square is, and a measured map's areas too. A set of square tiles a cell each would need another set for hexes, and does nothing for open ground
* **No seams between cells**: neighbouring cells of grass are one continuous picture, so only the repeat every few cells can show, and a longer span shows it less
* **Cheap**: one fill for each ground on the map, not one for each cell. The ground canvas is drawn again only when the map's ground changes, as it is now

## Edges between grounds

Where grass meets sand, a hard edge along the cells is crude. A set could carry transition pictures for each pair, as LPC and Wesnoth do: 47 for each pair on a square grid in a blob set, another set for hexes, and the number grows with each ground. Instead, **the page blends**: grounds are drawn lowest first, by the set's `order`, and each is laid over those below through a mask of its cells, blurred and pushed about by a fixed noise, so the edge wanders a little inside the neighbouring cells. A cell stays the ground it is at its middle. The prototype's `demo.py` draws both, hard and blended, on a map of 20 by 14 cells at 64 pixels a cell, with the grounds above, untouched:

![A wilderness map, its edges hard](design/tiles-wild-hard.webp)

![The same map, its edges blended](design/tiles-wild-blended.webp)

What drawing it taught:

* **A ground lies under every ground drawn over it**, not only on its own cells, or an edge pulled back by the noise shows nothing beneath. So deep water fills the whole map, shallows all but the deep, and so on up
* **Noise only near an edge**: noise across the whole mask left specks of water in the middle of fields. It is weighted to nothing a cell from any edge
* **Blending stops at walls.** On the dungeon map, flagstone wisps crossed the room's walls into the cave beyond. A wall is a hard edge for the mask

![A dungeon map: flagstones in rooms, rubble, a cave floor, and walls as lines](design/tiles-dungeon.webp)

The dungeon also shows the two failed grounds: flagstones reading as concrete, and the cave floor's crack repeating every 4 cells.

* `CanvasRenderingContext2D.filter` (for the blur) came to Safari only in 18; without it the page can blur the mask by drawing it small and large again, which every browser does
* **It is presentation alone**, so floating point and the browser's own blur are allowed (see Stable maths in AGENTS.md). The noise is seeded from the map's id, so every viewer sees the same edges, which matters only to a GM and player comparing screens

## Repeats

A picture repeated every four cells shows its pattern across a field: in the prototype, a clover patch repeats like wallpaper. Each answer costs little:

* **Variants**: two or three pictures of a ground, each patch of a few spans taking one by a hash of where it is, the same every time. Two seamless pictures do not meet each other seamlessly, so the patches are laid as grounds are, each over the last with its edge blended, not cut along cell lines
* **Turning**: a ground with no light from one side and no direction (grass, moss, ash, but not rubble or shingle, whose stones are lit from the top left, nor dunes or flagstones) may be turned and mirrored by the same hash, eight looks from one picture, in blended patches as variants are. A ground's `turn` says whether it may
* **Span**: a picture of 1024 pixels over 6 cells, rather than 4, at 128 pixels a cell when zoomed in

**Span is also scale.** Each ground has a size in the world: a tree's crown is three to six cells of five feet, a flagstone a cell or less. The model chooses its own scale from the prompt: the first forest had a dozen crowns across the picture, so at a span of 4 a tree is a third of a cell. A ground's `span` is chosen for its scale when the set is made, and its prompt says how many things fill the picture, e.g. "about six tree crowns across".

## Walls, doors and the rest

* **Walls are lines** in Charming, on cell edges, not cells, so a dungeon set's wall tiles do not fit. A set's `wall` is a picture drawn along a wall's line, as a thick stroke filled with the pattern, `width` a fraction of a cell. A wall which stops only `move`, a fence, may name another
* **Doors** stay as they are, barriers drawn by the page
* **Not in a first tile set**: roads and rivers as pictures along a line, cliffs and elevation, stamps (a tree, a boulder, a barrel; a scenery entity with a portrait does this, since MVP52), and moving water

# What is painted

**A ground is painted on a map apart from its terrain**, because a rule's terrain is not a look: `difficult` in the fen is mud, reeds and graves. So:

```hcl
map "fen" {
  grid    = "square"
  tileset = "wilds"            # optional; a set the scenario or system has
  ground  = "grass"            # optional; the ground of every cell painted with none

  paint "swamp" {              # a ground of the set, any number
    cells = [point(0, 0), point(1, 0)]   # or `area`
  }

  terrain "difficult" {
    label = "Mud, reeds and graves"
    color = "#4f5d3a"          # still used where no set is
    paint = "swamp"            # optional; a ground for its cells where none is painted
    cells = [...]
  }
}
```

* **`paint` is presentation**, as a layer is: no rule reads it, and a game plays the same with it removed. It is a GM edit on the Timeline, as painting terrain is, so it is undone as any edit is
* **`terrain`'s `paint`** saves painting twice where a terrain has one look. The Land tool paints a ground, a terrain, or both at once, each a brush of its own
* **What a player is sent** of the grounds is what is sent of terrain: those of the cells they know. The pictures themselves hide nothing (a picture of grass says nothing of where grass is), so a set's pictures are served whole to anyone shown a map with it, unlike a layer's picture
* **`tileset`** on a map, or as a default on a scenario or game system, and changed by the GM in the Maps dialog's settings. A world's maps can use a set from the GM's library

# A tile set as an asset

## The package

A tile set is a folder, as a theme is: shared in `content/tilesets/<name>`, a game system's or scenario's own in its `tilesets` folder, or uploaded as a `.zip` of the folder.

```
wilds/
  tileset.charmrpg
  LICENCE.txt          # the licence's text, needed for CC BY and the like
  grass.webp  grass_2.webp  forest.webp  shallows.webp  ...
```

```hcl
tileset "wilds" {
  label   = "Painted wilds"
  licence = "CC0-1.0"                     # an SPDX identifier
  credit  = "Made for Charming with MOSS Image"
  source  = "https://example.org/wilds"   # optional; where it came from

  ground "deep" {
    label = "Deep water"
    image = ["deep.webp", "deep_2.webp"]  # one or more, the variants
    span  = 4                             # optional; cells a picture covers
    turn  = true                          # optional; may be turned and mirrored
    color = "#1d3f4a"                     # for the minimap, and where pictures are off
  }
  ground "grass" {
    image = ["grass.webp", "grass_2.webp"]
    turn  = true
  }
  ground "cobbles" {
    image   = ["cobbles.webp"]
    licence = "CC0-1.0"                   # optional; a ground of another source
    credit  = "Cobblestone 012, ambientCG"
  }

  order = ["deep", "shallows", "sand", "grass", "forest"]  # lowest first

  wall "stone" {
    image = "wall.webp"
    width = 0.25                          # a fraction of a cell
    span  = 2                             # optional; cells a picture covers
  }
}
```

`charming-rpg check` holds a set to its form, as it does a theme: each picture is one of the folder's, WebP, PNG or JPEG, square, within the limits of an asset; a `ground` named in `order` exists, and every ground is in it; `licence` is given, on the set or on every ground; and a picture which does not repeat cleanly, by the measure above, is a warning with its score. The shapes declare `tileset` for the workshop, as the Language limits ask of a new concept.

## In a library

* **One asset of a new kind, `tileset`**, beside pictures and sounds: a card with its pictures side by side, its label, licence and credit. Its pictures are files in the file store, kept once by their hash, as any asset's are; `tileset.charmrpg` is kept as text with the asset
* **Added** by uploading its `.zip`, read by `zip.rs` with limits of its own (at most 128 pictures and 64 MB), each picture checked and made smaller as any picture is, the whole refused with every reason if any part is
* **Its licence and credit are the set's**, shown wherever it is chosen, with each ground's own where it has one, and on the map's credits for players. A set's licence is not changed from the page, as it is the author's statement, but a user's own note can be
* **Counted** against a library's limits by what its pictures hold
* **In a world**, a set is one of the world's assets, as a picture is: the world's copy, which a change in the library does not reach. A scenario's sets come with it, as its map pictures do now
* **Downloaded** as the `.zip` it came as, with its licence, so it travels

## Linked sets

Not at first. A link names one file, and a set is many. An address of a `.zip` could be fetched as an upload is, later.

# Cost

| Part | Where | Size |
|---|---|---|
| `tileset` and its `ground`s, `wall`, `order`: loading, checking, shapes | `charming-rpg-dsl` | medium, as a theme was |
| `tileset`, `ground`, `paint` on a map; `paint` on terrain; the `paint` edit | `charming-rpg-dsl`, `charming-rpg-engine` | small: names on cells, as terrain is |
| Sets in the content folder, served to the page | `charming-rpg-server` | small |
| A library's `tileset` assets: a table of their pictures, the upload of a `.zip`, a world's copy | `charming-rpg-storage`, `charming-rpg-server` | medium |
| Drawing grounds, edges, variants and walls | `map.js` | medium |
| The Land tool's brushes, the Maps dialog's set | `map.js` | small |
| Charming's own sets, and `scripts/tile-art.py` | `content/tilesets/`, `scripts/` | done for ten sets, 206 pictures in about four and a half hours of the GPU unattended, and two hours of choosing; a third round of 24 pictures, 33 minutes, for six weak grounds |

# Risks

* **The look is one model's.** Every set Charming ships comes from one model and one style line. Another model, or another user's set, will not match it, which is a matter of taste, not a fault
* **Repeats** show in big fields, more for some grounds than others; variants and turning answer most of it
* **Things which must be regular**, flagstones in rows, show the model's wobble, as dice did in the card art: several seeds, and choosing
* **Size of the image**: the ten sets' 86 pictures, 1024 pixels in WebP at quality 75, are 15.2 MB in `content/`, and so in the Docker image; each set more is 1 to 3 MB, buildings the most, with nine grounds and two walls
* **The prototype's edges are drawn in Python**, not the page; the page's canvas has to do the same within a frame's time on a map of 200 by 200 cells. Drawn once for each change of ground, into the ground canvas, this is not expected to be the cost

# Recommendation

1. **Generate Charming's sets**, CC0, with `scripts/tile-art.py`, its prompts and seeds in each set's folder, so they can be made again: several seeds a ground, the wrap and patchiness measured, the plainly wrong thrown out by the vision model, and the rest chosen by a person. Done for ten sets (see The second round, A seventh set, Arctic and jungle, and Buildings). A regular ground the model cannot make comes from a script or ambientCG, credited on its ground
2. **Make the tile set a declared form** in the language and a kind of asset in the library, with its licence on the set and, where they differ, on each ground, so a user can bring LPC, Wesnoth or ambientCG grounds as a set of their own, credited as their licence asks
3. **Draw grounds as fills in map space**, with edges blended by the page, which serves every grid, not as tiles a cell each
4. **Paint grounds apart from terrain**, with a terrain's `paint` for the common case
5. Leave transition tiles, roads, rivers, stamps and linked sets for later

As an MVP, this would add a Tile sets section to Maps in docs/dsl/maps.md and ENGINE.md, take "Tile sets" out of ENGINE.md's Not built, and add a tile set to an asset's kinds in Assets in a world in docs/server/api-server.md.

## Principles at the Table check

* **Sees at a glance**: a map reads as a place, water from grass from rock, before anyone reads a label
* **Every option to hand**: the GM paints ground with the tools they paint terrain with, and changes a map's set in its settings
* **Never leaves Charming**: a set is brought in as a `.zip`, with its licence, not assembled from files by hand

## Language limits check

A tile set is a new concept with a declared form, `tileset`, which `charming-rpg check` holds content to, and which the shapes declare (Language limits 7). It is presentation alone: no expression reads a ground, so no rule can come to depend on a picture, and the engine stores grounds as names on cells, knowing no game.

# The prototype

In `docs/design/src/tiles/`, writing to `out/` beside it, which git ignores. Each is run with ComfyUI's Python, which has NumPy, Pillow and OpenCV:

* `tiles.py [name ...]`: makes each ground of `subjects.json` (its subject and seed), in two passes, with ComfyUI at `127.0.0.1:8199` as `scripts/card-art.py` expects it, and prints its wrap measure before and after
* `grade.py name ...`: asks `qwen3-vl:30b-a3b-instruct` in Ollama, at `127.0.0.1:11434`, for its marks
* `sheet.py name ...`: a contact sheet, each ground repeated 2 by 2
* `demo.py`: the first round's two maps, hard and blended
* `maps.py`: the second round's maps, and the swamp, arctic and jungle maps, from `content/tilesets/`, run from the top of the tree
* `overview.py`: every set's grounds side by side, `tiles-sets.webp`

The first round's pictures are not kept: they come again from the seeds, though perhaps not to the pixel on another GPU. The second round's are made by `scripts/tile-art.py` (see its header), which needs `scripts/comfyui/seamless_roll.py` copied into ComfyUI's `custom_nodes`; it keeps its candidates in each set's `.art/`, which git and Docker ignore.
