# Why the play-tests keep finding more

A review, on 2026-12-10, of the play-tests' own logs, to answer one question: why does every play-test find more problems, when each batch fixes what the last one found? It reads 33 logs, from 2026-11-23 to 2026-12-09, against the git history of the same days.

## How it was done

* **The logs** are in `<records>/playtest/`, outside the repository: mvp49 (five logs, one session), mvp49-short, mvp51, mvp50, giving, mvp55-56, preact, preact2 and preact3, dod-1202 (table and workshop), temple-perf (GM and two players), dod-1204 and dod-1205 (table and workshop each), mvp59 (two designs), greywater, and still-1209 (GM and two players)
* **Each finding**, about 1,500 in all, was put in one class by three agents, each reading a stretch of days, and checked against earlier logs by searching them, and against the commits between:
  * **New feature**: about something built since the last play-test of that part of the page
  * **Repeat**: already in an earlier log, and still there
  * **Regression**: worked in an earlier log, or a commit fixed it, and it is broken now; or a fix broke what was beside it
  * **New lens**: an old problem seen only because the brief looked a new way: a phone, a laptop at 1366 by 768, a screenshot-only critic, a newcomer, measuring pixels
  * **Old, unseen**: long-standing, but no play-test had gone that way before: a new scenario, class or path
  * **Rules**: a fifth edition game against SRD 5.2.1, not the page
* **The counts are by hand**, good to about 10 to 15 per cent. Where new feature and old unseen meet, the line is soft. A repeat may be a fix which had not reached the stack yet: the logs do not say which commit they played

## Verdict

**Charming is not mostly getting worse. Each play-test looks at new ground, looks in a new way, and meets the same few problems with the screen again.** Regressions, things which worked and then broke, are few.

| Class | 11-23 to 11-29 | 12-01 to 12-03 | 12-04 to 12-09 |
|---|---|---|---|
| New feature | most | about 10% | about 28% |
| Old, unseen | many | about 27% | about 24% |
| Repeat | about 25% | about 30% | about 21% |
| Regression | a few | about 7%, most from the Preact redraw | 0 to 5 findings |
| New lens | phone, laptop | about 8% | about 11%; 30 to 50% of still-1209 |
| Rules | about 10% | about 11% | about 6% |

## Why

### 1. Every play-test is a different mix

Each one changes the scenario, the screen size, the person, or the feature: a fifth edition scenario on live data, a fifth edition scenario with a player on a phone, the workshop with a GM new to it, overland travel at 1920 by 1080. About half of each test's findings are new features or old paths nobody had tried before. The logs of greywater, mvp59 and the workshop are 70 to 85 per cent new features.

Meanwhile the page grows fast. From 2026-12-01 to 2026-12-09 there were 50 to 96 commits a day, and from 2026-12-06 to 2026-12-10 about 15 batches (lhf10 to lhf25) of about five branches each were merged. A play-test samples a small part of what changed.

### 2. A fixed set of problems with the screen comes back every time

These are each in four logs or more:

* **The map moves under the pointer**: in every log from mvp49 to temple-perf, fixed in part on 2026-12-04, and measured again on 2026-12-09
* **The map's frame half empty**, the beige half: preact, temple-perf, dod-1204, dod-1205, still-1209. "The beige half still so from 2026-12-04" (dod-1205, player A)
* **Dismiss is named "Put the message away"**: from preact2 (12-01) to still-1209, nine days
* **The invitation is a 64-character code**, and closing it closes People: from mvp49 to still-1209
* **"Waiting for the GM: 1 round requested"**, not explained outside a fight: from mvp49's newcomer (11-23) to still-1209
* **A reminder titled "reached seen"**, or "reached a place with a trigger": from dod-1202's workshop to still-1209
* **Add to the world in program words**: 2,6xx entries and a JSON field, in mvp49, mvp50, mvp51, giving, dod-1202

These are screen-wide, so any scenario at any size meets them, and they count again in every log.

### 3. Some fixes move a problem rather than end it

The map moving is the clearest case:

* 2026-12-03: a bar above the map pushed it down
* 2026-12-04: notices and To hand moved to a band held at the foot of the screen
* 2026-12-09: the band covers the creature just chosen ("the creature I had just chosen vanished under its own bar"), and End turn moves by 179 and 202 pixels
* The header growing on a player's turn drops the map **26 pixels**, the same number in dod-1204 (player A, #82) and still-1209 (player A, #14), after the "one row of header" fix `9754808c`
* The phone's Actions overlay (lhf24-player) opens by itself and a tap ended Tamsin's turn (still-1209, player B, #16 and #23), where dod-1205 had called the layout before it "much better"

**One cause stood out: the stylesheet.** It was one file of 11,570 lines, `style.css`, changed by 64 commits from 18 merges between 2026-12-04 and 2026-12-10, and the batches added their rules at its end. On 2026-12-09 the merge of lhf24-workshop met lhf24-player's rules there and dropped a `}` after `.not-now strong`. A browser which nests CSS read every rule after it as inside `.not-now strong`, so they matched nothing: Show me's red outline (`.gd-marked`), the fight commands beside a creature, as Yield (`.fight-commands`), and End fight's list. No page test or play-test saw it.

### 4. The page's tests cannot see what the play-tests see

`web-tests/` plays its own small games, `duel`, `pocket` and `tryout`, as a fifth edition game and its scenarios are not in the image. The play-tests play a fifth edition scenario. still-1209's brief says so: "The page tests' small maps do not reproduce it." Fixes which passed their tests and were not seen working at the table:

* **Check's warning of a trap made again**: dod-1205's workshop, "Checked: no errors ... No warning"
* **Layers keeps the map's height**: still-1209, the GM #47 and player A #32
* **Focus stays where the player acted**: still-1209, the GM #23 and player B #19
* **A seat's hit points** (12-01): right for an empty seat, then "`hp_method` is already full" for a seat with a pre-made character, the next day

### 5. Looking harder finds more of what was there

Each brief has added a way of looking: the UX specialist (2026-11-22), the phone and the laptop sizes, a critic who reads only the pictures, measuring time, then measuring pixels and aiming clicks (2026-12-09). Each raised the count. In still-1209, 30 to 50 per cent of findings were old behaviour, found because it was measured.

## What is getting better

* **Blockers are fewer**: mvp51 had about 12; dod-1205, mvp59 and greywater none; still-1209's three all come from the new phone overlay
* **A fifth edition game's rules fixes held in play**: one spell slot a turn, Ovin's Spellcasting, hit dice after a rest, Put on and Take off (dod-1205)
* **More is done well**: each log notes more that works

## What to do

* **The stylesheet in parts: done.** It is now `crates/charming-rpg-server/web/style/`, 24 parts, each an area of the page and none over 1,000 lines, joined by `build.rs` in the order of their names and served as one `style.css`. A test holds each part to closing every rule it opens, which the dropped `}` fails, and stylelint reads each part before every commit (`scripts/check-css.sh`), for a rule left open, an unknown property or value, or a property said twice; the stylesheet had no linter before. What batches had added at its end, in the order added, is in the parts for its areas, but for prose and the phone, which are areas of their own. Each of the 101 rules moved was checked against every rule it moved past: none matches the same element with the same property at the same specificity, so the page looks as it did
* **Linters for the rest: done.** Before, nothing read the page's 46,000 lines of scripts, the shell scripts or the Python before a commit. ESLint now reads the page's scripts and tests (`scripts/check-js.sh`), shellcheck the shell scripts and ruff the Python, each for mistakes only. They found leftovers, a function never called since it was written, and a bug in `scripts/test.sh`: it set `GROUPS`, which bash will not let be set, so it named the groups as "1000". ESLint does not find a name imported which its module does not export, unless it is also unused; the page then fails to load, which the page's tests see
* **A page test of something the size of the scenario**, at 1366 by 768 and 390 by 844, which fails if the map moves when something arrives, as still-1209's `measure.js` measures. Its content would be the tests' own, under CC BY, not a fifth edition game
* **A fix the table feels is done when a play-test has seen it work.** Each log now says the commit it played, from `scripts/playtest/pw.mjs <who> version`, as the play-tester's instructions ask, so a repeat can be told from a fix not yet on the stack
* **A short list of what is still so**, checked first by every play-test, so the problems which come back are counted apart from what is new
* **One owner of the shared layout in each batch**, the map's frame and what sits above and below it, so parallel branches do not move the same pixels
