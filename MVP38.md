# Charming MVP 38 - Discord

**Parked until after shipping**, at the feature freeze of 2026-12-10: what is built of it stays, and no more of it is built before the MVP ships but what a numbered priority under Shipping the MVP in BACKLOG.md names.

**Status: built, not yet tried against Discord itself.** Each decision is taken as recommended, its first option. What is built, and where it differs from this document, is in Implementation Status. It moves into the reference documents once a group has posted to a real Discord with it (see Risks).

A group playing Charming already talks somewhere else, and for most groups that is Discord. This links a world to three of the group's Discord channels:

* **The players' channel**, where what happens in the game is posted as it happens, as a player is told it: "Uugh throws Stone at Rabbit.", "Rabbit's LIF went from 2 to -1.", "Rabbit is Bonked!"
* **The GMs' channel**, where the same is posted as the GM is told it, secrets and all, for other GMs to follow the game without a seat in it
* **The voice channel**, which the world knows of, so the page can offer a way into it. Charming does not join it, and posts nothing to it

Charming posts and does not read: nothing typed in Discord reaches a world. That needs a bot, and is left for later (see Excluded).

It starts on Communication in docs/features/communication.md: "Chat, through an integration with what a group already uses ... rather than built here" and "Roll results, rule outcomes and important events posted into the chat automatically". What is left of it is in Chat and voice: integrated, never built, in BACKLOG.md.

As ever, the engine knows no game, and no group either. Nothing here is in the language, the engine, the world's state or the Timeline. It is the server's, as tokens and layouts are.

Anything not listed here is out of scope (see Excluded).

# Goals

* **A group follows its game where it already talks**, with nothing to install, and no bot to invite
* **The players' channel never says more than a player may know**: no secret roll, nothing unseen, no GM's reminder
* **Other GMs can watch** everything the GM sees, in a channel of their own
* **The GM links a world in the page**, in a minute, without leaving Charming
* **Nothing in the game changes**: a world posts or not, and plays the same, with the same Timeline, either way
* **Discord being slow, down or gone never holds up a world**

# Features

## Linking a world

* The GM opens **Discord** among the world's settings in the page, beside People. They paste a **webhook** for each text channel, and a link to the voice channel, each optional
* A webhook is made in Discord, in the channel's settings, under Integrations, Webhooks, New Webhook, Copy Webhook URL. It looks like `https://discord.com/api/webhooks/1234567890/AbC...`. The page says how, with a link to Discord's own help
* The voice channel is its link, from Copy Link on the channel: `https://discord.com/channels/111/222`
* As a webhook is saved, the server asks Discord about it, which needs no bot and posts nothing. That says the webhook works, and gives the ids of the server and channel it posts to, and the webhook's own name. Discord tells a webhook nothing more without a bot, not even the channel's name, so the page shows the webhook's name, which the group chose, with a link to the channel: "Posts as Charming Table, to this channel" A webhook Discord does not know is refused: "Discord does not know that webhook. It may have been deleted; make another and paste it here."
* **The GMs' channel cannot be the players' channel.** A webhook posting to the channel the players' webhook posts to is refused: "That webhook posts to the players' channel. The GMs' channel must be another, or the players would see every secret."
* A world can be unlinked from any channel at any time, and posting there stops at once
* The players' channel and the voice channel are shown to players, as links. The GMs' channel is not shown to players at all

## What is posted

* **The Event Log, and nothing else.** The players' channel gets each new line of the Event Log as a player with no seat reads it, and the GMs' channel as the GM reads it. What a line says is the content's, as it is in the page, so a game system decides what is worth saying, as it already does
* **As it happens.** Lines are posted as each request to the world ends, in the order they were recorded. One request's lines are one message, so a tick reads as a paragraph:

  ```
  Uugh throws Stone at Rabbit.
  Rabbit's LIF went from 2 to -1.
  Rabbit is Bonked!
  ```

