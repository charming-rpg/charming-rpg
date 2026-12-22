# Designing a scenario in the workshop

The workshop is where a GM makes a scenario of their own on a game system, with forms and no programming. This guide goes from a new design to a scenario you can play: its places, its people, its fights, its endings, and how to check and test it. If a word is new, see [What Charming is](help/start).

## New design

On your first screen, the **Workshop** lists your designs. **New design** asks for:

* **Name**, e.g. "The Old Mill"
* **Game system**, with a line under it saying what it is
* **Start from**: **A blank scenario**, **A copy of** a scenario the server offers on that game system, so you can begin from a fifth edition scenario, or **House rules for the game**, which makes house rules and not a scenario (see below)
* **Then**: **Guide me, a step at a time**, which is chosen to begin with, or **Show me everything**, the workshop as it is

Choose **Make it**. The server keeps your design as you work, and only you can open it. **Import a folder** takes a zipped folder of a design's files.

A design made from **House rules for the game** is a layer of changes over the game, not a scenario. It has no Places and maps, Party, Encounters or Endings tab and no guide. You make its changes in the Editor.

## The scenario guide

**Guide me**, in a design's header, takes you to the first step that is not done. The steps run down the side. A tick marks a step that is done, and a dash marks one you passed with **Skip**.

1. **The table**: who plays. This is the Party tab, below
2. **The situation**: **What is going on**, a sentence or two. **Keep it** saves it. Then say what the scenario holds which a player may want to know before they play, its content notes (`content_notes` in the scenario block, in the Editor), e.g. "undead", "drowning". They are shown with the design in your list of designs and with the scenario where a GM chooses it, and a table's Safety setting marks each which meets a line or veil
3. **The places**: where it happens
4. **The cast**: who is there
5. **The challenges**: what stands in the way
6. **The fights**: the Encounters tab
7. **The ending**: the Endings tab
8. **Test it**: the check, and **Play it**

Each step asks one question, says what is missing, and has **Back** and **Next** (or **Skip**, where it is not done). Under **So far** is what the step already has. Each item is a button that goes to it in the text. The guide never refuses anything, because the check does that. A design with no fights leaves the fights step not done until it has one, so use **Skip** if you mean to have none.

Below the steps, the guide lists what it does not ask about: **Lay the trail**, **Wind the clock**, **Shape it** and **Prepare the table**. Each points to the cookbook's recipes, which you follow in the blocks and the text. If you would rather not be guided, **Show me everything** leaves the guide for the Files tab. See [the scenario design guide](help/design) for why the steps run in this order, and for how to do each well.

## Places and maps

The **Places and maps** tab lists the design's places, each with its map, or "No map", and what is seen there. **Add a place** in it is how a map is added, and asks for the following. The guide's step **The places** has the same form, and a recipe that needs a map, or **Draw the maps** in a design with none, offers it too.

* its name, and what is seen there
* its kind, if the game has more than one
* its map: square, hex or none, with its columns, rows and scale, and for hex, **Hexes**: flat or pointy
* **Hide what the party cannot see**, where the game gives creatures senses. It starts ticked, so the party finds rooms, and what is in them, by walking in. Untick it and everyone sees the whole map

Then **Draw the maps** makes a test world (a design with no map is first offered **Add a place…**) and opens it, so you can draw with the map's own tools: Walls, Doors, Land, Areas and Light (see [Painting maps](help/maps)). **Back to the design** asks whether to take what you drew into the design. OK takes it and removes the world. Cancel takes nothing and keeps the world, marked "drawing" among the test worlds. A world drawn in and left, as when its tab was closed, is offered back as the design opens: "Maps drawn in … were not taken", with **Take them** and **Remove it**.

A design needs a party before it can open a world, so make a character first if **Draw the maps** says so.

## The Party tab

The **Party** lists the design's characters, each with a line such as "Fighter 3, human soldier". **Make a character** opens the character maker, the same one players use. Choose **Put in the design** at the end. **Edit** opens a character you made this way, so you can change or level it. **From your library…** copies in one of your library characters of the game. After that, the copy and the original go their own ways.

A design just made has no characters, and its check says so: "No characters yet: it can be played once the design has someone to play." Everything else in the workshop works without them, so you can make places, people and fights first. **Play** and **Draw the maps** wait.

## The Encounters tab

An encounter is a fight you prepare, and the GM starts it in one step. **Encounters** lists them. **New encounter** opens the wizard, which goes a step at a time, with **Back**, **Next** and **Cancel**:

1. **What it is**: its name
2. **Where**: its place
3. **Who**: pick creatures from the game's catalogue and your own, with how many. Under **How hard it is**, the game measures the fight against your party
4. **Where they stand**: place each creature on the map
5. **What the GM has**: **Read aloud**, **Notes** and **Treasure**, each optional
6. **How it starts**: **By the GM alone**, **When someone enters an area**, or, where the place has cells to mark, **A new area, marked on the map**
7. **Done**: what it makes in words, e.g. "Pit ambush, at Square Pit, with Goblin x 2". **Done** writes it

Nothing is written until **Done**. Cancel, or leaving the tab, writes nothing. **Add an empty one** makes the bare encounter, to build in the tab.

## Triggers and recipes

A recipe is a feature the game can make from a few questions. A fifth edition game offers **A trap**, **A locked door**, **A locked door and its key**, **A locked door, its key carried**, **A door**, **Someone to meet** and **A way on**. You find them in the guide's cast and challenges steps, and on the Files tab's new block line, under **Recipes**, each with "…" after its name.

