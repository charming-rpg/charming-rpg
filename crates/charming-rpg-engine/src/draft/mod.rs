//! Drafts: characters being made (see Creation in docs/engine/characters.md).
//!
//! A draft is a list of choices, and everything else is worked out from them
//! by the functions here, against a short-lived world holding only the
//! character. They touch no storage or clock, so the server and the browser's
//! module run the same code. Only [`roll`] uses dice, and the browser never
//! calls it.

use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::dice::Dice;
use charming_rpg_dsl::expr::{BinaryOp, Expr, ExprKind};
use charming_rpg_dsl::model::{
    AssignOption, AssignStep, BudgetDef, ChoiceProcessDef, ChooseStep, EntityDef, GameDefinition,
    PanelKind, RequireDef, Revisit, RollStep, SheetDef, StepDef, StepKind, Unspent,
};
use serde::{Deserialize, Serialize};

use crate::eval::{Eval, Scope};
use crate::game::add_entities;
use crate::throw;
use crate::timeline::DieRecord;
use crate::view::format_value;
use crate::words::possessive;
use crate::world::{Entity, EntityId, Location, Value, World};

mod commands;
mod finish;
mod fit;
// A scenario's characters made by choices are worked out on the server,
// never in the browser, which has no scenario's entities
#[cfg(not(target_arch = "wasm32"))]
mod made;
mod options;
mod problems;
use problems::Problem;
// What a change of rules reaches in a character made: worked out by the
// server, never in the browser
#[cfg(not(target_arch = "wasm32"))]
mod reaching;
#[cfg(not(target_arch = "wasm32"))]
pub use reaching::{Allows, Reach, StepReach, reaching};
// Which tables, definitions and functions a draft reaches: only the server
// cuts a game, so the browser's module has no code for it
#[cfg(not(target_arch = "wasm32"))]
mod reach;
#[cfg(not(target_arch = "wasm32"))]
pub use reach::Reached;
mod sheet;
mod view;
mod work;
pub(crate) use work::{add_definition, grant};

pub use commands::*;
pub use finish::*;
pub use fit::{Fit, asks_of_characters, fit, fit_of_library};
#[cfg(not(target_arch = "wasm32"))]
pub use made::*;
pub use options::*;
pub use sheet::*;
pub use view::*;
pub(crate) use work::*;

/// At most this many options come at once.
pub const PAGE_SIZE: usize = 24;

/// A choose step with more options than this lists them sorted, by group then
/// name; the page offers a search at the same number.
pub const SORTED_ABOVE: usize = 12;

/// A choice made in one step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Choice {
    Text(String),
    /// Values given, by attribute. A value handed out from a list may not be
    /// given yet.
    Values(BTreeMap<String, Option<Decimal>>),
    /// Definitions picked, in the order they were.
    Picked(Vec<String>),
    /// A picture of the player's own library, by its id there: the
    /// character's portrait. The server checks it is theirs.
    Picture(String),
}

/// Dice rolled for a step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftRoll {
    /// The dice as they were rolled, or as the player last accepted them.
    pub dice: String,
    pub faces: Vec<i64>,
    /// Each die as the log says it: its number, or its symbols, e.g.
    /// `!4` for an explosion (see Dice in docs/dsl/dice.md).
    #[serde(default)]
    pub shown: Vec<String>,
    pub total: Decimal,
    pub rerolls_used: u64,
    /// One more roll is owed, as a change altered the dice, and was used.
    pub replaced: u64,
    /// Each throw, in the order rolled, for a step rolled several times.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub each: Vec<EachRoll>,
}

/// One throw of a step rolled several times.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EachRoll {
    pub shown: Vec<String>,
    /// Which dice count, by position: those not kept are dropped, e.g. the
    /// lowest of `4d6kh3`.
    pub kept: Vec<bool>,
    pub total: Decimal,
}

