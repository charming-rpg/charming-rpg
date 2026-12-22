# The GM's guide

This guide is for a games master running a game on Charming for the first time. It goes from making a world and inviting your players, through the GM's screen, the map, time, fights and rolls, to ending the scenario. Charming knows no game. The examples use a fifth edition game and Uugh!, but each game system differs, so some names on your screen may be a little different. For the words used here, such as world, scenario and seat, see [what Charming is](help/start). Players have [the player's guide](help/player), and a scenario of your own is made in [the workshop](help/workshop).

## Making a world and inviting players

A world is one game being played. You make it from a scenario, and the scenario names its game system.

1. On the first screen, press **New world**. Its form unfolds.
2. Choose a scenario from the list. Each says its game system, e.g. "Morning Bonk · Uugh!". You can narrow the list by game system.
3. Charming makes the world's id from the scenario's name, e.g. `duel-night`. Type another if you like. The seed, under **More options**, is for the random numbers, and you can leave it.
4. Under **House rules (optional)**, tick any house rules on offer. These are changes to the game or the scenario, made by this server's GMs or by you in the workshop. Where a game has none, nothing is shown.
5. Create the world. Its tokens are shown once, so copy what you need.

A scenario with a human GM makes you its GM. A scenario with an automatic GM asks "You will be": the GM, or a player. Choose GM to run it yourself. Press **Open** on your world to see the GM's screen.

### Inviting players

Open **People** from the title bar. It lists who is in the world and who holds each seat.

* **Invite a player** makes an invitation code. Give it to one person. It works once, lasts a week, and is shown once. **Copy the code** puts it on your clipboard. The player presses **Join a world** on their first screen and types it.
* **Edits**, shown when a player has sent one, lists each change to a seated character waiting for you, a level among them, with what it changes. **Apply** it or **Send back** with a reason. When a level is due, the line at the top of your screen, "Vale: a level is due.", has **Open People**, which comes here.
* **Invite a GM** does the same for a second GM. Several GMs work as equals.
* **World tokens** open the world without signing in. **New tokens, keep members** replaces them and leaves everyone inside. **New tokens, turn everyone out** replaces them and removes everyone but you. Use it if a token has leaked. Each asks first.
* **Remove this world** asks first, and cannot be undone.
* **Download this world** gives you the whole world as an archive, e.g. `table.charm`, its Timeline, maps and pictures, to take to another server or keep. Its tokens, members and invitations stay behind. **Import…** on the first screen takes one in as a new world which you run, with every seat free, so you invite its players again.

