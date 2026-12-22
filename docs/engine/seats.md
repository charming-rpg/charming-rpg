# Players and seats

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A world can have several players, each playing one character, and the GM. Who holds a seat is kept by the server, not the world (see Who is who in a world in docs/server/roles.md); the world knows its seats, and what each plays.

## Seats

* A scenario lists the characters which can be played: `players = [uugh, ugga]`. Each is a **seat**. `player = uugh` means one seat, and a scenario gives one or the other (see Scenarios in docs/dsl/scenarios.md)
* A seat is one of the scenario's entities. A library character can fill it (see Library characters in seats in docs/engine/characters.md)
* **A world keeps its own seats**, beside the scenario's `players`, which stays as its author wrote it: as the world begins, the scenario's, in its order, by their keys. Kept in the world file (`seats`), they are put back with the rest of the world by an undo, a stopped tick run again, a restart (to the scenario's, or as the chapter began) and a replay from the Timeline. **The seats in play** are the world's seats but any set aside (see A seat set aside): the turns, the party, `seated()`, rewards for each seat, what the seats see, what the rules play beside them, a session's events and its count, a trigger's "the party", the encounter builder's party and a game's encounter difficulty all read these (`World::seats`, `Game::seats`). Who holds a seat reads every seat of the world, set aside or not (`World::all_seats`, `Game::all_seats`), so a player keeps a seat set aside: the server's seats and members, a library character in a seat, notices, archives and the GM's list of entities
* **A chapter** keeps the world's seats its next scenario names, as it carries their characters, and the seats the world has which its scenario did not name, such as one added in play, after them (see Chapters in docs/engine/worlds.md). A seat set aside stays so, off the maps, and is not moved where the scenario puts it
* The first seat is the one the TTY plays, which has no way to choose another
* `content/scenarios/two_bonk` is an example: Bunny Trouble, for Uugh and Ugga
* `viewer` in panels, views and `visible` is the character of whoever is looking: the one their seat plays, or for a scenario with one seat, that character, for everyone
* Not built: deputies, and handing over a character for a while (see Acting for a player in docs/features/visibility.md)

## A seat set aside

A player cannot come this week. The GM sets their seat aside, and brings it back when they return, with no chapter and no change to the scenario.

* **Set aside** (`{"kind": "seat", "entity": "kit", "change": "aside"}` among edits; People's Set aside on the page): its character leaves the maps, and the turns if it takes part in an Encounter, which is a tick of its own before the edit, as the GM taking it out of the Encounter is, ending its turn if it was up. It keeps everything it has: its values, what it holds, its statuses and abilities. It is no seat in play, so the turns, the party, `seated()` and a session's events pass it over. Its player keeps the seat, and watches, as a seat playing nothing does, told the GM has set it aside. It takes no action, nor does the GM for it: "Kit is set aside for now."
* **Brought back** (`"back"`; Bring back): it is a seat in play again, and stands beside the party: at the nearest free cell to the first other seat in play which is on a map, in that map's tray if that seat has no position there, or off the maps, for the GM to place, if no seat is on one. The GM places it anywhere else as anything is placed
* **Refused**, saying why: a seat set aside already, or brought back when it is not; one playing something else, or played by another seat (see Swap and possession); and an entity which is no seat of the world
* **An edit**, so it sets nothing off: a `seat changed` entry, `aside` or `back`, its target the seat, caused by the `edited` entry, as the moves are. An undo takes it back, and a restart puts the scenario's seats back, none set aside
* **How a game reads it**: through the seats in play. `seated()` leaves a seat set aside out, so a reward given `for_each = seated()`, such as a share of experience, passes it over, and so does a session's `engine.session_started` and the GM's ticks as one ends. What lasts on it, a status's `lasts`, goes on in Game Time as anything's does
* The summary gives `aside`, the seats set aside, to everyone, as the seats are no secret
* Not built: what it does meanwhile, staying at the inn or following along, which is the GM's to say and the game's

## A seat added in play

Someone joins the group at the fourth session. The GM adds a seat for them, a seat of the world and not the scenario's, which the next chapter keeps.

* **Add a seat** (`{"kind": "seat", "change": "add", "name": "Lee"}`; People's Add a seat): a character of the type of the world's first seat, named so, its attributes those its type gives, and the first seat's where its type gives none, for the GM to change, with a key made from its name (`lee`, or `lee_2` where `lee` is taken), the world's last seat, standing beside the party as one brought back does. `{"kind": "seat", "entity": "lee", "change": "add"}` makes an entity there is a seat: it needs a key, which the server names a seat by, and the type of a seat, as `viewer` is a seat's character; one which is a seat already is refused
* **It is a free seat**, as any is: a player takes it, and brings a character of their library into it, or makes one for it with the character maker, as any seat is filled (see Bringing a library character into a seat in docs/engine/characters.md). It cannot be removed, as no seat of the world can. A chapter keeps it, after the seats its scenario names
* **An edit**, setting nothing off: `entity created` and then `seat changed`, `add`, caused by the `edited` entry. An undo takes it back. A restart, which makes the world again from its scenario or its chapter's start, gives it back, with the key and name it had, as edits after the restart on the Timeline (`Edit::NewSeat` with the `key`, or `Edit::Seat` where the world has an entity of that key), so its player, who holds it by its key, still does, and the library character in it is seated again. Seats the chapter began with are there already. A seat set aside is in play again, as every seat is in a world made again

## Sessions

A table meets for a session, then not for a week. The GM starts a session and ends it, each in one step, and each is a tick on the Timeline, by the GM: `SessionStarted { session }` and `SessionEnded { session, played }`, the cause of the events it sends and what they do. Undo takes a start or an end back as it takes back any tick (see Undo in docs/engine/gm.md). As ever, the engine knows no game: what downtime is, and what a session gives, are the content's.

* **Nothing changes until the GM starts a session.** A world in which none has started is in none, and everything plays as before, so existing world files open as they were. Once one has started, the world is always either in a session or between two
* **Starting** is done at any time but while a Prompt or a request for time waits, as starting a chapter is (`Game::start_session_with`, which also says who is here, see Attendance). Its questions, `session_question` (see Session questions in docs/dsl/session-questions.md), are asked first, and the answer's command runs for those ticked once the session has started
* **Ending** names who played: each character in a seat, ticked if its player acted in the session (an action, a reaction, an answer to an ask), and the GM ticks or unticks any, as the table knows who came, and a player who only watched still played. It counts the session for those named
* **The count**: each character keeps a count of sessions played, from 0, carried with it through chapters, as its values are. It is the engine's, not an attribute a game declares, so every game has it and none can get it wrong. The rules read it as `sessions_played(entity)` (see Expressions in docs/dsl/expressions.md). The GM corrects it by ticking or unticking as a session ends, and by undoing an end ticked wrongly; an away session adds to it (see Attendance)
* **The events**: `engine.session_started` is sent to each character in a seat as a session starts, with `trigger.session`, its number, and `engine.session_ended` to each character counted as it ends, after the count is added (see The engine's events in docs/dsl/naming.md), so a game or layer refills on it, rewards it, or levels by it
* **Between sessions** the players may do downtime, what the game marks `downtime = true` on an action (see Actions in docs/dsl/actions.md), such as buying, crafting, training or levelling up, and nothing else: no turns, no fights, no time. A refused one says "Between sessions, only downtime." Whoever asks, nothing else is offered or taken, and a request for time is refused (see Asking and answering in docs/engine/gm.md). **The GM's own tools work as always**: edits, commands, asks, time passing, turns, a chapter, an ending and the map tools, so the GM prepares the next session in the world itself, and what they do is on the Timeline as ever
* **Told to the table**: a session's start and end are lines of the Event Log, "(Session 12 of The Cellar has started.)" and "has ended.", for everyone, so a group's Discord channels, which are posted the Event Log, are told with no more (see Discord in docs/server/api-server.md). Every other member is told on the stream of their own, whatever page they have open (see Told of a session starting in docs/page/module.md, and Your own notices in docs/API.md)
* **Who is here**: the GM's People says who has the world open now, and when someone was last here, from the server's memory alone (see Who is online in docs/server/roles.md). It is the GM's to see, and no part of the game
* Not built: the count carried by a library character back to the library and into another world, a session's own recap, the terminal's commands for a session, and the GM setting a character's count outright (see What MVP 60 left in BACKLOG.md)

## Attendance

Who came to each session, kept with the world (the user, 2026-12-11), so it goes with the world's archive, with each member's id hashed there (see What an archive carries in SERVER.md), and a game's rules can read it.

* **Said as a session starts**: the GM's Start session gives each player of the world (each member who is not a GM, by the server's id for them, which says nothing of who they are), `present` if they have the world open, else `away`, with the seat each holds (`Game::start_session_with`). It is on the Timeline, in the `session started` entry, and kept in the world file, `attendance`, a record for each session with when it started, in real time, for its date alone, which no rule reads
* **Changed by the GM** at any time, as an edit, setting nothing off: `Edit::Attendance`, the session's number and everyone said again, in place of what was said (People's Who is here on the page). Each member is `present`, `late`, which counts as coming, or `away`, and an away member's seat may be `covered`: played by the GM, by another member who is here, or sat out, which the page sets aside as it says so (see A seat set aside). A member named twice, a seat which is no entity of the world, or a seat played by someone who is away, is refused
* **For the rules**: `present()` is the characters of the seats in play at the table at the session being played, or the last one: their players came, present or late, or the GM or another player played them, in seat order, e.g. experience for those present alone, `for_each = present()`. Where no one's attendance was said, as in a world with no members but the GM, or before the first session, it is every seat in play, as `seated()` is
* **A session's date** is when it started, "Session 12, 14 November 2026", as People's Attendance and Who is here say it, in the browser's words for a date. Real time is no input to a result (see Determinism in AGENTS.md)
* **The record across sessions**: for each player, the characters they played, the sessions they came to and how many in a row they have missed, up to the last; the GM reads everyone's, a player their own (`GET .../attendance`)
* **Who ran it**: each session says which GMs ran it, `ran`, by the server's id for each, as the GM who started it, in the attendance and the `session started` entry. The GM may say it again where there is more than one (`Edit::Attendance`'s `ran`, which leaves it as it is where none is given). The record across sessions has a row for each GM, `gm`, of the sessions they ran, where it is asked for with `?gms=true`, which a player is not sent
* **A session played away from Charming**: the GM records one after it, as the next session, already ended (`Edit::AwaySession`): its date, who came, which GMs ran it and which characters played, each counted in `sessions_played` as an ended session counts. It is an edit, setting nothing off, so no `session_started` or `session_ended` is sent and no rule hears of it; the GM runs a command for what a session would have set off. It is refused while a session is being played, as it would take the number of the one being played, and an undo takes it back. Its date is the day it was played, which the server holds to no later than tomorrow, for its date alone: no rule reads it
* Not built: who said they would come, which is a calendar's (see Scheduling sessions: integrated, never built, in BACKLOG.md)

## Acting

* Actions, views, what is near, and looking all belong to the character the request is for. The engine's API takes the character: `Game::seats`, `actions_for`, `submit_as`, `view_for`, `nearby_for` and `summary_for`. Those without `_for` act for the first seat, for the TTY and tests
* **Who cannot act**: an action of a character whose type's `acts` is false is listed unavailable, "<name> cannot act now", with the statuses which stop it (`stops_acting`) and their descriptions where it has them, and refused if sent, with the refusal on the Timeline, unless it says `unable`. The GM acting for the character is refused too, as it is the character's action. A GM's command is not. A held action which fires is dropped, as one whose `when` no longer holds is (see Who cannot act in docs/dsl/entity-types.md). Explain does not yet explain a refused action beyond its reason
* Requests are served in the order they arrive, so outside turns two players can act in any order (see Turns and Encounters in docs/engine/turns.md)
* Time goes on as before: the automatic GM approves each request, and a manual GM answers each one
* A Prompt still stops the whole world until it is answered, as nothing else may happen part way through a tick. Only the character's player, or the GM, can answer it (see Prompts and stopped ticks in docs/engine/rolls.md)
* A stopped tick records its character and who started it, so answering a Prompt reruns it the same way

## Swap and possession

The effects are `play` and `end_play`, and the functions `played_by` and `seat_playing` (see Effects in docs/dsl/effects.md and Expressions in docs/dsl/expressions.md).

A status changes what a character is. Swap and possession change who plays it: two characters exchange bodies, a ghost takes over the guard, a player's character is possessed and the GM runs it for a while. The engine knows no game: what possession is, and what it costs, stays in the content. Who holds a seat does not change: PostgreSQL still says a user holds it.

Two characters exchange bodies for 3 rounds:

```hcl
action "mind_swap" {
  label = "Swap minds"
  actor = wizard

  input "target" {
    type = character
  }

  effect "play" {
    seat  = self
    as    = input.target
    lasts = 3
  }
  effect "play" {
    seat  = input.target
    as    = self
    lasts = 3
  }
}
```

The ghost takes the guard, who is nobody's seat. The ghost's own entity is left standing there, played by nobody:

```hcl
effect "play" {
  seat = self
  as   = entity.guard
}
```

A demon takes a player's character. The seat plays nothing, the GM or the rules act for the character, and the player watches:

```hcl
effect "play" {
  seat = input.target
  as   = null
}
```

* **The Timeline**: `play_started` and `play_ended`, with the seat, the entity, the cause and the reason. No person is named, as with seats (see Who acted in docs/engine/timeline.md)
* **Storage**: the instances are a list in the world file. `Entity` and the SQL tables do not change
* **Every request follows it**: the server works out the character for a request (`seat_of`) and its viewer (`viewer_of`) through the world's list, so every endpoint follows what a seat plays. Offers, claims and take-backs keep using the seat's key. A player is sent a notice when what they play changes (see Seats in docs/API.md)
* **A restart** resets them with everything else

Not built:
* Partial control, e.g. a compulsion to follow one command, with the player still playing under restrictions. It needs restricted action lists first
* A seat playing several entities at once. A seat plays one, and can command others (see Zones in play in docs/engine/maps.md)
* Deputies, and a player handing their character over by choice. These change who holds a seat, not what it plays
* Swapping into a form with no entity: that is a status
* Starting a `play` from the GM's tools on the page. `/edit` can (see Editing the world in docs/API.md)
* Disguises (see Statuses in docs/engine/statuses.md)

### A seat and what it plays

A seat is a character named by the scenario. **The seat is the entity it is named for. What it plays is usually the same entity, and need not be.** A seat plays one entity, or none.

* Each `play` adds an instance to a list in the world. The latest for a seat counts. Ending it leaves the one before, or the seat itself
* An entity can be played by one seat at a time. A `play` of an entity another seat would still be playing fails, halting the tick, as a `move` to a full slot does
* **The `play` effects of one list of effects apply together**, after the others in it have run. So two characters can exchange, and neither finds the other taken. Whether one is taken is judged once all of them are in
* A seat going back to something a later instance has taken plays nothing until it is free. Instances with different `lasts` can do this
* `seat` in an effect names the seat playing that entity, or else the seat which is that entity, so `seat = self` is the right seat from inside another body
* An entity which no seat plays is the GM's, or the rules', as a character with no seat is
* `entity.uugh` stays the seat's own entity, whatever it plays, so rules mean the same with or without a swap

### What stays where

**Everything stays on its entity.** The engine moves nothing with a mind. A body keeps its Conditions, items, attributes, statuses, map position and place in the turn order. A game in which a mind brings its skills with it writes that beside the `play`, with the effects there are, or as a status, which is what `values` is for. So there is no list of what moves, and no list to get wrong.

### Turns and Prompts of a body

* **A turn belongs to the entity.** The seat playing it takes it. A seat playing nothing has no turns, and the game does not wait for it
* An entity nobody plays is treated as a character with no seat. **A body left standing does not hold up the round**, unless the GM runs it
* **A Prompt is asked of whoever plays its character when it is answered**, not when it was raised. A `play` does not cancel one. The GM can always answer (see Acting for a player in docs/features/visibility.md)

### What a player in another body sees

* A player sees as what they play: its views, its sight and its actions
* A seat playing nothing sees as the seat's own entity, with no actions, and the page says who has it
* `visible` is read with `viewer` as what they play, so a body's secrets are open to whoever is in it
* **Map memory stays with the entity which saw it.** A player in the guard does not remember the ghost's map, and gets it back on return

### How a `play` ends

* `lasts`, in Game Time, as for a status
* `end_play`, with the `seat`
* The entity played is removed, which ends every instance on it
* The GM ends it, as an edit
* `engine.control_changed` is sent each time what a seat plays changes, with `seat`, `was` and `now`, so a game can do something when control returns. A GM's edit sets nothing off, so does not send it
* **Back to a library**: taking a character back ends each instance of that seat first, as a tick, as statuses end (see Leaving a world in docs/engine/statuses.md), and it is the seat's own entity which goes back, whatever it was playing
* **Into a chapter**: a chapter ends them all, as a `play` has no definition to carry over