impl DraftRoll {
    /// What the step's attribute holds: the total, or for a step rolled
    /// several times, each total, highest first.
    fn value(&self, times: Option<u64>, in_order: bool) -> Value {
        if times.is_none() {
            return Value::Number(self.total);
        }
        Value::List(
            self.sorted(in_order)
                .into_iter()
                .map(Value::Number)
                .collect(),
        )
    }

    /// Each total, highest first, or in the order thrown.
    fn sorted(&self, in_order: bool) -> Vec<Decimal> {
        let mut totals: Vec<Decimal> = self.each.iter().map(|e| e.total).collect();
        if !in_order {
            totals.sort_by(|a, b| b.cmp(a));
        }
        totals
    }

    fn totals(&self, in_order: bool) -> Vec<String> {
        self.sorted(in_order)
            .iter()
            .map(Decimal::to_string)
            .collect()
    }
}

/// A character being made. Its seed comes with it, so what the dice would say
/// does not depend on what is chosen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub system: String,
    pub version: String,
    pub revision: u64,
    pub choices: BTreeMap<String, Choice>,
    pub rolls: BTreeMap<String, DraftRoll>,
    pub rng: u64,
    /// Steps the player has been to.
    pub reached: Vec<String>,
    /// What was rolled, and when a result was kept: append-only.
    pub log: Vec<String>,
    /// The character it changes, if it is an edit (see Editing a character in play in docs/engine/characters.md). The
    /// browser's module previews choices, which an edit's fixed steps and
    /// clashes do not change, so it is not sent there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub editing: Option<crate::edit::Editing>,
    /// The levels the character has gained, each an advancement's run, in
    /// order, replayed after creation; for a level's draft, the levels gained
    /// after it, replayed after it (see Advancement in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<Level>,
    /// A level being gained: this draft's choices and rolls are the run's,
    /// of the advancement's steps, and this is the character it advances,
    /// its creation and its levels, replayed first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<Box<Draft>>,
    /// The design it is made for, in the workshop, and the entity there it
    /// makes or changes: finishing writes it into the design, not to a
    /// library (see For a design in docs/page/making-a-character.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub design: Option<ForDesign>,
    /// The Content Layers it is made with, by id, under any scenario, in
    /// order, e.g. a table's homebrew species (see Content Layers in
    /// DSL.md). The module is given the game system with them already.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub layers: Vec<String>,
    /// The world whose seat it is made for, by id: it is worked out by that
    /// world's own game, so its scenario's rules and patches reach it (see
    /// Characters fitting a scenario in docs/dsl/scenarios.md). Left off
    /// when it is finished, so a library character is in no world. The
    /// module is given that world's rules, as it is the layers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub world: Option<String>,
}

/// A design a draft is made for, and the key of the entity it makes or
/// changes, or none for a new one, keyed by its name as it finishes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ForDesign {
    pub design: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<String>,
}

/// One level gained: an advancement's choices and rolls (see Advancement in docs/engine/characters.md).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Level {
    pub choices: BTreeMap<String, Choice>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub rolls: BTreeMap<String, DraftRoll>,
}

impl Draft {
    /// Whether this step cannot be changed: it is `revisit = "never"`, and
    /// this is an edit (see Editing a character in play in docs/engine/characters.md). A level being gained is new, so none
    /// of its steps is fixed yet (see Advancement in docs/engine/characters.md).
    pub fn fixed(&self, step: &StepDef) -> bool {
        self.editing.as_ref().is_some_and(|e| {
            // A portrait is not changed by an edit: it is the library's
            // card's to change, or the world's (see A character's portrait
            // in docs/engine/characters.md)
            !e.gaining && (step.revisit == Revisit::Never || matches!(step.kind, StepKind::Picture))
        })
    }

    /// This draft without the pictures chosen in it, as a library keeps the
    /// choices a character was made from: its portrait is the character's
    /// own, kept beside them, and an id of a library's means nothing in
    /// another.
    pub fn without_pictures(mut self) -> Draft {
        self.choices
            .retain(|_, choice| !matches!(choice, Choice::Picture(_)));
        self
    }

