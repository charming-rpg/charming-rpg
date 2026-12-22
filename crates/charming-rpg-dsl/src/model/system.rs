//! The system's own blocks: its limits, tables, space, senses, turns, worth, party
//! and time, and the kinds of block and of attribute (see Systems in DSL.md).

use super::*;

/// The most cells on a side of a map (see Storage and the world in docs/engine/maps.md).
/// Each of these is checked by `charming-rpg check`, and on editing.
pub const MAX_MAP_SIDE: u64 = 500;

/// The most triggers on a map, as a list a GM reads.
pub const MAX_TRIGGERS: usize = 500;

pub const MAX_WALLS: usize = 2_000;

pub const MAX_ENTITIES_ON_MAP: usize = 2_000;

/// The most zones in play on one map at once, as each is worked out at every
/// step of a walk (see Zones in docs/dsl/maps.md).
pub const MAX_ZONES: usize = 100;

pub const MAX_SENSES: usize = 8;

pub const MAX_LAYERS: usize = 16;

pub const MAX_MARKS: usize = 500;

/// Sites on a map: more than any region has places to go in, and few
/// enough that every player is sent the ones found.
pub const MAX_SITES: usize = 200;

/// What a wall stops, and what a system with no senses has.
pub const STOPS_MOVE: &str = "move";

pub const STOPS_SENSES: &str = "senses";

pub const DEFAULT_SENSE: &str = "sight";

/// A `table` block: rows of data, from a CSV file or written in HCL (see
/// Tables in docs/dsl/tables.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableDef {
    pub name: String,
    /// The entity type whose attributes its columns are, from `type`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of_type: Option<String>,
    /// The column which names each row.
    pub key: String,
    /// Whether the key is a range of numbers, looked up with `lookup`.
    #[serde(default)]
    pub ranged: bool,
    pub columns: Vec<ColumnDef>,
    pub rows: Vec<RowDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
    /// For a random table, the dice notation which chooses its row, e.g.
    /// `"1d100"` (see Random tables in docs/dsl/tables.md). The module rolls on no
    /// table, so reads none of these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub dice: Option<String>,
    #[serde(default, skip_serializing_if = "crate::wire::no_span")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub dice_span: Option<Span>,
    /// What the GM's Roll on a table calls it. A random table with none is
    /// rolled by its rules alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub label: Option<String>,
    /// How a row it chose is said, text with `row` the row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub said: Option<Expr>,
    /// For a random table, the column whose cells name the random table a
    /// row rolls on too, or are empty for none (see Random tables in docs/dsl/tables.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub rolls: Option<String>,
    #[serde(default, skip_serializing_if = "crate::wire::no_span")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub rolls_span: Option<Span>,
    /// For a random table with a `label`, the command the GM's Roll on it runs,
    /// which rolls it and does what the roll is for, e.g. sets the day's weather
    /// (see Random tables in docs/dsl/tables.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub rolled_by: Option<String>,
    #[serde(default, skip_serializing_if = "crate::wire::no_span")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub rolled_by_span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnDef {
    pub name: String,
    /// What its cells hold. A ranged key is `String`, its range in the row.
    pub ty: AttrType,
    /// Text with `${...}` in it, worked out by a block `for_each` made, so
    /// a lookup leaves it out.
    #[serde(default)]
    pub template: bool,
    /// What an empty cell holds, if its `column` block says; `null` for a
    /// column of the table's type's attribute, which keeps the type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Expr>,
    /// What the editor calls it, and says of it, from its `column` block
    /// (see Forms derived from the game system in MVP44.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// The section of the editor's form it is in, before its attribute's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Whether the editor's form folds it, as an attribute's `folded`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
    /// Its default is the row's own key (`default = key`): an empty cell is
    /// the key, so a row never has to say it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_key: bool,
    /// A copy of its row leaves it empty (`not_copied`), as it is written
    /// from the row's other columns when empty.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub not_copied: bool,
}