* **Only from when it is linked.** A channel linked in round 30 starts at round 30, and the world's past is not posted. A channel linked again carries on from where it was
* **Nothing is taken back.** An undo is posted as the Event Log says it, "(The GM undid Throw, by Uugh.)", and messages already posted stay, as the Timeline does. An undo of what was all secret is not posted to the players (see Secret rolls in docs/engine/visibility.md)
* **A restart and a new chapter** are posted as the Event Log says them: "(The scenario starts again.)", "(Chapter 2: Next Morning)"
* **Long runs are cut short.** A message holds at most 2000 characters, Discord's limit, so a long tick is split at lines. More than 10 messages behind, for example after Discord was down, one message says what was skipped instead: "(37 lines were not posted while Discord could not be reached. The Event Log in Charming has them.)"

## What the players' channel is told

The players' channel reads as **a player with no seat**: what everyone at the table may know, and nothing that only one player's character can see.

* **Nothing secret**: no secret ask or command, and what it worked out; no trigger firing; no GM's reminder; no secret edit
* **Nothing unseen**: an entity a player with no seat cannot see is named "Something", as in the page (see Visibility in docs/engine/visibility.md). Under fog, that is most of the map
* **Not one seat's view.** Red's player sees the goblin behind the door. Posting as Red would tell Blue's player too, so the channel does not
* That loses something in a game where each seat sees alone. Posting as the whole party, the union of every seat's sight, is better, and needs sight for several viewers at once, which the engine does not yet work out (see A table display seeing as the whole party in BACKLOG.md, and Decisions, 2)

## What the GMs' channel is told

* The Event Log as the GM reads it: every secret roll, what is unseen, and each GM's reminder as it is left
* It is for watching, and Charming cannot see who reads it. The page says so as it is linked: "Anyone who can read this channel sees everything the GM sees, secrets too."

## The voice channel

* **Known, not joined.** The world keeps the channel's link. The page shows **Voice** beside the world's name, for the GM and the players, which opens the channel in Discord, in the app if it is installed
* Charming does not join it, play into it, record it or know who is in it. Each of those needs a bot (see Excluded)
* Kept now so that later work has somewhere to start: who is speaking shown on their token, sounds from Audio Play in docs/features/assets.md, and a "to the table" call for the GM

## When Discord says no

* **Slow or down**: lines wait in order and are posted when Discord answers again. A world never waits for Discord. The GM sees "Discord: 12 lines waiting since 20:14" in the setting
* **Too fast**: Discord limits how often a webhook may post, and says how long to wait. The server waits as long as it is told, for that webhook alone, and posts what built up as one message
* **A webhook deleted in Discord**: posting to it stops, the GM is told in the setting, "Discord no longer knows the players' webhook. Make another and paste it here.", and the world plays on
* **A server with no way out to the internet**: the operator turns posting off (see The operator), and the setting says Discord is not available on this server

## The API

* `GET /api/v1/worlds/{world}/discord`, for the GM: what is linked, never a webhook's address

  ```json
  {"players": {"server": "111", "channel": "1234", "name": "Charming Table", "link": "https://discord.com/channels/111/1234",
               "posted_to": 142, "waiting": 0, "problem": null},
   "gms": {"server": "111", "channel": "5678", "name": "Charming GM", "link": "https://discord.com/channels/111/5678",
           "posted_to": 142, "waiting": 0, "problem": null},
   "voice": {"link": "https://discord.com/channels/111/222"}}
  ```

  `server` and `channel` are Discord's ids, as text, as they are too large for JSON numbers (see Stable maths and determinism over the wire in docs/server/api-server.md). `name` is the webhook's, and `posted_to` the last Timeline entry posted. A channel not linked is `null`
* `PUT /api/v1/worlds/{world}/discord/{players|gms}` with `{"webhook": "https://discord.com/api/webhooks/..."}` links it, and `DELETE` unlinks it. `PUT .../discord/voice` with `{"link": "https://discord.com/channels/111/222"}`
* For a player, `GET` gives the players' channel's `link`, and the voice link, and nothing of the GMs' channel, not even whether there is one
* A notice of kind `discord`, to everyone, when a link changes, and to the GM when a problem starts or ends

## The page

* **Discord** among the world's settings, for the GM: three fields, what each is linked to, its problem if it has one, and how to make a webhook
* **Voice**, beside the world's name, for everyone, when a voice channel is linked
* **Table chat**, beside it, for everyone, which opens the players' channel in Discord

## The operator

* `charming-rpg serve --discord off` turns posting off for the whole server, e.g. for one with no way out to the internet. Links are still kept, and posted to again once it is turned back on
* Only Discord's own addresses are ever asked for (see Design, The webhook's address), so a world cannot make the server send requests anywhere else

