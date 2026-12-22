# Visibility and Permissions

Part of [Charming: the features](../../FEATURES.md), which lists every section.

* Every entity and attribute has a Visibility, defaulting from the game system schema (e.g. NPC hit points are GM-only)
* View models are filtered per User, so hidden information is never sent to a client which cannot see it
* Fog of war per player or per party, based on what their characters can see on the map
* Secret rolls whose result is visible only to the GM, or to the GM and the rolling player. An ask or command the GM runs secretly, its rolls and what it works out for the GM alone, is built (see Secret rolls in docs/engine/visibility.md)
* Partial knowledge, e.g. an item shown as "Unidentified sword" until identified
* Permissions control which Users may submit which events, and which entities they may edit
* The GM may reveal hidden entities or attributes to some or all players
* **Acting for a player**: wherever a player is asked for a decision (a Prompt, a reaction, a choice inside an effect such as which re-roll to keep, a held action's trigger, or a choice in character creation), someone else can make it for them, e.g. when the player has stepped away
  - **Deputies**: a player can name another User as their deputy for a while. The deputy is then asked the player's decisions as well as the player, and the first answer counts. A deputy can be limited to some of the player's characters
  - **Temporary**: a deputy acts until the player or the GM ends it, e.g. when the player returns. Naming and ending a deputy are recorded on the Timeline
  - **The GM can always** make any player's decision, without being named, with any answer the player could give
  - A deputy makes decisions only. Taking the character's turns is a change of Controller, which a player can also hand over for a while
  - A deputy cannot name a deputy of their own
  - A deputy sees what the player would see to make the decision (e.g. the Prompt and the roll it is about), but not everything else only the player can see, such as their private notes
  - Every decision is recorded with who made it and for whom, e.g. "Bob answered yes for Uugh (deputy for Alice)" or "GM answered yes for Uugh", and the player sees it when they return. It has the same effect whoever makes it: costs are paid by the character, and replay uses it in the same way
  - Standing answers still apply first, without asking anyone
* Visibility can also be granted or changed by Effect Instances, e.g. detection effects, illusions and disguises (see Perception and Illusion)

## Other Players' Characters

* Whether a player can see other players' character sheets is a per-game-world setting
  - Full: players can see every other player character's full sheet
  - Public only: players see only the attributes the game system marks as public (e.g. name, portrait, appearance, visible statuses such as "bleeding"), and nothing else
  - None: players see only what their own character can perceive in the game world, e.g. the token on the map
* The setting may differ for members of the same party and for everyone else (e.g. full for party members, public only for others)
* The GM can override the setting for a specific character or attribute, e.g. a secret role attribute in a werewolf style game which stays hidden even when sheets are otherwise visible
* Changing the setting part way through a game applies from the next tick, so a player never sees a sheet they were not allowed to see at the time of an earlier event (e.g. in the Timeline or combat log)