/// One row of a table. Its cells are fixed values, written as expressions,
/// in the order of the table's columns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowDef {
    pub cells: Vec<Expr>,
    /// The numbers a ranged key covers, from and up to, both included. No
    /// upper end is `6+`.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<(Decimal, Option<Decimal>)>,
}

impl TableDef {
    pub fn column(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.name == name)
    }

    /// The key cell of each row, in order.
    pub fn keys(&self) -> impl Iterator<Item = &Expr> {
        let key = self.column(&self.key).unwrap_or(0);
        self.rows.iter().filter_map(move |r| r.cells.get(key))
    }

    /// The row whose range holds `n`, of a ranged table.
    pub fn row_in_range(&self, n: Decimal) -> Option<&RowDef> {
        self.rows.iter().find(|r| {
            r.range
                .is_some_and(|(from, to)| n >= from && to.is_none_or(|to| n <= to))
        })
    }

    /// The row a total rolled on a random table chooses: the one whose
    /// range holds it, else the lowest row for a total below them all, or
    /// the highest for one above (see Random tables in docs/dsl/tables.md). A total in
    /// a gap, which `charming-rpg check` allows only beyond the dice, takes the
    /// row below it.
    pub fn row_rolled(&self, n: Decimal) -> Option<&RowDef> {
        if let Some(row) = self.row_in_range(n) {
            return Some(row);
        }
        let ranged = || self.rows.iter().filter(|r| r.range.is_some());
        let lowest = ranged().min_by_key(|r| r.range.map(|(from, _)| from))?;
        if lowest.range.is_some_and(|(from, _)| n < from) {
            return Some(lowest);
        }
        ranged()
            .filter(|r| r.range.is_some_and(|(from, _)| from <= n))
            .max_by_key(|r| r.range.map(|(from, _)| from))
    }
}

/// What a game system is for (see Game Systems in DSL.md): a game to play,
/// a small example which teaches or tries part of the language, or a
/// fixture the tests play.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SystemKind {
    #[default]
    Game,
    Example,
    Test,
}

impl SystemKind {
    /// As it is written, and as the API says it.
    pub fn as_str(self) -> &'static str {
        match self {
            SystemKind::Game => "game",
            SystemKind::Example => "example",
            SystemKind::Test => "test",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemDef {
    pub id: String,
    pub name: String,
    pub version: String,
    /// What it is for: a game, an example or a test. A game when it says
    /// nothing.
    #[serde(default, skip_serializing_if = "is_game")]
    pub kind: SystemKind,
    /// What the game is, in a sentence or two, for a player choosing one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Game Time (see Time in docs/engine/time.md). A system without it has no time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<TimeDef>,
    /// Turns (see Turns and Encounters in docs/engine/turns.md). A system without them plays with none. The
    /// module for the browser is given none, so does not read them.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turns: Option<TurnsDef>,
    /// How distance and senses work on maps (see Maps in docs/engine/maps.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub space: Option<SpaceDef>,
    /// The roll tags whose rolls the Event Log shows with their dice (see
    /// Rolls in the Event Log in docs/engine/timeline.md), and where it is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub log_rolls: Vec<String>,
    #[serde(default, skip_serializing_if = "crate::wire::no_span")]
    pub log_rolls_span: Option<Span>,
}

/// A system's `space` block (see Maps in docs/engine/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpaceDef {
    /// What one of it is called, and several, for views and the ruler.
    pub unit: String,
    pub units: String,
    /// Larger units, smallest first, each a whole number (`of`) of the one
    /// below it, for saying a distance in words: "1 mile", not "5280 feet".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub larger: Vec<SpaceUnitDef>,
    /// The cost of each diagonal step along a line, in cells, repeating.
    pub diagonals: Vec<u64>,
    /// Whether players can drag their own tokens, with no action.
    pub free_move: bool,
    /// Who shares what they have seen, as an expression over a character.
    /// Each seat its own, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fog_group: Option<Expr>,
    pub senses: Vec<SenseDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A unit of distance larger than a system's `unit`, e.g. a mile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpaceUnitDef {
    pub name: String,
    /// Several of it, "miles" by default.
    pub units: String,
    /// How many of the unit below it make one.
    pub of: u64,
}

/// The words a game says a distance in: its unit and its larger units.
/// Stored distances count the unit; this is only how one is said.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpaceWords {
    pub unit: String,
    pub units: String,
    pub larger: Vec<SpaceUnitDef>,
}