# Design

## Where the links are kept

* **Beside the tokens, not in the world file**: `<id>.discord.json`, readable by the server alone (mode 0600), as `<id>.tokens.json` is (see Tokens on the server in docs/server/api-server.md). A webhook's address is a password: anyone who has it can post to the channel. A world file is handed around, to be looked at or to report a bug, and must not give one away
* **Sealed**: the token is sealed in the file by the server's key, `secrets.key`, which a backup never copies, and is in no trace or log (see Discord in docs/server/api-server.md). A restore costs only linking Discord again
* **Not game state**: not on the Timeline, not undone, kept through a restart and a chapter, as a layout is (see Where a layout is kept in docs/page/gm-screen.md). Removing the world removes it
* **What it holds**: for each text channel, the webhook's address, the server and channel Discord gave for it, and `posted_to`, the last entry posted; and the voice channel's link. `posted_to` is written after each post, so a server stopped part way posts again only what it may not have posted

## The webhook's address

* Only `https://discord.com/api/webhooks/{id}/{token}` is taken, and the same at `discordapp.com`, `ptb.discord.com` and `canary.discord.com`, which are stored as `discord.com`. Anything else is refused before any request is made: no other host, no other scheme, no port, no `?` or `#`
* That keeps a world from making the server ask for an address of its choosing, on its network or anywhere else
* The address is never sent back, in any answer, log line or error, to anyone. An error names the channel, not the address
* Tests point the server at a stand-in for Discord on this computer, by a setting only tests can reach, not by a webhook address

## Posting

* **One poster for each linked channel**, a `tokio` task which listens to the world's notices, as an event stream does (see Pushed updates on the server in docs/server/api-server.md). It runs while the world is open, and stops when it closes. A world is open whenever anything happens in it, so nothing is missed. As the world opens, it posts whatever was recorded after `posted_to`
* **What to post is read on the world's thread**, as one job: `Game::event_log_after_for(posted_to, viewer)`, and the last entry, so lines and `posted_to` always agree. Viewer is `Viewer::player(None)` for the players' channel and `Viewer::gm(None)` for the GMs'
* **The post is made off it**, so a world never waits for Discord. Requests use `ureq`, as signing in does (see Signing in in docs/server/signing-in.md), on a blocking thread, with a timeout of 10 seconds
* **Nothing is posted twice, unless the server stops at the wrong moment.** `posted_to` is written once Discord says yes. A server stopped between the two posts those lines again when it opens the world. That is the one case. Missing a line would be worse
* **Discord's limits** come from Discord's answer, never from a number written here: on `429`, wait `retry_after`, then go on. Each webhook waits alone

## What a message holds

* **Text, not embeds**, so it reads the same on a phone, in a screen reader and in Discord's search
* **No one is called.** Every post sends `"allowed_mentions": {"parse": []}`, so a character named `@everyone` calls nobody
* **Markdown is escaped.** A line is the game's text, not Discord's, so `*`, `_`, `~`, `` ` ``, `|`, `>` and `#` are escaped, and a name such as `**Bob**` reads as written
* **Who posts** is the name and picture set on the webhook in Discord, so the group chooses them. Charming does not override them

## The Timeline

Nothing here is on it. Posting reads the Event Log, which the Timeline makes, and changes nothing. A world plays the same, with the same Timeline, whether it is linked or not, and a replay never posts.

# Principles at the Table check

(See Principles at the Table in docs/features/principles.md.)

1. **A GM never has to ask a player for a value**: unchanged. The players' channel gives the GM nothing new
2. **At a glance, and quickly**: the players' channel is what happened, in order, where the group already looks. The GM's setting says at a glance whether posting is working
3. **All the options there are**: linking is in the world's settings, beside People, for the GM
4. **The GM can change or override anything**: the GM links, unlinks and changes each channel at any time. What was posted cannot be taken back from Discord. The GM can delete a message in Discord, which Charming does not stop
5. **Never leave Charming to look something up**: the page says how to make a webhook. The voice channel is one click from the world
6. **Players enter their own rolls**: unchanged. A roll a player enters is posted as any other
7. **Every change is stored as it is made**: a link is stored as it is saved, and `posted_to` after each post

