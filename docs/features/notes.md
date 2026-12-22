# Notes

Part of [Charming: the features](../../FEATURES.md), which lists every section.

Notes are free text written by players and GMs. They are not part of the game rules: rules cannot read or change them, and they do not take part in the tick loop.

## Writing Notes

* Notes are written in Markdown, and may include images and attachments
* Notes can link to entities using Reference syntax (e.g. "@Boris", "@Rusty Dagger"), shown as links which open the entity's view, with a mouse over showing a summary
* Notes record who wrote them, when (real time) and when in the game world (Game Time and tick), and keep a history of edits
* Notes can be tagged (e.g. "quest", "rumour", "loot") and pinned

## Attaching Notes

A note may be standalone, or attached to
* An entity, e.g. a character, NPC, item, party or map ("Shopkeeper overcharged us")
* A location on a map, shown as a pin on the map layer for those who can see the note
* An event on the Timeline, e.g. a note on a specific roll or combat
* A session, as session notes or a recap
* Notes attached to an entity follow it when it moves (e.g. a note on an item stays with the item when it is traded), but remain visible only to those allowed to see the note

## Visibility and Sharing

* Each note has a Visibility, using the same system as entities (see Visibility and Permissions)
  - Private: only the author can see it
  - Shared with specific Users
  - Party: shared with all members of a party, and editable by any of them (e.g. a shared quest log)
  - Everyone in the game world
  - GM only
* Player notes are private by default
* Whether the GM can read private player notes is a per-game-world setting, off by default. When it is on, players are told that the GM can read their private notes, both in the game world's settings and when writing a private note
* The GM can reveal a GM-only note to some or all players, e.g. revealing prepared lore when the party discovers it. Revealed notes can be partial, with GM-only sections kept hidden
* Several Users can edit a shared note at the same time

## GM Notes

* Prep notes for sessions and scenarios, which can be included in a scenario and shipped in a Content Pack
* Secret notes on NPCs, items and locations (e.g. "the innkeeper is the cult leader"), shown alongside the entity in GM views
* Notes on rulings made during play, so the same ruling can be applied consistently later
* Reminders triggered by game state, e.g. "remind me when the party enters the crypt", which show the note only to the GM and do not change the game world. On a map these are Map Triggers (see Maps). Elsewhere they are a Watcher with the same outcome

## Player Notes

* Personal journal per character
* Notes on NPCs met, places visited and items found, attached to those entities
* Shared party notes, e.g. quest log, loot list, list of NPCs met

## Finding Notes

* Search across all notes the User can see, by text, tag, author, entity, location or Game Time
* An entity's view shows all notes attached to it which the User can see, in a Notes View Panel
* A Notes view lists notes as a journal, ordered by Game Time or real time

## Notes and the AI GM Assistant

* The AI GM assistant can read notes within the Visibility of the User it acts for, and can draft session recaps from the Timeline and session notes
* The assistant never reveals a note to a User who cannot see it

## Export

* Notes can be exported as Markdown or PDF, per User, per party or per session