impl Default for SpaceWords {
    fn default() -> Self {
        SpaceWords {
            unit: "unit".into(),
            units: "units".into(),
            larger: Vec::new(),
        }
    }
}

impl SpaceDef {
    /// The words it says a distance in.
    pub fn words(&self) -> SpaceWords {
        SpaceWords {
            unit: self.unit.clone(),
            units: self.units.clone(),
            larger: self.larger.clone(),
        }
    }
}

impl SpaceWords {
    /// A distance in words. A whole one is said in the larger units, the two
    /// largest which are not nought, "1 mile and 20 feet"; one with a
    /// fraction, "7.5 feet", in the unit alone. "too far to say" is not
    /// said here.
    pub fn said(&self, distance: super::Decimal) -> String {
        let count = |n: String, one: bool, unit: &str, units: &str| {
            format!("{n} {}", if one { unit } else { units })
        };
        let Some(whole) = distance.to_int().filter(|n| *n > 0) else {
            let one = distance == super::Decimal::from_int(1).unwrap_or(super::Decimal::ZERO);
            return count(distance.to_string(), one, &self.unit, &self.units);
        };
        let mut sizes: Vec<(&str, &str, i64)> = vec![(&self.unit, &self.units, 1)];
        for l in &self.larger {
            let below = sizes.last().map_or(1, |s| s.2);
            let size = below.saturating_mul(i64::try_from(l.of).unwrap_or(i64::MAX));
            sizes.push((&l.name, &l.units, size));
        }
        let mut left = whole;
        let mut said = Vec::new();
        for (unit, units, size) in sizes.iter().rev() {
            let n = left / size;
            left %= size;
            if n > 0 && said.len() < 2 {
                said.push(count(n.to_string(), n == 1, unit, units));
            }
        }
        said.join(" and ")
    }
}

/// A sense a game system declares, e.g. darkvision (see Senses and light in
/// docs/engine/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SenseDef {
    pub name: String,
    pub label: String,
    /// Needs light above 0.
    pub light: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// When a system's turns apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TurnMode {
    Always,
    Encounter,
}

/// A system's `turns` block (see Turns and Encounters in docs/engine/turns.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnsDef {
    pub mode: TurnMode,
    /// The entity type which takes part.
    pub from: String,
    /// Rolled for each participant, once. The highest total goes first.
    pub roll: RollDef,
    /// Who may fill a slot: those for whom this gives the same value as for
    /// whoever rolled it. Each their own, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fills: Option<Expr>,
    /// Who can take a turn now. Everyone, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acts: Option<Expr>,
    /// Who takes part unless the GM says otherwise: those for whom this
    /// holds, of those who could. Everyone who could, if it does not say.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joins: Option<Expr>,
    /// What orders the slots, in place of the roll's total: a list of
    /// numbers, or true and false, read with `self` the participant and
    /// `this` its roll, compared first to last, the highest first (see
    /// What orders the slots in docs/engine/turns.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<Expr>,
    /// Why a participant is where it is, said of its rank, as text read as
    /// `rank` is.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank_says: Option<Expr>,
    /// Actions before a turn ends. 0 means until it is ended.
    pub actions: u64,
    /// Emitted at a character whose turn the rules take.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// When Initiative is rolled (see The GM in docs/engine/gm.md).
    pub rolled: Rolled,
    /// Whoever ends their turn may hand it on, to one yet to act this
    /// round, as popcorn Initiative does (see Turns handed on in MVP36.md).
    #[serde(default)]
    pub handed_on: bool,
    /// Participants for whom this gives the same value, other than `null`,
    /// share one Initiative roll (see Group Initiative in docs/engine/turns.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<Expr>,
    /// The function which says how hard an Encounter is, given its
    /// participants (see Turns and Encounters in docs/engine/turns.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub difficulty: Option<String>,
    /// What a party stands in as, for the encounter builder's table across
    /// levels (see The builder in MVP44.md). It changes nothing in play,
    /// so a world does not store it.
    #[serde(skip)]
    pub party: Option<PartyDef>,
    /// What each who takes part is worth, and the party's budget, for the
    /// encounter builder (see What a creature is worth in MVP44.md). It
    /// changes nothing in play, so a world does not store it.
    #[serde(skip)]
    pub worth: Option<WorthDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What each who takes part is worth, e.g. a monster's XP, by a stored
