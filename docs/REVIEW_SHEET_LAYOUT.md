# A review of the sheet's layout

A UX review of the character sheet, on 2026-11-05, while making a fifth edition game character and then opening her from the library. The reviewer is a designer and a fifth edition player, asked to be candid. The character was Isolde Marr: hill dwarf fighter, soldier, point buy, longsword, chain mail and a shield. Chromium at 1440 by 900 and 390 by 844. Not tried in play.

See the play-test reviews of a fifth edition game for the three plays before it, and docs/design/ for the design.

## Verdict

The finished sheet is good. Three columns, the modifier large over the score, skills under their ability, armour class in a shield, attacks as one line. A fifth edition player can read it at a glance.

The wizard is where it falls apart. The step column is two-thirds empty. The sheet beside it shows an empty figure for the first eight steps. And the number a choice changes is usually 600 to 1,000 pixels below the fold. Pointing at Chain mail shows "Chain mail" and the gold, which the player knew. It does not show armour class 19, which is the point of choosing. The previews are clever, and they keep landing off screen.

## Broken

1. **Review showed an empty sheet after point buy and a race's bonus** (fixed). Review's sheet worked out what point buy had spent from the finished Constitution, 15 + 2, and the table of costs has no 17. What was spent is now kept from before finishing changes any value, with a test in `crates/charming-rpg-engine/tests/draft_sheets.rs`
2. **The page hides that failure**: an empty Sheet box under "The whole sheet is beside this."
3. **Features listed "Fighting style: Defense" five times, and no Second Wind** (fixed). Adding any entity to a draft granted again what every slot held, so grants multiplied, each named after the last. Now what is had from the same source is not granted again, in a draft and in a world, with a test in `crates/charming-rpg-engine/tests/learning.rs`. Second Wind is a short-rest feature, which a fifth edition game's Features page did not list; it does now
4. **"AbilitiesNone"** (fixed): an empty list of abilities was headed "Abilities", with "None" run into it. It is headed by its kind's label, with "None" under it
5. **"100 of 100Ability points"** (fixed): two budgets side by side had a 2 pixel gap
6. **The library's dialog scrolls sideways at 390 wide**: a `.sheet-row` and `.sheet-value` overflow (a play-test of a fifth edition game)
7. **Five "Open" buttons with one name** (fixed): a library row's Open, Edit and Remove are named by their character, "Open Isolde Marr"

## Suggestions, best value for effort first

1. **The budget a step spends, at the step's head** (page). On point buy, "Ability points 0 of 27" is at the top of the sheet column, and the sheet scrolls to the abilities group, so it is off screen. Show it at the step's head, sticky: "Points left: 3 of 27". Others in the top bar beside Saved
2. **Bring what changes to the eye** (page). On Armour, Fighting style and Race, what the choice changes is not on screen. A "This changes" strip of the two to four rows which differ, from the preview already worked out, under the options or at the top of the sheet
3. **No figure while drafting until a slot step** (content, or the page). An empty figure is the first thing on eight of eleven steps, 400 pixels tall. The wizard's design has three small slot boxes
4. **No 10 and +0 for scores not yet given** (content or page). Before Ability scores, every card says 10, +0 and Save +2, which a player reads as real. "To choose", as the design has
5. **What the race adds, during point buy** (content; fixed). The cards show Constitution 15, which Finish makes 17. A fifth edition player buys around the racial bonus. A fifth edition game now works each score out from the base score given and the race, so the cards show 17 as soon as both are chosen (a play-test of a fifth edition game)
6. **A header line** (content and page): "Hill dwarf Fighter 1 · Soldier · HP 14/14 · AC 19" under the name. Hit points are the fourth box down, labelled "Hit points" twice
7. **No red for the normal state** (page, fixed for point buy): "Needs 1 point, with 0 points left" was red on four abilities. A raise blocked only by a spent budget is now quiet
8. **Pack the ability cards** (page). Constitution's card is 60% empty, in a row with Intelligence. Rows of their own height, or two cards a row on a phone
9. **Dim and sort what cannot be taken** (page). On Skills, 11 of 18 say "Not a Fighter skill." and look as clickable as the rest. Under "Not for a fighter", folded
10. **Tabs which do not apply** (content; fixed). A fighter's Spells shows "Save DC 9, Attack +1, 1st level slots 0 of 0". Inventory says "Pack: None" while she wears chain mail and holds a sword and shield. The Spells page now shows only for a character with a cantrip or a spell, with no slots for one with none, and Inventory lists what is worn and held
11. Smaller:
    * "Fighting style New step" wraps over two lines in the steps (page; fixed, "New step" is on a line of its own)
    * The library sheet's key promises "Ask how it was worked out", but nothing explains there (page; fixed)
    * On a phone, the figure takes a whole screen; cap its height (page and theme; fixed, the picture is at most 10rem wide)
    * Disabled Next and Finish still look enabled (a play-test of a fifth edition game)
    * "−" is a hyphen on the point-buy buttons, and a disabled one looks like an active one (page; fixed)

## One column for the step and the sheet

Built as below, except that every budget is in the bar, rather than the step's own at its head, and the strip shows every value a choice changes, not only the lit group's (see The sheet model in docs/engine/sheets.md). Suggestions 1 and 2 are built with it.

Do it, but not as a plain stack, which trades half a screen of space for previews always below the fold.

* **The step first, at its own height.** Options two or three a row. Long lists, Skills and Weapon, scroll inside a box of at most about 55% of the screen, with Back and Next held under it
* **Then what this changes**: the lit group's changed rows only (suggestion 2), so a preview is always in sight
* **Then the whole sheet, three columns as in the library**, opening on the lit group
* **Budgets in the top bar**

So the wizard's sheet and the library's are the same layout, and that layout is the best thing in the product. The steps stay on the left. Most of it is the page's.

Screenshots were kept outside the repository.
