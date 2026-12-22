# A review of the workshop

A usability review of the workshop by a GM preparing a session, on 2026-11-16, after the encounter builder was built (see MVP44.md, step 11).

## How it was run

* **The stack** from `docker-compose.yml`, with a fifth edition game and a fifth edition scenario mounted
* **One GM, an AI agent**: an experienced fifth edition GM, used to virtual tabletops, who writes their own adventures. It used only the page, in Chromium driven by Playwright, at 1440 by 900 and once at 390 by 844, and looked at each screenshot. It read no code, content or documents
* **What it did**, in about 40 minutes:
  * copied a fifth edition scenario into a design
  * changed its text and its structure
  * made a custom monster in the Editor
  * built an encounter with it, placed on the map, with a trigger, and played it as the GM
  * went back through versions, downloaded, and played again
  * tried the same on Uugh!
* The organiser checked each finding against the code before it went in here. **Done** says what was changed in answer; **Backlog** says where an open one went. **Done later** is what was changed from the backlog, after the review's first fixes

## Verdict

The workshop works. Autosave, versions which lose nothing, undo, and errors which go to their line held up throughout. The encounter builder is promising.

On the surface, it often reads as an author's debugging tool rather than a GM's preparation tool. The language's names leak into labels and messages. The Editor's monster list is buried under its filters. A preview is not a stat block. Placing on the map surprised: Place added a creature rather than moving one, and an empty party was rated "Beyond high". The Editor is the weakest part for a GM.

## Findings

Most severe first.

### Major

1. **An empty party was rated.** "Characters from your library", with none in the library, gave "Difficulty: Beyond high" for a fight which is Low against the design's characters, worked out from the creatures alone. A fifth edition game offers no stand-in.
   * **Done:** a fight against nobody is not rated, and the builder says "The party is empty, so there is nobody to measure it against."
   * **Backlog:** a stand-in for a fifth edition game needs a `party` whose level a stand-in can carry. A fifth edition game's difficulty reads class levels (see Decision 5 in MVP44.md).
2. **Place added a creature, and kept adding.** Place, then a click, made one more creature at that cell, and every later click made another, until the button was pressed again. Escape did nothing. A point's × removed a creature, not a point. A dragged mark did not follow the pointer.
   * **Done:**
     * The button says what it does: **Add one on the map**, or **Place** for the scenario's own creature.
     * One click places one, and Escape leaves off.
     * Each point's × is named "Remove the Goblin at 2, 6".
     * A dragged mark follows the pointer.
3. **The map jumped while placing.** The "One roll" box appeared once a creature made two, and pushed the map down mid-placing.
   * **Done:** it is always there for a creature made from a definition, and greyed until there are two.
4. **The Editor's monsters were below a dozen filters**, out of sight, with no sign of loading.
   * **Done later:** the search and its results come first, the filters folded away under it, saying how many are chosen; a kind says it is loading.
5. **The language's names shown to a GM.**
   * Field labels: `XP_VALUE`, `BURST_DC`, `NATURAL_AC`.
   * A filter value: `IMMUNE_CONDITIONS_BASE`.
   * Kinds: "Monster power (monster_area_recharges)".
   * The game system's own finding: "Form and sheet disagree".
   * "Why?" answers which are ids: `procedure:apply_damage`.
   * "Items between `;`" with its backticks.
   * In the builder, what starts an encounter, written with backticks, and Uugh!'s "its `turns` block has no `mode = "encounter"`".
   * **Done** in the builder: "When someone enters The far wall (trigger far_hall_wakes, on The Cellar)", and "Uugh! has no Encounters, so a design on it has none to build".
   * **Done later:**
     * A field nothing labels is labelled from its name: "XP value", not `XP_VALUE`, and a table's key "Key". A fifth edition game labels the rest of its monsters' fields, e.g. "Natural armour" and "Death Burst DC".
     * Two kinds of one type are told apart in words: "Monster power (monster area recharges)".
     * "Form and sheet disagree" is not shown to a GM: it is the game system's author's, in `charming-rpg design`.
     * Why? is a sentence, with where each block is written: "The action Throw (systems/uugh/actions.charmrpg:12) reads it."
     * "Items between `;`" is "Several, each after a semicolon, e.g. a; b."
   * **Backlog:** Why? opening what it names, which waits for the graph on the page.
6. **A preview is not a stat block.** It showed a name, Hit points and AC. Attacks are written as ids between `;`, with no picker, though a wrong one is caught well ("did you mean `ghoul_bite`?").
   * **Done later:**
     * A field naming definitions, such as a monster's weapon, offers those it may name, the game's and the design's, by name.
     * A list of them, such as a monster's attacks and powers, is chips, each named, with its ×, and one added by its name.
     * The preview shows the whole sheet, every page, as well as the card.
     * A fifth edition game's monster sheet is laid out as a book's stat block: its traits and each action written out, under what it costs, with a group's new `layout = "prose"`.

### Minor

7. **A copy keeps the original's name**, so two "Ghoul"s are listed. Hit points and Hit point maximum are separate fields, and nothing says when they disagree.
   * **Done later:**
     * A copy, and a new one, is named as it is made, and its key made from the name: "Crypt ghoul" is `crypt_ghoul`. The form's heading is its name.
     * A field whose attribute has a `max` or `min` warns where its value is beyond it: "More than its most, Hit point maximum (22): play holds it to that."
