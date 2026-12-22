# Time

Part of [the Charming Game Definition Language](../../DSL.md), which lists every section.

A game system with Game Time declares it in its `system` block (see Time in docs/engine/time.md)

```hcl
system "uugh" {
  name    = "Uugh!"
  version = "0.1.0"
  kind    = "example"            # optional: "game" (the default), "example" or "test"; see What a game system is for
  # log_rolls = [roll_tag.throw]   # optional; the kinds of roll the Event Log shows with their dice (see Rolls in the Event Log in docs/engine/timeline.md)

  time {
    unit   = "round"        # for views and the Timeline, e.g. "3 rounds"
    event  = round_passes   # emitted by the engine each time one unit passes
    action = 1              # optional, default 0; the time each action takes

    # Optional larger units, each a whole number of the one below, smallest first,
    # for saying a time in words: 4800 rounds as "8 hours". `now` still counts rounds
    larger "minute" { of = 10 }
    larger "hour"   { of = 60 }
  }
}
```

* **What a game system is for**: its `kind` says whether it is a `"game"` to play for months, such as a fifth edition game; an `"example"`, a small game made to try out or teach part of the language, such as Whiskers; or a `"test"`, a fixture the tests play. It is `"game"` if it says nothing, and any other word is refused. It changes nothing in play: the server lists it with each game system, and the page lists games first and the rest under Examples, with a tag on each (see Your characters in PAGE.md)
* **Time in words**: an amount of time is said in the unit and the `larger` units, the two largest which are not nought, "8 hours", "1 hour and 3 rounds"; the header's age of the world is the largest and the one just below it, so "8 hours", not "8 hours and 3 rounds" with a fight's rounds long over (`time.text` in the summary), and in the unit alone where a game declares none. Each `larger` is a name and an `of` of 2 or more, and the names are what a game's own table says, not the engine's. This is only how it is said: `time.now`, `takes`, `request_time` and every stored time keep counting the unit (a calendar, with days and times of day, is not built; see Calendars and times of day in BACKLOG.md)
* **`time.now`** is the Game Time, a whole number from 0, readable in any expression except a function's
* **The GM controls time** (see Time and Turns in docs/features/time.md). Content only asks for it: each action asks for its `takes` (or the system's `action`), and `request_time` asks for more. Requests in one tick become one request, for the largest amount, and long if the request it takes its amount from is. The GM's mode answers: `auto` approves every request at once; `manual` waits for the GM. The scenario's `gm` is the mode a world starts with, and the GM can switch it (see The GM's hands free in docs/engine/gm.md)
* **Each unit of time is its own tick**: Game Time goes up by 1, events scheduled for now are emitted in the order they were scheduled, then the time event, and Passes run until the world settles
* **The time event** has no target and no parameters. A rule on it with `applies_to` runs once for every entity of that type, in entity order (see Ordering in docs/dsl/language-rules.md), so "each round, every angry beast bites" is one rule. A rule on it without `applies_to` runs once
* **`schedule`** puts an event on the Queue, with its arguments worked out now. It is emitted when Game Time reaches it, never early, however many actions are taken
* **`key` and `unschedule`** cancel what is waiting. A `key` is any value, worked out when the effect runs and compared as values are, so `"rest"` is one key for everyone, and `["rest", self]`, a list, is one for each entity. `schedule` and `request_time` may each have one, and `unschedule` with the same key does two things, in this order: every event on the Queue with that key is cancelled, and every request for time asked for with it is withdrawn, which a request waiting for the GM, held or not, loses, so a manual GM is no longer asked and an automatic one does not pass it. Requests are combined into one (see The GM controls time above), and the combined request is made again from those which are left: a fight's round which was merged into a rest's eight hours still asks for its round when the rest is cancelled, and there is no request when nothing is left. What is decided:
  * **An event already emitted** is no longer waiting, so `unschedule` leaves it, and what it did stays done. Nothing is on the Timeline for what was not there
  * **Unscheduled twice** is the same: the second finds nothing waiting, and is not an error
  * **Scheduled again while one waits** adds another, as without a key, and one `unschedule` cancels both, each on the Timeline. A rule which wants one at a time unschedules first, then schedules, with the same key. A key is a name for what to cancel, and not a place which holds one event
  * **On the Timeline**, each event cancelled is an `Unscheduled` entry, with its event and when it was due, and the `unschedule` effect as its cause; a request withdrawn is a `TimeAnswered` entry which says `withdrawn`, with the same cause. Replay and undo give the same world: both are changes to the Queue and the request, which the world keeps
  * **A rule on the event which is cancelled never runs**, so what it would have done is not on the Timeline either; a rule which should no longer run for what has already come due uses its `when`
* **A quiet stretch is passed in one step**: units in which no rule fires and nothing reads the time are not each run, which changes nothing a game can see (see A quiet stretch in Time passing in docs/engine/time.md). A rule which reads `time.now`, or a status's time left, in a `when`, a `becomes` or anywhere its condition is worked out each unit, keeps every unit of a stretch from being skipped, so a rule on the time event reads the time only where it must
* Ending the scenario cancels any request for time
* Using time in a game system without a `time` block is a load error

```hcl
# A rest, which a fight breaks off: its end and the hours asked for are
# cancelled together
procedure "break_off_rest" {
  effect "unschedule" {
    key = ["rest", self]
  }
}

# A scare wears off three rounds later
procedure "startle" {
  param "target" {}

  effect "change" {
    attribute = param.target.STARTLED
    by        = 1
  }
  effect "schedule" {
    event  = calm_down
    target = param.target
    after  = 3
  }
}
```