# Language limits check

(See Language limits in docs/dsl/language-rules.md.)

Nothing here is in the language or the engine. Content cannot read a link or post, and needs nothing new to be posted: it already decides what the Event Log says. Limits 1 to 7 are unchanged.

# Implementation Status

Built, in `crates/charming-rpg-server/src/discord/`, `crates/charming-rpg-server/src/api/discord.rs` and `crates/charming-rpg-server/web/discord.js`, as Discord in docs/server/api-server.md, Discord in docs/API.md and Discord on the page in PAGE.md say. Tested in `crates/charming-rpg-server/tests/discord.rs` against a stand-in for Discord, and in `web-tests/tests/discord.spec.js`.

* **A feature, on by default.** Reaching Discord is the `discord` Cargo feature of `charming-rpg-server` and `charming-rpg-cli`. Built without it, links and the voice channel are kept, nothing is posted, and a webhook is refused with "Discord is not available on this server"
* **Twilight, not `ureq`.** Posting and asking about a webhook use Twilight's HTTP client (`twilight-http`), which is asynchronous, so no blocking thread waits for Discord, and which waits out Discord's limits for each webhook alone, as Discord's answers say, retrying a `429` itself
* **Who links**: the GMs' channel, the GM alone. The players' channel and the voice channel, also the keeper of a world with an automatic GM, who has no GM to do it and is told no more than a player
* **The answer** has `unavailable`, why the server posts nothing, if it does not, and each text channel `since`, when its lines began to wait. A `PUT` or `DELETE` answers as `GET` does. `502` when Discord cannot be reached to ask about a webhook, and `409` when the server posts nothing
* **Markdown** is escaped as this document says, and also `\`, `[`, `]` and `<`, so a name is no link and calls up nobody's name. `>`, `#`, `-`, `+` and a number's `.` are escaped only at the start of a line, where Discord reads them, so `LIF 2 -> 1` reads as written
* **One request's lines are one message**, unless requests come faster than Discord answers, when what built up is posted together
* **Skipped lines** are said as "(37 lines were not posted while Discord could not be reached. ...)" after an outage, and "... as there were too many at once" when one request made more than 10 messages
* **A webhook replaced** by another of the same channel carries on from where it was; unlinked and linked again, a channel starts from when it is linked
* **A poster** starts the first time the world is used after its channel is linked, and runs until the world is removed, rather than starting and stopping with the world. It is woken by the world's worker after each request which added to the Timeline, not by its broadcast of notices, so it is never told late
* **Discord down**: tried again after 5 seconds, then twice as long each time, up to a minute
* **Not built**: the page's test links a voice channel and is refused a webhook, but links none, as the page's stack has no stand-in for Discord; and no test posts to a real webhook yet (see Risks)

# Decisions

Each is taken as recommended, its first option.

1. **Webhooks or a bot**: (a) a webhook for each text channel; (b) a Discord bot, invited to the group's server. (a) needs nothing installed and no permissions, and can only post to the channel it was made for, which is all this needs. (b) is needed to read chat, to join voice, or for slash commands (see Excluded), and means an application registered with Discord, a bot token the operator keeps, and permissions the group grants. (a) now does not stop (b) later
2. **Who the players' channel reads as**: (a) a player with no seat; (b) one seat, chosen by the GM; (c) the whole party. (b) tells every player what one character sees. (c) is the best, and needs sight for several viewers, which the engine does not yet have (see BACKLOG.md). (a) says less in a game where each seat sees alone, and never too much
3. **Where links are kept**: (a) a file beside the tokens; (b) the world file; (c) PostgreSQL. (b) would give a webhook to anyone given the world file. (c) needs the server to have sign-in, which a world opened by tokens does not
4. **What is posted**: (a) the Event Log, as it is; (b) a choice of kinds, e.g. rolls and turns only; (c) content declares what is posted. (a) is one source of truth, and a game system already decides what its log says. (b) and (c) add a second idea of what matters. (c) changes the language, for something only Discord needs
5. **When posting starts**: (a) from when it is linked; (b) the whole Event Log so far. (b) posts a campaign's history in one go, into a channel others are talking in
6. **Posting from the past after an outage**: (a) up to 10 messages, then a line saying what was skipped; (b) everything, however long it takes. (b) floods a channel with an evening's play, out of time
7. **Voice**: (a) its link, kept and shown; (b) nothing until a bot can use it. (a) is cheap, gives the table one click into voice, and gives later work its place
8. **Posting's default on a server**: (a) on, to Discord alone, with `--discord off`; (b) off, with `--discord on`. Under (b), every operator must find a flag before any group can use it. Only Discord's addresses can be reached either way

