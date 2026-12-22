# Session questions

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

What a game or scenario asks the GM to settle as an evening starts, said as the GM presses Start a session (see Sessions in docs/engine/seats.md, and The GM at the table in PAGE.md). Most gaps between sessions end with a rest, so a fifth edition game asks "Did the party rest since last time?", and a scenario may ask its own, "Has a week passed in the village?".

```hcl
session_question "rested" {
  question     = "Did the party rest since last time?"   # required; plain text
  from_session = 2                                       # optional; whole number, 1 or more

  answer "long" {                                        # one or more
    label   = "Long Rest"                                # required; what the GM reads
    command = long_rest                                  # required; the command run for the party
  }
  answer "short" {
    label   = "Short Rest"
    command = short_rest
  }
}
```

* **A question is asked of the GM**, as the next session starts, with each of its `answer`s and **No**, which is chosen to begin with, and the characters in seats, ticked, for the GM to untick. The GM may skip them all. **Nothing runs unasked**: the session starts, then the `command` of each answer chosen runs on those ticked, as the GM's own command would (see Commands in docs/dsl/commands.md), so it is on the Timeline, sets rules off and asks the GM for any time it needs
* **`from_session`** is the first session it is asked at, 1 if it is left out. A fifth edition game's has 2, as "since last time" has no meaning before the first
* **A game system or a scenario** writes them, in any file of either; they are asked in the order they are loaded, a game system's first. A question asks nothing while a session is being played, and nothing in a world which never starts one
* **An answer's command** is one offered for the whole party (`party = true`), and asks the GM for no value: each `param` has a `default`. `charming-rpg check` refuses an answer which runs another, with the command's name and what to add
* **Not a rule**: nothing reads the answer or the question. It is the GM's reminder, with what does it one click away. What a session gives, and what it settles, are the commands' and the rules'

Held to the Language limits (see Language limits in docs/dsl/language-rules.md): a declared form with named parts and a typed reference (7); a list of answers, nothing repeated or recursive (1); and nothing is computed, so everything can be read without running it (6).