    /// This draft in no world, as a library keeps the choices a character
    /// was made from: it was made for a seat, and is a library character's
    /// now (see Characters fitting a scenario in docs/dsl/scenarios.md).
    pub fn without_world(mut self) -> Draft {
        self.world = None;
        if let Some(base) = self.base.as_mut() {
            base.world = None;
        }
        self
    }

    /// A level kept, as a draft of its own choices and rolls, to find its
    /// problems: it is fixed as this draft is.
    fn kept_level(&self, level: &Level) -> Draft {
        Draft {
            system: String::new(),
            version: String::new(),
            revision: 0,
            choices: level.choices.clone(),
            rolls: level.rolls.clone(),
            rng: 0,
            reached: Vec::new(),
            log: Vec::new(),
            editing: self.editing.clone().map(|mut e| {
                e.gaining = false;
                e
            }),
            levels: Vec::new(),
            base: None,
            design: None,
            layers: Vec::new(),
            world: None,
        }
    }
}

/// "1st", "2nd", "3rd", "4th", "11th".
fn ordinal(n: usize) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

/// Changing a fixed step is refused, saying why.
fn refuse_fixed(draft: &Draft, step: &StepDef) -> Result<()> {
    if draft.fixed(step) {
        return Err(DraftError::Refused(format!(
            "{} cannot be changed once the character is made",
            step.label
        )));
    }
    Ok(())
}

/// What a value in the sheet or a budget has now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SheetRow {
    /// The attribute it shows, which can be explained, or none for a list
    /// (see Explain in docs/engine/explain.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    pub label: String,
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetView {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    pub left: String,
    pub total: String,
    /// `left` and `total` as the budget's `show` writes them, if it has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_shown: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_shown: Option<String>,
    pub unspent: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProblemView {
    pub step: String,
    pub label: String,
    pub text: String,
    /// Adding a level puts it right, so it does not stop one being added.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub level: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollView {
    pub dice: String,
    pub unit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<DraftRoll>,
    /// Nothing is rolled yet.
    pub due: bool,
    /// The dice have changed since: keep this, or roll once more.
    pub stale: bool,
    pub rerolls_left: u64,
    /// Its totals are kept in the order thrown, not highest first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ordered: bool,
}

/// What a step is, as the page draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepViewKind {
    Text,
    Assign,
    Choose,
    Roll,
    /// The character's portrait.
    Picture,
    /// The engine's own last step.
    Review,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepView {
    pub id: String,
    pub label: String,
    pub kind: StepViewKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    pub reached: bool,
    /// It has started to apply since the player went by.
    pub is_new: bool,
    /// Everything wrong here.
    pub problems: Vec<String>,
    /// Those which stop Next, not only Finish.
    pub unfinished: Vec<String>,
    pub groups: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// A `picture` step's answer: the id of the library's picture chosen,
    /// if one is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
    /// What a `picture` step offers of the game system's own pictures, as
    /// the draft is now (see A character's portrait in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offered: Vec<PictureOffer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// A `text` step's answer may have several lines, drawn as Markdown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiline: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Vec<String>>,
    /// How the page writes an `assign` step's values: `signed` for
    /// modifiers, e.g. +2; plain if it does not say, e.g. a score of 15.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chosen: Option<Vec<String>>,
    /// What the step's `default` would have started it with, and the player
    /// chose without (see Choice processes in docs/dsl/choice-processes.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken_off: Vec<String>,
    /// What is chosen instead of what `taken_off` lists, by name, left out
    /// where nothing is taken off or nothing chosen.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taken_for: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roll: Option<RollView>,
    /// Whether an edit may change it: `always`, `gm` or `never`.
    #[serde(default)]
    pub revisit: String,
    /// What the scenario says of this step's options, each rule's reason in
    /// order, requirements and preferences (see Characters fitting a
    /// scenario in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenario: Vec<String>,
    /// It cannot be changed in this edit (see Editing a character in play in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fixed: bool,
    /// The budgets its choices spend, by id, so the page can show what is
    /// left of them with the step, e.g. gold while buying.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spends: Vec<String>,
    /// A `choose` step whose options can be chosen more than once.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    /// For an `assign` step with `suggest`: a value for each option, by
    /// attribute, which "Choose for me" gives.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggested: Vec<(String, String)>,
}

/// Everything the page needs about a draft (see Drafts in docs/API.md), but its
/// options.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftView {
    pub revision: u64,
    pub system: String,
    pub name: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
    pub steps: Vec<StepView>,
    pub budgets: Vec<BudgetView>,
    pub sheet: Vec<SheetRow>,
    pub problems: Vec<ProblemView>,
    /// Where it goes against what its scenario prefers, in words: allowed,
    /// and seen by the GM (see Characters fitting a scenario in
    /// docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub against: Vec<String>,
    pub can_finish: bool,
    pub log: Vec<String>,
    /// The `sheet` shown beside the steps, if the process names one in
    /// place of a view; `sheet` is then empty (see The sheet in character creation in
    /// docs/engine/sheets.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// Why any value in `sheet` could not be worked out, and shows "—", for
    /// the author: one line each (see One value fails one cell in docs/engine/sheets.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// What stands in the way of an option.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Blocker {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    pub budget: bool,
}