# Excluded

* **Reading Discord**: chat into the world, slash commands such as `/roll`, a player acting from Discord. Each needs a bot (see Decisions, 1)
* **Doing anything in voice**: joining, playing sound, recording, or showing who is speaking
* **Zoom, Teams, Slack and the rest.** The poster is written so that another service is another way to post, with Discord the first. Teams's incoming webhooks are being replaced by Workflows, and Zoom's chat needs an app registered with Zoom, so each is a design of its own
* **A channel for each player**, with what their character alone sees. It needs a webhook for each seat, and is easy to add once the channels here work
* **Pictures, maps and handouts** posted to Discord (see Handouts in docs/features/assets.md)
* **A session summary** posted at the end of an evening (see Session log in docs/features/communication.md)
* **Messages edited or deleted** when the GM undoes something. The Event Log says what was undone, and Discord keeps what was said, as the Timeline does
* **Discord sign-in**, as an identity provider through Dex (see Signing in in docs/server/signing-in.md). It is possible, and separate
* **The TTY and `charming-rpg remote`**, which have no world settings

# Risks

* **A secret posted to the players' channel cannot be taken back.** Everything rests on the Event Log for a player being right. Visibility and Secret rolls in docs/engine/visibility.md, and the review of notices, are what it relies on. The tests read every line posted to the players' channel for every secret in the fog tests' world
* **The GMs' channel is only as private as Discord makes it.** Charming refuses the players' channel, but cannot see who can read any other
* **Discord changes.** Webhook addresses, limits and answers are Discord's. The stand-in for Discord in the tests can drift from Discord, so one test, run by hand, posts to a real webhook
* **A server reaching out to the internet** is new: only signing in did so, to one provider the operator chose. Here a GM chooses the webhook. Only Discord's addresses are allowed, and nothing a webhook answers is shown to anyone but the GM

# Tests

* **The players' channel tells no secret**: in the fog tests' world (`crates/charming-rpg-server/tests/fog.rs`), with secret asks and commands, triggers, reminders and an undo of a secret, every message to the stand-in is searched for each secret, as the fog tests search every answer
* **The GMs' channel is told everything** the GM's Event Log says, in order
* **In order, once**: lines arrive in Timeline order, each once, across Discord being slow, a `429` with `retry_after`, and the server stopping and opening the world again
* **A world never waits**: with the stand-in not answering, actions are taken at full speed, and lines wait
* **Addresses**: each kind of address which is not a Discord webhook is refused before any request is made: another host, `http`, a port, a path out of `/api/webhooks/`, a query
* **The GMs' channel cannot be the players'**: the same channel is refused
* **Never given away**: no answer, log line or error has a webhook's address in it, for the GM or a player
* **Mentions and markdown**: a character named `@everyone **Bob**` is posted with no mentions allowed, escaped
* **Not in the world file**: a linked world's file has no webhook in it, and the Timelines of a linked and an unlinked world playing the same are the same
* **The page**: a test in `web-tests/` of the GM linking a channel against the stand-in, and a player seeing Voice

# Definition of Done

* A group links a world to its players' channel, GMs' channel and voice channel from the page, and plays an evening with the players' channel following the game and never saying more than a player may know
* Discord being slow, down or gone never holds up a world, and the GM is told
* `docs/API.md`, `SERVER.md`, `PAGE.md` and `FEATURES.md` say what is now so, and Chat and voice: integrated, never built, in BACKLOG.md, keeps only what is left

# Suggested order

Riskiest first: what can leak, then what can hold a world up.

1. Where links are kept, the addresses allowed, and asking Discord about a webhook, against the stand-in
2. Posting to the players' channel, with the secrets test, before anything else posts
3. Posting's order, its limits and Discord being down, without holding up a world
4. The GMs' channel, and refusing the players' channel for it
5. The API, its notice, and the page's setting
6. The voice channel's link, and Voice on the page
