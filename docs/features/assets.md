# Assets

Part of [Charming: the features](../../FEATURES.md), which lists every section.

Images and audio clips which a game uses: map backgrounds, portraits, handouts, music, ambience and sound effects. Built: pictures and sounds in a library for each user, linked assets, a world's assets, handouts shown to players, portraits and sound on three channels, kept in a file store (see Assets in a world in docs/server/api-server.md). The rest, such as assets in content and mixing, is not built (see What MVP 52 left in BACKLOG.md).

**Producing assets is out of scope.** Charming does not draw, generate, record or edit images or audio. It assumes they exist, and imports or links them. Settings such as a crop, a start and end point or a volume belong to where an Asset is used, and never change its file.

Assets are presentation. They never take part in a game result, so rules and replays work the same with every Asset missing (see Stable maths and Determinism in AGENTS.md).

## Scopes

* An Asset belongs to one of
  - A game system: shared by every scenario and world using it, e.g. token portraits, combat sounds
  - A scenario: e.g. its maps, handouts and music
  - A game world: added by its GM, e.g. a portrait a player sent, a track for one campaign
* A name is looked up in the world, then the scenario, then the game system, so a world can replace the scenario's "tavern_theme" with its own, without copying or changing the scenario. The GM can see what has replaced what
* Content Layers can add and replace Assets in the same way
* An Asset used in a game world stays available when its scenario ends, so a campaign does not lose a picture at the next chapter (see Chapters in docs/engine/worlds.md)

## Imported and Linked

* **Imported**: the file is held by Charming, in the content directory for a game system or scenario, or in the world's storage for one added in play. It always works, and travels in Content Packs
* **Linked**: only the address is held, e.g. a file on a shared drive or a licensed library. It needs no storage, and can break
  - The server fetches linked Assets and serves them on, so players' browsers load nothing from any other site, and an address is not revealed to players
  - It fetches only from `http` and `https` addresses outside its own network, with limits on size and time. A server's operator can limit which sites are allowed
  - What it fetches is kept in a cache, so a game carries on when the site is down. Clearing the cache never loses an Asset
  - A link which has stopped working is reported to the GM, with where the Asset is used
  - A linked Asset can be turned into an imported one with one action, if its licence allows
* Identical files are stored once, found by their content's hash
* File types are checked by their contents, not their names. Images: WebP, PNG, JPEG and SVG with any scripts removed. Audio: Opus, Ogg, MP3, WAV and FLAC. Size limits are per server and per world

## Metadata

Each Asset has
* A name, unique in its scope, and a label shown to people
* Kind (image or audio), tags (e.g. "forest", "combat", "calm"), and a description, which is also the alternative text for screen readers
* Facts read from the file: width and height, or duration, size, format and hash
* Attribution and licence, using the same metadata as Content Packs, shown to Users, and kept on export
* Who added it and when
* A Visibility, using the same system as entities. An Asset is GM only by default in a world until something shows it

## Loading

* **Importing**: drag and drop or choose files in the page, singly or by the folder, or place them in a content directory. A batch shows the progress of each file, and one failure does not stop the rest
* **Linking**: paste an address, or a list of addresses
* **Assets in the DSL**: `charming-rpg check` reports a reference to a missing file or unknown Asset, with file and line. Unused Assets are a warning. Illustrative syntax (to be specified in DSL.md):

```hcl
asset "tavern_theme" {
  file    = "audio/tavern.opus"       # or link = "https://..."
  label   = "Tavern theme"
  tags    = ["music", "calm"]
  licence = "CC-BY-4.0"
  credit  = "A. Composer"
}
```

* **Preloading**: when the GM prepares a Scene Preset or Play Queue, clients fetch what is next before it is needed, so a reveal does not stall. The GM sees who has it ready. Players on slow connections are not held up: a client which is not ready joins when it is
* Each image has smaller versions made by the server for browsing and for phones. This changes how it is delivered, not the Asset

## Browsing

* A library view in the page for GMs and authors, with thumbnails for images and a play button with a waveform or length for audio
* Search by name, tag, description, kind, licence and scope. Filters can be saved
* Previewing audio plays only to the person browsing, on their own device, and never to the table
* Folders are not needed: tags and saved filters do that job, and a shared collection can be pinned, e.g. "Session 4"
* Players browse only what has been shown to them, e.g. a gallery of revealed handouts
* The same browser opens as a picker wherever an Asset is asked for, already filtered, e.g. to images when setting a map's background

