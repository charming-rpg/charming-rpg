# Sheets

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A `sheet` is a game system's declared form of an entity, in pages, which a view shows in place of panels, and a choice process beside its steps. The page draws a fixed set of components, as it does panel kinds, and a theme says how they look. A system which declares no sheet looks as it does with panels.

```hcl
sheet "<name>" {
  subject_type = <entity type>     # what it shows
  theme        = "<theme>"         # optional; a shared theme, or the system's own (see Themes)
  summary      = "${subject.race.name} · ${subject.class.name}"   # optional; one line about the subject, for lists of them

  page "<name>" {                  # each a tab, in order
    label   = "Character"
    when    = <condition>          # optional; the page comes and goes
    visible = <condition>          # optional; who may open it, besides the GM

    column {                       # optional; groups written straight in a page are one column
      width = "narrow"             # narrow, medium or wide. A phone stacks columns in order
      group "<name>" {
        label   = "Abilities"      # optional; the name if it does not say
        help    = "..."            # optional
        layout  = "cards"          # rows (the default), cards, badges, grid or prose
        when    = in_encounter(subject)   # optional
        visible = <condition>      # optional
        scroll  = true             # optional; it keeps its size and scrolls
        compact = true             # optional; a player can switch it to one line an entry
        form    = "card"           # optional; the parts of the sheet's own `card`, `line` or `badge`, before any written here
        # components, and `repeat`, in the order shown
      }
    }
  }

  line { ... }                     # optional; one row, where many are shown (see Forms)
  card { ... }                     # optional; a small box
  badge { ... }                    # optional; on a token: a bar and a few marks
}

view "character_sheet" {
  subject = viewer
  sheet   = <sheet>                # in place of `panels`
}
```

Every component is a block named by its kind, with an optional name for its place in the sheet's paths, and takes `label`, `help`, `when` and `visible`. With no `label` or `help`, a component showing one attribute takes the attribute's `label`, and its `short` and `help`.

* A view naming a `sheet` in place of `panels` keeps its own `visible`. A system which declares no sheet keeps its `attributes` panel, and looks as it did
* Widths, layouts, formats and styles are names from a fixed set, never numbers (see Language limits 7)