/// number attribute of the type which takes part or of one which extends
/// it, with a stored attribute shown beside it, e.g. its challenge rating,
/// and a function of the party giving its budget: a number, or a list,
/// one for each of `tiers`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorthDef {
    /// An attribute's name, e.g. `XP_VALUE`.
    pub value: String,
    /// An attribute's name, e.g. `CR`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rating: Option<String>,
    /// A function's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget: Option<String>,
    pub tiers: Vec<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A stand-in for a party: made from `definition`, of the type which takes
/// part, with each of `vary`, a stored number attribute of it, set as the
/// designer chooses, e.g. "4 characters of 3rd level".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyDef {
    /// A definition's name.
    pub definition: String,
    pub vary: Vec<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// When Initiative is rolled: once, as an Encounter starts, or again as each
/// round starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rolled {
    Once,
    EachRound,
}

/// A system's `time` block: the unit of Game Time, the event emitted each
/// time one unit passes, and the time each action takes unless it says
/// otherwise.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeDef {
    pub unit: String,
    pub event: String,
    pub action: u64,
    /// Larger units, smallest first, each a whole number (`of`) of the one
    /// below it, for saying a time in words: "8 hours", not "4800 rounds".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub larger: Vec<TimeUnitDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A unit of time larger than a system's `unit`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeUnitDef {
    pub name: String,
    /// How many of the unit below it make one.
    pub of: u64,
}

/// The kinds of block, each with the word which starts its block, the prefix
/// of a reference to it, what it is called in a message and, if an
/// expression can name one, e.g. `status.sheep`, how an author says it: one
/// table for the loader, which reads and resolves names, and the checker. A
/// reference is a value of its own kind, equal only to a reference to the
/// same block (see References to blocks in docs/dsl/language-rules.md).
macro_rules! block_kinds {
    ($($variant:ident = $block:expr, $prefix:expr, $noun:literal, $value:expr;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum BlockKind {
            $($variant,)*
        }

        impl BlockKind {
            /// Every kind, in the order of the table.
            pub(crate) const ALL: &'static [BlockKind] = &[$(BlockKind::$variant,)*];

            /// The word which starts a block of this kind, e.g. `entity_type`,
            /// if one does.
            pub(crate) fn block(self) -> Option<&'static str> {
                match self {
                    $(BlockKind::$variant => $block,)*
                }
            }

            /// What a reference to one starts with, e.g. `status` in
            /// `status.sheep`, if it has one.
            pub(crate) fn prefix(self) -> Option<&'static str> {
                match self {
                    $(BlockKind::$variant => $prefix,)*
                }
            }

            /// What it is called in a message, e.g. "entity type".
            pub(crate) fn noun(self) -> &'static str {
                match self {
                    $(BlockKind::$variant => $noun,)*
                }
            }

            /// As an author would say it, if an expression can name one, e.g.
            /// "a status".
            fn value(self) -> Option<&'static str> {
                match self {
                    $(BlockKind::$variant => $value,)*
                }
            }

            /// The kind for a prefix, whether or not an expression names one
            /// as a value.
            pub(crate) fn from_prefix(prefix: &str) -> Option<BlockKind> {
                BlockKind::ALL.iter().copied().find(|k| k.prefix() == Some(prefix))
            }

            /// The kind for a reference's root, e.g. `status` for
            /// `status.sheep`, if an expression can name one.
            pub fn named(root: &str) -> Option<BlockKind> {
                BlockKind::from_prefix(root).filter(|k| k.value().is_some())
            }

            /// The root which names it, e.g. `status`.
            pub fn root(self) -> &'static str {
                match self {
                    BlockKind::Grade => "outcome",
                    kind => kind.prefix().unwrap_or(kind.noun()),
                }
            }

            /// As an author would say it, e.g. "a status".
            pub fn describe(self) -> &'static str {
                self.value().unwrap_or("a block")
            }
        }
    };
}