/// One way to change a value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Move {
    /// The value it would give.
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    pub blocked_by: Vec<Blocker>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionView {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// A picture of it, in its game system's `art` folder: its definition's
    /// `image`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// How far down the picture its subject is, a percentage: where it is
    /// cropped, its definition's `image_focus`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_focus: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
    pub chosen: bool,
    /// Chosen, but no longer allowed.
    pub invalid: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    pub blocked_by: Vec<Blocker>,
    /// What the scenario says of it, if the scenario prefers options like
    /// it: it is listed first, and marked (see Characters fitting a
    /// scenario in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preferred: Option<String>,
    /// For `assign`: its value and how it can move.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raise: Option<Move>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lower: Option<Move>,
    /// For a list of values: those given to something else.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken: Option<Vec<String>>,
    /// Unavailable only as the step has all it can take, which one pick
    /// replacing another is allowed past.
    #[serde(skip)]
    pub full: bool,
    /// The option drawn by its game's `card` form, where its type's sheet
    /// has one (see An option drawn by its game's card in ENGINE.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<Box<crate::sheet::FormModel>>,
    /// For a step with `repeat`: how many of it are chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionsPage {
    pub revision: u64,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
    pub options: Vec<OptionView>,
}

/// What the player is asking to choose in a step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    Text {
        text: String,
    },
    Value {
        id: String,
        value: Decimal,
    },
    Picked {
        chosen: Vec<String>,
    },
    /// A picture of the player's library, or none, for later.
    Picture {
        asset: Option<String>,
    },
}

/// One of the game system's own pictures a `picture` step offers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PictureOffer {
    /// What the draft keeps and the character's portrait is: `art:` and the
    /// file's name, which no library picture's id can be.
    pub id: String,
    /// The file in the game system's `art` folder.
    pub image: String,
    /// What it is of: the name of what was chosen, or the file's own.
    pub label: String,
}

/// The id of a game system's picture as a portrait, e.g. `art:rogue.webp`.
pub const ART_PREFIX: &str = "art:";

/// A choice which another took off, as it could no longer be made: the
/// step, its label, and what was chosen there, by name (see Changing your mind in docs/engine/characters.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakenOff {
    pub step: String,
    pub label: String,
    pub chosen: Vec<String>,
}

/// What a choice would make of the budgets and the sheet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preview {
    pub budgets: Vec<(String, String)>,
    pub rows: Vec<(String, String)>,
}

