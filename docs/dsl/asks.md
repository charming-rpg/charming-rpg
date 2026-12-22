# Asks

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

How an ask is put, answered and shown is in ENGINE.md (see The GM) and PAGE.md (see Asks and rolls on the page). A fifth edition game asks for its checks, saves and group checks (a game system published apart), Vigil for its saves, and Lanterns asks the crew to weather what comes (`content/systems/lanterns/asks.charmrpg`).

An ask is what the GM asks of a character, such as "make a Perception check, DC 15", which its player answers as their own decision. A die, or a roll on a random table, which the GM chooses as they ask, a fate die say, needs no `ask` block: every game has it (see The GM's own asks in docs/engine/gm.md). It is a command its subject's player answers: the GM gives the `param`s, the player chooses the `input`s, and the ask then runs with `self` the entity asked.

```hcl
ask "check" {
  label    = "Ability check"            # what the GM sees among the asks
  for      = creature                   # who can be asked; each is `self`
  question = "${param.skill} check"     # what the player is asked
  secret   = false                      # optional; whether the GM's Secret box starts ticked
  players_may_ask = ["skill"]           # optional; the params a player may choose, asking the GM for it

  param "skill" {                       # any number; the GM's values, as a command's
    type    = string
    label   = "Skill"
    options = [for r in table.skills : r.SKILL]
  }
  param "consequence" {                 # option_label says each option in words, the key still the value
    type         = string
    label        = "If it fails"
    options      = [for r in table.consequences : r.key]
    option_label = table.consequences[each].name
  }
  param "dc" {
    type    = number
    label   = "DC"
    default = 12
  }

  input "<name>" { ... }                # any number; the player's choices, as an action's

  require { ... }                       # optional; as a command's
  let { ... }
  roll "<name>" { ... }
  message = "${self.name} tries ${param.skill}: ${call.try.total}."

  effect "check" "try" {
    skill = param.skill
    dc    = param.dc
  }

  result {                              # optional; what `together` reads of each answer
    success = call.try.success
  }

  together {                            # optional; once everyone asked has answered
    let {
      passed = length([for a in answers : a.asked if a.success])
    }
    message = "The group ${let.passed * 2 >= length(answers) ? "succeeds" : "fails"}."
    effect "<kind>" { ... }
  }
}
```

* **`param`** is as a command's: a value of its `type`, with an optional `label`, `options`, `option_label` and `default`, the same for everyone asked. It is never `attribute(...)`
* **`option_label`** says each of a param's `options` in words, as an input's does (see Several inputs in docs/dsl/actions.md): a template with `each` as the option, e.g. `option_label = table.consequences[each].name`, which gives Pipsqueak's GM "d4 damage" for the key `damage_d4`. The value the ask is given, and the Timeline keeps, is still the key; the GM's dialog, and a player's when they ask the GM for a roll (see `players_may_ask`), show the words, and the API says them as `labels` beside `options` (see Commands in docs/API.md). A value given which is not among the options is refused by the words ("Consequence must be one of none, d4 damage, d6 damage."). It reads `each` and the game's tables and functions, and no other param, as `options` read none. `charming-rpg check` refuses an `option_label` on a param with no `options`, as a definition is named by its name already. A command's, an event's and an offered procedure's param takes it alike (see Commands in docs/dsl/commands.md). Held to the Language limits: a declared form, read with the options and without running anything (1, 6, 7)
* **`input`** is as an action's (see Several inputs in docs/dsl/actions.md): chosen in order as the player answers, each reading those before it, `param` and `self`. An ask cannot ask for a route, a point or an area
* **`question`** reads `self` and `param`, and not `input`, as nothing is chosen yet. It says what the roll is for and what it must beat, as the player is asked, and only what the player should know, so it leaves out a DC the GM keeps to themselves. A game lets the GM choose by a `param` of its own: a fifth edition game's `tell`, a `bool` the question reads, "Perception check, DC 15" or "Perception check, the GM keeps the DC to themselves", and `edge`, "Normal", "Advantage" or "Disadvantage", which the roll reads and the question says. The page draws them as it draws any param, and asks the player the question as written
* **`result`** is as a procedure's (see Results, in Procedures and Functions): what each answer gives `together`
* **`together`** has `let`, `message` and effects, and no roll, as a roll is someone's and `together` is nobody's. It reads `param`, and `answers`, a list with one entry for each entity which answered, in entity order. Each entry has `asked`, the entity, and the fields of `result`. It cannot read `self` or `input`, which were each answer's own, and needs a `result`
* **An ask costs nothing, takes no time and uses no turn**, as a command does. It has no `costs`; an effect spends what an input chooses
* **`secret`** only sets whether the GM's Secret box starts ticked. The GM decides as they ask, and can run any command secretly too. Asked secretly, nobody is asked: each is answered at once, with the inputs the GM chose for it, or else the first options. What it works out, its rolls, values, messages and the reactions the rules take to its rolls, is for the GM alone, and no seat is offered a reaction to its rolls. What it changes is seen as Visibility says, so content which keeps an outcome from the player keeps it in a value they cannot see (see Secret rolls in docs/engine/visibility.md)

## Asks a player may ask for

A player may want a roll the GM has not called for: to read an NPC while he talks, to look for a trap. An ask which says `players_may_ask` is one a player may **ask the GM for**, as a rest asks for time.

```hcl
ask "check" {
  label           = "Check"
  for             = creature
  players_may_ask = ["ability", "skill", "tool"]
  ...
}
```

* **`players_may_ask`** is a list of the names of the ask's `param`s, in quotes. The player chooses those, from their `options` as the GM does, and gives nothing else: the other params, such as a DC the player is never asked for, are the GM's. Left out, a player cannot ask for it
* **The request waits for the GM**, as a request for time does, and nobody is asked yet. The GM approves it, asking the player's character as they would have asked, with the params the player chose and values of their own over them, changing any of them, or refuses it, saying why if they like. Each is on the Timeline, with the request as its cause (see Asks a player may ask for in docs/engine/gm.md)
* **An automatic GM** (`gm = "auto"`) approves it at once, with the player's choices and the params' defaults for the rest
* **`require`** is checked as the request is made, with the params as they would be, so a request the ask could not run is refused at once, in the ask's own words: a fifth edition game's "Choose an ability, or a skill or a tool, for the check."
* `charming-rpg check` refuses a `players_may_ask` which names a param the ask does not have, a param the player does not choose which has no `default` (the automatic GM runs the ask without it), and one on a `secret` ask, which asks nobody

Held to the Language limits (see Language limits in docs/dsl/language-rules.md): a declared form, a list of names of the ask's own params, a typed reference (7); finite, and read without running anything (1, 6).

`charming-rpg check` refuses an ask without `label`, `for` or `question`, a `question` which reads `input`, a parameter with no `type` or which is an attribute, an input on the map, a `together` which reads `self`, `input` or a field `result` does not give, and `together` without `result`. `answers` is known only in `together`.
