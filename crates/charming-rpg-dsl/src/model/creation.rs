//! Making a character: choice processes, their steps and budgets, and choices of
//! entities (see Creation in DSL.md).

use super::*;

/// How a character is made: budgets, and steps in order (see Creation in docs/engine/characters.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceProcessDef {
    pub name: String,
    pub label: String,
    /// The entity type made, or for an advancement, advanced.
    pub creates: String,
    /// An advancement: run on a character made by creation, once for each
    /// level it gains (see Advancement in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub advances: bool,
    /// An advancement's: whether a level gained, revised or taken back in a
    /// world waits for the GM (see Advancement in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gm_approves: bool,
    /// An advancement's: when a level is due, read on the character in a
    /// world. With none, one always is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub available: Option<Expr>,
    /// Creation's: the number attribute of the character which is its level,
    /// which a seat made without the maker, as an open seat in a design is,
    /// asks for (see Choice processes in docs/dsl/choice-processes.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    /// The view or `sheet` shown as the sheet.
    pub sheet: String,
    /// The pages of a `sheet` shown beside the steps, as tabs. The first, if
    /// it does not say (see The sheet in character creation in docs/engine/sheets.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sheet_pages: Vec<String>,
    pub budgets: Vec<BudgetDef>,
    pub steps: Vec<StepDef>,
    /// Attributes set as the character is finished, e.g. Life to its most.
    pub finish: Vec<(String, Expr)>,
    /// How an edit's change meets each attribute, where the default is not
    /// wanted (see How an edit is worked out in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on_edit: Vec<OnEdit>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl ChoiceProcessDef {
    /// An advancement with no `advance` step: the character itself gains the
    /// level, not a class of it, and nothing reads `this.class` (see
    /// Advancement in docs/dsl/choice-processes.md).
    pub fn classless(&self) -> bool {
        self.advances
            && !self
                .steps
                .iter()
                .any(|s| matches!(&s.kind, StepKind::Choose(c) if c.advances()))
    }

    /// What an edit does to an attribute: what the process says, or `add` for
    /// a number and `replace` for anything else.
    pub fn edit_policy(&self, attribute: &str, number: bool) -> EditPolicy {
        match self.on_edit.iter().find(|o| o.attribute == attribute) {
            Some(o) => o.policy,
            None if number => EditPolicy::Add,
            None => EditPolicy::Replace,
        }
    }
}

/// One line of `on_edit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnEdit {
    pub attribute: String,
    pub policy: EditPolicy,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// How an edit applies to one attribute (see Editing a character in play in docs/engine/characters.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditPolicy {
    /// Gains the difference between the old finish and the new.
    Add,
    /// Set to the new finish's value, if play has not changed it.
    Replace,
    /// Left as play has made it.
    Keep,
    /// Raised to the new finish's value, if it is below it, and never
    /// lowered: a running total such as experience, which play adds to and
    /// a level makes at least its threshold.
    Raise,
}

/// Whether a step may be changed once the character is made (see Editing a character in play in docs/engine/characters.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Revisit {
    #[default]
    Always,
    /// In a world, a change is a request the GM answers.
    Gm,
    Never,
}

impl Revisit {
    pub fn text(self) -> &'static str {
        match self {
            Revisit::Always => "always",
            Revisit::Gm => "gm",
            Revisit::Never => "never",
        }
    }
}