/// Something in a character taken from its draft (see A finished character).
/// Two are the same thing if they differ only in `from_name`, `used`,
/// `values`, `of_holder` and `inside`, which are its state, not which it is.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HeldItem {
    pub definition: String,
    /// The slot or container it is in, or for an ability, its kind (see
    /// Abilities chosen as a character is made in docs/engine/characters.md).
    pub holder: String,
    /// For an ability, the slot or container holding what it came from, if
    /// the character holds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// In a container, which of what it holds: its definition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_item: Option<String>,
    /// What it came from, by name, if the character does not hold it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_name: Option<String>,
    /// For an ability, the uses spent since it last recovered.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub used: u64,
    /// For an ability a draft finished with, whether it is ready as that
    /// character is made, so an edit can say which a level readies (see
    /// Advancement in ENGINE.md). Not kept: a library's order readies.
    #[serde(skip)]
    pub ready: Option<bool>,
    /// The values it holds of its own which a new one of its definition
    /// would not, by attribute, as the game declares them: whether it is
    /// attuned, its charges. They go with it into the next world (see
    /// Taking a character back in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
    /// Besides those, the attributes which named the character holding it, which
    /// name its seat in the next world, as that is who holds it there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub of_holder: Vec<String>,
    /// What it holds of its own, a bag's contents, each with the slot or
    /// container of this item it is in as its `holder`, and its own contents
    /// in turn (see Leaving a world in docs/engine/statuses.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inside: Vec<HeldItem>,
    /// A companion of the character, not something it holds: an entity
    /// commanded by it, which goes with it. Its `holder` is empty, and
    /// `of_holder` names the attribute which says whose it is (see Companions
    /// in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub companion: bool,
}