block_kinds! {
    System = Some("system"), None, "game system", None;
    EntityType = Some("entity_type"), Some("entity_type"), "entity type", Some("an entity type");
    Definition = Some("definition"), Some("definition"), "definition", Some("a definition");
    Entity = Some("entity"), Some("entity"), "entity", None;
    Event = Some("event"), Some("event"), "event", Some("an event");
    Action = Some("action"), Some("action"), "action", Some("an action");
    Command = Some("command"), None, "command", None;
    Ask = Some("ask"), None, "ask", None;
    Ready = Some("ready"), None, "ready block", None;
    Recovery = Some("recovery"), Some("recovery"), "recovery", Some("a recovery");
    Status = Some("status"), Some("status"), "status", Some("a status");
    Panel = Some("panel"), Some("panel"), "panel", Some("a panel");
    View = Some("view"), Some("view"), "view", Some("a view");
    Sheet = Some("sheet"), None, "sheet", None;
    RollTag = Some("roll_tag"), Some("roll_tag"), "roll tag", Some("a roll tag");
    RollFlag = Some("roll_flag"), Some("roll_flag"), "roll flag", Some("a roll flag");
    Group = Some("group"), Some("group"), "group", None;
    Stacking = Some("stacking"), Some("stacking"), "stacking", None;
    Sustain = Some("sustain"), Some("sustain"), "sustain", Some("a sustain");
    Outcome = Some("outcome"), Some("outcome"), "outcome", Some("an outcome");
    Symbol = Some("symbol"), Some("symbol"), "symbol", None;
    Die = Some("die"), Some("die"), "die", None;
    Clock = Some("clock"), Some("clock"), "clock", None;
    Encounter = Some("encounter"), Some("encounter"), "encounter", Some("an encounter");
    Ending = Some("ending"), Some("ending"), "ending", Some("an ending");
    SessionQuestion = Some("session_question"), None, "session question", None;
    // Written inside a map, not as a block of its own
    Region = None, Some("region"), "region", Some("a region");
    // A grade of an outcome, named `<outcome>.<grade>`, e.g.
    // `outcome.move.partial` (see Outcomes in docs/dsl/rolls.md)
    Grade = None, None, "grade", Some("a grade");
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AttrType {
    Number,
    String,
    Bool,
    /// A position on a map (see Maps in docs/engine/maps.md).
    Point,
    Enum(Vec<String>),
    Set(Box<AttrType>),
    List(Box<AttrType>),
    /// A reference to an entity of the named type (or a type extending it).
    Entity(String),
    /// A definition, of the named entity type (or one extending it), or of
    /// any (see Definitions as values in docs/dsl/entity-types.md).
    Definition(Option<String>),
    /// A region of a map, `region.<name>` (see Regions as references in
    /// MVP36.md).
    Region,
    /// A status, `status.<name>`, e.g. for a creature's immunities (see
    /// Immunity in docs/dsl/statuses.md).
    Status,
    /// A prepared encounter, `encounter.<name>`, held only by a table's
    /// column, e.g. a random table of wandering creatures (see Random tables
    /// in docs/dsl/tables.md).
    Encounter,
}

/// More values than this are not listed in a message about one not among them.
pub const SAID_VALUES: usize = 8;

/// What is said of `s`, not one of an attribute's `values`: them, if they
/// are few, or the nearest, if there is one.
pub fn not_among_values(s: &str, values: &[String]) -> String {
    let near = crate::diag::closest(s, values.iter().map(String::as_str));
    let said = if values.len() > SAID_VALUES {
        format!("\"{s}\" is not one of its values")
    } else {
        format!("\"{s}\" is not one of {}", values.join(", "))
    };
    match near {
        Some(v) => format!("{said}; did you mean \"{v}\"?"),
        None => said,
    }
}

impl AttrType {
    fn plural(&self) -> String {
        match self {
            AttrType::Number => "numbers".into(),
            AttrType::String => "text".into(),
            AttrType::Bool => "true or false values".into(),
            AttrType::Point => "points".into(),
            AttrType::Region => "regions".into(),
            AttrType::Status => "statuses".into(),
            AttrType::Encounter => "encounters".into(),
            AttrType::Entity(t) => format!("{t} entities"),
            AttrType::Definition(_) => "definitions".into(),
            AttrType::Enum(values) if values.len() > SAID_VALUES => "values it has".into(),
            AttrType::Enum(values) => format!("any of {}", values.join(", ")),
            other => other.describe(),
        }
    }

    /// The kind of value it holds, as a client offers it: `number`, `text`,
    /// `bool`, `point`, `region`, `status`, `encounter`, `entity`,
    /// `definition` or `list`.
    pub fn kind(&self) -> &'static str {
        match self {
            AttrType::Number => "number",
            AttrType::String | AttrType::Enum(_) => "text",
            AttrType::Bool => "bool",
            AttrType::Point => "point",
            AttrType::Region => "region",
            AttrType::Status => "status",
            AttrType::Encounter => "encounter",
            AttrType::Entity(_) => "entity",
            AttrType::Definition(_) => "definition",
            AttrType::List(_) | AttrType::Set(_) => "list",
        }
    }

    /// The type in words, for messages to authors.
    pub fn describe(&self) -> String {
        match self {
            AttrType::Number => "a number".into(),
            AttrType::String => "text".into(),
            AttrType::Bool => "true or false".into(),
            AttrType::Point => "a point".into(),
            AttrType::Region => "a region".into(),
            AttrType::Status => "a status".into(),
            AttrType::Encounter => "an encounter".into(),
            AttrType::Enum(values) => format!("one of {}", values.join(", ")),
            AttrType::Set(inner) => format!("a set of {}", inner.plural()),
            AttrType::List(inner) => format!("a list of {}", inner.plural()),
            AttrType::Entity(t) => format!("a {t}"),
            AttrType::Definition(Some(t)) => format!("a definition of a {t}"),
            AttrType::Definition(None) => "a definition".into(),
        }
    }
}