| Component | Shows | Its own arguments |
|---|---|---|
| `card` | Its parts in a box of their own | components and `repeat` |
| `stat` | One value, large, with an optional smaller one | `value`, `small`, `format`, `shape`, `source`, `opens` |
| `row` | A label and a value, on one line | `value`, `format`, `mark`, `source`, `opens` |
| `track` | A value of a most | `value`, `max` (optional where `value` is an attribute with a `max`, which it then is), `style` (`bar`, `pips`, `boxes` or `dial`), `back` (when it refills, as text), `bands` (`true`: the GM's screen draws it as a traffic light, in its forms and in the sheet) |
| `chips` | A set or a list, an entry each: an entity, or a definition (`list(definition)`), by its name, with its description as the chip's help | `items`, `source` and `mark` (of `each`), `empty` |
| `text` | Text, which its player can write if it is one attribute with `written_by = "player"` | `value` |
| `list` | Entities in a table | `items`, `group_by`, `column "<name>" { label, value, format }`, `filter "<name>" { label, when }`, `mark`, `source`, `action`, `detail` |
| `abilities` | An entity's abilities with ready and uses (see Abilities in docs/dsl/abilities.md) | `of` (the subject if it does not say), `kind` (an Ability Kind), `empty` (what an empty list says, e.g. how to get some; "None" if it does not say) |
| `figure` | Slots on a picture of the theme | `image`, `slot "<name>" { label, holds, anchor, side, worn }` |
| `actions` | Buttons for actions, and the GM's commands and asks | `action "<name>" { label, action, inputs = { ... } }`, `command "<command>" { label, command, inputs = { ... } }`, `ask "<ask>" { label, ask, inputs = { ... } }` |
| `journal` | The Event Log about an entity, as the viewer may read it | `about`, `limit` |
| `seats` | Who plays which character, and the GM | |
| `preview` | What a command would do, not done | `command`, `rows` |
| `sheet` | Another sheet, one page of it, or one form of it, for an entity | `sheet`, `of` (the subject if it does not say), `page` or `form` (`line` or `card`) |

```hcl
group "abilities" {
  layout = "cards"
  repeat {
    for_each = table.abilities         # a list or a table, or a `select { ... }` block in its place; `each` is the entry
    card {
      label = each.NAME
      stat {
        value  = mod_of(subject, each.KEY)
        format = "signed"
        small  = score_of(subject, each.KEY)
      }
      repeat {
        for_each = [for r in table.skills : r if r.ABILITY == each.KEY]
        row {
          label  = each.SKILL
          value  = skill_bonus(subject, each.SKILL)
          format = "signed"
          mark   = proficient(subject, each.SKILL) ? "trained" : null
          source = skill_source(subject, each.SKILL)
        }
      }
    }
  }
}
```

* **`summary`** is one line saying who or what the subject is. A list of them shows it beside each name: a library shows it beside its characters, so two of one name can be told apart, e.g. "High elf · Rogue 1 · Criminal"
* **`repeat`** goes over a list or a table, as `for` does (a single value is the one entry, and `null` none, as for a `list` and `chips`), or over what a `select` block finds, as a panel's list does (see Selectors in docs/dsl/selectors.md). It takes one or the other, and `charming-rpg check` holds it to that. An example is a fifth edition game's party's treasure on each character's Inventory, `select { from = treasure }`. An inner `repeat` has its own `each`. What it goes over is held to visibility as a value is: over what the viewer may not see, it shows nothing, though its entries' own values read only `each`
* **A value cannot read an attribute by a name worked out in play**, e.g. a score by `each.KEY`: what every expression reads must be found at load time (Language limits 6). Content writes a function instead, as a fifth edition game's `mod_of` does, with a condition for each ability
* **What a sheet reads**: `subject`, the entity shown; `viewer`, who is looking; `drafting`, true while it is a character being made or gaining a level; `draft.left.<budget>`, what remains of a budget then, and `null` otherwise; `draft.advancing`, true while a character is gaining a level (a choice process with `advances`) and finishing has not yet set what it gains, so the sheet beside the steps can say the level it is reaching: it is the level before, `subject.LEVEL`, in a sheet which counts levels so, and in Review, the level reached. It is `false` while a character is made, and `null` outside a draft. In a `repeat`, `list` or `chips`, `each` is the entry
* **`layout`** says how a group's parts sit: `rows`, one under another; `cards` and `badges`, side by side; `grid`, in even columns; and `prose`, each `row` and `text` as a paragraph with its label run in, "**Scimitar.** Melee Attack Roll: +4, reach 5 ft.", as a book's stat block sets out its traits and actions
* **`format`** is `plain`, `signed` (`+3`, `−1`), `dice` (text as it is), `distance` (with the system's unit) or `count` (a list of two numbers, as `2 of 4`). Numbers stay exact; a format only writes them
* **`mark`** gives the name of one of the theme's marks, or `null`. **`shape`** names a shape of the theme. **`source`** is the entity something came from, which the theme colours by its type
* **A `list`'s `action`** takes the entry as its first input, or as the ability it uses. Each entry has its button, with the reason when it cannot be taken. **`detail`** names a sheet of one entry, shown beside the list when one is chosen; it cannot come back to its own sheet. `charming-rpg check` refuses a `list`'s `action` whose first input cannot be the entry
* **`opens`** on a `stat` or a `row` names a page of the same sheet: its value is a button which shows that page, as its tab does, e.g. a fifth edition game's last line under Attacks, "5 prepared, 2 slots: cast from Spells", `opens = "spells"`. `charming-rpg check` holds the name to one of the sheet's pages, saying which it has. Where the page is not shown, as while a character is made with `sheet_pages` leaving it out, the value is shown as it is
* **A figure's slot** shows `subject.<slot>` unless `holds` says otherwise: one entity, or a list of them, as a container's, e.g. a fifth edition game's rings, named together, and filled while it has one the viewer can see. `anchor` is the `id` of an element of the picture, `side` is `left` or `right`, and `worn` a picture drawn over the figure while the slot holds something. `charming-rpg check` holds each `anchor` to an `id` in the picture. A figure faces the viewer, so its left and right are its own: `hand-right` is on the viewer's left, and a main hand's callout goes on the left, `side = "left"`. The callout says what is in the slot, or that it is empty, and has a tooltip. A system with no figure uses a group of `row`s for its slots; a deck, a vehicle or a mech is a figure with other anchors
* **A `command` in `actions`** is the GM's alone: nobody else is offered it, and a part holding only commands is left out for them. It runs on the subject alone, as if only it were ticked, and a `param` whose `options` or `default` read `self` is worked out for the subject, as a command's dialog does (see Commands in docs/dsl/commands.md). It asks for its `param` values first, and `inputs` fills them in, e.g. `command "deal_damage" { label = "Damage"  inputs = { kind = "slashing" } }`. It runs the command of its own name, unless `command = ...` names another. The command's `for` must be the sheet's `subject_type` or a type it extends
* **An `ask` in `actions`** is likewise the GM's alone: it asks the subject alone. It asks for the ask's `param` values first, `inputs` fills them in, and it is Secret if the ask says so, e.g. `ask "save" { inputs = { ability = "DEX" } }`. It runs the ask of its own name, unless `ask = ...` names another, and the ask's `for` must be the sheet's `subject_type` or a type it extends
* **A `sheet` component** shows another sheet inside this one, for `of`: every page the viewer may open, one after another, or the one `page` names, or with `form` one form of it. A monster's sheet shows its stat block this way, and a character's sheet shows each familiar's. Its values' paths are under the component's, e.g. `features/companions/sheet/stat_block/actions/main_hand`, and are explained as the sheet's own. A sheet cannot show itself, through any chain of `sheet` components and `detail`, which `charming-rpg check` reports
* **What `charming-rpg check` holds a `sheet` component to**: `of` must be of the shown sheet's subject type, `page` a page it has, and `page` and `form` are not given together. A `card` form may hold a `sheet` component; a `line` may not. An embedded sheet is drawn with its own theme
* **A form shown inside a sheet** is in no place: it reads `place` as the sheet it is in does
* **`preview`** runs its command on the subject, on a copy of the world which is kept nowhere. A command left to chance, which rolls or shuffles, is not previewed, because the copy would reveal what the world's dice will say. It shows each of its `rows` before and after, e.g. "1st level slots 2 → 3", and keeps nothing. A preview whose copy of the world moved the world's generator is refused, saying so, rather than showing its dice
* **Paths**: each value has a path, from the page and group, then each part's name: a component's own, or its kind (`row`, then `row-2`), and a `repeat` entry's key (a table row's key, an entity as `e<id>`, or the value). One component with no name in a `repeat` is named by its entry alone, e.g. `character/abilities/INT/Arcana`. A value is explained by its path; one showing a single attribute is explained as that attribute
* **What the viewer sees**: a value reading what the viewer may not see shows `?`, and a part whose `visible` says no is left out. A value which cannot be worked out shows `—` in its own cell, and why only to the GM
* **Order**: pages, groups and components in the order written; a `repeat` in the order of what it goes over; a list by `group_by` headings in the order first met, then its own order

## Forms

A sheet's forms draw its subject where many are shown: the turn order, a list, a token (see The GM's table on the page in docs/page/gm-screen.md). A sheet has at most one of each, beside its pages, each holding components as a group does, drawn smaller:

```hcl
sheet "monster" {
  subject_type = monster
  summary      = "${subject.SIZE} ${subject.KIND} · CR ${subject.CR_TEXT}"

  line {                           # one row, left to right
    track {
      value   = subject.HP
      max     = subject.MAX_HP
      visible = false              # the GM alone
    }
    chips { items = subject.HP * 2 <= subject.MAX_HP ? ["Bloodied"] : [] }
    stat {
      label = "AC"
      value = subject.AC
    }
  }
  card { ... }                     # a small box, top to bottom
  badge {                          # over or under a token
    track { value = subject.HP  max = subject.MAX_HP  visible = false }
    chips { items = [for s in statuses(subject) : s] }
  }

  page "stat_block" { ... }
}
```

| Form | Size | Holds |
|---|---|---|
| `line` | One row, left to right | `stat`, `row`, `track`, `chips`, `text`, `actions`, and `repeat` of them |
| `card` | A small box, top to bottom | as `line`, and `card`, `list` with at most 3 columns, and `sheet` |
| `badge` | Over or under a token: a bar and up to three marks, no text | one `track`, drawn as a bar, and one `chips`, its first three entries as marks |

* **Which sheet**: an entity is drawn by the sheet whose `subject_type` is nearest on its type's chain, a goblin by `monster` before `creature`. A type has at most one sheet
* **A form missing** falls back: a `card` to the `line`, drawn in a box; a `line` to the name and the `summary`; a `badge` to nothing. An entity whose type has no sheet is shown as its name
* **A badge on a token** takes the place of the bars and badges of its type's `token` block, where its sheet has one: its `track` is the bar, and its chips are marks, a letter each, with the whole of each shown on pointing at it
* **What a form reads**: `subject` and `viewer`, as a page does, and `place`, where it is drawn (see Places below). A form is drawn in play, never of a draft, so it has no `drafting` or `draft`
* **`visible` and `when`** work as in a page: one form shows players "Bloodied" and the GM the hit points too
* **A page which shows a form**: a group with `form = "card"` holds the parts of its own sheet's `card` (or `line`, or `badge`), then any of its own, so a sheet whose page says what its card does says it once. The parts are the group's, as if written there: they have its paths, `about/about/cost`, read what a page does, and the group's `layout` sets them out. A part meant for the form alone says so with `when = place != null && ...`, as `place` is `null` in a page. A sheet without that form is an error, as is a part of the group with the name of one of the form's
* **Paths** start with the form, `line/stat-2`, so a value of a form is explained as a page's is. A page cannot be called `line`, `card` or `badge`