/// Whether a value names an entity, which means nothing outside its world.
pub(crate) fn names_an_entity(value: &Value) -> bool {
    match value {
        Value::Entity(_) => true,
        Value::List(items) => items.iter().any(names_an_entity),
        Value::Object(fields) => fields.values().any(names_an_entity),
        _ => false,
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

impl PartialEq for HeldItem {
    fn eq(&self, other: &Self) -> bool {
        self.definition == other.definition
            && self.holder == other.holder
            && self.from == other.from
            && self.from_item == other.from_item
            && self.companion == other.companion
    }
}

impl HeldItem {
    /// This item and every item inside it, in turn, outermost first.
    #[must_use]
    pub fn with_inside(&self) -> Vec<&HeldItem> {
        let mut all = vec![self];
        for item in &self.inside {
            all.extend(item.with_inside());
        }
        all
    }

    /// An item as a library keeps it, with what is inside it, or none and its
    /// name left behind, if it comes from no definition or is in no slot.
    /// `bag` names what it is inside, if anything.
    pub(crate) fn kept(
        game: &GameDefinition,
        world: &World,
        seat: EntityId,
        item: &Entity,
        bag: Option<&str>,
        left_behind: &mut Vec<String>,
    ) -> Option<HeldItem> {
        let eval = Eval::new(game, world);
        let held = item.definition.clone().zip(
            item.location
                .as_ref()
                .and_then(|l| l.holder().map(String::from)),
        );
        let Some((definition, holder)) = held else {
            let name = eval.name_or_error(item.id);
            left_behind.push(match bag {
                Some(bag) => format!("{name}, in {bag}"),
                None => name,
            });
            return None;
        };
        let mut kept = HeldItem {
            definition,
            holder,
            ..HeldItem::default()
        };
        kept.keep_values(game, world, seat, item, left_behind);
        let name = eval.own_name(item.id);
        kept.inside = world
            .contents(item.id)
            .filter_map(|inner| HeldItem::kept(game, world, seat, inner, Some(&name), left_behind))
            .collect();
        Some(kept)
    }

    /// A companion as a library keeps it: what it is, the values it has of
    /// its own, and what it holds. It is held nowhere (its `holder` is
    /// empty), and the attribute naming its commander is kept as `of_holder`,
    /// to name the seat which takes it (see Companions in docs/engine/characters.md).
    /// None for what comes from no definition, its name left behind.
    pub(crate) fn companion(
        game: &GameDefinition,
        world: &World,
        seat: EntityId,
        companion: &Entity,
        left_behind: &mut Vec<String>,
    ) -> Option<HeldItem> {
        let Some(definition) = companion.definition.clone() else {
            left_behind.push(Eval::new(game, world).name_or_error(companion.id));
            return None;
        };
        let mut kept = HeldItem {
            definition,
            companion: true,
            ..HeldItem::default()
        };
        kept.keep_values(game, world, seat, companion, left_behind);
        let name = Eval::new(game, world).own_name(companion.id);
        kept.inside = world
            .contents(companion.id)
            .filter_map(|inner| HeldItem::kept(game, world, seat, inner, Some(&name), left_behind))
            .collect();
        Some(kept)
    }

    /// The values an item holds which a new one of its definition would not,
    /// kept on `self`. One which names its holder is kept as that, and one
    /// which names anything else is left behind, as it means nothing outside
    /// its world.
    fn keep_values(
        &mut self,
        game: &GameDefinition,
        world: &World,
        seat: EntityId,
        item: &Entity,
        left_behind: &mut Vec<String>,
    ) {
        let eval = Eval::new(game, world);
        let scope = Scope::of_self(Some(item.id));
        let definition = item.definition.as_deref().and_then(|d| game.definition(d));
        for (name, value) in &item.stored {
            let written = definition
                .and_then(|d| d.values.iter().find(|(n, _)| n == name))
                .map(|(_, v)| v);
            let new = written
                .or(game.default_of(&item.entity_type, name))
                .and_then(|expr| eval.eval(expr, &scope).ok());
            if new.as_ref() == Some(value) {
                continue;
            }
            if *value == Value::Entity(seat) {
                self.of_holder.push(name.clone());
                continue;
            }
            if names_an_entity(value) {
                let shown = eval.value_text(value);
                left_behind.push(format!(
                    "{} {name}, which is {shown}",
                    possessive(&eval.own_name(item.id))
                ));
                continue;
            }
            self.values.insert(name.clone(), value.clone());
        }
    }

    /// An ability as a character keeps it: what it is, where its source is,
    /// or the source's name, and the uses spent (see Abilities chosen as a character is made in docs/engine/characters.md).
    pub(crate) fn ability(
        game: &GameDefinition,
        world: &World,
        owner: EntityId,
        known: &crate::world::Known,
    ) -> Option<HeldItem> {
        let kind = world.entity(known.id)?.entity_type.clone();
        let owner_type = &world.entity(owner)?.entity_type;
        let mut item = HeldItem {
            definition: known.ability.clone(),
            holder: kind,
            used: known.used,
            ..HeldItem::default()
        };
        let source = known.source.and_then(|s| world.entity(s));
        let held = source.and_then(|s| match &s.location {
            Some(Location::Held {
                parent,
                holder: Some(holder),
            }) if *parent == owner => Some((holder.clone(), s)),
            _ => None,
        });
        match (held, source) {
            (Some((holder, s)), _) => {
                if game.slot_of(owner_type, &holder).is_none() {
                    item.from_item = s.definition.clone();
                }
                item.from = Some(holder);
            }
            (None, Some(s)) => item.from_name = Eval::new(game, world).name(s.id).ok(),
            (None, None) if !known.source_name.is_empty() && known.source.is_some() => {
                item.from_name = Some(known.source_name.clone());
            }
            (None, None) => {}
        }
        Some(item)
    }

    /// What it came from, held by `owner`, if anything: the one in the
    /// slot, or in the container, the first of its definition.
    pub(crate) fn source_in(&self, world: &World, owner: EntityId) -> Option<EntityId> {
        let holder = self.from.as_deref()?;
        let mut held = world.held(owner, holder);
        match &self.from_item {
            Some(d) => held.find(|e| e.definition.as_deref() == Some(d.as_str())),
            None => held.next(),
        }
        .map(|e| e.id)
    }
}

/// A character made from a draft, as a library holds it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finished {
    pub name: String,
    pub entity_type: String,
    pub attributes: BTreeMap<String, Value>,
    pub items: Vec<HeldItem>,
    /// The picture its `picture` step chose, by its id in the player's
    /// library, if it chose one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<String>,
}

/// Why a request was refused, or could not be worked out.
#[derive(Debug, Clone, PartialEq)]
pub enum DraftError {
    /// The game's rules say no: say so to the player.
    Refused(String),
    /// The game system cannot do this at all.
    Broken(String),
}

impl std::fmt::Display for DraftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DraftError::Refused(m) | DraftError::Broken(m) => f.write_str(m),
        }
    }
}

