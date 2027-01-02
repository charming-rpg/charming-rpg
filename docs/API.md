# Charming API

The Charming engine behind HTTP, for anyone building a client: a web page, a phone app, a GM's screen, or a script. Everything the TTY can do is here, and the GM's commands too. How the server works is in SERVER.md.

Every example on this page was run against `charming-rpg serve`, with the answers shown as they came back. Timestamps are 0 because the server was started with `CHARMING_FIXED_TIME=0`; a real server shows real times.

## Start the server

```sh
charming-rpg serve --content content --worlds worlds
```

```
Charming is serving on http://127.0.0.1:7878/ (the API is under /api/v1, see docs/API.md). Stop it with Ctrl-C.
```

Open that address in a browser to play: the server gives a web page (see The page and the module in docs/page/module.md), which is itself a client of this API. Everything below is what it uses.

| Flag | Meaning | Default |
|---|---|---|
| `--content <dir>` | Where the game systems and scenarios are: `<dir>/systems/<name>` and `<dir>/scenarios/<name>`, as in this repository's `content/` | needed |
| `--worlds <dir>` | Where world files are kept, one `<id>.db` for each world. Made if missing | needed |
| `--listen <address>` | The address and port. `127.0.0.1` is this computer only; `0.0.0.0` lets other computers in | `127.0.0.1:7878` |
| `--token <token>` | The server's own token (see Tokens), of 32 characters or more, e.g. from `openssl rand -hex 32`. `CHARMING_SERVER_TOKEN` does the same, and keeps it out of the list of running processes | none |
| `--idle <seconds>` | How long an open world waits for requests before it is closed. The next request opens it again. `0` keeps worlds open | `600` |
| `--base-path <path>` | Serve the page and the API under a path, e.g. `/charming`, behind a proxy which serves other things beside it. Every path in this document is then under it, e.g. `/charming/api/v1/version`; the root and the path itself send the browser to `/charming/`, and anything else is `404`. Letters, digits, `-`, `_`, `.` and `~` in each part. `CHARMING_BASE_PATH` does the same | the root |
| `--discord on\|off` | Whether worlds post to the Discord channels their GMs link (see Discord). `off` keeps the links and posts nothing. `CHARMING_DISCORD` does the same | `on` |
| `--files <dir or s3://bucket/prefix>` | Where files of pictures and sounds are kept: a folder, or an S3-compatible object store, whose endpoint, region and keys come from `CHARMING_S3_ENDPOINT`, `CHARMING_S3_REGION`, `CHARMING_S3_ACCESS_KEY_ID` and `CHARMING_S3_SECRET_ACCESS_KEY` (see The file store in docs/server/api-server.md). `CHARMING_FILES` does the same | `files` beside the world files |
| `--files-origin <url>` | An origin of their own to serve files from, routed to this server. `CHARMING_FILES_ORIGIN` does the same | the page's own |
| `--tls-cert <file>`, `--tls-key <file>` | Serve HTTPS with this certificate and key, as PEM. `CHARMING_TLS_CERT` and `CHARMING_TLS_KEY` do the same | plain HTTP |
| `--oidc-issuer <url>` | The OpenID Connect issuer users sign in with (see Signing in). `CHARMING_OIDC_ISSUER` does the same | no sign-in |
| `--oidc-client-id <id>` | This server's client id at the issuer. `CHARMING_OIDC_CLIENT_ID` does the same | `charming` |
| `--oidc-client-secret <secret>` | This server's client secret at the issuer. Use `CHARMING_OIDC_CLIENT_SECRET`, which keeps it out of the list of running processes | needed with an issuer |
| `--oidc-ca <file>` | The certificate authority of an issuer with a private certificate, as PEM. `CHARMING_OIDC_CA` does the same | the usual authorities |
| `--oidc-admins <emails>` | The verified emails of the server's operators, separated by commas. `CHARMING_OIDC_ADMINS` does the same | none |
| `--oidc-gms <emails>` | The verified emails of the server's GMs, who may make worlds, separated by commas; operators may too. Anyone else signed in is refused with `403`. `CHARMING_OIDC_GMS` does the same | everyone signed in may |
| `--oidc-allowed <emails>` | Who may sign in, separated by commas: verified emails, and `@domain` for everyone at a domain. Anyone else is refused with `401`. `CHARMING_OIDC_ALLOWED` does the same | everyone the issuer lets through |
| `--oidc-world-tokens` | Let a world's tokens open it on a server with sign-in, where they are refused unless this is given (see Tokens). `CHARMING_OIDC_WORLD_TOKENS=true` does the same | off |
| `--oidc-sign-in-with <ways>` | The ways to sign in to offer, in order, separated by commas: the issuer's connector and a label, such as `google=Google,local=Email`. `CHARMING_OIDC_SIGN_IN_WITH` does the same | one way in, and the issuer offers the choice |
| `--database-url <url>` | The PostgreSQL database for users and their character libraries (see Character library). Use `CHARMING_DATABASE_URL`, which keeps its password out of the list of running processes. The server makes its own tables | needed with an issuer |
| `--max-worlds <n>` | The most worlds one user may make (see Limits for those signed in in docs/server/api-server.md). `0` is no limit; operators have none. `CHARMING_MAX_WORLDS` does the same | `50` |
| `--max-characters <n>` | The most characters one user may keep in their library. `CHARMING_MAX_CHARACTERS` does the same | `500` |
| `--max-streams <n>` | The most event streams one user may have open at once. `CHARMING_MAX_STREAMS` does the same | `20` |
| `--max-connections <n>` | The most connections the server takes at once, event streams among them; another is closed as it arrives. `CHARMING_MAX_CONNECTIONS` does the same | `1024` |
| `--max-makes-a-minute <n>` | The most worlds, archives taken in and library characters one user makes in a minute. `CHARMING_MAX_MAKES_A_MINUTE` does the same | `60` |
| `--max-characters-before-a-world <n>` | The most library characters and unfinished ones together one user may keep until they are a member of a world, who is no operator or GM; they may keep no pictures or sounds either. `CHARMING_MAX_CHARACTERS_BEFORE_A_WORLD` does the same | `3` |
| `--session-secret <secret>` | What sessions are signed with, 32 characters or more. Use `CHARMING_SESSION_SECRET`, which keeps it out of the list of running processes | needed with an issuer |

`OTEL_EXPORTER_OTLP_ENDPOINT`, e.g. `http://tempo:4318`, sends traces of each request, and metrics of what holds up a world, to a collector, such as Grafana Alloy; with no collector named, nothing is sent. `CHARMING_LOG_FORMAT=json` writes the server's log as JSON, a line for each, with the trace each was said in, for a collector to send to Loki (see Traces, logs and metrics in docs/server/api-server.md).

Ctrl-C stops the server. The worlds being played are closed first, so nothing is cut off part way. Each tick is saved as it is committed, so the worlds can be played on with `charming-rpg serve` again, or with `charming-rpg play`.

## Playing from the command line

`charming-rpg remote` plays a world on a server with the same commands, and the same text, as the TTY of `charming-rpg play`, so you can try the API without writing a client:

```sh
charming-rpg remote new bonk uugh morning_bonk --seed 0     # prints the world's tokens
charming-rpg remote play bonk --token <player token>
```

`--server` gives the server's address (default `CHARMING_URL`, or else `http://127.0.0.1:7878`); `--token` and `--server-token` can also be given as `CHARMING_TOKEN` and `CHARMING_SERVER_TOKEN`. `charming-rpg remote worlds`, `charming-rpg remote content` and `charming-rpg remote version` list worlds and content, and show the versions. `charming-rpg remote remove bonk --token <GM token> --yes` removes a world; without `--yes` it removes nothing.

It listens for the world's notices (see Updates), so what other people do is shown when it happens, e.g. `Meanwhile: an answer to a request for time, time passed.`, followed by the world as it is now. With the GM's token, `timeline` and `restart` work, and so do the GM's own commands: `gm approve`, `gm hold` and `gm advance <n>` for time, and `gm cancel` for a Prompt. They start with `gm` so they never hide a game's own actions, such as "Hold Stone". Type `help` for them all.

## Playing in a browser

Open the server's address, then open a world with its id and a token, or make a new one. The page plays with buttons, and the GM's commands appear with the GM's token. The token stays in that browser tab until it is closed. `app.js` and the files after it, in `crates/charming-rpg-server/web/`, is a small example of a browser client, including reading notices with `fetch`, and `map.js` beside it draws what Maps sends.

## Versions

`GET /api/v1/version` needs no token, so a client can check it can talk to a server before anything else:

```json
{"api": "1.136.0", "version": "0.1.0", "commit": "ae48d41ec692e8cfcd7bbd4f7581a8c590221856", "dirty": false}
```

* `api` is the API's own version, in semver. Its major version is the one in the path, `/api/v1`. A new minor version only adds (new endpoints, new fields), so clients keep working; anything which could break a client gets a new major version, at a new path. **Ignore fields you do not know**, so new ones do not break you
* `version` is the version of Charming, and `commit` the git commit it was built from (`unknown` if it was built without git and without `CHARMING_COMMIT`). `dirty` says it was built with changes not yet committed (new in 1.2.0)
* Every answer, errors included, has a `Charming-Api-Version: 1.136.0` header
* Every answer has a `Charming-Build` header too (new in 1.195.0): 16 hex digits naming the build of the page the server serves, which change when any of the page's files or modules do. A client which is not the page may ignore it; the page compares it with the build it came with, to tell its user to reload after an upgrade (see Versions in docs/page/module.md). A file of the page asked for with `?v=` and a stamp it no longer has is `410 Gone`, and not kept
* `charming-rpg --version` shows the same for the command: `charming-rpg 0.1.0 (commit ae48d41), API 1.136.0`, or `(commit ae48d41, dirty)`. `charming-rpg remote` refuses a server of another major version
* **1.364.0** a square area may say where it starts, where that is not its middle (see Areas in docs/dsl/maps.md): `{"kind": "square", "centre", "side", "start"}`, with `start` a point, left out where there is none. It changes what walls cut off, and not what the square covers. A client which draws a square by its `centre` and `side` needs no change
* **1.363.0** an action's area may be stopped by walls (`blocked_by`, see Inputs from a client in docs/dsl/actions.md): the `cells` and `entities` of `POST /maps/{map}/area` then leave out what is cut off from where it starts, and an area's `plan` may have `blocked_by`, a list of text, left out when empty. A client which draws what it is given needs no change
* **1.362.0** every device a user is signed in on is refreshed, where signing in on one ended the others' refreshes (see Keeping a session). A refresh token is good for 30 days, and may be used again in that time, where it was good once. A refresh while another device of the same user's is refreshed waits its turn, and is `503`, to be tried again, if that takes more than 5 seconds. A client needs no change
* **1.361.0** a design's versions say what each changed, by name (see Versions in Designs): `GET /api/v1/designs/{design}/versions` has `changes` on a version, the blocks and rows added, changed and removed, each with `change`, `file`, `kind`, `name` and, for a nested block, `in`, left out where none can be said. `changed` and `lines` are as they were
* **1.360.0** a kind's fields say `seldom`, true for a field which fewer than one row in ten of the game's own table fills, in a table of twenty rows or more (a cell which is empty or the field's default fills nothing), and the kind's sections have the seldom fields together, last, as the folded section `Seldom filled`, in place of where each was (see The Editor's rare fields in docs/page/gm-screen.md). A client which ignores `seldom` still has the section; a field the game says is `folded` is unchanged. A kind's sections are changed by it, for a client which reads them by their labels
* **1.359.0** an open seat may be asked for its level (see An open seat in For a design in docs/page/making-a-character.md): `GET /api/v1/designs/{design}/characters` has `level` where the game's character maker says which attribute is a character's level (`level` of its `choice_process`, see Choice processes in docs/dsl/choice-processes.md), with the `attribute`, its `label`, and its `default`, `min` and `max`, each a whole number or `null` where the type gives none written out, and left out where the game says none; `POST .../seats` takes `level`, a whole number, written in the seat's block as that attribute, `400` outside the range or for a game which says none; an ability may be taught known and not ready (see Abilities in docs/dsl/abilities.md): `POST .../characters/{entity}/abilities` takes `learnt: true`, written in the character's `abilities_learnt`, `400` for a kind with nothing to ready, and `given.abilities` has `learnt: true` for one so taught (left out otherwise), which `DELETE .../abilities/{ability}` takes away from the list it is in; and each ending of `GET .../endings` has `reached_in`, the files whose `end_scenario` names it as the loaded design has it, empty where none does. A client which reads none of these is as it was
* **1.222.0** limits for those signed in (see Limits for those signed in in docs/server/api-server.md): a user who has made as many worlds, or keeps as many library characters, as the server allows is refused with `409` and the numbers (`You have made 50 worlds, the most this server allows; remove one to make another`); making worlds, taking in archives and making library characters faster than a minute's allowance, and opening more event streams than allowed, are `429` with the reason; a world's places are shared, so a player's requests beyond their own share are `503` ("you already have 16 requests waiting for this world") and the GM's are still answered. `GET .../entities` and `GET /api/v1/characters` are paged: `limit` and `after`, and `next` while more follow, and with no `limit` they give up to 5,000 entities and 1,000 characters, so a client which knows no better reads what it did
* **1.117.0** endings made with forms (see The Endings tab): `GET /api/v1/designs/{id}/endings` and `POST .../endings/words` (see Designs), and a parameter's `entity_type` in an offer, for one of an entity type
* **1.116.0** `GET /api/v1/designs/{id}/blocks` has `event_params`, what each event of the design takes, for an `emit`'s `args` to have a slot for each (see Blocks)
* **1.115.0** triggers chosen, not written (see Triggers): `GET .../maps/{map}/triggers` has `offers`, what Add a trigger offers: the events a GM may send, anyone of each kind, the places to move them to, and the prepared encounters; a trigger added takes `who` as `{"type": "creature"}`, and `does`, an event with its `args`, `{"move": 12}` or `{"encounter": "far_hall"}`, and needs no `remind` when it does something or stops them; a `set` takes `who`, `on`, `repeat` and `does` for one the page could have made; each trigger listed has `does`, what it does in words, and `chosen`, its choices, for Edit, and its `who` is as Add a trigger says it, e.g. `"Any character"`, `"Any creature"` or `"Written by hand: …"`
* **1.114.0** `GET /api/v1/worlds/{world}/dice` leaves out a die with `tray = false`, which only the rules throw
* **1.113.0** Taking maps back takes the reminders made on the page on an area, as `trigger` blocks, and says in `left_out` what it does not take; a map as the design has it is left as it is written, and if none changes, no version is saved (see Taking maps back)
* **1.112.0** in `GET /api/v1/designs/{id}/characters`, each draft's `at`, `step` and `steps`, how far it got; a level's draft has `character`, the name of the character it levels; and a draft from a design's character has reached Review, as an edit has
* **1.111.0** a design's characters made with the character maker (see A design's characters): `POST /api/v1/designs/{id}/drafts`, `GET .../characters`, a draft's `design` in `state`, and in `GET /api/v1/drafts`, and finishing a design's draft into the design
* **1.110.0** In `GET /api/v1/designs/{id}/blocks`, a shape for every kind of block, each with `id` and `top`, a child's `shape`, a field's `options`, and `entity_types`
* **1.109.0** `GET /api/v1/designs/{id}/blocks`: what the workshop's blocks are drawn from (see Blocks)
* **1.108.0** `POST /api/v1/designs/{id}/maps/take`: a test world's maps taken back into its design (see Taking maps back)
* **1.107.0** `GET .../maps/{map}/hcl`, for the GM: a map as a `map` block (see Exporting a map in docs/engine/maps.md)
* **1.106.0** Beside a prepared encounter, `GET .../encounter?prepared=` ticks only the seats' characters, not everyone standing by
* **1.105.0** `time_runs` among the GM's edits and in the summary: with a manual GM, time outside an Encounter passes as it is asked (see Time while exploring in docs/engine/gm.md). On the Timeline, `TimeRunsSet`
* **1.104.0** `POST .../turn` takes `now`, the GM bringing a slot up now
* **1.103.0** endings: `GET /api/v1/worlds/{world}/endings` and `POST .../end`, and the summary's `ending`
* **1.102.0** `POST .../encounter` starting a prepared encounter while one runs adds its creatures to it, rather than being refused
* **1.101.0** a command's or an ask's `definition` param with no `options` in the content is offered the game's definitions of its type as `options`, with their `labels` (see Commands)
* **1.100.0** what a creature is worth (see What a creature is worth in MVP44.md): the builder's `GET .../encounters` gives `worth`, a kind's entries each `worth` and `rating`, `POST .../difficulty` gives `worth`, and `GET /api/v1/worlds/{world}/encounter?prepared=` gives `worth`
* **1.99.0** a version's `lines` and `name`, and `PUT .../versions/{revision}/name`; a prepared encounter's `read_aloud` and `treasure`
* **1.98.0** `GET .../entries/{key}/sheet` and `.../sheet/{page}`, one of a kind on its whole sheet; and a field's `refers_to`, the types of the definitions it may name
* **1.97.0** a field of a kind gives `uses_at`, where each block of its `read_by` and `changed_by` is written, and its attribute's `max` and `min` as written; a field nothing labels is labelled from its name, e.g. "XP value" for `XP_VALUE`, and a table's key "Key"
* **1.96.0** the encounter builder (see Designs): `GET /api/v1/designs/{id}/encounters`, `POST .../difficulty` and `PUT .../party`, and `POST .../play` takes `encounter`, starting it at once
* **1.95.0** prepared encounters (see Turns and Encounters): `GET .../encounters` lists a scenario's, `GET .../encounter` takes `prepared` and `leave_out` for its difficulty, and `POST .../encounter` takes them to start one. On the Timeline, a turns entry asking `StartPrepared`, with the encounter, `with` and `leave_out`
* **1.94.0** play-testing a design (see Designs): `POST /api/v1/designs/{id}/play` makes a world from it, a design's `worlds` lists those made from it, and `GET /api/v1/me` marks each with its `design`
* **1.93.0** the chances of dice, for the GM (see Dice and their chances): a world's dice at `GET .../dice`, a pool's chances at `GET .../chances?dice=`, and a roll's at `GET .../timeline/{entry}/chances`, with `"chances": true` on each Timeline entry of a roll which threw dice; and a GM's saved pools, in their library, at `/api/v1/pools` (see Saved pools)
* **1.119.0** the scenario guide and recipes (see The guide and recipes, under Designs): `GET /api/v1/designs/{id}/guide`, `GET .../recipes` and `POST .../recipes/{recipe}/made`
* **1.218.0** a request for time the GM holds stays: `time_request` in the summary and in `GET .../time` has `"held": true` then, and is left out otherwise; `hold` on a held request is `rejected`, and `approve` or `advance` answer it. An encounter ending answers the request for its round, as held, on the Timeline, by `engine` (see Time in docs/engine/time.md)
* **1.221.0** who may do what, from the review of November 2026 (the user, 2026-12-06). Removing a world, replacing its tokens and removing a GM are for the world's creator and the server's operators: another GM is `403`, "Only the GM who made this world, or the server's operator, can remove it", "replace its tokens" or "remove another GM" (see Who is who in a world in docs/server/roles.md). `GET /api/v1/me`'s worlds, and a user's in Users, have `creator`. A server started with `--oidc-issuer` takes no world tokens unless it has `--oidc-world-tokens`: a request with one is `401`, "this server does not take world tokens; sign in, and join the world with an invitation", and `GET /api/v1/auth` has `world_tokens`. Every guide but `help/start` is `401` with no session, and the page signing in and refreshing sets it as a cookie, `charming_help`, for `help` alone (see Guides in docs/page/module.md)
* **1.224.0** a long stretch of time passes in parts (see Time): more than 100 units at once, outside an Encounter, is answered as it begins with the outcome `passing`, `{"kind": "passing", "tick": 7, "amount": 4800, "text": "8 hours"}`, where it was `accepted` once it had passed; the summary, `GET .../time` and each notice on the stream have `passing`, how far it has got, while it passes; a `GET` is answered while it passes, and anything else waits until it has passed. A client which reads only `accepted` as success reads `passing` as one too
* **1.225.0** the page's session in cookies its script cannot read (see Sessions in cookies in docs/server/signing-in.md): with `Charming-Page`, `POST /api/v1/auth/exchange` and `/refresh` answer `user` and `expires_in`, and set `charming_session`, `charming_help` (the guides' copy of the session, before for every client) and `charming_refresh`, `HttpOnly`, `SameSite=Strict`, under the base path, `Secure` on https; `/refresh` takes its token from the cookie when the body has none; `/sign-out` takes them away; a request with the session's cookie and no `Authorization` is read as if it had sent it, `Authorization` winning when both come, and one which may change something needs `Charming-Page` and no other site's `Sec-Fetch-Site` or `Origin`, or is `403`. `GET /api/v1/auth` gives `user` with a session, and `can_refresh` with the refresh token's cookie alone. Every other client is as it was
* **1.229.0** what users send is plain text and held to a limit (see Text users send in docs/server/api-server.md): a drawing's `text`, a GM edit's `reason`, a mark's `text` and `icon` and a trigger's `label` and `remind` are refused with `400` if they hold markup (a `<` which starts a tag, a closing tag, a comment or a declaration) or a control character other than a new line or tab, or run past 500 characters (a mark's icon, 16); a character's, a design's, a saved pool's and a design version's name, and a line or veil, with `<` or `>`. A client which sent none of these is as it was
* **1.230.0** `GET /api/v1/me` gives each world its game system, `system`, the key, and `system_name`, its name, as a character's list does, read from the world's file with its `scenario`, and left out where not known, as a world made before it may lack them (see Who you are)
* **1.231.0** a request for time says who asked for it: `time_request` in the summary and `request` in `GET .../time` have `asked_by`, the names of those whose actions asked or added to it, each once in the order they first did, as the viewer may see them (one they cannot see is left out, so a player is not told a name they cannot know), and `yours`, true for a player whose own character is one who asked; both are left out when empty or false, as for a request no one's action made (a rule's), and in a request from before they were kept. A client which does not read them is as it was
* **1.232.0** the guide's `items` of the `cast` step say `kind`, the key of the definition an entity is made from, and `note`, the `remind` of a trigger in a map labelled with its name (what they are there for), each left out where there is none, for the page's table of the cast
* **1.233.0** the round a fight's turns ask for as it ends says who asked: `asked_by` and `yours` name those who took a turn in the round (`acted`), as the viewer may see them, as for a request their actions made. It was left out before. A client which does not read them is as it was
* **1.234.0** an entity since removed is named, where `ERROR` stood, by its name as the Timeline kept it when it was removed: in an entry's inputs (`potion=Potion of Healing`), its words and its target. One gone with nothing kept says "something no longer here". `ERROR` is left for an expression which failed. A client which does not read them is as it was
* **1.235.0** program words said in the game's words: a thing held in a slot is placed by the slot as words (`whereabouts` of `/nearby`: "Ilse's origin casting", not "Ilse's origin_casting"), the log says "(GM answered no for Brannoc: tactical mind)" and "An unseen creature's turn." where it said the reaction's key and "Something's turn.", and Explain's last part says "Held at its maximum" or "Held at its minimum". A client which does not read them is as it was
* **1.236.0** Add a trigger's Who offers only what stands on a cell itself: `offers.kinds` no longer holds a type only of what a creature holds (a background, a skill, an item carried), and `offers.anyone` names the one type above all the kinds, e.g. `"being"`, which is anyone who steps there whatever side, for a client to start Who at; it is left out where the kinds have more than one top. The design's `known.who_types`, which the blocks' `who` offers, lists the same: types with a token, or of an entity placed with `at`, and their parents. A client which does not read `anyone` is as it was
* **1.237.0** a choose step's options are sorted when there are more than 12: `GET /api/v1/drafts/{id}/steps/{step}/options` lists them by group, as the groups are first met, then by name, before it pages them, where it listed them in the order the game was written in; a shorter list keeps that order
* **1.238.0** a trigger made with a label on the page is named from it, `the_race` and `the_race_2` for a second, and `note_N` only with none (`name` of `/triggers`, and the `trigger` block Take its maps writes); the words of an ending's rewards (`.../endings/words`) say a count with what it counts, "2 × A jade fish to the party's treasure"; and Take its maps leaves out `ambient = 2`, the usual, unless the design wrote it
* **1.239.0** a trigger's `who` written by hand in the text is said as its condition, `"Written by hand: !each.SNEAKING"`, where it said `"Written"` alone (see Triggers)
* **1.326.0** a companion (see Companions in docs/engine/characters.md) is an item with `companion: true`, left out when false, and an empty `holder`, in a finished draft, a library character, an offer, what goes back from a seat and an archive of one, with its own `values`, `of_holder` and `inside`; `GET .../entities` has `companion_of`, the id of the character it goes with, left out for what is no companion. A client which reads neither is as it was
* **1.339.0** a scenario may say how its characters are made (see Characters fitting a scenario in docs/dsl/scenarios.md): `POST /drafts` takes `"world"`, the draft is then made as that world plays the game, its scenario's patches and `character_rule`s included, and its `state` keeps `world` until it is finished; `GET /systems/{system}/creation` takes `?world=` for the module; an option of a step has `preferred`, the reason, and the options list those first; a step has `scenario`, the reasons its scenario gives for it; the draft has `against`, one line for each choice which goes against what the scenario prefers, and a problem has `level` where it is the scenario's starting level; the answer to a library character offered for a seat has `not_fit` (what a scenario requires, which it does not meet) and `against`, as each offer of `GET /worlds/{world}/offers` does; an automatic GM's world refuses such an offer with `409`
* **1.350.0** a user asks the operators to remove their account (see Asking the operator to remove an account in docs/server/signing-in.md): `GET`, `PUT` and `DELETE /api/v1/users/{user}/removal-request` for the signed-in user's own request, `403` for anyone else's; `POST .../removal-request/turn-down` for an operator; `removal_asked` in each user of `GET /api/v1/users`, left out where nothing waits; and `contact` in `GET` and `PUT /api/v1/welcome/words`. A client which reads none of these is as it was
* **1.358.0** an archive's manifest may list, in `needs`, the shared tile sets (`tilesets`) and themes (`themes`) its content names, each a sorted list of names, left out when empty (see Archives in docs/server/api-server.md). `POST /api/v1/archives/look` has a `needs` entry for each, with `what` of `tile set` or `theme`, and `takes` is false where this server's content lacks one; `POST /api/v1/archives` refuses such an archive with `422`, naming every tile set and theme it lacks. The manifest is still format 1, but a server older than this one refuses a manifest which lists them, as it does not know the fields. A client which reads neither is as it was. The names of the shared tile sets, their grounds and walls, and the shared themes are a published interface: one removed or renamed is a breaking change, recorded here (see Tile sets in docs/dsl/maps.md)
* **1.357.0** a game system's archive (kind `system`, see Archives in docs/server/api-server.md) is refused by `POST /api/v1/archives/look` and `POST /api/v1/archives`, whatever `as` says, with `400`, saying that a game system is the operator's to install, with `charming-rpg install`, not a GM's to import. It was refused as not taken in yet
* **1.356.0** a design's file ending `.CSV` or `.TXT`, or in any other case, is kept, as the loader reads it (see Files in docs/dsl/files.md); it was refused with `400`. A client which sends lower-case names is as it was
* **1.355.0** `POST /api/v1/designs/{design}/maps/edit` takes a `trigger` edit, an `add` on `cells` or a `region` (one with `around`, `target` or `action` is `400`), and `GET /api/v1/designs/{design}/maps/{map}/triggers` gives the trigger offers worked out from the design alone, as a world's do (see Drawing on a design's maps). A client which does not use them is as it was
* **1.353.0** `POST /api/v1/designs/{design}/maps/edit`: a design's map drawn on with no world, a GM's edit of its walls, doors, land, areas or light made in a world in memory and answered as the design's files it changes (see Drawing on a design's maps). `GET /api/v1/designs/{design}/maps/doors` gives what the Doors tool can make, as a world's catalogue does. A client which does not use them is as it was
* **1.352.0** house rules changed in play say what they reach in each seated character made by choices (see Characters made before the rules changed in docs/engine/characters.md): `characters` in the report of `POST .../layers/check` and `PUT .../layers`, each `{"character", "name", "lines", "steps"}`, for the GM alone, left out where nothing is reached; and `house_rules` and `house_rules_steps` in `GET .../seats/{seat}/take-back`, left out where the rules reach the character in none. A value of a seated character made by choices which play has not changed follows the new rules, as `changed` says
* **1.354.0** `house_rules` in `GET .../seats/{seat}/take-back` starts with "The game's rules changed, from version 1 to 2." where the game system has been updated since the character was made (its `system_version`); no step is named, and `house_rules_steps` is not changed by it. A client which shows the lines is as it was
* **1.351.0** the trigger offers (`offers` of `GET /api/v1/worlds/{world}/maps/{map}/triggers`) have `recipes`, the labels of the game's recipes, which the page names under Add a trigger as where a trap or a door is made. A client which does not read it is as it was
* **1.349.0** `GET /api/v1/designs/{design}/kinds` and `.../kinds/{kind}` list the design's own rows of a table kind, as they are written, where the design has errors, `unread` says what could not be read, and `yours` has `file` and `line` (see What it may add). A client which does not read them is as it was
* **1.348.0** a refresh the identity provider goes on failing is `401`, "sign in again", after a minute, where it was `502` for ever (see Signing in). A client which signs in again on `401` needs no change
* **1.347.0** a ping takes `"gm": true`, for the GM alone, and is then told to the GM's own windows and no one else (see Pings). A client which does not read it is as it was
* **1.346.0** `start_status` takes `source`, an entity by id or key: who the status is from, as an effect's `source` is (see How long a status has left in docs/engine/statuses.md), whose save DC and the like the status then reads. Left out, it is from nobody, as before
* **1.345.0** a param of a command, ask, offered event or offered procedure whose `options` are a choice and whose `default` works out as `null` has `"blank": true`, left out otherwise: nothing is chosen until the GM chooses, rather than the first of the `options` (see Commands). A client which does not read it is as it was
* **1.344.0** a token in the GM's map has `seated`, true where a player has taken the seat it is the character of (by an account or by a world's token), left out otherwise and for anyone but the GM, so the GM's map tells a played character from a free seat (see Reading a map in docs/page/maps.md). A client which does not read it is as it was
* **1.343.0** a map may say whether free move is on for itself, `free_move` in its `map` block (see Free move in docs/engine/maps.md): the `free_move` of the World summary has `maps`, the ids of the maps which say otherwise than `on`, each `true` or `false`, left out when none does or where the GM has set it, and `POST .../maps/{map}/free-move` is `409` where free move is off for that map; and a reminder may offer a command to run, `command` (see Reminders)
* **1.342.0** a Prompt may be `required` (see Required reactions in docs/dsl/rolls.md): the summary's `prompt` and `GET .../prompt` have `required: true`, left out otherwise, where its reaction cannot be answered no. `POST .../prompt` with `yes: false` and `DELETE .../prompt` are refused for it, with "This cannot be answered no: it has to be made. Answer yes (the GM can answer for the player).", and it goes on waiting; a client draws no No and no Cancel for it. Servers before this never send it
* **1.341.0** an action which the game keeps in sight (`in_sight`, see Actions in docs/dsl/actions.md) has `in_sight: true` in `GET .../actions`, left out otherwise, for a client to list above the fold of what costs no part of the turn
* **1.340.0** what `GET /api/v1/systems/{system}/creation` sends the browser's module is cut down to what making a character can reach: no source spans (`span` is left out of every block and expression, as the module has no source files and says no line), no statuses, layers, patches, outcomes, recipes or the other lists the module never reads, and only the tables, definitions and functions a character's creation, advancement and sheets can name, a fifth edition game's 1.6 MB, 0.21 gzipped, from 15.5 MB, 1.2 gzipped (see What the module is sent in docs/page/module.md). The `ETag` changes when what is sent does, and worlds whose games send the same share one answer. It is for the module alone, as before, and a client which reads it reads a smaller game
* **1.338.0** a random table which says what its roll does (`rolled_by`, see Random tables in docs/dsl/tables.md): its entry in `GET .../tables` has `command`, `{"name": "roll_weather", "label": "Roll the weather", "on": [12]}`, the command to run for it with `POST .../commands`, and `on`, the entities to offer it on, those of its type which are or hold a seated character, or all of the type. `POST .../tables/{table}/roll` is as it was. A client which reads neither is as it was
* **1.337.0** a token has `height`, how far above the ground its type's `token` says it is, in the map's unit as text, `"30"`, and left out when it is 0 (see Height in docs/engine/maps.md); `distance` between entities counts it, so a range, `reach` and an action's targets change for a game which says one. Nothing changes for one which does not
* **1.336.0** the Event Log says a seat's character the GM's edit set down on a map, "The GM placed Nettle Whitlow in the sack store.", in the map's region there which the viewer may see, else "on The cellar.", to those who may see the character (see GM edits in docs/engine/gm.md); no field changes
* **1.335.0** the Event Log says a value the game logs, when the GM's edit changed it, as "The GM set Nettle Whitlow's HP from 2 to 0." and not "... went from 2 to 0.", to those who may see the value (see GM edits in docs/engine/gm.md); no field changes
* **1.334.0** the GM's overlay says what the party knows (see Fog): `known`, for the page's Fit.
* **1.333.0** the Event Log says a GM's edit which gives something to a character or takes it away, or puts a status on or off it, as "The GM gave Bramble Hale Torches.", "The GM took Stone from Hero.", "The GM put Dazed on Hero." and "The GM took Dazed off Hero.", to those who see both (see GM edits in docs/engine/gm.md); no field changes
* **1.332.0** larger units of distance (see Maps in docs/dsl/maps.md): a map has `larger`, the game's `space` `larger` units, smallest first, each `{"name": "mile", "units": "miles", "of": 5280}`, left out where it has none; a distance said in words, a ruler's `text` and what a rule says of a move too far, a sheet's distance, is in the largest two units which are not nought, "1 mile", where it said "5280 feet"; a distance with a fraction is said in the unit alone
* **1.331.0** a command's `options` and `default` may read `self` (see Commands in docs/dsl/commands.md): a parameter which does has `reads_self: true`, and without `?on=` or `?for=` no `options` or `default`; with them, `options` are what holds for every one asked about, in the first's order, `default` the one they all give, and `each`, `[{"entity": 4, "options": [...], "default": ...}]`, each one's own. A client which does not read them is as it was
* **1.330.0** a param of a command, ask, offered event or offered procedure may have an `option_label` (see Asks in docs/dsl/asks.md): its `labels` then say each of its `options` in words, as a definition's names do, and a value not among the options is refused by the words. The `options` are still the values. A client which draws `labels` is as it was
* **1.329.0** a command may run on one entity alone (see `one` in Commands in docs/dsl/commands.md): `GET .../commands` gives `"one": true` for it, left out otherwise, and `POST .../commands` of it on more than one entity of its type is rejected, saying so
* **1.328.0** an error in the rules of an action reaches a player as "cannot be taken now: the game has an error; tell the GM", in `actions`, `actions/choices` and the views' action lists, with no file or line; the GM is still given the error and where it is (see Errors in actions in docs/engine/worlds.md), and an action whose label cannot be worked out is listed by its name, "Cast be understood", not its id
* **1.327.0** a status which holds its target in place, and one carried as an item (see Held in place and Carried as an item in docs/dsl/statuses.md): a `move` edit (`{"kind": "move", ...}`) on an entity a status holds is `halted`, with the status's reason and "Move it anyway to override.", and `"anyway": true` on it moves it all the same; the Timeline's `Moved` entry has `forced`, the reason, where the GM did, left out otherwise; the Timeline says a move "forced by the GM past: ..."; starting a status carried by an item makes the item, and ending it removes the item. A level of an advancement with no class is `""` in `levels` of a library character and a seat. A client which reads none of these is as it was
* **1.325.0** a long request for time may be for up to 1,000,000 units, and not only 10,000 (see Time passing in docs/engine/time.md); the turns may order the slots by a `rank` (see What orders the slots in docs/engine/turns.md): a slot's form has `place.ranked`, its reason, where the game says one, and the Timeline has a turn entry `ranked`, with `who`, `rank`, a list of numbers as text, and `says`, left out where there is none. A client which reads neither is as it was
* **1.324.0** a recipe's question may be answered by dice (see Recipes in docs/dsl/recipes.md): an ask in `GET .../recipes` has `rolled` where it is, `POST .../recipes/{recipe}/made` takes `seed`, and answers with `seed` and `rolled`, each roll made for an ask not answered. A client which reads neither is as it was
* **1.323.0** a random table's row may roll another table (see Random tables in docs/dsl/tables.md): `rolled` in `POST .../tables/{table}/roll`'s answer has `then`, each row the roll went on to choose on other tables, in order, each with `table`, `label`, `total`, `key`, `row` and `said`, empty where it chose none, and `encounters` takes in those they name; a roll's record on the Timeline has `then` in its `table`, and a roll of its own after it, caused by it. A client which reads neither is as it was
* **1.322.0** an open seat made in a design (see A design's characters): `POST /api/v1/designs/{id}/seats` with a `name` writes a plain character of the type the game's character maker makes, named so, into the design's party, and `open` is true on its member in `GET .../characters`; an ability taught (`POST .../characters/{entity}/abilities` with a `definition`, written in the character's `abilities`, `DELETE .../abilities/{ability}` to take it away, `given.abilities` and `gives.abilities` listing what is and what may be, each with a `kind`, what its game calls its kind's list, and `readied`, whether its kind has some only ready), where a character starts (`PUT .../characters/{entity}/start` with `place`, a map's key, and `x` and `y`, a cell of it, written as the character's `location` and `at`, `400` for a place which is no map of the design or a cell outside it, `404` for one who is not a player; `places` in `GET .../characters`, each map with its `key`, `name` and `map`, as the Encounters' places have it, and `starts` on a member with its `place`, `x` and `y`), and what is given with an item: `POST .../characters/{entity}/items` takes `values`, by attribute, e.g. `{"ATTUNED": "true"}`, written in the item's block, each checked as `PUT .../values/{attribute}` checks one (`400` for a value the item's type does not let a GM set), `gives` in `GET .../characters` has `item_values`, by entity type, what each type lets a GM set, each item of `gives.items` its `entity_type`, and a given item in `given.items` its `values`, each a `label` and `value`; and Add a trigger's `offers.kinds` says each kind by its type's own `label` ("Any watchman"), and offers the game's `character` type as `"Any character, seat or not"` beside the seats' `"Any character"`, which a trigger's `who` says the same way
* **1.321.0** a `picture` step may offer the game system's own pictures (see The game's own pictures in docs/dsl/choice-processes.md): its step in `steps` has `offered`, each with `id` (`art:` and the file's name), `image` (the file, drawn from `GET /art/{system}/{file}`) and `label`, left out where it offers none; a portrait may be one of them, `{"picture": {"asset": "art:rope.webp"}}` for a draft, or `PUT /api/v1/characters/{character}/portrait`, kept as that reference, which costs no library room. A character's `portrait` is then `art:...`, its `portrait_url` is `/art/{system}/{file}`, and a world's picture made of it has `source` the same `art:...`. A client which does not read `offered` is as it was
* **1.320.0** a roll whose dice were counted at their highest faces by a roll modifier's `maximise` (see A roll's dice maximised in docs/dsl/rolls.md) has a step of kind `maximised` in its record, saying what was rolled and what was counted, e.g. `"rolled 3 and 5, counted as 8 and 8"`, and each die so counted has `maximised_from`, the face it was thrown as, left out for a die which was not; a die's `face` is the face counted; and an instance of a status which declares `param`s (see A status's own params in docs/dsl/statuses.md) has each in the `stored` of its `StatusStarted` entry, e.g. `"level": "3"`
* **1.319.0** a `choose` step of a draft which says `taken_off` says `taken_for` too, what is chosen in place of what it lists, by name, e.g. `["Shortsword"]` beside `["Dagger"]`, left out where nothing is taken off or nothing chosen in its place (see Choice processes in docs/dsl/choice-processes.md), for Review to say a swap as one. A client which ignores it is as it was
* **1.318.0** a library character in a world, or offered to one, says its `seat`, the key of the seat (see Character library), so a player's page can say which seat a waiting offer is for, and withdraw it with `DELETE .../offers/{character}`. A client which does not read it is as it was
* **1.317.0** a field of a kind says its own node in the graph, `node`, e.g. `"node": "attribute:being.LIF"` (see What it may add, under Designs), left out for a field no attribute declares, as a key: the Editor's Why? opens the graph at it
* **1.316.0** a level's readying said in an edit's `change`: `readied`, the abilities it readies or puts away, each with `definition`, `holder`, `label` and `ready` (true to ready, false to put away), left out where there are none, so a level gained in a world prepares what its Prepared spells step chose (see Advancement in docs/engine/characters.md). A client which reads none of it is as it was
* **1.315.0** a character's portrait is its own (see Character library, and A character's portrait in ENGINE.md): a game system's `picture` step (the step's `kind` is `"picture"`, with `picture` the chosen library picture's id where it has one) is answered with `{"picture": {"asset": "<id of one of your pictures>"}}`, or `{"picture": {"asset": null}}` for later, `400` for one which is not yours or not a picture; a character in `GET /api/v1/characters` has `portrait`, the id of one of its owner's library pictures, and `portrait_url`, the address of its file, both left out where it has none; `PUT /api/v1/characters/{character}/portrait` gives it one or takes it off; a library character in a seat brings its portrait as the world's own picture, and takes back the seat's. A client which reads none of them is as it was
* **1.314.0** an encounter's treasure chosen in the builder, as an ending's rewards are (see The builder's treasure in docs/page/gm-screen.md): the builder's `GET /api/v1/designs/{design}/encounters` gives `rewards`, what the game offers to give, `offers`, `to` and `definitions`, as `GET .../endings` gives them, and each encounter `chosen`, its effects read back as rewards chosen (`[]` for none), or `why` the form cannot show them. A client which reads neither is as it was
* **1.313.0** an act which a reaction stopped as it began is on the Timeline as an `act stopped` entry, with the act's entry number and the attributes of its actor given back, caused by the effect which stopped it (see An action's start in docs/engine/rolls.md); the shapes (`GET /api/v1/shapes`) have `effect.stop_act`, and the action's and the ability's `announces`
* **1.312.0** a trigger may end the scenario (see Triggers): `does` may be `{"kind": "end_scenario", "ending": "escaped"}`, one of the new `offers.endings` (each `name` and `label`), built as `effect "end_scenario" { ending = ending.escaped }` and read back so; `GET .../designs/{design}/endings` has `auto`, whether the scenario's GM is automatic, and each ending `reached`, whether any `end_scenario` of a rule, trigger or the like names it; and a Bring everyone here (and a fight started with the party in it) onto a map with no `entry` places each character near what stands there, in place of the tray (see Placing on a map in docs/engine/maps.md)
* **1.311.0** two holders of one world token never play one seat unawares (see Who plays which seat in docs/server/roles.md): a request, and an event stream, may send `Charming-Holder`, an id the client makes up for itself; a seat another holder plays is `taken` in the seats a token's holder reads, naming it is `409`, and naming none plays the first seat no other holder has; the event stream plays the seat `Charming-Character` names; a token which names no seat is listed, in `token_last`, as the seat it played; and the GM's `DELETE .../seats/{seat}` frees a seat a token played
* **1.310.0** an item which holds others has `inside` (left out when empty): each with its own `holder`, `values`, `of_holder` and `inside`, in what goes back from a seat, in a library character and in an archive of one (see Leaving a world in docs/engine/statuses.md). What the game system has no definition for, and what was in it, is in `left_behind`. A client which ignores it is as it was. And answers kept to requests sent again are kept through a restart (see Requests sent again)
* **1.309.0** a player may ask the GM for a roll (see Asks a player may ask for in docs/dsl/asks.md): `GET .../asks/requests` lists the asks a player may ask for (`offers`) and the requests waiting (`requests`); `POST .../asks/requests` asks; the GM's `POST .../asks/requests/{request}/approve` and `.../refuse` answer one; the summary's `ask_requests` says how many wait; an ask offered says `players_may_ask`; a notice of `ask` says one was made or answered; the world's layout is 56 (see Old worlds in docs/engine/worlds.md). A client which ignores it is as it was
* **1.308.0** what waits says who answers it (see Who answers in ENGINE.md): a Prompt, in `prompt` of the summary and from `GET .../prompt`, has `answers`, `"gm"` where the GM answers (what no seat plays or commands, a seat nobody holds, or a Prompt for the GM alone) or `"player"` where a seat's holder does, left out where it is not known; `seat`, the seat entity which plays or commands who it waits on; and `by`, the holder's name where it is known. A Prompt refusing a tick or an edit no longer begins "Waiting for Tamsin: ...", which read as if Tamsin's player had to answer: it says "Tamsin's question waits: Roll 1d20 for Religion. Answer it first, as only one question waits at a time." (and "The GM's question waits: ..." for a Prompt of the GM's alone)
* **1.307.0** a prepared encounter's treasure given in one press (see An encounter's treasure in docs/dsl/content-layers.md): `POST /api/v1/worlds/{world}/encounters/{encounter}/treasure` (the GM) runs the encounter's `effect`s through the game's rules and answers as a command does, an outcome and `said`, the Log's lines of it; it is `rejected`, saying why, for one with no effects, one not started, and one given already. `GET .../encounters` says of each `rewards` (words, left out if none), `gives`, whether it has effects, `given` and `last`, whether it made up the fight which ended last
* **1.306.0** `way_out_at`, in Read a map, has only the entries which are ways out onto the map `way_out` names: those with no `from`, or whose `from` is that map, and every entry if none is (see Sites in docs/dsl/maps.md). An entry from another map is the way in from there, so it is no longer marked as a way out. A client which reads it is as it was, with fewer cells
* **1.305.0** an invitation may name the seat it is for (see Invitations in docs/server/roles.md): `POST .../invites` takes `seat`, the key of a free seat of a world with several, for a player's invitation only (a GM's, an unknown seat, one with a player and a world with one seat are each refused, `400`, `404`, `409`, `409`), and the invitation in the answer and in `GET .../invites` has `seat`, left out where it names none; `POST /api/v1/join/check` has `seat` and `seat_name`, the character's name, where it names one; joining, either way, gives `seat`, the key of the seat the one who joined now holds, left out where the invitation named none or someone had taken the seat since, when they are let in and choose as any newcomer does. A client which ignores it is as it was
* **1.304.0** a command may say `when` (see Commands in docs/dsl/commands.md), which keeps it from being listed where it is false: `GET .../commands?for=` leaves it out for an entity it is false of, `?party=true` while it is false of every seated character and then gives `fits`, and `?fight=true`'s `fits` leaves out those it is false of; the world's layout is 55 (see Old worlds in docs/engine/worlds.md). A client which ignores it is as it was
* **1.304.0** the `bring` edit takes `leave_out`, a list of entities (by id or key) which stay where they are, and the rest of the seats' characters are brought as before. A client which does not send it is as it was
* **1.303.0** the summary's `turns` gains `places`: for each slot whose creature stands on a map other than the viewer's character's, `{"slot": 2, "map": 7, "name": "Sesk's Hollow"}`, in slot order; `name` is the GM's alone, and `places` is left out where nothing is on a map
* **1.302.0** a command's, ask's or offered procedure's `definition` param with `options` in the content (see Commands in docs/dsl/commands.md) gives the names of those options as `labels`, as one with none has, so a client shows "Bright boon" and not its key; and one given which is not among the options is refused "Trick must be one of Bow, Leap." by name. The options are worked out in the world, as any param's are
* **1.301.0** a kind's fields say `not_copied`, true for a column whose copy is left empty (`not_copied = true`, as a fifth edition game's attack `description`, which is written from the attack's numbers when empty), so a client which makes a copy of an entry leaves it empty. A client which ignores it is as it was. A world's file is layout 54
* **1.300.0** an entity type says what it is: `type_words`, `{"land": {"label": "Whole land", "short": "...", "help": "..."}}`, in the GM's `entities` (for each of its `types`) and a design's guide (for each of its `place_types`), and `words` with the same in each of a design's `blocks`' `types`, each only where the type, or one it extends, says it, and a type which says nothing left out (see Entity types and attributes in docs/dsl/entity-types.md). A world's file is layout 53
* **1.299.0** a `choose` step of a draft with a `default` says `taken_off`, the options its `default` would have started it with which the player chose without, by their names, e.g. `["Chain shirt"]`, left out where there are none (see Choice processes in docs/dsl/choice-processes.md), for Review to say what a kit gave and was taken off. An option of a choose step with a picture has `image_focus` too, the definition's, a number from 0 to 100 for how far down the picture its subject is, left out where it says none (see Definitions in docs/dsl/definitions.md). A client which ignores either is as it was
* **1.298.0** a kind's field of `set(string)` or `list(string)` with `values` in its game system (see Fixed values in docs/dsl/entity-types.md) says them: its `values`, as an enum's, the only items it may hold, e.g. `"type": "set(string)", "values": ["Acrobatics", "Arcana"]`, for a client to offer and to hold what is typed to. A client which took `values` to mean a choice of one, for any type, must now look at `type` too. `charming-rpg check` refuses an item not among them, in a table's cell as anywhere else
* **1.297.0** the party's `gives` (see Given by the GM, in For a design in docs/page/making-a-character.md) lists each type's `items` with what is carried first and what a character was made by after, and says which: an item has `"record": true` where only record holders hold it, and a holder has `"record": true` where the game says `record = true` (see Slots and containers in DSL.md), both left out otherwise. And a row's `holder.order` puts a record holder after all the others, so the GM's world list groups what a character carries before what it was made by. A client which ignores them lists the items in that order
* **1.296.0** `GET .../designs/{design}/endings` has `maps` and `regions` in its `conditions`, `[{"key": "temple", "name": "The temple"}]` and `[{"key": "bone_cage", "name": "The bone cage"}]`, the design's maps (by their entity key) and regions (by name, as `region.<key>`), for a condition to say where someone is; and what a creature may be said of lists first what its token draws, the bar's value and `max` and when it is `down`, so a side which the token only reads to know who blocks whom is no longer first. A client which ignores them is as it was (see Conditions as sentences)
* **1.295.0** a kind's fields say `own_key`, true for a column which is its row's own key by default (`default = key`), asked in no section, and a section says `folded`, true where every field in it says it is rare (`folded = true`), and is listed after the others; an entry of a kind says `of`, whose it is by name, where its name is shared and one row of another table lists it, e.g. `"Bite"` of `"of": "Allosaurus"` (see The editor in MVP44.md). A client which ignores them is as it was
* **1.294.0** `POST .../designs/{design}/play` with `encounter` starts it with the party in it: each seat's character is brought to the encounter's map, as the GM's Bring everyone here does, and takes part, where it started the encounter with those already on its map. A client which ignores it is as it was
* **1.293.0** a Discord channel's state has `lost`, `true` when its webhook could not be read, as after a restore without the server's key, with `problem` saying to link it again (see Discord). A client which ignores it is as it was
* **1.292.0** a picture on what a character is made of (see Card art): an option of a choose step, in `GET /api/v1/drafts/{draft}/steps/{step}/options`, has `image` where its definition has one, a file name in its game system's `art` folder, and a sheet's value, a `row`'s or `stat`'s `value` (a cell) which is an entity of a definition with one, has `image` too, e.g. a class, a species or a background; both are left out where there is none, and a client draws the picture from `GET /art/{system}/{file}`
* **1.291.0** an ending's and a prepared encounter's words are templates, worked out as they are shown, so a renamed character is named as it is now (see Words read as they are shown in docs/dsl/text-templates.md): `GET .../endings` and `GET .../encounters` give `read_aloud`, `notes`, `rewards` and `treasure` worked out, and `problems`, left out where empty, what went wrong working out any, each with where it is written, the part which failed reading `ERROR`; the Timeline's ending lines are worked out as it ends. `GET /api/v1/designs/{design}/endings` gives an ending's words as written, a template's as its text between the quotes, and `templated`, the keys of those which are templates, which `ending` in workshop.wasm takes in `words` and writes back as the language writes them, not as typed text. A client which shows the words only is as it was
* **1.290.0** a world's archive names no member of the server (see What an archive carries in Archives in docs/server/api-server.md, and Taking a world away): in `world/world.db`, each member's id, as the sign-in provider gives it, and each library character's, is replaced by `hidden-` and 24 hex digits, a hash salted for that archive alone, the same for the same person all through it and different in another archive of the same world, so two archives of one world are no longer the same bytes where the world has attendance; the world itself is not changed
* **1.289.0** a library character's notes written between sessions (see Character library): `PUT /api/v1/characters/{character}/attributes/{attribute}` on one seated in a world writes the world's copy, as its player's edit, where it was `409`, and `GET /api/v1/characters/{character}/sheet/{page}` for one reads those values from the world; one only offered is `409` still. `GET /api/v1/ready-made` gives the party of each scenario on the server which was made by the game's choices, `{"scenarios": [{"scenario", "name", "system", "characters": [{"seat", "name", "summary"}]}]}`, and `POST /api/v1/ready-made` with `{"scenario": "...", "seat": "..."}` copies that seat's character into the signed-in user's library as it is, `201` with the character (made by the same choices, its own, `checked`), `404` for a scenario or seat with none (see Ready-made characters in PAGE.md). `GET .../seats` for a GM has `token_last` on a seat a world token played with `Charming-Character` since the server started, seconds since 1970. A client which writes only in the library is as it was
* **1.288.0** who ran a session and a session played away (see Attendance in docs/engine/seats.md): `POST .../session` with `{"kind": "start"}` records the GM who sends it as running it; `{"kind": "attendance", ..., "ran": ["id"]}` says again which GMs ran it, left out to leave it; `{"kind": "away", "started": 1793000000000, "attendance": [...], "played": [4, "red"], "ran": ["id"]}` records a session played away as the next, ended, with its date in milliseconds since 1970 (not more than a day ahead, else `400`), counted for each named, `ran` the sender if left out, refused with a reason while a session is being played; `GET .../session` has `gms`, each `{"member", "name"}`, and its `attendance` has `ran`, each with `member` and `name`; `GET .../attendance?gms=true` has a row for each GM too, with `"gm": true`, for the GM alone (a player is sent none, whatever they ask). A restart gives back the seats added in play, by their keys, so their players hold them still. And an item has `values` and `of_holder`, left out when empty (see Leaving a world in docs/engine/statuses.md): the values it holds of its own which a new one of its definition would not, by attribute, e.g. `"values": {"ATTUNED": {"type": "bool", "value": true}}`, and the attributes which named the character holding it, e.g. `["ATTUNED_TO"]`. What goes back from a seat has them, a library character keeps them and a world makes the item with them, as does importing an archive of a character; one of a type's attributes which the item lacks or cannot hold is in `left_out`. An item which holds others has `inside`, left out when empty, each with its own `holder`, `values` and `inside` (new in 1.310.0); what the game system has no definition for, and what was in it, is in `left_behind`
* **1.287.0** a scheduled event which can be cancelled (see Time in docs/dsl/time.md): on the Timeline, `Unscheduled` (`"unscheduled"`) is a waiting event cancelled, with its `event` and `due`, and `TimeAnswered` has `"Withdrawn"` as its `answer`, a request for time which what asked for it cancelled took back; a request is no longer waiting then, or is made again from the others, with `time_request` as it is
* **1.286.0** the fight which ended last (see Commands in docs/dsl/commands.md): the GM's summary has `last_encounter`, the label of the prepared encounter which began it, e.g. `"The ambush"`, left out if it was started by hand or none has ended; a command's param has `share`, `true` where a whole number is shared between those it runs on, left out otherwise; and a `default` which reads nothing yet, as `last_encounter_worth()` before a fight ends, is left out
* **1.285.0** what the party holds together and what a command says of itself (see The whole party in PAGE.md): a row of `GET .../entities` has `"party_store": true` where its type says `party_store` (see Entity types and attributes in docs/dsl/entity-types.md), left out otherwise; a command has `help`, `party_at` and, asked with `?on=`, `notes` (see Commands)
* **1.284.0** `GET .../maps/{map}/triggers` has `zone_triggers`, for the GM's drops: the triggers of zones on the map, on `"enter"` or `"step"`, which do something or stop whoever walks onto the zone's cells, e.g. a trap's, each with `carrier`, `name` (`type.trigger`), `label` (the bearer's name), `on`, `cells`, `stop` and `does`; one whose `when` is false now, or used up, is left out
* **1.283.0** attendance (see Attendance in docs/engine/seats.md): `POST .../session` with `{"kind": "start", "attendance": [{"member": "…", "here": "present"}]}` says who is here as it starts, and `{"kind": "attendance", "session": 3, "attendance": [...]}` (the GM) says it again, each player of the world by id, `present`, `late` or `away`, and an away player's `covered`, `{"kind": "gm"}`, `{"kind": "sat_out"}` or `{"kind": "member", "member": "…"}`; `GET .../session` gives `members`, each player with `member`, `name`, `seat`, `character`, `aside` and `online`, `free`, the seats nobody holds, and `attendance`, the last session's, with `started` in milliseconds since 1970, and each member's `name`, `seat` and `character`; `GET .../attendance` (any member) gives the record across sessions, each player's `member`, `name`, `characters`, `sessions` (each `session`, `started` and `here`), `came` and `missed_in_a_row`, everyone's for the GM and a player's own for them; and `present()` for the rules. And a world's own seats (see Seats, A seat set aside and A seat added in play in docs/engine/seats.md): the edit `seat`, `{"kind": "seat", "entity": "red", "change": "aside"}`, `"back"`, `"add"` for an entity there is, and `{"kind": "seat", "change": "add", "name": "Lee"}` for a new character of the seats' type (see Editing the world); `aside` on a seat of `GET .../seats`, and `aside` in the summary, the ids of the seats set aside; a player whose seat is set aside keeps it and watches (`watching` in the summary), and an action of a seat set aside is refused, "Kit is set aside for now."; on the Timeline, `SeatChanged`, with `change`
* **1.282.0** the next chapter follows an ending: a chapter's report has `reached`, the ending the last chapter reached, `{"name", "label"}`, `endings`, those the GM may choose it to follow instead, and `follows`, the key of the one it follows, which the scenario reads as `previous_ending()`; `POST /api/v1/worlds/{world}/chapters` takes `follows`, `{"ending": "a_draw"}`, or `{"ending": null}` for none, whatever the last chapter reached, `409` for one neither scenario has (see Start the next chapter); and a summary in a chapter after one which ended has no `ending` until it ends itself; and when the group next meets: `PUT` and `DELETE /api/v1/worlds/{world}/next-session` (its GM) keep and take off a link to the group's calendar, which `GET /api/v1/me`'s worlds and the summary give as `next_session` (see When the group next meets); a world's name where its id was: `POST /api/v1/join/check` says which world an invitation is to, by name, before it is used, and `GET /api/v1/players` gives each world's `name` and a shown character's `world_name`, and `GET /api/v1/things` each test world's `world_name`
* **1.281.0** the GM's own ask, of a die, a roll on a random table or a card drawn from a deck (see The GM's own asks): `POST /api/v1/worlds/{world}/asks/gm` asks for one, of those in `on`, with a `reason` the player reads and who sees what came of it, `seen`; `GET .../decks` lists the decks a card may be asked from; an open ask of one has `what`, e.g. "Roll 1d12", `draws` for a card, and nothing to choose; `GET .../asks/lately` lists who answered one lately, newest first, with the card drawn
* **1.280.0** a point reads the inputs chosen before it: `GET /api/v1/worlds/{world}/maps/{map}/choices` with `inputs` lights a point whose `from`, `range` or `where` reads them, e.g. a wall's end within its length of its start; and of an action asking for two places, it lights the one asked for next, the first not among `inputs`, where it lit the first always, and `POST .../area` covers that one likewise (see Where an action can be aimed)
* **1.279.0** a library character's notes (see Character library): `PUT /api/v1/characters/{character}/attributes/{attribute}` writes what its game says its player writes, `written_by = "player"`, held to what a world's sheet holds it to, and leaves it checked; a character in `GET /api/v1/characters` has `writes`, the labels of what its player writes. A seat in `GET .../seats` has `description`, the scenario's words on its character. And a player renames the character their seat plays, `PUT /api/v1/worlds/{world}/entities/{id or key}/name` (see Sheets), a `renamed` entry by them. A client which uses none of them is as it was
* **1.278.0** an area which asks first: an area's entry in `wants` has `"asks": true` where the game asks something of who it catches, so a client takes it from the server's answer before taking the action though the module previews the area; `POST /api/v1/worlds/{world}/maps/{map}/area` gives `ask`, the question the game puts before the area is taken, from the input's `area` `ask` and who it catches, e.g. "Mira is in the blast. Cast anyway?", left out where the game asks nothing; the browser's module never gives it (see What an area covers); `area` and `choices` take `inputs`, those chosen before the area, as `POST .../actions` is given them (in `choices` as JSON in the query), which the area's `shape`, `range`, `from` and `ask` may read as `input.<name>`, e.g. Confusion's Sphere, which grows with its slot; and the next input of `POST .../actions/choices` has `"asks": true` for an area which asks
* **1.277.0** a player is told why an offer was sent back, on their own stream: `GET /api/v1/me/events` gives a notice of `kind` `offer_sent_back` to the offer's owner, with `world`, `name`, `scenario`, `character` (its id) and `message`, in words, with the reason, and no `session` (see Your own notices)
* **1.276.0** a world's name (see A world's name in SERVER.md), one imported taking a free one, and an entity's `description` in `GET .../entities/{id}` (see Items in PAGE.md): `POST /api/v1/worlds` takes `name`, and answers it; `PUT /api/v1/worlds/{world}` (its GM) changes it; the summary, each world of `GET /api/v1/me` and a session notice say it, and `GET /api/v1/worlds` gives `names`. A client which reads none of them is as it was
* **1.275.0** the design's own, each with its kind: `GET /api/v1/designs/{design}/kinds` gives `yours`, each of the design's own once, with its `key`, `name` and `kind`, the narrowest kind which holds it, e.g. `monsters.humanoid` (see What it may add)
* **1.274.0** a kind's entries say which kind within it holds each: `GET /api/v1/designs/{design}/kinds/{kind}` gives an entry `within`, e.g. `monsters.dragon`, left out when none does (see What it may add)
* **1.273.0** kinds within kinds: `GET /api/v1/designs/{design}/kinds` gives one with `parent`, its parent's id, and `narrows`, the values its entries have by field, its id its parent's and its name, e.g. `monsters.dragon` (see What it may add)
* **1.272.0** the Editor's kinds in groups: `GET /api/v1/designs/{design}/kinds` gives `groups`, in the order the game's `workshop` blocks write them, and a kind its `help`, `often` and `group`, its `label` the workshop's where it gives one (see What it may add); and each of the blocks' `types` its attributes' `helps` (see Blocks)
* **1.271.0** an action which walks and `spends` a budget which fills again as a turn starts, such as a fifth edition game's Move, lists it in `costs`, with `amount` "0" as the path chosen later decides how much, so a client groups it under that budget's heading (see Actions listed by what they cost in docs/engine/worlds.md)
* **1.270.0** a player's Explain has no `formula`: a derived value's formula as the author wrote it is the GM's alone (see Explain), the player being told the parts, `terms` and `reads`
* **1.269.0** a player's `GET .../actions` lists, out of turn, what is refused as unavailable, with whose turn it is, "It is not your turn. It is Goblin warrior's.", and with a GM who answers by hand lists each live with a `note`, "Not your turn: the GM is asked to allow it", as the engine refuses or asks (see Out of turn in docs/engine/turns.md); the summary's `turns` has `next`, the slot after the one up which someone can take, skipping, e.g., a dead creature's (see The order of turns); and a turn order's forms mark On deck as `next` does; the roll of an ask the GM asked secretly can be decided (see Deciding a roll), and a value it fed is explained with "the roll decided by the GM". A fifth edition game's `check` ask has `ability`, `skill` and `tool` params, and its `tool_check` ask is gone: its `tool` is one of `check`'s
* **1.268.0** the user's own stream, `GET /api/v1/me/events`, which tells a member of a world that a session of it started or ended, on whatever page they have open (see Your own notices, under Updates); `GET /api/v1/me` gives a world its `session` while the GM has started one; `GET .../session` has `questions`, what the game or scenario asks the GM as the next session starts (see Session questions in docs/dsl/session-questions.md); the Event Log says "(Session 12 of The Cellar has started.)" and "has ended.", so the table's Discord channels are told too; and who is online (see Who is online in docs/server/roles.md): a `presence` change to the GMs' world stream when a player's first stream opens, and when their last has been closed three seconds, and `online` and `last_here` in `GET .../members` and in the GM's `GET .../seats`
* **1.267.0** the GM decides a roll: `GET .../rolls/{entry}/decide` says whether the roll at that Timeline entry can be decided, and its grades if it is graded, and `POST` decides it (see Deciding a roll). `RollDecided` is new on the Timeline
* **1.266.0** the Timeline's entries have `words`, as the table says them, or `"quiet": true` if they change nothing it would name (see Timeline); the Explain of a value names its sources by their labels
* **1.265.0** a `text` step of several lines, such as a backstory: a draft's step has `"multiline": true` (see Drafts), and keeps new lines as a note does
* **1.264.0** what a game says of its commands, inputs and actions (see Commands in docs/dsl/commands.md, Several inputs in docs/dsl/actions.md and Actions in docs/dsl/actions.md): a command offered on a creature in a fight (`fight = true`) has `"fight": true`, and `GET .../commands?fight=true` lists only those, with `fits`, for each, the ids of those taking part it is for; an option of an input, an action listed for one, and an option of a Prompt's input have `ask`, a question to put before it is taken, left out where the game asks nothing; an action which the game calls housekeeping has `"housekeeping": true`, left out otherwise
* **1.263.0** the soft lock until a user's first world (see Limits for those signed in in docs/server/api-server.md): a user who is no operator or GM, and has never been a member of a world, is refused with `409` a library character, an archive of one, or a draft beyond 3 together ("You can keep 3 characters until you join a world: ask your GM for an invitation"), and any picture or sound for the library ("You can keep no pictures or sounds until you join a world: ask your GM for an invitation"); finishing a draft is not another. `GET /api/v1/auth` with a session says `locked_to`, the 3, while the lock holds, so a page says it first
* **1.262.0** an offer has `summary`, its sheet's one line about the character, as a library card has it, if its game's sheet has one; and `GET /api/v1/worlds/{world}/offers/{offer}/sheet/{page}` (the GM, or the world's creator) reads an offered character on its game's sheet, `-` for the first page, read only, `404` for what is not waiting
* **1.261.0** the graph of a design answers one more question, `own=true`, with `steps` (1 if not given, at most 8): each block written in the design's own files, and what is within that many wires of any of them, either way, with every wire between them, so a game too large to draw whole opens on what its GM wrote and the game system's one step out; it is `400` with `focus`, `from`, `to` or `roll`, and on an installed scenario's graph; and a design's Endings, `conditions` offers, for who, the scenario's own entities which no creature carries (not a character's skills, kit or items), and for what, the attributes the game labels, if it labels any of that type (all of them if none), with what the type's `token` shows or reads, as hit points and being dead, first
* **1.260.0** `PUT /api/v1/welcome/words` takes an optional `version`, the page's `version` as read, and is `409` if it is not the page's now, so a change made from words read before another operator's change cannot overwrite it; without it, the change is made on what is there
* **1.259.0** small races closed: a signature is kept only if its agreement is still not retired, its key still not removed and the signature it countersigns still there, as it is stored, so what changed between the checks and the insert is `400` (retired, key removed) or `404` (the signature taken away, as its signer was removed), where a signature could be stored or a countersignature fail with `500`; the 50 agreements of a world are counted as one is added, so two at once cannot pass it; `PUT /api/v1/welcome/words` is `409` if the words were changed by another operator since this one read them, and records nothing; and the party of a design (`GET /api/v1/designs/{design}/characters`) has `summary` for a character written by hand too
* **1.258.0** text users send, `plain_text`, refuses what cannot be seen and may change what it seems to say, as a note, a reason or an agreement's text is held to (see Text users send in docs/server/api-server.md): a bidirectional override or isolate (U+202A to U+202E, U+2066 to U+2069), a zero-width space, non-joiner or no-break space (U+200B, U+200C, U+FEFF) and a zero-width joiner which does not join two emoji, `400`; an agreement's title and a key's label are one line, `400` with a new line; and a least age, in `PUT .../safety/age`, `PUT /api/v1/welcome/words` and an age said to `POST /api/v1/welcome/read`, is refused with "from 1 to 99" for any number out of range, however large
* **1.257.0** limits on what a GM or a user sends: the encounter preview, `GET .../encounters/current?prepared=`, refuses a `counts` start refuses, `400` with its words (more than 100 of a creature, or one with no number to set); a `site` edit's key is plain text of at most 100 characters, its `label` and `note` plain text of at most 500, and a map has at most 200 sites; and `POST /api/v1/keys` refuses a user's 101st key, those removed counted. A client which sends none of these is as it was
* **1.256.0** only whoever looks after a world is told who signed its agreements (see Agreements): `GET .../agreements` gives a player, and a world's token's holder, `signed_count` and `member_count` of each agreement, a signed-in player's own signature alone, and no other signer's name, id or statement, nor `unsigned`; the GM and the world's creator are told all of it, as before, with the counts besides
* **1.255.0** a tile set's pictures by the stamp of their bytes, and their small copies (see Tile sets): each address in `GET /api/v1/tilesets` ends `?v=<stamp>`, and a picture asked for by its current stamp is sent `Cache-Control: public, max-age=31536000, immutable`, as the page's files are; a ground gives `small`, its pictures' small copies, where each has one, at `GET /api/v1/tilesets/{set}/small/{file}`
* **1.254.0** a game system in `GET /api/v1/content` has `kind`, `"game"`, `"example"` or `"test"`, as its `system` block says (see What a game system is for in DSL.md); `"game"` where it says nothing, and left out of one which does not load
* **1.253.0** The Endings tab's `definitions` offers its kinds in `new` the nearest to the type first, as `to`'s `new` does (see The Endings tab); Take its maps takes out what the GM removed in the test world (see Take its maps)
* **1.252.0** a table's agreements, recorded word for word and signed with keys (see Agreements, and Agreements recorded and signed in MVP62.md): `GET`, `POST` and `DELETE /api/v1/keys` for a user's keys, and `GET` and `POST .../agreements`, `DELETE .../agreements/{agreement}`, and `POST .../agreements/{agreement}/statement` and `.../signatures` for a world's
* **1.251.0** Safety and privacy, the first sign-in page (see Safety and privacy, and The first sign-in page in MVP62.md): `GET /api/v1/welcome`, `POST /api/v1/welcome/read`, and, for operators, `GET` and `PUT /api/v1/welcome/words`; each user in `GET /api/v1/users` has `welcome`, whether they have read it as it is now; a scenario's `min_age` in the content's list, the workshop's designs and a next chapter's scenarios; and a world's least age, `age` in `GET .../safety`, set by `PUT .../safety/age` (see Safety tools)
* **1.250.0** a slot, a container and a view may have a `label` in the game (see Entity types and attributes, and Panels and views, in DSL.md): wherever a slot or container is said, `label` of a `holder`, the `holders` of the catalogue, a party's `holders`, and whereabouts and the Event Log in words, it is the label where the game gives one, its key in words where not; `GET .../views` has `label` for each view. And an answer over 1 MB to a request with an `Idempotency-Key` is given whole to its first sender, and a request sent again is `410` saying it was done and its answer was too long to keep, where both were `500` (see Requests sent again)
* **1.249.0** a seat has `summary` (`GET .../seats`), its sheet's one line about its character, as a library character's card has it, where its game's sheet has one and the asker may see the character; and taking a member out of a world (`DELETE .../members/{user}`) sends a notice with `seat` among its changes, which ends the removed member's stream at once (see Updates)
* **1.248.0** The Endings tab's `to` offers fewer kinds in `new` (see The Endings tab): not a creature which takes part in Encounters, the nearest to the type first
* **1.247.0** New item... offers numbers (see The Endings tab): each of `definitions`' `new` has `fields`, the numbers its type declares, each `name`, `label` and `default`
* **1.246.0** `start_status` takes `until`, `"turn_start"`, `"turn_end"` or `"next_turn_end"` (see How one ends in docs/dsl/statuses.md): the status ends with a turn of its target, as `ends_on` does, beside `lasts`; a game with no turns halts it. An instance's `ends` is in a world's file
* **1.245.0** a turn the rules took, in `by_rules`, has `nothing` when it did nothing, why in game terms (see What the rules did, said in docs/engine/gm.md). A client which does not read it is as it was
* **1.244.0** wandering creatures (see Random tables): `POST .../tables/{table}/roll`'s `rolled` has `encounters`, the prepared encounters the row chosen names, for the GM to start
* **1.243.0** a random number of creatures in a prepared encounter (see Prepared encounters): a creature listed by `GET .../encounters` has `dice` where its `count` is rolled as it starts, `GET .../encounters/current?prepared=` takes `counts`, and `POST .../encounters/current` takes `counts`, the GM's number of each
* **1.242.0** random tables (see Random tables, under Playing, and Random tables in docs/dsl/tables.md): `GET /api/v1/worlds/{world}/tables` and `POST /api/v1/worlds/{world}/tables/{table}/roll`; a roll's record on the Timeline may have `table`. A client which reads neither is as it was
* **1.241.0** a route's cost said as time: an action's `wants` has `"counts": "time"` for a path whose cost is Game Time (see Inputs from a client in docs/dsl/actions.md), and the summary's `time` has `larger`, the game's larger units, smallest first, each with how many of the smallest it holds, `[{"unit": "minute", "of": 10}, {"unit": "hour", "of": 600}]`, so a client says it as the game does; and Read a map gives `way_out_at`, the cells a player comes out from. A client which reads none of them is as it was
* **1.240.0** sites (see Sites, and Sites in docs/dsl/maps.md): Read a map gives `sites` and `way_out`; `POST .../maps/{map}/sites/{site}/enter` and `POST .../maps/{map}/leave` go in and come out, and the `site` edit adds, moves, finds, hides and removes one. A walk's entry may say who walked `with` it and who was `left_out`; the Timeline has `site entered`, `site left` and `site found`, the last for the GM alone
* **1.226.0** a member's role in a world, whether they created it, and who holds each seat are kept by the server once read, and let go of as soon as it changes any member, so a session's request, and an event stream at each notice, need not ask the users' database: while the database is down, a world whose members were read since one last changed goes on answering sessions, where it answered `503` (see Who is who in a world in docs/server/roles.md)
* **1.227.0** a GM can remove a world's picture or sound, `DELETE /api/v1/worlds/{world}/assets/{asset}` (see Pictures), refused with `409` and what uses it while it is shown, a portrait, a layer's picture or playing; the summary's `seat`, the key the asker plays from, and each row of `GET .../entities` has `number`, which of its name it is where several share a name and a place, so a client need not read every seat, nor number names itself; an apply of an edit request which the world does not answer in time is `503`, and the edit is applied or put back once the world answers, never twice (see Apply an edit request)
* **1.228.0** not used: the number was held for a change which went in with another number, so the versions go from 1.227.0 to 1.229.0 and nothing was changed at 1.228.0 (found from the history, where no commit sets it, names it or documents it)
* **1.220.0** the summary's `time.exact` is the world's age with every unit which is not nought, in the game's words, `"8 hours and 3 rounds"` or `"1 hour, 4 minutes and 5 rounds"`, for a tooltip, where `time.text` keeps the largest two adjacent. An option of a creation step which costs nothing, e.g. a weapon a class's kit gives, has no `cost`, where it had `"0 gp"`
* **1.219.0** a status with a time left has `left_text`, that time in the game's words, as its larger units say it: `"10 minutes"` for `left` 100 of `round`, or `"3 rounds"`, for a client to show a player in place of `left` and `unit` (see Statuses in docs/engine/statuses.md). The summary's `time.text` says the world's age by its largest unit which is not nought and the one just below it, `"8 hours"` for 8 hours and 3 rounds, where `now` stays exact. The Endings tab's `conditions` give a text attribute `seen`, what the world's entities of the type hold for it, as a side's name, left out above twelve
* **1.217.0** sessions (see Sessions, under Playing, and Sessions in docs/engine/seats.md): `GET` and `POST /api/v1/worlds/{world}/session`, and the summary's `session`
* **1.216.0** a field of the workshop's shapes may take `corners` (see Blocks, under Designs): a wall's `points`, its corners or on a hex map its edges, in place of `list`
* **1.215.0** a field of the workshop's shapes may take `cells` (see Blocks, under Designs): a ground's, terrain's or region's `cells`, points and `rect(from, to)`, in place of `list`
* **1.214.0** a design's maps (see A design's maps, under Designs): `GET /api/v1/designs/{id}/maps` gives each map of the design as the GM would read it in a world made from it, for the workshop's pictures of them
* **1.213.0** the whole party's commands (see Commands): `GET .../commands?party=true` lists those which run on every character in a seat, and a command offered for the whole party has `"party": true`
* **1.212.0** an ending's Likely when chosen (see The Endings tab): `GET /api/v1/designs/{id}/endings` has `conditions`, what a condition may say, and `definitions`, the kinds New item... may make, and a parameter of a definition of a type has `definition_of`
* **1.211.0** time in the game's words (see Time in docs/dsl/time.md): the summary's `time` gains `unit`, the game's smallest unit in the singular, e.g. `"round"`, which `now` counts, and its `text`, and every amount of time said in words, is in the larger units the game declares, e.g. `"8 hours"` for 4800 rounds, where it said `"4800 rounds"`; `turns` gains `down`, those of `slots` which the game's token says are down, e.g. dead, and a request for more time than a GM passes without being sure says its `limit_text` too, the limit in the game's words; a turn's `order` names a slot the viewer cannot see `"An unseen creature"`, not `"Something"`
* **1.210.0** an action listed says what it costs: `costs`, each with its `attribute`, `label`, `amount` and, for a budget which fills again as a turn starts, `turn` (see Actions listed by what they cost in docs/engine/worlds.md); one with no cost has none
* **1.209.0** the page's waits are traced from the click to the view presented (see The page's measures): any request may carry `traceparent` (W3C Trace Context), and the server's span of it is then within the page's, in its trace, which a failure's reference names; a wait may give its `trace`, `span`, `start` and `parts`, a long task its `by`, `script`, `trace`, `parent`, `span` and `start`, a failure its `trace`, and a batch its `now` and `sender`; the waits `maker.finish`, `seat`, `workshop.tab`, `workshop.save`, `gm.tab`, `dialog` and `encounter`; and on a server which needs no token, each `sender` is counted apart
* **1.208.0** what the page measures of a person's waits, and how it fails, sent back to the server, which counts them beside its own (see The page's measures): `POST /api/v1/telemetry` and `POST /api/v1/worlds/{world}/telemetry`, answered `204`
* **1.207.0** a game system's rules for the browser's module (`GET /api/v1/systems/{system}/creation`) have an `ETag` and `Cache-Control: private, no-cache`: a client which sends it back in `If-None-Match` gets `304` and no body while the game system and its Content Layers are unchanged, where a fifth edition game's were sent whole, 1.6 MB gzipped, each time the maker opened
* **1.206.0** a failure on the server gives as its reference the request's trace, 32 hex digits, where the server sends traces, in place of a number, so its operator finds the trace from what a user reports (see How answers look, and Traces, logs and metrics in docs/server/api-server.md)
* **1.205.0** a request for time may be `long`, asked for at length on purpose, such as a rest (see Time passing in docs/engine/time.md): `request` in the summary's `time_request` and in `GET .../time` has `"long": true` then, and is left out otherwise; approving a long request never answers `409` with `not_sure`, whatever its size, and more than 10,000 units is still refused
* **1.204.0** `POST .../turn` takes `refuse`, `{"kind": "refuse", "entry": 52}`, for an action refused for being out of turn, and the Timeline has `Refused` among a turn's entries; an action refused out of turn is no longer in `refused` once its turn ends; an action unavailable for a cost it cannot pay says "Resolve: needs 1, has 0", not "Needs 1 Resolve, has 0"; a prepared encounter a rule starts leaves the GM a reminder with its `read_aloud`
* **1.203.0** an imported world says who played which seat: `POST /api/v1/archives/look` gives `becomes.seats`, and Import's answer `seats`, each `{"key", "name", "played_by"}` from the archive's `world/seats.json`, for the GM to invite them again, and each seat is still free; a design's check leaves out the game system's findings of the graph (an event its rules hear and nothing sends, and the like), which its GM can neither find nor change, and a scenario which declares a `recipe` is an error, as only a game system declares one
* **1.202.0** `GET /api/v1/drafts` gives, for an edit of a seated character, `world`, the world it is for, and `requested`, true while it waits for the GM, so a player's page stops offering a level it has sent; a reminder has no `when` before any Game Time has passed, where it said "Round 0"
* **1.201.0** a design's guide and the GM's `entities` give `units`, what the game's maps measure in, so a new place's Scale says "feet per cell" and not "game units" (see Adding a place in docs/page/gm-screen.md)
* **1.200.0** the player's Event Log and journal are paged (see Event Log): `GET .../log` takes `limit`, a number of Timeline entries, and gives `next` while more follow, and with no `limit` gives the newest 1,000 entries, not every one; a journal's `?limit=` is kept to 1,000, and with none gives its latest 1,000 lines. An edit sent back, by the GM or by the rules, sends the `seat` notice, so its player's windows read again at once. The Timeline's actor for a character a player brought into a seat is that seat's key, not `GM`
* **1.199.0** an offer made to a seat waiting for the GM, refused or taken back by its player or the GM, and sent back by the GM each send the `seat` notice, as accepting one and taking a character back did since 1.191.0, so the GM's list of offers and a player's page are read again, with no reload (see People in docs/page/playing.md)
* **1.198.0** a library character replaces a seat's own character whole, which it was merged with (the play-test of 2026-12-02): nothing the pre-made character held from a definition, learnt or was made by stays, and a value the character has not is its type's default, not the pre-made character's; an offer, and the answer to bringing one, say what goes in `replaced` (see Bring a library character). An edit or level whose application the game's rules halt on, as the GM applies it, goes back to its player with why, and the GM's answer is `rejected`, saying so in the game's terms, where it was `halted` and stayed waiting
* **1.197.0** once the scenario has ended, `GET .../commands` lists no commands and no asks, as a command or an ask is refused then (see Commands in docs/engine/gm.md)
* **1.196.0** a definition drawn by its type's `card` for the GM's pickers: `GET /api/v1/worlds/{world}/definitions/{definition}/card` and `GET /api/v1/designs/{design}/definitions/{definition}/card` (see Definitions drawn as options); a sheet beside the steps reads `draft.advancing` (see Sheets in docs/dsl/sheets.md)
* **1.195.0** the page and the server in step: every answer has a `Charming-Build` header, the build of the page it serves, and a page's file or module asked for by a stamp it no longer has is `410` (see Versions in docs/page/module.md)
* **1.194.0** an option of a choose step, in `GET /api/v1/drafts/{draft}/steps/{step}/options`, has `card`, the option drawn by the `card` form of its type's sheet, where there is one (see Drafts)
* **1.193.0** a chapter's report gives `names`, what each key of `carried`, `new` and `unmentioned` is called, where it has a name of its own (see Start the next chapter)
* **1.192.0** the first screens' lists, and what a request with no token says. `GET /api/v1/me` gives each world its `scenario` (the name), `last_played`, the `seat` its user holds and that seat's `character`, each when known, and `opens: false` for one known not to open; `GET /api/v1/worlds` has `unopened`, those ids, when there are any (see Who you are). A request with no token, or one which is not any session's nor the world's, is `401` for a world which is not there as for one which is, where it was `404` for the first (see Tokens on the server in docs/server/api-server.md). `GET /api/v1/auth/login`, asked as a browser asks, with `Accept: text/html`, while the identity provider does not answer, sends the browser back to the callback with `error=temporarily_unavailable`, not `502` (see Signing in). A world opened again with a `GameResumed` as the last of its Timeline adds none
* **1.191.0** `POST /api/v1/content/check` takes one of the places a design's check has, `503` when none is free (see Check content); an entity's state gives `definition` (see Entity state); `GET .../offers/{offer}` and `GET .../edit-requests/{request}` read one; accepting an offer and taking a character back send the `seat` notice; Sound's `listening` names a player by their seat's character and leaves the GM out
* **1.190.0** the rest of the safety tools (see Safety tools): a world with an automatic GM tells everyone of the X-card and Pause, `signals` and `automatic` in `GET .../safety` for anyone, and `DELETE .../safety/signals` for anyone in it; signals kept across a restart; a tap posted to the GMs' Discord channel; `content_notes` in each of `GET /api/v1/designs`; and `notes`, marked, in each of a world's `scenarios`
* **1.189.0** what is missing left out, as found by tests from generated requests: `GET .../prompt` with no Prompt waiting is `{}`, not `{"prompt": null}`, and a sound added to a world is answered with its `id` alone, not a `null` `width` and `height`
* **1.188.0** a ruler has at most 32 corners: `via` on `measure` gives more, `400`. The draft of an edit of a seated character is gone once its player no longer holds the seat, as their character is taken back, they are removed, the seat is freed or the world is removed, so `GET /api/v1/drafts/{id}` is `404` for it, but for one waiting for the GM (see Clearing in docs/server/users.md)
* **1.187.0** an entity the GM names by an id which is no entity is `404`, `there is no entity N`, from every edit, ask and sheet which names one, as a key which names none is, where the edit was `200` with the outcome `halted` and the engine's words
* **1.186.0** closed gaps found by reviews of the code. `GET .../seats` names what a seat plays only to those who can see it, and its `errors` are the GM's; pings are limited by who sends them, so a session renewed or a new sign-in does not start the limit again; an edit of a seated character is of the library character it began on, so once its player takes it back and brings another into the seat, the GM's Apply is refused; and who is asking is checked before a query or body is read, for each route (see How answers look)
* **1.185.0** the table's safety tools (see Safety tools): `GET .../safety`, `POST .../safety/items` and `DELETE .../safety/items/{item}` for a world's lines and veils, `POST` and `DELETE .../safety/signals` for the X-card and Pause, and `safety` as a kind of change in notices; and a scenario's `content_notes` in List content
* **1.184.0** `behind` among a notice's changes, in the notice of what was missed after reconnecting or falling behind, and a stream which falls behind is told so though it missed no entry (see Updates)
* **1.183.0** someone made GM by an invitation takes a library character in their seat back to its library, with what it gained, before giving the seat up, and joining is `409` while it cannot, the invitation kept; the seat given up is told as `seat` (see Worlds and members)
* **1.182.0** a page kept in step with its world: `seat` and `layers` as kinds of change in notices (a seat claimed or freed, off the Timeline as `discord` is, and a world's house rules changed in play, which was `changes: []`); `GET .../undo` gives `last_entry`, and `POST .../undo` takes an optional `expect`, the last entry the client saw, and is `409` if the world has moved since (see Undo)
* **1.181.0** publishing takes the revision it publishes (see Publishing a design): `POST /api/v1/designs/{design}/publish` has a body, `{"revision": 12}`, and a revision the design has moved on from is `409`, as a stale save is, and publishes nothing
* **1.180.0** an archive imported and published whose scenario's id is taken here is given a free one, and the answer's `renamed` says so; a character's archive is checked by the attributes it has, an attribute its game has gained since being no difference, and says each by its label and values (see Importing an archive)
* **1.179.0** a world as an archive (see A world in Archives in docs/server/api-server.md, and Taking a world away): `GET /api/v1/worlds/{world}/download`, for its GM, and `POST /api/v1/archives?as=world&id=` takes one in as a new world; `look` says a world `becomes` `{"world": ..., "id": ...}`
* **1.178.0** a library character as an archive (see Archives in docs/server/api-server.md, and Taking a character away): `GET /api/v1/characters/{character}/download` for its owner; `POST /api/v1/archives/look` and `POST /api/v1/archives` take a character's archive, `?as=character`, for any signed-in user, not a GM alone, as a new character of their library, checked again by the game's rules, and answer `checked` and `not_checked`
* **1.177.0** archives (see Archives in docs/server/api-server.md, and Importing an archive): a design's download is an archive, with its manifest, `?author=`, `?licence=` and `?attribution=`; an upload takes one; `POST /api/v1/archives/look` and `POST /api/v1/archives`
* **1.176.0** a design published as a scenario New world offers its owner (see Publishing a design): `POST` and `DELETE /api/v1/designs/{design}/publish`, `published` in a design, `design` on a scenario in `GET /api/v1/content` and a world's `scenarios`, and a design copied from a scenario takes an id of its own; and test worlds kept few (see Play-testing, and Test worlds in docs/server/api-server.md): `POST .../play` takes `draw` and `replace`, and answers `replaced` or `kept`; a design has at most ten test worlds, `409` past that; each of a design's `worlds` says `kind`, `play` or `draw`, and `joined`; and `DELETE /api/v1/designs/{design}?worlds=remove` removes its test worlds with it
* **1.175.0** a command's answer has `said`, every line its tick said, in order (see Commands); and the words of an ending's rewards (`.../endings/words`) read mid-sentence in lower case where a label or a name's article is not a proper name: "50 gold pieces to the party's treasure"
* **1.174.0** the GM page (see What a GM owns, and My Players): `GET /api/v1/things`; `GET /api/v1/players` and a shown character's sheet; and `GET /api/v1/ready-made` lists the characters ready on this server, for Make a character to offer (new in 1.287.0): `{"scenarios": [{"scenario": "cellar", "name": "The Cellar", "system": "mysystem", "characters": [{"seat": "brannoc", "name": "Brannoc", "summary": "Human · Fighter 3 · Soldier"}]}]}`, each scenario's party which its game's choices made, in the scenario's order; `summary` is its sheet's line, left out where the sheet has none. `POST /api/v1/ready-made` with `{"scenario": "temple", "seat": "brannoc"}` copies that character into the user's library as it is, made by the same choices, theirs, and `201` with it; `404` for no such scenario or none in that seat; the limits of the library apply (see Limits for those signed in in docs/server/api-server.md).

`PUT /api/v1/characters/{character}/shown`, with `shown_to_gms` on a library character
* **1.173.0** a barrier says whether it is locked: `locked` in each of a map's `barriers`, true when the type's `barrier` says `locked` and it is, and left out when not (see Maps)
* **1.172.0** `create` takes `description`, what is seen there, in words, as a place made in a world has it (see Editing the world, and Adding a place in PAGE.md); an empty one is left out
* **1.171.0** a door's keys and the like, and what lies on a map: an `asks` of `entity` or `entities`, with `of` (see Editing the world); `labels` in an entity's state, the game's label of each stored attribute it labels, so a card names `FORCE_DC` "Force DC"; `carriable` on a token, for what lies there to be picked up, which a client draws as an item; and a `place` of a barrier with no line is refused, saying to use `barrier`, where it was given a short line
* **1.170.0** a door made with its values (see Editing the world): the `barrier` edit's `new` takes `values`, as `create` does, and each of the catalogue's `barriers` has `asks`, what the Doors tool asks of one it makes. Taking maps back into a design writes what the GM set on a door, on one made in the test world and on one the design has
* **1.169.0** a barrier stood along a line (see Editing the world): the `barrier` edit, of one there is or one made of a type or definition, with `clear_walls` to take the walls under it out; and the catalogue's `barriers`, what the map's Doors tool can make along a line. Taking maps back into a design writes a door the design has no block for
* **1.168.0** the GM's `entities` gives `place_types`, the kinds a new place with a map may be, and `sees`, whether the game's creatures see, as a design's guide does, for the GM's Add a map... (see The GM's screen)
* **1.167.0** content files are `.charmrpg`, not `.hcl` (see Files in docs/dsl/files.md), and it breaks clients which name a design's files: a design's files, its versions, a file's path in `/designs/{design}/files/{path}`, and a zip uploaded, are named `.charmrpg`, and a design's files kept before are renamed so as the server starts. A design uploaded with a `.hcl` file is `400`, saying to rename it
* **1.166.0** an entity's state, `GET .../entities/{id or key}`, gives `kinds`, what each stored attribute is declared to hold, e.g. `"number"`, so the GM's Change offers only a value which fits
* **1.165.0** an ending's rewards tagged by `kind`, as every enum is (see The Endings tab), and it breaks clients which read or send them: a value is `{"kind": "number", "value": "100"}`, not `{"number": "100"}`, and whom it is given to `{"kind": "seated"}` or `{"kind": "entity", "value": "treasure"}`, not `"seated"` or `{"entity": "treasure"}`, in `GET .../endings`' `chosen`, in `POST .../endings/words`, and in what workshop.wasm's `ending` takes
* **1.164.0** one name for one thing, the last part of the seventh step of MVP 54 (see Names), and it breaks clients which send or read these: joining a world takes the invitation's `code`, `{"code": "..."}`, as the invitation's own answer names it, not `{"invite": "..."}`; and a trigger's `who` for anyone of a kind is `{"kind": "entity_type", "entity_type": "creature"}`, in a request and in `chosen`, and each of `offers.kinds` `{"entity_type": "creature", "label": "Any creature"}`, as an edit's `create` names an entity type, not `"type"`
* **1.163.0** an entity named by its id or its key wherever a request names one, the second part of the seventh step of MVP 54 (see How answers look): a map in a path, `.../maps/pit`; `entity` in a map's `reach` and `choices`, and in an area's and a free move's body; `senses` in the GM's overlay; `subject` in `GET .../views` and a view; an action's `actor`; `for` in `GET .../commands`; the `end_sustain` edit's `instance`; and `Charming-Character`, which takes a seat's character's id as well as its key. Each took only an id, or only a key, and nothing a client sends now is refused
* **1.162.0** no two paths differ by an s, the first part of the seventh step of MVP 54 (see Paths), and it breaks every client which uses these: a command is run by `POST .../commands`, not `.../command`; the GM's edit is `POST .../edits`, not `.../edit`, and the edits players ask for are `.../edit-requests`, `.../edit-requests/{id}`, `.../apply` and `.../send-back`, not `.../edits`; the encounter going is `.../encounters/current`, not `.../encounter`, beside `.../encounters`, those prepared; the next chapter is started by `POST .../chapters`, checked by `POST .../chapters/check`, and its start run by `POST .../chapters/current/begin`, not `.../scenario`, `.../scenario/check` and `.../scenario/event`; a level is added to a draft by `POST /api/v1/drafts/{id}/levels`, not `.../level`; and a graph's node is read by `GET /api/v1/content/graph/block?node=` and `GET /api/v1/designs/{id}/graph/block?node=`, not `.../block?id=`. The old paths are `404`
* **1.161.0** Timeline entries tagged by `kind`, the last part of the sixth step of MVP 54 (see Timeline), and it breaks every client which reads an entry's kind: an entry is `{"id": 4, "kind": "roll", "rng_before": "7", ...}`, its kind's fields beside its own, not `{"id": 4, "kind": {"Roll": {"rng_before": "7", ...}}}`; every enum in it is tagged by `kind`, or is its name in snake_case if all its variants are names, e.g. a turn's `"what": {"kind": "started", "who": [17]}`, not `{"Started": {"who": [17]}}`, and a lifecycle's `"what": "world_created"`, not `"WorldCreated"`; and its values, inputs and edits are in the API's form, as everywhere else. `text`, `secret` and `chances` are as they were
* **1.160.0** sessions taken back (see Signing out): `POST /api/v1/auth/sign-out` ends every session of the user who sends it, on every device, and their refreshes. A refresh token is now this server's own, holding the provider's, and is still sent back to `POST /api/v1/auth/refresh` as it is; one the provider gave before is taken until the user's sessions are first ended. A blocked user's sessions stay ended once they are unblocked. A session is held to `--oidc-admins`, `--oidc-gms` and `--oidc-allowed` as the server has them now, not as they were when it was made
* **1.159.0** the engine for the browser is two modules, `GET /creation.wasm` for making a character and its sheet, and `GET /maps.wasm` for a map's previews, where `GET /engine.wasm` was both, which is gone; the page names them in its `charming-creation` and `charming-maps` `meta`s, where it named `charming-module`. Each has the exports it needs and no others, with `alloc` and `release` (see The module in docs/page/module.md)
* **1.158.0** outcomes and requests tagged by `kind`, the second part of the sixth step of MVP 54 (see Tags), and it breaks every client which reads an outcome or sends one of these: an outcome is `{"kind": "accepted", "tick": 4}`, not `{"outcome": "accepted", ...}`; a GM's edit, a turn and a reminder are `{"kind": "set", ...}`, not `{"do": "set", ...}`; the GM's answer to time `{"kind": "approve"}`, not `{"answer": "approve"}`; and the party a design's fights are measured against `{"kind": "stand_in", "count": 4}`, not `{"of": "stand_in", ...}`, though the one kept is read as before. A trigger's `who` is `{"kind": "seats"}`, `{"kind": "entity", "entity": 4}` or `{"kind": "type", "type": "creature"}`, and its `does` `{"kind": "event", ...}`, `{"kind": "move", "to": 12}` or `{"kind": "encounter", ...}`, in a request and in `chosen` alike; `{"kind": "nothing"}` takes what it does away, where `"does": null` did, and `null` is now a field left out. A block's field in `shapes` has `"place": {"kind": "only", "parent": "..."}`, not `"in"`
* **1.157.0** values and inputs tagged by `kind`, the first part of the sixth step of MVP 54 (see Values and inputs), and it breaks every client which reads or sends one: a value is `{"kind": "number", "value": "40.1"}`, not `{"Number": "40.1"}`, and nothing `{"kind": "none"}`, not `"Null"`; an area is `{"kind": "circle", ...}`, not `{"Circle": {...}}`; an action's input is `{"kind": "entity", "value": 9}`, not `9`, and a route, point or area `{"kind": "path", "points": [...]}`, `{"kind": "point", "at": ...}` and `{"kind": "area", "at": ...}`, not `{"path": ...}`, `{"point": ...}` and `{"area": ...}`; and the old forms are `400`. A Timeline entry is as it was
* **1.156.0** reading changes nothing, the fifth step of MVP 54 (see Reading changes nothing): a view, and looking at something, add nothing to the Timeline, where a view whose content failed recorded its errors; they are recorded as the next request which does something in the world begins, before what it does. An attribute set to the value it has, by `PUT .../attributes/{attribute}` or an edit, and own dice set to what they are, are `accepted` and record nothing, where each was an edit on the Timeline
* **1.155.0** one meaning for each status, the fourth step of MVP 54 (see How answers look), and it breaks a client which reads the old codes: a refusal by the game is `200` with the outcome `rejected` from every request which asks the game, where a player's note was `403`, and a library character brought into a seat or taken back, and a character's edit applied, were `409`; a body of the wrong shape is `400`, not `422`; a draft's choice the rules refuse is `422` wherever it is made, where finishing and an edit's change were `409`, and so is a game system with no character creation or no levels, a draft with something to put right before a level is added, and a mistake in the game's rules met in making a character, which was `500`; an `Idempotency-Key` sent before with another request is `409`, not `422`
* **1.154.0** requests held to one form, the third step of MVP 54 (see Requests), and it breaks a client which sends otherwise: a body is a JSON object, and one sent as an array of its fields is `400`; an unknown field of a query is `400`, where `GET .../actions`, a draft's sheet and an attribute's history ignored one; a point is `{"x": "3", "y": "4"}` in every request but an action's `inputs`, and a hex edge `{"cell": {...}, "side": 2}`, and a pair is `422`; and what is wrong with a body names its field, e.g. "the request's JSON is not right: `action`: invalid type: integer `5`, expected a string", with a game's value said as "a number as text, such as \"40.1\", or a whole number", not serde's words for an untagged enum
* **1.153.0** no answer has `null`, the second step of MVP 54 (see Missing), and it breaks a client which tells `null` from a field left out: a field with no value is left out, e.g. an action's `unavailable` when it is available, a page's `next` when there is none, and the summary's `player` for a player with no seat. Read a missing field as none
* **1.152.0** numbers held to one rule, the first step of MVP 54 (see Numbers), and it breaks clients: a point is `{"x": "3", "y": "4"}` everywhere, where map models, walls, routes, reach, marks, drawings, reminders, notices and the Timeline's inputs sent `["3", "4"]`; a hex wall's edge is `{"cell": {"x": "3", "y": "4"}, "side": 2}`, not `[q, r, side]`; a token's `facing` is text, as the `place` edit takes it; a recipe's points, lines and areas are answered with points as objects, and their numbers may be text; and the Timeline's `Shuffled` gives `rng_before` and `rng_after` as text, as a `Roll` does, where they were numbers past what JavaScript holds. A request may still send a point as a pair. A draft's answer hides the random generator of the draft a level is added to, `state.base`, as it did the draft's own
* **1.151.0** closed what a security review found of answers and of requests anyone can send. A failure on the server, `500`, `502` or `503`, says what failed in plain words, and that the server's log says more, under a number, but no path on the server, nor the database's or the identity provider's own words; a sheet names a player with no name "a player with no name", never by their provider's id. Every answer says `X-Content-Type-Options: nosniff`, and over HTTPS to a host with a name `Strict-Transport-Security: max-age=31536000`. `redirect_uri` must be this server's own `/auth/callback`, at the address the page was opened at, or it is `400`. A request with a body whose token lets nobody in is `401` before its body is read, and a picture or sound sent to a world is read only once the GM is known. Signing in reads the provider's addresses and keys at most every five minutes, eight sign-ins at a time, and `503` past that. A keyed request is kept only with a token which lets its sender in, 256 and 2 MB for each sender; and the same `Idempotency-Key` with another body or another `Charming-Character` is `422`, and not done
* **1.150.0** a world whose file another program has open, such as `charming-rpg play` or another server, is `409`, saying so, where before both opened it and one could write over the other
* **1.149.0** a command's `skipped` (see Commands): those its requirement skipped, and why
* **1.148.0** giving in play (see The GM's screen, and Commands): `GET .../commands?for={entity id}` lists only those for that entity; `GET .../catalogue`, what the GM can make, by name, and each type's slots and containers; and `holder` in a `create` edit, to make it in a slot or container
* **1.147.0** the workshop's forms of what a definition gives and of a status: `GET /api/v1/designs/{id}/gives`, and a kind's `gives` (see Designs); a `grant` written apart, with `of`, in the shapes. What a definition gives (see What a definition gives in docs/dsl/abilities.md): `GET /api/v1/worlds/{world}/entities/{id or key}/gives`, an item's grants as the asker may know them, and `gives` in the GM's entity state; the `reveal` edit; `given_by` and `given_as` on an explanation's part; and a definition's `grant` blocks, a function's `label`, and a roll modifier's `scale`, `round` and `at_least` in the shapes. On the Timeline, `GrantRevealed` (`"grant revealed"`) is the GM revealing a hidden grant; a `StatusEnded`'s `how` may be `Ungiven`, a status a grant gave which it no longer gives; and a roll's `steps` may be `Scaled` or `Floored`, with its `adjusts` saying which parts they are
* **1.146.0** tile sets (see Tile sets): `GET /api/v1/tilesets` and a set's pictures, the `ground` edit, `tilesets`, `base` and `wall_look` in a map's settings and in a map, `grounds` in a map, `look` on a wall and `ground` on terrain
* **1.145.0** sound for the table: `GET`, `PUT` and `DELETE` of `/api/v1/worlds/{world}/sound/{channel}`, `DELETE .../sound`, `POST .../sound/listening`, and a `sound` notice (see Sound)
* **1.144.0** a world's pictures shown to players, and portraits: `GET /api/v1/worlds/{world}/assets` for players too, each with `portrait_of` and `shown_to`, and `shown`; the edits `show`, `hide` and `portrait`; `POST .../portrait`, a player's own; `POST .../assets/from`, one of your library's; `PATCH .../assets/{id}`; an `assets` notice (see Pictures)
* **1.143.0** pictures and sounds in a file store (see The file store in docs/server/api-server.md), and a library of them for every user, uploaded or linked by an address the server fetches (`/api/v1/assets`, see Pictures and sounds): `POST /api/v1/worlds/{world}/assets` takes a sound too, `?label=`, and `?kind=picture` for a picture alone; `GET` of it lists a world's assets, for the GM, each with `url`, its file's signed address; `GET /files/{hash}.{ending}` serves a file by such an address, with no sign-in, in part where a range is asked for. The page's policy lets pictures and sounds come from the files' own origin, where the server has one
* **1.142.0** a GM's own Content Layers, designs of kind layer, in `GET /api/v1/content`'s `layers` with their `design`, to that GM alone, and used by id as the server's are: making a world, changing its house rules, its next chapter, and making a character, by its GM or the world's players; the server keeps each as a folder as it is used, and a new layer design's id ends with the start of the design's, e.g. `hard_stones_3fa2c1` (see Content Layers in docs/dsl/content-layers.md). An explanation's `set_by` without `patch`, for a value a layer added rather than patched. `GET .../layers` gives `added`, what the world's layers add. A library character's `house_rules`; an offer's `layers_differ` in the answer to bringing one to a seat, in a world with an automatic GM too. An `EntityRemoved` Timeline entry's `held_by`, what held it, so a message naming it, such as a potion drunk, names it to a player who sees that
* **1.141.0** `GET /api/v1/designs/{id}/game/{kind}` and `.../game/{kind}/{name}`, the game's own blocks, as written (see Designs)
* **1.140.0** a design may be a Content Layer: `"kind": "layer"` on making one, checked as a layer, and played with `scenario` (see Designs)
* **1.139.0** characters with Content Layers: a draft's `layers`, made with them and kept by the library character it makes; `?layers=` on `GET .../creation`; a world summary's `layers`, those under its scenario, which a character made for one of its seats is made with; and an offer's `layers` and `layers_differ`, what differs from the world's, in words, e.g. "made with House Rules, which this world does not have"
* **1.138.0** a world's Content Layers changed in play: `GET /api/v1/worlds/{world}/layers`, `POST .../layers/check` and `PUT .../layers` (see House rules); a chapter keeps those under its scenario, and those over it given as `over`, its report saying `layers_kept` and `layers_dropped`; a report's `changed`; and a status ended by `Layers`
* **1.137.0** Content Layers (see Content Layers in docs/dsl/content-layers.md): `layers` in `GET /api/v1/content`, and `under` and `over` on creating a world; an explanation's `set_by`, the patch which wrote what a value started from, or its formula, `{"layer": "House Rules", "patch": "harder_stones", "was": "1"}`, with no `layer` for a scenario's own patch; and a Timeline entry `LayersChanged`, `{"layers": [{"id", "name", "version", "hash", "over"}]}`, as a world with layers is made
* **1.136.0** a design's check gives every warning `charming-rpg check` does; a new design has `gm = "manual"`; the guide gives `sees`, whether the game gives creatures senses, so a new place may hide what the party cannot see (see The guide and recipes, under Designs)
* **1.135.0** Discord (see Discord): `GET .../discord`, `PUT` and `DELETE` on `.../discord/players`, `.../discord/gms` and `.../discord/voice`, and `discord` as a kind of change in notices
* **1.134.0** a `choose` step's `chosen` is what the player chose, or, until they do, what its `default` starts it with (see Choice processes in docs/dsl/choice-processes.md), which is not in the draft's `choices`, so it changes as the draft does
* **1.133.0** a sheet's `stat` and `row` may have `opens`, the name of a page of the same sheet, which pressing the value shows (see Sheets in docs/dsl/sheets.md)
* **1.132.0** the server's users, for its operators (see Users): `GET /api/v1/users`, a user's `gm` and `blocked` set by `PUT`, `GET .../removal` and `DELETE`; a blocked or removed user's session is refused at once, and a GM made by an operator is one at once
* **1.131.0** each row of `GET .../entities` in a slot or container has `holder`, its `name`, `label`, the name in words, and `order`, its place among its holder's slots and containers as the game declares them; and one of an Ability Kind has `ability`, the kind's label, e.g. `"Features"` (see The GM's screen); each prepared encounter has `starts`, what starts it besides the GM (see Turns); and a line or a card's form has its sheet's `summary` whether a form is drawn or not (see Forms)
* **1.130.0** taking maps back also takes a trigger on cells, on an area made of them, a trigger of the scenario's which was changed in the world, and where the party stands, as `placed`; `GET /api/v1/designs/{id}/blocks` has `who_types`; the Party's `gives` leaves out what a turn refills (see Taking maps back, and Given by the GM)
* **1.129.0** what the GM gives a design's character beside its choices (see Designs, and Given by the GM, in For a design in docs/page/making-a-character.md): `given` on each member of `GET /api/v1/designs/{id}/characters` with `choices`, and the party's `gives`; `PUT` and `DELETE .../characters/{entity}/values/{attribute}`, `POST .../characters/{entity}/items` and `DELETE .../items/{item}`
* **1.128.0** closed what a review of the API found. `GET /api/v1/worlds` gives a signed-in user only the worlds they belong to, as `GET /api/v1/me` does; the server's token and its operators are given all. A world whose file is of another layout than this version of Charming reads is `409`, saying so, and no longer `500` naming its file. A request with a body and no token is `401` before its body is read. The outcome of `POST .../scenario/event`, and any refusal while a Prompt waits, is told to a keeper who is a player as a player reads it. A sign-in request which is not in form, a `code_challenge`, `state` or `code_verifier` not as it must be or a `connector` this server does not offer, is `400`, not `401`. A body too large for its path is `413`, saying so
* **1.127.0** what is left of a turn: `left` in the summary's `turns` (see Turns)
* **1.126.0** a shape's field may have the `value` `prose`: text read out or kept as notes, such as an encounter's `read_aloud` and `notes`, an ending's, and a scenario's `description` (see Blocks, under Designs)
* **1.125.0** a design's graph (see A design's graph, under Designs): `GET /api/v1/designs/{id}/graph`, `.../findings`, `.../states` and `.../block`, as a scenario's graph's, with `own` on each node written in the design's files
* **1.124.0** the guide's places come before its cast, and a trigger which only reminds the GM is no challenge (see The guide and recipes)
* **1.123.0** a design's forms are answered with its party still to come (see A party still to come, under Designs), and a design made from a scenario has its name
* **1.122.0** the guide gives `place_types`, the types a new place's map may be (see The guide and recipes, under Designs)
* **1.121.0** `note` on an action, on an input's option and on a Prompt's: a few words a game says beside an option, from its input's `option_note`, e.g. `"Neutral"` on a target which is no foe (see Several inputs in docs/dsl/actions.md)
* **1.120.0** limits the GM's time (see Time passing in docs/engine/time.md): `POST .../time` takes `"confirm": true` with `approve` and `advance`, answers `409` with `not_sure` where more than 100 units would pass without it, and refuses more than 10,000 units at once
* **1.118.0** added a scenario's `description` to List content, and to the scenarios which can follow a world's.
* **1.92.0** designs (see Designs): a GM's scenarios being made, kept with their versions, checked, downloaded and uploaded as a zip, at `/api/v1/designs`; a check's `warnings`; and a scenario's graph, for GMs (see A scenario's graph), at `/api/v1/content/graph`, `findings`, `states` and `block`
* **1.91.0** changing an action as it is chosen (see Action modifiers in docs/dsl/actions.md): `GET /actions` lists `modifiers`, each with its `name`, `label` and `group`, and takes `with`, modifiers by name separated by commas, to list the actions as they change them, each with `with` in its `inputs`; an action taken or chosen with `with` is changed by them
* **1.90.0** a roll's final outcome (see The roll's moment in docs/engine/rolls.md): `engine.roll_settled` is among the engine's events on the Timeline, sent once a roll's moment is over to a game which hears it; and `UseRecovered`, with the ability, its instance and the uses left, as `recover` with `ability` gives one use back
* **1.89.0** immunity (see Immunity in docs/dsl/statuses.md): starting a status its target refuses is `halted` as an edit, with the reason and "Start it anyway to override.", and `"anyway": true` on `start_status` starts it all the same. On the Timeline, `StatusRefused`, with the status and the reason, caused by the effect which tried. An attribute's value may be a status, `{"Block": {"kind": "status", "name": "poisoned"}}`
* **1.88.0** on the GM's Timeline, `Abandoned`, caused by a Prompt, with `start`, what started the tick a restart or an undo abandoned while it waited (see How a stopped tick is kept: replay in docs/engine/rolls.md)
* **1.87.0** own dice for every roll (see Own dice in docs/engine/randomness.md): `PUT .../seats/{character}/own-dice`, `own_dice` on a seat, `accept_dice` among edits and in the summary, and `gm` on a Prompt only the GM may answer, which anyone else answering is `403`. On the Timeline, `OwnDiceSet` and `AcceptDiceSet`
* **1.86.0** on the GM's Timeline, an `Edited` entry has `edit`, the edit asked for, in the form it is stored, as the rest of an entry is, e.g. `{"Set": {"entity": 4, "attribute": "LIF", "value": {"Number": "1"}}}`, so the Timeline can be replayed
* **1.85.0** closed gaps found by a security review. A signed-in creator who is a player is not given the GM token, as it is created or replaced; an edit of a seated character reads nothing of the seat once its player no longer holds it; and a world with 64 requests already waiting for it answers `503`
* **1.84.0** closed gaps in notices. A player is told what moved as they saw it move, not as they see it when the notice is sent, and a notice of what they missed has no `moved`. A player is told `map` when the GM edits a map without fog they know of, and `edit` when a command the GM ran secretly changed something; an undo of only what the GM alone knew of tells a player nothing, and is not counted in their numbers; and each seat has its own 2 pings a second, though players share a token
* **1.83.0** requests sent again (see Requests sent again): `Idempotency-Key` on a request which changes something, and `Idempotent-Replayed` on an answer given again
* **1.82.0** `errors` in the summary for the GM, and on a seat, for mistakes in the game's rules met in working out whether a level is due, which were taken as "no"; gaining a level which meets one is `422`, saying so. `GET /creation.wasm`, the module's old name, is gone; `/engine.wasm` is its name
* **1.81.0** a chapter's report has `withheld` for a creator who is a player, and `restart` gives the summary as the person asking sees it; a creator's `role` of `player` is refused for a scenario with a human GM; an edit request is applied only while its player's character is in the seat, and sending one back says nothing on a seat they no longer hold
* **1.80.0** `down` on a token: out of the fight, as its `token` block's `down` says, e.g. dead
* **1.79.0** `role` on creating a world, `gm` or `player`, the creator's choice, and `gm` on a scenario in `GET /api/v1/content` (see A world with an automatic GM in docs/server/roles.md)
* **1.78.0** `same_as` on an action: where in the list an earlier option is the same choice, e.g. a card held twice (see Actions which are the same choice in docs/engine/worlds.md)
* **1.77.0** `levels_due` in the summary: the seats with a level due, every one for the GM and a player's own (see Advancement in docs/engine/characters.md)
* **1.76.0** names told apart (see Names told apart in docs/engine/worlds.md): the second of a name standing on a map is named "Goblin warrior 2" everywhere a name is sent, and a token's label is "Gw2"; `numbered` in the summary; and `rename` among edits
* **1.75.0** turns handed on (see MVP36.md): `{"do": "end", "next": "ugga"}`, and `handed_on` in `turns`
* **1.74.0** clocks (see MVP36.md): `clocks` in the summary, and `clock` among edits
* **1.73.0** the GM chooses a secret ask's inputs before asking, with `POST .../asks/choices`, and the GM's open asks of an ask with `together` have `together`, how many have answered of how many (see Asks)
* **1.72.0** a sheet's `actions` may hold the GM's asks: a button with `ask`, the ask as `GET .../commands` lists it, its params' defaults those the sheet gives, as a command's button has `command` (see Sheets in docs/dsl/sheets.md)
* **1.71.0** asks, answers and withdraws asks (see Asks): `GET` and `POST .../asks`, `POST .../asks/{id}/choices` and `.../answer`, with the player's own dice or the generator's, and `DELETE .../asks/{id}`; `asks` beside the commands, and in the summary how many are open. A command may be run with `"secret": true`, and a Prompt for faces is answered with `faces` or `"generator": true`, so `yes` may be left out
* **1.70.0** adds a player's own dice (see Real dice in docs/engine/randomness.md): a Prompt whose `reaction` is `engine.dice` is a throw waiting for its faces, with `dice`, the dice it wants (see Prompts). On the Timeline, `Answered` may have `faces`, the faces entered, or `"generator": true`, and a roll's die may have `entered`, who entered its face.
* **1.69.0** adds secret asks and commands (see Secret rolls in docs/engine/visibility.md): on the Timeline, `Command` and `Asked` may have `"secret": true`, and an entry no player is told of has `"secret": true` in the GM's Timeline. A player hears nothing of what one worked out: no Event Log line, no notice of `command` or `ask`, and entry and tick numbers which do not count it.
* **1.68.0** adds asks (see Asks in docs/dsl/asks.md): on the Timeline, `Asked`, `AskOpened`, `AskSkipped`, `AskAnswered`, `AskWithdrawn` and `Together`, and `ask` as a kind of change in notices, for an asking, an answer and a withdrawal.
* **1.67.0** adds `GET` and `PUT .../layout`, each member's layout of the page's windows, and `?as=` on forms, for the GM, as a table display sees (see The GM's table on the page in docs/page/gm-screen.md)
* **1.66.0** adds `by_rules` to `GET .../turn`, what the rules did in the turns they took, for the GM, and `by_rules` on a turn's `Ended` entry (see The GM's table on the page in docs/page/gm-screen.md)
* **1.65.0** adds what the GM's world list and party need (see The GM's table on the page in docs/page/gm-screen.md): an entity's `parent` in the list of entities, `condition` on a status the GM can start, and the `party` place for forms
* **1.64.0** adds a sheet inside another (see The GM's table on the page in docs/page/gm-screen.md): a part of kind `sheet`, whose `form` has no `place`
* **1.63.0** adds commands in a sheet (see The GM's table on the page in docs/page/gm-screen.md): an `actions` part's button may have `command`, for the GM, in place of `option`
* **1.62.0** adds forms (see Forms, and The GM's table on the page in PAGE.md): `GET .../forms/{place}` gives the `line`, `card` or `badge` of entities in a place, and the turn order's for each slot; `.../sheet/{sheet}/explain/{path}` takes `?place=`, `actor` and `action`, to explain a form's value as it was drawn there
* **1.61.0** says why a view or `look` shows nothing: `404` for a view or an entity which is not there, `400` for a view asked for the wrong kind of entity, as before, and `422`, not `400`, for one whose content cannot be worked out
* **1.60.0** adds a roll's parts (see A roll's parts in docs/dsl/rolls.md). On the Timeline, a `Roll`'s `record` has `parts`, each piece of its total in order: its terms, then what modifiers and `add_to_roll` added, each with `name`, `dice` (its notation, or its number, as text), `total`, and, when it has them, `tags`, e.g. `["fire"]`, `source`, the entity which added it, `fixed`, a number it adds beside its dice, and `own`, `true` for a term of dice which `natural` counts. A die may have `part`, the place in `parts` of the part it belongs to, left out for the first. A step's `detail` shows a part's tags after its dice, e.g. `"weapon 1d8 [piercing]: 3"` or `"1d6 [force] = 4"`, and a term which is a number is an `added` step, e.g. `"ability -1 [piercing]"`. A roll's `terms` may give a number, e.g. `["ability", "-1"]`, and its `notation` is then its dice alone, empty for a roll of numbers
* **1.59.0** adds commanded entities (see Zones in docs/dsl/maps.md): an action in a list has `actor` when it is taken by something the seat commands, and `POST .../actions` and `.../actions/choices` take it back; a summary has `commands`, the entities the seat commands, whose Prompts it answers; a map token has `commanded` for one the viewer's seat commands; and `reach` and the other previews take such an entity as the mover
* **1.58.0** adds what stays on the map (see Zones in docs/dsl/maps.md): a map has `zones`, each with its `label`, `color`, `cells`, and the `terrain` and `stops` it gives them, those you are shown and of their cells those you know. On the Timeline, `ZoneFired` (`"zone fired"`, for the GM alone) is a zone's trigger going off, with its `bearer` and `name`, e.g. `moonbeam.burn`; a `StatusEnded`'s `how` may be `Left`, a status a zone gave whose taker left it; a `UseEnded` with an empty `status` is the end of a use of what `create` made, which goes, as an `EntityRemoved`, when its use ends or its time is up, and an event scheduled for it is then a `ScheduledDropped`; and a barrier made in play says where it runs in a `MapChanged`. A use kept up, as `sustaining` and the action to stop it give one, may be something made, whose entity names it
* **1.57.0** adds a choice in a Prompt (see A choice in a reaction in docs/engine/rolls.md): `inputs` in a Prompt, and in an answer to one, and in the `Answered` and `Reaction` entries of the Timeline
* **1.56.0** lets an input be left empty (see Several inputs in docs/dsl/actions.md): one with `min` 0 may be left out of `inputs`, and is then empty, and one with nothing to choose is not in `wants`, nor given by `POST .../actions/choices`
* **1.55.0** adds the server's GMs (see Operators and GMs in docs/server/signing-in.md): `user.gm` says who may make worlds, and a signed-in user who may not is refused with `403`
* **1.54.0** lets a `choose` step take one option more than once: the step has `repeat`, its `chosen` may name an option several times, and an option has `count`, how many are chosen; an `assign` step's option whose `when` is false is not listed; and a draft in the list which edits a library character has `edits`, its id
* **1.53.0** adds `pick` and `picks` to a derived value's explanation, for one which is the largest or smallest of several, and splits a sum through the game's own functions (see Explain in docs/engine/explain.md); a draft's step has `spends`, the budgets its choices spend, and an `assign` step `suggested`, `[["STR_BASE", "15"], ...]`, what "Choose for me" gives; and a sheet's `abilities` part may have `empty`, what an empty list says
* **1.52.0** asks before a choice takes others off (see Changing your mind in docs/engine/characters.md): `PUT .../steps/{step}` answers `409` with `takes_off` where it would take off later choices, and takes `"confirm": true` to go on. A client which sends no `confirm` is asked, where before the choice was made and the others marked. Nothing outside this repository uses it, so it is a minor version, as Charming is not yet released
* **1.51.0** adds reactions taken by the rules for creatures nobody plays (see Reactions for creatures nobody plays in docs/engine/turns.md): on the Timeline, a `Reaction`'s `by` may be `Rules`, beside `Player` and `Gm`
* **1.50.0** adds levels (see Levels, and Advancement in ENGINE.md): `POST .../advance`, `.../levels/{n}/edit` and `.../levels/take-back`, on a library character and on a seat, start a level gained, a level revised and the last taken back, each a draft which is an edit; a library character and a seat have `advances` and `levels`, and a seat `level_due`; and `POST /api/v1/drafts/{id}/level` adds a level to a character being made
* **1.49.0** adds a sheet's `summary`, its one line about its subject, e.g. `"High elf · Rogue 1 · Criminal"`, on a page of a sheet, and on each library character whose game system's sheet has one, so two of one name can be told apart
* **1.48.0** adds what plays of a fifth edition game asked of making a character (see Making a character in docs/page/making-a-character.md): a budget may have `left_shown` and `total_shown`, as its game writes them, e.g. `"9 gp 5 sp"`, and a preview gives what is left so; a roll rolled several times has `each`, every throw with its `shown` dice, which of them are `kept`, and its `total`; a value worked out from what a step gives says `Needs Ability scores`, where one the step gives itself says `To choose`; an option a step no longer offers, but which is chosen, says "Cannot be chosen now."; and a game system in `GET /api/v1/content` may have `description`
* **1.47.0** gives a draft `errors`: a value its `sheet` cannot work out yet shows "—", and why is there, where the whole draft failed with a `500`. A draft whose first answer cannot be worked out is not kept, and a mistake in a game's rules for making a character says it is the author's to put right
* **1.46.0** gives a derived value which is a sum its `terms` in an explanation, each what it adds and what it read (see A sum in docs/engine/explain.md)
* **1.45.0** leaves a budget out of a draft while it does not apply, by its `when` (see Choice processes in docs/dsl/choice-processes.md), and an option a budget cannot pay for says "Costs 2 points, with 1 point left"
* **1.44.0** kept more of an ability a character has (see Abilities chosen as a character is made in docs/engine/characters.md): an item may have `from_item`, which of what a container holds is its source, by definition, `from_name`, the name of a source the character does not hold, and `used`, the uses spent. On the Timeline, `AbilityGained` may have `source_name` and `used`, for an ability a library character brings
* **1.43.0** added abilities chosen as a character is made (see Abilities chosen as a character is made in docs/engine/characters.md): an item may be an ability, `{"definition": "fire_bolt", "holder": "cantrip", "from": "class"}`, held by its kind, with `from`, the slot of what it came from, if anything. A library character, a finished draft, an offer, what goes back from a seat and an edit's change list them so. A seat learns them, and a character going back takes those it learnt
* **1.42.0** added editing a finished character (see Editing a character, and Editing a character in play in ENGINE.md): `POST /api/v1/characters/{id}/edit` and `POST /api/v1/worlds/{world}/seats/{seat}/edit` start an edit, which is a draft with `editing`; `PUT /api/v1/drafts/{id}/clashes/{attribute}` answers a clash; finishing an edit applies it, or sends it to the GM; `GET .../edits`, `POST .../edits/{id}/apply` and `/send-back`, and `DELETE .../edits/{id}` are the GM's answers and the player taking one back; `POST .../offers/{id}/send-back` sends back an offer with a reason; an offer has `edits`, and a library character `edits`, `edits_played`, `sent_back` and `editable`. A step in a draft has `revisit`, and `fixed`. On the Timeline, `EditRolled` and `EditSentBack` are new
* **1.41.0** added sheets (see Sheets, and Sheets in docs/dsl/sheets.md): a view may have `sheet`, the first page of a sheet, in place of `panels`; `GET .../entities/{id}/sheet/{sheet}` and `/{page}` give a page, and `.../sheet/{sheet}/explain/{path}` explains a value of it; `PUT .../entities/{id}/attributes/{attribute}` writes what a player may write; `GET .../timeline?about={entity}` gives a journal, to players too; a theme's files come from `GET /api/v1/themes/{theme}/{file}` and `GET /api/v1/systems/{system}/theme/{file}`; a draft has `form`, and `GET /api/v1/drafts/{id}/sheet`, `/{page}` and `?finished=true`, and `POST /api/v1/drafts/{id}/sheet/preview`, give its sheet; and `GET /api/v1/characters/{id}/sheet/{page}` a library character's. On the Timeline, `Edited` may have `by`, the character whose player wrote it
* **1.40.0** added several inputs on an action (see Several inputs in docs/dsl/actions.md): an option's `wants` has `"kind": "choose"` for an input chosen from a list as the action is taken, and `POST .../actions/choices` gives the next input's options. An input may be a list, `[7, 7, 9]`, or a value which is not an entity, `{"value": ...}`, as the choices give it
* **1.39.0** added abilities (see Abilities in docs/dsl/abilities.md): an `attributes` panel has `abilities`, and an action for an ability has the ability's id as `source` among its `inputs`. On the Timeline, `AbilityGained`, `AbilityLost`, `AbilityReadied`, `AbilityUsed` and `Recovered` are new. **1.38.0** added the GM's hands free (see The GM's hands free in docs/engine/gm.md): `gm` and `rules_play` among edits, and `rules_play` in the summary, whose `gm` can now change. **1.37.0** added held actions, group Initiative and difficulty (see Turns and Encounters in docs/engine/turns.md). `POST .../turn` takes `ready` and `fire`; `GET .../turn` is open to players, and gives `held` and `ready`; the summary's `turns` has `held`; and `GET .../encounter` gives `difficulty`, and takes `?with=`. **1.36.0** added the GM's tools of MVP 18 (see The GM in docs/engine/gm.md). `POST .../encounter` takes `with`, `join` and `leave`, and `GET .../encounter` says who could take part; `POST .../turn` takes `move`, `delay`, `give`, `take_back` and `allow`, and `GET .../turn` lists actions given and refused; the summary's `turns` has `slots` and `participants`; `GET` and `POST .../undo` list what can be undone, and undo it; `GET .../commands` and `POST .../command` list and run the game system's commands; and notices have the kinds `undo` and `command`
* **1.35.0** added Explain (see Explain in docs/engine/explain.md). `GET /api/v1/worlds/{world}/entities/{id or key}/explain/{attribute}` says how an attribute has its value, as the asker may be told it (see Explain); `GET .../explain/{attribute}/history?before={entry}` gives a stored value's changes, newest first, a page at a time; and `GET /api/v1/drafts/{id}/explain/{attribute}` gives a draft's. An `attributes` panel has `entity`, and each of its rows `attribute`, its name, to ask about it with; a draft's sheet rows have `attribute` too. A stored attribute's row now shows its value with the bonuses and finals of statuses, as reading it gives, where it showed the value beneath them
* **1.34.0** added dice (see Dice notation in docs/dsl/dice.md). On the Timeline, a die in a `Roll`'s `record` may have `die`, the declared die it is, `symbols`, what its face shows, e.g. `["threat", "threat"]`, `no_number`, `true` for a face with no number, `parts`, each face a die which compounded showed, e.g. `[8, 8, 2]`, `exploded_from`, the place in `dice` of the die an explosion came from, `term`, the roll's term, `group`, which term of the notation it was thrown for, and `dropped`, `true` for a die no longer part of the roll, each left out when it does not apply. A die's `face` and `rerolls` may be below 1, e.g. -1 on a Fate die. The record may have `symbols`, how many of each declared symbol its kept dice show, e.g. `{"success": 2, "threat": 0}`, and `terms`, each name and its notation, e.g. `[["wild", "1d6!!"]]`. Its `text` gives every die of a declared die, of several dice or of several terms, e.g. `"check 2d[ability] + 1d[difficulty] = 0 (2d[ability] + 1d[difficulty]: success advantage, blank, failure threat; symbols success 1, advantage 1, failure 1, threat 1) heard"`, with a compounded die as `8+8+2=18` and an explosion as `!4`. A draft's roll has `shown`, each die as text, beside `faces`, which may be below 1
* **1.33.0** added graded outcomes (see Outcomes in docs/dsl/rolls.md). On the Timeline, a `Roll`'s `record` may have `grade`, as `{"outcome": "move", "grade": "partial"}`, `extras`, each `true` or `false` or a number, e.g. `{"glitch": false, "hits": "2"}`, and `margin`, a number, each left out when the roll has none; and the entry may have `graded_reads`, what the margin, each grade's condition and each extra read, in that order, with grades and extras in the outcome's order, e.g. `[["grade.partial", ["this.total = 6", "param.stat = 1"]]]`. Its `text` gives the grade in place of "succeeded" or "failed", then the extras which show, in the outcome's order, and the margin: `"move 2d6 = 6 partial (from this.total = 6, param.stat = 1)"`. A grade as a value is `{"Block": {"kind": "grade", "name": "move.partial"}}`
* **1.32.0** made Overlays statuses (see Statuses in docs/dsl/statuses.md). An `attributes` panel has `effects` in place of `overlays`, one for each instance, with `instance`, `status` in place of `overlay`, and `stacks` and `description` where it has them, and `sustaining`. Entity state has `effects` and `sustaining`, and `can_have` names each by `status`. `/edit` has `start_status`, `end_status` and `end_sustain` in place of `start_overlay` and `end_overlay`. A character keeping up a use is offered `end_sustain` among its actions. On the Timeline, `AttributeChanged` lost `layer`, `OverlayStarted`, `OverlayEnded` and `OverlaysLeaving` are `StatusStarted`, `StatusEnded` and `StatusesLeaving`, which name the `instance`, and their `overlay` field, which holds the status, is `status`, as it is in `StatusLonger` and `UseEnded`; and `SustainEnded`, `UseEnded` (`"use ended"`, a use's last instance having ended) and `StatusLonger` (`"status longer"`, a `"longest"` status lasting longer) are new; in `text`, "overlay started" and "overlay ended" are "status started" and "status ended". A chapter's report calls what ends first `statuses_ended`, in place of `overlays_ended`. A reference to a block is a value of its own: a stored definition, a Timeline `Value`, or anything else which holds one, is `{"Block": {"kind": "definition", "name": "sprint"}}`, where it was the name as text, with `kind` one of `entity_type`, `definition`, `event`, `action`, `status`, `panel`, `view`, `roll_tag`, `roll_flag` and `sustain`. This breaks a client, which would need a new major version under the rule above, but nothing outside this repository uses it yet
* **1.31.0** renamed `cards` in a view to `panels` (see Old worlds in docs/engine/worlds.md). This breaks a client, which would need a new major version under the rule above, but nothing outside this repository uses it yet
* **1.30.0** added `ways` and `by_invitation` to `GET /api/v1/auth` on a server with sign-in, and `connector` to `GET /api/v1/auth/login`
* **1.29.0** added swap and possession (see Swap and possession in docs/engine/seats.md). `seats` has `playing`, the name of what a seat plays or `null`, a summary has `watching`, notices have the change `play`, and `edit` has `play` and `end_play`. A player's `player`, views and actions follow what their seat plays
* **1.28.0** added `errors` to a scenario in `GET /api/v1/content`
* **1.27.0** added `POST /api/v1/join`, to join by an invitation's code alone
* **1.26.0** added pictures (see Decks and making entities in docs/engine/decks.md). A list can have `images`, in step with `names`, each a file for `GET /art/{system}/{file}`, which needs no sign-in
* **1.25.0** added to cards (see Decks and making entities in docs/engine/decks.md). A list can have `details`, each name's description, and a `summary` card can have `above_map`, for a client to show it over a map
* **1.24.0** added Overlays (see Statuses in docs/engine/statuses.md). An `attributes` card has `overlays`, and a row can have `underlying`. Entity state has `overlays` and `can_have`. `/edit` has `start_overlay` and `end_overlay`. What would go back to a library has `ending`, and a chapter's report has `overlays_ended`
* **1.23.0** closed what fog left open. Text a player is sent names what they cannot see `Something`; a Prompt's `actor` can be `null`, and `who` in `turns` leaves out what they cannot see. `GET /views?subject=` answers for something unseen as for nothing. An action is marked `server` if its expressions name anything you do not know of. A player's walls and marks, and drawings, have an `id` which counts nothing, and `stops` names only their own senses. **1.22.0** added triggers and the rest of a map's tools: `trigger` and `bring` among edits, `GET /maps/{map}/triggers`, `{"do": "again"}` on a reminder, drawings (see Drawings), and pictures (see Pictures), with `image` in a layer's settings and `picture` on a layer. Notices gain `trigger`, for GMs alone, and `drawing`. `last_entry`, `tick` and a Prompt's `id` are now counted, for everyone but the GM, without what only the GM may know of, and those numbers are what `?after=` and an answer to a Prompt take. The warning of a map with both a picture and fog is gone. **1.21.0** added layers (see Layers): `layers`, and for the GM `warnings`, in a map, `appears` on a token, `layer` and `mark` among edits, and `senses_known` in the overlay. **1.20.0** added sight (see Fog): `sight` and `ambient` in a map, `found` on a token, `fog` among edits, and `GET /maps/{map}/overlay`. On a map with fog a player is sent only what they know of it, `version` is 0, and `map` is left out of their notices, as it would say that something changed where they cannot see. **1.19.0** added changing maps: `wall`, `paint`, `region` and `map` among edits, `barriers` in a map, `stops` on a token, and `engine.entered` and `engine.left` for content. `map` as a kind of change in notices now also means a map was edited. **1.18.0** added free move: `free_move` in the summary and among edits, `POST /maps/{map}/free-move`, and reminders, with `reminder` as a kind of change in notices. **1.17.0** added what a client needs to work things out for itself: `plan` and `server` in `wants`, `diagonals`, `terrain` and `regions` in a map, `blocks` and `crowds` on a token, corners with `via` in `measure`, `choices`, and pings. **1.16.0** added maps (see Maps): reading them, `place`, `unplace`, `move` to `off_map` and `batch` among edits, `moved` and `map` as kinds of change in notices, and the `map` card. A `reach` cell can have `route`. **1.15.0** added making characters (see Drafts), and `creation` for each game system in List content. A library character gains `checked`, `items` and `entity_type`. An offer shows `checked` and `items`, and taking a character back keeps the game system's items. **1.14.0** added taking a library character back (see Bring a library character). **1.13.0** added bringing library characters into seats, and offers (see Seats). `world` and `offered` are in each character in the library. **1.12.0** added chapters: a world going on with another scenario (see Start the next chapter), `system`, `scenario`, `chapter` and `chapter_event` in the summary, and `scenario` as a kind of change in notices. **1.11.0** added listing a world's entities and views, and the GM can now name anything in `Charming-Character`. **1.10.0** added invitations, and `role` and `keeper` in the summary, and a GM can no longer hold a seat. Joining now takes `{"invite": ...}` and no longer a token, which would need a new major version under the rule above, but nothing outside this repository used it yet. **1.9.0** added editing the world (see Editing the world), and `edit` as a kind of change in notices. **1.8.0** added turns (see Turns), and `turn` as a kind of change in notices. **1.7.0** added Visibility: views, `nearby`, `look` and the log show each player what the game system lets them see (see Visibility in docs/engine/visibility.md). The GM sees everything. Nothing changes for content which does not use it. **1.6.0** added seats (see Seats). Timeline entries say which character acted, in place of `user`; entries already made do not change. **1.5.0** added listing a world's members, taking one out, and leaving (see Worlds and members). A world's GM can now replace its tokens, and `?keep_members=true` keeps its members. **1.4.1** closed two gaps. `?subject=` on a view is now refused with `404` for a player, unless their character could look at that entity. An event stream now ends once its token no longer opens the world. **1.4.0** added the character library (see Character library). **1.3.0** added signing in (see Signing in). **1.2.0** added `dirty` to the version. **1.1.0** added removing a world (see Remove a world), and scenarios' versions and the least version of the game system each needs (see List content). 1.0.0 was the first

## Tokens

Send a token with every request:

```
Authorization: Bearer <token>
```

* **World tokens are off on a server with sign-in** unless it was started with `--oidc-world-tokens` (new in 1.221.0): a request which carries one is `401`, "this server does not take world tokens; sign in, and join the world with an invitation", and `GET /api/v1/auth` gives `world_tokens`, so a client knows before it asks. A server with no sign-in always takes them (see Tokens on the server in docs/server/api-server.md)
* **A world's tokens.** Creating a world gives a player token and a GM token. **They are shown once:** the server keeps only their hashes, so it cannot show them again. Give the player token to the player and keep the GM token. The GM's token can do everything the player's can, and the GM's commands too. A signed-in creator who is a player is given the player token alone, as the GM's would open every secret kept from them (see A world with an automatic GM in docs/server/roles.md)
* **The server's token**, if the server was started with one, is needed to list and check content and to create and list worlds. It does not open any world. A signed-in user lists only the worlds they belong to. Without one, anyone who can reach the server can create worlds, which is fine on your own computer
* **Lost tokens** are replaced by the world's creator or the server's operator (see Replace a world's tokens). That is also how a world made with `charming-rpg new` gets tokens, after its file is put in the worlds directory
* **A session**, on a server with sign-in, goes in the same header, and does what its user may do (see Signing in)
* **The page's cookie**: Charming's own page has its session in a cookie, `charming_session`, which it cannot read, and the server reads a request which has it, and no `Authorization`, as if the session were there (see Sessions in cookies in docs/server/signing-in.md). **`Authorization` wins** when both come, so a client which sends a token acts by it, whatever cookie it has. A request the cookie signs in which may change something (not `GET`, `HEAD` or `OPTIONS`) must carry `Charming-Page`, and must not come from another site by `Sec-Fetch-Site` or `Origin`, or it is `403`. A client which is not the page sends its token in the header and need do none of this

## Signing in

A server started with `--oidc-issuer` lets users sign in through an identity provider, and open their worlds without a token. World tokens and the server's token keep working. `charming-rpg serve` without it answers these with `404`. How signing in works is in Signing in in docs/server/signing-in.md; `app.js` is an example of a client.

`GET /api/v1/auth` needs no token, and says whether this server has sign-in, the `ways` it offers, in order, and whether it is `by_invitation`, so only those on its list may sign in. With a session, it says `locked_to` too while the user is held to the soft lock before a first world (see Limits for those signed in in docs/server/api-server.md). Without sign-in, the answer is only `{"sign_in": false}`. Ask it first:

```json
{"sign_in": true, "ways": [{"id": "google", "label": "Google"}], "by_invitation": true, "world_tokens": false}
```

`world_tokens` (new in 1.221.0) says whether a world's tokens open a world here; with sign-in, only when the server was started with `--oidc-world-tokens`, so a client with no account knows before it sends one.
With a session, in `Authorization` or the page's cookie, it says whose, as `user`, in the form `exchange` gives; with none, but the page's refresh token in its cookie, `can_refresh: true` (both new in 1.225.0). The page asks it to know who is signed in, as it cannot read its cookie.

With sign-in on, listing and checking content and creating and listing worlds need a session or the server's token.

### Getting a session

Sign in with PKCE. Keep a random verifier, and a random `state`.

1. Send the browser to `GET /api/v1/auth/login` with `redirect_uri`, `state` and `code_challenge`, the base64url SHA-256 of the verifier. If the identity provider does not answer, a browser (a request which accepts `text/html`) is sent back to `redirect_uri` with `error=temporarily_unavailable`, `error_description` saying signing in is not working now and to try again, and the `state`, as a provider sends an error, so the page can say so; any other client is given `502` and the error as JSON (new in 1.192.0). All three are needed. To go straight to one of the `ways`, add `connector` with its `id`. A `code_challenge` or `state` not in that form, or a connector this server does not offer, gets `400`. `redirect_uri` must be this server's own `/auth/callback`, under the base path if there is one, e.g. `https://example.org/charming/auth/callback`, at the host and port the request was sent to, with no query, or the answer is `400`; and the provider must have been told of it too
2. The provider sends the browser back with `code` and `state`. **Check the `state` is yours**, and take the code out of the address
3. `POST /api/v1/auth/exchange`:

```json
{"code": "...", "code_verifier": "...", "redirect_uri": "..."}
```

```json
{
  "access_token": "...",
  "refresh_token": "...",
  "token_type": "Bearer",
  "expires_in": 3600,
  "user": {"id": "CiQ5Mzg3...", "email": "gm@example.org", "name": "gm", "admin": false, "gm": true}
}
```

`access_token` is the session. `user.id` never changes; an email can. Charming's page sends `Charming-Page: 1`, and is answered with `user` and `expires_in` alone, its session and refresh token set as cookies its script cannot read (see Sessions in cookies in docs/server/signing-in.md, new in 1.225.0); without it, as here. Errors: `400` for a `code_verifier` which is not a PKCE verifier, or a `redirect_uri` which is not this server's own, as for logging in, `401` if the provider refused, e.g. the code was used already, `502` if the provider failed or its ID token is not good, and `503` while eight others are signing in (see Limits in docs/server/api-server.md).

### Keeping a session

A session lasts `expires_in` seconds, then is answered with `401`. `POST /api/v1/auth/refresh` gives a new one, and a new refresh token, in the same form:

```json
{"refresh_token": "..."}
```

From the page, with `Charming-Page`, the body may be `{}`, and the refresh token is its cookie's, and the new ones are set as cookies, as for `exchange`. With no refresh token in the body or a cookie, the answer is `401`. A refresh token is good for 30 days, and each refresh gives a new one to use from then on; the old one still works in that time, so an answer lost on its way can be asked for again. A user may be signed in on several devices, and each is refreshed by its own. `401` means signing in again: the sessions were ended, by signing out or by being blocked, the refresh token ran out, or the provider no longer renews the sign-in. `502` means trying again in a moment: the provider failed. So does `503`: another device of the user's was being refreshed, or eight others are signing in. Dex answers the same way when the provider behind it did not answer and when it refused, e.g. as a user was removed, or Google took the sign-in back, so a refresh it has failed for a minute is `401` from then on, until it works. A refresh token is this server's, and says nothing a client should read: it holds a copy of the provider's, which is no use without the server's client secret. A refreshed session counts from when its user signed in, not from the refresh, so ending their sessions ends it.

### Signing out

`POST /api/v1/auth/sign-out` (session), with no body, ends every session of its user, on every device, and every refresh token they have, so a session taken from them is no use either:

```json
{"user": "CiQ5Mzg3...", "sessions_from": 1760000000000}
```

From the page, the answer takes its session's and refresh token's cookies away, whatever it says, even `401`. `sessions_from` is when they were ended, in milliseconds: a session signed in at or before it is answered `401`, and so is its refresh. Signing in again gives a new one. The provider's own refresh token stays good at the provider, but only this server can use it, with its client secret, and it refuses to.

### Who you are

`GET /api/v1/me` (session) gives the user, and the worlds they belong to:

```json
{"user": {"id": "...", "email": "gm@example.org", "name": "gm", "admin": false, "gm": true}, "worlds": [{"id": "bonk", "role": "gm"}]}
```

Each world has `name` (new in 1.276.0), what its GM calls it, or its id for one with no name, to show where the page would show the id.

A world made from one of the user's designs has `design`, its id and name (see Designs, new in 1.94.0).

A world has what the first screen says of it too, as the world's file gives it, **without opening the world**, so the list stays cheap (new in 1.192.0): `scenario`, the name of the scenario it is playing; `system` and `system_name` (new in 1.230.0), the key and the name of its game system, e.g. `"mysystem"` and `"My System"`, read with the scenario's name, at no further cost; `last_played`, in milliseconds, the time of its last Timeline entry which is not a resume; `seat`, the key of the seat the user holds, if they hold one, and `character`, that character's name, where it is plain text; and `opens`, which is there only as `false`; and `session` (new in 1.266.0), `{"number": 12, "open": true}`, the session being played, or the last one ended with `open` false, once the GM has started one, for the first screen to say which worlds are in session. Each is left out where it is not known, e.g. while another program writes the file. A world is known not to open if its file is of a layout this version cannot read, which one look at the file tells, or if opening it failed since the server started, because it is held by another program or is damaged; opening it again, when it works, takes the mark off. A world which has not been tried since a restart, and is damaged, is not marked until a request has met it, as finding out would be reading every world. `scenario` costs the unpacking of the world's definitions the first time, kept until they change.

### Worlds and members

* Creating a world with a session makes you its creator: its GM, or a player if its scenario has `gm = "auto"`. A world's creator or GM is its **keeper**, shown as `keeper` in the summary, with `role`. The answer still has the tokens, once
* The summary has `seat` (new in 1.227.0), the key of the seat the request plays from, as `GET .../seats` gives it in `character`, where there is one: a player's own, so a client need not read every seat to find it. As `player` is, it is a seat's for a GM of a world with one seat too, with none named
* `POST /api/v1/worlds/{world}/invites` (a keeper) makes an invitation. `{"role": "gm"}` invites a GM, which only a GM can do; otherwise it is a player. It works once, for a week. The code is given only now:

```json
{"invite": {"id": "...", "role": "player", "expires": 1760000000000}, "code": "..."}
```

`{"seat": "red"}` (new in 1.305.0) makes it for that seat, which whoever joins with it takes if it is free: the invitation then has `"seat": "red"`. Only a player's invitation may name one, and the seat must be one the world has, with no player yet, in a world of several.

* `GET /api/v1/worlds/{world}/invites` (a keeper) lists those which can still be used, and `DELETE /api/v1/worlds/{world}/invites/{invite}` takes one back. Replacing the tokens without `?keep_members=true` takes them all back
* `POST /api/v1/join/check` (session, new in 1.279.0) says which world a code is to, by its name, and the role it gives, before it is used, and uses nothing up. It takes `{"code": "..."}`, as joining does, and answers `{"world": "bonk", "name": "Friday at the Cellar", "role": "player"}`, with `"seat": "red"` and `"seat_name": "Red"` (new in 1.305.0) where it names a seat; a code which would not join is `403`, as joining would refuse it
* `POST /api/v1/join` (session) does the same as this with no world named, as a code says which:
* `POST /api/v1/worlds/{world}/join` (session) makes you a member, with the invitation's role:

```json
{"code": "<the code>"}
```

```json
{"world": "bonk", "role": "player"}
```

Nobody loses a role by joining, and someone made GM gives up any character they held: a library character goes back to its library first, with what it gained, as freeing the seat takes it, and while it cannot, as a Prompt waits, the join is `409`, saying why, and the invitation is kept (new in 1.183.0). `403` if the code is not good: used, run out, taken back or for another world. A world's tokens are not invitations. `404` if there is no such world.

* A member sends their session wherever a world's token would go. Anyone else signed in gets `403`
* `GET /api/v1/worlds/{world}/members` (a keeper: the GM, or the world's creator) lists who belongs, in order of id, with the seat each holds, if any, in `character`:

```json
[{"id": "...", "email": "gm@example.org", "name": "gm", "role": "gm", "creator": true, "online": true}]
```

  Each has `online` (new in 1.268.0), whether they have a stream open on the world now, which a page holds once for all its tabs, and, if not, `last_here`, seconds since 1970 when the last closed, left out for one not seen since the server started. It is kept in the server's memory only. The GM's `GET .../seats` has the same two for the seat's holder, and nobody else is told either. A `presence` change (`"changes": ["presence"]`) is sent on the world's event stream to the GMs alone, when a player's first stream opens and when their last has been closed for three seconds, so a page reconnecting is not told as leaving (a GM's coming and going is read in the lists, and not told); it is not on the Timeline, and a window reads the lists again. A user with several tabs, or windows, is one presence. A world token has no user, so it is never shown here

* `DELETE /api/v1/worlds/{world}/members/{user id}` (a keeper, or a member for themselves) takes someone out; another GM only at the creator's word or an operator's (new in 1.221.0), `403` "Only the GM who made this world, or the server's operator, can remove another GM". It gives `{"world": "bonk", "removed": "..."}`, `404` if they are not a member, and `409` for the creator, who stays. They need a new invitation to come back. Where the server takes world tokens, one they hold still opens the world, so replace the tokens too, with `?keep_members=true`, if they had one
* Without sign-in these answer `404`, as a server without it has no members
* **An operator**, named by `--oidc-admins`, can replace a world's tokens and remove a world, as the server's token and the world's creator can (another GM may not, since 1.221.0), and manage the server's users (see Users). It gives no way into a world. `user.admin` says who is one

### Users

The server's users, for its operators alone: a signed-in operator, or the server's token (see The server's users in docs/server/signing-in.md, new in 1.132.0). Anyone else is refused with `403`, no token with `401`, and a server without sign-in answers `404`.

* `GET /api/v1/users` gives everyone recorded, by id, comparing bytes, whether the server keeps a list of GMs, and the latest 50 of what operators did, newest first:

```json
{"users": [{"id": "...", "email": "ann@example.org", "name": "Ann", "first_seen": 1795370000000, "last_seen": 1795373600000, "operator": false, "named_gm": false, "made_gm": true, "gm": true, "blocked": false, "worlds": [{"id": "crypt", "role": "gm"}]}], "lists_gms": true, "acts": [{"at": 1795373700000, "operator": "...", "operator_name": "admin@example.org", "act": "made_gm", "subject": "...", "said": "Made ann@example.org a GM"}]}
```

* Times are milliseconds since the Unix epoch. `last_seen` is when they last signed in or refreshed, so within about an hour of their last request. `operator` and `named_gm` say the server's settings name them, by `--oidc-admins` and `--oidc-gms`; `made_gm` that an operator made them a GM; `gm` whether they are one, for any of those reasons, or as everyone is where `lists_gms` is false. An act's `act` is one of `made_gm`, `unmade_gm`, `blocked`, `unblocked`, `removed`, `replaced_tokens` and `removed_world`; `operator` is left out for the server's token, whose `operator_name` is "the server's token"
* `PUT /api/v1/users/{user}/gm` with `{"gm": true}` makes them a GM, or `false` takes it away; `PUT /api/v1/users/{user}/blocked` with `{"blocked": true}` blocks them, ending their sessions and refusing them sign-in, or `false` lets them in again. Each gives the user as the list does. `409` for one the server's settings name, for the operator themselves, and, for `gm`, on a server with no list of GMs; `404` for no such user
* `GET /api/v1/users/{user}/removal-request` is the signed-in user's own request to have their account removed, `{"asked": 1795373700000}` while it waits, `{"turned_down": 1795373800000}` after an operator said no, and `{}` where there is none. `PUT` asks (a request which waits is kept as it was first asked), and `DELETE` takes it back, or dismisses the answer. Another user's, an operator's too, is `403`, and no one signed in `401`. `POST .../removal-request/turn-down` is for an operator alone, `403` for anyone else, `404` for no such user and `409` where no request waits; it is recorded among what operators did. Removing the user clears the request. A user in the list of users with one waiting has `removal_asked`, the time, and is without it otherwise
* `GET /api/v1/users/{user}/removal` says what removing them would take, before it is done: `{"user": {...}, "characters": 1, "drafts": 0, "designs": 2, "pools": 0, "worlds": [{"id": "crypt", "role": "gm", "only_gm": true}], "refused": "they are the only GM of crypt; remove that world first, or ask them to"}`, `refused` being null where it may be done
* `DELETE /api/v1/users/{user}` removes them, with their library, drafts, designs, pools and places in worlds, giving `{"removed": "..."}`; `409`, with `refused`'s words, where it may not be done
* Each change is recorded, as is an operator's, or the server's token's, replacing a world's tokens or removing a world

### Safety and privacy

The first sign-in page, which says what Charming does for a user's safety and privacy, who sees what, and where the group talks (new in 1.251.0; see The first sign-in page in MVP62.md). Every signed-in user reads it, and their latest read is recorded by the page's version, so a change shows it again. A server without sign-in answers `404`.

* `GET /api/v1/welcome` (signed in) gives the page as it is now, with the user's latest read. `version` is a SHA-256, as hex, of every section's words and the least age; each section has its own `version`, `by` says whose words it is, `charming` or `operator`, and `changed` marks one which changed since the user's read. `min_age` is there where the operator set one; `read` where the user has read it; `current` says they have read it as it is now. Its `text` is Markdown, as notes are (see Markdown in notes in docs/page/module.md):

```json
{"version": "9f2c...", "min_age": 16, "current": false, "read": {"version": "41ab...", "at": 1795370000000, "age": 16},
 "sections": [{"id": "intro", "title": "Before you play", "text": "Charming is a place to ...", "by": "charming", "version": "5d1e...", "changed": false},
              {"id": "gm", "title": "What your GM sees", "text": "Our GMs see everything.", "by": "operator", "version": "c07a...", "changed": true}]}
```

* The sections, in order, each left out where it has no words: `intro`, `table`, `gm`, `players`, `operator`, `kept`, `talk`, then `age` where a least age is set, `own`, the operator's own words, where they wrote any, and `warranty`
* `POST /api/v1/welcome/read` with `{"version": "9f2c...", "age": 16}` records the read, and gives the page as `GET` does. `version` must be the page's now, or it is `409`, "Safety and privacy changed as you read it", to read it again; `age` is the least age the reader confirms, needed, at least `min_age`, where one is set, or `400`. Only the latest read is kept, and it goes with the user
* `GET /api/v1/welcome/words` (an operator, or the server's token) gives what the operators may change: each section's `id`, `title`, Charming's words as `charming`, and theirs as `theirs`, where they gave some (`own` has no `charming`); `min_age`; `contact`, how to reach the operators in their words, left out where they gave none; `example`, Charming's example of their own words, a code of conduct; and the page's `version`
* `PUT /api/v1/welcome/words` (the same) with `{"words": {"gm": "...", "own": "..."}, "min_age": 16, "contact": "ask Sam on the group's Discord"}` replaces them all: a section left out has Charming's words, `own` left out or empty has none, no `min_age` asks nothing of age, and no `contact` says there is none (plain text, at most 300 characters; the page shows it where it says to ask the operator, see Asking the operator to remove an account in docs/server/signing-in.md). Each is plain text, at most 20,000 characters, as a note is; one of Charming's sections given no words, a section there is not, and an age outside 1 to 99 are `400`. `version` is optional, the `version` `GET` gave: sent, the change is `409` if the words have changed since, and records nothing (new in 1.260.0). It gives what `GET` does, or `409` if another operator changed them as this one changed them (new in 1.259.0). A change is recorded among what operators did, e.g. "Changed Safety and privacy: What your GM sees, the least age, 16"
* In `GET /api/v1/users`, each user's `welcome` is `current`, `older` or `never`

## Seats

A scenario can have several characters to play, each a **seat** (see Players and seats in docs/engine/seats.md). A world with one seat is shared by everyone in it, though a library character can be brought into that seat, and none of this is needed.

* `GET /api/v1/worlds/{world}/seats` (any member or token) lists them, in order. `held_by` is for the GM, and `summary` (new in 1.249.0), the game's one line about the character, e.g. `"High elf · Rogue 1 · Criminal"`, is there where its sheet has one and the asker can see the character; `description` (new in 1.279.0), what the scenario says of it, as prose, e.g. `"A quiet *scout*, first to see trouble."`, where it says anything, for a player choosing who to play:

```json
[{"character": "uugh", "id": 4, "name": "Uugh", "taken": true, "yours": false, "playing": "Uugh", "own_dice": false}]
```

* **Every seat of the world** is listed, those the GM added in play after the scenario's, and those set aside, with `aside: true` (new in 1.279.0). A seat set aside stays its player's, who watches until the GM brings it back (see A seat set aside in docs/engine/seats.md)

* `PUT /api/v1/worlds/{world}/seats/{seat}/own-dice` with `{"on": true}` (its player or the GM) has every roll of what the seat plays thrown by hand, each stopping for its faces as an ask answered with own dice does (see Prompts, and Own dice in ENGINE.md). It gives an outcome, `rejected` for anyone else, or for something which is not a seat, and `accepted`, recording nothing, when they are already as asked (new in 1.156.0). `own_dice` on a seat says whether it is on (new in 1.87.0)

* `POST /api/v1/worlds/{world}/seats/{seat}` (a signed-in player) takes a free seat, in place of any you hold. `409` if someone else holds it, and `403` for a GM, who cannot play in a world they run
* `DELETE /api/v1/worlds/{world}/seats/{seat}` (its holder, or the GM) frees it. `404` if nobody holds it
* **A request plays** the seat its session holds. The header `Charming-Character: ugga` names another: the GM can name any, and a player's world token any free one. Anything else is `403`. An event stream takes the same header
* With no header, a world token plays the first free seat, and the GM the first seat
* **Holders of one world token** send `Charming-Holder: <an id they make up>` (new in 1.311.0), so the server tells them apart: a seat one plays is `taken` in the others' seats, and naming it is `409` for ten minutes after the first's last request, and while its event stream is open. The GM's `DELETE` frees it
* **A player with no seat** can read the summary, the log and the seats, and gets `409` from views, actions, `nearby` and `look`. The summary's `player` says which character you are playing, and is left out until you have one
* **A Prompt** can be answered by its character's player or the GM. Anyone else gets `403`
* A seat goes with its member: leaving, being taken out, and replacing tokens without `?keep_members=true` all free it

## Turns

For a game system with turns (see Turns and Encounters in docs/engine/turns.md). Without them, none of this applies.

* The summary's `turns` gives `order`, the slots first to last, by who rolled each; `current`, the slot whose turn it is, or the length of `order` once the round is over; `next` (new in 1.269.0), the slot which comes after it which someone can take, skipping one nobody can, as a dead creature's, round to the first slot once the round is over, left out if none can; and `who`, the ids of everyone who may take it, of those you can see. Otherwise it is left out
* A slot of something you cannot see stays in `order`, as `Something`, as the log says `An unseen creature's turn.`, and `who` leaves it out, so `who` can be empty while `current` is short of the length of `order`
* A player acting out of turn gets the outcome `rejected`, with whose turn it is. It is on the Timeline. The GM can act for anyone at any time: name them with `Charming-Character`, seats or anyone taking part. It is recorded as `GM`, and uses up nobody's turn unless it was theirs
* `POST /api/v1/worlds/{world}/turn` with `{"kind": "end"}` ends the turn: its player, or the GM. In a game whose turns are handed on (`handed_on` in `turns`), `{"kind": "end", "next": "ugga"}` hands it to one yet to act this round, who goes next (see MVP36.md). `{"kind": "rules"}` has the rules take it: the GM
* `POST /api/v1/worlds/{world}/encounters/current` (the GM) with `{"start": true}` or `{"start": false}` starts or ends an Encounter. `{"start": true, "with": [4, "rat"]}` says who takes part; without `with`, it is those in the same place, or on the same map, as a seat's character (see The GM in docs/engine/gm.md)
* `GET /api/v1/worlds/{world}/encounters/current` (the GM) gives `could`, the ids of those who could take part, and `ticked`, those who would without `with`. `difficulty` is how hard an Encounter with those ticked would be, as the game system's `difficulty` says, e.g. `"Hard"`, or left out if it says nothing. `?with=4,7,rat` gives it for those instead (new in 1.37.0)
* **Prepared encounters** (see The `encounter` block in MVP44.md, new in 1.95.0): `GET /api/v1/worlds/{world}/encounters` (the GM) lists the scenario's, each with `name`, `label`, `notes`, `read_aloud` and `treasure` (new in 1.99.0), `place`, its id, `creatures`, each with its `name`, `label`, `count`, its `dice` where its count is rolled as it starts, `"1d4"`, its `count` then 0 (new in 1.243.0), and the `entity` it moves, if it is one of the scenario's, `started`, whether it has been started in this world, and `starts`, what starts it besides the GM: each trigger on the world's maps whose effects start it, `{"kind": "trigger", "map": 3, "label": "The far wall wakes", "on": "enter", "place": "The far wall", "spent": false, "enabled": true}`, `place` being where it watches, in words, then each of the game's rules which starts it, `{"kind": "rule", "name": "ambush"}` (new in 1.131.0). `GET .../encounters/current?prepared=goblin_rush` gives `difficulty` with its creatures beside those `with` names, or those ticked, worked out with nothing made, and `could` and `ticked` as above, but that only the seats' characters are ticked, as its own creatures are listed by themselves (new in 1.106.0), and `&leave_out=troll` leaves creatures out by name, and `&counts=goblins:3` weighs that many of a creature, a creature whose count is dice being weighed at their mean otherwise (new in 1.243.0), and `worth` (new in 1.100.0), what its creatures are worth against the budget of those beside them, as the builder's is, if the game system declares `worth`; an encounter the scenario has not is `404`. `POST .../encounters/current` with `{"start": true, "prepared": "goblin_rush", "with": [4], "leave_out": ["troll"], "counts": {"goblins": 3}}` starts it in one tick: its creatures, but those left out, as many of each as `counts` says, from 0 to 100, in place of its `count` or its points, a count of dice not given being rolled (new in 1.243.0), made or moved to their points, or the nearest free cell, and turns started with them and `with`, or, without `with`, those on the same map as them. Each entry it makes is by `encounter goblin_rush`. While an Encounter runs, its creatures are made and placed as ever, and they and `with` join it, each rolling for a slot as one joining part way through does (new in 1.102.0). `prepared` with other than `start: true`, or `leave_out` or `counts` without `prepared`, is `400`, and `counts` naming no creature made from a definition, or over 100, is refused `POST .../encounters/{encounter}/treasure` (the GM) gives its treasure through the game's rules in one press, `{}` as a body (new in 1.307.0)
* **Endings** (see Endings in docs/dsl/scenarios.md, new in 1.103.0): `GET /api/v1/worlds/{world}/endings` (the GM) lists the scenario's, in the order written, each with `name`, `label`, `read_aloud`, `notes` and `rewards`, each left out if it has none, and `likely`, whether its condition holds now, with `ended`, the name of the one it ended with, or left out. `POST .../end` with `{"ending": "red_wins"}` ends it with that ending, its rewards given in the same tick, or with `{}` with none; an ending the scenario has not is `400`, and a world already ended is refused, saying so. Only the GM may do either. The summary's `ending`, once it has ended with one, has its `name`, `label`, `read_aloud` and `rewards`, never its `notes`
* **Random tables** (see Random tables in docs/dsl/tables.md, new in 1.242.0): `GET /api/v1/worlds/{world}/tables` (the GM) gives `tables`, the random tables the GM may roll on, those with a label, by label, each with `name`, `label` and `dice`, and `command` (new in 1.338.0) where the table says by `rolled_by` what its roll does, `{"name": "weather", "label": "Weather", "dice": "2d6", "command": {"name": "roll_weather", "label": "Roll the weather", "on": [12]}}`: `{"name": "crowd", "label": "What the crowd shouts", "dice": "1d6"}`. `POST /api/v1/worlds/{world}/tables/{table}/roll` (the GM) with `{"secret": false}` rolls one, by its name, secretly with `true`, so only the GM sees the roll and its message. It answers as an action does, and once accepted with `rolled`: `total`, `key`, the key of the row chosen, e.g. `"3-5"`, `row`, the row as content reads it, a value of kind `object`, `said`, e.g. `"Again!"`, and `encounters`, the prepared encounters its row names, in its columns' order, each with `name` and `label`, `[{"name": "goblin_band", "label": "Goblin band"}]`, or none, for the GM to start (new in 1.244.0), and `then` (new in 1.323.0), the rows a row which rolls another table went on to choose, each `{"table": "trinkets", "label": "Trinkets", "total": "4", "key": "3-4", "row": {...}, "said": "Bent key"}`, in order, or none; `encounters` takes in those their rows name A table which is no random table with a label is refused, `"There is no random table `nothing` for the GM to roll on."`. A roll on a table in the Timeline's records has `table`, with `table`, `key`, `row` and `said` (see Rolls as records in docs/dsl/rolls.md)
* **Sessions** (see Sessions in docs/engine/seats.md, new in 1.217.0; each start and end is told to the world's other members on their own streams, see Your own notices, new in 1.268.0, and is a line of the Event Log, so the players' and GMs' Discord channels read it): `POST /api/v1/worlds/{world}/session` (the GM) with `{"kind": "start"}` starts the next session, and with `{"kind": "end", "played": [4, "red"]}` ends it, counting it for each named, by id or key; each answers as an action does, refused with a reason as "Session 1 is being played: end it first." or "No session is being played.". `GET .../session` (the GM) gives `session`, left out until one has started, and `players`, each character in a seat, in seat order, with `character`, its id, `name`, `acted`, whether its player acted in the session (an action, a reaction or an answer), for the GM's tick, and `sessions`, those counted for it so far; and `questions` (new in 1.268.0), what the game and scenario ask the GM as the next session starts, `[]` while one is being played or none is asked: each `{"question": "rested", "text": "Did the party rest since last time?", "answers": [{"answer": "long", "label": "Long Rest", "command": "long_rest", "command_label": "Long rest"}]}`, in the order they are declared. **The server runs nothing itself**: a client starts the session, then runs the command of each answer the GM chose with `POST .../commands`, `on` the characters ticked (see Commands), as the page does. Between sessions a player is offered only actions with `downtime`, and one taken is refused "Between sessions, only downtime." **Attendance** (new in 1.279.0, see Attendance in docs/engine/seats.md): a start may say who is here, `"attendance"`, and `{"kind": "attendance", "session": 3, "attendance": [...]}` says it again; `GET .../session` gives `members`, `free` and `attendance`, and `GET .../attendance` the record across sessions, a player's own for a player
* `{"join": "gnarl"}` adds someone part way through, who rolls for a slot, and `{"leave": 7}` takes someone out: their slot goes, and if it was their turn, it ends
* The summary's `turns` also has `slots`, the id of who rolled each slot, as `order`, or left out for one you cannot see, and `participants`, the ids of everyone taking part you can see
* **What is left of a turn** (new in 1.127.0): the summary's `turns` has `left`, for a player each of their characters and what they command taking part, and for the GM whoever's turn it is, each `{"entity": 4, "budgets": [{"attribute": "ACTIONS", "label": "Actions", "left": "0", "most": "1"}]}`: every attribute which fills again as a turn starts (a `refill` on `engine.turn_started`), a number, not hidden and which the viewer may see, with what is left and, as `most`, what it fills to, if that is a number. It is left out with none
* `POST /api/v1/worlds/{world}/turn` with `{"kind": "move", "slot": 7, "after": 4}`, or `"before"`, or neither to go first (the GM), moves a slot, named by who rolled it. Whose turn it is does not change
* `{"kind": "now", "slot": 7}` (the GM, new in 1.104.0) brings that slot up now: it takes the current place, whoever was up comes straight after it, and its turn starts
* `{"kind": "delay", "after": 4}` moves the current slot to after a later one, for good, and the next slot comes up: its player, or the GM. A turn already used cannot be delayed
* `{"kind": "give", "to": "ugga"}` (the GM) gives a character an action, whoever's turn it is: its player takes it, and it counts against nobody's turn. `{"kind": "take_back", "from": "ugga"}` takes back one not yet taken
* `GET /api/v1/worlds/{world}/turn` gives `given`, the ids of those with an action given and not taken, and `refused`, the actions refused only for being out of turn which can still be allowed: the last for each character, if nothing has happened to them since, e.g. `{"entry": 52, "what": "Poke, by Ugga"}`. `{"kind": "allow", "entry": 52}` plays it as it was asked, by its player, counting against nobody's turn, and `{"kind": "refuse", "entry": 52}` refuses it: it is not offered again, and its player's Log says "The GM did not allow Ugga's Poke." (new in 1.204.0). One is no longer offered once the turn it was asked in ends. A player is sent neither: both are `[]` (new in 1.37.0)
* **Held actions** (see Readied actions in docs/engine/turns.md). `GET .../turn` also gives `ready`, the `ready` blocks the character whose turn it is can hold an action for, e.g. `{"ready": "ally_hurt", "label": "When one of the watch is hurt"}`: for a player, their own character's, in its turn; and `held`, the actions held of characters you can see, each with `who`, `action`, `inputs`, `label` (e.g. `"Strike Ghoul"`), `ready` and `waits_for` (its block's label). The summary's `turns` has `held` too
* **What the rules did** (see What the rules did, said in docs/engine/gm.md). For the GM, `GET .../turn` also gives `by_rules`, the turns the rules took since someone else last ended one, and since the last Encounter ended, oldest first, at most 20: each with `who`, `tick`, `lines`, the Event Log's lines for what it did, and `nothing`, why the rules did nothing, when `lines` is empty (new in 1.245.0), and `undo`, what the tick it was taken in was, e.g. `"ending a turn"`, while it can still be undone, or left out. `POST .../undo` with that `tick` undoes it, and what came after it. What was undone is left out. A turn ended by the rules is `Ended` with `by_rules: true` on the Timeline. A player is sent `[]` (new in 1.66.0)
* `{"kind": "ready", "action": "strike", "inputs": {"target": {"kind": "entity", "value": 7}}, "ready": "ally_hurt"}` holds one of the actions the character whose turn it is can take now, as one of the turn's actions: its player, or the GM. A `free` action, and one which wants a place chosen as it is taken, cannot be held. When the block's trigger happens, the holder is asked through a Prompt (see Prompts), its `reaction` being `ready ally_hurt`, and on yes the action is taken. A Prompt for it is answered as any other. The hold ends unused as the holder's next turn starts
* `{"kind": "fire", "who": "bryn"}` (the GM) has a held action taken now, with no Prompt

## Editing the world

`POST /api/v1/worlds/{world}/edits` (the GM) changes the world directly (see GM edits in docs/engine/gm.md). Nothing is set off by it: no rules run, and no time passes. Entities are named by id or key, and `reason` is optional, and shown only on the Timeline:

```json
{"kind": "set", "entity": "rabbit", "attribute": "LIF", "value": {"kind": "number", "value": "1"}, "reason": "The healer got there first"}
{"kind": "clock", "clock": "alarm", "value": "3"}
{"kind": "move", "entity": "stone", "to": "uugh", "holder": "hand"}
{"kind": "move", "entity": "sword", "to": "uugh", "holder": "pack", "anyway": true}
{"kind": "create", "name": "Old Gnarl", "key": "gnarl", "entity_type": "creature", "location": "cave", "values": {"LIF": {"kind": "number", "value": "9"}}}
{"kind": "create", "name": "Potion of Healing", "definition": "potion_of_healing", "location": "brannoc", "holder": "pack"}
{"kind": "remove", "entity": "stone"}
{"kind": "rename", "entity": "goblin_2", "name": "Snaggletooth"}
{"kind": "show", "asset": 9, "to": ["ann"]}
{"kind": "reveal", "entity": "ring", "grant": "radiance"}
{"kind": "show", "asset": 9}
{"kind": "hide", "asset": 9, "from": ["ann"]}
{"kind": "hide", "asset": 9}
{"kind": "portrait", "entity": "villain", "asset": 9}
{"kind": "portrait", "entity": "villain", "asset": 0}
{"kind": "start_status", "entity": "uugh", "status": "sheep", "lasts": 6}
{"kind": "start_status", "entity": "ogre", "status": "sheep", "anyway": true}
{"kind": "start_status", "entity": "uugh", "status": "sheep", "until": "next_turn_end"}
{"kind": "start_status", "entity": "uugh", "status": "sheep", "source": "villain"}
{"kind": "end_status", "entity": "uugh", "status": "sheep"}
{"kind": "end_sustain", "instance": 12}
{"kind": "play", "seat": "uugh", "entity": "rabbit", "lasts": 3}
{"kind": "play", "seat": "uugh"}
{"kind": "end_play", "seat": "uugh"}
{"kind": "place", "entity": 4, "at": {"x": "3", "y": "4"}, "facing": "90"}
{"kind": "place", "entity": 4, "map": 1, "at": {"x": "3", "y": "4"}}
{"kind": "unplace", "entity": 4}
{"kind": "barrier", "new": {"name": "Back door", "entity_type": "door", "values": {"LOCKED": {"kind": "bool", "value": true}}}, "map": 1, "points": [{"x": "5", "y": "1"}, {"x": "5", "y": "2"}], "clear_walls": true}
{"kind": "barrier", "entity": "gate", "edges": [{"cell": {"x": "2", "y": "1"}, "side": 3}]}
{"kind": "move", "entity": 4, "to": "off_map"}
{"kind": "wall", "map": 1, "add": {"points": [{"x": "4", "y": "2"}, {"x": "9", "y": "2"}], "stops": ["move"]}}
{"kind": "wall", "map": 1, "remove": 12}
{"kind": "paint", "map": 1, "terrain": "mud", "label": "Mud", "color": "#6b5a3a", "cells": [{"x": "3", "y": "3"}], "on": true}
{"kind": "ground", "map": 1, "ground": "cobbles", "cells": [{"x": "3", "y": "4"}], "on": true}
{"kind": "region", "map": 1, "name": "crypt", "label": "The crypt", "cells": [{"x": "5", "y": "5"}], "visible": false}
{"kind": "region", "map": 1, "name": "crypt", "remove": true}
{"kind": "site", "map": 1, "site": "millford", "add": {"at": {"x": "4", "y": "3"}, "to": "millford", "icon": "town", "label": "Millford", "note": "A market on Thursdays"}}
{"kind": "site", "map": 1, "site": "millford", "found": true}
{"kind": "site", "map": 1, "site": "millford", "remove": true}
{"kind": "map", "map": 1, "set": {"scale": "5", "fog": "sight"}}
{"kind": "map", "map": 1, "set": {"tilesets": ["plains", "buildings"], "base": "grass", "wall_look": "stone"}}
{"kind": "map", "map": 1, "set": {"grid": "hex", "columns": 12, "rows": 8, "scale": "5", "orientation": "flat"}}
{"kind": "free_move", "on": true}
{"kind": "accept_dice", "on": true}
{"kind": "time_runs", "on": true}
{"kind": "gm", "mode": "manual"}
{"kind": "rules_play", "entity": "ghoul", "on": true}
{"kind": "bring", "map": 1}
{"kind": "seat", "entity": "red", "change": "aside"}
{"kind": "seat", "entity": "red", "change": "back"}
{"kind": "seat", "change": "add", "name": "Lee"}
{"kind": "seat", "entity": "lee", "change": "add"}
{"kind": "batch", "reason": "They all step back", "edits": [{"kind": "place", "entity": 4, "at": {"x": "3", "y": "4"}}, {"kind": "unplace", "entity": 5}]}
```

Values are in the form they are stored in (see Game state). `create` gives `entity_type` or `definition`, and may give `description`, what is seen there, said in words in place of its definition's (new in 1.172.0; it is on the `edited` entry, with the rest of the edit). `rename` gives the GM's name in place of the entity's own and any number (see Names told apart in docs/engine/worlds.md), and is refused for an empty name or the one it has. The answer is an outcome: `accepted`, `rejected` while a Prompt waits, or `halted` with the reason if the edit cannot be done, which is on the Timeline.

`gm` switches the GM's mode, `auto` or `manual`; the summary's `gm` says which it is. Switching to automatic approves a request for time waiting, and has the rules take a turn waiting for the GM. `rules_play` hands a character to the rules, or takes it back: in turns, the rules take its slot as an automatic GM's would, whatever the mode. The summary's `rules_play` lists the ids of those the rules play. Both are refused if they would change nothing, e.g. `The GM is already manual.` (see The GM's hands free in docs/engine/gm.md, new in 1.38.0)

A `create` with `holder` is made in that slot or container of `location`, with the checks of a `move` into it, so one it cannot take is refused and nothing is made (new in 1.148.0). `end_status` ends every instance of that status on the entity, each source's and every stack. `place` stands something at a point, on the map it is on, or on `map`, which something on no map needs. `facing` is optional. `unplace` leaves it on its map with no position, in the GM's tray. `barrier` stands a barrier along a line, `points` or on a hex map `edges` as a wall's are: `entity`, one there is, on its map or `map`; or one made as `new` says, `name` and `entity_type` or `definition`, `key` if it is wanted, else one from its name, and `values`, as a `create`'s, in place of its type's or definition's (new in 1.170.0), on `map`. It stands where the line starts. With `clear_walls`, what of the map's walls lies along the line is removed, or cut, each part left a wall of its own (new in 1.169.0, see Doors are entities in docs/engine/maps.md). A thing whose type has no `barrier`, or a line off the map, is refused, and nothing is made. `move` with `to` of `off_map` takes it off every map. A `batch` is one tick and one `edited` entry, and all of it happens or none does. It gives one `reason`, of its own, and holds no batches. See Maps.

A wall gives `points`, or on a hex map `edges`, each `{"cell": {"x": "3", "y": "4"}, "side": 2}`, and `stops` is `move`, `senses` and the names of senses, both by default, and `look`, a wall of the map's tile sets it is drawn with. `paint` puts terrain on cells, making it if it is new, and `"on": false` takes it off them. `ground` puts a ground of the map's tile sets on cells, taking any other ground off them, and `"on": false` takes it off; a ground, a set or a look which the server or the map's sets do not have is `400`, with why (see Tile sets). On a measured map a cell is a square of the hidden lattice. `region` makes a region, or replaces its cells. `visible` of `false` is for the GM alone.

`bring` puts each seat's character on that map, at an `entry`, or in the tray if there is none, and sets nothing off, but those named in `leave_out` (new in 1.304.0), which stay where they are.

`seat` (new in 1.279.0) sets a seat of the world aside, `"aside"`, taking its character off the maps and, in a tick of its own first, out of an Encounter's turns, or brings it back, `"back"`, beside the party; or makes a seat, `"add"`: of an entity there is, with a key and of a seat's type, or, with `name` and no `entity`, of a new character of the type of the world's first seat, with a key made from its name, standing beside the party. Each is refused, `halted` with why, where it cannot be, e.g. "Red is set aside already" (see A seat set aside and A seat added in play in docs/engine/seats.md).

`site` changes a site on a map (see Sites, and Sites in docs/dsl/maps.md), by its name, `site`, with one of: `add`, a new one, or `set`, all of one again, each with `at`, `to`, the map it leads to by id or key, and `icon`, `label`, `note`, `found` and `visible`, which may be left out (a `pin`, its map's name, none, false and true); `at`, to move it; `found`, true when the players know of it, or false to forget what sight found; `visible`, false to hide it from players; and `remove`. Two at once is `400`. A site may not lead to its own map, nor stand on another's cell, and an `icon` is one of the site icons; any of these is refused as a game refuses. An edit of a site hidden before and after is for the GM alone (new in 1.240.0).

`map` changes a map's settings: for `grid` of `square` or `hex`, `columns`, `rows` and `scale`, and `orientation` for `hex`; for `measured`, `width`, `height` and `step`. `fog` and `ambient` are for any, and `tilesets`, `base` and `wall_look` (see Tile sets), an empty `base` or `wall_look` for none. Anything left out stays as it was. A smaller map sends what it no longer has room for to the tray. **Changing `grid`**, even to `none`, sends everything on the map to the tray, and leaves out its walls, terrain and regions, so ask first. It is how a map with no positions gets a grid.

## The GM's screen

`GET /api/v1/worlds/{world}/entities` (the GM) lists everything in the world, with what can be created, and whether the game system has turns:

```json
{"entities": [{"id": 4, "key": "uugh", "entity_type": "character", "name": "Uugh", "whereabouts": "Cave", "parent": 2, "seat": true}],
 "types": ["character", "creature"], "definitions": ["stone"], "turns": false,
 "place_types": ["place"], "sees": false, "units": "feet"}
```

A row has `number` (new in 1.227.0) where more than one thing of its name is in the same place: which of them it is, from 1, in order of id, counted over everything, whatever page is asked for. `name` is as the world keeps it, so a client which shows "Goblin 2" for a `name` of "Goblin" and a `number` of 2 need not count them itself.

The list is paged (new in 1.222.0): `?limit={n}`, from 1 to 5,000, which it is with none, gives the first `n` entities after `?after={id}` (0 by default), and `next`, the id to give as `after` for the page after it, while there is more; the other fields are on every page. A world with fewer than 5,000 entities, which is every world made by hand, is one page, with no `next`. `0` or more than 5,000 is `400`.

`type_words` (new in 1.300.0) is what each of `types` says of itself, by its key: `label`, its name as said to people, `short`, one line, and `help`, more, each left out where neither the type nor one it extends says it, and a type which says nothing of itself left out (see Entity types and attributes in docs/dsl/entity-types.md). A client names a type by its `label`, else its key in words, and says its `short` where it is chosen.

`place_types` are the kinds a new place with a map may be, the game's types which are maps (new in 1.168.0), and `sees` whether its creatures see, so a new map may hide what the party cannot see: a client makes a place with `create` and gives it a grid with `map` (see Editing the world), as Add a map... on the page does.

`parent` is what it is in or on, a map, a place or what holds it, left out for what is in nothing, so a client can show the scene by place (new in 1.65.0). Something in a slot or container has `holder`, e.g. `{"name": "main_hand", "label": "Main hand", "order": 1}`, `order` being its place among the slots and containers of what holds it, as the game declares them, its parents' first; and something of an Ability Kind has `ability`, the kind's label, e.g. `"Features"`, so a client can group what a thing holds as its sheet does (new in 1.131.0).

**Definitions drawn as options** (new in 1.196.0). `GET /api/v1/worlds/{world}/definitions/{definition}/card` (the GM) and `GET /api/v1/designs/{design}/definitions/{definition}/card` (the design's owner) give a definition as its type's `card` form draws it in the place `{"name": "option"}`, as the character maker draws an option (see An option drawn by its game's card in ENGINE.md): `{"card": {...}}`, a form model as an option's `card` is, with `title` the definition's name and its `parts`, made alone, with what it grants, in a world of its own which is never kept. A definition whose type has no sheet with a `card` gives `{}`, and a client draws its name alone; one the game does not have is `404`. A client asks for the one pointed at or chosen in a picker of definitions: Give an item, Add to the world and an ending's rewards. Its `subject` is not an entity to ask about: do not ask the server to explain a value of it.

`GET /api/v1/worlds/{world}/catalogue` (the GM) gives what the GM can make, and where things can go, for a client's Add and Move (new in 1.148.0). It changes only with the content, so is apart from `entities`:

```json
{"definitions": [{"name": "healing", "label": "Potion of Healing", "type": "potion"}, {"name": "rope", "label": "rope", "type": "thing"}],
 "holders": {"hero": [{"name": "main_hand", "label": "Main hand", "holds": "thing", "slot": true},
                      {"name": "pack", "label": "Pack", "holds": "thing", "slot": false}]},
 "types": {"potion": ["potion", "thing"], "hero": ["hero", "being"]},
 "barriers": [{"type": "door", "label": "Door", "asks": [{"name": "LOCKED", "label": "Locked", "kind": "bool", "default": false}, {"name": "LOCK_DC", "label": "Lock DC", "kind": "number", "default": "15"}, {"name": "UNLOCKED_BY", "label": "Its keys", "kind": "entities", "of": "item"}]}, {"definition": "portcullis", "label": "Portcullis", "type": "door", "asks": []}]}
```

`definitions` are every definition, by its name, or its key if it has none, in order of name, then key, with its type; `holders`, each concrete type's slots and containers, its parents' first, with the type each holds and whether it is a slot, for those with any; and `types`, every type with the types it extends, itself first, so a client offers only a slot or container whose `holds` is among the types of what goes in it. `barriers` is what the map's Doors tool can make along a line (new in 1.169.0): each type with a `barrier`, labelled by its name in words, and each definition of one, by its label, which can be made with nothing given. Where the game's recipes make an entity `at` a line they ask for, as a fifth edition game's A door does, it is only the types and definitions those make, so a spell's wall, which the rules make, is not offered. Each has `asks` (new in 1.170.0), what a GM sets on one made, beside its name: each of its type's attributes with a `label`, not `hidden`, and not its player's to write, which is true or false (`bool`), a number, text (`string`) or one of a list (`enum`, with its `values`), by its `name` and `label`, with its `default`, its definition's value or its type's where that is written as a value, a number as text, else none. One holding an entity (`entity`), or a list or set of them (`entities`), such as a door's keys, is asked too (new in 1.171.0), with `of`, the type of what it holds, for a client to choose from the world's own things of that type (`GET .../entities`, and `types` above for those which extend it), and no `default`; it is sent in `values` as `{"kind": "entity", "value": 9}` or `{"kind": "list", "value": [...]}` of them. A `default` is left out where there is none.

`GET /api/v1/worlds/{world}/views` lists the views you can see, each with its `name` and `label` (its `label` in the game, else its name in words, e.g. `"Gm plans"`; new in 1.250.0), with `subject_type` for those shown of an entity. A view with `visible` is listed for the GM alone. With `?subject={entity id}`, only those which can show it.

The GM can name anything in `Charming-Character`, by key or id, to see its actions and act for it. Without it, the GM's requests still use the first seat.

### Bring a library character

`POST /api/v1/worlds/{world}/seats/{seat}` with `{"library": "<character id>"}` brings a character from your library into a free seat (see Library characters in seats in docs/engine/characters.md).

```json
{"world": "table", "character": "uugh", "offered": true, "left_out": ["TITLE is not part of this seat"]}
```

* With a human GM, `offered` is `true`, and it waits for them. With an automatic GM it takes the seat at once, or the game refuses it, `200` with the outcome `rejected`, e.g. "Tamsin's question waits: Roll 1d20 for Religion. Answer it first, as only one question waits at a time.", and the offer and the seat are let go, as they are when the GM accepts one the game refuses
* `left_out` says what of it the seat cannot use. It replaces the seat's own character whole (see Bringing a library character into a seat in docs/engine/characters.md): a value it has not goes back to what a new entity of the seat's type has, its definition's or its type's default, and the seat's stays only for one with neither, or one marked `seat = true`. `replaced`, left out when nothing goes, says in words what of the seat's own character goes, e.g. `["Brannoc's things go: Fighter, Human, Shield, Longsword +1", "The choices Brannoc was made by go", "Back to their defaults, as the character has none: Sneak 30 → 1"]` (new in 1.198.0)
* `layers_differ`, if the house rules it was made with are not the world's under its scenario, says how, e.g. "made with Generous Dicey, which this world does not have", as the GM's offer says it; with an automatic GM, its player is told so as it is seated (new in 1.142.0)
* `409` if the character is already in a world, is of another game system, someone holds the seat, or you already have a library character in this world. `403` if you stopped being a member of the world as you offered it, so no offer is left that nobody can accept. While it is offered or seated, it cannot be changed or removed, and a character in your library says where it is, in `world`, and `seat` (new in 1.318.0), and `offered`
* `GET /api/v1/worlds/{world}/offers` (the GM, or the world's creator) lists what waits, with its values and what would be `used` and `left_out`, and `replaced`, what of the seat's own character would go, as above
* `GET /api/v1/worlds/{world}/offers/{offer}` (the same) reads one, as its entry of the list does, or `404` (new in 1.191.0)
* `GET /api/v1/worlds/{world}/offers/{offer}/sheet/{page}` (the same) reads the offered character on its game's sheet, as `GET /api/v1/characters/{character}/sheet/{page}` gives it to its owner, with `-` for the first page; it is read only, and `404` once the offer is answered or if its game has no sheet (new in 1.262.0). Its entry in the list has `summary`, the sheet's one line about it, e.g. "High elf · Rogue 1 · Criminal", left out where the sheet has none (new in 1.260.0)
* `POST /api/v1/worlds/{world}/offers/{offer}/accept` puts it in the seat. It is on the Timeline as an edit, and sets nothing off
* `DELETE /api/v1/worlds/{world}/offers/{offer}` refuses it, or withdraws it, for the player who made it. Only while it waits: once it is in its seat, it is `404`, as only taking it back brings it out. Anyone not a member of the world is `403`, whatever is offered
* `POST /api/v1/worlds/{world}/offers/{offer}/send-back` `{"reason": "Red needs a weapon for this one."}` (the GM) sends it back with a reason: it is no longer offered, and the character in the library has `sent_back`, with `world`, `seat` and `reason`, until it is offered again. A reason is plain text, from 1 to 500 characters
* An offer has `edits`: those made in the library since the character last played, or since it was made, each with its `change` (see Editing a character). Accepting it says them on the Timeline, in the `edited` entry
* `GET /api/v1/worlds/{world}/seats/{seat}/take-back` (its holder) says what would go back to the library, `house_rules`, what the world's rules now offer the character or ask of it which the game it was made by did not, each a line, and `house_rules_steps`, the steps of its making they are of (new in 1.352.0; left out where there are none, see Characters made before the rules changed in docs/engine/characters.md), and `left_behind`: what stays in the world, which is items and values naming an entity. `ending` lists the statuses on it. They end first, with what the game says happens then, so the values shown may change. If one stops at a Prompt, nothing goes back: answer it, and take the character back again. `POST` to the same path takes it back; should the library then fail to keep it, the statuses' ending is undone, an `Undone` entry, so it is in its seat as it was. Its name and values replace those in the library, what the seat could not use is kept, and its `system_version` becomes the world's. The entity stays in the world, and its seat is free. `409` while a Prompt waits; the game refusing to end its statuses is `200` with the outcome `rejected`, and nothing goes back
* Freeing the seat, leaving, being taken out, being made GM by an invitation, or replacing the tokens without `keep_members` takes the character back first, as `POST .../take-back` does, with what it gained; while it cannot, as a Prompt waits, it is refused with why, e.g. `409` "Grok is a library character, and goes back to its library with what it gained first: A Prompt is waiting. Answer it first.". The world being removed, or a chapter which drops its seat, releases it unchanged. A restart of the chapter it took the seat in puts it back, and so does an undo past the tick it took the seat. An undo past its going back leaves it in its library, and the entity in the world as the world's own (see Leaving a world in docs/engine/statuses.md). `409` if the world does not have it in its seat yet, e.g. while a Prompt keeps it from being seated again

## Drafts

A character being made, by a game system with a `choice_process` (see Creation in docs/engine/characters.md and Choice processes in docs/dsl/choice-processes.md). A draft belongs to a signed-in user: anyone else gets `404`, and a server without sign-in answers `404`. The rules are the server's, so a client cannot finish a character which breaks them.

| Call | Does |
|---|---|
| `GET /api/v1/drafts` | The user's drafts, each with `id`, `system`, `name`, `character`, `at` and `available`, which is false if its game system has left the server. An edit has `editing`, the character's name, and for one in the library `edits`, its id, so a client shows the edit with the character; for one of a seated character `world`, and `requested` while it waits for the GM (new in 1.200.0) |
| `POST /api/v1/drafts` `{"system": "dicey"}` | Starts one, `201`. `422` if the game system has no character creation, `409` if the user has 20 drafts. `"world": "<id>"` makes it for a seat of a world the user is in, as that world plays the game (new in 1.339.0, see Characters fitting a scenario in docs/dsl/scenarios.md): `403` for a world the user is not in, `400` with `layers` too, `422` if the world's game system is another. `"layers": ["generous_dicey"]` makes it with Content Layers under any scenario, which its `state` keeps as `layers`; one for a scenario alone is `422` (new in 1.139.0, see Content Layers in docs/dsl/content-layers.md) |
| `GET /api/v1/drafts/{draft}` | The draft |
| `DELETE /api/v1/drafts/{draft}` | Throws it away |
| `GET /api/v1/drafts/{draft}/steps/{step}/options?group=&q=&page=` | A page of a step's options, at most 24 |
| `PUT /api/v1/drafts/{draft}/steps/{step}` `{"revision": 7, "choice": ...}` | Makes or replaces a step's choice. `409` with `takes_off` if it would take off later choices, until sent with `"confirm": true` |
| `POST /api/v1/drafts/{draft}/steps/{step}/reach` | Goes to a step. `422` if an earlier one is unfinished |
| `POST /api/v1/drafts/{draft}/steps/{step}/roll` `{"revision": 7}` | Rolls, if a roll is due. With `"keep": true`, keeps a roll whose dice have changed since |
| `POST /api/v1/drafts/{draft}/finish` | Adds the character to the library, removes the draft, and answers `201` with the character. `409` with the problems, if there are any |
| `GET /api/v1/drafts/{draft}/sheet`, `.../sheet/{page}` | A page of the sheet beside the steps, for a process which shows a `sheet` (see Sheets). `?finished=true` gives it as finishing would leave it, with the levels gained after it, for Review, each value finishing changes with `was` |
| `GET /api/v1/drafts/{draft}/explain/{path}` | A value of the draft's sheet explained by its path, e.g. `character%2Fabilities%2FINT%2Fstat`, as `.../explain/{attribute}` explains an attribute |
| `POST /api/v1/drafts/{draft}/sheet/preview` `{"step": "skills", "choice": ..., "page": "character"}` | The page as the choice would leave it, each value it changes with `was`. Nothing is changed. The browser's module answers the same, as `sheet_previews`, for several pages at once; a page with no module asks this |
| `GET /api/v1/systems/{system}/creation` | What the browser's module needs, cut down: no scenario, actions or rules, no source spans, and only the tables, definitions and functions making a character can reach (new in 1.340.0). Gzipped (`Content-Encoding: gzip`) when `Accept-Encoding` allows gzip, as for the module. `?layers=generous_dicey,...` gives it with a draft's Content Layers (new in 1.139.0), and `?world=<id>` as a world plays it, its scenario's rules for characters too, for a member of the world (new in 1.339.0). It has an `ETag`, checked each time (`Cache-Control: private, no-cache`): `If-None-Match` with it gives `304`, and no body, until the game system or its layers change (new in 1.207.0) |
| `GET /creation.wasm`, `GET /maps.wasm` | The engine for the browser, of this server's version, as two modules: `creation.wasm` for making a character and its sheet, and `maps.wasm` for a map's previews (see Working it out in the client); each `404` if it was not built (new in 1.159.0: before, both were `/engine.wasm`). It needs no session. It is sent with brotli (`Content-Encoding: br`) when `Accept-Encoding` allows it, else gzipped (`Content-Encoding: gzip`) when it allows gzip, as every browser's does, a quarter of its size; otherwise it is sent as it is. `/workshop.wasm` and the page's own scripts and style are sent the same way. `GET /maps.wasm?v={stamp}`, with the stamp the page names in its `charming-maps` `meta` (`charming-creation` and `charming-workshop` for the others), may be kept for good; without it, it is checked each time; with a stamp it no longer has, it is `410` (new in 1.195.0). |

A `choice` is one of

```json
{"text": {"text": "Sable"}}
{"value": {"id": "BRAWN", "value": "4"}}
{"picked": {"chosen": ["cudgel"]}}
{"picture": {"asset": "9f2c41d07a6b4e38b1c05d7e2a8f6c13"}}
```

A `picture` step (new in 1.315.0), the character's portrait, takes one of your library's pictures by its id (see Pictures), or one of the game's own which its `offered` lists (`art:` and the file's name, new in 1.321.0; any other `art:` is `400`), or `{"picture": {"asset": null}}` to take it off, as it is optional: it is `400` for a picture you do not have, or a sound. Its step in `steps` has `kind` `"picture"` and `picture`, the id chosen, where one is. A character made with it has `portrait`. An edit's `picture` step is `fixed`.

* A draft's answer has `revision`, `steps`, `budgets` (those which apply now, see Choice processes in docs/dsl/choice-processes.md), `sheet`, `errors` (why a value in `sheet` shows "—", one line each, if any did), `problems`, `can_finish`, `log`, `character` (the name chosen, or for a level's draft the name of the character it levels), `name`, `version`, `adds_levels`, which says a level can go on top of it at Review, so it is made at a higher level (see Levels), `moved_from`, which is the version it was begun under if that is not this one, and `state`, which is what the browser's module works from. `state` has no generator: its `rng` is always 0, so a client cannot see what the dice will say
* A change from an old `revision` gets `409`: read the draft again. A choice the rules forbid gets `422`, with why in `error`
* A choice which would take off later choices it leaves impossible (see Changing your mind in docs/engine/characters.md) gets `409` with `takes_off`, each step's id, label and what would go, e.g. `{"error": "This takes off Drow (Lineage).", "takes_off": [{"step": "lineage", "label": "Lineage", "chosen": ["Drow"]}]}`, and nothing changes. Sent again with `"confirm": true` beside `revision` and `choice`, it is made and they are taken off
* An option of a step which chooses definitions has `card` (new in 1.194.0), where the sheet of its type has a `card` form: a form model as `GET .../forms/{place}` gives, drawn in the place `{"name": "option"}`, with `title` the option's name and its `parts`. Its `subject` is not an entity to ask about: do not ask the server to explain a value of it. It is left out for an option whose type has none, which a client draws from `short`, as before
* An option has `preferred` (new in 1.339.0) where its scenario prefers it, with why, and a step in a draft made for a world has `scenario`, the reasons the scenario gives for it; the draft has `against`, what the character chose which the scenario does not prefer, and a problem `level: true` where it is the scenario's starting level, which adding a level answers. A scenario's requirement is a `requires` of the step: the option is `unavailable` with its reason
* An option has `blocked_by`, what stands in the way, e.g. `[{"label": "Charm", "needs": "3", "budget": false}]`, in `raise` for an option with a number
* A budget with `show` (see Choice processes in docs/dsl/choice-processes.md) has `left_shown` and `total_shown`, as the game writes them, e.g. `"109 gp 9 sp"`, beside `left` and `total`, which stay numbers. An option's `cost`, and what it says when it cannot be paid for, are written the same way; an option which costs nothing has no `cost`, as a price of "0 gp" would read as its worth
* A roll's `result` for a step with `times` has `each`, one for each throw in the order rolled: `{"shown": ["6", "5", "3", "1"], "kept": [true, true, true, false], "total": "14"}`. Its attribute holds the totals, highest first, which an `assign` step's `values` can hand out, a value rolled twice given twice
* A step with `all` is not in `steps`: it asks nothing. What it takes is in the sheet, and in the finished character
* `problems` in a step are everything wrong there, and `unfinished` those which stop going on. Anything in `problems` stops finishing
* A `text` step has `text`, `max_length` and `required`, and `"multiline": true` where its answer may have several lines, such as a backstory (new in 1.265.0, see Choice processes in docs/dsl/choice-processes.md): it is kept as a note is, a new line sent as `\r\n` kept as `\n`, and markup refused with `422`, "Backstory is plain text, and `<b` would read as markup, which is not kept. Put a space after the `<`, or leave it out."; one without it is one line

## Editing a character

A finished character made by a choice process can be edited: its player changes the choices the game system allows, and the change is applied to the character as play has left it (see Editing a character in play in docs/engine/characters.md, and Editing a character in docs/dsl/choice-processes.md). An edit is a draft, and every draft call works on it, but a step with `"fixed": true` refuses a change with `422`: "Coin cannot be changed once the character is made."

| Call | Does |
|---|---|
| `POST /api/v1/characters/{character}/edit` | Starts an edit of a library character, `201` with the draft, or `200` with the one there is. `409` if it is in a world, as the world's copy is the one played, or was not made by choices |
| `POST /api/v1/worlds/{world}/seats/{seat}/edit` | Starts an edit of the library character in a seat, for its player, worked out under the world's version of the game system. `403` for anyone else |
| `PUT /api/v1/drafts/{draft}/clashes/{attribute}` `{"revision": 9, "keep": "now"}` | Answers a clash: `now` keeps the character's value, `edit` takes the edit's |
| `POST /api/v1/drafts/{draft}/finish` | In the library, applies it, `200` with the character. In a world, applies it at once if it changes no step marked `"gm"`, or the GM is automatic, `200` with `{"applied": true, "change": ...}`; otherwise sends it to the GM, `202` with `"applied": false`. `409` with why, e.g. a clash not answered, or a change of nothing; `422` for what the rules do not allow, as for any draft; refused by the game, `200` with the outcome `rejected`, and the edit is kept |
| `GET /api/v1/worlds/{world}/edit-requests` | The GM: edits waiting, each with `id`, `character` (the seat), `name`, `from`, `steps` and `change`, as it would apply now |
| `GET /api/v1/worlds/{world}/edit-requests/{request}` | The GM: one, as its entry of the list does, or `404` (new in 1.191.0) |
| `POST /api/v1/worlds/{world}/edit-requests/{request}/apply` | The GM applies one, worked out again from the character as it is. Refused by the game, `200` with the outcome `rejected`. One the game's rules halt on goes back to its player, as one sent back does, with `sent_back` saying "the level could not be applied: " and why in the words a player reads a halt in, and is said on the seat's Timeline; the GM's answer is `rejected`, saying so and why, e.g. "Mara's edit was not applied, and goes back to its player: Mara's `calling` already holds Medic, and holds only one thing" (new in 1.198.0). `409` while a Prompt waits, and if its player no longer has their character in the seat, as someone else's may be there: send it back. It is applied once: the request is taken before the world applies it, so a second Apply, from another tab or sent again after an answer was lost, is `404`, or `409` if the draft changed meanwhile. One the world does not apply is kept, to apply again. A world which does not answer within its 30 seconds makes the apply `503` (new in 1.227.0), and the request is neither put back nor applied twice: it is taken, and once the world answers it is applied, or, if the world did not apply it, put back, so look at the character again before sending it again |
| `POST /api/v1/worlds/{world}/edit-requests/{request}/send-back` `{"reason": "..."}` | The GM sends one back: it reopens for its player, with `sent_back` |
| `DELETE /api/v1/worlds/{world}/edit-requests/{request}` | Its player takes one back, which reopens it |

* An edit's draft has `editing`: `character`, `name`, `place` (`library` or `world`), `world`, `applies` (finishing applies it at once), `requested` (waiting for the GM, when nothing in it can change), `sent_back` (the GM's reason), and `change`, or `problem` if it cannot be worked out
* `change` has `steps`, the labels of the steps changed; `needs_gm`; `values`, each with `attribute`, `label`, `was`, `will` and `because`; `removed` and `added`, each with `definition`, `holder` and `label`; `readied`, the abilities it readies or puts away, each with `definition`, `holder`, `label` and `ready`, left out where there are none (new in 1.316.0); `clashes`, each with `attribute`, `label`, `made`, `now`, `edit` and `answer`; `notes`, what is left alone and why; and `problems`, what stops it
* `GET /api/v1/drafts/{draft}/sheet?finished=true` for an edit gives the character as the edit would leave it: as it is now, with the change applied
* An applied edit is kept on the character, in `edits`, with `at`, `world` and its `change`. In a world it is one GM edit on the Timeline, `"Ann's Sable edited: Skills, Lore 0 → 2"`, which causes every change it makes, and an `EditRolled` entry for each roll it made. A request sent back is an `EditSentBack` entry, for the GM alone

## Levels

A game system with an advancement (see Advancement in docs/dsl/choice-processes.md, and Advancement in ENGINE.md) lets a character made by its choice process gain levels. Each change is a draft which is an edit (see Editing a character), finished as one: in the library it applies at once, and in a world it is a request to the GM if the advancement says `approval = "gm"`.

| Call | Does |
|---|---|
| `POST /api/v1/characters/{character}/advance` | Starts a level gained by a library character, `201` with the draft, or `200` with the edit there is: a character has one change at a time. `409` if it is in a world, or was not made by choices, and `422` if its game has no levels |
| `POST /api/v1/characters/{character}/levels/{level}/edit` | Starts the `level`th level gained, from 1, revised: its choices again, with the levels after it replayed. `422` if there is no such level |
| `POST /api/v1/characters/{character}/levels/take-back` | Starts the last level gained taken back. `422` if there is none |
| `POST /api/v1/worlds/{world}/seats/{seat}/advance` | The same for the character in a seat, for its player. `409` if no level is due, "Vale has no level due yet. The GM says when one is." |
| `POST /api/v1/worlds/{world}/seats/{seat}/levels/{n}/edit` | A seat's level revised |
| `POST /api/v1/worlds/{world}/seats/{seat}/levels/take-back` | A seat's last level taken back |
| `POST /api/v1/drafts/{draft}/levels` `{"revision": 4}` | Adds a level to a character being made, when its draft has nothing to put right: the draft becomes the level's, on top of what was chosen, and finishing makes the character with every level (see Made at a higher level in docs/engine/characters.md). `409` if the draft is an edit, `422` if it has something to put right |

* A library character, in `GET /api/v1/characters`, and a seat, in `GET .../seats`, have `advances`, whether it can gain levels, and `levels`, each level gained by the name of the class it raised, e.g. `["The Blade"]`, left out when there are none. A seat has `level_due`, as the advancement's `available` says, and `errors`, where that could not be worked out, saying why (new in 1.82.0)
* A level waiting for the GM is listed with the edits, under `GET .../edit-requests`, and applied or sent back as one

## Character library

A signed-in user's characters, kept by game system. They belong to the user, not to any world, so they outlast every world. Everything here needs a session, and reaches only that user's characters: anyone else's is `404`, even for an operator. A server without sign-in answers `404`. How the users' store works is in Users and their libraries in docs/server/users.md.

`GET /api/v1/characters` gives the library, one entry for each game system. Systems are in order of id, and characters in order of name, then id. `?system=uugh` gives only that one. `name` is left out if the game system has left the server's content; its characters stay. A character whose game system's sheet has a `summary` has it, its one line, e.g. `"summary": "High elf · Rogue 1 · Criminal"` (new in 1.49.0). One made with house rules has `house_rules`, each `{"id", "name"}`, e.g. `[{"id": "generous_dicey", "name": "Generous Dicey"}]` (new in 1.142.0).

```json
{
  "systems": [
    {
      "system": "uugh",
      "name": "Uugh!",
      "characters": [
        {
          "id": "9f2c41d07a6b4e38b1c05d7e2a8f6c13",
          "system": "uugh",
          "system_version": "0.1.0",
          "name": "Grok",
          "attributes": {"strength": {"kind": "number", "value": "40.125"}},
          "created": 1793392006000,
          "updated": 1793392006000
        }
      ]
    }
  ]
}
```

The library is paged (new in 1.222.0): `?limit={n}`, from 1 to 1,000, which it is with none, gives the first `n` characters, and `next` while there are more: an opaque text, to give back as `?after=` for the page after it (a client which puts it in an address escapes it). The page after continues from the character `next` names, even if it has gone since. A game system's shelf cut between two pages is two entries of `systems`, which a client joins. A library under 1,000 characters, which the server's default of 500 keeps it to, is one page with no `next`. `0` or more than 1,000 is `400`, and an `after` which is no `next` too.

A user keeps at most as many characters as the server allows (500 unless `--max-characters` says); one more is `409`, `Your library has 500 characters, the most this server allows; remove one to make another`. Operators are held to no limit (new in 1.222.0).

`POST /api/v1/characters` adds one, and answers `201` with the character. `attributes` may be left out. `404` if the server has no such game system.

```json
{"system": "uugh", "name": "Grok", "attributes": {"strength": {"kind": "number", "value": "40.125"}}}
```

* `attributes` are in the form a world stores them (see Entity state), so numbers are exact, as text. A plain JSON number is refused
* An entity (`{"kind": "entity", "value": 7}`) is refused, as its id means something only in one world
* A name is 1 to 100 characters of plain text. Names need not be different
* **Attributes are not checked against the game system here.** A character made through Drafts is. `checked` is the version of the game system it was made by, and is left out for one added here, or changed by `PUT`
* `items` are the game system's definitions it holds, with the slot or container each is in. An ability it has learnt is among them, held by its kind, e.g. `"cantrip"`, with `from`, the slot or container holding what it came from, `from_item` in a container, `from_name` for a source it does not hold, and `used`, the uses spent (see Abilities chosen as a character is made in docs/engine/characters.md). They come to a seat with it, and those it still has go back, each with its own `values` and `of_holder` (new in 1.287.0), with the abilities it learnt in play. `entity_type` is what it is, if it was made through Drafts

`GET /api/v1/characters/{character}/download` (new in 1.178.0) gives the character as an archive, `application/zip`, named for it, e.g. `sable.charm`, for its owner alone, as the rest of the library is: anyone else's is `404`. `charming-archive.json` is its manifest, of kind `character`, with the game system and version it needs, and the house rules it was made with, none carried; `character/character.json` holds its name, attributes, items by their definitions, the entity type it is, and the choices it was made from, with nothing of this server's: no id, no owner, no place in a world, and not whom it is shown to. Values are as a world stores them, exact. It is the same for the same character every time, its lineage made the first time and kept (see Importing an archive).

`GET /api/v1/characters/{character}` gives one. `PUT /api/v1/characters/{character}` replaces its name and attributes, both needed; its game system cannot change. `DELETE /api/v1/characters/{character}` removes it for good, and answers `{"removed": "<id>"}`.

`PUT /api/v1/characters/{character}/attributes/{attribute}` with `{"value": "Owes Brannoc a debt."}` writes one attribute its game marks `written_by = "player"`, such as a fifth edition game's notes and backstory, and answers with the character (new in 1.279.0). It is held to what a world's sheet holds it to (see Sheets): plain text, at most 20,000 characters, new lines kept as `\n`, and markup, a control character other than a new line or a tab, or too much is `400`, saying why. Any other attribute, one the rules read, is `403`, and one its game does not have `404`, so nothing the rules made changes, and `checked` stays; `updated` is now. A character seated in a world is written in the world's copy, the one played, as its player's edit on the Timeline, whether or not a session has started, and the answer is the character with those values as the world has them (new in 1.287.0); the same is written by `PUT .../entities/{id}/attributes/{attribute}`, and comes back when it is taken back, which replaces the library's. One only offered to a world is `409`: take the offer back, or write it once the GM takes it. A character in the library has `writes`, the labels of what its player writes, in its game's order, e.g. `["Notes", "Backstory"]`, left out where it writes nothing (see Notes in docs/engine/sheets.md).

`PUT /api/v1/characters/{character}/portrait` with `{"asset": "<id of one of your pictures>"}` gives a library character its portrait, or `{"asset": null}` takes it off, answering with the character (new in 1.315.0). The picture is one of your library's (see Pictures), or `art:` and the name of a picture the character's game system ships (new in 1.321.0), as `400` says if it is not, and the character is not in a world: one in a world is `409` as for any change, as its portrait there is the world's (`POST /api/v1/worlds/{world}/portrait`). A character in `GET /api/v1/characters` has `portrait`, the picture's id, and `portrait_url`, the signed address its file is served from, as a library picture's `url` is, both left out where it has none. Removing the picture from your library takes it off the character. The portrait goes with a character into a world's seat, as the world's own copy of the picture, and comes back with it as the seat's portrait then (see A character's portrait in docs/engine/characters.md); a character's archive carries none.

`PUT /api/v1/characters/{character}/shown` with `{"shown": true}` shows it to the GMs of the worlds you play in, and `false` hides it again, answering with the character, whose `shown_to_gms` says which (new in 1.174.0). It changes nothing else, not `updated`, so it may be done while the character is in a world (see Who can reach a character in docs/server/users.md).

### My Players

`GET /api/v1/players` (a session) gives the players of the worlds you are GM of, by id, comparing bytes: each with `name` and `email`, `worlds`, each of yours they play in, in order of id, with `name`, the world's name (new in 1.279.0), `seat`, the key of the seat they hold, and `playing`, its character's name as the world has it now, both left out with no seat; and `characters`, the library characters they show their GMs, as their library orders them, each with `id`, `name`, `system`, `system_name`, `summary`, `levels` and `house_rules`, as the library gives them, `world`, the world of yours it is in or offered to, and `world_name`, its name (new in 1.279.0), `offered`, and `elsewhere`, true for one in a world you do not run, which is not named (new in 1.174.0). Someone who plays in none of your worlds is not there, and no attributes are given: the sheet says what a GM may read.

```json
{"players": [{"id": "bob", "email": "bob@example.org", "worlds": [{"world": "table", "name": "Friday at the Field", "seat": "uugh", "playing": "Grok"}], "characters": [{"id": "9f2c...", "name": "Grok", "system": "uugh", "system_name": "Uugh!", "world": "table", "world_name": "Friday at the Field", "offered": false, "elsewhere": false, "created": 1793392006000, "updated": 1793392006000}]}]}
```

`GET /api/v1/players/{player}/characters/{character}/sheet/{page}` gives one they show you on its game's sheet, as `GET /api/v1/characters/{character}/sheet/{page}` gives it its owner, `-` for its first page. One they do not show, or of someone who plays in none of your worlds, is `404`, as if it were not there.

## Saved pools

A signed-in GM's pools of dice, kept by name in their library, by game system, for the pool builder (see The dice pool builder in MVP44.md). Like characters, they belong to the user, need a session, and reach only that user's: anyone else's is `404`. A server without sign-in answers `404`.

`GET /api/v1/pools` lists them, by game system, then name, then id; `?system=mysystem` gives only that one's.

```json
{"pools": [{"id": "5d0c9a7e31b24f6a8c2e4b1d9f03a7c6", "system": "mysystem", "name": "Goblin arrows", "dice": "3d20", "created": 1793392006000}]}
```

`POST /api/v1/pools` saves one, `{"system": "mysystem", "name": "Goblin arrows", "dice": "3D20"}`, and answers `201` with it, its notation as the engine writes it, `3d20`. The notation is checked against the game system as it is now: a die it does not declare is `400`, saying so, as is notation which is not dice. A name is 1 to 100 characters of plain text, and notation at most 200 characters. A user keeps at most 500 pools.

`POST /api/v1/pools/{pool}` with `{"name": "Volley"}` renames one, and `DELETE /api/v1/pools/{pool}` removes it, answering `{"removed": "<id>"}`. A pool is its notation and name alone, so one whose game system later drops its die is kept, and says so when it is counted.

## Pictures and sounds

A signed-in user's pictures and sounds, GM or player, kept in their library for any world (see Assets in a world in docs/server/api-server.md). Like characters, they belong to the user, need a session, and reach only that user's: anyone else's is `404`. A server without sign-in answers `404`.

`GET /api/v1/assets` lists them, the newest first, with what the library holds and may hold:

```json
{"assets": [{"id": "5d0c9a7e31b24f6a8c2e4b1d9f03a7c6", "hash": "9f86d0…", "kind": "picture", "media": "image/png", "width": 800, "height": 600, "size": 48213, "label": "Pip by the fire", "description": "", "licence": "", "credit": "", "created": 1793392006000, "url": "files/9f86d0….png?until=…&sign=…"}],
 "held": {"count": 1, "bytes": 48213, "most": 200, "most_bytes": 209715200}}
```

* `POST /api/v1/assets?label=Pip%20by%20the%20fire` adds one, its bytes the body, and answers `201` with it. What it may be, and what is taken out of it, is as for a world's (see Pictures). A GM's library holds at most 1,000 and 1 GB, a player's 200 and 200 MB; past them is `409`, saying how much is used
* `POST /api/v1/assets/links` with `{"link": "https://example.org/fen.png", "label": "The fen"}` adds one by its address, which the server fetches, checks and keeps, and answers `201` with it, its `link` without what follows `?` or `#`, and `fetched`. Without a label, it is named for the last part of its address. An address which is not `https:` or `http:`, has a name or password in it, is on the server's own network, or names a site the server does not fetch from, is `400`, saying why, and so is a fetch which fails: a site which answers with no file, takes more than 20 seconds, sends more than 32 MB, or sends it on more than 5 times (see Linked in SERVER.md)
* `POST /api/v1/assets/{asset}/fetch` fetches a linked one again, and answers with it: its file replaced if the fetch worked, or kept, with `problem` saying why it did not, e.g. "the site answered 404, not the file". One uploaded is `400`
* `PATCH /api/v1/assets/{asset}` with any of `label`, `description`, `licence` and `credit` changes them: plain text, with no `<`, `>` or new lines, a label of 1 to 100 characters, a description of at most 2,000, a licence or credit of at most 200
* `DELETE /api/v1/assets/{asset}` removes one, answering `{}`. A world which has it keeps its copy

## Designs

A GM's scenarios being made on a game system the server offers, kept in the users' store as their files, with their versions (see Designs in MVP44.md). Everything here needs a session of one of the server's GMs: anyone else signed in is `403`, and with no session `401`. A design reaches only its owner: anyone else's is `404`, even for an operator. A server without sign-in answers `404`.

**A party still to come** (new in 1.123.0): what the workshop's forms are answered from, the editor's kinds, the blocks, the encounter builder, the Endings tab, the guide and recipes, and what a recipe would make, loads the design with its party still to come (`charming_rpg_dsl::load_design_sources`): a scenario with no `player` or `players`, as a design just made has, loads with no seats, so they are answered, and "a design with errors" below means one with other errors. Checking it, playing it and drawing its maps still need a party, and the guide's `test` step is not done without one.

`GET /api/v1/designs` lists the user's designs, by name, then id: `{"designs": [{"id": "...", "name": "The Old Mill", "system": "uugh", "revision": 3, "updated": 1793392006000, "files": 2}]}`, `files` being how many it has. A design whose scenario says `content_notes` lists them, `"content_notes": ["the dark"]`, read from its text without loading it, so the workshop shows what each holds before it is published (new in 1.190.0); its `min_age`, likewise, where it says one (new in 1.251.0).

`POST /api/v1/designs` makes one, and answers `201` with the design, its files and all. `"kind": "layer"` makes a Content Layer of house rules over the game system, not a scenario, with one file, `layer.charmrpg`, its `layer` block (new in 1.140.0, see Content Layers in docs/dsl/content-layers.md); it does not start `from` a scenario. A design is a layer while one of its files has a `layer` block: it is checked as a layer under no scenario, as `charming-rpg check <system> --under <layer>` does, and played under a scenario:

```json
{"name": "The Old Mill", "system": "uugh"}
```

```json
{
  "id": "b8bfed06a3a1c9f157f3cbfcab66fc43",
  "name": "The Old Mill",
  "system": "uugh",
  "revision": 1,
  "files": {"scenario.charmrpg": "# the_old_mill: a scenario on Uugh!, made in the workshop.\n...\nscenario \"the_old_mill\" {\n  name   = \"The Old Mill\"\n  system = uugh\n  gm     = \"manual\"\n}\n"},
  "created": 1793392006000,
  "updated": 1793392006000
}
```

* A new design is a `scenario.charmrpg`, its scenario's id made from the name, with no characters and `gm = "manual"`, as a designer runs it. It fails its check until it has them, as a scenario names its `player` or `players`
* With `"from": "morning_bonk"`, it starts as a copy of that scenario's files instead: its `.charmrpg`, `.csv` and `.txt` files, and not its pictures. Its scenario's `name` is the design's (new in 1.123.0), as the copy is the GM's own, and so is its id, from that name, e.g. `scenario "bonk_again"` for Bonk again (new in 1.176.0), so it can be published beside the original; the rest is as the original wrote it. The scenario must be one the server offers, played with the same game system: `404` if there is none, `400` if it is another's
* A name is 1 to 100 characters of plain text. A game system the server does not have is `404`

**What a GM owns** (new in 1.174.0, see The GM page in docs/page/playing.md). `GET /api/v1/things` gives each of the user's designs, as the list orders them, with what the GM page lists of it: `kind`, `scenario` or `layer`; `system_name`; `revision` and `updated`; `loads`, false for one with errors or whose game system has gone, which has none of its things; `things`, the design's own of each of the game's kinds, those it has none of left out, each `{"kind": "monsters", "label": "Monster", "entity_type": "monster", "type_label": "Monster", "entries": [{"key": "ogre", "name": "Ogre", "file": "monsters.csv", "line": 2}]}`, `type_label` being what its type is called, the same for every kind of it; `encounters`, a scenario's prepared encounters, each `{"name", "label"}`; and `worlds`, its test worlds, as `GET /api/v1/designs/{design}` gives them, each with `world_name`, the world's own name (`name` is the design's), its id unless its GM renamed it. Reading what a design holds loads it with its game system, a second or more for a large one, so the server reads a design's once for each revision, kept, and reads those it has not four at a time, on threads of their own: the first read after the server starts takes a moment for a GM with many designs, and every one after it, until a design changes, loads none.

`GET /api/v1/designs/{design}` gives a design with its files, each by its path within the design. `DELETE /api/v1/designs/{design}` removes it for good, with its versions, and answers `{"removed": "<id>"}`. With `?worlds=remove` its test worlds go with it, but for one kept, as Play's `replace` keeps one (see Play-testing): `{"removed": "<id>", "worlds_removed": ["the-old-mill-test-1"], "worlds_kept": [{"world": "the-old-mill-test-2", "why": "someone else is in the-old-mill-test-2, so it is kept"}]}`, each left out when empty. `?worlds=keep`, as with none, leaves them as ordinary worlds; anything else is `400`.

**Saving a file.** `PUT /api/v1/designs/{design}/files/{path}`, e.g. `.../files/monsters.csv` or `.../files/maps/crypt.charmrpg`, writes one file, new or not, with the revision the change was made to:

```json
{"text": "id,name,...\n", "revision": 3}
```

It answers with the design's new revision, and what checking it found:

```json
{"revision": 4, "check": {"ok": true, "errors": [], "report": "", "warnings": []}}
```

`DELETE /api/v1/designs/{design}/files/{path}?revision=4` removes a file, and answers the same. A design with errors is still saved, as a designer may stop half way through a monster.

* A change to a revision which is not the design's last is refused with `409`, saying which it is at: read it again, and make the change to that
* **Limits**, each refused with `400` and why: at most 64 files, each at most 256 KB, and 2 MB in all; a path within the design, with no `..`, ending `.charmrpg`, `.csv` or `.txt` in any case, and not in a folder called `systems`; and no NUL character. Pictures and themes are not kept in a design yet

**Taking a design away.** `GET /api/v1/designs/{design}/download` gives the design as an archive (new in 1.177.0, see Archives in docs/server/api-server.md), `application/zip`, named for its scenario, e.g. `the_old_mill.charm`: `charming-archive.json`, its manifest, and its files in `scenario/`, or `layer/` for house rules, which `charming-rpg check` and `charming-rpg play` read as they read a scenario in the content directory. `?author=`, `?licence=` and `?attribution=` say who made it and on what terms, in the manifest; its author is the GM's name if not given. It is the same for the same files every time, its lineage made the first time and kept.

`POST /api/v1/designs/upload?name=The%20Old%20Mill&system=uugh`, with an archive or a zip as its body, takes a design's archive, by its manifest, or a zipped folder, as a new design, and answers `201` with it, as making one does. `PUT /api/v1/designs/{design}/upload?revision=4` takes one as the design's next version: its files are the zip's, and those not in it are gone, and it answers as a save does.

* Files all in one folder are taken without it, as a downloaded design is. Folders, files whose names start with `.`, and files in `__MACOSX` are passed over
* A design's limits hold, and are checked before a file is unpacked, and as it is: a file which unpacks to more than it says is refused. A zip is at most 2.25 MB
* Files stored or deflated are read, as most tools write them. A file encrypted or compressed some other way, the large form of zip (ZIP64), and what is not a zip are each refused with `400`, saying so

**Importing an archive** (new in 1.177.0, see Archives in docs/server/api-server.md). `POST /api/v1/archives/look`, for a GM, with an archive as its body, takes nothing, and says what Import shows: `manifest`, as it is; `words`, what it says of itself a line each, e.g. `"The Old Mill 1.2.0, a scenario by Ann Example, CC-BY-4.0"`; `needs`, each thing it needs with `what` (`game system`, `scenario` or `house rules`), `id`, `version`, `here`, the version this server has, `found`, `carried` and `said`, e.g. `"Plays with Uugh! 0.1.0: this server has it"`; `takes`, whether it can be taken, which it cannot without its game system, or (new in 1.358.0) the shared tile sets and themes it names in `needs`, which come with this server's Charming (such a need has `what` of `tile set` or `theme`, and an archive lacking them is `422`, saying which); and `becomes`, `{"new": "a new design", "next": {"design": "...", "name": "The Old Mill", "said": "..."}, "publish": true}`, with `next` where the GM has a design of its lineage, and `publish` for a scenario. `POST /api/v1/archives?as=new`, `next` or `publish` takes it: as a new design, as the next version of the design of its lineage, `404` if there is none, or either, then published (see Publishing a design); and answers `201` with `design`, and `published` if it was. A new design published whose scenario's id another scenario here has, the server's, one published, or one kept for its worlds, is given the first free one after it, as a copy is, and the answer says so: `"renamed": {"from": "the_old_mill", "to": "the_old_mill_2"}`. An archive is at most 64 MB. One changed on the way, or not an archive, is `400`, saying why; one whose game system this server does not have is `422`. **A character's archive** (new in 1.178.0) is looked at and taken by any signed-in user, where a design's is for a GM: `becomes` is `{"character": "a character in your library"}`, and `POST /api/v1/archives?as=character` takes it as a new character of the user's library, with a new id and the archive's lineage, answering `201` with `character`, `checked`, and, if it is false, `not_checked`, why. It is checked again by the game's rules: made again from the choices it holds, with the house rules it names, and its name, attributes and items compared with what the rules make, each attribute it has, as an attribute its game has gained since is no difference; one which matches is checked against this server's version of the game system, as one made on the page, and one which does not, or has no choices because it was written by hand, is taken and not checked (it has no `checked`), saying which values differ, e.g. `"the game's rules do not make it as it is: Wisdom is 18, where its choices make 15"`, as a GM sees it unchecked when it is offered to a seat and decides. An entity in its values, or a NUL character, is `400`, as for the library; so is `character.json` and the manifest naming different game systems, and an archive taken with `as` of `new`, `next` or `publish`. A world's archive is taken with `as=world`, below. **A game system's archive** (new in 1.357.0, kind `system`) is neither looked at nor taken, by any user: it is `400`, "a fifth edition game is a game system, which is the operator's to install, not a GM's to import: whoever runs this server installs it with `charming-rpg install`".

**Taking a world away** (new in 1.179.0, see A world in Archives in docs/server/api-server.md). `GET /api/v1/worlds/{world}/download` gives the world as an archive of kind `world`, `application/zip`, named for it, e.g. `table.charm`, for the world's GM alone, as it holds every secret (a player is `403`). It holds `world/world.db`, the world file as it is at one moment, with its whole Timeline, written on the world's own worker so no tick is half in it; `world/seats.json`, each seat's `key` and `name` and, as `played_by`, the name of who played it, and nothing more of a user; and its pictures and sounds in `assets/`, each by its hash, with its label, licence and credit in the manifest. The manifest's `id` is the world's, its `name` its scenario's, `needs` its game system and scenario, by id and version, and its layers, none `carried`, `made.at` the time of its last Timeline entry, and `lineage` is made from its first, so the same world gives the same lineage. Its tokens, invitations, Discord links and library placements are not carried, and nor is any id of a member or a library character: where the world's file has one, in who came to a session, who covered whose seat, who ran it, the `session started` and `edited` entries, a world kept for undo and a layout kept for a user, it is a hash salted for that archive alone (new in 1.290.0), so the same world gives the same bytes while no member is named in it, and different ones after a session, each archive with salt of its own. A world with its files over 64 MB is `422`. `seats.json` is read only by Import, which says who played which seat (see Importing a world).

**Importing a world** (new in 1.179.0). `POST /api/v1/archives/look` says a world archive `becomes` `{"world": "a new world, which you run", "id": "table-2"}`, the archive's own `id` if no world has it, else the first of `-2`, `-3` and so on which is free. `POST /api/v1/archives?as=world&id=table-2`, for a GM of the server, takes it in as a new world, `id` being what to call it (the suggestion if it is left out), and answers `201` with `id`, `name`, `summary` and `tokens`, as Create a world does (the world keeps the name it went out with, or, where another world of the server has that name, the name with ` (2)`, ` (3)` and so on, the first number free, the name cut to 60 characters and never the number; new in 1.276.0): the importing GM is its GM, its tokens are new, every seat is free and nothing is placed from a library. The archive's `seats.json` is said back, `seats`: `[{"key": "uugh", "name": "Uugh", "played_by": "bob"}]` (`played_by` left out for a seat nobody played), in the answer and in `becomes` of a look, for the GM to invite them again; none where the archive says nothing readable. The world file is opened as one from outside, in a folder of its own, never trusted: it is checked whole and of a layout this Charming reads, upgraded if it is older, and its definitions and Timeline are read, before it is moved into place; one which fails is `422`, saying why, and leaves nothing. Its pictures and sounds are each held to what an upload is, and must be as Charming keeps them, or the archive is `422`; one already in the file store is not stored again. An id in use is `409`, an archive which is not a world `400`.

**Play-testing.** `POST /api/v1/designs/{design}/play` makes a world from the design as it is, with the designer as its GM, and answers `201` as Create a world does, with its `id`, `summary` and `tokens`. `{"seed": "42"}` chooses its seed; `{}` takes one from the clock. The world is named for the design's scenario and the first number free, e.g. `the-old-mill-test-1`, and is a world like any other: it keeps the definitions it was made with, so changing the design changes no world made from it, and it is removed as any world is. A design with errors is `422`, with what `charming-rpg check` says. `GET /api/v1/designs/{design}` lists the worlds made from it which are still there, `"worlds": [{"world": "the-old-mill-test-1", "design": "...", "name": "The Old Mill", "made": 1793392006000}]`, in the order they were made, each with `kind`, `play`, or `draw` for one made by `{"draw": true}` to draw the maps in, and `"joined": true` where anyone but the designer is a member, left out when not; `GET /api/v1/me` gives each with `"design": {"id": "...", "name": "The Old Mill"}`. `{"replace": true}` removes the design's newest `play` test once the new world is made, and says so, `"replaced": "the-old-mill-test-1"`; unless someone else is in it, or it is open (an event stream is reading it), when it is kept, and the answer says why, `"kept": {"world": "the-old-mill-test-1", "why": "the-old-mill-test-1 is open, perhaps in another tab, so it is kept"}`. A world made to draw in is never replaced. A design has at most ten test worlds: an eleventh is `409`, "The Old Mill has 10 test worlds, the most a design has: remove one first", unless it replaces one. Removing the design forgets which worlds came from it, and leaves them (see Play-testing in MVP44.md). `GET /api/v1/designs/{design}/game/{kind}` lists the game system's own blocks of a kind at the top of its files, e.g. `entity_type`, `{"blocks": [{"name": "food", "file": "systems/whiskers/types.charmrpg", "line": 12}]}`, and `GET .../game/{kind}/{name}` gives one with its `text`, as written, for a layer's forms to patch (new in 1.141.0). A layer design is played under one of the server's scenarios on its game system, `{"scenario": "morning_bonk"}`, which it needs, else `400`; the world is that scenario's, with the layer under it (new in 1.140.0). `{"encounter": "goblin_rush"}` starts that prepared encounter in it at once, with the party in it (each seat's character brought to the encounter's map, as Bring everyone here does, and taking part, as Start's Also taking part ticks them) beside its creatures; the answer's `refused` says why, if it could not be, and the world is made either way.

**Publishing a design** (new in 1.176.0, see Published scenarios in docs/server/api-server.md). `POST /api/v1/designs/{design}/publish` takes `{"revision": 12}`, the revision the caller shows, and makes the design as it is then, checked, a scenario New world offers its owner, by its `scenario` block's id, and answers `{"revision": 12, "scenario": "the_old_mill"}`. It is a copy: the design goes on changing, and what was published is offered until it is published again, which changes no world made from it. `GET /api/v1/designs/{design}` then has `"published": {"revision": 12, "scenario": "the_old_mill"}`, with `"changed": true` once its files are not those published. `GET /api/v1/content`, for the GM who published it, lists it among `scenarios`, with `design`, its design's id; as does a world's `scenarios` for its next chapter. A world, or a next chapter, is made from it by its id, as from one of the server's, by its owner alone: anyone else is `404`, as for a scenario the server has not. A revision the design has moved on from, e.g. as another tab saved it, is `409`, in the words of a stale save, and nothing is published; a request without the body is `415`, as for any with one. A design with errors is `422`; house rules are `400`, as New world offers them as they are; an id one of the server's scenarios has, or another design has published, is `409`, and the GM gives the scenario another. `DELETE .../publish` takes it out of New world, and answers `{"unpublished": "<design>"}`, or `404` if it was not published; worlds made from it go on, and its id stays taken while they do. Removing the design unpublishes it.

**A design's maps** (new in 1.214.0). `GET /api/v1/designs/{design}/maps` gives each of the design's maps, in the order they are written, by its `key` and `name`, with `map`, the map as `GET /api/v1/worlds/{world}/maps/{map}` gives it to the GM of a world made from the design (see Read a map), and the `revision` of the design they were read from: `{"revision": 4, "maps": [{"key": "yard", "name": "The yard", "map": {"id": 3, "name": "The yard", "grid": {"kind": "square", "columns": 8, "rows": 6, "scale": "1"}, "walls": [...], ...}}]}`. The workshop draws its pictures of a file's maps from it (see Blocks and maps in MVP44.md). It is answered with the design's party still to come; a design with other errors is `422`, saying them, and only the design's owner may ask.

**Drawing on a design's maps** (new in 1.353.0). `POST /api/v1/designs/{design}/maps/edit` with `{"revision": 4, "map": "yard", "edit": {...}}` makes one edit of the design's map `yard` as a GM's edit of a world is made (see Editing the world), in a world made in memory from the design, which needs no party and is thrown away, and answers `{"outcome": {"kind": "accepted", "tick": 3}, "files": {"yard.charmrpg": "..."}}`: `outcome` as an edit of a world answers, and `files`, each file the edit changes, as it would be written (the map's block as Taking maps back writes it, its geometry, and where each door runs), left out where the edit changes none. The design is not changed: the page sets the files as it does any change of the design's text, so its undo has them. The edits are those of the map's drawing, `wall`, `paint`, `ground`, `region`, `map` (its settings, as the Light tool sets ambient light), `barrier` and `unplace` (doors), and `trigger` (new in 1.355.0), to add one on `cells` or a `region`, to change or take away; an `add` with `around`, `target` or `action` is `400`, as a `map` block cannot say it, and any other edit is `400`, saying a world is where it is made. `revision` must be the design's now, else `409`; a map the design has no `map` block for, with a grid, is `404`; the design with errors other than its party is `422`, and only its owner may ask. `GET /api/v1/designs/{design}/maps/{map}/triggers` gives `{"revision": 4, "triggers": [...], "offers": {...}}`, the triggers the design has on the map and what Add a trigger offers (`offers` as in a world's `GET .../maps/{map}/triggers`), `404` for a map the design has none of. `GET /api/v1/designs/{design}/maps/doors` gives `{"revision": 4, "barriers": [...]}`, the kinds a door may be made of, as `barriers` in a world's `GET .../catalogue` (see Editing the world). An edit the engine rejects is answered `200` with the `outcome`'s `rejected` and its reason, and no files.

**Taking maps back** (new in 1.108.0). `POST /api/v1/designs/{design}/maps/take` with `{"world": "the-old-mill-test-1", "revision": 4}` takes the maps as they are in one of the design's test worlds back into the design, as a new revision: in each `map` block the design has of them, its grid, light, fog, entries, walls, terrain and regions are replaced, and what else it says is kept, comments on what is still there included; and each door's `at` is set where it runs; what the GM took out in the world is taken out of the design (new in 1.253.0): a layer taken off, a door taken up with the Doors tool and not put again, with its `entity` block, and a hidden area only a trigger taken out used, unless the design names it elsewhere (see Exporting a map in docs/engine/maps.md). `"maps": ["yard"]` takes only those. The answer is a save's, with `maps`, those taken. A map the design has no `map` block for, e.g. one made in the world, is added, in `maps/{key}.charmrpg`, with a key from its name if it has none, e.g. `the_far_hall`. A world which is not one of the design's tests, or a map named which the world does not have, is `404`, as is a world with no map with a grid.

A trigger made in the world with the page's Triggers tool, on an area, is added to its map's block as a `trigger`, e.g. `trigger "the_race"` (keyed from its label, `note_3` with none) with its `label`, `on`, `where = region.burrow`, `who`, `repeat`, `remind`, `stop` and the `effect` it does, or replaces the block's trigger of that name: anyone of a type is `who = is_a(each, entity_type.creature)`, one chosen `who = each == entity.ovin`, and a value of an event left at its default is not written (new in 1.115.0). One on cells is taken with a hidden `region` of those cells, labelled and named from the trigger's label, and its `where` is that region (new in 1.130.0). One of the scenario's, changed in the world, replaces its block, when the page can say it (new in 1.130.0). One of the design's which the world no longer has, removed there, is taken out of the design's block, and the map is taken though nothing else changed (a fix, with no version of its own). The party's characters, the scenario's `player` and `players`, who stand on a map where the scenario does not say, are written with `location` and `at` beside their choices, and `placed` lists them by key (new in 1.130.0). One a scenario cannot say the same of, around a token, for one character the scenario has no key for, or on something done or seen, is not taken, and `left_out` says each in a GM's words, e.g. `the trigger "Around the idol" on The yard: it goes where a token goes, which is written in the text` (new in 1.113.0). A map still as the design had it when the world was made, its geometry, doors and triggers, is not written back, so it is not in `maps`; if no map is taken, no version is saved, and `revision` is the design's own (new in 1.113.0).

**A design's characters** (new in 1.111.0, see For a design in docs/page/making-a-character.md). A design's characters are made with the character maker, and kept in the design as the choices they were made by (see Characters made by choices in docs/dsl/scenarios.md).

**An open seat** (new in 1.321.0): `POST /api/v1/designs/{id}/seats` with `{"name": "Novice"}` writes a character for a player to make at the table, as a fifth edition scenario's Novice is: after a comment line, "# An open seat: a player makes this character at the table", an `entity` of the type the game's character maker makes, with its `name` and, where the party has a first, its place, in the party's file, and its key, made from the name and unique in the design, added to the scenario's `players`. It answers `201` with `design`, `entity`, `revision` and `check`; `400` for a name which is empty, `422` if the game system has no character creation. The seat is listed by `GET .../characters` with `made: false` and `open: true`, left out otherwise

* `POST /api/v1/designs/{design}/drafts` starts a draft for the design, `201`, answered as `POST /api/v1/drafts` is (see Drafts). `{}` is a new character; `{"entity": "sable"}` is one of the design's, made from its `choices`, with every step reached, Review too; `{"from_library": "<id>"}` copies one of the designer's library characters by its choices. A draft for a design has `design` in its `state`, `{"design": "<id>", "entity": "sable"}`, with no `entity` for a new one, and in `GET /api/v1/drafts` its entry has `design`, the design's id. It is changed as any draft is
* `422` if the game system has no character creation, or the design has errors and `entity` is given; `409` if the design has 10 drafts already (they do not count towards the user's 20), or if that entity is written as its values rather than its choices, "`first_hero` is written by hand, not as its choices, so it is changed in the text". A library character made without the character maker has no choices to copy, `409` too
* `POST /api/v1/drafts/{draft}/finish` on a draft for a design writes it into the design, as its next revision, and answers `201` with `{"design": "<id>", "entity": "sable", "revision": 2, "check": {...}}`, the check as saving a file answers it. The entity's `choices` block is replaced, and nothing else of it; a new one is added to `party.charmrpg`, made if the design has none, keyed by its name, `sable`, or `sable_2` if that is taken, starting where the first of the party does, and added to the scenario's `players`. Nothing goes to the library, and the draft goes. What the dice showed is kept in a comment above each roll, and a comment above a step stays when its choices are written again
* `GET /api/v1/designs/{design}/characters` gives the design's party: `{"loads": true, "makes": true, "party": [{"entity": "sable", "name": "Sable", "summary": "...", "made": true}], "drafts": [{"id": "<id>", "name": "Rook", "at": "Species", "step": 4, "steps": 23}]}`. `party` is the scenario's `players`, in order, with `summary`, what the game's sheet says the character is, in a line, for one with `choices` and, from 1.259.0, for one written by hand, worked out from its values as a seat's line is, `made` whether it has them, and `draft`, one being made from it; `drafts` are new characters being made for it, each with how far it got: `at`, the label of the furthest step reached, and `step`, where that is among its `steps`, Review the last (new in 1.112.0); `makes` whether its game has character creation. A design with errors has `loads` false and no `party`

What the GM gives a character beside its choices (new in 1.129.0, see Given by the GM, in For a design in docs/page/making-a-character.md). Each member with `choices` has `given`, `{"entity_type": "hero", "values": [{"attribute": "BRAWN", "label": "Brawn", "value": "5", "chosen": "4"}], "items": [{"key": "sable_bent_penny", "name": "Bent penny", "definition": "bent_penny", "holder": "trinket", "where": "Trinket"}]}`: each value written in its block, as written (left out for one worked out, not plain), with `chosen`, what the choices give, or left out; and each entity written with it as its `location`, which no choice gave. One written by hand has no `given`. The party has `gives`, by entity type, what may be given to a member of it: `attributes`, each it has with a `label`, not hidden, of a number, text or a bool, as `{"name": "BRAWN", "label": "Brawn", "kind": "number"}`, `kind` `"number"`, `"text"` or `"bool"`, and `min` and `max` where they are written as numbers; `holders`, its slots and containers, `{"holder": "trinket", "label": "Trinket"}`; and `items`, each definition one of them holds, `{"definition": "bent_penny", "name": "Bent penny", "holders": ["trinket"]}`, those held by carrying holders first, then those held by record holders alone, with `"record": true` (new in 1.297.0), and a holder which is one has it too.

* `PUT /api/v1/designs/{design}/characters/{entity}/values/{attribute}` `{"value": "5"}` writes the value in the entity's block, after its other attributes, or in place of the one written there, and answers as saving a file does, with `revision` and `check`. A number is held to the attribute's `min` and `max`; a bool is `"true"` or `"false"`; text is written in quotes as given. `DELETE` takes the one written out, so the choices give it again
* `POST .../characters/{entity}/items` `{"definition": "bent_penny", "holder": "trinket"}` writes an entity after the character's, `entity "sable_bent_penny" { definition = bent_penny, location = sable, holder = "trinket" }`, with a key from the character's and the definition's not yet taken, and answers `201` with its `key`, `revision` and `check`. `DELETE .../items/{item}` takes one back
* Each is a revision of the design as it is, as Put in the design is: the entity is found by its key, so a design changed since it was read is not a conflict. `400` for an attribute the type has not, or may not be given, a value not of its kind or outside its range, a definition the game has not, a holder the type has not or which does not hold the definition, a value or item the character was not given, and an entity written by hand, saying which; `404` for an entity the design has not; `422` for a design with errors

**The Endings tab** (new in 1.117.0, see Endings in the workshop in docs/page/gm-screen.md). `GET /api/v1/designs/{design}/endings` gives what the tab needs of the design, worked out in a world made in memory from it, which is never kept: `offers`, the procedures the game offers as rewards, those with a `label` (see Procedures offered as rewards in docs/dsl/procedures.md), each with its `name`, `label` and `params`, asked for as a command's are (see Commands), each with `name`, `label`, `kind` (`"number"`, `"text"`, `"bool"`, `"definition"` with its `options` the game's definitions by name, in `labels`, or `"entity"`, the one it is given to, with its `entity_type`), and `default` and `options`, worked out in the world, as `{"kind": "number", "value": "1"}`; `to`, for each entity type a reward is given to, `{"entity_type": "holder", "seated": true, "own": [{"key": "treasure", "name": "The party's treasure"}], "new": [{"entity_type": "treasure", "label": "Treasure"}]}`: `seated`, whether each character in a seat is of the type, `own`, the scenario's entities of it which no seat plays, and `new`, the types New... may make, each extending the type, not abstract, played by no seat, not a creature which takes part in the game's Encounters (a monster is no one to give a reward to) unless the type is one, and with every attribute defaulted, the nearest to the type first, as the likeliest (changed in 1.248.0); `definitions`, for each type a reward's choice of definitions is of, `{"definition_of": "item", "new": [{"entity_type": "gear", "label": "Gear", "fields": [{"name": "WEIGHT", "label": "Weight", "default": "0"}]}]}`: the types New item... may make a definition of, each the type or one extending it, not abstract, and with every attribute defaulted, the nearest to the type first, as the likeliest (changed in 1.253.0) (a parameter of such a type has `definition_of` too), and its `fields` (new in 1.245.0), the numbers the type declares, as labelled, not hidden attributes a GM may set, e.g. an item's weight and worth, each with its `default` as the type writes it, if it does; `conditions` (new in 1.212.0; `maps` and `regions` new in 1.295.0), what an ending's `likely` may say, chosen, not written: `who`, the scenario's own entities with a key, each `{"key": "sesk", "name": "Sesk", "entity_type": "creature", "attributes": [{"name": "HP", "label": "Hit points", "kind": "number"}], "statuses": [{"name": "dead", "label": "Dead"}]}`, an attribute's `kind` being `number`, `text` (with `options` for an enum's, or `seen` for a string's (new in 1.219.0), what the world's entities of the type hold for it, sorted, left out if more than twelve do, for a client to offer, as a side's name) or `bool`, and only those which are compared, and a status one which applies to its type, and `seated`, the same for what every character in a seat has in common, left out where no seat is played; `auto` (new in 1.312.0), whether the scenario's GM is automatic; and `endings`, each with `name`, `label`, `read_aloud`, `notes` and `rewards` (the words, or left out), `path` and `line`, where it is written, `reached` (new in 1.312.0), whether a rule, a trigger or the like ends the scenario with it, `reached_in` (new in 1.359.0), the files which do, as the loaded design has them, so Remove can say where, and `chosen`, the rewards read back from its effects, or left out with `why` for one the form could not have made, such as a rule's own effect, a `when`, or a value worked out. A reward is `{"procedure": "gain_xp", "to": {"param": "who", "whom": {"kind": "seated"}}, "values": [{"name": "amount", "value": {"kind": "number", "value": "100"}}]}`: `whom` is `{"kind": "seated"}`, each character in a seat, or `{"kind": "entity", "value": "treasure"}`, one of the scenario's by key; `to` is left out for a procedure with no entity parameter; a value is `{"kind": "number", "value": "12.5"}`, `{"kind": "text", "value": "..."}`, `{"kind": "bool", "value": true}` or `{"kind": "definition", "value": "ruby"}`, and one left at its default need not be given. `POST /api/v1/designs/{design}/endings/words` with `{"rewards": [...]}`, rewards as above, gives `{"words": "100 XP each, 50 gold pieces to the party's treasure"}`, each value with its label (a number before it, text after it, a definition by its name), then `each` or `to` and the name; a reward the game does not offer, one missing a value which has no default, or one with no one to give to is `400`, saying which. A design with errors is `422`, with what `charming-rpg check` says. workshop.wasm writes the block (see The text and the structure in MVP44.md): `ending` with `{"name", "words": {"label", "read_aloud", "notes", "rewards", "likely"}, "rewards": [...]}` gives `{"text": "ending ..."}`, which `edit` puts in a file as `{"edit": "set_block", "at": [], "text": ...}`, after the others, or `at` the block's place in the file, in its place.

**The guide and recipes** (new in 1.119.0, see Recipes in docs/dsl/recipes.md). Each is answered for a design with errors too, as a design just made has some, but `made` is not.

`GET /api/v1/designs/{design}/guide` says where a design is, from its files as kept, each time, the steps in the order docs/SCENARIO_DESIGN.md designs a scenario in, but for the places, which come before the cast (since 1.124.0), as whoever is met stands somewhere:

```json
{
  "next": "cast",
  "loads": true,
  "steps": [
    {"id": "table", "number": 1, "title": "The table", "question": "Who will play?", "done": true,
     "items": [{"key": "brannoc", "name": "Brannoc", "path": "scenario.charmrpg", "line": 21}]},
    {"id": "situation", "number": 2, "title": "The situation", "question": "What is going on?", "done": true, "items": []},
    {"id": "places", "number": 3, "title": "The places", "question": "Where does it happen?", "done": true,
     "items": [{"key": "fen", "name": "The fen", "path": "scenario.charmrpg", "line": 40}]},
    {"id": "cast", "number": 4, "title": "The cast", "question": "Who else is in it?", "done": false,
     "why": "No one is in it but the party yet. A monster made in the Editor is a kind, not yet someone here: put one in below.", "items": []}
  ],
  "recipes": [{"name": "someone", "label": "Someone to meet", "help": "...", "step": "cast", "makes": ["entity", "trigger"], "asks": [...]}],
  "place_types": ["place"],
  "sees": true
}
```

* The steps are, by `id`: `table` (done when the scenario names a seat, `player` or `players`), `situation` (it has a `description`), `places` (a `map`, or an entity of a type with `is_map`), `cast` (an `entity` which is no seat's, nothing a seat carries, no place, and not what a recipe of the challenges makes, such as a door), `challenges` (a `trigger` in a map which does more than remind the GM, one with a `remind` and no `effect` not counting (since 1.124.0), or an entity of a type a recipe of the challenges makes), `fights` (an `encounter`), `ending` (an `ending`), and `test` (the check has no errors)
* `done` is worked out from the files' text, not the game they make, so a design which does not load, or which was changed in the text, is where its files say. `why` says what is missing, or for `test`, how many problems the check found and the first. `items` is what the step has so far, each with its `key`, `name` (if it has one), and the `path` and `line` where it is written, for the page's Show me. `next` is the first step not done, or left out
* `place_types` (new in 1.122.0) are the game's entity types a map may be, those with `is_map` which are not abstract, in the order written, for the page's Add a place
* `type_words` (new in 1.300.0) is what each of them says of itself, as in `GET .../entities`, for the Kind of Add a place
* `units` (new in 1.201.0) is what the game system's maps measure in, its `space`'s `units` ("feet"), or "units" where it names none, for the Scale of the page's Add a place
* `sees` (new in 1.136.0) is whether the game declares senses in its `space`, so that its creatures see, and a map with `fog = "sight"` shows the party only what they see, for the page's Add a place
* `recipes` is the game system's recipes, as `GET .../recipes` gives them, but with nothing chosen from the scenario, and `step` says where the guide offers it: `cast` for a recipe which makes an entity from a definition, someone from the game's catalogue, and `challenges` for any other

`GET /api/v1/designs/{design}/recipes` gives the game system's recipes (see Recipes in docs/dsl/recipes.md), as `{"loads": true, "recipes": [...]}`, in the order written, each with its `name`, `label`, `help` (if it has one), `step` as above, `makes`, the kinds of block it writes, and `asks`, in order, as a command's parameters are offered (see Commands):

```json
{"name": "trap", "label": "A trap", "help": "Hidden flagstones...", "step": "challenges", "makes": ["entity"],
 "asks": [
  {"name": "name", "label": "What it is", "kind": "text"},
  {"name": "where", "label": "Where it is", "kind": "area", "visible": false},
  {"name": "ability", "label": "Save", "kind": "text", "default": "DEX", "options": ["STR", "DEX", "CON"]},
  {"name": "dc", "label": "Save DC", "kind": "number", "default": 15},
  {"name": "who", "label": "Who they are", "kind": "definition", "options": ["goblin_warrior"], "labels": ["Goblin Warrior"], "entity_type": "monster"}
 ]}
```

* An ask with `rolled`, text such as `"a roll of 2d6kl1"` or `"a roll on Governance"`, is answered by dice if the GM gives no answer, so a client offers its roll and the GM's answer in place of it (see Recipes in docs/dsl/recipes.md)
* `kind` is `number`, `text`, `bool`, `definition`, `entity`, `place`, `point`, `line` or `area`. A number is given as a whole number where it is one, else as text; `default` is the value the ask takes if it is not answered, or left out if it must be
* `options` are the values to choose from: those the recipe writes, for a number or text; for a `definition`, an `entity` or a `place`, the keys of the game's definitions of that type, the scenario's entities of that type, or the scenario's places, worked out in a world made in memory from the design, with `labels`, what each is called, and `entity_type`. A design with errors has none of the scenario's, so `options` of an `entity` or a `place` is empty, and `loads` is `false`
* A `point`, a `line` and an `area` are answered on a map, which the page takes from the cells the GM clicks, paints or draws; an `area` has `visible`, whether the region it makes is seen by the players

`POST /api/v1/designs/{design}/recipes/{recipe}/made` with `{"answers": {...}, "file": "..."}` gives the blocks the recipe would write, which it does not write: the page does that. Each answer is by the ask's name, as its `kind` says:

| `kind` | The answer |
|---|---|
| `number` | `13`, or `"2.5"` |
| `text` | `"Spiked pit"` |
| `bool` | `true` |
| `definition`, `entity`, `place` | the key: `"goblin_warrior"`, `"hssik"`, `"crypt"` |
| `point` | `{"map": "crypt", "x": "3", "y": "4"}` |
| `line` | `{"map": "crypt", "points": [{"x": "3", "y": "6"}, {"x": "3", "y": "7"}]}`, the corners of a line, or on a hex map `{"map": "...", "edges": [{"cell": {"x": "3", "y": "4"}, "side": 2}, ...]}` |
| `area` | `{"map": "crypt", "cells": [{"x": "5", "y": "4"}, {"x": "5", "y": "5"}]}` |

An ask not answered takes its `default`; one with `rolled` (new in 1.324.0) takes a roll, its dice or its table's, with the world's generator from `seed`, an unsigned whole number in the request which is chosen if left out, so the same `seed` rolls the same, and an ask answered is not rolled. `file` is the file the blocks written at the top go in, by its path in the design, and is the file with the scenario's block if left out. The answer is `200`:

```json
{
  "recipe": "trap",
  "label": "A trap",
  "blocks": [
    {"kind": "region", "key": "spiked_pit", "file": "scenario.charmrpg", "in": "crypt", "text": "region \"spiked_pit\" {...}\n"},
    {"kind": "entity", "key": "spiked_pit", "file": "scenario.charmrpg", "text": "entity \"spiked_pit\" {...}\n"}
  ],
  "edits": [
    {"file": "scenario.charmrpg", "edit": {"edit": "set_block", "at": [1], "text": "map \"crypt\" {...}"}},
    {"file": "scenario.charmrpg", "edit": {"edit": "set_block", "at": [], "text": "entity \"spiked_pit\" {...}\n"}}
  ],
  "files": {"scenario.charmrpg": "the file's whole text, as it would be"}
}
```

* `seed` and `rolled` (new in 1.324.0): `seed` is the seed the asks left to the dice were rolled with, and `rolled` each of them, in order, as the GM is told: `{"ask": "size", "label": "Size", "dice": "2d6kl1", "faces": "(5), 2", "added": "0", "total": "2", "answer": "2"}`, with, for a roll on a table, `table`, its label, `key`, the row's key, and `said`, how the row is said. A die not kept is in brackets in `faces`. The blocks are written with the answers. The GM changes one by answering it, in `answers`, and asking again, or rolls again with another `seed`; the rest, rolled from the same seed, are rolled as before. `rolled` is empty where nothing was left to the dice
* `blocks` are what is made, in the order written, an `area` ask's region first, each with its `key`, `text` and `file`. `in` is the key of the map whose block it is written inside, for a `trigger` or a `region`, and left out for one written at the top of its file
* `edits` are the structure edits which write them, in order, each applied to the file as the one before left it: the page sends each `edit` to the workshop's `edit` for its `file`, as the Endings tab does. A map's blocks, together, are one `set_block` with `at` the map's own place in its file and `text` the whole block as it will be, with the new blocks inside it after what it holds; blocks for the top are each a `set_block` with `at` empty, after the others. `files` are those files' whole text as they would be, to save instead; the page saves all of them as one change, in the one history, so it is undone as one
* What they make is loaded with the design before it is offered. An answer which is wrong, such as a text which is not one of the `options`, an entity which is not of the type asked, a map which is not one, or one which is missing and has no default, is `400`, saying which in `ask`: `{"error": "dc: DC is a number, but `lots` is not one", "ask": "dc"}`. What would not load with the design is `422`, with what `charming-rpg check` says. A design with errors is `422` too, and a recipe which there is not, `404`
* Their keys are made from the answer to a `name` ask, or the recipe's `label`, as `spiked_pit`, and `spiked_pit_2` where that is taken

**The encounter builder** (see The builder in MVP44.md). `GET /api/v1/designs/{design}/encounters` gives what the builder needs of the design, worked out in a world made in memory from it, which is never kept: `from`, the type which takes part in Encounters; `difficulty`, whether the game system gives one; `kinds`, the kinds of the editor whose type is `from` or extends it, each with its `id`, `label` and `entity_type`; `entities`, the scenario's of that type which no seat plays, each with its `key` and `name`; `characters`, those the seats play, each with its `id` and `name`; `library`, the user's library characters on its game system, each with `id` and `name`; `stand_in`, the game system's `party`, with its `definition` and `vary`, or left out; `worth` (new in 1.100.0), the game system's `worth`, with `value` and its `label`, `rating` and its `rating_label`, `budget`, whether it has one, and `tiers`, or left out; `places`, its maps, and what holds those who take part and is not one of them, each with its `key`, `name`, `map`, the map as the GM is sent it (see Maps), or left out, and its `regions`, each with `name` and `label`; `encounters`, each with `name`, `label`, `place` by key, and `started_by`, each `{"kind": "rule", "name": "ambush"}` from the graph's `starts` wires, or `{"kind": "trigger", "name": "far_hall_wakes", "map": "crypt", "enters": "far_wall"}` for a map's trigger, `enters` being the region it watches, if it watches one entered, and `chosen`, its treasure's effects read back as rewards chosen, as an ending's are in `GET .../endings` (`[]` for none), or, where the form could not have made them, `why`, in words (new in 1.314.0); `rewards`, what the game offers an encounter's treasure, `offers`, `to` and `definitions`, as `GET .../endings` gives them (new in 1.314.0); and `party`, the one kept, or left out. A game system without Encounters gives `{"why": ...}`. A design with errors is `422`, with what `charming-rpg check` says.

`POST /api/v1/designs/{design}/difficulty` with `{"creatures": [{"definition": "goblin", "count": 2}, {"entity": "ogre"}], "party": ...}` gives how hard that fight would be, as the game's `difficulty` gives it: `{"difficulty": "2 against 3", "party": ["Red", "Blue"], "left_out": []}`, with `worth` (new in 1.100.0), if the game system declares one, what the creatures are worth in all and the party's budget: `{"label": "XP", "total": "450", "budget": [{"label": "Low", "value": "300"}, ...]}`, with `error` if the budget could not be worked out, against an empty party with no budget, and in a table once, each row with its `budget`; or `{}` for a game system which gives neither, and `{"why": "The party is empty, ..."}` for a party with nobody in it. The creatures are made in a world in memory, so nothing is kept. `party` is one of `{"kind": "design"}`, the characters its seats play; `{"kind": "library", "characters": ["<id>"]}`, characters of the user's library, each seated in the design's seats in order, and `left_out` saying which could not be and why; or `{"kind": "stand_in", "count": 4, "set": {"LEVEL": 3}}`, made from the game system's `party`, with `set` of what it may vary. A stand-in with `"across": {"attribute": "LEVEL", "from": 1, "to": 10}` gives `{"attribute": "LEVEL", "table": [{"value": 1, "difficulty": "..."}, ...]}`, at most 30 values. Without `party`, the one kept, or else the design's. A creature which is not of the type which takes part, more than 200 creatures in all, an entity the scenario has not, a stand-in of more than 10 or with what it does not vary, and a game system without a `party` asked to stand in, are each `400`, saying why.

`PUT /api/v1/designs/{design}/party` with one of those keeps it with the design, held to the same: it is no part of the design's files or versions, and goes with the design.

**Checking.** `POST /api/v1/designs/{design}/check` checks the design as it is, with the game system the server has, as `charming-rpg check` checks a scenario. It answers as Check content does, with `warnings` too, each as an error is, all that `charming-rpg check` gives (since 1.136.0: before, only those found as it loaded, and not, e.g., an ending nothing reaches), and each `file` is the design's own path, e.g. `people/folk.charmrpg`, or the game system's, e.g. `systems/uugh/actions.charmrpg`. What the graph finds (an event heard and never sent, a procedure nothing uses, and the like) is given only where it is written in the design's own files (since 1.203.0), as the design's graph does, the game system's being its author's: its GM can neither find nor change it. A check which takes more than 5 seconds is given up, and answers `"ok": false` with a `report` saying so.

**What it gives** (see What it gives and Statuses in the Editor in PAGE.md). `GET /api/v1/designs/{design}/gives` gives what the Editor's What it gives and Statuses forms offer, from the design as last kept: `{"offers": {"conditions": [{"name": "from_fame", "label": "From the bearer's fame", "bearer": true, "params": [{"name": "fame", "label": "Fame", "ty": "number", "options": []}]}], "statuses": [{"name": "guarded", "label": "Guarded", "of": "fighter", "file": "systems/duel/system.charmrpg", "line": 404}], "abilities": [{"name": "feint", "label": "Feint", "of": "trick"}], "types": [{"name": "fighter", "numbers": [{"name": "DEFENCE", "label": "Defence"}]}], "roll_tags": [...], "roll_flags": [...], "grants": {"lucky_charm": [{"name": "guard", "kind": "status", "gives": "guarded", "label": "While bound: +2 Defence", "when": "while_bound(self)", "hidden": false, "file": "systems/duel/system.charmrpg", "line": 260, "apart": false}]}}, "loads": true}`. `conditions` are the functions a game offers as conditions on an item, with the parameters each asks for beyond `item` and `bearer`; `numbers` are a type's stored and derived numbers, its ancestors' too; `grants` are every definition's, by its name, `apart` for one written apart with `of`. A kind's `gives` says whether one of it can give what it gives, as something can hold it in a slot, or a container which grants.

**What it may add.** The editor's catalogue (see The editor in MVP44.md). `GET /api/v1/designs/{design}/kinds` gives each kind a scenario on the design's game system may add, with its form, as `charming-rpg design` gives it, and how many of it the design has: `{"kinds": [{"kind": {"id": "items", "label": "Item", "entity_type": "item", "table": "items", "key": "id", "count": 4, "fields": [...], "sections": [...], "filters": ["TAGS"], "parts": [], "sheet": "item"}, "own": 1}], "loads": true}`. Each field says how the game uses it, by the blocks which read it and change it in play, by their nodes in the graph, at most 12 each, e.g. `"read_by": ["action:throw"], "changed_by": []`, its own node in the graph, `node` (new in 1.317.0, e.g. `"attribute:item.THROW_MOD"`, left out for a field no attribute declares), and where each is written, `"uses_at": {"action:throw": "systems/uugh/actions.charmrpg:12"}`; and its attribute's `max` and `min` as written, if it has them, e.g. `"max": "self.HP_MAX", "min": "0"`. A field which names definitions, one or a list, gives the types of those it may name, `refers_to`: its type's, e.g. `["weapon"]` for `definition(weapon)`, or, for `definition` alone, those the game's own rows name, e.g. a fifth edition game's monsters' `ABILITIES`, `["monster_attack", "monster_power"]`. A field nothing labels is labelled from its name: its words, the first capitalised, and short words of a name in capitals kept so, e.g. "XP value" for `XP_VALUE`; a table's key is "Key". A kind's `findings` say where its form and its type's sheets disagree. Where the game's `workshop` blocks say it (see The workshop block in docs/dsl/workshop.md, new in 1.272.0), a kind has `help`, a sentence on what one is, `often`, true for one a GM makes often, and `group`, the name of its group, and its `label` is the workshop's. A kind within a kind (new in 1.273.0) is listed as a kind of its own, its id its parent's and its name, `monsters.dragon`, with `parent`, its parent's id, and `narrows`, the values its entries have, its parents' too, by field, `{"KIND": "dragon"}`, which a new one is given; its `count` and entries are those of its parent with them, and `GET .../kinds/monsters.dragon` gives it as any kind; `GET .../kinds/{kind}` gives each of a kind's entries with `within`, the kind directly within it which holds it, the first by id if more than one does, `"within": "monsters.dragon"`, left out when none does (new in 1.274.0), as the Editor's tree lists it; `groups` names the kinds in groups alone, not those within them. `yours` (new in 1.275.0) gives each of the design's own once, by key, with its `name` and `kind`, the narrowest kind which holds it, a kind within a kind before its parent, the first listed if two as narrow do: `{"key": "marsh_kin", "name": "Marsh-kin", "kind": "monsters.humanoid"}`, as the Editor's Yours lists it. And `groups` gives the groups in the order written, each with its `name`, `label` and its kinds' ids in order, `{"name": "creatures", "label": "Creatures", "kinds": ["monsters", "monster_attacks"]}`, empty for a game with none. `loads` is false when the design has errors: then the game system's own are given, and so are the design's own rows of each table kind, read as they are written, without loading the design (new in 1.349.0): in `own`, in `yours` and in `GET .../kinds/{kind}`, each with its `file` and `line`; a kind made of blocks has none then. `GET .../kinds/{kind}` also has `unread` (new in 1.349.0), what of the design's files could not be listed, each `{"file": "items.csv", "line": 1, "column": 1, "message": "the file cannot be read as CSV, so its rows are not listed: ..."}`, `[]` when all could be, and always when the design loads. `yours` entries have `file` and `line` too (new in 1.349.0), where each is written.

**Blocks** (new in 1.109.0, a prototype, see docs/STUDY_BLOCK_EDITOR.md). `GET /api/v1/designs/{design}/blocks` gives what the workshop's blocks are drawn from: `shapes`, the shape the language declares for each kind of block, from `charming_rpg_dsl::shapes`, e.g. `{"id": "effect.emit", "top": false, "ident": "effect", "kind": "emit", "labels": [], "fields": [{"key": "event", "value": "event", "need": "required", "place": {"kind": "anywhere"}, "help": "The event, e.g. `event.bonked`"}], "children": [{"ident": "args", "many": false, "help": "..."}], "choices": [{"of": ["target", "targets"], "at_most_one": true}], "free": false, "group": "event", "help": "Sends an event, for rules to hear", "say": "send {event}[ to {target}][ to each of {targets}]"}`; `id` is unique, and `top` says it may be at the top of a file; a child's `shape` is the `id` of the shape it takes there, `"effect"` for an effect, by its kind, or left out for one with none, as one type of block may be different things in different blocks (new in 1.110.0); a field's `options` are the names it may be, where they are fixed, written as its `value` says: bare for `name`, e.g. an attribute's `type = number`, and in quotes for `text`, e.g. a map's `grid = "square"` (new in 1.110.0); `say` is how the block reads as a sentence, each field as `{key}` where its socket goes, in `[...]` what is said only if a field in it is written, and a line to each `\n`; a field's `value` is what its expression gives (`event`, `condition`, `number`, `entity`, `entities`, `attribute`, `status`, `text`, `prose`, `names`, `sustain`, `ending`, `point`, `definition`, `entity_type`, `dice`, `name`, `list`, `cells`, `corners` or `any`), `prose` being text read out or kept as notes, such as an encounter's `read_aloud`, which the workshop shows whole (new in 1.126.0), and `cells` the cells of a map, points and `rect(from, to)`, as a ground's, terrain's and region's `cells` are, which the workshop says by how many and picks on the map (new in 1.215.0), and `corners` a wall's corners in order, or on a hex map its edges, which the workshop says as where the wall goes and picks on the map (new in 1.216.0), and its `place` is `anywhere`, or `only` or `not` with the type of the block it is in, e.g. a rule's `of` is only in a `status`. With them, from the design's graph: `events`, those a rule's `on` can name, the engine's then the game's, as written, e.g. `"engine.turn_started"`, `"event.bonked"`; `attributes` and `statuses`, by name, e.g. `"being.LIF"`; `definitions`, as written, e.g. `"definition.goblin"`; `entity_types`, by name, `who_types`, those a trigger may be for: with a token, or the type of one of the scenario's entities, or its parent (new in 1.130.0), and `types`, each by name with `words` (new in 1.300.0), its `label`, `short` and `help` as the type says them, each left out where it does not, and its attributes' and derived values' `labels`, its own and its ancestors', e.g. `{"character": {"labels": {"LIF": "Life"}, "helps": {"LIF": "How much more it can take"}, "looks_like": "character", "colour": 0}}`, its stored attributes' `help` as `helps` (new in 1.272.0), where `colour` numbers its sort in the game's order, by `looks_like`: the subject type of the sheet the game draws it by, or else the type of the scenario's players' characters it is, or else its root type, so a game's characters, monsters and items are told apart; and `definition_types`, the entity type each definition makes, e.g. `{"goblin": "monster"}` (new in 1.110.0); `event_params`, each of the game's events which takes values, by name, e.g. `{"trap_sprung": {"label": "A trap", "params": [{"name": "harm", "label": "Harm", "default": "1", "options": ["1", "2", "3"]}]}}`, each parameter's `label` (or null), and its `default` and `options` written as the language writes them, where they are numbers, text or true or false, and null where they are not (new in 1.117.0); and `touches`, each of the design's own blocks which touches anything, by its node in the graph (a status's rule as `rule:status.rule`), with each wire into or out of it: `{"rule:sore": [{"wire": "changes", "out": true, "id": "attribute:being.LIF", "kind": "attribute", "name": "being.LIF", "lines": [5]}], "encounter:goblin_rush": [{"wire": "makes", "out": true, "id": "definition:goblin", "kind": "definition", "name": "goblin", "lines": [12]}]}`, where `lines` are those of the block which wrote it, e.g. an effect's, or a creature's. `loads` is false when the design has errors: then the graph is the game system's alone, and `touches` is empty. `event_params` (new in 1.116.0) gives what each event of the design takes, by its name, each parameter with its `name`, `label`, `type` and, where they are written out as numbers, text or true or false, its `options` and `default`, for an `emit`'s `args` to have a slot for each; a value written which the event has no parameter for stays as it is.

**A design's graph** (new in 1.125.0, see The graph in MVP44.md). `GET /api/v1/designs/{design}/graph`, `.../findings`, `.../states` and `.../graph/block` answer as A scenario's graph's do, of the design with its game system; `graph`, `states` and `block` take the same questions, but no `system` or `scenario`, which are `400`, as the design is the content. A node written in the design's own files has `"own": true`, the game system's `false`, and the graph's `loads` is false where the design has errors other than a party still to come, so the graph is its game system's alone. `findings` gives only what is written in the design's own files, as the game system's are its author's. A file of the design is named as in the design, e.g. `rules.charmrpg:3`, and the game system's as in the content directory, e.g. `systems/uugh/procedures.charmrpg:139`. Only the design's owner may ask, as for the rest of it.

`GET /api/v1/designs/{design}/kinds/{kind}` gives one kind, with each of it, in order of key: `{"kind": {...}, "entries": [{"key": "big_bone", "name": "Big bone", "file": "items.csv", "line": 2, "own": true, "filters": {"TAGS": "weapon"}}], "loads": true}`. `own` is true for the design's own, which it can change; a file of the game system's starts `systems/`. Where the game system declares `worth`, an entry of the type which takes part has `worth` and `rating`, as written or by its attribute's default (new in 1.100.0). A kind the game system does not have is `404`.

`GET /api/v1/designs/{design}/kinds/{kind}/entries/{key}` gives one as it is written, as A scenario's graph's `block` gives it: a row with its `fields`, column by column, or a block's text, to copy.

`GET /api/v1/designs/{design}/kinds/{kind}/entries/{key}/card` gives one as its sheet's card shows it, made alone in an empty world, every value worked out, for the editor's preview: `{"card": {...}, "sheet": "monster", "made": false}`. `card` is a form, as Forms in a view are (see Sheets). A kind whose type has no sheet with a card is shown by one made from its sections, as `charming-rpg sheet --draft` writes it, and `made` is true. `GET .../entries/{key}/sheet` gives it on that sheet whole, its first page, as a stat block, and `.../sheet/{page}` another page: a page as Sheets says. `GET .../entries/{key}/explain/{attribute}` explains one of its values, as Explain does a sheet's (see Explain). All are of the design as last kept; one with errors shows the game's own alone. One the game does not have is `404`.

The design is loaded once for each revision, and kept, so asking again costs nothing.

**Versions.** Every save is a version, and a design keeps its last 50, and those with a name however many come after. `GET /api/v1/designs/{design}/versions` lists them, newest first, each with when it was saved, the files which changed, the lines each gained and lost, its name, if it has one, and what changed by name, `changes` (new in 1.361.0): `{"versions": [{"revision": 4, "saved": 1793392006000, "changed": ["monsters.csv"], "lines": {"monsters.csv": {"added": 2, "removed": 1}}, "name": "The wight added", "changes": [{"change": "added", "file": "monsters.csv", "kind": "row", "name": "Crypt wight"}]}]}`. A line is counted as many times as it is written, so a line moved is neither, and one changed is one taken out and one added; a design's first version is all its lines added.

Each of `changes` is a block of a content file or a row of a CSV file which the save added, changed or removed, against the save before. `change` is `added`, `changed` or `removed`; `file` is where it is (for one removed, where it was); `kind` is the block's type, e.g. `entity` or `encounter`, or `row`; and `name` is its `name`, or else its `label`, or else its key (a row's first cell). A block inside another which has a name of its own, e.g. an encounter's `creature`, is said by itself, with `in`, its holder's name; one with none is part of its holder. A block moved to another file is not a change to it. A file with no `kind` or `name` is one changed where no block or row can say how: it cannot be read, it is not of blocks or rows, or what differs is between them, such as a comment at its end. `changes` is left out where nothing can be said by name, where the save before is no longer kept (a named version older than the last 50), and for the first version: a client then has `changed` and `lines`. It is worked out as the list is asked for, and only the list has it. One list compares 16 MiB of files at most, counting each file changed as it was and as it is, newest version first (see Limits in docs/server/api-server.md): the version which reaches that is the last with `changes`, and the older are said by `changed` and `lines` alone. A design of 512 KiB, one file a save, has every version compared.

`PUT /api/v1/designs/{design}/versions/{revision}/name` with `{"name": "The wight added"}` names one, and with `null`, or nothing but spaces, takes its name off; it answers with the version, without its files. A name is at most 100 characters, and at most 20 versions have one: more is `400`. One no longer kept is `404`. `GET /api/v1/designs/{design}/versions/{revision}` gives one with its `files`, `404` if it is no longer kept. `POST /api/v1/designs/{design}/versions/{revision}/restore`, with `{"revision": 4}`, the revision it is at, goes back to it: its files are saved as the next revision, so going back is a version too, and can itself be undone. It answers as a save does.

## How answers look

* Requests and answers are JSON, but for `204`, which says nothing (see The page's measures)
* **A refusal by the game is not an HTTP error** (new in 1.155.0 for all of them). It is a normal answer, `200`, with the outcome `rejected` and the reason, as the TTY shows it, from every request the game is asked: an action, a Prompt's answer, a GM's edit, a player's note, a library character brought into a seat or taken back, a character's edit applied. An action's is recorded on the Timeline. What the request did before the game was asked is undone, e.g. a seat claimed for a library character is free again
* **A request which is not right gets an HTTP error**, with `{"error": "..."}` saying what to do. Each status means one thing, so a client tells "I sent it wrong", `400`, from "not now", `409`, and "the game's content cannot", `422`:

| Status | Means | For example |
|---|---|---|
| `400` | **The request is not in form**: its JSON, its shape, a field unknown, missing or of the wrong type, or two given where one is wanted; a bad name, query or seed | `{"action": 5}`; a view without the entity it needs |
| `401` | No token, or a token which lets nobody in | A token which is not for this world, or not the server's |
| `403` | A token which may not do this | The player's token on a GM's command; a world with no tokens |
| `404` | No such thing, or path | A world, view, entity, game system or scenario |
| `405` | A path which does not take that method | |
| `409` | **In form, but not now**: the state of things stops it | A world with that id already; a stale revision; a seat someone holds; a Prompt waiting; an edit which changes nothing; an `Idempotency-Key` sent before with another request (see Requests sent again); a world of another layout of Charming (see Old worlds in docs/engine/worlds.md), or one another program has open, such as `charming-rpg play` (see Role of the Database in docs/engine/worlds.md) |
| `413` | A body larger than its path takes | |
| `415` | A body with no `Content-Type: application/json` | |
| `422` | **In form, but the game's content cannot do it**: content with errors, a choice its rules do not allow, or a mistake in its rules met while answering | A design with errors; a draft's choice its rules refuse; a game system with no character creation |
| `429` | Too many pings at once, or batches of the page's measures; more worlds, archives or library characters made in a minute than the server allows; more event streams open than the server allows for one user (new in 1.222.0) | |
| `500` | Something failed on the server, said plainly. A world whose file is damaged says so, and not where its file is (see Backing up in docs/server/stack.md) | |
| `502` | The identity provider, or Discord, failed | |
| `503` | **Try again**: a session's request while the users' database is down, when world tokens keep working; any request as the server stops, which says `Retry-After`; a request to a world which already has 64 waiting for it, or one not answered in 60 seconds (`Retry-After: 5`), or one a world did not answer in 30; a check of a design while four others are going (see Limits in docs/server/api-server.md) | |

**An entity is named by its id or its key** wherever a request names one: in a path, e.g. `.../maps/pit` or `.../maps/12`, a query, e.g. `?entity=red`, a body, e.g. `"entity": "red"` or `"entity": 4`, and `Charming-Character`, a seat's key or its character's id (new in 1.163.0 for those which took only an id). A key of something the asker cannot see is not found, as its id would not be, and the refusal names the key. An answer names an entity by its id, with its `key` beside it where it has one. Not yet: an entity in a value or an action's input, `{"kind": "entity", "value": 4}`, which is its id (see What is left of the API's shape in BACKLOG.md).

**A body is a JSON object**, never an array of its fields, with `Content-Type: application/json`, or it is `400` (`415` with no type). A field the request does not take is refused, in a body or a query, with its name, rather than ignored. What is wrong with a body says which field, e.g. `` `route.path[0]`: ... ``, but within a GM's edit or turn, whose `kind` serde reads first (see Tags).

Who is asking is checked first, after only the path, which names the world: a request with no token is `401` whatever else is wrong with its query or body. One with a body is refused before the body is read, so its size and its JSON are never looked at, when it has no token, or one which lets nobody in: not a session, the server's token, nor one of the world's tokens.

**A field with no value is left out**, and no answer has `null` (new in 1.153.0): read a missing field as none, and a missing flag as `false`. A list is always there, empty when it has nothing. A request may leave a field out or send `null`, which mean the same, but for the few which say otherwise (see Missing).

**A failure on the server** is said in plain words, with what to do, and never with a path on the server, nor the database's or the identity provider's own words. Those go to the server's log, under a reference the answer gives, so its operator can find them: the request's trace, where the server sends traces (new in 1.206.0), e.g. `as failure 4bf92f3577b34da6a3ce929d0e0e4736`, and otherwise a number:

```json
{"error": "the users' database failed; try again in a moment; the server's log says more, as failure 17"}
```

```json
{"error": "there is no view `sheet`; the views are `play`, `character_sheet`, `item`, `creature`, `character`, `place`"}
```

### Prose

**Prose fields are given as written, with their marks** (see Prose in docs/dsl/text-templates.md): a definition's, an entity's and a status's `description`, an option's, an attribute's and a derived attribute's `help`, an encounter's and an ending's `read_aloud` and `notes`, a game system's and a scenario's `description`, and a sheet's `text` parts. A template in one is worked out, and what it writes is escaped, so a name with a `*` in it arrives as `\*`. A client draws the marks, `**strong**`, `*emphasis*`, lists of lines starting `- ` and tables of lines starting `|`, or shows the text plainly: paragraphs a blank line apart, with the marks taken out. Nothing in prose is HTML, and a client must not set it as HTML. A `name`, a `label` and a message are text as written.

### Types of its own

The API has its own form for everything which is also stored: an entity's values, inputs, a Timeline entry, an ending's rewards, and a design's party. What is stored does not change with it, so a world file, the users' store and every kept world read as they did; the form is chosen as an answer is written or a body read (`charming_rpg_dsl::wire`), so one type has both, rather than a type of the API's beside each. Types which are only ever sent, such as views, sheets and map models, are the API's already.

Two things are sent which are not the API's, and a client is not to read or build them: **a draft's `state`**, which the page hands back to the engine in the browser, as it is stored, for its previews; and **what is sent for that engine alone**, a game system's rules (`GET /api/v1/systems/{system}/creation`), an action's `plan`, and an expression of the language, `"kind": {"Call": ...}`, which are the language's own. Each may change with Charming, in any version. What a client reads of a draft is its steps, options and sheet, which are the API's.

### Tags

* **Every enum is tagged by `kind`**, in requests and answers alike, its variant in snake_case: `{"kind": "roll", ...}`, `{"kind": "set", "entity": 4, ...}`, `{"kind": "accepted", "tick": 1}`
* **A variant with one value** has it as `value`: `{"kind": "number", "value": "40.1"}`; **one with fields** has them beside `kind`: `{"kind": "point", "at": {"x": "3", "y": "4"}}`; and **one with nothing** is `{"kind": "none"}`, never a bare string, where the enum has variants with something. An enum whose variants are all names, such as a role, is its name, `"gm"`
* **Nothing is untagged.** The one value which may be of two JSON types is the name of an entity (see Names)
* `kind`, not `type`, as an entity's type is `entity_type` in Charming

### Missing

* **No answer has `null`.** A field with no value is left out, and a client reads a missing field as none: no value, or `false` for a flag, which may be left out when false
* **A list is always there**, empty when it has nothing in it
* **A request may leave a field out, or send `null`**, which mean the same

### Requests

**A body is a JSON object**, never an array of its fields, and a field a body or a query does not take is refused, with its name (see How answers look, above).

### Paths

* **A collection is plural, and a thing in it is under it**: `.../commands`, `.../commands/{command}`
* **Making something is `POST` to its collection**: running a command is `POST .../commands`, starting the next chapter `POST .../chapters`
* **An action which is not making, reading, changing or removing a thing** is `POST` to the thing, then the action as a verb, in kebab-case: `POST .../undo`, `POST .../seats/{seat}/take-back`, `POST .../edit-requests/{request}/apply`. A `GET` of the same path says what it would do, e.g. `GET .../undo` lists what can be undone
* **No two paths differ by an s** (since 1.162.0): `/edits` are the GM's, and what players ask for is `/edit-requests`; the encounter going is `/encounters/current`, beside `/encounters`, those prepared
* **A path's parameter is named by what it is**: `{seat}` a seat's key or its character's id, `{entity}` an entity's id or key, `{character}` a library character's id, `{design}`, `{draft}` and the rest

### Names

* **One thing has one name**, in paths, bodies, queries and answers: `seat` a seat, `entity` an entity, `entity_type` an entity type, `world` a world's id, `code` an invitation's code, `character` a library character's id. A thing's own id, as it is made or listed, is `id`
* **An entity is named by its id, a number, or its key, text,** wherever a request names one (since 1.163.0; see How answers look, above). An answer names an entity by its id, with its `key` beside it where it has one
* Fields are snake_case, paths kebab-case, and a `kind`'s values snake_case, so `take_back` in a body is `take-back` in a path

### Outcomes

Submitting an action, answering a Prompt and the GM's time commands give an outcome:

| Outcome | Example | Meaning |
|---|---|---|
| `accepted` | `{"kind": "accepted", "tick": 1}` | It happened. `tick` is the tick it made |
| `rejected` | `{"kind": "rejected", "reason": "That action is not available."}` | The game refused it |
| `halted` | `{"kind": "halted", "reason": "..."}` | It was rolled back, e.g. rules which kept triggering each other. The GM is given the reason; a player is told only that the game's rules hit a problem, as the reason may name what they cannot see |
| `waiting` | `{"kind": "waiting", "question": "Waiting for Uugh: Duck? Vorpal Bunny rolled 20 to bite."}` | It stopped at a Prompt, which must be answered (see Prompts) |
| `passing` | `{"kind": "passing", "tick": 7, "amount": 4800, "text": "8 hours"}` | It happened, and a long stretch of time is passing after tick `tick`, a part at a time: `amount` units, `text` in the game's words. How far it has got is in the summary's `passing` and each notice on the stream, and how it ends is on the Timeline (see Time) (new in 1.224.0) |

### Reading changes nothing

**A `GET` adds nothing to the Timeline**, and changes nothing another client could see (new in 1.156.0). A view whose content fails to show says why in its `errors`; those are recorded on the Timeline when the next request which does something in the world begins, before what it does, once a tick for each different error. Errors found in a world which has changed since, by a request of another kind, are let go, and a view of the world as it is finds them again.

**A `PUT` of what is already there changes nothing**, and is answered as done, `{"kind": "accepted", "tick": 3}`, with the tick the world is at: an attribute set to the value it has, by `PUT .../attributes/{attribute}` or the GM's `set` edit, and a seat's own dice set to what they are. Nothing is recorded, so sending one again is safe. The value is compared as it would be kept, so a note sent again with `\r\n` for its new lines is the same note.

### Values and inputs

**A value is tagged by `kind`** (new in 1.157.0), in answers and requests alike, with one value as `value`, as the DSL names its types:

| Value | As JSON |
|---|---|
| Nothing | `{"kind": "none"}` |
| A flag | `{"kind": "bool", "value": true}` |
| A number, as text (see Numbers) | `{"kind": "number", "value": "40.1"}` |
| Text | `{"kind": "string", "value": "Ugg"}` |
| An entity, by id | `{"kind": "entity", "value": 3}` |
| A list | `{"kind": "list", "value": [{"kind": "number", "value": "1"}]}` |
| Named values | `{"kind": "object", "value": {"a": {"kind": "bool", "value": false}}}` |
| A point | `{"kind": "point", "at": {"x": "3", "y": "4"}}` |
| An area | `{"kind": "area", "area": {"kind": "circle", "centre": {"x": "1", "y": "2"}, "radius": "3"}}` |
| A block of the game | `{"kind": "block", "block": "status", "name": "sheep"}` |

An area is `{"kind": "circle", "centre", "radius"}`, `{"kind": "ring", "centre", "outer", "inner"}` (new in 1.323.0), `{"kind": "square", "centre", "side"}`, which may have `start`, a point (new in 1.364.0), `{"kind": "line", "from", "to", "width"}` or `{"kind": "cone", "from", "towards", "length", "spread"}`, wherever it is sent, in a value or a map.

**An action's input is tagged by `kind`** too, as the Actions list sends it and an action takes it:

| Input | As JSON |
|---|---|
| An entity, by id | `{"kind": "entity", "value": 9}` |
| A route | `{"kind": "path", "points": [{"x": "3", "y": "4"}, {"x": "4", "y": "4"}]}` |
| A point | `{"kind": "point", "at": {"x": "3", "y": "4"}}` |
| An area, by the point it is chosen at | `{"kind": "area", "at": {"x": "3", "y": "4"}}` |
| An option which is not an entity, e.g. a slot level | `{"kind": "value", "value": {"kind": "number", "value": "2"}}` |
| Several options of one input | `{"kind": "list", "value": [{"kind": "entity", "value": 1}, {"kind": "entity", "value": 2}]}` |

A route, point or area may have `version`, the map's version as it was chosen, which the engine fills in. Send an input back as the server gave it, e.g. an option's `input` (see Choose an action's inputs), rather than build it. A value or input in any other form is `400`, e.g. `{"Number": "1"}`, as they were before 1.157.0, or an entity as a bare id.

What is stored keeps its own form, so a world file or a library character reads as before: these are the API's (see Types of its own). A Timeline entry is in them too (see Timeline).

### Numbers

Numbers in the game are exact, so they are never sent as JSON floats. Values in views are text, e.g. `"40.1"`. The random generator's 64-bit state on the Timeline (`seed`, and a roll's and a shuffle's `rng_before` and `rng_after`) is text too, since JavaScript cannot hold such numbers exactly. Every other number (ids, ticks, Game Time) is a whole number small enough for JavaScript, and a count; a game's values are text, e.g. a token's `facing`, `"90"`, and so are a point's `x` and `y` (see Maps).

### Ids

Entities are named by their id, a whole number, e.g. `{"target": 2}`. Ids come from action lists and views, so a client never has to guess them. Timeline entries have ids too, which only go up; a client uses them to say where it got to (see Event Log, Timeline and Updates).

### Requests sent again

A request's answer can be lost on the way, e.g. as the network changes under a browser, which then says "Failed to fetch". A read can simply be sent again. One which changes something may have been done, so a client sends it with a nonce, and sends it again with the same one:

```
POST /api/v1/worlds/bonk/actions
Idempotency-Key: 5f0c3e8a9b1d4c7e8f2a6b0d9c3e1f47
```

* The key is 16 to 128 letters, digits, `-` and `_`, made by the client for that one request, e.g. 16 random bytes in hex. `400` otherwise
* **The same key, from the same sender, by the same method to the same path, with the same body and `Charming-Character`**, is given the answer the first was given, status and all, with `Idempotent-Replayed: true`, and nothing is done again. One sent again while the first is still being worked on waits for its answer. Another key, or the same key from another token or session, is a request of its own
* **The same key with another body, or for another seat**, is `409` (`422` before 1.155.0), "this `Idempotency-Key` was sent before with another request", and is not done, so a client which reuses a key by mistake is never told a change was made which was not. Make a new key for each change (new in 1.151.0)
* The request is finished, and its answer kept, even if the client has gone
* **An answer over 1 MB is given whole to its first sender, and not kept**: one who sends the request again is told `410`, "this request was done, but its answer was too long to keep, so it cannot be given again", and reads what it changed instead. It was `500` for the first sender too (new in 1.250.0)
* Answers are kept by count, the last 4,096 and at most 32 MB, the oldest let go first, as a client sends again within seconds, and for each sender at most 256 and 2 MB, past which their own oldest go first, so nobody can push out another's. A server keeps them in memory and in a file beside its worlds, `kept-answers.sqlite`, so one which has restarted gives again those it kept in the last hour (new in 1.310.0): a send, a restart and the retry is answered as the first was, and not done twice. An answer older than an hour, and one whose request was still being worked on as the server stopped, is not given again. The file is no world's, is not in a backup, and answers in it are no more than the answers a client was sent
* **Only a request with a token is kept**, and not one answered `401`: with no token, or one which lets nobody in, there is nobody to give it again to (new in 1.151.0)
* `GET`, `HEAD` and `OPTIONS` ignore it, as they change nothing
* So does everything under `/api/v1/auth/`, signing in and refreshing: it carries no token to tell one sender from another, so its answer, which holds a session's tokens, is never kept to be given again
* The page sends a request again three times, over about two seconds, when its answer is lost, and gives up then (new in 1.83.0)
* **But not one under `/auth/`**: the page sends it once, as its answer is not kept and a code is used by the first (a lost answer to the code's exchange is said, and signing in is begun again)

## Content

### List content

`GET /api/v1/content` (server's token)

```json
{
  "systems": [{"id": "uugh", "name": "Uugh!", "version": "0.1.0", "kind": "example", "description": "A small example game: cave people with clubs, rocks and a rabbit to bonk before breakfast. Short, silly and quick to learn."}],
  "scenarios": [
    {"id": "bunny_trouble", "name": "Bunny Trouble", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto"},
    {"id": "morning_bonk", "name": "Morning Bonk", "version": "0.1.0", "description": "Uugh wakes in a cave, with a rabbit outside to bonk before breakfast.", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto"}
  ],
  "layers": [
    {"id": "fierce_rabbit", "name": "Fierce Rabbit", "version": "0.1.0", "description": "The rabbit outside the cave is stronger, and bites.", "system": "uugh", "scenario": "morning_bonk"},
    {"id": "house_rules", "name": "House Rules", "version": "0.1.0", "description": "Stones hit harder, and a big bone to bonk with.", "system": "uugh"}
  ]
}
```

`layers` are the Content Layers in the server's `layers` folder, each loaded with the game system it is over, and the scenario it names if it is for one, which it goes over; one with errors has them in `errors` (new in 1.137.0, see Content Layers in docs/dsl/content-layers.md). For a signed-in GM, their own layer designs follow, each with its `design`, read from its `layer` block and not loaded, so their errors are said as they are used; one whose id is a layer of the server's has that in `errors` (new in 1.142.0).

`id` is the directory's name, used to create a world. A game system's `description` is what it says it is, in its `system` block, and is left out if it says nothing (new in 1.48.0). A game system's directory whose name could not be an id, such as `Kinetic Campus` with its space, goes by the id the game system gives instead. A game system with errors has them in `errors`; a scenario which loads with no game system has `system: null`. A scenario whose directory's name could not be an id cannot be used, and is listed under that name with `system: null` and why in `errors` (new in 1.28.0); otherwise `errors` is left out. A scenario's `version` is its own `version`, and `min_system_version` the least version of the game system it needs, as the scenario writes it, e.g. `"0.1.0"`, or `"^0.1.0"` to keep below the next breaking version too (see Scenarios in docs/dsl/scenarios.md); each is left out if the scenario gives none (both new in 1.1.0). A scenario whose game systems are all too old loads with none, so has `system: null`. A scenario's `description`, in its `scenario` block, says what is going on in a sentence or two, for a client to show with its name where a GM chooses a scenario; it is left out if the scenario says nothing (new in 1.118.0). A scenario which loads has `gm`, who answers for the GM as it starts, `auto` or `manual`, so a client can say whether its creator will be a player (see A world with an automatic GM in docs/server/roles.md, new in 1.79.0). A scenario's `content_notes` say what it holds which a player may want to know before playing, e.g. `["the dark", "spiders"]`, in its own words, for a client to show where a GM chooses it; left out if it says none (new in 1.185.0, see Content notes in docs/dsl/scenarios.md). Its `min_age` is the least age it suits, e.g. `16`, left out if it says none (new in 1.251.0).

### Check content

`POST /api/v1/content/check` (server's token), as `charming-rpg check` does. A check takes one of the places a design's check has (four at once, see Check a design), and while they are all taken the answer is `503` and the caller tries again; it has no time limit (new in 1.191.0).

```json
{"system": "uugh", "scenario": "morning_bonk"}
```

```json
{"ok": true, "errors": [], "report": ""}
```

With errors, each has its file (relative to the content directory), line, column, message and help, and `report` has them all as `charming-rpg check` shows them:

```json
{
  "ok": false,
  "errors": [{"file": "systems/s/system.charmrpg", "line": 7, "column": 12, "message": "...", "help": "..."}],
  "report": "systems/s/system.charmrpg:7:12: error: ..."
}
```

### A scenario's graph

The graph of a game system and scenario: what each block reads, changes, emits and calls (see The graph in MVP44.md). It shows a scenario's secrets, so it needs a signed-in GM of the server, or the server's token; anyone else signed in gets `403`, and anyone else `401`. Unlike making worlds, a server started with no token and no sign-in shows it to no one.

`GET /api/v1/content/graph?system=uugh&scenario=morning_bonk` asks one question, by its other parameters:

* none: everything, with blocks made from a table folded into one
* `focus=<block>`, with `look=up`, `down` or `both` (the default) and `steps=<1 to 8>` (1 if not given): what is that many wires from a block, looking one way or both. A block is its id, e.g. `rule:bonk_hurts`, or a name only one has, e.g. `LIF`
* `own=true` (a design's graph only, new in 1.261.0), with `steps` (1 if not given): each block written in the design's own files, and what is within `steps` wires of any of them, either way, with the wires between; what was written in the design is never folded or stacked. It is `400` on an installed scenario's graph, and with another question
* `from=<block>&to=<block>`: every way from one to the other
* `roll=<block>`: what can affect the block's rolls
* with any of them, `hide=<kinds>`: kinds of card and wire to leave out, between commas, e.g. `hide=attribute,reads`. A card left out takes its wires with it, and what is then no longer joined to what was asked about goes too, or, with nothing asked about, what is wired to nothing. What was asked about is never left out. A kind which is none is `400`, naming the kinds

```json
{
  "nodes": [{"id": "procedure:bonk", "kind": "procedure", "name": "bonk", "count": 1, "at": "systems/uugh/procedures.charmrpg:139"}],
  "wires": [{"from": "procedure:bonk", "to": "attribute:being.LIF", "kind": "changes"}],
  "layout": {"width": 390, "height": 140, "nodes": [{"id": "procedure:bonk", "x": 50, "y": 50, "width": 100, "height": 40}], "wires": [{"from": "procedure:bonk", "to": "attribute:being.LIF", "kind": "changes", "points": [{"x": 150, "y": 70}, {"x": 240, "y": 70}]}]}
}
```

`at` is where the block is written, relative to the content directory. A wire's `made_by` is where in the content it comes from, at most 20 places, each a `file`, a `line` and the `block` it is written in, e.g. `{"file": "systems/uugh/procedures.charmrpg", "line": 150, "block": "procedure:bonk"}` for the effect which changes Life. `count` is how many blocks a node stands for, more than 1 for blocks made from a table. Blocks of one kind with the same wires in and out in the answer, more than three, are one node with `stack`, the ids of its members, e.g. `{"id": "stack:action:drop", "kind": "action", "name": "drop, go_to, …", "count": 10, "stack": ["action:drop", ...]}`; what was asked about is never in one. `layout` says where each node is drawn and the way each wire goes, in whole pixels, the same each time. A block nothing is called is `404`, "nothing in the game is called `LIFE`"; a name several have is `400`, naming them; and two questions at once are `400`.

`GET /api/v1/content/findings?system=uugh&scenario=morning_bonk` gives what is wrong that no picture shows, as `charming-rpg check` warns of it: `{"findings": [{"kind": "event_not_heard", "node": "event:echo", "message": "...", "help": "...", "file": "systems/s/rules.charmrpg", "line": 4}]}`.

`GET /api/v1/content/states?system=uugh&scenario=morning_bonk`, with `focus=<block>` for one, gives flags, choices and statuses as states: `{"states": [{"id": "attribute:being.BONKED", "kind": "flag", "states": ["false", "true"], "initial": "false", "moves": [{"to": "true", "by": "procedure:knock_out"}], "no_way_out": ["true"]}]}`. A move's `from` is left out for any other state.

`GET /api/v1/content/graph/block?system=uugh&scenario=morning_bonk&node=procedure:bonk` gives a block as it is written, with the comments just above it, and `header`, the comment its file starts with, saying what the file holds, without its `#`s, if the file has one and it is not the block's own: `{"file": "systems/uugh/procedures.charmrpg", "line": 137, "text": "# Damage, used by Hit and Throw. ...\nprocedure \"bonk\" {\n  ...\n}"}`. `line` is where the text starts, from 1. A node of blocks made from a table gives the block they were made from. A block made from one row of a table's CSV file gives that row: `text` is the row as written, `fields` each column, by the name in the file's first row, with its value, e.g. `[["id", "stone"], ["BONK", "1"]]`, and `made_from` the node of the block it was made from, e.g. `definition:item`. At most 20,000 bytes are given, with `…` after. A node not written as a block of its own, such as a roll tag declared nowhere, is `404`.

### Card art

`GET /art/{system}/{file}` gives a picture a definition names with `image = "leap.webp"`, from the `art` folder of its game system (see Panels and views in docs/dsl/views.md). It needs no sign-in, as an `img` cannot send a token. Nothing secret is lost by it: a picture is named by its definition, and a player is told which only for a card they can see. A name in `image` is a plain file name, so it cannot lead out of the folder. A list sends `images`, in step with `names`. An option of a step which chooses definitions, and a sheet's cell naming an entity, send `image` the same way, a file name (new in 1.290.0): a client draws it as `art/{system}/{image}`, with the option's name as its alt text.

## Worlds

### Create a world

`POST /api/v1/worlds` (the server's token, or one of its GMs signed in: see Operators and GMs in docs/server/signing-in.md)

```json
{"id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": "0"}
```

* `id`: lower case letters, digits, `_` and `-`, up to 64 characters. It is what the addresses hold, and does not change
* `name`: optional (new in 1.276.0), what the page calls the world where it would show the id, one line of up to 60 characters, with the spaces at its ends taken off. Without it, it is the scenario's name. An empty one, a longer one or one with a line break is `400`, saying which, and no world is made
* `seed`: optional. The same seed and the same choices give the same rolls. Text, so any 64-bit number fits, but a JSON number is accepted too. Without it, the seed comes from the clock
* `under` and `over`: optional, Content Layers by id, under the scenario and over it, each in order, e.g. `"under": ["house_rules"]` (new in 1.137.0, see Content Layers in docs/dsl/content-layers.md). A layer the server has not, nor the creator among their designs, is `404`; one which does not load with the game and the scenario, e.g. one for a scenario given under it, is `422`, saying why. A GM's own is kept as a folder by its id, as it is now, so the world, its next chapter and its players' characters load it as they load the server's; one whose id another GM's layer already has is `422`, saying to give it another (new in 1.142.0)
* `role`: optional, for a signed-in creator: `"gm"` or `"player"`, what they are in the world. Without it, they are its GM, or a player if its scenario has an automatic GM (see A world with an automatic GM in docs/server/roles.md, new in 1.79.0). `"player"` is refused with `422` for a scenario with a human GM, as only a GM can invite another, so the world would have none

`201`, with the world's summary (see World summary) and its tokens:

```json
{
  "id": "bonk",
  "name": "Morning Bonk",
  "summary": {"gm": "auto", "last_entry": 2, "player": 3, "tick": 0, "time": {"now": 0, "text": "0 rounds"}},
  "tokens": {
    "gm": "7151e0b5361d2e6688e6682c988c255258cf0268aec2ab8b19cc038286d39d98",
    "player": "85c1f14f29f01b5e909cd0aa891b2988db74a54d07bf4631de1b7cf3030b428c"
  }
}
```

`gm` is left out for a signed-in creator who is a player (new in 1.85.0).

Errors: `409` if the id is taken, `404` for an unknown game system or scenario, `422` for content with errors.

### List worlds

`GET /api/v1/worlds` (server's token)

```json
{"worlds": ["bonk", "bunny"], "names": {"bonk": "Morning Bonk", "bunny": "Friday at the Burrow"}}
```

`names` (new in 1.276.0) says what each world which has a name is called, read from its file without opening it; it is left out when none has.

`unopened` lists, if any is, those worlds known not to open, as `GET /api/v1/me` marks them with `opens: false` (new in 1.192.0).

A signed-in user is given only the worlds they belong to, in the same order, as `GET /api/v1/me` gives them; the server's token, and a session of one of its operators, every world on the server (new in 1.128.0).

### Remove a world

`DELETE /api/v1/worlds/{world}` (the world's creator, or the server's operator; another GM is `403`, "Only the GM who made this world, or the server's operator, can remove it", since 1.221.0, as on a server with no sign-in no one is told apart, and any GM may). Removes the world for good: its file, its whole Timeline, its tokens and its members. **It cannot be undone.** Requests the world was already given are finished first, and anyone listening for its notices (see Updates) has their stream ended. The id can then be used for a new world. New in 1.1.0. A library character in it goes back to their library as they were, with nothing from this world.

```json
{"removed": "bonk"}
```

Errors: `403` with the player's token, `401` with no token or someone else's, `404` if there is no such world. A server without its own token still needs the world's GM token.

### When the group next meets

`PUT /api/v1/worlds/{world}/next-session` (the world's GM, new in 1.279.0) keeps a link to the group's calendar, or its next session there, which each member is given as `next_session` in `GET /api/v1/me`'s worlds and in the world's summary, left out where there is none. The server never fetches it (see When the group next meets in docs/server/api-server.md).

```json
{"link": "https://calendar.example.org/our-group/next"}
```

It answers `{"next_session": "https://calendar.example.org/our-group/next"}`. A link which is not `https`, has no site, has a space, a name or a password in it, or is over 2000 characters, is `400`, saying why. `DELETE` on the same path takes it off, and answers `{}`.

### Rename a world

`PUT /api/v1/worlds/{world}` (the world's GM, new in 1.276.0) changes what the page calls it. The id stays what it was.

```json
{"name": "Friday at the Cellar"}
```

`200`, `{"id": "crypt", "name": "Friday at the Cellar"}`, with the spaces at its ends taken off. A name is as for `POST /api/v1/worlds`: an empty one, one of more than 60 characters, or one with a line break or another control character is `400`, saying which, and the name stays as it was. A player is `403`. The name is no game state, so it is not on the Timeline, is not undone and is not put back by a restart or a chapter. A world made before it is named for its scenario as its file is upgraded (layout 39, see Old worlds in docs/engine/worlds.md).

### Replace a world's tokens

`POST /api/v1/worlds/{world}/tokens` (the world's creator, or the server's operator, who alone can do this for a world with no tokens). New tokens, as when the world was created, and `gm` only to a GM or the operator: a keeper who is a player gets the player token alone, and the GM's is still replaced (new in 1.85.0); the old ones stop working, and everyone who joined with them stops being a member, except the world's creator. `?keep_members=true` keeps the members, for turning out one person (see Worlds and members).

```json
{"player": "...", "gm": "..."}
```

## Playing

All of these take the player's or the GM's token.

### World summary

`GET /api/v1/worlds/{world}`

```json
{
  "tick": 7,
  "system": "uugh",
  "scenario": "morning_bonk",
  "name": "Morning Bonk",
  "chapter": 1,
  "chapter_event": false,
  "last_entry": 71,
  "time": {"now": 3, "text": "3 rounds", "exact": "3 rounds", "unit": "round"},
  "player": 3,
  "gm": "auto",
  "ended": "Uugh eat tonight!"
}
```
* `time.text` is the world's age as a header says it: the largest unit which is not nought and the one just below it, e.g. `"8 hours"` for 8 hours and 3 rounds, where `now` is exact; `time.exact` (new in 1.220.0) has every unit which is not nought, `"1 hour, 4 minutes and 5 rounds"` (an amount of time elsewhere, as a request's `text`, keeps its two largest which are not nought)

* `name` (new in 1.276.0) is what the world's GM calls it, or its id for a world with none (see Rename a world); the id is what its address holds
* `chapter` is which scenario of this world is being played, from 1, and `chapter_event` says its start is waiting for the GM (see Start the next chapter)
* `session`, once the GM has started one, is `{"number": 2, "open": true}`: the session being played, or with `open` false the last one ended, when only downtime is taken (see Sessions, new in 1.217.0)
* `clocks` are the scene's clocks the viewer may see, every one for the GM, each with `name`, `label`, `filled` and `segments`, as text, e.g. `{"name": "alarm", "label": "The alarm", "filled": "1", "segments": "4"}`, and missing where there are none. The GM sets one with `{"kind": "clock"}` (see Editing the world)
* `numbered` lists the names the engine numbered, of what the viewer can see, each with its `plain` form, e.g. `{"name": "Goblin warrior 2", "plain": "Goblin warrior"}`, for a client which hides the numbers, and is missing where there are none (see Names told apart in docs/engine/worlds.md)
* `levels_due` lists the seats whose character has a level due, as the advancement's `available` says, by entity id: every one for the GM, and only their own for a player. It is missing where there are none. A seat whose character was not made by the choice process has none, as it cannot run the advancement (see Levels)
* `time` is left out for a game system without time
* `gm` is who answers requests for time: `auto`, or `manual` for a GM using the GM's commands
* `prompt` is the Prompt the world is waiting on (see Prompts)
* `time_request` is the request for time waiting for a manual GM (see Time): its `amount`, `text`, `reasons`, `asked_by` (who asked, as the viewer may see them), `yours`, `long` and `held`
* `ended` is the end of scenario message, once it has ended
* `commands` are the entities the seat commands (see Commanded entities in docs/dsl/maps.md), whose actions it takes and whose Prompts it answers. Missing where there are none
* `watching` says the viewer's seat plays nothing for now, so they can only watch (see Swap and possession in docs/engine/seats.md), as a seat set aside does
* `aside` is the ids of the seats the GM has set aside, left out when none is (new in 1.279.0, see A seat set aside in docs/engine/seats.md)
* `rules_play` lists the characters the rules play, of those the viewer can see (see The GM's hands free in docs/engine/gm.md)
* `asks` is how many asks the viewer may answer are open, every one for the GM (see Asks)
* `turns` is where the turns have got to, if there are any (see Turns), and `free_move` whether free move is on (see Free move)
* `errors`, for the GM, are mistakes in the game's rules met in working the summary out, e.g. "Whether Pip has a level due: ...", and missing where there are none. They are said rather than taken as "no" (new in 1.82.0)

### Views

`GET /api/v1/worlds/{world}/views/{view}`, and `?subject={entity id}` for views which show one entity (e.g. `item`). A player can name only what `nearby` lists, and gets `404` for anything else; the GM can name any entity. A view which cannot show what it is asked for, such as an `item` view of a creature, gets `400`, and one whose content cannot be worked out `422`, with where in `error`. The views are the game system's own; "Uugh!" has `play`, `character_sheet`, `item`, `creature`, `character` and `place`.

```json
{
  "panels": [
    {"kind": "summary", "title": "Cave", "text": "Dark. Smell of old fire. Light come from outside.",
     "lists": [{"label": "Here", "names": ["Tree branch", "Shiny shell"]}, {"label": "Exits", "names": ["Outside"]}]},
    {"kind": "summary", "title": "Uugh", "text": "Round 1. Life 5. In hand: nothing.", "lists": [{"label": "Inventory", "names": []}]},
    {"kind": "actions", "actions": [
      {"action": "go_to", "inputs": {"target": {"kind": "entity", "value": 2}}, "label": "Go to Outside"},
      {"action": "wait", "inputs": {}, "label": "Wait"}]},
    {"kind": "log", "lines": ["Uugh wake up. Dark. Smell of old fire. Light come from outside."]}
  ],
  "errors": []
}
```

(Two of the four actions are left out here.) Each panel has a `kind`:

| Kind | Fields |
|---|---|
| `attributes` | `title`, `description`, `effects`, `sustaining` and `rows`. A row is `{"label": "Throw", "value": "40.1", "derived": false}`, with `"underlying": "3"` if a status changes it and you are the GM or play it. An effect is an instance of a status, in the order they started: `{"instance": 12, "status": "sheep", "label": "Sheep", "left": 3, "unit": "round", "left_text": "3 rounds"}`, and `left`, `unit` and `left_text` (new in 1.219.0) are left out if it lasts until ended. One which stacks has `stacks`, and one with a description has `description`, to show on pointing at it. Players see only the statuses they are told of. `sustaining`, for the GM and whoever plays it, and left out when it keeps up none, lists the uses it keeps up, e.g. `{"instance": 14, "text": "Concentrating: Blessed (2 targets)"}`. `abilities`, left out when it has none, lists its abilities in the order gained: `{"id": 21, "kind": "rite", "kind_label": "Rites", "name": "Ward", "description": "...", "ready": true, "ready_label": "Kept", "uses_left": 1, "uses": 2, "source": "Lantern"}`, where `ready_label` is there if the kind has `ready`, `uses_left` and `uses` if it limits them, and `source` if it came from something (see Abilities in docs/dsl/abilities.md, new in 1.39.0) |
| `summary` | `title`, `text`, `lists` |
| `entity_list` | `title`, `lists`: each `{"label": "In hand", "names": ["Stone"]}` |
| `actions` | `actions`, as in Actions |
| `log` | `lines` |
| `map` | `map`, the map's id, `name`, `grid`, and `tokens`, each `{"id": 4, "name": "Uugh", "at": {"x": "2", "y": "4"}}`, for clients with no picture. See Maps |

**Leave out a panel whose `kind` you do not know**, as a newer server may send some.

A view which shows a sheet has no panels, and `sheet`, its first page (see Sheets). A `map` panel is sent only for a map with positions.

`errors` says why anything shows `ERROR`, e.g. a value which could not be worked out. Such errors are recorded on the Timeline as something is next done in the world, not by the view, which changes nothing (see Reading changes nothing; new in 1.156.0).

### Sheets

A game system can declare a `sheet`: pages of groups of components, worked out for the asker (see Sheets in docs/dsl/sheets.md, and Sheets in docs/dsl/sheets.md).

| Call | Does |
|---|---|
| `GET /api/v1/worlds/{world}/entities/{id or key}/sheet/{sheet}` | The first page the asker may open |
| `GET .../sheet/{sheet}/{page}` | A page, `404` if the asker may not open it |
| `GET .../sheet/{sheet}/explain/{path}` | How a value was worked out, by its path, e.g. `character/abilities/INT/Arcana`, as Explain answers. A value which shows one attribute is explained as that attribute is |
| `PUT /api/v1/worlds/{world}/entities/{id or key}/name` `{"name": "Ashby Vale"}` | Renames the character, as the player of its seat or the GM; anyone else, or a player renaming what their seat does not play, is refused by the game, `200` with the outcome `rejected`, "Only its player and the GM can rename it." The name is trimmed, and is plain text on one line, at most 100 characters; empty, the name it has already, or markup is `rejected`, saying why. It is an edit with `by`, and its `renamed` entry's `actor` is the character as it was named, where the GM's rename, an edit of kind `rename`, is by the GM (new in 1.279.0, see Rename an entity in ENGINE.md) |
| `PUT /api/v1/worlds/{world}/entities/{id or key}/attributes/{attribute}` `{"value": "..."}` | Writes an attribute with `written_by = "player"`, as its player or the GM; anyone else, or any other attribute, is refused by the game, `200` with the outcome `rejected` (`403` before 1.155.0). It is an edit, on the Timeline with who wrote it; the text it has already is `accepted` and records nothing (new in 1.156.0). Plain text, at most 20,000 characters, with new lines kept as `\n`: markup, a control character other than a new line or a tab, or too much is `400`, saying why (see Notes in docs/engine/sheets.md) |
| `GET /api/v1/worlds/{world}/timeline?about={id or key}` | `{"about": 4, "lines": [...]}`, the Event Log about one entity as the asker may read it, for a journal. `?limit=` keeps the latest, to 1,000, which it is with none (new in 1.200.0). Players may ask it; the whole Timeline is the GM's |
| `GET /api/v1/themes/{theme}/{file}` | A shared theme's stylesheet or picture, needing no sign-in. A stylesheet is served inside `.sheet[data-themes~="{theme}"] { ... }`, and each file is checked again, as content can carry them. Theme files and pictures have an `ETag`, and answer `304` to an `If-None-Match` which names it |
| `GET /api/v1/systems/{system}/theme/{file}` | A game system's own theme's file, the same way |
| `GET /api/v1/characters/{character}/sheet/{page}` | A library character on its game system's sheet, read only but for what its player writes (those of one seated in a world are the world's copy's), which `PUT /api/v1/characters/{character}/attributes/{attribute}` writes (see Character library); `-` for its first page |

A page has `sheet`, `page`, `pages` (each `{"name", "label"}`, the tabs), `subject`, `title`, `summary`, the sheet's one line about its subject if it has one (new in 1.49.0), `theme` (`name`, `themes`, the names its stylesheets are kept to, nearest first, and `styles`, each a file as below), `columns`, `key` (the `marks` and `sources` the page uses, with their labels) and, for the GM, `errors`. A column has `width`, `narrow`, `medium` or `wide`, and `groups`; a group `name`, `path`, `label`, `help`, `layout` (`rows`, `cards`, `badges` or `grid`), `scroll`, `compact` and `parts`, and while a character is made `steps`, those which fill it. Each part has a `kind` and a `path`:

| Kind | Fields |
|---|---|
| `card` | `label`, `parts` |
| `stat` | `label`, `help`, `value`, `small`, `shape` (a file), `source`, `opens` (a page of the sheet) |
| `row` | `label`, `help`, `value`, `mark`, `source`, `opens` (a page of the sheet) |
| `track` | `label`, `help`, `value`, `max`, `style` (`bar`, `pips`, `boxes` or `dial`), `back` |
| `chips` | `label`, `help`, `chips` (each `text`, `path`, and `entity`, `help`, `mark` and `source` where it has them), `empty` |
| `text` | `label`, `help`, `value`, `writes` (the attribute the asker may write here, if they may) and `seen_by` (`everyone`, or `some`) |
| `list` | `label`, `columns` (each `name`, `label`), `entries`, `filters` (each `name`, `label`) and `detail`, a sheet to show an entry chosen. An entry has `path`, `entity`, `name`, `description`, `image`, `group`, `cells`, `filters` (those it passes), `mark`, `source` and `actions`, options as in Actions, with `unavailable` when it cannot be taken now |
| `abilities` | `label`, `abilities`, as in an `attributes` panel |
| `figure` | `label`, `image` (a file), `view_box`, `slots`: each `name`, `label`, `anchor`, `side`, `holds` (a value), `filled`, `description` and `worn` (a file) |
| `actions` | `label`, `buttons`: each `name`, `label`, and `option` as in Actions, or `unavailable`; or, for the GM alone, `command`, a command as in Commands, whose params' `default` is what the sheet gives, to run on the sheet's subject alone with `POST .../commands`. A part of commands alone is left out for anyone else |
| `journal` | `label`, `about`, `lines` |
| `seats` | `label`, `seats`: each `seat`, `key`, `seat_name`, `character`, `name` and `player`, who plays it, where the server knows |
| `preview` | `label`, `rows` (each `label`, `before`, `after`) or `error` |
| `sheet` | `label`, `sheet`, `subject`, `title`, `theme`, and `pages`, each `name`, `label` and `columns` as a page's, or `form`, a form as in Forms with no `place`. Its values' paths are the sheet's own, under the part's, and are explained by the sheet it is in |

* **A value** is `{"path": "character/abilities/INT/Arcana", "text": "+5"}`, with `entity` and `attribute` when it shows one attribute, to explain it as that; `explains` when it can be explained by its path; `hidden` when it reads what the asker may not see, and its text is `?`; `error`, for the GM, when it could not be worked out, and its text is `—`; and `number`, a whole number, for a track to draw. While a character is made it may have `reads`, `step`, the step which gives it, its text `To choose` for a value the step gives, or `Needs Ability scores`, by the step's label, for one worked out from it, `was`, what a preview or finishing changes, and `because`, why finishing changes it, e.g. `"set when you finish, from High elf"`
* **A source** is `{"entity": 9, "name": "Sage", "entity_type": "background", "class": "background"}`, `class` being the theme's name for its colour
* **A file of a theme** is `{"theme": "parchment", "file": "shield.svg"}`, with `system` for a game system's own, and `id` for an element of a picture
* **Leave out a part whose `kind` you do not know**

### Forms

A sheet's forms draw an entity where many are shown, each place with one of them: `line`, `card` or `badge` (see Forms in docs/dsl/sheets.md, and The GM's table on the page in PAGE.md). An entity is drawn by the sheet nearest on its type's chain.

| Call | Does |
|---|---|
| `GET /api/v1/worlds/{world}/forms/turns` | A `line` for each slot of the turn order whose roller the asker can see, first to last |
| `GET /api/v1/worlds/{world}/forms/{place}?entities=4,goblin,7` | The forms of the entities, by number or key, in the order asked, of those the asker can see; at most 200. `place` is `list`, `chosen` or `encounter` for a `line`, `party`, `hover` or `target` for a `card`, `token` for a `badge`; another is `404`, `option` too, which is the character maker's, of definitions (new in 1.194.0) |
| `...?actor=4&action=attack` | For `hover` and `target`: who acts, the asker's character if it does not say, or for the GM whose turn it is; and for `target`, what is done, an action, command or reaction, `400` if there is none of that name |
| `...?as=7` | For the GM: the forms as character 7's player is given them, as a table display shows them (see Windows in docs/page/gm-screen.md); a player asking is `403` (new in 1.67.0) |
| `GET .../sheet/{sheet}/explain/{path}?place=hover&actor=4` | A form's value, by its path, e.g. `line/stat-2`, worked out in that place |

The answer is `{"forms": [...]}`. A form has `sheet`, the sheet it is drawn by, left out if the entity's type has none; `place`, left out for a form inside a sheet (see Sheets); `form`, the kind the place draws; `drawn`, the form drawn, which is `line` for a `card` where the sheet has no card, and left out where there is no form to draw: a line or a card is then `title` and `summary`, and a badge nothing; `subject`; `title`; `summary`, the sheet's one line about it, for a line or a card, whether a form is drawn or not (where one is, it was left out before 1.131.0); `theme`; `parts`, as a page's (see Sheets), their paths starting with the form drawn; and, for the GM, `errors`. A badge's `chips` are its first three.

A `place` is `{"name": "turns", "slot": 2, "up": true, "initiative": "14"}`, which the form reads as `place`: `slot`, from 0, `up` and `next`, the slot on deck, and `initiative`, the turn order's, as text, exact, and `ranked`, why the slot is where it is, where the turns say (`rank_says`); `actor` and `action`, a card's. What a place does not know is left out.

### Actions

`GET /api/v1/worlds/{world}/actions`

```json
{"actions": [
  {"action": "go_to", "inputs": {"target": {"kind": "entity", "value": 1}}, "label": "Go to Cave"},
  {"action": "pick_up", "inputs": {"target": {"kind": "entity", "value": 6}}, "label": "Pick up Stone"},
  {"action": "hit", "inputs": {"target": {"kind": "entity", "value": 7}}, "label": "Hit Rabbit (30%)", "unavailable": "Nothing to hit with in hand"},
  {"action": "throw", "inputs": {"target": {"kind": "entity", "value": 7}}, "label": "Throw something at Rabbit (30%)", "unavailable": "Nothing in hand to throw"},
  {"action": "sneak_up", "inputs": {"target": {"kind": "entity", "value": 7}}, "label": "Sneak up on Rabbit (30%)"},
  {"action": "wait", "inputs": {}, "label": "Wait"}
]}
```

The list is in the game's defined order. An unavailable action says why, in words; a client can show it greyed out with the reason. A player's list, in a fight and not their turn, has every action unavailable, with whose turn it is, but stopping a sustained use; with a GM who answers by hand each is live with a `note`, "Not your turn: the GM is asked to allow it", as taking it is (see Out of turn in docs/engine/turns.md, new in 1.269.0). The GM acting for the player is told nothing of it.

What the seat commands has its actions listed too, after the seat's own, each with its `actor` and labelled with who takes it, e.g. `{"action": "howl", "inputs": {}, "label": "Wolf: Howl", "actor": 12}` (see Commanded entities in docs/dsl/maps.md, new in 1.59.0). One with no `actor` is the seat's own character's.

An action which costs something says what, as `costs`, e.g. `{"action": "dash", "inputs": {}, "label": "Dash", "costs": [{"attribute": "ACTIONS", "label": "Actions", "amount": "1", "turn": 0}]}`: its `attribute`, `label` and `amount`, and `turn` where it is a budget which fills again as a turn starts, its place among them. A cost which reads what is not chosen yet, or is nothing, is left out, and an action with none has no `costs` (see Actions listed by what they cost in docs/engine/worlds.md, new in 1.210.0).

An option which is the same choice as an earlier one, such as the second of two cards alike in a hand, has `same_as`, that option's place in the list from 0, e.g. `{"action": "lead_stunt", "inputs": {"card": {"kind": "entity", "value": 31}}, "label": "Play Sprint (60%)", "same_as": 4}`. A client may show the two as one, "Play Sprint ×2", taking the first. Options on different things, such as two goblins, never have it, however alike their labels (see Actions which are the same choice in docs/engine/worlds.md, new in 1.78.0).

An action for an ability is listed once for each ability it can be used with, which is in its `inputs` as `source`, e.g. `{"action": "ward", "inputs": {"source": {"kind": "entity", "value": 21}, "target": {"kind": "entity", "value": 4}}, "label": "Ward Ash"}`, and is sent back with it. One whose ability has no uses left, or whose costs cannot be paid, is unavailable: `"Ward has no uses left"`, `"Resolve: needs 1, has 0"` (see Abilities in docs/dsl/abilities.md, new in 1.39.0).

### Take an action

`POST /api/v1/worlds/{world}/actions`, with an action's `action` and `inputs` from the list, and its `actor` if it has one. `inputs` may be left out when it is empty. An `actor` the seat does not command is refused with `403`, though the GM may name anything. Choosing an action's inputs takes `actor` in the same way.

An action on a map may have `wants` in the list, e.g. `"wants": {"route": {"kind": "path"}}`, with `kind` one of `path`, `point` and `area`. It is listed once, and taken with what it wants in `inputs`: `{"route": {"kind": "path", "points": [{"x": "3", "y": "4"}, {"x": "4", "y": "4"}]}}`, `{"there": {"kind": "point", "at": {"x": "3", "y": "4"}}}` or `{"blast": {"kind": "area", "at": {"x": "3", "y": "4"}}}`, `at` the point the area is chosen at (see Values and inputs). A path whose cost is Game Time, such as a journey's, says `"counts": "time"`, e.g. `{"route": {"kind": "path", "counts": "time"}}`, and a client says its cost in the units of the summary's `time.larger`, "3 hours and 30 minutes", not as a distance (new in 1.241.0).

```json
{"action": "go_to", "inputs": {"target": {"kind": "entity", "value": 2}}}
```

```json
{"kind": "accepted", "tick": 3}
```

An action is named by its name and inputs, never by its place in the list, so an action list read a moment ago cannot choose a different action.

### Changing an action as it is chosen

A game may have action modifiers, such as a fifth edition game's Metamagic, which change an action as it is chosen (see Action modifiers in docs/dsl/actions.md). The list says which the character can use now, each changing at least one of its actions:

```json
{"actions": [...], "modifiers": [
  {"name": "distant_spell", "label": "Distant Spell (1 Sorcery Point)", "group": "Metamagic"},
  {"name": "quickened_spell", "label": "Quickened Spell (2 Sorcery Points)", "group": "Metamagic"}]}
```

`GET /api/v1/worlds/{world}/actions?with=distant_spell` lists the actions as they change them, and only those they fit: their labels, costs and inputs as changed, e.g. a target only the doubled range reaches. Each has them in its `inputs`, as `with`, a list of their names, and is taken, or has its inputs chosen, with them as it was listed:

```json
{"action": "fire_bolt", "inputs": {"source": {"kind": "entity", "value": 21}, "target": {"kind": "entity", "value": 9}, "with": {"kind": "list", "value": [{"kind": "value", "value": {"kind": "string", "value": "distant_spell"}}]}}}
```

* Modifiers of one `group` are one choice: two of a group list nothing, and are refused
* What the seat commands is not listed with modifiers
* The Timeline records the action with `with`, as any input

### Choose an action's inputs

An action may have several inputs, chosen in order (see Several inputs in docs/dsl/actions.md). It is listed once for each option of its first input, as above, and the rest are in `wants` with `"kind": "choose"`, e.g. `{"action": "mend", "inputs": {"source": {"kind": "entity", "value": 21}, "target": {"kind": "entity", "value": 4}}, "label": "Mend Bryn", "wants": {"resolve": {"kind": "choose"}}}`. An action whose first input chooses several, e.g. "up to two allies", is listed once, with every input in `wants`. An input with `"min": 0` may be left out of `inputs`, as an empty list, and one which has nothing to choose, such as Metamagic for a caster who knows none, is not in `wants` at all.

`POST /api/v1/worlds/{world}/actions/choices`, with `action` and the `inputs` chosen so far, says what comes next. It changes nothing.

```json
{"action": "mend", "inputs": {"source": {"kind": "entity", "value": 21}, "target": {"kind": "entity", "value": 4}}}
```

```json
{"label": "Mend Bryn", "next": {
  "name": "resolve", "kind": "choose", "label": "How much Resolve?",
  "options": [
    {"label": "1 Resolve, mending 3", "input": {"kind": "value", "value": {"kind": "number", "value": "1"}}},
    {"label": "2 Resolve, mending 6", "input": {"kind": "value", "value": {"kind": "number", "value": "2"}}},
    {"label": "3 Resolve, mending 9", "input": {"kind": "value", "value": {"kind": "number", "value": "3"}}}]}}
```

* `label` and `unavailable` are the action's as they stand. A requirement or cost which reads an input not yet chosen waits for it
* **`note`**, on an option, is a few words the game says beside it, from the input's `option_note`, e.g. `{"label": "Hssik", "input": 31, "note": "Neutral"}`. An action listed for an option of its first input has that option's, `{"action": "fire_bolt", ..., "label": "Fire Bolt at Hssik", "note": "Neutral"}`, and so does an option of a Prompt's input. It is left out where the game says nothing, so a client shows it beside the label, never in place of it
* **`ask`**, on an option, is a question the game puts before it is taken, from the input's `option_ask`, e.g. `"Hssik is not your enemy. Attack anyway?"`. An action listed for an option of its first input has that option's, and so does an option of a Prompt's input. It is left out where the game asks nothing. A client asks it in a box of its own, with a way to say no, and takes nothing if the answer is no (new in 1.264.0)
* **`in_sight`**, on an action, is `true` where the game keeps it in sight, as travel, which a client lists above the fold of what costs no part of the turn; it is left out otherwise (new in 1.341.0)
* **`housekeeping`**, on an action, is `true` where the game calls it housekeeping, as wielding or sharing out treasure, which a client may fold out of a fight's list; it is still offered, and left out otherwise (new in 1.264.0)
* `next` is the next input, or left out once everything is chosen. Its `kind` is `choose`, or `path`, `point` or `area`, which is chosen on the map as above. `options` is given for `choose`
* **Several**: an input with `count`, e.g. three darts, or `min` and `max`, e.g. one to two allies, takes a list of options' `input`s, `[7, 7, 9]`. With `repeat`, one can be given more than once. A list is recorded in the order of the options, whatever order it was given in
* **What to send back** is each option's `input`, as it is. An entity is its id, and anything else is `{"value": ...}`, so a number is never read as an entity
* `POST .../actions` takes the action with every input. Each is checked again, in order, against its options, then its count, then the requirements and costs. The first to fail refuses it, e.g. `"Choose 3 for darts, not 2."`, and the refusal is on the Timeline
* An action is listed unavailable when an input it can already work out has too few options, e.g. `"Nothing to choose for who"`
* `{"kind": "ready", ...}` holds an action with every input; one with an input chosen on the map still cannot be held

A character keeping up a sustained use (see Sustaining in docs/dsl/statuses.md) is offered `end_sustain` for each, e.g. `{"action": "end_sustain", "inputs": {"use": {"kind": "entity", "value": 14}}, "label": "Stop Concentrating: Blessed (2 targets)"}`. It costs nothing, and can be taken out of turn.

### Prompts

When a tick stops to ask the player something (e.g. whether to Duck), the outcome is `waiting`, and the world takes nothing else until it is answered.

`GET /api/v1/worlds/{world}/prompt`

```json
{"prompt": {"id": 53, "actor": 4, "reaction": "duck",
  "question": "Duck? Vorpal Bunny rolled 20 to bite.",
  "waiting": "Waiting for Uugh: Duck? Vorpal Bunny rolled 20 to bite."}}
```

With none waiting it is `{}`. Its words are as you may read them, with anything you cannot see named `Something`. If that is `actor`, it is left out and `reaction` is empty. The same goes for `prompt` in the summary, and a `waiting` outcome. A Prompt also says who answers it (new in 1.308.0): `seat`, the seat which plays or commands `actor`, if you can see them; `answers`, `"gm"` where the GM answers it (`actor` no seat plays or commands, a seat nobody holds, or `gm` true) or `"player"` where a seat's holder does, left out where it is not known; and `by`, the holder's name, where the server has one, as in `{"answers": "player", "seat": 4, "by": "Ann"}`. A client says "Your answer" or "Waiting for Wren's player, Ann" by them, and falls back on `waiting` where they are missing.

`POST /api/v1/worlds/{world}/prompt`, naming the Prompt by its `id`:

```json
{"prompt": 53, "yes": true}
```

```json
{"kind": "accepted", "tick": 8}
```

A Prompt may ask for a choice with a yes (see A choice in a reaction in docs/engine/rolls.md). It then has `inputs`, each given as the next input of an action is (see Several inputs), with `name`, `label`, `count`, `min`, `max`, `repeat`, and its `options`, each with the `input` to send back:

```json
{"prompt": {"id": 61, "actor": 4, "reaction": "divine_strike", "question": "Divine Strike on Goblin?",
  "waiting": "Waiting for Aldo: Divine Strike on Goblin?",
  "inputs": [{"name": "kind", "kind": "choose", "label": "Which damage?",
    "options": [{"label": "1d8 radiant", "input": {"kind": "value", "value": {"kind": "string", "value": "radiant"}}},
                {"label": "1d8 necrotic", "input": {"kind": "value", "value": {"kind": "string", "value": "necrotic"}}}]}]}}
```

A yes sends what it chooses in `inputs`, as an action's inputs are sent. A no needs none. A choice which does not fit is refused, as a game outcome, and the Prompt goes on waiting:

```json
{"prompt": 61, "yes": true, "inputs": {"kind": {"kind": "value", "value": {"kind": "string", "value": "radiant"}}}}
```

A player answering an ask with their own dice, or whose seat has own dice, is asked for each throw's faces by a Prompt whose `reaction` is `engine.dice`, with `dice`: each die it wants, in order, as `die`, e.g. `d20` or `d[omen]`, and `sides`, and for a declared die `faces`, what each face shows, a face being given by its place there, from 1 (see Real dice in docs/engine/randomness.md). It takes no yes. Answer with the faces, in the order of its dice, `{"prompt": 70, "faces": [14, 3]}`. Faces which do not fit, too many or too few, or one a die does not have, are `rejected`, and it goes on waiting. `{"prompt": 70, "generator": true}`, or a no, which is how the GM cancels it, rolls it, and the rest of the tick's throws, by the generator instead. A body with more than one of `yes`, `faces` and `generator` is `400`:

```json
{"prompt": {"id": 70, "actor": 4, "reaction": "engine.dice", "question": "Roll 2d20 for check",
  "waiting": "Waiting for Red: Roll 2d20 for check",
  "dice": [{"die": "d20", "sides": 20}, {"die": "d20", "sides": 20}]}}
```

With `{"kind": "accept_dice", "on": true}` among the GM's edits, the summary has `"accept_dice": true`, and a throw a player entered waits for the GM, at a Prompt whose `reaction` is `engine.accept_dice`, with `"gm": true`: "Waiting for the GM: Accept Red's 1d20 for soak: 17?". The GM answers it yes, to go on with those faces, or no, to have the throw made again. Anyone but the GM answering it is `403` (new in 1.87.0).

The answer may lead to another Prompt (`waiting` again). An answer naming a Prompt which is no longer waiting is refused, so a late answer never answers a later question:

```json
{"kind": "rejected", "reason": "Nothing is waiting for an answer."}
```

An answer sent with the GM's token is recorded as the GM's, e.g. "(GM answered yes for Uugh: duck)" in the Event Log.

### Looking at things

`GET /api/v1/worlds/{world}/nearby?name={words}`: what the player character could look at (itself, where it is, what is there, and what it carries) whose name matches the words, as the TTY's `look` finds it. Part of a name is enough; without `name`, everything nearby.

```json
{"entities": [{"id": 4, "name": "Tree branch", "whereabouts": "Cave"}]}
```

`GET /api/v1/worlds/{world}/look/{entity id}`: what looking at it shows, a view as in Views: the game system's view for that kind of entity, or else its name and description. The player can look only at what is nearby (`404` otherwise); the GM at anything.

### Event Log

`GET /api/v1/worlds/{world}/log`, and `?after={entry id}` for only what came after an entry, e.g. the `last_entry` a client last saw. `?limit={n}` (new in 1.200.0) gives the lines of only the first `n` entries after it, from 1 to 1,000, with `next`, the number to give as `after` for the page after it, while there is more; so a client reads a long log a page at a time, `after=0` first, until there is no `next`. Without `limit` it gives the lines of the newest 1,000 entries after `after`, with no `next`, so a client which knows no better reads the end of the log. A `limit` over 1,000 is 1,000, and `0` is `400`.

```json
{"last_entry": 71, "lines": [
  "Uugh wake up. Dark. Smell of old fire. Light come from outside.",
  "Uugh go to Outside. Bright! Grass. Sky big.",
  "Uugh pick up Stone.",
  "Uugh ready to throw!",
  "Uugh throw Stone at Rabbit: rolled 36, needed 40 or less (Throw 40, Stone 10, distance -10). Bonk!",
  "Uugh's throw went from 40 to 40.1.",
  "Rabbit's life went from 2 to 0.",
  "Rabbit is Bonked!",
  "Uugh eat tonight!"
]}
```

## Updates

`GET /api/v1/worlds/{world}/events` (player's or GM's token) sends Server Sent Events: a notice each time the world changes.

```
id: 71
event: change
data: {"tick":7,"last_entry":71,"changes":["time_request","time_answer","time","action","ended"]}
```

* A notice says what kinds of thing changed, in the order they first happened, not what the views now show. **Fetch the views you show again** when one comes. The kinds are `action`, `rejected`, `halted`, `error`, `prompt`, `answer`, `time_request`, `time_answer`, `time`, `restart`, `undo`, `command`, `ask`, `ended`, `turn`, `edit`, `scenario`, `layers`, `play`, `moved`, `map`, `drawing`, `discord`, `seat`, `assets`, `sound`, `safety` and `behind`, and for the GM alone `reminder` and `trigger`. **Ignore a kind you do not know**, as a newer server may send others, but **fetch the views again** for it, as it may be news. A notice with `changes: []` and a `last_entry` after the one you last read is news too: a player's catch-up, with what they saw move taken out, says nothing else
* `layers` means the world's Content Layers were changed in play (see House rules). `seat` means a seat was claimed or freed, or an offer to one was made, answered or sent back (new in 1.199.0), or an edit of a seated character was sent back (new in 1.200.0), which is not on the Timeline: it goes to everyone in the world, like `discord`, so a client must not drop a notice with only `seat` for having an old `last_entry`. Read `GET .../seats` again
* A player is not told `command` or `ask` for one the GM ran secretly (see Secret rolls in docs/engine/visibility.md). If it changed something, they are told `edit`, as the GM changed it
* `moved` means something stands somewhere new on a map with positions, and `map` that something came to or left one and has no position, or that the GM edited a map you know of. The notice then has `moved`, a list of what moved (see Maps). A stream says this only of what its viewer could see as it moved, on a map they know of. A notice of what was missed, after reconnecting or falling behind, gives a player no `moved`, as what they saw then is not known On a map with fog, `edit` still reaches a player, saying only that the GM changed something, and `map` does not
* `passing`, while a long stretch of time passes in parts, says how far it has got, `{"amount": 4800, "passed": 1200, "text": "2 hours of 8 hours"}`, in each notice, and a notice comes as each part is stored, about once a second, with `time` among its changes; the first notice without it says the stretch has passed (new in 1.224.0, see Time)
* The first notice says where the world is now, with no changes
* The event `id` is the notice's last Timeline entry. **Reconnecting** with `Last-Event-ID: <id>` (which browsers' `EventSource` sends by itself) or `?after=<id>` sends one notice of everything missed, or nothing if nothing was missed
* A stream begins with a comment, `: listening`, sent at once, which a client ignores, so its response starts and a proxy before it passes it on, and a client missing nothing knows it is listening, not at the first keep-alive 15 seconds on
* A client which falls more than 64 notices behind is sent one notice of everything it missed, and not the notices it fell behind with
* `behind` is in the notice of what was missed, after reconnecting or falling behind (new in 1.184.0). What is not on the Timeline, a ping, a drawing, a reminder cleared, a seat claimed, pictures and sounds changed, is not in it, so **read everything you show again**, whatever its `last_entry`. A stream which falls behind is sent it even if no entry was missed. A stream which reconnects having missed no entry is sent nothing, so a client reads again itself as it reconnects. `assets` and `sound` mean the world's pictures or sounds, or what its channels play, changed (see Pictures and sounds) It is sent too when the server could not read the Timeline to make the notice, which is logged as an error with the world: what it tells of is then only what the world holds. It is sent too, with what is private to the viewer left out of it (a move, a map edited, a ping or drawing), when the world did not answer in time to work out what that is, as when a burst of changes has many readers waiting on it: the stream is not ended for that, as the client would show the world as lost.
* Reading never sends a notice. A ping is the one notice which is not of a change (see Maps)

The token is checked again for each notice. Once it no longer opens the world, because a session ran out or the world's tokens were replaced, the stream ends rather than send the notice. Connect again as after any dropped stream: a session which ran out can be refreshed first, and `401` or `403` says the world is closed to you.

In a browser, `EventSource` cannot send an `Authorization` header, so a page uses `fetch` with a stream reader, or a small library which can.

### Your own notices

`GET /api/v1/me/events` (a session; new in 1.268.0) sends Server Sent Events about the user rather than a world, so a client hears of what happens outside any world it has open. A page holds one for all its windows (see The local model in docs/page/module.md).

```
event: notice
data: {"kind":"session_started","world":"temple","scenario": "The Cellar","session":12,"message":"Session 12 of The Cellar has started."}
```

* `kind` `offer_sent_back` (new in 1.277.0) is told to the player whose offer of a library character the GM sent back, as offers are not on the Timeline and a player with no seat follows nothing of the world: `world`, `name`, what its GM calls it, where it has a name, `scenario`, `character`, its id, and `message`, e.g. `Vale was sent back from The Cellar: Red needs a weapon for this one.`. It has no `session`
* `kind` is `session_started` or `session_ended`, told to every member of the world (GMs and players) **but the one whose request started or ended it**, who knows. `world` is its id, `name` (new in 1.276.0) what its GM calls it, where it has a name, `scenario` the scenario's name, `session` the session's number, and `message` what to tell the user, in words. A client ignores a `kind` it does not know, as more will come
* A stream begins with a comment, `: listening`, as a world's does, and has a keep-alive every 15 seconds. It has no `id` and cannot be resumed: what was missed while it was closed is not sent again. **Read `GET /api/v1/me` for what is now**, which says each world's `session`, as a client does when it starts
* It counts with a world's streams among those a user may have open, `--max-streams`, 20 by default: past them it is `429` as a world's is (see Limits for those signed in in docs/server/api-server.md). A server with no sign-in has no such stream, `404`; with no session, `401`
* The session is checked again for each notice, and every minute, and the stream ends once it no longer is one: it ran out, or the user signed out

## The GM's commands

All need the GM's token. The player's token gets `403`.

### Time

`GET /api/v1/worlds/{world}/time`

```json
{"gm": "manual", "time": {"now": 0, "text": "0 rounds"},
 "request": {"amount": 1, "text": "1 round", "reasons": ["Wake up", "Wait"],
             "asked_by": ["Uugh"]}}
```

With `gm = "manual"` in the scenario, actions ask for time, and it waits for the GM. Requests not yet answered combine into one, for the largest amount asked for: here Wake up and Wait each asked for a round. Players can go on acting meanwhile. `POST /api/v1/worlds/{world}/time` answers:

| Body | Does |
|---|---|
| `{"kind": "approve"}` | Passes the time asked for |
| `{"kind": "hold"}` | Refuses it; no time passes |
| `{"kind": "advance", "amount": 3}` | Passes 3 units, asked for or not, e.g. skipping ahead |

Each gives an outcome. Approving with nothing asked for is refused:

```json
{"kind": "rejected", "reason": "No time has been requested."}
```

**Limits on time at once** (see Time passing in docs/engine/time.md). Passing more than 100 units, by `approve` or `advance`, is not done until the GM has said they are sure. Without `"confirm": true` beside `kind` (and `amount`), the answer is `409`, nothing passes and nothing is answered, with `not_sure`, how much would pass in the game's unit, and the limit:

```json
{"error": "500 rounds would pass, which is more than the 100 rounds which pass at once without saying you are sure",
 "not_sure": {"amount": 500, "text": "500 rounds", "limit": 100}}
```

**A long stretch passes in parts** (new in 1.224.0, see Time passing in docs/engine/time.md). More than 100 units at once, outside an Encounter, by `approve`, `advance`, or an automatic GM answering an action or a command, is answered as it begins, with the outcome `passing`, and passes a part at a time. While it passes, `GET .../time` and the summary have `passing`, how far it has got, `{"amount": 4800, "passed": 1200, "text": "2 hours of 8 hours"}`, and so does each notice on the stream, sent as each part is stored, about once a second; once it has passed, `passing` is left out. Meanwhile a `GET` is answered at once, of the world at the end of a unit, and anything which changes the world waits, and is answered, once it has passed, as it would have been then. A stretch the server stops part way is stopped where it has got to, and the Timeline says so with a `halted` entry: "time stopped passing after 2 hours of 8 hours, as the world closed; the GM can pass the rest".

A request with `"long": true`, which content asked for at length on purpose, such as a rest, is not asked about: `approve` passes it whatever its size, up to 1,000,000 units. A client asks the GM, and sends the same body again with `"confirm": true`. More than 10,000 units, which is not a long request, is never passed, sure or not, and is the outcome `rejected` with its reason, e.g. "10001 rounds is more than can pass at once, which is at most 10000 rounds; pass it in parts". A request for time made by a rule or an action's `takes` of more than 10,000 is an error where it is made.

### Cancel a Prompt

`DELETE /api/v1/worlds/{world}/prompt?prompt={prompt}` answers no for the player, recorded as the GM's answer.

### Start the next chapter

A world can go on with another scenario of its game system (see Chapters in docs/engine/worlds.md). Everything here is for the GM, or the world's creator.

* `GET /api/v1/worlds/{world}/scenarios` lists the scenarios which can follow, as List content does, each with `content_notes` also as `notes`, marked as the world's Safety marks them: `[{"text": "the dark", "meets": "line"}]`, where one meets a line or veil of the world (`notes` new in 1.190.0)
* `POST /api/v1/worlds/{world}/chapters/check` with `{"scenario": "next_morning"}` says what starting it would do, and changes nothing. The next scenario is loaded with the world's Content Layers under its scenario, which go on, and with `"over": ["id", ...]`, those over it to keep; `layers_kept` and `layers_dropped` name each of the world's layers by what becomes of it (new in 1.138.0, see Content Layers in docs/dsl/content-layers.md)
* `POST /api/v1/worlds/{world}/chapters`, with the same body, starts it. `409` if it cannot start, saying why, and `422` if the scenario does not load with this world's game system. A seat the scenario does not have is freed
* **Which ending it follows** (new in 1.279.0, see Endings in docs/dsl/scenarios.md): the report has `reached`, the ending the last chapter ended with, `{"name": "red_wins", "label": "Red wins"}`, left out if it ended with none or has not ended; `endings`, those the GM may choose the new chapter to follow instead, the old scenario's in its order, then any more the new one `follows`, each `{"name", "label"}`, a key only the new one names labelled by its key; and `follows`, the key of the ending it follows, which the new scenario reads as `previous_ending()`. Starting follows `reached`, unless the body has `"follows": {"ending": "a_draw"}`, or `{"ending": null}` for none; an ending which is not one of `endings` is `409`, saying which it can follow. The Timeline's `ChapterStarted` has `follows`, and `reached` where the last chapter reached one
* `POST /api/v1/worlds/{world}/chapters/current/begin` runs the scenario's rules on `engine.chapter_started`, when they wait for the GM. It gives an outcome, `rejected` if nothing is waiting

```json
{"chapter": 2, "scenario": "next_morning",
 "carried": ["cave", "outside", "uugh", "stone", "burrow"], "new": ["second_rabbit"],
 "unmentioned": ["branch", "shell", "rabbit"],
 "names": {"second_rabbit": "Other Rabbit", "uugh": "Uugh"},
 "added": [], "dropped": [], "moved": ["Uugh moves to Cave"], "seats_gone": [],
 "grids": [], "events_dropped": [], "definitions_kept": [], "statuses_ended": [],
 "gone": ["rule rabbit_bonked", "rule rabbit_ran_away"], "turns_end": false,
 "event_waits": false, "problems": []}
```

`names` gives what each key of `carried`, `new` and `unmentioned` is called, where that is not the key, for a page to show in place of it (new in 1.193.0). If `problems` has anything in it, the chapter cannot start. `event_waits` says its start will wait for the GM. Once started, `event_ran` is how that start went, if it ran at once, as an outcome.

A creator who is a player, of a world with an automatic GM, is told no secrets (see A world with an automatic GM in docs/server/roles.md): their report has `"withheld": true`, and leaves empty everything it would say of the world's entities, values and definitions, keeping `chapter`, `scenario`, `seats_gone`, `turns_end`, `event_waits` and `event_ran`, and `reached` and `follows`, as the table was told how it ended, but not `endings`. `problems` only counts them: "The scenario cannot start here: 2 things do not fit with the world, which only a GM is told." (new in 1.81.0)

### House rules

A world's Content Layers (see Content Layers in docs/dsl/content-layers.md, new in 1.138.0), for the GM, or the world's creator:

* `GET /api/v1/worlds/{world}/layers`: `layers`, the world's, under the scenario then over it, each `{"id", "name", "version", "description", "over", "folder", "hash"}`; `patched`, what each patch did, `{"layer", "patch", "target", "did", "key", "was", "now"}`, for the GM alone; `added`, what the layers add rather than patch, each `{"layer", "name"}`, e.g. `{"layer": "House Rules", "name": "Big bone"}`, for the GM alone (new in 1.142.0); and `available`, the server's layers on its game system, for any scenario or this one, as List content gives them, and the GM's own
* `POST /api/v1/worlds/{world}/layers/check` with `{"under": ["house_rules"], "over": []}` says what changing them would do, as a chapter's check does, and changes nothing. `changed` lists each value still as the definitions gave it which follows the new ones, e.g. "Stone's BONK goes from 1 to 2"; a value play has changed stays as it is
* `PUT /api/v1/worlds/{world}/layers`, with the same body, changes them, as one step: the scenario stays, nothing moves, and time and turns go on. `409` if it cannot, saying why; a layer the server has not is `404`, and one which does not load is `422`. A status the new definitions lack ends, `StatusEnd` `Layers`, and the Timeline records `LayersChanged`. Undo goes back no further
* `characters` in both answers (new in 1.352.0) lists each seated character made by choices which the new rules reach, `[{"character": "red", "name": "Sable", "lines": ["The house rules add Gith: you may choose it under Languages. You have all 2 it allows, so taking it gives up another."], "steps": ["languages"]}]`: an option a step now offers, how many it now allows, a step it never answered, and a choice it made which the rules no longer allow, in words. Nothing a character chose is taken: it keeps it until its player changes the step (see Editing a character in play), which then asks about each. `changed` also lists a value worked out from its choices, such as `Hob's HP_MAX goes from 12 to 14` where a class's Hit Die changed, if play has not changed it

### Restart

`POST /api/v1/worlds/{world}/restart` starts the scenario again, and gives the new summary, as the person asking sees it. The Timeline is kept. A world with a seed replays the same rolls for the same choices.

### Commands

A game system's commands are what it offers the GM to run on a selection (see Commands in docs/dsl/commands.md). `GET /api/v1/worlds/{world}/commands` lists them, with what each asks for:

```json
{"commands": [{"command": "deal_damage", "label": "Deal damage", "on": "fighter",
               "params": [{"name": "amount", "label": "How much", "kind": "number"}]}]}
```

A parameter whose `options` or `default` read `self` (new in 1.331.0) says `"reads_self": true`, and is offered nothing until the command is asked about those it is for, with `?on={ids}` or `?for={id}`: its `options` are then what holds for every one of them, its `default` the one they all give (none if they differ), and `each` lists, in entity order, `[{"entity": 4, "options": [...], "default": ...}]`, what each is offered. Running the command on several skips one a value is not among the options of, with its `reason`, as a failed requirement does.

A choice whose `default` works out as `null` (new in 1.345.0) has no `default` and says `"blank": true`: show nothing chosen, and ask for it before it is sent, as Pipsqueak's Strike... does for its Target where no foe is in the place. For several, it is so where it is for any of them.

`?on={ids}` (new in 1.285.0), by id or key, separated by commas, works out each command's `note` for each of those it is for, in entity order, `notes`, `[{"entity": 4, "text": "2d10 Hit Point Dice to spend"}]`, left out where a command has none; a command's `help` (its text) and `party_at` (where it comes first among those for the party, see Commands in docs/dsl/commands.md) are always given when it has them. `?for={entity id}` lists only the commands, and asks, for that entity, by its type, for a client's buttons on one chosen; one which is not there is `404` (new in 1.148.0). `?party=true` lists only those which run on every character in a seat, none where no seat is played, for the whole party at once; and a command the game offers for the whole party (`party = true`, see Commands in docs/dsl/commands.md) has `"party": true`, left out otherwise (new in 1.213.0). `?fight=true` lists only those offered on a creature in a fight (`fight = true`), each with `"fight": true`, and `fits`, an object of each command's name to the ids of those taking part in the encounter it is for, none outside one (new in 1.264.0). A command the game runs on one entity alone (`one = true`) has `"one": true`, left out otherwise, and `POST` of it `on` more than one entity of its type is refused, "Reaction is run on one mouse, which the GM names, and 3 are chosen." (new in 1.329.0). A command with a `when` (see Commands in docs/dsl/commands.md) is listed for an entity only where it holds, in `?for=` and `fits`, and in `?party=true` while it holds of any seated character, and `?party=true` gives `fits` too, the ids of the seated characters it is offered on (new in 1.304.0). `kind` is `number`, `text`, `bool`, `point`, `entity`, `definition` or `list`, and `default` and `options` are values in the form they are stored in (see Game state). A `definition` with no `options` in the content is offered the game's definitions of its type as `options`, with `labels`, what each is called, in the same order; one with `options` in the content, worked out in the world as the GM is asked (see Commands in docs/dsl/commands.md), has `labels` for those options (new in 1.302.0); `labels` is left out otherwise (new in 1.101.0). `POST /api/v1/worlds/{world}/commands` runs one:

```json
{"command": "deal_damage", "on": [4, "ghoul"], "values": {"amount": {"kind": "number", "value": "8"}}}
```

It gives an outcome, with `left_out`, the ids of those chosen it is not for, and `skipped`, those its requirement skipped, each with its `reason` as the GM reads it, e.g. `"skipped": [{"entity": 4, "reason": "Brannoc has 3 gp."}]`, as a skipped one is still `accepted` (new in 1.149.0), and `said`, every line the command's tick said, such as "Wren gets 50 gp." and "Brannoc gets 50 gp." for two (new in 1.175.0). A value which is missing, of the wrong type or not among the `options`, is `rejected`, saying why, and nothing runs. A notice of it has the kind `command`.

`"secret": true` runs it secretly (see Secret rolls in docs/engine/visibility.md): what it works out, its rolls, values and messages, is the GM's alone, and no player is offered a reaction to its rolls. What it changes is seen as ever.

### Asks

An ask is what the GM asks of a character, such as a Perception check, which its player answers (see Asks in docs/dsl/asks.md). `GET .../commands` lists them beside the commands, in `asks`, with `params` as a command's, and `secret`, whether the GM's Secret box starts ticked:

```json
{"commands": [...], "asks": [{"ask": "check", "label": "Ability check", "on": "creature", "secret": false,
  "params": [{"name": "dc", "label": "DC", "kind": "number", "default": {"kind": "number", "value": "12"}}]}]}
```

`POST /api/v1/worlds/{world}/asks` asks, with `on` and `values` as a command has, and gives an outcome with `left_out`:

```json
{"ask": "check", "on": ["red", "sable"], "values": {"dc": {"kind": "number", "value": "15"}}}
```

Each a seat plays waits for its player; one nobody plays, or which the rules play, is answered by the rules at once, with the first options. `secret` says whether it is asked secretly, and is the ask's own `secret` if not given. Asked secretly, nobody is asked: each is answered at once, with the choices the GM gives in `inputs`, by entity id or key, or else the first options. `inputs` on an ask asked openly is `400`, as the player chooses:

```json
{"ask": "spot", "on": ["red"], "secret": true, "inputs": {"red": {"with": {"kind": "value", "value": {"kind": "string", "value": "Ears"}}}}}
```

`POST .../asks/choices`, the GM's, gives one entity's next input as the GM chooses its inputs for a secret ask, before asking, as `.../asks/{ask}/choices` gives a player's. It takes `ask`, `entity`, by id or key, the `values` the GM gives, and the `inputs` chosen so far, and gives `next` or `refused`. It changes nothing. `refused` with nothing chosen says the ask is not for it, or a value does not fit:

```json
{"ask": "spot", "entity": "red", "values": {}, "inputs": {}}
```

`GET /api/v1/worlds/{world}/asks`, for the GM or a player, gives the open asks the asker may answer: a player's, those of what their seat plays or commands, and the GM's, every one. Each has `id`, to answer it by, `ask`, `entity`, `question`, and `next`, its first input with its options, given as the next input of an action is (see Several inputs), or left out. The GM's, of an ask with `together`, also have `together`, `{"answered": 1, "of": 3}`: how many of those still part of the asking have answered, the rules' answers among them, and one withdrawn not counted:

```json
{"open": [{"id": 41, "asked": 40, "ask": "check", "entity": 4, "question": "Perception check",
  "next": {"name": "with", "kind": "choose", "label": "With what?", "options": [...]}}]}
```

An open ask's `id` is the number of the Timeline entry which opened it, and `asked` that of the entry which asked it, as the asker is told those numbers, so a player's numbers leave out what is secret.

The summary's `asks` says how many there are, and a notice of `ask` says one was asked, answered or withdrawn.

* `POST .../asks/{ask}/choices`, with `{"inputs": {...}}`, what is chosen so far, gives `next`, the input to choose next, left out once all are, or `refused`, saying why what is chosen does not fit. It changes nothing
* `POST .../asks/{ask}/answer` answers it, with `{"inputs": {...}, "dice": "generator"}`, and gives an outcome. A player answers only their own, `403` for another's; the GM answers anyone's, recorded as the GM's for them. An answer which does not fit is `rejected`, and it stays open. `404` if it is not open, such as one answered already
* `"dice": "own"` answers with the player's own dice: each throw of their rolls stops the world at a Prompt for its faces, so the outcome is `waiting` (see Prompts). `"generator"`, the computer's dice, is the default
* `DELETE .../asks/{ask}` withdraws it, the GM's alone. Once nobody is left to answer, the ask's `together` runs

#### Asks a player may ask for

An ask which says `players_may_ask` (see Asks a player may ask for in docs/dsl/asks.md) may be asked of the GM by a player, who chooses only the params it names; its offer in `GET .../commands` has `players_may_ask`, the names, left out where there are none.

* `GET /api/v1/worlds/{world}/asks/requests`, for the GM or a player, gives `offers`, the asks a player may ask for, each with `ask`, `label`, `on` and `params`, only those the player chooses, as a command's (see above); and `requests`, those waiting: every one for the GM, and a player's own, each with `id`, the Timeline entry which names it, `ask`, `label`, `entity`, `text`, what it asks for in words, `Check (Insight)`, `values`, what the player chose, `note`, and `yours`, true where the asker's own character is the one to be asked
* `POST .../asks/requests`, with `{"ask": "check", "values": {"skill": {"kind": "string", "value": "Insight"}}, "note": "to read Hssik"}` and `on`, an entity by id or key, which is the player's own character if left out, asks the GM, and gives an outcome. A value the ask does not let a player choose, one which does not fit, a requirement of the ask which fails, a request the GM has already, a note of more than 300 characters, a Prompt waiting and an ended scenario are each `rejected`, with why; `403` for another's character; `400` for a seat which plays nothing and gave no `on`. An automatic GM approves it at once, so the character's own open ask follows it
* `POST .../asks/requests/{request}/approve`, the GM's, with `{"values": {...}}`, the params the GM gives over the player's, asks the character, as `POST .../asks` does, and gives an outcome. `404` if it is not waiting
* `POST .../asks/requests/{request}/refuse`, the GM's, with `{"reason": "Not now."}`, at most 300 characters, refuses it; the player reads the reason in their Event Log

A notice of `ask` says a request was made or answered. The summary's `ask_requests` says how many the asker may read.

#### The GM's own asks

The GM may ask a player for a die, or a roll on a random table, which no game declares: a fate die, `1d12`, read as the GM likes (see The GM's own asks in docs/engine/gm.md). `POST /api/v1/worlds/{world}/asks/gm`, the GM's, asks each of `on`, by id or key, for `what`: `{"kind": "dice", "dice": "1d12"}`, any dice the game can roll, its declared dice too, e.g. `4d[fate]`, `{"kind": "table", "table": "fate"}`, one of the random tables of `GET .../tables`, or `{"kind": "card", "deck": 7, "container": "deck"}`, one of the decks of `GET .../decks`, a card drawn from its top onto the discard it declares. `reason`, at most 300 characters, is what the player reads, and `seen` who sees what came of it: `everyone`, the default, `player`, the player asked and the GM, or `gm`, the GM alone, asked secretly, so nobody is asked and each is answered at once. It gives an outcome; one which cannot be asked for, such as dice the game cannot roll, is `rejected`:

```json
{"on": ["red"], "what": {"kind": "dice", "dice": "1d12"}, "reason": "Fate: how does the ferryman take you?", "seen": "player"}
```

Its open asks are as any ask's, `ask` `engine.roll`, `engine.table` or `engine.draw`, with the reason as `question`, no `next`, as there is nothing to choose, and `what`, what is asked for, e.g. `"Roll 1d12"`, `"Roll on Fate"` or `"Draw a card from Madame Zora's fortune deck"`, and for a card `"draws": true`. They are answered as any ask is, with `"dice": "own"` for the player's own die; a card takes no dice.

`GET /api/v1/worlds/{world}/decks`, the GM's, lists the decks a card may be asked from, in entity order: every ordered container which declares its `discard` (see Decks in docs/dsl/containers.md), with `entity`, `container`, `label`, what it is called, and how many `cards` it and its discard hold, `discarded`:

```json
{"decks": [{"entity": 7, "container": "deck", "label": "Madame Zora's fortune deck", "cards": 21, "discarded": 1}]}
```

`GET /api/v1/worlds/{world}/asks/lately`, for the GM or a player, lists the answers to the GM's own asks lately, newest first, at most 20, or `limit`, leaving out what was undone: every one for the GM, and for a player those whose outcome they may see. Each has `entry`, the answer's entry, `entity` and `who`, by name as the asker may read it, `what` as it was asked, `asked`, the dice or the table's label, `reason`, `seen`, `by` (`Player`, `Gm` or `Rules`), `total`, on a table `said`, how the row is said, and of a card `card`, the card drawn, with its `id`, `name`, `description` and `image`, its definition's picture of `GET /art/{system}/{file}`, whoever may see the card itself, `line`, the Event Log's line, `tick` and `time`, when it was answered, in milliseconds since the Unix epoch:

```json
{"lately": [{"entry": 52, "entity": 4, "who": "Red", "what": {"kind": "table", "table": "fate"}, "asked": "Fate",
  "reason": "Fate: how does the ferryman take you?", "seen": "everyone", "by": "Player", "total": "7",
  "said": "An omen, neither good nor bad", "line": "Red rolls on Fate: 7. An omen, neither good nor bad.", "tick": 9, "time": 1793392006000}]}
```

### Layout

Each member keeps a layout of the page's windows in the world (see Where a layout is kept in docs/page/gm-screen.md): the signed-in user's own, or, for a world's token, its role's. It is the page's, not the game's: off the Timeline, not undone, kept through a restart or a chapter, and read by nobody else. New in 1.67.0.

`GET /api/v1/worlds/{world}/layout` gives the asker's, or left out:

```json
{"layout": {"windows": [
  {"columns": [["world"], ["map"], ["party", "time", "chosen", "log"]], "map": 3},
  {"columns": [["turns", "log"]]}
]}}
```

`PUT` the same with `{"windows": [...]}` keeps it in place of the last. The first window is the page the world is opened in, and each has its panels in `columns`, left to right, the map it shows, if it shows one, and `as`, the character a table display sees as. The panels are `map`, `turns`, `party`, `world`, `chosen`, `log`, `time`, `people` and `timeline`; a panel which is none of them, an empty column, or a layout of more than 4096 bytes is refused with `400`.

### Discord

A world's Discord channels (see Discord in docs/server/api-server.md): the players' channel and the GMs' channel, posted to by webhook, and the voice channel, known by its link.

`GET /api/v1/worlds/{world}/discord`, for the GM, says what is linked, and never a webhook's address:

```json
{"players": {"server": "111", "channel": "1234", "name": "Charming Table", "link": "https://discord.com/channels/111/1234",
             "posted_to": 142, "waiting": 0},
 "gms": {"server": "111", "channel": "5678", "name": "Charming GM", "link": "https://discord.com/channels/111/5678",
         "posted_to": 142, "waiting": 0},
 "voice": {"link": "https://discord.com/channels/111/222"}}
```

* `server` and `channel` are Discord's ids, as text, as they are too large for JSON numbers. `name` is the webhook's own, which the group chose in Discord. A channel not linked is left out
* `posted_to` is the last Timeline entry posted. `waiting` is how many lines wait while Discord cannot be reached, counted as you ask, and `since` when they began to, in milliseconds. `problem` says what is wrong, e.g. "Discord no longer knows the players' webhook. Make another and paste it here."
* `lost` is `true` when the channel is linked but its webhook could not be read, as after a restore which did not bring the server's key (see Discord in docs/server/api-server.md), and is left out otherwise. Nothing is posted to it, and `problem` says "Its webhook could not be read: the server's key is new, as after a restore. Link it again." `PUT` the webhook again to link it; the lines recorded meanwhile are posted
* `unavailable` says why nothing is posted on this server, if nothing is: it was started with `--discord off`, or built without Discord
* A player is given `{"unavailable": ..., "players": {"link": ...}, "voice": {"link": ...}}`: the players' channel's link and the voice channel's, and nothing of the GMs' channel, not even whether there is one

`PUT /api/v1/worlds/{world}/discord/players` or `.../gms`, with `{"webhook": "https://discord.com/api/webhooks/1234567890/AbC..."}`, links it, and `DELETE` unlinks it; posting there stops at once. `PUT .../discord/voice` with `{"link": "https://discord.com/channels/111/222"}` links the voice channel. Each answers as `GET` does.

* The GMs' channel is linked by the GM alone, as it tells every secret. The players' channel and the voice channel, also by the keeper of a world with an automatic GM
* `400` for an address which is not a Discord webhook's, which is refused before anything is asked of Discord; for a webhook Discord does not know: "Discord does not know that webhook. It may have been deleted; make another and paste it here."; and for one posting where the other text channel posts: "That webhook posts to the players' channel. The GMs' channel must be another, or the players would see every secret."
* `502` when Discord could not be reached to ask about the webhook, and `409` when this server posts nothing (see `unavailable`)
* Posting starts from the entry after the one the channel was linked at, and a world's past is not posted. A webhook replaced by another of the same channel carries on from where the old one got to
* A change is a notice of `discord`, to everyone, but of the GMs' channel to the GM alone. A problem posting starting or ending is a notice of `discord` to the GM alone. Neither adds to the Timeline, so a client must not drop a notice with only `discord` for having an old `last_entry`

### Safety tools

The table's safety tools (see Safety tools in docs/server/api-server.md): a world's lines and veils, the scenario's content notes beside them, and the X-card and Pause, which the GM hears with no name. None of it is on the Timeline.

`GET /api/v1/worlds/{world}/safety`, for anyone in the world:

```json
{"items": [{"id": 2, "kind": "line", "text": "spiders", "yours": true},
           {"id": 1, "kind": "veil", "text": "torture", "by": "Ann"}],
 "notes": [{"text": "giant spiders", "meets": "line"}, {"text": "drowning"}],
 "signals": [{"kind": "x-card", "count": 2, "first": 1793392006000, "last": 1793392051000}]}
```

* `items` are the lines, then the veils, each in the order they were added. A line is never in the game; a veil happens off screen. `yours` is there for one the one asking added under their name, which they may take away. Nobody is told who added one but the GM, as `by`, their name, and only if they did not add it anonymously
* `notes` are the world's scenario's content notes, each with `meets`, `line` or `veil`, where one says the other, whatever its case: "giant spiders" meets the line "spiders"; a line before a veil
* `age` says who the world is for, where a least age bears on it (new in 1.251.0; see Age in MVP62.md): `counts`, the highest, which the page says, "This world is for 16 and older."; `world`, its GM's, or else its scenario's, with `set` where the GM set it; `scenario`, its scenario's `min_age`; `server`, the server's, which its operator set (see Safety and privacy); and `discord`, `13`, where the world is linked to Discord, whose terms hold everyone who uses it. Left out where none does: `{"counts": 18, "world": 18, "set": true, "scenario": 16, "server": 13}`
* `signals` are the X-card and Pause tapped and not yet seen: how many times, and when first and last, in milliseconds. Never who. For the GM, or, in a world with an automatic GM, for everyone in it, where `"automatic": true` says so too (new in 1.190.0); for a player of a world with a GM, left out

`POST /api/v1/worlds/{world}/safety/items`, for anyone in the world, with `{"kind": "line", "text": "spiders", "anonymous": false}`, adds one; `kind` is `line` or `veil`. `anonymous` keeps no name with it, so not even the GM is told who, and only the GM can take it away. One added with a world's token names nobody, so is anonymous whatever it says. `DELETE .../safety/items/{item}` takes one away: the GM, any; anyone else, one which is `yours`. Each answers as `GET` does.

* `400` for text which is empty, over 200 characters, or already a line or veil of the world, whatever its case, and for a world with 100 already. `403` for taking away one which is not `yours`
* A change is a notice of `safety`, to everyone. It does not add to the Timeline, so a client must not drop a notice with only `safety` for having an old `last_entry`

`POST /api/v1/worlds/{world}/safety/signals`, for anyone in the world, with `{"kind": "x-card"}` or `{"kind": "pause"}`, answers `{"heard": "x-card"}`, and the GM is told at once, by a notice of `safety` to the GM alone; nothing of who sent it is kept. In a world with an automatic GM (`gm = "auto"` now, see A world with an automatic GM in docs/server/roles.md) nobody is there to hear it, so the notice goes to everyone, and anyone may read the signals, with no name (new in 1.190.0). If the world has a GMs' Discord channel linked, "Someone at {world} tapped the X-card." (or "asked to pause") is posted there, once, never to the players' channel. `DELETE .../safety/signals` says they have been seen, and forgets them, and answers as `GET` does: for the GM, and in a world with an automatic GM for anyone in it, as there is no one else to clear them; `403` for a player of a world with a GM. Signals are kept in the world's `<id>.safety.json` until seen, so a server which restarts after a tap still tells the GM (new in 1.190.0), and never in an archive or a backup.

`PUT /api/v1/worlds/{world}/safety/age`, for the GM, with `{"min_age": 18}`, sets the world's least age, and `{}` gives it back to its scenario's (new in 1.251.0). It answers as `GET` does, and everyone is told by a notice of `safety`. `400` for an age outside 1 to 99, or below the server's: "This server is for 16 and older, so its worlds are too.". It is kept with the lines and veils, so a restart and a chapter keep it, and a world restored from a backup has its scenario's again.

### Agreements

A table's agreements, kept word for word, each signed by members with a key of theirs, and each player's signature countersigned by the GM (see Agreements recorded and signed in MVP62.md). They are kept in the users' store, so a server without sign-in has none and answers `404`. None of it is on the Timeline, and none of it touches the lines and veils, so what is anonymous stays anonymous.

**Keys.** A key is made in the user's browser, ECDSA on P-256, as WebCrypto makes it, and its private half never leaves the browser. The server keeps the public half alone, and checks every signature against it.

* `GET /api/v1/keys`, for the one signed in, lists their keys, oldest first, removed ones too: `{"keys": [{"id": "9f2c...", "label": "Laptop", "added": 1795370000000, "removed": 1795380000000}]}`. The public half is not sent back
* `POST /api/v1/keys`, with `{"label": "Laptop", "public_key": {"kty": "EC", "crv": "P-256", "x": "...", "y": "..."}}`, the public half as a JSON Web Key, `x` and `y` 32 bytes each in base64url, answers the key as listed. `400` for a key which is not P-256, or not a point on its curve, a label empty or over 100 characters, or a user with 20 keys not removed, or who has added 100 in all (a key removed is kept, to check what it signed, and counts)
* `DELETE /api/v1/keys/{key}` removes one, and answers as `GET`: it signs no more, and what it signed stays signed. `404` for a key which is not theirs, or is removed already

**Agreements.** `GET /api/v1/worlds/{world}/agreements`, for anyone in the world, and told as much of who signed as welcome/players.md says (see below):

```json
{"agreements": [{"id": "a41e...", "title": "Our table agreement", "text": "We agree, as a table, that: ...",
                 "sha256": "5d0b...", "added": 1795370000000, "added_by": "Gail",
                 "signatures": [{"id": "c7d1...", "by": "Pip", "yours": true, "signed": 1795370100000,
                                 "key": "9f2c...", "public_key": {"kty": "EC", "crv": "P-256", "x": "...", "y": "..."}, "statement": "{\"agreement\":\"a41e...\",...}", "signature": "MEUC...",
                                 "countersigned": {"id": "e3b0...", "by": "Gail", "signed": 1795370200000, "key": "...", "statement": "...", "signature": "..."}}],
                 "unsigned": ["Bea"], "signed_count": 2, "member_count": 3, "removed_signers": 1, "you": "signed"}],
 "disclaimer": "This is a record for your table, ...", "signing": "...", "example": "We agree, as a table, that: ..."}
```

* Each agreement, oldest first, with `retired` where it is: kept with its signatures and signed no more, with no `unsigned` or `you`
* **Who signed is for whoever looks after the world alone**: its GM, and the user who made it. A player, and one who sends a world's token, which names nobody, are given each agreement's words, `signed_count` of its `member_count`, and, for a signed-in player, `you` and their own signature (with `yours`, and the GM's countersignature of it, which has `id`, `by` and `signed` but not the GM's `statement`, `signature` or `key`, as the statement names the GM by their id at the identity provider): never another member's signature, name or statement, nor `unsigned`. `signed_count` counts the members who signed, not the GM's countersignatures
* `signatures` are the members' own, each with the GM's `countersigned` where there is one; `by` is the signer's name, or for the GM where they gave none their email, or "someone who has left this world"; `yours` where it is the asker's. `statement`, `signature` and `key` are as they were signed, and `public_key` is that key's public half, removed or not, so anyone can check them again
* `unsigned`, for whoever looks after the world, names the world's members who have not signed it. `removed_signers` counts signers since removed from the server, whose signatures went with them
* `you` is `signed` or `unsigned`, for one signed in, so a client asks them once
* `disclaimer` is said wherever agreements are offered, and `signing` as one signs; `example`, for the GM, is Charming's example to start from

`POST .../agreements`, for the GM, with `{"title": "Our table agreement", "text": "..."}`, adds one, and answers as `GET`. Its words never change. `400` for a title over 100 characters or a text over 20,000, either empty or not plain text, or a world with 50 agreements. `DELETE .../agreements/{agreement}`, for the GM, retires one, and answers as `GET`; `404` for one retired already.

**Signing.** A signed-in member signs in two steps; a world's token names nobody, and is refused with `403`:

1. `POST .../agreements/{agreement}/statement`, with `{}`, or for the GM's countersignature `{"countersigns": "<the signature's id>"}`, answers `{"statement": "..."}`: what they agree to, as JSON with its keys in order and no spaces, e.g. `{"agreement":"a41e...","by":"pip","sha256":"5d0b...","signed_at":1795370100000,"world":"crypt"}`, and with `"countersigns"` after `"by"` for a countersignature
2. `POST .../agreements/{agreement}/signatures`, with `{"statement": "...", "signature": "...", "key": "9f2c..."}`, the statement byte for byte and its ECDSA signature with SHA-256, `r` then `s`, 64 bytes in base64url, as WebCrypto's `sign` gives it, answers as `GET`

* `400` for a statement not as it was given, not the signer's, not of this agreement's words, made more than ten minutes before or after, a key not theirs or removed, a signature which is not that key's of that statement, or a retired agreement. `403` for a countersignature from one who is not the GM, `400` for one of the GM's own signature. `404` for a signature to countersign the agreement does not have, or which was taken away as it was countersigned, as its signer was removed (new in 1.259.0). `409` for an agreement they have signed already, or a signature countersigned already; the page reads that `409` as done where the agreement now shows it signed, as after an answer lost
* A change is a notice of `safety`, to everyone

### Undo

The GM puts the world back as it was before one of the last 20 ticks (see Undo in docs/engine/gm.md). `GET /api/v1/worlds/{world}/undo` lists what can be undone, newest first:

```json
{"last_entry": 71, "undo": [{"tick": 43, "what": "Throw, by Uugh"}, {"tick": 42, "what": "an edit by the GM"}, {"tick": 41, "what": "time passing"}]}
```

`POST /api/v1/worlds/{world}/undo` with `{"to": 42}` undoes tick 42 and every tick after it, and gives an outcome. With `"expect": 71` too, the `last_entry` the list was read at (new in 1.182.0), it is `409` if the world has moved since, saying so, and undoes nothing, so a list drawn before another acted cannot undo what it did not show. Without `expect` it undoes as it did. The random generator goes back too, so the same action again rolls the same. Undo goes no further back than a restart or the start of a chapter, and an undo cannot itself be undone: a tick it undid is `rejected`. Nothing leaves the Timeline: an `Undone` entry names the ticks, and the entries, it undid, and the Event Log says "(The GM undid Throw, by Uugh.)". A notice of an undo has the kind `undo`.

### Deciding a roll

The GM turns the latest roll's outcome into the one they choose (see Deciding a roll in docs/engine/gm.md). `GET /api/v1/worlds/{world}/rolls/{entry}/decide`, `entry` the roll's Timeline entry, says whether it can be, new in 1.267.0:

```json
{"can": true, "grades": []}
{"can": true, "grades": [{"grade": "miss", "label": "Miss", "succeeds": false}, {"grade": "hit", "label": "Hit", "succeeds": true}]}
{"can": false, "why": "A later roll has been made. Only the latest roll can be decided; ...", "grades": []}
```

`grades` is empty for a roll which only succeeds or fails. `POST` the same path with `{"succeeded": true}`, or `{"grade": "hit"}` for a graded roll, undoes the roll's tick and every tick after it, records `RollDecided`, takes the action, command or answer again, and gives an outcome; a roll which cannot be decided is `rejected` with why, and nothing is undone. The GM's alone. The Timeline's entry for the decision is `RollDecided`, with the roll's name, `succeeded` and `grade`, its `target` the roller.

### Explain

`GET /api/v1/worlds/{world}/entities/{id or key}/explain/{attribute}`, for anyone who can see the value, says how it has its value now (see Explain in docs/engine/explain.md):

```json
{"entity": 7, "attribute": "GUARD", "label": "Guard", "value": "17", "short": "How hard you are to hit.",
 "start": {"kind": "derived", "value": "15", "formula": "10 + self.LUCK + default(self.charm.WARD, 0)",
           "reads": [{"entity": 7, "name": "Hero", "attribute": "LUCK", "label": "Luck", "value": "2", "explains": true},
                     {"hidden": true}]},
 "parts": [{"label": "Braced", "status": "braced", "instance": 31, "by": "2", "stacking": "cover", "counted": true},
           {"label": "Ducking", "status": "ducking", "instance": 32, "by": "1", "stacking": "cover", "counted": false,
            "why": "only the highest bonus and the worst penalty count"}]}
```

* `start.kind` is `derived`, with its `reads`, in the order they were read, and `terms` if its formula is a sum: `[{"by": "14", "reads": [...]}, {"by": "2", "reads": [...]}]`, each what it adds, below zero if it takes away, and what it read, which add up to `start.value` (see A sum in docs/engine/explain.md), left out for a viewer who may not see any term's read; or, with no terms, `pick`, `"largest"` or `"smallest"`, and `picks`, each value a `max` or `min` chose among, as terms are, the one equal to `start.value` being the one taken (see The largest or smallest of several in docs/engine/explain.md); `stored`, with its `latest` change; `form`, a status's form, with its `label`; or `kept`, what the engine keeps, e.g. a slot
* A read the asker may not see is `{"hidden": true}`. `formula` is there only for the GM, and only if they may see all it reads; a player is told the parts, never the formula. `explains` says a read can be asked about in turn
* `parts` are each status's bonus and `final` (`"final": true`), with the amount always, and what the status is only if the asker is told of it: otherwise its `label` is "something you cannot see". One a definition's `grant` gives has `given_by`, the item's name, and `given_as`, the grant's `label`, if it has one, e.g. `"given_by": "Ring of the Everbright Warder", "given_as": "While attuned: Wisdom 20, +2 AC"`
* For the GM, `note` lists what the formula names and was not read, `not_read`, and what was read and it does not name, `not_named`
* `set_by` is the house rule which gave the value: a patch of a Content Layer, or of the scenario, wrote what it started from, and nothing has changed it since, or wrote its formula. `{"layer": "House Rules", "patch": "harder_stones", "was": "1"}`: the layer's name, none for the scenario's own patch, the patch, and what the game wrote before it, if the patch set a value (see Content Layers in docs/dsl/content-layers.md). A value a layer added, such as a homebrew item's, has the layer and no `patch`: `{"layer": "House Rules"}` (new in 1.142.0)
* A change is `{"entry": 41, "from": "7", "to": "4", "time": 3, "cause": "Bonk, by Uugh"}`. `.../explain/{attribute}/history?before={entry}` gives up to 20 before that entry, newest first, with `more` if there are earlier ones
* Something the asker cannot see, or no such attribute, is `404`

### Timeline

`GET /api/v1/worlds/{world}/timeline?after={entry id}&limit={n}`: the full record of everything which happened, in pages of up to 1000 entries (100 unless `limit` says). `next` is where the next page starts, or left out at the end.

```json
{
  "entries": [
    {"actor": "engine", "id": 1, "kind": "lifecycle", "what": "world_created", "pass": 0, "sequence": 0, "text": "#1 t0.p0.0 lifecycle world created by engine", "tick": 0, "time": 0},
    {"actor": "engine", "id": 2, "kind": "seed", "seed": "0", "pass": 0, "sequence": 0, "text": "#2 t0.p0.0 seed random seed 0 by engine", "tick": 0, "time": 0},
    {"actor": "user", "id": 3, "kind": "action", "action": "wake_up", "inputs": {}, "pass": 1, "sequence": 1, "target": 3, "text": "#3 t1.p1.1 action wake_up [Uugh] by user", "tick": 1, "time": 0}
  ],
  "next": 3
}
```

An entry's `kind` says what it is, in snake_case, e.g. `"roll"` or `"attribute_changed"`, and its fields are beside it, with the entry's own: `id`, `tick`, `pass`, `sequence`, `time`, `actor`, and `cause` and `target` where it has them. No kind has a field of those names. Every enum within an entry is tagged by `kind` too (see Tags), e.g. a turn's `"what": {"kind": "order", "slots": [17]}`, a message's segment `{"kind": "text", "value": "Uugh "}`, and the edit an `edited` entry asked for `{"kind": "set", "entity": 4, "attribute": "LIF", "value": {"kind": "number", "value": "1"}}`, as a GM's edit is sent; an enum whose variants are only names is its name, e.g. a status's end `"expired"`, or who answered `"player"`. Values and inputs are in the API's form (see Values and inputs), and the random generator's state is text: a `seed`'s `seed`, and a `roll`'s and a `shuffled`'s `rng_before` and `rng_after`. An entry the server cannot write is `500`, saying which, rather than left out.

An event, a rule run and a roll have `origin`, the `id` of the entry of the act they were done for, e.g. `{"kind": "event", "event": "provoked", "args": [], "origin": 21, ...}`, or none where no act was behind them, such as Game Time passing (see Origins in docs/dsl/rules.md). As the Timeline is the GM's, no player is sent it.

Each entry also has `words`, the entry as the table says it, e.g. `"Ettin: Hit Points 31 to 22"`, with the game's labels in place of its keys, or `"quiet": true` and no `words` if it changes nothing the table would name (a value worked out, a condition read, a call, a rule run, an event sent, a seed, an attribute set to what it was); the page folds the quiet ones, and shows them on asking (new in 1.266.0). It also has `text`, the entry in the program's words, as the TTY's `timeline` shows it, e.g. `"#3 t1.p1.1 action wake_up [Uugh] by user"`, with `(for #12 Imp's poison)` after its cause where its causes do not lead to its act (see Entries in docs/engine/timeline.md), and `"secret": true` if no player is told of it: a trigger firing, a secret edit, or what an ask or command the GM ran secretly worked out (see Secret rolls in docs/engine/visibility.md). The Timeline is stored in its own form, which is not this, and does not change with it. Players read views.

### Dice and their chances

For the GM alone: a player is `403`. Chances are counted exactly by the server, as `charming-rpg dice` counts them, and kept by the pool and its dice's faces, so a pool is counted once (see The dice pool builder in MVP44.md). Nothing here changes the world or is on the Timeline.

`GET /api/v1/worlds/{world}/dice` gives the world's game system, and the dice and symbols it declares, for a pool builder's buttons, but a die with `tray = false`, which only the rules throw (see Declared dice in docs/dsl/dice.md, new in 1.114.0):

```json
{"system": "dicey", "dice": [{"name": "omen", "label": "Omen die", "faces": [{"value": 1, "symbols": ["skull"]}, {"value": 2}, {"value": 3}, {"value": 4}, {"value": 5}, {"value": 6}]}], "symbols": [{"name": "skull", "label": "Skull"}]}
```

`GET /api/v1/worlds/{world}/chances?dice=2d100kl1` gives a pool's chances, and with `&less=success,failure`, the chance of each count of one symbol less another:

```json
{"notation": "2d100kl1", "ways": "10000", "exact": true, "counted_in": 1, "explosions": 10, "numbered": true,
 "fixed": "0", "least": "1", "most": "100",
 "average": {"numerator": "6767", "denominator": "200", "shown": "33.84"},
 "bar_width": 1,
 "bars": [{"from": 1, "to": 1, "label": "1",
           "chance": {"ways": "199", "maybe": "0", "exact": true, "shown": "1.99%", "low": 199, "high": 199},
           "at_least": {"...": "..."}, "at_most": {"...": "..."}}],
 "symbols": []}
```

* Every number of ways is text, as it can be very large. `low` and `high` are the chance in hundredths of a percent, rounded, for drawing; they differ when it is a range
* `bars` are a chart of the totals: one a total, or, beyond 120 totals, bins of whole totals of `bar_width`, each `label` its range, e.g. `"100-182"`. `at_least` is the chance of at least the bar's least, and `at_most` of at most its most
* A chance which may take in ways beyond what was counted is a range, `exact` false, `shown` e.g. `"between 0.00% and 0.01%"`: when a die explodes further than is followed, `beyond` is the chance of that; and when there are too many results to count one total at a time, `counted_in` is the width of the bins they were counted in
* `symbols` gives, for each symbol the dice show, in the game's order, the chance of each count and of at least it; `less` the same for one less the other, given when the dice show either. A symbol the game does not declare is `400`
* `400` for notation which is not dice, or `less` which is not two symbols; `422` for a pool which names a die the game has not, or cannot be counted, saying why, e.g. "`6d10kh3!` keeps the highest or lowest and explodes, which is not counted yet; no chance is given rather than a guess"

`GET /api/v1/worlds/{world}/timeline/{entry}/chances` gives the chances of the roll at that entry, of the dice it threw: its own and those added to it, a `-` before those which subtract, with `fixed`, what numbers beside them add, moving each total shown. What changed it after it was thrown, a reroll or a result replaced, is not in it. It has the roll's `name`, and `thrown`, its total and the chance of at least and at most it, e.g. `{"total": "17", "at_least": {"shown": "45.00%", "...": "..."}, "at_most": {"...": "..."}}`. `404` for an entry which is not a roll, or a roll which threw no dice.

### What an item gives

`GET /api/v1/worlds/{world}/entities/{id or key}/gives`, for anyone who can see it, lists what its definition's `grant` blocks give, in the order written, as the asker may know them (see What a definition gives in docs/dsl/abilities.md):

```json
{"gives": [
  {"name": "ward", "kind": "status", "gives": "everbright_ward", "gives_label": "Everbright ward",
   "label": "While attuned: Wisdom 20, +2 AC", "holds": true},
  {"name": "radiance", "kind": "ability", "gives": "everbright_radiance", "gives_label": "Everbright radiance",
   "label": "From 12th level, attuned: Radiance", "holds": false, "hidden": true}
]}
```

* `label` is the grant's, or what it gives; `holds` says whether it gives it now
* The GM is told every grant, a hidden one with `"hidden": true`, and `"shown": true` once its player has been told. A player is told those not hidden, and a hidden one once it has been given, or revealed with `{"kind": "reveal", "entity": "ring", "grant": "radiance"}` on `.../edits`
* Something the asker cannot see is `404`; something with no grants, `{"gives": []}`

### Entity state

`GET /api/v1/worlds/{world}/entities/{id or key}`, e.g. `uugh`:

```json
{"id": 3, "key": "uugh", "entity_type": "character", "name": "Uugh",
 "location": {"parent": 2},
 "attributes": {"AWAKE": {"kind": "bool", "value": true}, "LIF": {"kind": "number", "value": "5"}, "THROW": {"kind": "number", "value": "40.1"}, "...": "..."},
 "kinds": {"AWAKE": "bool", "LIF": "number", "THROW": "number", "...": "..."},
 "effects": [], "sustaining": [], "can_have": [{"status": "sheep", "label": "Sheep"}]}
```

`definition` is the definition it was made from, as `iron_sword`, left out for one made from its type alone (new in 1.191.0). `description` (new in 1.276.0) is its own text as it reads now, e.g. an item's, left out where it has none. Stored attributes, in the form they are stored in (a few are shown), and `kinds`, what each is declared to hold, so a client offers the GM only a value which fits: `number`, `text`, `bool`, `entity`, `definition`, `point`, `region`, `status` or `list` (new in 1.166.0), and `labels`, the label of each the game labels, e.g. `{"FORCE_DC": "Force DC"}`, for a client to name it by (new in 1.171.0). A value which does not fit is refused, saying what it is. An item whose definition has `grant` blocks has `gives` too, as in What an item gives. A definition is `{"Block": {"kind": "definition", "name": "sprint"}}`, and is set in the same form. Derived attributes are in views. These are what is underneath any status: `effects` lists the instances on it, each as in a view with `stored`, what it holds for itself, `sustaining` the uses it keeps up, as in a view, and `can_have` lists the statuses the game has for this entity, `{"status": "sheep", "label": "Sheep"}`, which the GM can start, with `"condition": true` for those the game marks as conditions, to list first (new in 1.65.0). Instances are not in the list of entities. `end_sustain` among edits names a use by any of its instances, and ends them all, setting nothing off.

## Maps

A map with positions is a square grid, a hex grid, or open ground measured in the game's units. A map with `grid` of `none` is a place as it has always been, and has no positions. A point is an object, with `x` and `y` as text, as a game's values are (see Numbers): `{"x": "3", "y": "4"}`. It may gain fields, such as a height, so ignore those you do not know. On a hex map `x` and `y` are axial `q` and `r`, in which `r` can be below 0. A request sends a point the same way, and a pair, `["3", "4"]`, as points were before 1.152.0, is `400`, saying where, in an action's `inputs` too. Nothing here is on the Timeline, or sends a notice, but a ping.

**What you are sent is what you may know.** Everything below is worked out from one thing, the map as you know it, so a route never goes round something you cannot see, a distance to it is `404` just as for something which is not there, and an area leaves it out. While a Prompt waits part way through a walk, a walker is shown as far as it has got.

### List the maps

`GET /api/v1/worlds/{world}/maps`: the maps you know of. The GM knows all of them. A player knows the one their character is on, and any their `play` view shows.

```json
{"maps": [{"id": 1, "name": "Field", "grid": "square", "here": true, "at": {"x": "2", "y": "4"}}]}
```

`here` says your character is on it, and `at` where it stands, or left out.

### Read a map

`GET /api/v1/worlds/{world}/maps/{map}`: the map as you may see it, or `404` for one you do not know of. The GM can give `?as={character}`, by id or key, to see it as that character's player does.

```json
{
  "id": 1, "name": "Field", "version": 0,
  "grid": {"kind": "square", "columns": 16, "rows": 8, "scale": "5"},
  "unit": "foot", "units": "feet", "fog": "off", "diagonals": [1, 2],
  "walls": [{"id": 1, "points": [{"x": "6", "y": "0"}, {"x": "6", "y": "3"}], "stops": ["move", "senses"]}],
  "barriers": [{"id": 9, "name": "Cell door", "points": [{"x": "6", "y": "3"}, {"x": "7", "y": "3"}], "stops": ["move", "senses"], "locked": true, "hidden": false}],
  "terrain": [{"name": "mud", "label": "Mud", "color": "#6b5a3a", "cells": [{"x": "3", "y": "3"}]}],
  "regions": [{"name": "crypt", "label": "The crypt", "cells": [{"x": "5", "y": "5"}], "visible": true}],
  "zones": [{"label": "Moonbeam", "color": "#c9d6f2", "cells": [{"x": "7", "y": "3"}, {"x": "8", "y": "3"}], "terrain": ["difficult"], "stops": ["senses"]}],
  "tokens": [{
    "id": 4, "name": "Uugh", "label": "Uu", "color": "#b5482c", "kind": "character",
    "size": "1", "height": "30", "at": {"x": "2", "y": "4"}, "facing": "0", "cells": [{"x": "2", "y": "4"}],
    "yours": true, "hidden": false,
    "bars": [{"name": "life", "value": "5", "max": "5"}],
    "badges": [{"name": "raised", "text": "2"}],
    "blocks": {}, "crowds": {}
  }],
  "tray": [{"id": 7, "name": "Stone", "label": "St", "kind": "scenery", "place": "map"}],
  "errors": []
}
```

* `grid` has a `kind`. `hex` has `columns`, `rows`, `scale` and `orientation`, `flat` or `pointy`. `measured` has `width`, `height` and `step`. `none` has nothing else, and no tokens
* `larger` (new in 1.332.0) is the game's larger units of distance, smallest first, each `{"name": "mile", "units": "miles", "of": 5280}`, `of` a whole number of the unit below it; it is left out where the game declares none. A client says a whole distance in them, the two largest which are not nought, "1 mile and 20 feet", and one with a fraction in `unit` or `units` alone
* On a hex map a wall has `edges`, each the cell and its side, from 0 to 5, `{"cell": {"x": "3", "y": "4"}, "side": 2}`, in place of `points`
* `barriers` are things a rule can open, such as doors: entities drawn as a line, each with what it stops now, which is empty for one which is open, and `locked`, true for one whose type's `barrier` has a `locked` which says so (left out otherwise, and never for an open one the game does not lock), for the page to mark with a lock (new in 1.173.0). A remembered barrier is as it was when last seen. They are no `tokens`. One you cannot see is not sent, and is met as a walk meets anything unseen
* `kind` of a token is `character`, for a seat, `mob`, for anything else which can act, or `scenery`. A `scenery` token of a kind some slot or container of the game holds, such as an item lying there to be picked up, has `"carriable": true` (new in 1.171.0), and a client draws it as an item, not a creature. `label` is up to two letters. `color` is `#rrggbb`, or left out if its `token` gives none. `down` is `true` for one whose `token` says it is down, e.g. dead, and is missing otherwise (see The `token` block in docs/dsl/maps.md, new in 1.80.0)
* `cells` are the cells it covers. On a measured map, that is where it stands, and `size` is how many units across it is
* `hidden` says a player with no character could not see it, so only the GM is ever sent one which is `true`
* `tray` is for the GM: what is on this map with no position (`place` of `map`), and what is on the Off Map (`off_map`). It is empty for anyone else. One which is a barrier, such as a door, has `"barrier": true`, as it is placed as a line, not a token
* `facing` of a token is whole degrees clockwise from north, as a number. The `place` edit takes it as text, `"90"`
* `errors` says why part of a token could not be worked out, as in a view
* `terrain` and `regions` give `cells`, or `area` on a measured map. A region only the GM may know of is left out for anyone else
* `sites` are the places on the map which lead to other maps (see Sites), each with `name`, `at`, `icon`, `label` and `note`, left out when it has none: `{"name": "millford", "at": {"x": "4", "y": "3"}, "icon": "town", "label": "Millford"}`. A player is sent only those visible and found; the GM all, each with `to`, the id of the map it leads to, `found`, as the scenario or the GM says, `known`, whether any of the players know of it now, by sight or as found, and `visible`. `way_out` is the name of the map coming out leads to, for its Come out, and left out for a map no site leads to (new in 1.240.0); with it, `way_out_at`, the cells a player's character must stand on to come out, the map's entries which are ways out onto that map (see Sites in docs/dsl/maps.md; since 1.306.0), left out for a map with none (new in 1.241.0)
* `tilesets`, `base`, `wall_look` and `grounds` say how the map is drawn (see Tile sets), each left out when it has none: `grounds` as terrain, `{"name": "cobbles", "cells": [{"x": "3", "y": "4"}]}`, only the cells you know; `look` on a wall, and `ground` on terrain, likewise
* `zones` are areas which go where something goes, such as a spell's beam or an aura (see Zones in docs/dsl/maps.md): those you are shown, with the `cells` of each you know, and the `terrain` and `stops` they give those cells, which `reach` and routes read. A zone with no `color` is drawn in the page's own. It is left out where empty
* `stops` of a token says what it stops through its cells, if anything
* `commanded` on a token says the viewer's seat commands it, so the player may walk it, by its own actions which ask for a path, on its turn. It is left out when false
* `blocks` and `crowds` say, for the character you play, whether it cannot enter this token's cells, and whether it cannot stop on them. The server works them out, as they can read what you may not see, and you are told only yes or no, for what you can see

### Tile sets

`GET /api/v1/tilesets`, with no sign-in, as a theme's files need none: every tile set the server has (see Tile sets in docs/dsl/maps.md), each ground lowest first, with the address of each picture, relative to the page, and an `ETag`, so one which has not changed is `304`. Each address ends with a stamp of the picture's bytes, `?v=` and the first 16 hex digits of their SHA-256, so it names that picture alone; `small` is a ground's pictures' small copies, 256 pixels a side, in the same order, where each has one, for where a picture is drawn small.

```json
{"tilesets": [{
  "name": "buildings", "label": "Buildings", "licence": "CC0-1.0", "credit": "Made for Charming with MOSS Image",
  "grounds": [{"name": "cobbles", "label": "Cobbles", "images": ["api/v1/tilesets/buildings/cobbles.webp?v=3f9c0a1b2c3d4e5f", "api/v1/tilesets/buildings/cobbles_2.webp?v=8e7d6c5b4a392817"], "small": ["api/v1/tilesets/buildings/small/cobbles.webp?v=0f1e2d3c4b5a6978", "api/v1/tilesets/buildings/small/cobbles_2.webp?v=1a2b3c4d5e6f7081"], "span": 3, "turn": false, "color": "#817d73"}],
  "walls": [{"name": "stone", "label": "stone", "image": "api/v1/tilesets/buildings/stone_wall.webp?v=5d4c3b2a19087f6e", "width": "0.25", "span": 2}]
}]}
```

`GET /api/v1/tilesets/{set}/{file}` is a picture a set names, with an `ETag`, and `GET /api/v1/tilesets/{set}/small/{file}` its small copy; any other file is `404`. Asked for by its current stamp, `?v=<stamp>`, a picture is sent to be kept for good (`Cache-Control: public, max-age=31536000, immutable`), as that address never holds anything else; with no stamp, or an old one, it is the picture as it is now, checked each time (`no-cache`). `span` is how many cells one picture covers, `width` the fraction of a cell a wall is drawn across. A set the server cannot read is `500`, with why, as for content.

### Where something can go

`GET /api/v1/worlds/{world}/maps/{map}/reach?entity={entity}&action={action}`, for the character's player or the GM: every cell it can reach by an action which asks for a path, so a client draws routes with no further calls.

```json
{"entity": 4, "action": "walk", "start": {"x": "2", "y": "4"}, "limit": "30", "cells": [
  {"at": {"x": "2", "y": "4"}, "cost": "0", "steps": 0, "can_stop": true},
  {"at": {"x": "3", "y": "4"}, "cost": "5", "steps": 1, "previous": {"x": "2", "y": "4"}, "can_stop": true}
]}
```

* The route to a cell is its `route`, if it has one, or else found by following `previous` back to `start`. `route` is there only where that would give another route, as can happen with a pattern of diagonals, and leaves out where it starts
* `can_stop` is `false` for a cell a walk can pass through but not end on
* `entity` may be something the seat commands, as the mover; `reach` and the other previews work it out for that entity
* A measured map has no cells to give. `step` is the length of a step, and a route is the corners the player chooses, up to `limit`

Take the action with the route, as in Take an action, without its start. A walk can still stop on what the mover did not know of.

### Measure

`GET /api/v1/worlds/{world}/maps/{map}/measure?from=3,4&to=7`: the distance by the game's rules. Each of `from` and `to` is a point, or the id of something you can see standing on the map. `&via=5,4;5,6` adds corners on the way, at most 32 (more is `400`): each leg is measured alone, and the answer is their sum.

```json
{"distance": "15", "text": "15 feet"}
```

### What an area covers

`POST /api/v1/worlds/{world}/maps/{map}/area`, for the character's player or the GM. It changes nothing.

```json
{"entity": 4, "action": "fireball", "at": {"x": "3", "y": "4"}}
```

`inputs`, the inputs chosen before the area, as `POST .../actions` is given them, may be added, `{"entity": 4, "action": "cast_confusion", "at": {"x": "3", "y": "4"}, "inputs": {"source": 12, "level": 5}}`: an area's `shape`, `range` and `ask` may read them (see Inputs from a client in docs/dsl/actions.md), so Confusion's Sphere is as big as the slot says. Inputs which will not do, or do not fit, give `refused`, with nothing covered.

```json
{"cells": [{"x": "3", "y": "4"}], "entities": [{"id": 7, "name": "Rabbit"}]}
```

`refused` says why that point cannot be chosen, with `cells` and `entities` empty. `entities` are what you can see in it. `ask` is a question the game puts before the area is taken, from the input's `ask` (see Inputs from a client in docs/dsl/actions.md) and what you can see in it, e.g. "Mira and Brannoc are in the blast. Cast anyway?". A client asks it in a box of its own, with a way to say no, before it takes the action; it is left out where the game asks nothing. Only the server works it out: the module's answer (below) has none, so a client takes it from the server as the area is chosen.

### Where an action can be aimed

`GET /api/v1/worlds/{world}/maps/{map}/choices?entity={entity}&action={action}`, for the character's player or the GM: every cell an action asking for a point or an area can be aimed at, so a client can light them. `&inputs=` takes the inputs chosen before it, as JSON, as `area` does, which an area's size or range, or a point's `from`, `range` and `where`, may read; where they will not do, no cell is given. Of an action asking for more than one place, such as a wall's start and end, the cells are those of the first not among `inputs`. On a measured map these are the cells of its hidden lattice, and other points can be chosen too.

```json
{"cells": [{"x": "3", "y": "4"}, {"x": "4", "y": "4"}]}
```

### Working it out in the client

The answers above can also be worked out with no calls, by `GET /maps.wasm`, which is what the page does. It runs the server's own code on the answer to Read a map, and on the `plan` in `wants`:

```json
{"action": "walk", "inputs": {}, "label": "Walk", "wants": {"route": {
  "kind": "path",
  "plan": {"wants": {"Path": {"limit": "...", "cost": "..."}}, "values": {"MOVE": {"kind": "number", "value": "30"}}}
}}}
```

A `plan` holds an action's expressions and the values they read. An action whose expressions read something the character's player may not see, or the world beyond the map, has no `plan`, and `"server": true` in its place, and a client asks the calls above, which give only the result.

### Pings

`POST /api/v1/worlds/{world}/maps/{map}/pings`, for anyone who knows of the map, flashes a point for everyone else who does. `{"at": {"x": "3", "y": "4"}}`. With `"view": true`, for the GM alone, it also moves their view there. With `"gm": true`, for the GM alone, only the GM's own windows are told, in whatever browser, and the notice's `ping` has `"gm": true`, left out otherwise: the page's Show on map asks the windows with a map so (new in 1.347.0). You can send 2 a second, and more is `429`. Each seat counts its own, though players may share a token. It is not on the Timeline, and changes nothing.

It arrives as a notice with `ping`, and no `changes`, so its `id` is not new, and there is nothing to read again:

```json
{"tick": 9, "last_entry": 80, "changes": [], "ping": {"map": 1, "at": {"x": "3", "y": "4"}, "view": false}}
```

### Sites

A site is a place on a map which leads to another map, such as a town on a region's map (see Sites in docs/dsl/maps.md). A player is told of one once it is found, and never where it leads before they go in.

`POST /api/v1/worlds/{world}/maps/{map}/sites/{site}/enter` goes in: a player's character, which must stand on the site's cell, with each character in a seat on that cell; or, for the GM, `{"character": 4}`, with everyone on its cell, or with no character, everyone on the site. They stand at an `entry` of the map it leads to from this one, or in the tray if there is none. `POST /api/v1/worlds/{world}/maps/{map}/leave` comes out of `map` onto the site's cell: a player's character, which must stand on an `entry` of the map (anywhere on a map with no positions), with those in seats on its cell; or the GM's `{"character": 4}`, from anywhere. Each is one tick, a `site entered` or `site left` entry, and answered as an action is; a refusal is `rejected`, with why, such as `"Bryn is not standing on Millford, so cannot go in."` (new in 1.240.0).

### Free move

Where free move is on, a player can move their own character with no action. `free_move` in the World summary says whether it is on, and `set_by` what said so: `gm`, `scenario` or `system`, in that order. A map may say otherwise for itself, where the GM has not set it: `maps` is the ids of those which do (`{"6": false}`), and it is the answer for the map shown where it has one. The GM sets it with `{"kind": "free_move", "on": true}`, and `"on": null` goes back to what the scenario or game system says.

`POST /api/v1/worlds/{world}/maps/{map}/free-move`, for the character's player: `{"entity": 4, "at": {"x": "3", "y": "4"}}`, which answers with an outcome, as an action does. It is `409` where free move is off, `403` for anyone else, and the GM uses `place`. It takes no action and costs nothing, ignores walls and turns, and sets nothing off. It is refused while a Prompt waits, and where the token would not be on what you know of the map.

With `"check": true` it moves nothing, and says what the rules would have said, from what you know, so a client can warn first. `refused` says why it could not be made at all.

```json
{"warnings": ["That is 40 feet, and Uugh has 30 left."]}
```

### Reminders

Notes for the GM alone, which change nothing in the game. A free move the rules would not have allowed leaves one, with what it broke, worked out from all there is. A notice has the kind `reminder`, for the GM alone.

`GET /api/v1/worlds/{world}/reminders`, for the GM, gives those waiting, oldest first.

```json
{"reminders": [{"id": 31, "entity": 4, "map": 1, "at": {"x": "9", "y": "7"}, "tick": 6, "note": "Red made a free move to (9, 7). That is 55 feet, and Red has 40 left."}]}
```

`POST /api/v1/worlds/{world}/reminders/{reminder}` with `{"kind": "done"}` clears it, for every GM. That is not on the Timeline.

A reminder a rule's `remind` left (see `remind` in docs/dsl/effects.md) may offer a command, `command`: `{"name": "reaction", "label": "Roll a reaction", "on": [4]}`, run as any command is, `POST /api/v1/worlds/{world}/commands` with `{"command": "reaction", "on": [4]}` (new in 1.343.0); it is left out where the note offers none. A reminder has `title`, e.g. "Red reached the well.", `when`, e.g. "Round 4", if the game has time, and `trigger`, if a trigger left it. `{"kind": "again"}` clears it and sets that trigger back. Clearing one is a notice of `reminder` to GMs, with no new Timeline entry, so a client must not drop a notice with only that for having an old `last_entry`.

### Triggers

For the GM alone. `GET /api/v1/worlds/{world}/maps/{map}/triggers`:

```json
{"triggers": [{"id": 1, "name": "note_1", "label": "the well", "on": "enter", "place": "(5, 5)",
  "cells": [{"x": "5", "y": "5"}], "pin": {"x": "5", "y": "5"}, "who": "Any character", "repeat": "once",
  "note": "The ghost asks for Boris", "stop": false, "enabled": true, "spent": false, "written": false,
  "chosen": {"who": {"kind": "seats"}}},
 {"id": 2, "name": "note_2", "label": "The pit", "on": "enter", "place": "region pit",
  "cells": [{"x": "5", "y": "4"}, {"x": "5", "y": "5"}], "pin": {"x": "5", "y": "5"}, "who": "Any creature", "repeat": "once",
  "stop": false, "enabled": true, "spent": false, "written": false,
  "does": "A trap: A pit opens (DEX, DC 15, 2d6, bludgeoning, prone)",
  "chosen": {"who": {"kind": "entity_type", "entity_type": "creature"}, "does": {"kind": "event", "event": "trap_sprung", "args": {
    "name": {"kind": "string", "value": "A pit opens"}, "ability": {"kind": "string", "value": "DEX"}, "dc": {"kind": "number", "value": "15"},
    "dice": {"kind": "string", "value": "2d6"}, "kind": {"kind": "string", "value": "bludgeoning"}, "prone": {"kind": "bool", "value": true}}}}}],
 "zone_triggers": [{"carrier": 7, "name": "trap.spring", "label": "The tilting flagstone", "on": "enter",
  "cells": [{"x": "7", "y": "8"}], "stop": false, "does": "A trap"}],
 "offers": {
  "events": [{"name": "trap_sprung", "label": "A trap", "params": [
    {"name": "name", "label": "What it is", "kind": "text"},
    {"name": "ability", "label": "Save", "kind": "text", "default": {"kind": "string", "value": "DEX"},
     "options": [{"kind": "string", "value": "STR"}, {"kind": "string", "value": "DEX"}, "..."]}, "..."]}],
  "kinds": [{"entity_type": "character", "label": "Any character"}, {"entity_type": "creature", "label": "Any creature"}],
  "places": [{"id": 3, "name": "a fifth edition scenario"}],
  "encounters": [{"name": "far_hall", "label": "The far hall"}],
  "recipes": ["A trap", "A locked door"]}}
```

* `who` is who sets it off, as Add a trigger says it: `"Any character"`, those in seats; `"Any creature"`, anyone of a type; the one it is for, by name; or `"Written by hand: "` and the condition as the text has it, one written in the text (`"Written"` alone before 1.239.0; new in 1.115.0; before, `"any character"` and `"by a condition"`)
* `does` is what it does beside its note and stop, in words, from the game's own labels: an event by its `label`, its first line of text, then its other values, defaults and all, a number after its label and a tick box by its name; `"Moves them to The fen"`; `"Starts an encounter: The far hall"`; an event the game does not offer by its name, `"Sends hurt"`; or `"As its text says"` for effects written in the text. It is left out when it does nothing more (new in 1.115.0)
* `written` says it does more than Add a trigger can say, so it can be switched on and off, and its note, stop and label changed. One which is not has `chosen`, its choices as an `add` takes them, for Edit: `who` and, if it does something, `does` (new in 1.115.0). A trigger written in a scenario which Add a trigger could have made has them too
* `offers` is what Add a trigger offers (new in 1.115.0): `events`, those the game gives a `label` (see Events a GM may send in docs/dsl/events.md), each with its `name`, `label` and `params`, asked for as a command's are (see Commands), with `kind`, `default` and `options` worked out in the world as it is now; `kinds`, for Who, each entity type of something standing on one of the world's maps with a position of its own, not one held by it, and each type it extends, in the game's order, `"Any "` and its name; `anyone`, the one type at the top of them, which covers every creature there whatever side (new in 1.236.0; left out if there are two tops); `places`, for Move them to, each entity which holds a map and which the scenario names, by `id` and `name`, as a place made in play has no key for a scenario to name; and `encounters`, the scenario's prepared encounters, each with `name` and `label`; and `endings`, its endings in the same form (new in 1.312.0)

```json
{"kind": "trigger", "map": 1, "add": {"cells": [{"x": "5", "y": "5"}], "on": "enter", "who": {"kind": "seats"}, "remind": "The ghost asks for Boris", "stop": false, "label": "the well"}}
{"kind": "trigger", "map": 1, "add": {"region": "crypt", "on": "leave", "remind": "..."}}
{"kind": "trigger", "map": 1, "add": {"around": 7, "range": "15", "on": "enter", "who": {"kind": "entity", "entity": 4}, "remind": "The guard calls out"}}
{"kind": "trigger", "map": 1, "add": {"on": "action", "action": "pick_up", "target": 9, "remind": "The cave shakes"}}
{"kind": "trigger", "map": 1, "add": {"on": "sees", "target": 9, "remind": "They have seen it"}}
{"kind": "trigger", "map": 1, "add": {"region": "pit", "on": "enter", "who": {"kind": "entity_type", "entity_type": "creature"}, "label": "The pit",
  "does": {"kind": "event", "event": "trap_sprung", "args": {"name": {"kind": "string", "value": "A pit opens"}, "prone": {"kind": "bool", "value": true}}}}}
{"kind": "trigger", "map": 1, "add": {"region": "steps", "on": "stop", "who": {"kind": "entity_type", "entity_type": "creature"}, "repeat": "each", "does": {"kind": "move", "to": 12}}}
{"kind": "trigger", "map": 1, "add": {"region": "far_wall", "on": "enter", "does": {"kind": "encounter", "encounter": "far_hall"}}}
{"kind": "trigger", "map": 1, "id": 3, "set": {"enabled": false, "remind": "...", "stop": true, "label": "..."}}
{"kind": "trigger", "map": 1, "id": 3, "set": {"who": {"kind": "seats"}, "on": "leave", "repeat": "each"}}
{"kind": "trigger", "map": 1, "id": 3, "set": {"does": {"kind": "nothing"}, "remind": "..."}}
{"kind": "trigger", "map": 1, "id": 3, "rearm": true}
{"kind": "trigger", "map": 1, "id": 3, "remove": true}
```

* `who` is `{"kind": "seats"}`, those in seats, the default; `{"kind": "entity", "entity": 4}`, an entity, by its id or key; or `{"kind": "entity_type", "entity_type": "creature"}`, anyone of that type or of a type extending it (new in 1.115.0; tagged by `kind` from 1.158.0)
* `on` is `"enter"`, `"leave"`, `"stop"`, `"step"`, `"turn"`, `"turn_end"`, `"sees"` or `"action"`. `"stop"` is someone ending a walk there, as a door wants
* `does` is at most one thing, done to whoever set it off (new in 1.115.0; tagged by `kind` from 1.158.0): `{"kind": "event", "event": "trap_sprung", "args": {...}}`, one of `offers.events`, its values as a command's are given, a parameter left out taking its default; `{"kind": "move", "to": 12}`, one of `offers.places`; `{"kind": "encounter", "encounter": "far_hall"}`, one of `offers.encounters`; `{"kind": "end_scenario", "ending": "escaped"}`, one of `offers.endings` (new in 1.312.0); or `{"kind": "nothing"}`, the same as leaving it out. A value not of its parameter's type, not among its options, or missing where it has no default is refused, saying which: the edit is `halted`, with the reason, e.g. `"Bite must be one of 1, 2."`, as is anything the game does not have, an event with no `label`, and a place which holds no map
* `remind` is needed only with no `does` and no `stop`
* A `set` changes what it is given. `who`, `on`, `repeat` and `does` are only for a trigger whose `chosen` the list gives; `on` changes only among those on an area, and `"does": {"kind": "nothing"}` leaves it doing nothing more, which needs a note or a stop. A field left out, or `null`, is left as it is

An edit of a trigger is a tick only the GM can know of: nobody else gets a notice, and no number they are told rises. So a client's `last_entry` is theirs: give back what you were given.

### Drawings

Table talk, not part of the game, so off the Timeline, and they raise no number. A map has `drawings`.

`POST /api/v1/worlds/{world}/maps/{map}/drawings`, for anyone who knows of the map:

```json
{"kind": "arrow", "points": [{"x": "1", "y": "1"}, {"x": "5", "y": "4"}], "color": "#2c6fb5"}
{"kind": "text", "points": [{"x": "3", "y": "3"}], "text": "Ambush here", "secret": true}
```

`kind` is `line`, `arrow`, `box`, `circle` or `text`. `text` is plain text of at most 500 characters, as a note is, and `400` if it has markup or a control character. `secret` is the GM's alone: for the GM only. The answer is `{"id": 4}`. `DELETE .../drawings/{drawing}` is for its author or the GM, `403` for anyone else, and `404` for one they cannot see. Each is a notice of `drawing`, with `drawn`, the map.

### Pictures

`POST /api/v1/worlds/{world}/assets?label=Map%20of%20the%20fen`, for the GM, takes a picture's or a sound's bytes as the body, or a picture's alone with `&kind=picture`, as a layer's is, and answers `201` with `{"id": 9, "width": 800, "height": 600}`, a sound with its `id` alone, as it has no size. A picture is WebP, PNG or JPEG by its content, whatever it is called, of at most 16 MB and 40 million pixels; a sound is Opus or Vorbis in Ogg, MP3, WAV or FLAC, of at most 32 MB. What else a file carries, such as a photo's Exif, is taken out before it is kept (see The file store in docs/server/api-server.md). Anything else is `400`, saying why; a `label` is plain text of at most 100 characters, and without one it is "A picture" or "A sound". A world holds at most 256 pictures and sounds, and 512 MB of their files (`409`).

`GET /api/v1/worlds/{world}/assets`, for the GM, lists them, in the order added:

```json
{"assets": [{"id": 9, "hash": "9f86d0…", "kind": "picture", "media": "image/png", "width": 800, "height": 600, "size": 48213, "label": "Map of the fen", "description": "", "licence": "", "credit": "", "added": 1764000000000, "url": "files/9f86d0….png?until=1764007200&sign=…"}]}
```

`url` is the file's address, signed for whoever was given it, and relative to the page's `<base>`, or on the files' own origin where the server has one (see The file store in docs/server/api-server.md). `GET` it needs no sign-in, as an `<img>` or an `<audio>` sends none, and it lasts until the end of the hour after the next; a range of it can be asked for, `206`. One changed or ended is `404`. A sound's `length_ms` is its length, where its format says it.

**Who is listed what**: the GM, every one; a player, what is shown to them, the portrait of what they can see, and what they added, by their seat or who they are; nothing else, and nothing else can be fetched by them. Each has `portrait_of`, the entities it is the portrait of which this viewer sees, and `shown_to`: for the GM `"everyone"` or the seats' ids, for a player `"you"`, and left out where it is not shown. Beside them, `shown` is the ids of those shown to this viewer, the newest first. A player's list leaves out `source`.

* **Showing** (see Assets in a world in docs/server/api-server.md): `{"kind": "show", "asset": 9, "to": ["ann"]}` on `.../edits`, or with no `to` for everyone; shown to some seats already, it is shown to these too. `{"kind": "hide", "asset": 9, "from": ["ann"]}` takes it back, or with no `from` from everyone; one shown to nobody is refused. Only a picture can be shown; a sound, or a number the world has not, is `400`. The Log tells those it is shown to, "The GM shows a picture: Map of the fen.", and nobody else; one shown or hidden for some seats is for the GM alone on the Timeline
* **Portraits** (see Assets in a world in docs/server/api-server.md): `{"kind": "portrait", "entity": "villain", "asset": 9}`, and `0` takes it off. `POST /api/v1/worlds/{world}/portrait` with `{"asset": 9}` is a player's own, for the character their seat plays, or the GM's with `entity`; a player may use a picture they may have, and nobody else's character is theirs to change (`rejected`). It is on the Timeline as theirs, for the GM alone
* `POST /api/v1/worlds/{world}/assets/from` with `{"from": "<library id>"}`, signed in, brings one of your library's into the world as its own copy, `201`: for a player, theirs and the GM's alone until it is shown, and the GM is sent an `assets` notice. Removing it from the library leaves the world's
* After a showing, a hiding or a portrait, everyone is sent an `assets` notice, as its Timeline entry may be the GM's alone, to read what is theirs again; it says nothing of what changed. `assets` and `sound` notices are sent to an event stream whatever its last entry
* `PATCH /api/v1/worlds/{world}/assets/{asset}` with `label` or `description`, for the GM. What was shown, and portraits, keep the label they had then on the Timeline
* `DELETE /api/v1/worlds/{world}/assets/{asset}`, for the GM (new in 1.227.0), takes one away, answers `{}`, and gives its room under the world's limit back. One still in use is `409`, saying what uses it and nothing is removed: "scrap is still in use, so it was not removed: it is shown to players (hide it first)", or it is the portrait of someone, the picture of a layer of a map, or playing on a channel (a sound once played which has ended is not in use). A number the world has not is `404`. Everyone is sent an `assets` notice. Its file stays in the file store, for `charming-rpg files sweep`; the library's copy and other worlds' are not touched. It cannot be undone, and an undo of the world past a showing or a portrait of it finds the picture gone, which shows nothing

A layer is given one by `{"kind": "layer", "map": 1, "name": "ground", "set": {"image": 9}}`, and `0` takes it off. A scenario's pictures are stored as a world or chapter starts. A map's layer with a picture has:

```json
"picture": {"asset": 9, "across": 10, "down": 7, "tiles": [[0, 3], [10, 3]], "whole": false}
```

Tiles are numbered left to right, then top to bottom, and `tiles` is runs of the numbers this viewer may have: those with a cell known to them by that layer's sense. Each covers 2 cells a side, and is a part of the whole picture, by `across` and `down`. `GET /api/v1/worlds/{world}/maps/{map}/layers/{layer}/tiles/{n}` gives one as WebP, and `404` for any other.

With `whole`, all of it is theirs, and `GET /api/v1/worlds/{world}/assets/{asset}` gives the file. That is for the GM, and those who may see a layer using it on a map with nothing hidden from them. Under fog it is `404`, even for a part they know: they have tiles. A tile cannot hide all that is on its other cells.

### Sound

What each of three channels plays for the table, `music`, `ambience` and `effects` (see Assets in a world in docs/server/api-server.md). It is kept beside the world, not on the Timeline, and is not undone, restarted or carried by a chapter.

`GET /api/v1/worlds/{world}/sound`, for anyone in the world:

```json
{"channels": [{"channel": "music", "label": "Music"}, {"channel": "ambience", "label": "Ambience"}, {"channel": "effects", "label": "Effects"}],
 "playing": [{"channel": "ambience", "asset": 12, "label": "Rain", "url": "files/…", "again": true, "volume": 60, "at": 1500, "length_ms": 64000}],
 "listening": [{"who": "Bob", "on": true}]}
```

`at` is how far into the sound it is, in milliseconds, worked out by the server as it answers, so a page plays from there, at `at` modulo `length_ms` for one played `again`; a sound played once which has ended is left out. `listening`, for the GM alone, is who has said in the last two minutes whether their page's sound is on, by their seat's character, and by their sign-in name for someone with no seat; the GM is not listed (changed in 1.191.0, it was by sign-in name, and the GM counted).

* `PUT /api/v1/worlds/{world}/sound/{channel}` with `{"asset": 12, "again": true, "volume": 60}`, for the GM, plays one of the world's sounds there, in place of what played, from its start; `again` is `false` and `volume`, 0 to 100, is 80 if left out. A picture, or a number the world has not, is `400`, and a channel which is none of the three `404`
* `DELETE /api/v1/worlds/{world}/sound/{channel}` stops a channel, and `DELETE /api/v1/worlds/{world}/sound` every one, for the GM, answering `{"stopped": true}`, or `false` if nothing played
* `POST /api/v1/worlds/{world}/sound/listening` with `{"on": true}`, for anyone in the world: whether this page's sound is on (the GM's is not kept), which holds two minutes, so a page says it again while it is open. One which changes what was said, or is the first, sends the GM a `sound` notice
* Each change sends a `sound` notice to everyone

### Fog

A map's `fog` says what players are sent: `off`, everything, `manual`, the cells the GM has revealed, and `sight`, what their characters find now and what they have found before. The GM sees everything. `?as={character}` shows the GM what that character's player gets.

On a map with fog, a player's map also has `sight`. Without it, every cell is known.

```json
{"visible": {"sight": [[0, 12], [14, 12]]}, "remembered": {"sight": [[26, 3]]}, "own": [[13, 1]],
 "senses": [{"name": "sight", "label": "Sight"}]}
```

* **Cells are runs of numbers**: each a start and a length, counting cells by `y`, then `x`. On a measured map the cells are the squares of its hidden lattice. `visible` is found now, `remembered` was found before and is not now, each by sense. `own` is under their own characters
* **Numbers count nothing hidden**: the `id` of a wall or mark in a player's map, and of any drawing, is worked out from what is sent with it. It is a whole number of up to 53 bits, and is not in order. `stops` names only senses of their own
* **Only what is known is sent**: `tokens` they find, each with `found`, the senses which found it, the parts of `walls` and `barriers` bordering a known cell, and `terrain` and `regions` as the known cells of them, never as an `area`. Only their own senses are named. The size of the map is not secret
* `version` is 0, as it would rise with an edit they cannot see. Notices leave out `map` for such a map, and `moved` gives only steps they can see now
* `reach`, `measure`, `area` and `choices` work from the same. `reach` goes as far as what is known and a step beyond the mover, as anyone can feel their way. A route, point or free move onto anything else is refused with one answer, `There is nothing there to aim at.`, whatever is there
* A walk can meet what is not known, and stops there with what it has paid (see Moving into what cannot be seen in docs/engine/maps.md)

Edits, as the GM:

```json
{"kind": "fog", "map": 1, "cells": [{"x": "3", "y": "3"}], "revealed": true}
{"kind": "fog", "map": 1, "all": true, "revealed": false}
{"kind": "fog", "map": 1, "reset": true, "group": "seat 4"}
{"kind": "fog", "map": 1, "reset": true}
```

On a map with `fog` of `manual`, `revealed` shows or hides cells. With `sight` it changes what each group remembers. `reset` forgets what a group has seen, or with no `group`, what everyone has seen and all that was revealed. On a map with `sight`, each group sees again what it can see as the edit ends.

`GET /api/v1/worlds/{world}/maps/{map}/overlay`, as the GM: what the GM's overlay draws. A player gets `403`.

`GET /api/v1/worlds/{world}/maps/{map}/hcl`, as the GM: the map as it is now, as a `map` block in `text/plain`, its grid, light, fog, entries, walls, terrain and regions, to take into a scenario (see Exporting a map in docs/engine/maps.md, new in 1.107.0). A player gets `403`, and a map with no grid `404`.

```json
{"unseen": [7], "walls": [], "barriers": [], "regions": [], "terrain": [],
 "light": {"0": [[0, 40]], "2": [[40, 8]]}, "groups": ["seat 4", "seat 5"]}
```

`unseen` is what no seat's player can see, `known` (new in 1.334.0) the cells any seat's character on the map sees now, remembers or stands on, as runs, which the page's Fit frames, left out where fog hides nothing or no seat's character is on the map, and `light` each cell's level, as runs. `?senses={character}` adds `senses`, what each of its senses finds now, as runs. `ambient` in a map is for the GM alone, as is changing it with `{"kind": "map", "map": 1, "set": {"ambient": "2"}}`.

### Layers

A layer is a picture over the ground, and changes what someone is shown and nothing else. A map's `layers` are those you may see, in the order drawn, later over earlier.

```json
{"name": "heat", "label": "Heat vision", "sense": "heat", "opacity": "0.5", "tint": "#ff5a1f", "above": false,
 "marks": [{"id": 3, "at": {"x": "2", "y": "4"}, "text": "Warm here", "icon": "note"}]}
```

* A layer shows in the cells `sight` gives for its `sense`, or with no `sense` in every cell you know. With no `sight`, in all of them
* **One you may not see is not sent, and not named**: `visible` says who, and one with a `sense` goes only to those whose characters have it
* **A mark is sent only on what you know.** `at` is a point, or `area` a shape, which under fog comes as `cells`, the known cells of it
* The GM gets all of them, `secret` on those no player can see, `image` for a layer's picture, served in tiles (see Pictures), and `warnings`. A layer draws its picture, if it has one, then its `tint`, its `filter` and its marks
* `found` and `appears` on a token give the senses which found it, and its colour to those which say. A token takes the colour of the top layer whose sense found it
* A viewer's own switches for layers are theirs, kept in the browser, and are not sent

Edits, as the GM:

```json
{"kind": "layer", "map": 1, "name": "heat", "add": {"label": "Heat", "sense": "heat", "tint": "#ff5a1f", "opacity": "0.5"}}
{"kind": "layer", "map": 1, "name": "secrets", "set": {"visible": true, "before": "heat"}}
{"kind": "layer", "map": 1, "name": "secrets", "remove": true}
{"kind": "mark", "map": 1, "layer": "secrets", "add": {"at": {"x": "12", "y": "3"}, "text": "Pit trap", "icon": "danger"}}
{"kind": "mark", "map": 1, "layer": "secrets", "remove": 4}
```

`add` and `set` take `label`, `sense`, `visible`, `opacity` from 0 to 1, `tint`, `filter` of `grey`, `above` and `before`, which puts it under that layer. `visible` is `true` or `false`, and replaces any expression the layer had, as an edit says what is so now. An empty `sense`, `tint` or `filter` clears it. `icon` is `pin`, `note`, `danger`, `door`, `stairs` or `treasure`.

### Notices of moves

A notice whose `changes` has `moved` or `map` has `moved`, for the moves its reader may see:

```json
{"tick": 9, "last_entry": 80, "changes": ["action", "moved"], "moved": [
  {"entity": 4, "map": 1, "from": {"x": "2", "y": "4"}, "steps": [{"x": "3", "y": "4"}, {"x": "4", "y": "4"}]}
]}
```

A walk of many steps is one move, so a client can animate along `steps`. `from` is left out for something arriving. `steps` is empty for something which left the map or has no position now.

## The page's measures

The page measures what a person waits for, and how it fails, and its model sends them back now and then (see What the page measures in docs/page/module.md). The server counts them beside its own, as metrics and log lines, where it sends metrics to a collector, and otherwise takes them and drops them (see What the page sends in docs/server/api-server.md). Another client may send its own, of the same kinds.

```
POST /api/v1/telemetry
POST /api/v1/worlds/{world}/telemetry
```

The first takes a session, the server's token, or no token on a server which needs none; the second any of the world's tokens, or a member's session, for a page which plays a world with no one signed in. The world is not kept with what was measured. Each is answered `204`, with no body:

```json
{
  "now": 1796353200000,
  "sender": "0123456789abcdef0123456789abcdef",
  "waits": [{
    "kind": "maker.choice", "ms": 412,
    "trace": "4bf92f3577b34da6a3ce929d0e0e4736", "span": "00f067aa0ba902b7", "start": 1796353195000,
    "parts": [{"name": "draw", "span": "00f067aa0ba902b8", "start": 1796353195300, "ms": 40}]
  }, {"kind": "map", "ms": 1310}],
  "long_tasks": [{
    "screen": "maker", "ms": 230, "by": "frame", "script": "creation.js:workOutOwed",
    "trace": "4bf92f3577b34da6a3ce929d0e0e4736", "parent": "00f067aa0ba902b7", "span": "00f067aa0ba902b9", "start": 1796353195100
  }],
  "resent": [{"why": "timeout", "times": 1}],
  "loads": [{"ms": 1840}],
  "failures": [{"kind": "draw", "level": "error", "message": "x is undefined", "at": "play.js:712:9", "times": 2, "trace": "4bf92f3577b34da6a3ce929d0e0e4736"}]
}
```

* **`waits`**: an operation, from a person's click to all it set off drawn and presented, in whole milliseconds, by `kind`: `maker.choice`, a choice in the character maker; `maker.next`, Next in it; `maker.finish`, Finish; `action`, anything which changes the world; `move`, a token moved on the map; `sheet`, a sheet opened; `map`, a map shown which no click opened, as by another's notice, until it is drawn with its tiles' pictures; `world`, a world opened, with its map; `seat`, a seat taken, until the world is shown with its map; `workshop.tab`, a tab of the workshop shown, with what it reads; `workshop.save`, a file of a design saved; `gm.tab`, a tab of the GM's page; `dialog`, a dialog read from the world, as Look around or the log; and `encounter`, an encounter's difficulty weighed and shown
* **A wait's trace** (new in 1.209.0): `trace`, 32 hex digits, and `span`, 16, lower case, as W3C Trace Context has them, which the page made at the click and sent as `traceparent`, `00-<trace>-<span>-01`, with each request it sent in it; `start`, when it began, in milliseconds since 1970 by the page's clock; and `parts`, at most 8, each a `name`, `draw`, its answer drawn and presented, or `fill`, what it set off to draw after, as the maker's options' words or a map's pictures, with its own `span`, `start` and `ms`. The server sends it to its collector as a span of a service of its own, the server's name and `-page`, e.g. `charming-page`, with its parts and the long tasks in it as spans within it, and the server's spans of its requests within it too. A wait without them, or with ids which are not ids, or which began more than an hour before the server's time, or ends more than a minute after, is counted but not traced
* **`now`**: the page's time as it sent the batch, in milliseconds since 1970, by which the server puts the page's times on its own clock: a page whose clock is a minute fast is traced as if it were not. Without it, the page's clock is taken as the server's
* **`sender`**: the page's own id, 16 to 32 hex digits, by which a server which needs no token counts each page's batches apart
* **`long_tasks`**: a task which kept the page from answering for 50 ms or more, by the `screen` it was on: `start`, `maker`, `workshop`, `gm` (the GM page), `users`, `play`, `table` (the GM's screen in a world) or `window` (a window of its own); `by`, how it was found: `frame`, the browser's long animation frames, which say the `script` which held it longest, `file.js:function`; `task`, its long tasks; or `lag`, a timer which came late, in a browser with neither, as Firefox and Safari; `task` if left out. One in a wait gives the wait's `trace`, its span as `parent`, its own `span`, and its `start`
* **`resent`**: requests sent again, `times` of them, by `why`: `timeout`, no answer in time; `network`, the network lost it; `session`, sent again with a session renewed; `stream`, a world's stream of notices begun again
* **`loads`**: from the browser beginning to load the page to its first screen drawn
* **`failures`**: `kind` is `draw`, a screen the page could not draw, `error`, an error nothing caught, or `rejection`, a promise whose failure nothing handled; `level` is `warn` or `error`; `message` what it said, of which the server keeps 300 characters, leaving out what it quotes and any address; `at`, where in the page's code, `file.js:line:column`, a file's name alone; `times`, how many times it came, from 1 to 1,000; and `trace`, the trace of the wait it came in, if any, which its line in the log is in
* Each list may be left out. **What the server does not know is left out, and the rest kept**: a kind it does not know, a time over 10 minutes (600,000 ms), a `times` out of range, a field it does not know, and an `at` which is not a file and line, kept as `unknown`. A page newer than its server is not refused
* **Refused**: a body which is not a batch, or a time which is not a whole number of milliseconds, `400`; more than 100 measures and failures in all, or 20 failures, `400`; a body over 32 KB, `413`; more than 30 batches a minute from one sender, a user, a token, or with no token a `sender`, and 600 a minute from all which send no token, `429` with `Retry-After: 60`
* **`traceparent`** (new in 1.209.0): any request to the API may carry it, `00-<trace>-<span>-<flags>`, lower case, and the server's span of the request is then within that span, in its trace, sampled whatever its flags say; a failure's reference (see How answers look) is then that trace's id. One which is not well formed is ignored

## Walkthrough: Morning Bonk with curl

A whole game, with nothing but `curl`. The server was started with a server token:

```sh
CHARMING_SERVER_TOKEN=server-secret charming-rpg serve --content content --worlds worlds
```

Create the world, with seed 0 so the throw hits, and keep the player's token:

```sh
A=http://127.0.0.1:7878/api/v1
curl -s -X POST $A/worlds -H "Authorization: Bearer server-secret" \
  -H "Content-Type: application/json" \
  -d '{"id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": "0"}'
```

```sh
P=85c1f14f29f01b5e909cd0aa891b2988db74a54d07bf4631de1b7cf3030b428c   # tokens.player
W=$A/worlds/bonk
take() { curl -s -X POST $W/actions -H "Authorization: Bearer $P" -H "Content-Type: application/json" -d "$1"; echo; }
```

See what Uugh can do, then do it:

```sh
curl -s $W/actions -H "Authorization: Bearer $P"
# {"actions":[{"action":"wake_up","inputs":{},"label":"Wake up"}]}
take '{"action": "wake_up"}'                                # {"kind": "accepted","tick":1}
take '{"action": "go_to", "inputs": {"target": {"kind": "entity", "value": 2}}}'         # Go to Outside: tick 3
take '{"action": "pick_up", "inputs": {"target": {"kind": "entity", "value": 6}}}'       # Pick up Stone: tick 5
take '{"action": "throw", "inputs": {"target": {"kind": "entity", "value": 7}}}'         # Throw Stone at Rabbit: tick 7
curl -s $W -H "Authorization: Bearer $P"
# {"tick":7,"last_entry":71,...,"ended":"Uugh eat tonight!"}
```

Each action takes a round, so the ticks go up by two: the action's tick, then the round's. The ids (2 for Outside, 6 for the Stone, 7 for the Rabbit) come from each action list; read it before each step, as the targets change as Uugh moves. `GET $W/log` tells the story, as in Event Log.

## Walkthrough: a Prompt in Bunny Trouble

```sh
curl -s -X POST $A/worlds -H "Authorization: Bearer server-secret" -H "Content-Type: application/json" \
  -d '{"id": "bunny", "system": "uugh", "scenario": "bunny_trouble", "seed": "1"}'
```

With the new world's player token in `P` and `W=$A/worlds/bunny`, take Wake up, Pick up Tree branch and Go to Outside as before, then hit the Bunny. It bites back, and Uugh is asked whether to Duck:

```sh
take '{"action": "hit", "inputs": {"target": {"kind": "entity", "value": 9}}}'
# {"kind": "waiting","question":"Waiting for Uugh: Duck? Vorpal Bunny rolled 20 to bite."}
curl -s $W/prompt -H "Authorization: Bearer $P"
# {"prompt":{"actor":4,"id":53,...}}
curl -s -X POST $W/prompt -H "Authorization: Bearer $P" -H "Content-Type: application/json" \
  -d '{"prompt": 53, "yes": true}'
# {"kind": "accepted","tick":8}
```

The log says "Uugh duck!", then "Vorpal Bunny bite Uugh: rolled 20, total 40, needed 30 or less. Miss!". Hitting again, and ducking each bite, wins with seed 1 after five more hits: "Uugh beat Vorpal Bunny! Uugh eat like chief tonight."
