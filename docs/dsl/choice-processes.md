# Choice processes

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A choice process is how a character is made (see Characters in docs/engine/characters.md). A game system has at most one. A character being made is a draft: it is in no world, and no rule runs for it.

```hcl
choice_process "creation" {
  label   = "Make a character"
  creates = hero                    # the entity type made
  level   = self.LEVEL              # optional; which number attribute of it is its level, e.g. for a seat made without the maker (see below)
  sheet   = character_sheet         # a view of `attributes` and `entity_list` panels, or a `sheet`, or a view showing one, beside the steps
  sheet_pages = [character, spells] # optional, for a `sheet`: its pages shown as tabs; all, if it does not say

  budget "skill_points" {
    label   = "Skill points"
    short   = "For skills."         # needed; `help` is optional, as on an attribute
    total   = 2 + self.WITS         # worked out from the draft
    when    = self.WITS > 0         # optional: it applies only while this is true
    unspent = "lost"                # "must_spend", "lost" (the default) or "carried"
    unit    = "point"               # the default; `units` is the plural, by default with an s
    show    = coins(this.amount)    # optional; how an amount of it is written, e.g. "2 gp 5 sp"
  }

  step "name" {
    kind       = "text"
    label      = "Name"
    short      = "What is your character called?"
    attribute  = self.name          # `name`, or a string attribute
    max_length = 60                 # 100 if it does not say; one line, with no < or >
    required   = true               # the default
  }

  step "story" {
    kind      = "text"
    label     = "Story"
    attribute = self.STORY          # a string attribute, which its player may write in play too (`written_by = "player"`)
    multiline = true                # optional; several lines, kept as a note is, up to 20,000 characters
    required  = false
  }

  step "portrait" {
    kind  = "picture"               # the character's portrait: one of the player's own pictures, or one the game offers, or later; it writes no attribute
    label = "Portrait"
    short = "What does your character look like?"
    of    = concat(self.classes, [self.species])   # optional; the pictures of what is chosen so far, the `image` of each definition
    art   = ["tent.webp"]                          # optional; files of the game system's `art` folder, offered always
  }

  step "skills" {
    kind  = "assign"
    label = "Skills"
    min   = 0                       # the least and most of each; expressions
    max   = 3
    step_by = 1                     # optional; how far `+` and `-` move
    cost  = { skill_points = skill_cost(this.value) }  # by budget, what it costs to have a value

    option "TUMBLING" {             # an attribute of the type made, whose `short` it shows
      label = "Tumbling"            # optional; what the step calls it, if not the attribute's label
      when  = self.FINESSE > 0      # optional; whether it is offered at all: one whose `when` is false is not listed, and a value given it is taken off
      short = "Rolls and falls. ${self.TRAINED ? "Trained." : ""}"   # optional; in place of the attribute's `short`
      require {                     # any number; asked of raising it, and taken off, after asking, if a change makes it untrue
        condition = self.FINESSE >= 3 && self.PROWLING >= 1
        reason    = "Needs Finesse 3 and Prowling 1"
      }
    }
  }

  step "stats" {
    kind   = "assign"
    values = [2, 1, 0, -1]          # handed out in place of a budget; each is given once, and a value already given swaps
    format = "signed"               # optional; how values are written: "signed" for modifiers (+2, +0), plain for scores (15), the default, or any of a sheet's formats (see Sheets in docs/dsl/sheets.md)
    suggest = { SALT = 2, SENSE = 1, HEART = 0, SHADOW = -1 }  # optional; values by option, worked out from the draft, which the page gives on "Choose for me"; null for none
    min    = -1
    max    = 2
    option "SALT" {}
  }

  step "coin" {
    kind      = "roll"
    dice      = "${self.CHARM + 2}d6"
    attribute = self.PURSE
    unit      = "coin"              # what the total is counted in
    because   = "Charm has changed since this was rolled"  # optional
    rerolls   = 0                   # the default; how many times the player may roll again
  }

  step "roll_scores" {
    kind      = "roll"
    dice      = "4d6kh3"
    times     = 6                   # optional, 1 to 100; rolled that many times, and the attribute, a list(number), holds each total, highest first
    order     = "rolled"            # optional, with times; "highest" (the default) or "rolled", the order thrown
    attribute = self.ROLLED
  }

  step "scores" {
    kind   = "assign"
    values = self.ROLLED            # a value in the list twice can be given twice
    min    = 3
    max    = 18
    option "MIGHT" {}
  }

  step "weapon" {
    kind  = "choose"
    from  = weapon                  # every definition of this entity type is an option
    to    = self.weapon             # the slot or container it goes in
    min   = 0                       # how many; 0 to 1 if it does not say. Expressions, e.g. self.class.SKILLS
    max   = 1
    cost  = { coin = price(this.option, self.HAGGLING) }
    filter_by = this.option.GROUP   # optional; what a long list is filtered by
    where = this.option.FOR_SALE    # optional; which definitions are options at all
    default = this.option.STARTING  # optional; which are chosen until the player chooses
    repeat = true                   # optional; one option can be chosen more than once, each a thing of its own, e.g. two potions; only a step with `to`
    when  = self.BRAWN >= 2         # on any step: it applies only if this is true
    group = "gear"                  # on any step, with a `sheet`: the group it fills, if not the groups whose values read what it chooses
    revisit = "never"               # on any step: whether an edit may change it, "always" (the default), "gm" or "never"

    require {
      condition = self.BRAWN >= this.option.NEEDS_BRAWN
      reason    = "Needs Brawn ${this.option.NEEDS_BRAWN}"
    }
  }

  step "spells" {
    kind   = "choose"
    from   = spell                  # an Ability Kind: what is chosen is learnt, so there is no `to`
    source = self.calling           # optional; what they came from, held in a slot
    min    = 2
    max    = 2
  }

  step "prayers" {
    kind   = "choose"
    from   = spell
    source = self.calling
    all    = true                   # every option `where` offers and `require` allows is taken, without asking
    where  = this.option.CALLING == self.calling.KEY
  }

  step "hireling" {
    kind      = "choose"
    from      = porter              # an entity type with `companion = true`: what is chosen is made as the character's companion
    companion = true                # no `to`: nothing is put anywhere, the companion goes beside the character
    min       = 0
    max       = 1
  }

  step "hireling_strength" {
    kind      = "roll"
    on        = "hireling"          # the companion step it rolls for: `attribute` is the companion's own, not the character's
    dice      = "2d6"
    attribute = self.STR
  }

  step "hireling_hp" {
    kind      = "roll"
    on        = "hireling"
    dice      = "1d6"
    attribute = self.HP
    also      = [self.MAX_HP]       # optional; other attributes set to the same total: a current value and its most, rolled once
  }

  finish {                          # optional; set as the character is finished
    LIFE = self.STAMINA
    COIN = this.left.coin           # `this.left` is what is left of each budget
  }

  on_edit {                         # optional; how an edit's change meets a stored attribute
    COIN = "keep"                   # "add" (the default for a number), "replace" (for anything else), "keep" or "raise"
  }
}
```