type Result<T> = std::result::Result<T, DraftError>;

fn broken(e: impl std::fmt::Display) -> DraftError {
    DraftError::Broken(e.to_string())
}

/// A number past what the game can hold, which only content can cause:
/// what it was, and where to look.
fn too_large(what: &str) -> DraftError {
    broken(format!(
        "{what} is too large to work out; the game system's budget totals or costs are far larger than a character needs"
    ))
}

fn process(game: &GameDefinition) -> Result<&ChoiceProcessDef> {
    game.choice_process
        .as_ref()
        .ok_or_else(|| broken(format!("{} has no character creation", game.system.name)))
}

fn advancement(game: &GameDefinition) -> Result<&ChoiceProcessDef> {
    game.advancement
        .as_ref()
        .ok_or_else(|| broken(format!("{} has no advancement", game.system.name)))
}

/// The process a draft goes through: an advancement, for a level being
/// gained, or creation.
fn process_of<'g>(game: &'g GameDefinition, draft: &Draft) -> Result<&'g ChoiceProcessDef> {
    match draft.base {
        Some(_) => advancement(game),
        None => process(game),
    }
}

/// A new draft, with its seed.
pub fn new_draft(game: &GameDefinition, seed: u64) -> Result<Draft> {
    let first = process(game)?.steps.first().map(|s| s.id.clone());
    Ok(Draft {
        system: game.system.id.clone(),
        version: game.system.version.clone(),
        revision: 1,
        choices: BTreeMap::new(),
        rolls: BTreeMap::new(),
        rng: seed,
        reached: first.into_iter().collect(),
        log: Vec::new(),
        editing: None,
        levels: Vec::new(),
        base: None,
        design: None,
        layers: Vec::new(),
        world: None,
    })
}

/// A level for a character made from `made_from`: a draft of the
/// advancement's steps, which replays the character first (see Advancement in docs/engine/characters.md).
pub fn new_level(game: &GameDefinition, made_from: &Draft) -> Result<Draft> {
    let first = advancement(game)?.steps.first().map(|s| s.id.clone());
    let mut base = made_from.clone();
    base.editing = None;
    base.base = None;
    base.design = None;
    Ok(Draft {
        system: game.system.id.clone(),
        version: game.system.version.clone(),
        revision: 1,
        choices: BTreeMap::new(),
        rolls: BTreeMap::new(),
        rng: made_from.rng,
        reached: first.into_iter().collect(),
        log: made_from.log.clone(),
        editing: None,
        levels: Vec::new(),
        base: Some(Box::new(base)),
        design: made_from.design.clone(),
        layers: made_from.layers.clone(),
        world: made_from.world.clone(),
    })
}

/// What the browser's module is given: a game system cut down to what a draft
/// reads, with no scenario, so nothing secret can reach it (see Drafts in
/// docs/API.md).
pub fn for_module(game: &GameDefinition) -> GameDefinition {
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut cut = module_lists(game);
    #[cfg(not(target_arch = "wasm32"))]
    reach::cut(&mut cut);
    cut
}

/// `for_module`, and what a draft was found to reach beyond the entity
/// types it lists, for a test or a report.
#[cfg(not(target_arch = "wasm32"))]
pub fn for_module_reaching(game: &GameDefinition) -> (GameDefinition, Reached) {
    let mut cut = module_lists(game);
    let reached = reach::cut(&mut cut);
    (cut, reached)
}

