# Painting maps

A map is drawn from **tile sets**: pictures of grounds, such as flagstones, grass or mud, painted on its cells, and pictures of walls, such as stone or timber, drawn along them. They are only how the map looks. No rule, route or sense reads them: a pool painted as water is not deep, and mud painted in a pen does not slow anyone. What the game plays by is the map's terrain, walls, doors and regions, so paint both: the terrain for the rules, the ground for the eye.

This guide is for the GM, in a world or a test world, with the map's own tools (see [The map and its tools](help/gm#the-map-and-its-tools) in the GM's guide), and for a designer writing a map in the workshop.

## Choosing the tile sets

Open **Maps**, choose the map, and in its settings tick the **Tile sets** it draws from, e.g. Dungeon and Buildings for a crypt, Swamp and Plains for a fen. For a region of hexes miles across, choose Overland: its grounds are drawn as the land looks from high above, fields, woods, hills and fen, where the others are drawn a few feet at a time and read as a lawn or a gravel path at that scale. A map draws only from the sets it names.

* **Draw lower** orders them. The first set's grounds are drawn lowest, so a ground of a later set laid over one of an earlier set covers it.
* **Base ground** is under every cell painted with none: the floor of a crypt, the grass of a field. Set it first, and paint only what differs.
* **Walls' look** is how a wall is drawn which names no look of its own: Stone or Timber from Buildings, Hewn rock from Dungeon, Stake fence or Dry-stone wall from Plains, Reed and wattle from Swamp. A wall with no look at all is a plain dark line.

Press **Save** for the settings to take: the sets' grounds are offered by the Land tool only once they are saved.

## Painting grounds

Choose **Land**, then **Ground**, and choose one by its label, beside a little of its picture. **Paint with**:

* **Brush**: drag over the cells to paint.
* **Box**: drag a rectangle, and every cell in it is painted. On a hex map, those whose middles fall in it.
* **Fill**: one click paints every cell joined to it which looks as it does, stopping at walls, at doors and at the map's edge, as a paint bucket does. A room is one click.

**Rub out** takes a ground off, and the base ground shows again. **Undo** (or `Ctrl+Z`) takes back your last edit, a whole Box or Fill at once.

The edge between two grounds is drawn soft and a little uneven, the same for everyone, so a field fades into mud rather than stopping at a line. It never runs through a wall: each side of a wall keeps its own ground.

## Walls with a look

Choose **Walls**, then its **Look**: one of the walls of the map's sets, or "as the map's walls are". A wall is drawn as a strip of its picture along its length, as thick as the set says. Draw a building's walls in timber, a precinct in stone, so the map reads as the place it is.

## Square and hex maps

Grounds are painted the same way on both. A ground's picture is laid across the whole map, not one to a cell, so it looks the same whether the cells are squares or hexes, flat or pointy.

* **Walls on a hex map** run along the sides of cells: a click adds the side of the cell nearest it.
* **Box on a hex map** paints the hexes whose middles fall inside it.
* **A ground with a pattern of slabs**, such as flagstones, does not line up with hexes, as it does not with squares: it is a floor, not the grid.

## Painting well

* **Start with the base ground and Fill**: the floor everywhere, then a room at a time with Fill, then the details with the Brush.
* **Paint what is there, and what it is like**: rushes where people sleep, rubble fallen in the corners, mud at a doorway to the outside. A map which says something about the place helps the table picture it.
* **Keep a secret secret**: a trap hidden under the floor is painted as the floor round it, so the ground gives nothing away. Its region, and the trigger which sets it off, are yours alone (see [Triggers](help/gm#triggers) in the GM's guide).
* **Terrain and ground together**: painting **Terrain** "difficult" marks what costs more to cross; painting a ground of reeds or mud over the same cells shows it. A terrain can have a ground of its own, drawn where no ground is painted.
* **Check as a player**: **See as** in the map's heading shows the map as one character sees it, fog and all.

## In a design

In the workshop, **Draw the maps** makes a test world of the design, to paint with these same tools; **Back to the design** takes what you painted back into the design's map (see [Places and maps](help/workshop#places-and-maps) in the workshop's guide). If you leave without it, e.g. by closing the tab, nothing is lost: the design offers it back as it opens, "Maps drawn in … were not taken", with **Take them**. Painted there, the map is written as text, which you can also write yourself, in the `map` block:

```hcl
map "crypt" {
  grid      = "square"
  columns   = 16
  rows      = 10
  tilesets  = ["dungeon", "buildings"]   # the sets, lowest first
  base      = "flagstone"                # under every cell painted with none
  wall_look = "stone"                    # walls which name no look

  ground "rubble" {
    cells = [point(0, 0), point(1, 0), point(15, 9)]
  }
  ground "rushes" {
    cells = [rect(point(0, 0), point(2, 4))]
  }

  wall {
    points = [point(9, 0), point(9, 3)]
    look   = "timber"                    # this wall's own look
  }

  terrain "difficult" {
    ground = "mud"                       # drawn where no ground is painted
    cells  = [rect(point(3, 5), point(6, 8))]
  }
}
```

**Check** names a ground, a base or a look which none of the map's sets has, and suggests the nearest.

## What the sets do not have yet

The sets have grounds and walls, but not yet one thing in one place, such as **stairs**, **a hearth** or **an altar**, nor a ground turned to run one way, such as a **boardwalk** along a bending causeway. Paint the nearest ground there is meanwhile, plain floor for a stair, and say what it is in the place's description or a note on the map. Which sets a server offers is its operator's to choose, as its game systems are.