## Managing

* Rename, retag, and change the description and licence, singly or in bulk. References use a stable id, so renaming breaks nothing
* **Where used**: each Asset lists every map, layer, token, Scene Preset and rule which uses it
* **Replacing** a file keeps its name and its uses, e.g. a better copy of the same map. Old versions are kept until removed
* **Removing** something in use is refused, listing those uses, unless the GM chooses a replacement. Files in a game system or scenario are managed in its content, not from a world
* Storage used, per world and per server, with what is largest and what is unused
* Promoting an Asset from a world to a scenario or game system, for those authoring on the same server
* Export with Content Packs, with licences kept. Linked Assets are exported as links, and one whose licence forbids copying is never exported as a file

## Audio Play

* The GM plays, pauses, stops and fades sound for the table, from a mixer showing each Audio Channel
* A game system can declare Audio Channels. Otherwise there are three: music, ambience and effects
* Several sounds can play at once on a channel, e.g. rain and a fire. Each has a volume, can loop, and can have a start and end point. Ambience can be several clips layered, with random gaps between one-shot sounds. Randomness here uses no game seed, as it affects nothing
* Everyone has their own volume for each channel, and a mute. These are kept per User and change nothing for others
* Clients stay in time using the server's start time, closely enough for music, without claiming to match sample for sample. A client joining late starts part way through
* Browsers refuse sound until someone has used the page, so a player is asked once to turn it on, and the GM can see who has not
* Sound can be limited to some Users, using Visibility, e.g. a whisper only one character hears
* Voice and chat stay with whatever a group already uses (see Communication). Charming's sound is meant to play alongside them, and output from the browser can be sent to those tools by the group's own setup

## Queues

* A Play Queue for each Audio Channel: add, reorder, remove and skip. It can repeat, shuffle or stop at its end, and move to the next with a crossfade
* Playlists are saved Play Queues, which can belong to a game system, scenario or world
* An image queue holds what the GM intends to show next, e.g. handouts in order for a session, revealed with one click. The GM sees the next one before the players
* Ambience or music can be tied to a place, so arriving somewhere can suggest it. The GM decides whether it plays or waits for approval

## Designing With Assets

* **Maps**: backgrounds and layer pictures, which can be aligned to the grid by dragging, setting scale and offset (see Maps in docs/engine/maps.md)
* **Tokens and portraits**: an image for an entity type, definition or entity, replacing a plain circle, with the circle as the fallback. A portrait can show on a character sheet and in a View Panel
* **Handouts**: an image shown to some or all players, which they can keep in a gallery. Part of an image can be revealed, by a crop on the showing, not on the file
* **Scene Presets**: a saved set of a map or backdrop image, ambience, music and volumes, changed with one click, and able to crossfade from the current one. A scenario can ship them
* **Views**: `image` and `audio` arguments for panels and items, in the View Description, shown with their description for screen readers. A View shows its text if the Asset is missing
* **Rules**: a game system can show or play an Asset from a rule, e.g. a sting on a critical hit, or a door creaking
  - This is an effect which only asks clients to present something. It is recorded on the Timeline like any other effect, and never changes a game value or the random generator. A replay records the same request without sound
  - The GM can turn rule-driven sounds off, by channel or for the game world
  - An Asset played by a rule must not tell players a secret: a sound follows the Visibility the rule gives it
* **Rulebooks and Content Packs**: Assets can be used as artwork in a rulebook (see Rulebook Rendering)
* **Fallbacks**: every use of an Asset works without it. A missing image shows its description or a placeholder, a missing sound is silent, and the GM is told once

## Secrets and Assets

* An Asset's file, name and tags are sent only to those who may see it, following Visibility in docs/engine/visibility.md. An image for a surprise villain must not be found by browsing, or by guessing an address: asset addresses need the viewer's permission and do not contain the Asset's name
* File names can give things away (e.g. `betrayal_reveal.opus`). Only labels go to players, and a label can differ from the name
* Metadata written into a file (e.g. the location in a photo) is removed from what players are sent