**Places** are where the page draws an entity, a fixed list, as components are, each with one kind of form. A form reads its place as `place`, which is `null` in a page:

| Place | Form | `place.name` | Also in `place` |
|---|---|---|---|
| A slot in the turn order | `line` | `"turns"` | `slot`, from 0; `up`, true for the slot whose turn it is; `next`, true for the slot on deck, both `null` in any other place; `initiative`, what the slot rolled; `ranked`, why it is where it is, where the turns say (`rank_says`) |
| The GM's world list | `line` | `"list"` | |
| The heading of the GM's chosen entity, and a player's own character on their page outside a fight | `line` | `"chosen"` | |
| Who takes part, as an Encounter starts | `line` | `"encounter"` | |
| Pointing at a token | `card` | `"hover"` | `actor`, the viewer's character, or for the GM the one whose turn it is |
| Choosing a target | `card` | `"target"` | `actor`, who acts; `action`, what is done, by name |
| The party panel: a seated character | `card` | `"party"` | |
| On a token | `badge` | `"token"` | |
| An option of a step in the character maker, a definition | `card` | `"option"` | |

```hcl
row {
  label = "Initiative"
  value = place.initiative
  when  = place.name == "turns"              # the turn order alone
}
row {
  label = "To hit"
  value = attack_odds(place.actor, subject)  # the game's own function
  when  = place.actor != null
}
```

* A field a place does not have is `null`. `charming-rpg check` reports a field no place has, and `place.name` compared with a place there is not, e.g. `"turn"`

**A form of a definition.** In the place `"option"` the character maker draws each option of a `choose` step whose options are definitions (see Choice processes in docs/dsl/choice-processes.md), by the `card` of the sheet of its type, and `subject` is the definition, not an entity. It reads as an entity made from it would: `subject.NAME` is its own value, or its type's default, a derived value is worked out over those, and `subject.name` and `subject.description` are its own. It has no place and holds nothing, so `subject.location` is `null`, and so is a slot, a container, `position` and anything else only an entity made and put somewhere has. `viewer` is the character being made, and `place.actor` is `null`.