A recipe asks its questions in order. To pick a point, a line or an area, click on a place's map. Beside the questions, **What it makes** says in words what will be written. **Done** is kept in sight and says why it waits, e.g. "Answer Their name, Who they are first." **Cancel** writes nothing. If the design has no place with a map yet, it says so first.

A trigger is something that happens when someone does something on a map. To make one, use **Draw the maps**, then right-click a cell, token or area, or use the **Triggers** tool. **Add a trigger** asks:

* **Where**, when the click is on more than one thing
* **When**: someone arrives, leaves, stops here, sees it, or does something to it
* **Who**: any character, any of a kind, or one chosen
* **What happens**: **Only remind me**, an event the game offers by its label (e.g. a trap, with its values asked for), **Move them to** a place, or **Start an encounter**
* the note, **Stop them there** and **How often**

**Save** sets it. **Back to the design** takes the triggers into the design. If one cannot be taken, the page names it and keeps the world, so nothing is lost.

## The Endings tab

An ending is a way the scenario can end. It holds what you read out, and the rewards it gives. **Endings** lists them, each with its rewards in words. **New ending** opens a form:

* **Name**, **Read aloud** and **GM's notes**
* **Rewards**: choose one from **Add a reward**, such as Award experience or Give gold, and fill in its values. **Remove reward** takes it out
* **To**: who gets the reward. **Each character in a seat**, one of the scenario's own, or **New...**, which makes one, e.g. the party's treasure, with **Make it**
* **Write it from the rewards** fills in the words for you to change

**Done** writes the ending, keeps the design and checks it. **Play it** does that, then makes a test world and opens the End dialog there. **Remove** takes it out. An ending written by hand that the form cannot make opens with its words alone. **Open in the blocks** goes to it in the file.

## The Editor and the Files tab

The **Editor** is for what the game lets a scenario add: monsters, items, spells, statuses and the rest. The game's kinds are listed under **Kinds**, each opening to what it holds, yours first; **Yours** lists everything you have made. **Find** finds a kind, or any one by its name. Pick one to see it: the game's own are read only. **Copy** one to change, or make a new one, naming it as you make it. A form shows each field with its help, and a **Whole sheet** or **Card** preview. Mistakes appear under the field they belong to. **Why?** says what reads and changes a value. **New status** makes a status of your own.

The **Files** tab is the design as text. A file is shown as **Text**, **Structure** or **Text and structure**, or **Text and blocks**. Structure and blocks show each block as fields. A change in either also changes the text. **Undo** and **Redo** go back through changes. **Add file** makes a new one. If the design was changed in another window, the page says "Not kept", and offers **Take the newer version**, dropping what you changed here, or **Keep mine as a copy**, which saves your text to a file. Nothing else is done with the design until you choose. The design is saved as you change it. The **Graph** shows how the content is wired together, read only. The text is written in [the game definition language](help/language), whose guide says what each block may hold.

## Checking

**Check** runs `charming-rpg check` on the design and lists each problem in the **Check** panel, with its file and line. Put right any problem shown in the error colour before you play the design. A warning has its own colour. You can still play the design, but the warning may be worth a look. A design with no problems says "No errors." In the guide, **Test it** shows the same, each with **Show me**, which goes to its line.

A design is checked as it is saved, so you rarely need to press **Check**.

## Play

**Play** makes a test world from the design and opens it, under **Test worlds:**. It is named for the scenario with a number, e.g. `the-old-mill-test-1`, and your first screen marks it "testing". Once there is one, the button says **Play again (replaces the-old-mill-test-1)**: it makes a new world from the design as it is now and removes the last, asking nothing. **Play in a new world**, beside it, keeps both. A test world someone else has joined, or one open in another tab, is never replaced. A design has at most ten test worlds.

A test world is for trying the design. You are its GM. It never reads the design again, so changing the design does not change the test world. Each test world is listed with **Open**, **Take its maps** and **Remove**. **Take its maps** takes the walls, terrain, areas, doors and grounds drawn there back into the design.

## Publishing

To play a design with a group, **Publish** it. New world then offers it to you among the server's scenarios, as "The Old Mill (yours, from the Workshop)", and a world made from it is a world of your own, not a test. The design goes on changing in the workshop; what was published stays as it was until you **Publish again**, which changes no world already made, though a next chapter can be made from the newer version. The header says when the design has changed since it was published. **Unpublish**, under **More**, takes it out of New world, and its worlds go on. A design with problems cannot be published until they are put right. If you changed the design in another window, Publish is refused until this one is up to date.

## Taking a design away

**Download** asks who made it and on what terms, each optional, then gives you an archive of the design, e.g. `the_old_mill.charm`, which says what it is, what game it plays with, who made it and its licence. **Import…** on your first screen takes one in, on this server or another, saying what it is and what it needs before anything is taken: as a new design, as the next version of the design it came from, or straight away published. **Import a folder** takes a plain zip of a design's files, with no manifest. **Versions** lists the last 50 saves, each with when and what changed. **Go back to this** restores a version, and the restore itself becomes a version. **Name it** keeps a version, whatever comes after. Under **More**, **Upload a new version** replaces the files and **Remove design** deletes it, after asking, with **Remove its test worlds too**, ticked: one someone else is in is kept either way.

## When the check finds a problem

* Read the problem first. It says what went wrong, where, and what to do
* Choose **Show me**, or the file and line, to go to it
* Fix the first one, then look again. One mistake can cause several
* Use **Undo** if a change made it worse. **Versions** goes back further
* A problem in a form is shown under its field. Put it right there
* A new design's one error is that it has no characters. Make one in the Party tab
