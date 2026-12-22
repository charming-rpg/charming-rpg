# Sheets

Part of [How a World Runs](../../ENGINE.md), which lists every section.

A sheet is the game system's own layout of a character, or of any entity: pages, groups and reusable components (see Sheets and Forms in docs/dsl/sheets.md). The engine works a sheet out; how the page draws it, and themes, are in Sheets and themes in PAGE.md, and the protocol in Sheets in docs/API.md.

## The sheet model

The engine works a sheet out for one viewer into a **sheet model**: a tree of pages, groups and components, each value worked out from its expression, with who may see it, how to explain it, where it came from (its `source`, the entity's name and type, which the theme colours by type), its `mark`, and what can be done with it. A client is sent one page at a time, so a large sheet is not sent whole (see Sheets in docs/API.md).

* **Every value has a path**, from its page and group, e.g. `character/abilities/INT/Arcana`, by which it is explained, previewed and marked (see Sheets in docs/dsl/sheets.md). An entry of a list or chips names an entity as `e<id>` (a preview's, as the one alike it, see The sheet in character creation)
* **A sheet changes nothing itself.** Every change it offers is an action, a command, an ask or an edit, on the Timeline as any other
* **Visibility** holds for each value as for an attribute: one reading what the viewer may not see shows `?`, and a part whose `visible` says no is left out
* A view whose process or view names a sheet shows that sheet: a choice process naming a view which shows a sheet has that sheet beside its steps

## Forms and places

The language of forms and places is in Forms in docs/dsl/sheets.md; this is how the engine works one out.

* **A form for a viewer**: the engine works out the form asked for, for one viewer and one place. The form drawn is the one asked for, or for a `card` the sheet's `line` where it has no card, or none. Where none is drawn, a line or a card is the entity's name and `summary`, and a badge is nothing. A badge's chips are its first three
* **Which sheet**: a type has at most one sheet, and an entity is drawn by the nearest on its type's chain. A view names its sheet, and the page's `look` uses the first view for an entity's type
* **Its values have paths**, from the form, e.g. `line/stat-2`, and are explained as a page's are, in the place they were drawn, with who acts and the action for a card (see Forms in docs/API.md)
* **The turn order's place**: `slot` counts from 0; `up` is the slot whose turn it is; `next`, the slot on deck, is the slot after the one up, round to the first, and the first once the round is over; `initiative` is what the slot rolled
* **Who acts**, in `hover` and `target`, where it is not given, is the viewer's character, or for the GM the one whose turn it is
* **What a player is given**: each form as that player may see it, by `visible`, so one form gives players "Bloodied" and keeps numbers from them. The GM may ask for the forms as a character's player is given them, as a table display shows them (`?as=`, see docs/API.md)

## Help and Explain

Every value on a sheet carries a tooltip and can be explained:

* **The tooltip** is the component's `help`, a text template. With none, it is the attribute's `short` and `help`, where the value is one attribute
* **Explain** works a cell out as reading it does, and notes what it read, as for a derived attribute (see Explain in docs/engine/explain.md), keyed by the cell's path: "Arcana +5: Intelligence +3, trained +2". The engine knows what each expression reads (see Language limits 6 in docs/dsl/language-rules.md), so any value on a sheet can be explained. Visibility of each read holds as for an attribute. A value showing a single attribute is explained as that attribute
* A value of a draft's sheet is explained by its path too, in the module and by the server (see Drafts in docs/API.md)

## What can be done

* A `list`'s `action` names an action, with the entry as an input: `action = cast { spell = each }`. Each entry gets a button, with the engine's own `unavailable` reason when it cannot be taken. An action with `ability` is listed once for each ready ability, with the ability as `source`, and any action once for each option of its first input, so the entry's button is the action option whose `source` or first input is the entry. Choosing it starts the action as the play page does, asking for what is still wanted (see Several inputs in docs/dsl/actions.md)
* An `actions` component lists chosen actions as buttons: `action "hold" { action = equip  inputs = { item = subject.pack[0], slot = "focus" } }`, each with why not when it cannot be taken. For the GM, it can offer commands and asks too (see Asking and answering in docs/engine/gm.md)
* Dice are rolled from a sheet only through an action

## Notes

Text a player writes, such as notes, is an attribute which says who may write it:

```hcl
attribute "NOTES" {
  type       = string
  default    = ""
  written_by = "player"
  visible    = viewer == self            # its player, and the GM
  hidden     = true                      # not in the attributes panel
}
```

* **`written_by = "player"`** lets the entity's player write it, as well as the GM. Nothing else can be written so. A description everyone sees can be written by the player the same way, if the system says so
* **Writing it is an edit**, on the Timeline as `Edited`, with `by`, the character whose player wrote it, as a GM's edit is (see GM edits in docs/engine/gm.md). Explain says "written by Ash's player"
* **It is plain text**, held so by the engine however it is sent, as another client may not show it as text, and the world's record carries what was kept (`crates/charming-rpg-engine/src/written.rs`): at most 20,000 characters; new lines and tabs, a new line sent as `\r\n` or `\r` kept as `\n`, and no other control character; and no markup, which is a `<` starting a tag, a closing tag, a comment or a declaration (`<b`, `</`, `<!`, `<?`). A `<` before anything else is kept, as in "HP < 5" or "<3". What is refused says why in the attribute's label, e.g. "Notes is plain text, and `<b` would read as markup, which is not kept. Put a space after the `<`, or leave it out." Not built: a limit a game system sets for its own attribute
* **A library character's notes** are written by its owner in the library, one attribute at a time, held to the same rules, and nothing else of it is written so: a value the rules read stays as the rules made it, and a character made by them stays checked (`PUT /api/v1/characters/{character}/attributes/{attribute}`, see Character library in docs/API.md). Writing there is no edit, as a library character has no Timeline. A character in a world is written in the world, whose copy is the one played: the library's write goes to the world's copy, as an edit by its player on the Timeline, and not beside it, so the two never differ, whether or not a session has started, and between sessions as in one; taking it back brings what was written in play to the library, as it brings every value it gained (see Leaving a world in docs/engine/statuses.md)
* **It is drawn as Markdown by the page** (see Markdown in notes in PAGE.md): the text kept is what was written, so a client which draws no Markdown shows it as it is, and an export carries it as written. The engine reads no Markdown and keeps no HTML. A journal is the Event Log about its subject, made by the engine from the Timeline, and no user writes it, so it has no Markdown
* **Who reads it** is its `visible`, as for any attribute. A `text` component a player writes, or one not everyone can see, says who can see it, with an eye (`seen_by`). Text everyone reads and nobody writes has none
* A note is kept in the world, so it is in the world's record, its export and its chapters

## The journal

* `journal` lists the Event Log about its subject, as the viewer may read it: what it did, and what was done to it. The Timeline knows each entry's actor and what it changed, so "about" is a filter, not a new record
* An item's journal is where it has been: `journal { about = each }` in a detail, "Taken from the bone altar, round 14"
* Any client can ask for the same lines, and players may ask it (see Sheets in docs/API.md)

## One value fails one cell

* A value the engine cannot work out shows "—" in its own cell, and the rest of the sheet is shown. Why is listed once in the sheet model, for the GM and the author
* A process which shows a view of panels in place of a sheet does the same: a row whose value, words or list cannot be worked out shows "—", and the draft's `errors` say why, once each
* A draft whose first answer cannot be worked out at all is not kept, and the player is told the mistake is the author's, as the server's log is

## The sheet in character creation

A choice process names a sheet, and the pages of it to show (`sheet` and `sheet_pages`, see Choice processes in docs/dsl/choice-processes.md), so creation shows the same sheet as play, beside the steps. Every cell has a path, and the engine knows what each reads and what each step writes, so previews, blockers and changes are matched by cell.

* **What only a draft shows**: `drafting` is true in a sheet's expressions while its subject is a draft, so a group "Chosen so far" can have `when = drafting`, and a journal or death saves `when = !drafting`. `draft.left.<budget>` gives what is left of a budget, so a purse shows "88 of 100", not "Gold 0"
* **What is still to choose**: a value which cannot be shown, "—" or failing, because it reads what a step has yet to give, directly, through derived attributes, or through what a derived attribute's formula names where it cannot be worked out yet. It shows "To choose", linked to the step, where the step gives it, and "Needs Ability scores", the step's label, where it is worked out from one, such as a modifier. Of values handed out by an `assign` step, those not given yet are still to give; an option the step does not offer, by its `when`, is never given, so nothing waits on it. A value with a default, e.g. a purse of 0, shows its value. A group says it once, at the first such value; the rest show "—", and say it on pointing at them
* **Previews by cell**: pointing at an option, the page is worked out with it, in the module or by the server (`sheet_previews`, which works out several pages at once, and `POST /api/v1/drafts/{draft}/sheet/preview`). Only the cells which read what the option writes are worked out again, and each it changes has its value before as `was`. A stat, a track and a chip preview as well as a row. The draft with the option is worked out from the start, so a language or a weapon made early moves the numbers of what is made after it: each thing is named in the preview's paths as the one alike it before, of the same definition in the same slot or container, else of the same definition, the first as the first, and one with none alike as `new<id>`. So a language changes no weapon, a javelin bought is one javelin added, and a spear given back and bought again is no change
* **Just changed** and Explain are by cell, as previews are
* **Steps and groups find each other**: a group is filled by the steps whose values it reads, unless a step's `group` says otherwise, and the sheet model gives each group its `steps`. Problems mark the groups their steps fill
* **Review shows what finishing makes**: Review's sheet is the draft with `finish` done, on a copy, and then each level gained after it, as finishing makes the character: one made at a higher level, or opened again with its levels, shows them all. Each value finishing changes has `was`, and `because`, what `finish` read of things other than the character, e.g. "set when you finish, from High elf"
* **An `assign` step's `format`** says how its values are written: `"signed"` for modifiers, plain for scores
* Not built: what is in the way, marked by cell (blockers still name labels), and `detail` on a choose step (see Sheets: what is left in BACKLOG.md)