8. **An encounter's errors were only on the Files tab.** A new encounter, with no creatures yet, gave the design an error, which the Encounters tab did not show. On Uugh!, New encounter was offered, and made a block with two errors which the tab could not fix.
   * **Done:**
     * The builder shows the last check's errors in the encounter's own lines, and says how many there are elsewhere.
     * A game system without Encounters offers no New encounter.
9. **A "null" in the Check panel**, under the errors, whenever there were errors and no warnings. A bug from step 6.
   * **Done.**
10. **"No card: `ghoul_copy` is no longer in this game"**, once, just after the design changed. It worked when asked again.
    * Not reproduced. A card is asked of the design as last kept, so one asked while a change is being kept can miss it.
11. **The map had no legend.** It had unlabelled circles, and regions without names. The first creatures were placed beside the party.
    * **Done:**
      * A caption says what each mark is.
      * Each region's name is on it.
      * A creature added stands at least 3 cells from whoever stands there, where the map has room.
12. **Play it brought in everyone on the map.** Its turns held the scenario's monsters standing in the crypt as well as the encounter's.
    * That is what Play it does: it starts the encounter as a rule would, with whoever is on its map (see The builder in MVP44.md). The builder now says so under Play it.
13. **Leave, from a test world, goes to the first screen**, not back to the design.
    * **Done later:** from a test world opened from its design, the button is **Back to the design**.
14. **Play again asked whether to remove the last world after the new one was made.**
    * **Done:** it asks first, and the answer is kept until the new world is made. It is still the browser's own dialog.
15. **The Workshop is the last card of the first screen**, below the fold.
    * **Done later:** it comes after the GM's worlds.
16. **A new encounter's name had to be one the language takes.** "Ghast Lair" was refused by the browser's own "Please match the requested format", and the placeholder `hall_of_bones` looked like a list entry.
    * **Done:** a new encounter is named as a GM would name it, e.g. "The Hall of Bones", which is its label; its name in the text is made from it.
17. **The Structure view is noisy.** Every element has five buttons, Add attribute has unlabelled boxes, and values are shown as written, quotes and all.
    * **Done later:** each element has Go to text, and the rest in a menu, ⋯; Add attribute and Add block label their boxes; text is shown without its quotes, and written back in them.
18. **The text has no line numbers or highlighting**, and syntax errors are the parser's.
    * Excluded by MVP44.md (completion and highlighting), as a language server's.
19. **Versions are every autosave**, with no summary, nor a way to name one.
    * **Done later:** each says what it changed, as each file's lines added and taken out, "people.charmrpg +3 −1"; **Name it** names one, which is kept however many saves come after.
20. **The design's header is crowded.** "Upload a new version" is a bare file input, and Remove design sits beside Back.
    * **Done later:** Back comes first; Upload a new version is a button, and it and Remove design are under **More**; on a phone, the buttons are one row, smaller.
21. **Small points**:
    * **Done:**
      * The prepared encounters list read "2 × GhoulStart", with no space.
      * Uugh!'s "of the scenario" now reads "(already in the scenario)".
      * The Place list offered characters, as places, for what they hold. It now offers maps, and what holds those who take part only if it is not one of them.
      * There was no way to remove an encounter in the builder: **Remove encounter**.
    * **Done later:**
      * Make it, Play and Check say they are busy while they are, and Check says what it found, "Checked: no errors."
    * **Not changed:**
      * A trigger cannot be removed in the builder; it is removed in the text.
      * The downloaded zip's files are dated 1980-01-01. The zip is the same for the same files, so it has no dates.

## What a GM reached for and did not find

Coming from virtual tabletops:
* a stat block, and making a monster by pasting one
* CR and XP beside each monster, sorting by them, and the encounter's XP against its party's budget (done later: a game system's `worth`, see What a creature is worth in MVP44.md)
* a stand-in party on a fifth edition game
* token art, portraits and a map's picture (excluded by MVP44.md)
* dragging monsters from the list onto the map
* placing by the keyboard, or by typing a point (done later: a point typed while placing, and one moved by the arrow keys)
* rolling Hit points, or taking the average, for each creature
* read-aloud text and treasure with an encounter (done later: `read_aloud` and `treasure`, in the builder and the GM's Start dialog)
* copying an encounter (done later: **Copy encounter**)
* trying one fight alone

## UI and UX in general

* **Wording** is plain where it is the page's own ("Kept · revision 14"), and the language's where content passes through.
* **Feedback while saving** is good: "Changed" becomes "Kept · revision N" within a second, and the header gives the count of errors. Check says nothing when there are none.
* **At phone width** there is no sideways scroll, and it is usable. However:
  * the header's buttons take a third of the first screen
  * the map's cells are about 20 px, too small to place by finger
  * the Measured against box is cut off
* **Accessibility:**
  * Buttons have good names ("Take Ghoul from 2, 5"), and the focus ring is clear.
  * There is no way to place on the map by the keyboard. Done later: a point is typed, and moved by the arrow keys.
  * "Why?" buttons are small.
  * "Kept · revision" may be low in contrast; this was judged by eye.

## What worked well

* Copying a fifth edition scenario took one form, with a fifth edition game's 330 monsters to build from.
* Autosave never stops on errors.
* Text and structure follow each other.
* Undo takes back a burst of typing.
* An error's chip goes to its line.
* Mistakes are said at their field, in game terms: "`lots` is not a number (column `HP`)".
* A custom monster was in the builder at once, marked "yours".
* Add a trigger wrote clean text in one press.
* Play it and Play again made a GM's world quickly.
* Versions lose nothing.
* Download gave a clean folder.