fn is_game(kind: &SystemKind) -> bool {
    *kind == SystemKind::Game
}

/// A `workshop` block: how the workshop's Editor shows the kinds a scenario
/// may add, in groups, with a sentence for each and those a GM makes most
/// often first (see The workshop block in docs/dsl/workshop.md). Play never reads it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkshopDef {
    pub name: String,
    pub groups: Vec<WorkshopGroupDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A group of kinds in the Editor, e.g. "Creatures", its kinds in the
/// order written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkshopGroupDef {
    pub name: String,
    /// Its heading: its `label`, or its name in words.
    pub label: String,
    pub kinds: Vec<WorkshopKindDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// One kind in a group, named by its table, or its entity type if it has
/// none, as the Editor names it; or a kind within one, named as its parent
/// likes, which narrows its parent's entries with `where`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkshopKindDef {
    pub name: String,
    /// What the Editor calls it, in place of the label worked out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// A sentence on what one is, for a GM new to the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// A GM makes these often, so the Editor offers them first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub often: bool,
    /// For a kind within a kind: the fields which narrow its parent's
    /// entries to its own, and the value each has, as written, e.g. `KIND`
    /// and `dragon`. A set or list field holds it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub narrows: Vec<(String, String)>,
    /// Kinds within it, each narrowing it further, e.g. Dragon within
    /// Monster.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<WorkshopKindDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}