/// The game with what the module never reads left out, but its definitions,
/// tables and functions.
fn module_lists(game: &GameDefinition) -> GameDefinition {
    let mut cut = game.clone();
    cut.actions.clear();
    cut.commands.clear();
    cut.asks.clear();
    cut.rules.clear();
    cut.watchers.clear();
    cut.reactions.clear();
    cut.roll_modifiers.clear();
    cut.procedures.clear();
    cut.events.clear();
    cut.entities.clear();
    // The rest the module's reader skips (`serde(skip)` in `GameDefinition`),
    // as sending them is only bytes
    cut.action_modifiers.clear();
    cut.ready.clear();
    cut.recoveries.clear();
    cut.outcomes.clear();
    cut.encounters.clear();
    cut.endings.clear();
    cut.session_questions.clear();
    cut.recipes.clear();
    cut.workshops.clear();
    cut.statuses.clear();
    cut.sustains.clear();
    cut.layers.clear();
    cut.patched.clear();
    cut.system.time = None;
    cut.system.turns = None;
    cut.sources = Default::default();
    cut
}

/// The world of a draft: the character, and what it has been given, as far as
/// each step in turn. A step's `when` sees only the steps before it.
struct Worked<'g> {
    game: &'g GameDefinition,
    process: &'g ChoiceProcessDef,
    world: World,
    hero: EntityId,
    /// The steps which apply, in order.
    live: Vec<&'g StepDef>,
    /// The abilities steps which learn have given, by step, in order (see
    /// Abilities chosen as a character is made in docs/engine/characters.md).
    learnt: Vec<(String, EntityId)>,
    /// What steps with `ready` chose to ready first, by step.
    readied: Vec<(String, String)>,
    /// What steps which learn with `ready` learnt, readied before anything
    /// else: Magic Initiate's spell, which is always prepared (see Choice processes in docs/dsl/choice-processes.md).
    ready_learnt: Vec<EntityId>,
    /// What steps put in a slot or container, by step, so two steps can
    /// fill one container, e.g. a background's kit and what is bought.
    placed: Vec<(String, EntityId)>,
    /// What the choices spent, kept once finishing has changed the values
    /// they were worked out from: a score bought at 15, which a race then
    /// makes 17, cost what 15 costs.
    settled: Option<BTreeMap<String, Decimal>>,
    /// An advancement's `this.class`: the class its `advance` step chose,
    /// held by the character (see Advancement in docs/engine/characters.md).
    class: Option<EntityId>,
    /// What earlier processes learnt, creation's and each level's, in the
    /// order a seat readies them, before this one's.
    prior: Vec<EntityId>,
    /// Which of `prior` were ready when this process began, as the world
    /// settled them.
    prior_ready: Vec<EntityId>,
    /// The Ability Kinds a step with `ready` has still to choose for:
    /// until it has, nothing more of the kind is readied by the order it
    /// was learnt, as the draft does not guess what the player will choose
    /// (a play-test of a fifth edition game).
    unchosen_ready: BTreeSet<String>,
    /// What steps not chosen yet start with, by step, from their
    /// `default`: never stored in the draft, so worked out again as it
    /// changes (see Choice processes in docs/dsl/choice-processes.md).
    defaulted: BTreeMap<String, Vec<String>>,
    /// What steps with a `default` would have started with, and the player
    /// chose without, by step: said at Review.
    taken_off: BTreeMap<String, Vec<String>>,
    /// What each `forget` step took away, by step: the character as the step
    /// found it, which is what it offers from, and which of its abilities
    /// were taken (see Choice processes in docs/dsl/choice-processes.md).
    forgetting: BTreeMap<String, Forgetting>,
}

/// What a `forget` step found, and took away.
#[derive(Clone)]
struct Forgetting {
    /// The world as the step found it, before it took anything away.
    before: World,
    /// The abilities it took away, by their ids in `before`.
    gone: Vec<EntityId>,
}