/// What happens to what is left of a budget when a character is finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unspent {
    MustSpend,
    Lost,
    Carried,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BudgetDef {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<Expr>,
    /// What one of it is called, and several, e.g. "point" and "points".
    pub unit: String,
    pub units: String,
    pub total: Expr,
    /// When it applies, worked out from the draft. One which does not is
    /// not shown, and has nothing to spend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// How an amount of it is written, with `this.amount`, e.g. "1 sp" for
    /// a tenth of a gold piece; a number and `unit` if it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<Expr>,
    pub unspent: Unspent,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepDef {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<Expr>,
    /// Applies only when this is true, of what the steps before it chose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub kind: StepKind,
    /// What a `picture` step offers beside the player's own pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pictures: Option<PictureStep>,
    /// The group of the sheet it fills, where the engine's own finding is
    /// not wanted (see The sheet in character creation in docs/engine/sheets.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Whether it may be changed in an edit.
    #[serde(default, skip_serializing_if = "is_always")]
    pub revisit: Revisit,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

fn is_always(r: &Revisit) -> bool {
    *r == Revisit::Always
}

/// The most characters a `text` step of several lines may take, and what it
/// takes if it does not say: what a player may write into one attribute in a
/// world (see Notes in docs/engine/sheets.md).
pub const MAX_MULTILINE: u64 = 20_000;

/// What a `picture` step offers besides the player's own pictures: the game
/// system's own (see The game's own pictures in docs/dsl/choice-processes.md).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PictureStep {
    /// Files of the game system's `art` folder, offered always.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub art: Vec<String>,
    /// Entities of what the draft has chosen so far, whose definitions'
    /// `image` is offered, those with none left out, e.g. the class, species
    /// and background.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<Expr>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StepKind {
    /// Words the player writes, for `name` or a text attribute.
    Text {
        attribute: String,
        max_length: u64,
        required: bool,
        /// Several lines, held as a player's notes are, e.g. a backstory;
        /// one line, with no `<` or `>`, if not.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        multiline: bool,
    },
    /// Numbers given to attributes, with a budget, or from a list of values.
    Assign(AssignStep),
    /// Definitions picked from a list, made and put in a slot or container.
    Choose(ChooseStep),
    /// Dice the server rolls, for an attribute.
    Roll(RollStep),
    /// A picture of the player's own library, the character's portrait. It
    /// may always be left for later (see The game's own pictures in
    /// docs/dsl/choice-processes.md).
    Picture,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignStep {
    pub options: Vec<AssignOption>,
    pub min: Expr,
    pub max: Expr,
    /// How far `+` and `-` move a value.
    pub step_by: Expr,
    /// A list of values to hand out, in place of budgets.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub values: Option<Expr>,
    /// By budget, what it costs to have a value, `this.value`.
    pub cost: Vec<(String, Expr)>,
    /// Values to give, by option, that the page offers as "Choose for me":
    /// an object, e.g. a class's suggested scores, or `null` for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggest: Option<Expr>,
    /// How its values are written: `signed` for modifiers, e.g. +2, or
    /// plain for scores, e.g. 15.
    #[serde(default, skip_serializing_if = "is_plain")]
    pub format: ValueFormat,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

fn is_plain(f: &ValueFormat) -> bool {
    *f == ValueFormat::Plain
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssignOption {
    pub attribute: String,
    /// Whether it is offered at all: one whose `when` is false is not
    /// listed, as a background's increase to an ability it does not raise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// What the step calls it, if not the attribute's label: "Strength"
    /// for `STR_BASE`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    /// Its line under the label, if not the attribute's `short`, e.g. what
    /// a race adds to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<Expr>,
    pub requires: Vec<RequireDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChooseStep {
    /// Every definition of this entity type is an option, in order of
    /// definition.
    pub from: String,
    /// The slot or container what is chosen goes in. For a step which
    /// learns, the Ability Kind it chooses from, which a finished character
    /// lists its abilities as held by (see Abilities chosen as a character is made in docs/engine/characters.md).
    pub to: String,
    /// What is chosen is learnt: `from` is an Ability Kind, and there is no
    /// `to`. Read as `mode`: the flags are what a world file stores (see
    /// Old worlds in docs/engine/worlds.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub learn: bool,
    /// What is chosen is readied first (see `mode`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ready: bool,
    /// An advancement's `advance` step (see `mode`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub advance: bool,
    /// A `forget` step: what is chosen is taken away, of the abilities the
    /// character has learnt (see `mode`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forget: bool,
    /// What is chosen is made as a companion of the character: an entity of
    /// the definition, commanded by it, which goes with it (see Companions
    /// in docs/dsl/choice-processes.md). There is no `to`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub companion: bool,
    /// What learnt abilities came from: something the character holds in a
    /// slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Expr>,
    /// How many may be chosen: expressions, worked out from the draft, so
    /// one choice can say how many of another, e.g. a class's skills.
    pub min: Expr,
    pub max: Expr,
    /// By budget, what `this.option` costs.
    pub cost: Vec<(String, Expr)>,
    pub requires: Vec<RequireDef>,
    /// Which group `this.option` is in, for filtering a long list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<Expr>,
    /// `where`: which definitions are options at all. One for which it is
    /// false is not listed, where one failing a `require` is listed and
    /// greyed out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered: Option<Expr>,
    /// `default`: which options are chosen until the player chooses, those
    /// it is true of, as far as `max` allows. Worked out again as the
    /// draft changes, and never stored: a choice, even of none, replaces
    /// it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Box<Expr>>,
    /// Every option offered, which its requirements allow, is taken, and
    /// the player is not asked: the step is not shown, e.g. a cleric
    /// knowing the whole of its list.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all: bool,
    /// One option can be chosen more than once, each a thing of its own,
    /// e.g. two potions bought. Only a step which places what it chooses.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    /// With `all`: how many of `this.option` it takes, each a thing of its
    /// own, e.g. a kit's four handaxes. None takes one of each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<Expr>,
    /// What the scenario asks of the options chosen here: each a
    /// `character_rule` of it, a requirement (also among `requires`, which
    /// is what refuses) or a preference (see Characters fitting a scenario
    /// in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<FitRuleDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// One of a scenario's `character_rule`s for a step: what an option must
/// meet, or what the scenario suits, with the scenario's reason.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FitRuleDef {
    /// The rule's name, its block's label.
    pub name: String,
    /// `require`, not `prefer`.
    pub required: bool,
    /// Worked out for `this.option` and the draft.
    pub condition: Expr,
    /// What the scenario says of it, as the player reads it.
    pub reason: String,
    #[serde(default, skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What a `choose` step does with what is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepMode {
    /// It is put in the slot or container `to`.
    Place,
    /// It is learnt: `from` is an Ability Kind, and there is no `to`.
    Learn,
    /// It is learnt and readied first, before anything else (see
    /// Advancement in docs/engine/characters.md): `ready` with a `source`.
    LearnReady,
    /// Of the abilities of the kind `from` the draft has learnt, those
    /// chosen are readied, as far as the kind's limit allows (see
    /// Abilities chosen as a character is made in docs/engine/characters.md).
    Ready,
    /// An advancement's `advance` step: what is chosen gains the level. One
    /// the character holds in `to` already is not held again (see
    /// Advancement in docs/dsl/choice-processes.md).
    Advance,
    /// A `forget` step: of the abilities of the kind `from` the character
    /// has learnt (from `source`, if it says), those chosen are taken away
    /// (see Choice processes in docs/dsl/choice-processes.md).
    Forget,
    /// What is chosen is made as a companion of the character, commanded
    /// by it (see Companions in docs/dsl/choice-processes.md).
    Companion,
}

impl ChooseStep {
    /// What the step does with what is chosen, from the flags a world file
    /// stores: the one place they are read together.
    pub fn mode(&self) -> StepMode {
        if self.companion {
            return StepMode::Companion;
        }
        match (self.advance, self.forget, self.learn, self.ready) {
            (true, _, _, _) => StepMode::Advance,
            (_, true, _, _) => StepMode::Forget,
            (_, _, true, true) => StepMode::LearnReady,
            (_, _, true, false) => StepMode::Learn,
            (_, _, false, true) => StepMode::Ready,
            _ => StepMode::Place,
        }
    }

    /// The flags a mode is stored as: `learn`, `ready`, `advance` and
    /// `forget`.
    pub fn flags_of(mode: StepMode) -> (bool, bool, bool, bool) {
        match mode {
            StepMode::Place => (false, false, false, false),
            StepMode::Learn => (true, false, false, false),
            StepMode::LearnReady => (true, true, false, false),
            StepMode::Ready => (false, true, false, false),
            StepMode::Advance => (false, false, true, false),
            StepMode::Forget => (false, false, false, true),
            // Its own flag, `companion`, which no other mode has
            StepMode::Companion => (false, false, false, false),
        }
    }

    /// What is chosen is learnt.
    pub fn learns(&self) -> bool {
        matches!(self.mode(), StepMode::Learn | StepMode::LearnReady)
    }

    /// What is chosen, or what is learnt, is readied.
    pub fn readies(&self) -> bool {
        matches!(self.mode(), StepMode::LearnReady | StepMode::Ready)
    }

    /// A step choosing which of the abilities already learnt are readied
    /// first, rather than learning any.
    pub fn readies_learnt(&self) -> bool {
        self.mode() == StepMode::Ready
    }

    pub fn advances(&self) -> bool {
        self.mode() == StepMode::Advance
    }

    /// What is chosen is taken away, of what the character has learnt.
    pub fn forgets(&self) -> bool {
        self.mode() == StepMode::Forget
    }

    /// What is chosen is made as a companion, not put anywhere.
    pub fn makes_companions(&self) -> bool {
        self.companion
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollStep {
    pub dice: Expr,
    pub attribute: String,
    /// What the total is counted in, e.g. "coin".
    pub unit: String,
    /// Why the dice may have changed since they were rolled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub because: Option<Expr>,
    /// How many times the player may roll again, as they choose.
    pub rerolls: u64,
    /// How many times the dice are rolled at once, if it says: the
    /// attribute is then a list of numbers, each total, highest first, e.g.
    /// six scores to hand out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub times: Option<u64>,
    /// With `times`: whether the totals are kept in the order thrown, not
    /// highest first (`order = "rolled"`), so a game can say which is which.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub in_order: bool,
    /// The `companion` step whose companion it rolls for: `attribute` is
    /// then the companion's, not the character's (see Companions in
    /// docs/dsl/choice-processes.md). The step applies only while that step
    /// has made one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    /// Other attributes set to the same total as `attribute`, of the
    /// character or, with `on`, of its companion: a current value and its
    /// most, rolled once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// An entity's `choices` block: the game system's version they were made
/// by, the steps of its creation, and each level gained, in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoicesDef {
    pub version: String,
    pub steps: Vec<StepChoiceDef>,
    pub levels: Vec<Vec<StepChoiceDef>>,
    /// Whether the engine has worked them out into the entity's values and
    /// what it holds already, so a world made again does not do it twice.
    #[serde(default)]
    pub worked_out: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// One step's choice, by the step's id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepChoiceDef {
    pub step: String,
    pub choice: StepChoice,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What a step was given: text, numbers by the option's id, the options
/// chosen by name, or the totals rolled, in the order thrown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StepChoice {
    Text(String),
    Values(Vec<(String, Decimal)>),
    Chosen(Vec<String>),
    Rolled(Vec<Decimal>),
}

/// An ability an entity's choices taught it, and the slot or container
/// what taught it is in (see A finished character's abilities in docs/engine/characters.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LearntDef {
    pub definition: String,
    pub holder: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_item: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_name: Option<String>,
    pub used: u64,
}