```hcl
sheet "spell" {
  subject_type = spell
  card {
    row {
      label = "Range"
      value = subject.RANGE
      when  = place.name == "option"       # the maker's card alone
    }
    text {
      value = subject.description
      when  = place.name == "option"
    }
  }
  page "main" { ... }
}
```

* **A `card` is one form for every place which draws one**, so a part for the maker's card says so with `place.name == "option"`, as a part for the party panel does with `"party"`
* **A type with no sheet, or a sheet with no `card`, is not drawn by a card**, and its option is drawn from its short help as it was: the fall back of a card to the `line` is for an entity, not here
* **`charming-rpg check` reads a part whose `when` says `place.name == "option"` (alone or with `&&`) with `subject` a definition**, and refuses a read of what a definition has not, e.g. `subject.location` or a slot, with "this is a definition, not an entity, so it has no `location`". A part with no such `when` is read with an entity, as it is drawn for one elsewhere. In play a read a definition has not is `null`

## Themes

A theme is a folder with a `theme.charmrpg`, a stylesheet and SVG pictures: shared in `content/themes/<name>`, beside `content/systems`, or a game system's own in its `theme` folder.

```hcl
theme "mysystem" {
  extends = "parchment"            # optional; its shapes, marks, sources and pictures, and its stylesheet first
  css     = "mysystem.css"            # optional

  shape "shield" { image = "shield.svg" }
  mark "trained" {
    label  = "Trained"             # for the key at the foot of each page
    symbol = "marks.svg#diamond"   # optional; otherwise the stylesheet draws it
  }
  source "race" {
    type  = race                   # an entity type; a shared theme's are kept only where the game has one
    label = "Race"
  }
}
```

* **The page's components carry stable class names**, e.g. `sheet-stat`, `sheet-track pips`, `mark-trained`, `src-race`, and use the page's colour tokens, `--paper`, `--panel`, `--ink`, `--quiet`, `--line` and `--accent`
* **A stylesheet is served inside `.sheet[data-themes~="<theme>"] { ... }`**, by CSS nesting, so it styles only the sheets which use it. Declarations outside any rule apply to the sheet itself, e.g. its colours, and `@media (prefers-color-scheme: dark) { ... }` sets them for dark. `charming-rpg check` refuses `@import`, a `url(...)` to anything but the theme's own files, and braces which do not match. Each theme of a chain is nested under its own name, so one extending another keeps both. A string ends at a new line, as CSS ends it, so one left open cannot close the selector early. `charming-rpg check` also refuses `\` outside quotes, `image-set(` and `src(`, as each can fetch or hide what `url(...)` and `@import` would show
* **SVG is a picture, never code**: `charming-rpg check` refuses `<script>`, `<foreignObject>`, links, event attributes, entities, and a reference outside its own file. It also refuses what can hide one of those: a declaration (`<!DOCTYPE`, `<!ATTLIST`), an element with a prefix (`<s:style>`), a character reference (`&#117;`) and an escape in a style. The page uses a picture with `<img>` or `<use>`, so nothing in it runs (see Sheets and themes in docs/page/sheets-and-themes.md)
* A theme's `source` block is a CSS class, `src-<name>`, e.g. `src-race`, and a mark `mark-<name>`
* **No theme** gives the page's plain look, which every component has, so a system needs no CSS to have a sheet
* Themes come with content, as art does: no user sends one to the server
* **A shared theme's name is relied on by content published apart**, as a shared tile set's is: a game system in a repository of its own names one, and its archive's manifest lists the shared themes it names (see Archives in docs/server/api-server.md). A folder of `content/themes/` is renamed or removed only as a breaking change, recorded in the API changelog in docs/API.md with the version bump the API's rules ask for, and a test pins the names (see Tile sets in docs/dsl/maps.md)