You run the world, so you hold no seat. You can act for any character. A player who is away can be played by the rules (see [Starting a fight and running turns](help/gm#starting-a-fight-and-running-turns)).

### Safety: lines, veils and the X-card

Before you play, open **Safety** from the title bar, and set the world's **lines**, which never happen, and **veils**, which happen off screen. Each player can add their own, under their name or anonymously. You see who added one under their name; nobody sees who added one anonymously. You can **Take away** any. The scenario's content notes are there too, each marked where it meets a line or veil, and links to tools tables use, such as the Consent in Gaming checklist, to send your players before the first session.

The world's lines and veils stay at the head of your screen, "Lines: spiders · Veils: torture". When a player taps **X-card** or **Pause**, a red box says "Someone tapped the X-card", with no name, in every window of yours. Take out what is happening, or stop, and ask the table how to go on. **Seen** clears it. Nothing in the world changes by itself: you decide what happens.

### Discord

You can link your world to your group's Discord. Open **Discord** from the title bar, beside People. It has a box for each of three places:

* **The players' channel**: the world's Event Log, as a player with no character reads it, is posted there as the game goes on. It holds nothing a player could not see, and no secret rolls.
* **The GMs' channel**: the Log as you read it, secrets too, so link a channel which only GMs can read. It also says when a player taps the X-card or Pause, "Someone at the-cellar tapped the X-card.", with no name. It says so once, and again only after five minutes with no tap, so a table tapping it again and again does not fill the channel. The Safety box on your screen still counts every tap.
* **The voice channel**: paste its link, and **Voice** appears beside the world's name for everyone, to open that channel in Discord. When the players' channel is linked, **Table chat** appears beside it too.

For the first two, make a webhook in Discord: in the channel's settings, under Integrations, choose Webhooks, make one, and copy its address. Paste it in the box and choose **Link**. Charming asks Discord where it posts, and shows it, "Posts as Charming Table, to this channel". Only Discord's own addresses are taken. **Replace** swaps one webhook for another in the same channel, and posting goes on from where it got to. **Unlink** stops posting at once. A webhook's address is a password, so Charming does not show it again.

Posting is not part of the game: it is not on the Timeline, and the world plays the same, linked or not. If Discord is slow or down, lines wait and are tried again, and the box says how many wait and since when. If Discord no longer knows a webhook, the box says so, and you link it again. A server which is set not to post says so at the top.

## The GM's screen and its tabs

A player sees their character. You see the table. In the first window, each part of the screen is a tab, and the arrow keys move between tabs. A tab appears only when it has something to show, so a game with no map has no Map tab.

* **Map**: the map, with its tools.
* **Turns**: who is up, the order, **Start encounter**, and the scenario's prepared encounters.
* **Party**: each seated character as a card, and the other creatures near them.
* **Chosen**: the one thing you are looking at: its sheet, statuses and stored values.
* **The world**: everything in the world, by place.
* **Log**: what the rules did, **Undo...**, and the Event Log.
* **Time**: who plays, time, and **Windows**.
* **Dice**: a dice pool builder, to see the chances of a roll.
* **Pictures and sounds**: handouts and sound for the table.

Between the tabs and the open tab is a strip you can use from any tab. It holds the reminders waiting, whose turn it is with **End turn** and **Rules take it**, the chosen thing's name and quick buttons, and the Log's last line. This lets you run a monster's turn from the map without leaving it.

Each tab has a small arrow, "Open Turns in a window", which puts that panel in a window of its own (see [Windows](help/gm#windows)).

## The map and its tools

Click a token to choose it. Drag your own token to move it, or, as the GM, drag any token. Drag empty ground to pan, use the wheel to zoom, and **Fit** shows the whole map. `G` turns the grid off and on.

A token you drag as the GM moves at once, with no route, no cost and no rules. It is an edit. A player's token follows the game's own movement.

The tools down the map's side are:

* **Select**, **Select many** (drag a box round tokens; `Shift`-click works in any tool) and **Ruler**, which measures in the game's units, e.g. "35 feet". `Esc` clears it.
* **Ping** flashes a point for everyone. **Draw** makes lines, boxes and text for planning. Drawings are table talk, not part of the game.
* **Walls**: click corners to draw a wall, and choose what it stops: movement, sight or both. Click a wall twice in one place to remove it.
* **Doors**: place a door along the side of a cell, or take one up.
* **Land**: paint terrain or a ground onto cells by dragging. **Rub out** takes it off. Grounds come from the map's tile sets, chosen in **Maps**.
* **Areas**: paint and name a region, e.g. `far_wall`, with the label players read.
* **Triggers**: set something off when someone arrives, a reminder, a trap, a door or a fight (see below).
* **Fog**: reveal and hide cells by hand, with **Reveal all**, **Hide all** and **Reset**.
* **Light**: set the map's ambient light. Lights themselves are things in the world, placed like any other.
* **Layers**: add layers to the map, and choose which a player sees.
* **Overlay**: switches for what only you see over the map, such as hidden things, regions, walls, triggers and light. It changes nothing for anyone else.
* **Undo** (or `Ctrl+Z`) takes back your own last edit on the map.
* **Maps**: a dialog listing the maps. Choose which to look at, **Bring everyone here**, and set a map's grid, size, scale, background and tile sets. **As HCL** shows the map as text, to copy into a scenario. Where no map is shown, a **Maps...** button is on the Time tab.

**See as**, in the map's heading, shows the map as one character sees it, to check a secret before the players do.

### Triggers

Press **Triggers**, or right-click a cell, token or area, and choose **Add a trigger**. It asks where, when (someone arrives, leaves, stops, sees this or does something to it), who, what happens and how often. What happens can be **Only remind me**, an event the game offers, **Move them to** a place, or **Start an encounter**. **Stop them there** halts the walker where the trigger is. When a reminder fires, it appears in your strip with **Show on map** and **Done**. Once spent, it has **Remind me again**. Players never see triggers.

## The world list, Chosen and editing

**The world** lists everything, by place. Each name opens in Chosen. Tick several with the tick boxes, or use **Select all here** for a place, to act on them together.

**Chosen** shows one thing: its sheet, its statuses and what they last, and its views. Its stored values are folded under **Edit values**. Press **Change** beside a value to set it. You give a reason, and it goes on the Timeline. A change made this way is an edit. It sets nothing off, so changing hit points does not trigger a rule.

**Rename** gives something a name of yours. You can also move it, or remove it.

**Why?** sits on each number you can ask about. Press it and Charming explains how the value was worked out, line by line, e.g. "16, adding up:" then each part signed, such as "+2 Proficiency bonus". It also shows which parts did not count, and which house rule changed the value. Use it to settle "why is my armour 17?" at the table.

## Commands and giving things

With things ticked, **Commands...** lists the game's commands for them. Choose one, fill in its values and run it. In a fifth edition game, **Give an item** and **Give gold** are commands. A long choice, such as a fifth edition game's items, is a picker you can search by name.

Chosen also has the game's commands for that one thing, so you can run them on it alone. If a command does nothing, the page says why, e.g. "Give gold: Brannoc has 3 gp."

**Add a map...** makes a new place with its map in one step. You give its name, square, hex or none, its size and scale, and whether the party sees only what it sees. Charming then shows the map on the Map tab.

**Add to the world** makes something new. Choose what it is (one of the game's kinds or definitions), name it, and choose where it goes. Choose a container, such as a character's pack, and the thing lands where the character's sheet lists it.

## Time

Some games count time in rounds, days or turns. Players' actions ask for time, and you decide when it passes.

* With a manual GM, a request for time waits in the banner. **Approve** passes it. **Hold** refuses it.
* **Pass time** passes any number of units whenever you like, e.g. to skip ahead. More than 100 units asks "Are you sure?" first. More than 10,000 is never passed at once.
* On the Time tab, **Exploring: time waits for me** switches to **Exploring: time runs**: outside a fight, each request is then approved as it is made, so a party walking about does not wait for you each time.

### An automatic GM

On the Time tab, under **Who plays**, **GM: automatic** or **GM: manual** is a button that switches the mode. With an automatic GM, "the rules answer for you, and take every turn no player has, as soon as it comes". You can switch whenever you like. A character's detail has **Let the rules play them** and **Play them yourself**. Use them to hand one creature to the rules, such as a minor monster, or a player's character while the player is away. A game of many rules, such as a fifth edition game, is better with a manual GM: see [Choose a manual GM for a game of many rules](help/design#choose-a-manual-gm-for-a-game-of-many-rules) in the scenario design guide.

## Starting a fight and running turns

Some games use turns only in a fight. In those, go to the Turns tab.

* **Start encounter** opens "Start an Encounter". It lists who could take part, ticked as Charming would choose them. Change the ticks as you like. In some games you can also see how hard the fight looks. Press **Start**. Everyone rolls for the order.
* **Prepared encounters**, made by the scenario's author, are listed on the Turns tab, each with its place, its creatures and when it starts. **Start** makes the creatures and starts the fight in one step. Once it has started, the button becomes **Start again**. During a fight it is **Add to the fight**, which brings the creatures in.

The order is a list of slots. The one up is marked "Up". The buttons are:

* **End turn** ends the current turn. The next comes up. When the last turn is done, a round has passed, and the game asks you for time.
* **Rules take it** has the rules play the turn. It suits a monster whose behaviour the game knows. In a game with an automatic GM, the rules play every turn no player has, and the Turns tab says so, with **Run them myself** to switch.
* On each slot, **Now** gives it the turn now, as for a hidden character opening a fight. **Earlier** and **Later** move it in the order, and **Remove** takes it out.
* A player can **Delay** their turn. They choose a later slot to go after, and their place in the order moves there for good.
* If a player acts out of turn, you are asked to allow it. **Allow** plays the action as they asked.
* **End encounter** ends the fight.

The Log tab lists the turns the rules took, each with **Undo** beside it. Undo asks first, because it takes back everything after that turn too.

## Rolls and asks

You can ask ticked characters for a roll. Press **Ask...** beside **Commands...**, choose the ask, fill in its values and send it. In the dialog:

* **Secret** keeps the roll and its messages to yourself. You are asked for each character's inputs in turn.
* An open ask waits in the banner. You can **Answer for them** or **Withdraw** it. A player sees "Roll for me" and "I'll roll".

Players can roll their own dice. In People, **Own dice: off** switches to **Own dice: on** for a seat, and then the player enters each roll of their character as a throw, with a box for each die. On the Time tab, **Accept dice: off** switches to **Accept dice: on**, which makes each entered throw wait for you. **Accept** it, or choose **Throw again**. Where a prompt waits for dice, **Roll for them** rolls for the player.

The Dice tab is the pool builder. Choose dice, and it shows the chances of each total. The Timeline offers **Chances** on any roll that threw dice.

## Undo and the Timeline

Everything that changes the world, every roll and every refused action is recorded on the Timeline. Nothing on it is ever edited or removed. Press **Timeline** in the title bar to read it. Each roll is shown in full, with every modifier.

On the Log tab, under "Mistakes", **Undo...** lists the last 20 steps which can be undone, e.g. "Undo Throw, by Uugh". Choosing one takes back everything after it. The dice go back too, so the same action rolls the same dice again. Undo is for mistakes, not for a second roll. Players see a line saying you undid something, except for a secret roll. Undo goes back no further than the last restart or chapter. Redo is not built: act again instead.

On the map, **Undo** takes back your own map edits.

## Ending a scenario and the next chapter

On the Turns tab, **End the scenario...** lists the scenario's endings, each with its rewards and what to read aloud. The likely one is marked "(likely)". Choose one, or choose **No ending** if the story is left unfinished. Then press **End the scenario**. Each player sees "The scenario has ended", with the read-aloud text and its rewards. They never see your notes. The game's rules give out the rewards.

Next, use **Next chapter** in the title bar. It lets you choose the next scenario and read what it would do before you press **Start chapter**. The world carries on with the same characters. House rules are offered to keep: "Keep House Rules over the next scenario", ticked. **Change house rules** changes them at any time. **Restart** puts the world back to its start, and asks first. The Timeline keeps a note of it.

## Windows

You can spread the GM's screen across monitors. Each tab's small arrow ("Open in a window") puts that panel in a window of its own. The windows are linked: choose a token in one, and the other shows it in Chosen. **Put back** returns a window's panel to the first window.

On the Time tab, under **Windows**:

* **Keep my windows** remembers your layout for this world.
* **Open my windows** opens the next kept window. It takes one click for each window, because the browser asks for that.
* **Table display** opens a window of the map as one seated character sees it, with the fog and secrets left out and none of your tools. Put it on a television the players can see.

Windows need a browser that shares a worker between them. If yours does not, each window works alone and they are not linked.

## Digging deeper

If you want to know exactly what happens, three guides go as deep as you like. [How a World Runs](help/engine) says how the engine runs a world, whatever the game: ticks, rolls, time, turns, statuses, maps and the GM's powers. [The page](help/page) says what each screen shows and does. [Running Charming](help/server) says how the server, its terminal and its worlds are run. [The game definition language](help/language) says how a game is written.