* **`level`** says which attribute of the character is its level, `self.LEVEL`, a `number` attribute of the type made, and only a process which creates has it. A game with none, as most are, has no level the language knows, and a character made without the maker, as a workshop's open seat is, has the type's own value. With it, **Add an open seat** in the workshop's Party asks for the seat's level, in the attribute's own `min` and `max` where they are numbers written out, starting at its `min`, or its default where it has none, and writes it as the seat's value. So a game whose seats not yet made are level 0, and whose characters are level 1 while they are made, says `min = 0` and `default = 1`, and its open seat starts at 0. A level a character gains is counted by its advancement's `finish`, as before, and a scenario's `starting_level` is still the levels gained, from 1 (see Characters fitting a scenario in docs/dsl/scenarios.md). `charming-rpg check` says if it is no attribute of the type made, or no number
* Steps run in order, and a step's `when` sees only the steps before it, so a step cannot depend on itself or on a later one. Every other expression sees all the choices which count
* A step which stops applying loses its choices: the change which stops it takes them off, and the player is asked first (see Changing your mind in docs/engine/characters.md)
* **A budget is worked out, never spent**: what is left is its `total`, less what the choices which count cost now. So changing an earlier choice has nothing to refund
* **A budget with `when`** applies only while it is true, worked out from every choice which counts, as `total` is. One which does not apply is not shown, and has nothing to spend, so anything still spending it is overspent. It is for a budget which is one way among several, such as point buy beside a standard array
* What an earlier change breaks is not removed. It stays chosen, and is listed until it is put right
* **A step which learns** (see Abilities chosen as a character is made in docs/engine/characters.md): a `choose` step whose `from` is an Ability Kind gives the character what is chosen, as `learn` does, and has no `to`. `source` says what they came from: something the character holds in a slot, as `ability_source` then says. In the draft, `abilities(self)` and a sheet's `abilities` blocks read them, ready as a seat will ready them, and what the draft's items grant. The same ability from the same source cannot be chosen twice. A `choose` step with `ready = true`, and no `to` or `source`, chooses which of the abilities of its kind the character has learnt are readied first, in the draft and in the seat, so a count equal to the kind's limit chooses exactly which are ready. Until it has chosen its `min`, the draft readies no others of the kind by order. In an advancement it chooses among those learnt by earlier processes too, but not those already ready when the level began, so a level which raises the limit by one asks for one more. A step which learns with `ready = true` and a `source` readies what it learns before anything else, such as a spell a feat gives always prepared. It counts against the kind's `limit` as any learnt ability does, so a game raises the limit by as many (see Advancement in docs/engine/characters.md). A finished character lists them with its items, held by their kind, with `from`, the slot or container of their source, or the source's name if it is not held, and the uses spent. When the character takes a seat, they are learnt, ready as far as the kind's `limit` allows, in the order chosen, and a character going back to its library takes what it learnt, with its uses spent. The same ability from two steps, with two sources, is two abilities
* **A `forget` step** (an advancement's only) takes away abilities the character has learnt, as the effect `forget` does in play: `kind = "forget"`, `from` an Ability Kind, and `source`, `min`, `max`, `where`, `require` and `filter_by` as a `choose` step has them, with `max` from 0 to 1 if it does not say. Its options are not definitions of the kind but what the character has learnt of it, as the draft is when the step is reached (the abilities of earlier processes, and those learnt by the steps before it), from the `source` if it names one, never an ability its source grants, which goes with its source. `where` and `require` see `this.option`, the ability learnt, as the entity it is. A step with no choice forgets nothing, so a level may skip it. It has no `to`, `ready`, `all`, `default`, `repeat`, `count` or `cost`. What it took is on the Timeline as `forget` does, when the level is applied in a world. Held to the Language limits: a declared kind of step with declared keys and a count, not a convention (7), and `this.forgot` a number read from earlier steps, set once (2)
```hcl
  step "replace" {
    kind   = "forget"
    label  = "Replace a spell"
    short  = "You can replace one spell on your list with another."
    from   = spell
    source = this.class             # only what was learnt from this class
    max    = 1
  }
  step "spells" {
    kind   = "choose"
    from   = spell
    source = this.class
    min    = 1 + this.forgot.replace     # one more in its place
    max    = 1 + this.forgot.replace
  }
```
* **`this.forgot`**, in the steps after a `forget` step of an advancement, says how many it took away, by step: `this.forgot.replace` is 0 if it chose none, or was not asked. `charming-rpg check` holds a step to the `forget` steps before it. **What a step forgot cannot be learnt again by a later step of the same level, from the same source**, as that is forgetting nothing: it is listed, with "You forgot Sleep in Replace a spell, so choose another." as its reason. A later level may take it again
* **`where`** says which definitions a `choose` step offers. A definition it does not offer is not listed at all, while one failing a `require` is listed, greyed out, with its reason: a monster's own weapon is not for sale, and a fighter is shown a fighter's skills. It sees `this.option` and the draft, as `require` does. An option already chosen which an earlier change stops offering, or whose `require` it then fails, is taken off by that change, after asking (see Changing your mind in docs/engine/characters.md); one a game system's new version stops offering stays chosen, and is a problem, "Broom cannot be chosen now", until it is taken off. What is chosen is checked again as the draft changes, with `this.option` the entity it made, which the draft now holds or knows, in the step's list of options as in its problems. So a `where` or `require` asking that the character does not have it already leaves it out, e.g. `!contains([for l in self.languages : l.name if l != this.option], this.option.name)`, or it refuses its own choice
* **`default`** says which options a `choose` step has chosen until the player chooses: those it is true of which the step offers and whose `require` they meet, in the order of the options, as far as `max` allows. It sees `this.option` and the draft, as `where` does, and is worked out again as the draft changes, so a kit's shield is on the arm while the kit is taken, and not once it is given back. Choosing, even choosing none, replaces it: the player's choice is kept, and the default is never stored. What the default would have started it with, and the choice leaves out, is the step's `taken_off` (see Drafts in docs/API.md), which Review says, so a kit's armour pressed off is not lost unseen; and what the step has chosen in its place, if anything, is its `taken_for`, so a kit's Dagger swapped for its Shortsword is said as a swap, not a loss. A step taking `all`, and one which learns or readies, cannot have it, as they choose nothing to put in a slot. E.g. A fifth edition game's Weapon, Armour and Shield wear what the class's kit gives (a play-test of a fifth edition game), and its Origin feat takes the background's feat where it is the only one, `default = this.option.LIST == ""`, as Magic Initiate comes once for each ability it may be cast with
* **`all = true`** takes every option the step offers whose requirements hold, and asks nothing, so the step is not shown: a cleric knowing the whole of its list, or the kit a class and background give. It sees only the steps before it, as `when` does. A step which learns and takes all leaves out what an earlier `forget` step of the same level forgot, from the same source, as a step the player answers does (see `this.forgot` above), so a level's cleric spells do not give back the spell its replacement took away. A step which readies (`ready`) cannot have it
* **`count`** on a step with `all` and `to` says how many of each option it takes, each a thing of its own, from 0 to 100: a kit's four handaxes, `count = this.option.KEY == "handaxe" ? 4 : 1`. It sees `this.option` and the steps before it, as `where` does. Without it, a step takes one of each
* **Rolled or chosen** (a birthsign, a coat, a table's row "roll or choose"): a `roll` step into an attribute, then a `choose` step whose `default` is the option matching the roll. `default` reads the draft, so the roll is there to read. Until the player chooses, the roll's option is the one chosen, and rolling again moves it; choosing another, even choosing none, replaces it, and the roll stays shown on its own step. Nothing more is needed: a `roll` step of `1d6` beside options with a `ROLL` attribute is the SRD's "Roll or choose". `rerolls` says how many times the player may roll again
```hcl
  step "sign_roll" {
    kind      = "roll"
    label     = "Roll for a birthsign"
    dice      = "1d6"
    attribute = self.SIGN_ROLL      # a number the type keeps, whatever it is shown as
  }
  step "sign" {
    kind    = "choose"
    label   = "Birthsign"
    short   = "Roll, or choose."
    from    = birthsign
    to      = self.birthsign
    min     = 1
    default = this.option.ROLL == self.SIGN_ROLL    # `ROLL` is an attribute of the birthsign type
  }
```
* **A step which makes companions** (`companion = true`) is described below, in Companions. It has no `to`, `ready` or `source`
* **Two steps can fill one container**: what each step chose is what it put there, so a background's kit in the pack is not one of the gear bought, nor paid for
* **`times`** on a `roll` step rolls its dice that many times at once, and its attribute, a `list(number)`, holds each total, highest first, or with `order = "rolled"` in the order thrown, for a game where the first is Strength, the second Dexterity and the third Will (`order = "highest"` is the default). The page shows the totals in that order. `order` is for a step with `times`, and `charming-rpg check` says so. An `assign` step with `values = self.ROLLED` hands them out, and each option's `require` is asked of the draft as the value would leave it, once it has swapped with the option which held it, so a game can allow one swap and refuse a rotation: `condition = moved(self, self.STR, self.DEX, self.WIL) <= 2` for a function which counts how many are not as rolled. The page says the `reason` and gives the value back. In an assign step with a `min` and `max`, a `require` is asked, as before, of raising it. Values are handed out: a value rolled twice can be given twice, and giving a third takes it from one of them. Rolling again leaves what was given, and a value given which is no longer in the list is a problem, "Strength: 15 is not one of the values to give now"
* **`show`** on a budget writes an amount of it, as `this.amount`, wherever it is shown: what is left, its total, and what an option costs. A fifth edition game writes gold as a fifth edition game player does, "1 sp" and "109 gp 9 sp", from amounts in gold pieces
* **What is still to give** shows "To choose" on the sheet where a value is what a step gives, and "Needs Ability scores", the step's label, where it is worked out from one, such as a modifier
* **How many a `choose` step takes** can be worked out from the draft, so one choice can say how many of another: a class's number of skills, a level's spells. A change which lowers it leaves the extra chosen, and flagged, "Only 2 can be chosen now: take 1 off"
* **A `text` step of several lines** (`multiline = true`), such as a backstory, is kept as a player's note is (see Notes in docs/engine/sheets.md): new lines and tabs, a new line sent as `\r\n` kept as `\n`, no markup, and Markdown drawn by the page. Its `max_length` is 20,000 if it does not say, and `charming-rpg check` refuses more, as a world keeps no more of what a player writes, and refuses `multiline` on a step which writes the name, as a name is one line. Its attribute is for the game to make the player's to write in play as well, with `written_by = "player"`, and to show on its sheet, as a fifth edition game's `BACKSTORY` is on its Notes page
* **A `picture` step** asks for the character's portrait: one of the pictures in the player's own library, one uploaded there and then, one of the game system's own which the step offers, or none, left for later. It is always optional, takes no attribute (`attribute`, `required` and the other keys of `text` are refused on it), and is worked out by no rule: a portrait is a picture, not a value, and no expression reads it. It is the character's own, kept with it in a library, taken with it into a world's seat as its portrait there and back to the library with it (see A character's portrait in docs/engine/characters.md). `charming-rpg check` refuses a second `picture` step in a process, as a character has one portrait, and one in an advancement, as a level gained has none to choose. A scenario's `choices` cannot answer it, as a scenario's party has no library to choose from. Any game system may ask for it, as a fifth edition game does (see a fifth edition game's creation steps in its PLAN.md)
* **The game's own pictures** are offered by two optional keys of a `picture` step, so a player with no pictures of their own, and who cannot keep any yet (see Limits for those signed in in docs/server/api-server.md), still chooses a portrait. `of` is an expression for the entities whose pictures are offered, read as the draft is now: a list, or one entity, or nothing, e.g. `concat(self.classes, [self.species], [self.background])` for what a character has chosen so far. Each offers the `image` of the definition it was made from (see Definitions in docs/dsl/definitions.md), named by the entity's name; one whose definition has no `image` is left out, a picture is offered once however many offer it, and what is not yet chosen offers nothing. `art` is a list of file names in the game system's `art` folder, offered always, named from the file's own, e.g. "Tent" for `tent.webp`. A file `art` names must be one the game ships: `charming-rpg check` says, with the file and line, `` `art` names `tent.webp`, which the game does not ship ``, and a name which is not a plain file name of the `art` folder is refused, as is naming one twice. Only a `picture` step has `art` and `of`. The portrait chosen is then kept as the game's picture, `art:` and the file's name, not an upload (see A character's portrait in docs/engine/characters.md). It is offered only while the choices say so: a class put back takes its picture from the offer and from the character, which is finished with none
* A definition's `description` is its short help, and it can have `help`, like an attribute. Both are needed where a player chooses: `charming-rpg check` reports an option or budget with no short help, as an error, not a warning
* What is in the way of an option is worked out from its failed `require`: each failing side of a `&&`, every side of a `||`, for comparisons of the form `self.ATTRIBUTE >= value`. Anything else gives only its `reason`
* `charming-rpg check` also reports a `forget` step in a process which creates, one which does not take an Ability Kind of what the character made can have, and one with a key it has no use for (`to`, `ready`, `all`, `default`, `repeat`, `count`, `cost`), and a step which reads `this.forgot` for a step which is no `forget` step or comes after it, and a step with no `to` which does not choose from an Ability Kind, or one which learns what the character made cannot have, `source` on a step which does not learn, a sheet with a panel a draft cannot have, a budget nothing spends, a cost naming no budget, a target of the wrong type, a key on a step of a kind with no use for it, such as `where` or `max_length` on a `roll` step, `times` outside 1 to 100 or with an attribute which is not a `list(number)`, `all` with `ready`, `count` on a step without `all` and `to`, and a process with no required step giving the character a name

## Companions

A companion is something which goes with a character, and is its player's to command: a hireling, a familiar, a ranger's beast, a steed kept between sessions. It is an entity of its own, with its own values and what it holds, made with the character, seen on its sheet and kept with it (see Companions in docs/engine/characters.md).

```hcl
entity_type "hireling" {
  companion    = true                 # its entities go with whoever commands them
  commanded_by = self.BOSS            # an attribute of its own, which names the character
  attribute "BOSS" { type = traveller  default = null }
  attribute "STR"  { type = number     default = 0 }
  attribute "WAGE" { type = number     default = 0 }
  container "pack" { holds = thing }
}
definition "porter" {
  type = hireling
  name = "Porter"
  description = "Carries the pack."
  WAGE = 2
  holds {
    pack = [torch]                    # made with it, as for any definition
  }
}
```

* **`companion = true`** on an entity type (see Commanded entities in docs/dsl/maps.md) says the entities of the type, and of the types extending it, are companions of whoever commands them. Its `commanded_by` must then be an attribute of its own, `self.BOSS`, of the type the character is (or one it extends), so the engine can say who commands it, and set it. A companion made in play, by `create` with `values { BOSS = self }`, is as much a companion as one made with the character
* **A `choose` step with `companion = true`** offers the definitions of a companion type, with `where`, `require`, `filter_by`, `cost`, `min`, `max`, `all`, `count` and `repeat`, as any `choose` step does, but has no `to`, `ready` or `source`. What is chosen is made as an entity of the definition, with its `BOSS` set to the character, and what its definition `holds`. It is in no slot of the character, so a `cost` is spent as the choice is made, and `this.option` is read as for any step. `charming-rpg check` holds `from` to a type with `companion = true` and a `commanded_by` of the form above
* **`on`** on a `roll` step says which companion step it rolls for: the companion's `attribute` is set to the total, as a character's is, with the same `dice`, `rerolls` and `because`. The step applies only while the companion step has made one, so choosing none owes no roll, and choosing one owes each roll at once, "Not rolled yet". A companion step which may make more than one, with `max` over 1, `repeat` or `all`, cannot be rolled for, as which companion is meant would not be plain: `charming-rpg check` says so. A roll has no `times` on a companion. A companion made by a step with no roll has the values of its definition and its type
* **A roll sets one attribute, and the ones its `also` names.** `also = [self.MAX_HP]` sets each to the same total, so a hit points and its most are one roll, and a companion begins at full strength. Each must be an attribute of the same type as `attribute`, of the character, or with `on` of the companion, and `charming-rpg check` says if one is not. A value which only reads the roll, a most hit points which is never hurt, can instead be a derived attribute
* **Seen** on the character's sheet by a `list` of `commanding(subject)` (see Sheets in docs/dsl/sheets.md), each with the values its columns say, a wage, its strength, its hit points. In the draft the companion is in the draft's world as the character is, so the sheet beside the steps and Review show it, and a `finish` or a `require` may read it, `commanding(self)`
* **Kept**: a finished character carries its companions with the items (see Companions in docs/engine/characters.md), each with the values it has of its own, and what it holds. A scenario's `choices` may answer a companion step as any other, `chosen = [porter]`, and a `roll` step on it, `rolled = [8]`, and the world is made with the companion beside the character
* `charming-rpg check` also reports a companion step on a type which is not a companion, a `roll` step `on` a step which is no earlier companion step, an `attribute` the companion's type has not or of another type, and `on` or `companion` on another kind of step

## Advancement

A character gains a level by an advancement: a second `choice_process`, with `advances` in place of `creates`, run on a character which creation made, once for each level (see Advancement in docs/engine/characters.md).

```hcl
choice_process "growing" {
  label    = "Gain a level"
  advances = hero                   # an advancement: at most one, beside creation's process
  sheet    = hero_view
  approval  = "gm"                  # optional; "none", the default, applies a level in a world at once
  available = self.XP >= 1000       # optional; when a level is due, for a player in a world

  step "calling" {
    kind  = "advance"               # the first step, and only of an advancement: which class gains the level
    label = "Calling"
    from  = calling
    to    = self.callings           # one held there is the class; one not is added, as a new class
  }

  step "boon" {
    kind = "choose"
    when = this.class.KEY == "warden" && self.WARDEN_LEVEL == 1   # this.class: what the advance step chose
    from = boon
    to   = self.boons
  }

  finish {
    WARDEN_LEVEL = self.WARDEN_LEVEL + (this.class.KEY == "warden" ? 1 : 0)
  }
}
```

* **A character is worked out by replay**: creation's choices, then each level's choices in order, each on the character as the one before left it, its `finish` set and what it grants given. So a level reads the character as it is, and a finished character, an edit and the sheet all see its levels
* **A level is a draft of its own**, with the advancement's steps, which replays the character first. Its later steps and its `finish` apply once the `advance` step has chosen, and read `this.class`. Until then the level changes nothing, so its preview is the character as it is. A step's `this.option` and `this.value` stand beside it
* **A level is applied as an edit** (see Editing a character): the character worked out without it and with it, and the difference applied by the advancement's `on_edit`, then creation's. So hit points a level adds are added to the character as play left it. Once kept, it is one more of the character's levels
* **Any level kept can be revised**, as an edit of its choices: worked out on the character as the levels before it left it, with the levels after it replayed. A step's `revisit` holds in it as in creation's, so a roll which is `"never"` keeps its value. What the revision breaks in a later level, such as a choice which is no longer offered, is listed by that level, "The 3rd level gained, Boon: Choose 1 more", and stops it being applied until it is put right
* **The last level can be taken back**, as an edit: the character without it, and the difference applied as for any edit, so what play did since stays. Life lost stays lost, and a level's Life is taken off what is left
* How a level is raised is the game's own: a class's level is a value of the character, which `finish` adds to and the class's `progression` reads (see Abilities in docs/dsl/abilities.md)
* **`approval = "gm"`** makes a level gained, revised or taken back in a world a request, which the GM applies or sends back, as an edit of a step with `revisit = "gm"` is. `"none"`, the default, applies it at once. In a library a level always applies at once
* **`available`** is when a level is due, read on the character in a world: its player can start one only then. With none, a level is always due. A library character, which has no GM, levels whenever its owner likes. Not built: the GM starting a level for a character (see Advancement: what is left in BACKLOG.md)
* **An advancement with no class**: leave out the `advance` step, and the character itself gains the level, as in a game with no classes, where a level is a roll against each attribute, and more Hit Dice. `advances` names the type, as it does with classes. Every step then applies at once, from the first, and `finish` raises a level attribute of the character, with nothing to read as `this.class`. Everything else is as above: the level is replayed, applied as an edit, revised and taken back, with `approval` and `available`, and the page offers it as it offers any level, with its roll steps and its Review. A level is said by its number alone, "Level 3". A game has either kind: with an `advance` step it is the class advancement above
```hcl
choice_process "growing" {
  label    = "Level up"
  advances = mouse                  # the character itself gains the level
  sheet    = mouse_view

  step "strength" {
    kind      = "roll"              # rolled in the level, and kept
    label     = "Strength"
    short     = "Roll 1d20: over your Strength, it goes up."
    dice      = "1d20"
    attribute = self.ROLLED
    revisit   = "never"
  }

  finish {
    LEVEL    = self.LEVEL + 1
    HIT_DICE = self.HIT_DICE + 1
  }
}
```
* `charming-rpg check` reports an advancement with an `advance` step which is not its first, an `advance` step anywhere else, a process with both `creates` and `advances` or neither, a second of either, `approval` other than `"none"` or `"gm"`, `available` which is not true or false, and either of them on a process which creates

## Editing a character

A finished character can be edited: its player goes back to the steps, changes some choices, and the change is applied to the character as it is in play (see Editing a character in play in docs/engine/characters.md). Play is never undone, so Life lost stays lost.

* **`revisit`** says whether a step may be changed. `"always"`, the default, lets the player change it, in a world too, at once. `"gm"` lets the player change it in their library, and makes a change in a world a request, which the GM applies or sends back. `"never"` fixes it once the character is made: it is shown, and keeps its roll, even if its dice would now differ
* A fixed step is shown, with its choices. Its `when` is still worked out, and steps after it still see it. A change which alters its dice does not make its roll stale, so no new roll is owed
* An edit which changes only `"always"` steps is applied at once, in a world too. Any `"gm"` step changed makes the whole edit a request
* A step which applies now and did not at creation, e.g. through a changed `when`, is new to the character, and needs attention if it is required, as in creation
* **The default lets players edit without the GM.** A game system which wants the GM to approve a change says so, step by step. Dicey marks Attributes and Skills `"gm"`, and Coin and its gear `"never"`, as buying and selling after creation is play
* An edit works out the character twice, from the old choices and the new, under the same version of the game system. **What differs is applied**, not the new character, and `on_edit` says how, for each stored attribute:

| Policy | The attribute | For |
| --- | --- | --- |
| `"add"` | Gains the difference between the two. The default for a number | A score, or a value play spends from, such as Life |
| `"replace"` | Is set to the new value, if play has not changed it since; otherwise the player chooses. The default for anything else | A name, or a value play should not move |
| `"keep"` | Is left as play has made it | A value which belongs to play once made, such as coin left from a budget |
| `"raise"` | Is set to the new value, if it is below it; never lowered. For a number | A running total which play adds to, and a level makes at least a threshold, such as experience |

* So Red, made with Life 14 and at 9 in play, raises Grit and gains 2 Stamina: Life becomes 11, not 16
* A value `finish` raises to a floor, e.g. a fifth edition game's `XP = max(self.XP, xp_for(self.LEVEL + 1))`, wants `"raise"`: the replay starts from the experience the character was made with, not what the GM has awarded since, so under `"add"` a level gained with 300 XP awarded would add the 300 the replay gained, and make it 600
* A value `finish` sets from a budget usually wants `"keep"`: under `"add"`, buying a dearer weapon would take coin from what the character has now, even if it has spent it
* Derived values are worked out again, and have no policy. An attribute with `seat = true` belongs to the seat, and an edit leaves it alone
* `charming-rpg check` refuses `"add"` or `"raise"` on an attribute which is not a number, and a policy for an attribute the type made does not have or which is derived. It warns of a process whose every step is `"never"`, and of a `text` step giving the character a name which is `"never"`
