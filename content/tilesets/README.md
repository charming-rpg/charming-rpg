# Tile sets

Grounds for drawing maps: plains, forest, jungle, desert, volcanic, shoreline, swamp, arctic and dungeon; undergrowth, the ground at a mouse's scale; and buildings, the floors, roofs and street of a town. Overland is for a region of hexes miles across: its grounds, grassland, farmland, trails, moorland, hills, mountains, fen, lake, woodland, pine forest, a town and a river, are the land seen from high above, where the others are a few feet of it, which read as a lawn or a gravel path at that scale. Walls are drawn with pictures too: buildings' stone and timber, dungeon's hewn rock, plains' stakes and dry stone, and swamp's reed and wattle. Each set is a folder with a `tileset.charmrpg` naming its grounds, its walls, their pictures and its licence, as proposed in docs/STUDY_TILESETS.md. A map names the sets it draws from, and paints their grounds on its cells (see Tile sets in docs/dsl/maps.md).

Undergrowth is drawn for a mouse, on maps where a cell is an inch. Its grounds are packed earth, rooty soil, leaf litter, moss, pebbles, a puddle, bark, floorboards, linoleum, concrete and straw, and its walls are packed earth, roots, brick and a skirting board. A picture covers a few inches of burrow floor (a `span` of 3 to 8 cells: a pebble the size of a paw, a leaf a few inches long), but a human floor as a mouse sees it is huge: floorboards and linoleum span 16, so a board is nearly two inches wide. Brick spans 8 and the other walls 4. Overland's town is the roofs, gardens and streets of a human town from above (span 3), and its river is broad flowing water with sandbars, no banks, which tiles without stripes, its colour moved half way towards the lake's (span 4). Undergrowth's puddle is shallow water with ripples, drowned leaves and grit, and its moss has its colour moved a quarter of the way towards packed earth, so it sits among the earthy grounds.

Each picture is 1024 pixels a side, WebP, and repeats without a seam, so a ground is drawn as a fill across many cells, not one picture to a cell. Its `span` is how many cells one picture covers, chosen for the size of what it shows. Each ground's picture has a small copy, 256 pixels a side, in the set's `small/`, which the page draws where a picture is small, as in the workshop's pictures of a design's maps.

## How they were made

Every picture is made by `scripts/tile-art.py` from its set's `art/prompts.json`, with MOSS Image on a local ComfyUI, as the card art is (see `content/systems/Kinetic Campus/art/README.md`):

* **Seamless in one pass**: at each step of sampling the picture is rolled by an offset worked out from the step, and rolled back, so the edge where it wraps is healed as any other part is; and it is decoded padded with itself. The two ComfyUI nodes are `scripts/comfyui/seamless_roll.py`
* **Several seeds a ground**, each measured: `wrap`, the step across the wrap against the step inside (near 1 is seamless), and `patchy`, how much its big blocks differ, which shows as a repeat when it is tiled; and graded by a local vision model, which throws out what is plainly not seen from above or not clean
* **Chosen by eye** from a contact sheet, `scripts/tile-art.py sheet`. The seeds kept are each ground's `keep`, so `scripts/tile-art.py keep` writes the same pictures again from the same candidates
* **Matched in colour**, where a ground says `match`: its mean colour is moved part of the way to another ground's as it is kept, its detail untouched. Overland's trails are, towards its grassland, so a road reads as tracks across the same country, marked faintly, not a band of another green

The prompts name no artist, set or game.

## Licence

These pictures are dedicated to the public domain under [CC0 1.0](../../LICENSE-CC0), unlike the rest of `content/`, which is CC BY 4.0. Pictures made by a model may carry no copyright in some countries; CC0 says plainly that nobody needs to ask. MOSS Image is Apache-2.0, which puts no conditions on what is made with it.
