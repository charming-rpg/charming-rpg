# Panels and views

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

Panels use a fixed set of panel kinds, which every concrete UI knows how to show. A view lists the panels it shows, and the entity they show.

| Panel kind | Arguments | Shows |
|---|---|---|
| `attributes` | | The subject's name and description, then all its non-hidden attributes, with Derived Attributes marked as derived |
| `summary` | `title`, `text`, `list` blocks, `above_map` | A heading, some text and labelled lists of entities. With `above_map = true` it is shown over the map, where a client has one, for what a player is deciding now |
| `entity_list` | `title`, `list` blocks | Labelled lists of entities |
| `actions` | `actor` | The actor's Actions, with unavailable ones and their reasons |
| `log` | `limit` | The latest Event Log entries |
| `map` | `map` | A map with what stands on it, in the middle of the page (see The `map` panel in docs/page/maps.md). `null`, or a map with `grid = "none"`, shows nothing. A client which does not know this kind leaves it out, and the terminal lists positions as text |

Any panel or view can say who it is for with `visible` (see Who can see in docs/dsl/entity-types.md).

```hcl
panel "<name>" {
  kind = "<kind>"
  ...
}

view "<name>" {
  label        = "Name"                          # optional; said where views are offered, e.g. a door's Views; its name spoken if none
  subject      = <expression>                    # e.g. player
  subject_type = <entity type>                   # instead of subject: the UI chooses the subject, e.g. "look Rabbit"
  visible      = viewer == subject               # optional; who can see it, besides the GM
  panels       = [<panel>, ...]
}
```

The parts of a view are `panel` blocks, named in a view's `panels` and referred to as `panel.<name>`. A `card` block is refused, with help saying it is now `panel`. A game's own `entity_type "card"` is a type like any other.

A `list` block in a panel has a label, which is shown as the list's heading, and either
* `items = <expression>`, which may be a list, a single value (the one entry, so a slot can be listed directly) or `null` (shown as an empty list), e.g. `items = subject.hand`; or
* a `select { ... }` block (see Selectors in docs/dsl/selectors.md)

A list of entities whose definitions have an `image` is drawn as cards, each with its picture (see Definitions, and Cards and decks on the page in PAGE.md).
