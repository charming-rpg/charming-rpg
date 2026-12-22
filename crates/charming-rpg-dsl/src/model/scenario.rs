//! The scenario: encounters, recipes, endings, the entities a scenario starts with
//! and what it asks of the game system (see Scenarios in docs/dsl/scenarios.md).

use super::*;

/// A prepared encounter: creatures made from definitions, or entities of
/// the scenario, placed in a place, and an Encounter started with them, in
/// one step (see The `encounter` block in MVP44.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncounterDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The place it is in: an entity, worked out as it starts.
    pub place: Expr,
    /// For the GM: what to know as it starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Expr>,
    /// For the GM to read to the players as it starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_aloud: Option<Expr>,
    /// What there is to find once it is over, for the GM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub treasure: Option<Expr>,
    /// What its effects give, in words, for the GM's button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewards: Option<Expr>,
    /// The treasure given through the game's rules, as the GM gives it (see
    /// Encounters in DSL.md), as an ending's effects are.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<EffectDef>,
    pub creatures: Vec<EncounterCreature>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl EncounterDef {
    /// What the page calls it: its label, or else its name.
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }

    /// Its effects, as a body with nothing else, for working out calls.
    pub fn body(&self) -> Body<'_> {
        Body {
            requires: &[],
            rolls: &[],
            lets: &[],
            effects: &self.effects,
        }
    }
}

/// A feature a game system offers a GM, made in one step: a few questions,
/// then the blocks they make (see Recipes in docs/dsl/recipes.md). Its `make` blocks are
/// kept as the text they were written in, as they are blocks only once
/// answered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeDef {
    pub name: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    pub asks: Vec<RecipeAsk>,
    pub makes: Vec<RecipeMake>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl RecipeDef {
    /// The ask of this name.
    pub fn ask(&self, name: &str) -> Option<&RecipeAsk> {
        self.asks.iter().find(|a| a.name == name)
    }
}

/// What a recipe asks for one value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AskKind {
    /// A number, text or true or false; a point, which the page answers
    /// with a cell of a map; a definition of a type; or one of the
    /// scenario's entities of a type.
    Value(AttrType),
    /// One of the scenario's places: an entity which holds a map.
    Place,
    /// Cells along a wall, as the Doors tool takes them.
    Line,
    /// Cells painted, as the Areas tool paints them, made a region of its
    /// map.
    Area,
}

/// A value written out in a recipe: a number, as written, text, or true or
/// false.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RecipeValue {
    Number(String),
    Text(String),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeAsk {
    pub name: String,
    pub kind: AskKind,
    /// What the GM sees, or the name.
    pub label: String,
    /// The values to choose from, written out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<RecipeValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<RecipeValue>,
    /// For an area: whether the region it makes is seen by the players.
    #[serde(default)]
    pub visible: bool,
    /// Answered by a roll, if the GM does not answer it (see Recipes in
    /// DSL.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rolled: Option<AskRoll>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// How a question is answered by dice: a roll of dice, or a roll on a
/// random table, with what is added to its total first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskRoll {
    /// Dice notation, e.g. `"2d6kl1"`, for a roll of dice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dice: Option<String>,
    /// A random table's name, for a roll on one: its dice are thrown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    /// For a roll on a table, the column of the row chosen which is the
    /// answer; its `said` if it names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    /// Added to the total of the dice, read over `ask`, the questions before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub add: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A block a recipe makes: its kind, and the block as the recipe wrote it,
/// with `ask.<name>` where an answer goes, and `make.<name>` where another
/// block it makes is named.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeMake {
    pub kind: String,
    /// Its name, from a second label, `make "entity" "key"`, so another
    /// `make` can name what it makes as `make.key`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The ask whose map it is written inside, from `in = ask.<name>.map`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub into: Option<String>,
    /// The whole `make` block, as written.
    pub text: String,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A way the scenario can end (see Endings in docs/dsl/scenarios.md): what the GM reads
/// out, the GM's notes, its rewards in words, whether the world points to
/// it, and the effects it runs as the scenario ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndingDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_aloud: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewards: Option<Expr>,
    /// A condition on the world as it is, which marks it for the GM.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub likely: Option<Expr>,
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What a game or scenario asks the GM to settle as a session starts, e.g.
/// "Did the party rest since last time?", with the command each answer runs
/// for the party (see Session questions in docs/dsl/session-questions.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionQuestionDef {
    pub name: String,
    /// What the GM is asked.
    pub question: String,
    /// The first session it is asked at: 1 asks it from the first, 2 from
    /// the second, as "since last time" has no meaning before.
    #[serde(default = "SessionQuestionDef::first")]
    pub from_session: u64,
    /// What the GM may answer, in order, besides not answering.
    pub answers: Vec<SessionAnswerDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl SessionQuestionDef {
    fn first() -> u64 {
        1
    }
}

/// One answer to a session question: what the GM reads, and the command
/// run for the characters ticked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionAnswerDef {
    pub name: String,
    pub label: String,
    /// A command offered for the whole party (`party = true`), which asks
    /// for no values of the GM.
    pub command: String,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl EndingDef {
    /// What the page calls it: its label, or else its name.
    pub fn label(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.name)
    }

    /// Its effects, as a body with nothing else, for working out calls.
    pub fn body(&self) -> Body<'_> {
        Body {
            requires: &[],
            rolls: &[],
            lets: &[],
            effects: &self.effects,
        }
    }
}

/// The most one creature of an encounter makes, however its count is
/// written, rolled or set by the GM.
pub const MOST_OF_A_CREATURE: usize = 100;

/// One creature of an encounter, or one at each point of `at`: made from a
/// definition, or an entity of the scenario, moved there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncounterCreature {
    pub name: String,
    /// What each made from `definition` is called in play, in place of the
    /// definition's name, numbered as any two alike are (see Names told apart
    /// in docs/engine/worlds.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The definition each is made from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition: Option<Expr>,
    /// An entity of the scenario, moved into the place as it starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<Expr>,
    /// Where on the place's map: a point, or a list of points, one creature
    /// at each. A place with no map takes none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Expr>,
    /// How many are made: a number, or dice rolled as it starts, e.g.
    /// `"1d4"`, in place of one at each point. The module starts no
    /// encounter, so never reads it (see What the module leaves out in
    /// PAGE.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub count: Option<Expr>,
    /// Which way they face, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<Expr>,
    /// One slot in the turns for all of them, as group Initiative is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub group: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A Content Layer a game was loaded with: house rules or homebrew, as
/// patches of the game system or scenario beneath it, and blocks of its
/// own (see Content Layers in docs/dsl/content-layers.md). What it changed is in the game's
/// definitions already.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentLayerDef {
    pub id: String,
    pub name: String,
    /// e.g. "0.1.0". Empty if the layer does not say.
    #[serde(default)]
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Over the scenario, rather than under it.
    #[serde(default)]
    pub over: bool,
    /// Where its files were, as their paths start, e.g.
    /// `content/layers/house_rules/`.
    #[serde(default)]
    pub folder: String,
    /// A SHA-256 of its files as written, in path order, so a world says
    /// which of a layer's versions it was made with.
    #[serde(default)]
    pub hash: String,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What a patch did, as a game was loaded: each value it set, each list it
/// changed, and each block it added, replaced or removed (see Content Layers
/// in docs/dsl/content-layers.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Patched {
    /// The layer's id; none for a scenario's own patch of its game system.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    pub patch: String,
    /// What it changed, e.g. `definition.club` or `table.items["stone"]`.
    pub target: String,
    /// `set`, `add`, `take`, `add_block`, `replace_block`, `remove_block`,
    /// `replace` or `remove`.
    pub did: String,
    /// The value or block it changed, e.g. `BONK` or `effect.bonk`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// For a value set, what it was, as written; none where it was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
    /// What the patch wrote, as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<String>,
    /// Where the patch wrote it, in its file as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioDef {
    pub id: String,
    pub name: String,
    /// e.g. "0.1.0". Empty if the scenario does not say.
    pub version: String,
    /// What is going on, in a sentence or two, shown with its name where a
    /// GM chooses a scenario (see Scenarios in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub system: String,
    /// The least version of the game system it needs, if it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_system_version: Option<MinVersion>,
    /// What it holds which a player may want to know before playing, e.g.
    /// "spiders", shown where a GM chooses it and checked against a
    /// world's lines (see Content notes in docs/dsl/scenarios.md). Empty if it says
    /// nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_notes: Vec<String>,
    /// The least age it suits, if it says, e.g. 16, shown with its content
    /// notes (see Content notes in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_age: Option<u8>,
    /// The level the scenario's characters start at, if it says: a character
    /// made for it has gained the levels to reach it (see Characters
    /// fitting a scenario in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starting_level: Option<u64>,
    /// The first seat, which is the only one unless `players` is given.
    pub player: String,
    /// The characters which can be played, if it names them with `players`
    /// (see Players and seats in docs/engine/seats.md).
    pub players: Vec<String>,
    /// Who answers requests for time.
    pub gm: GmMode,
    /// Whether players can drag their own tokens with no action (see Free move
    /// in docs/engine/maps.md), if it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free_move: Option<bool>,
    /// The scenario it is written to follow, and the endings of it it
    /// expects, if it says, so `charming-rpg check` can check what
    /// `previous_ending()` is compared with (see Endings in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub follows: Option<FollowsDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A scenario's `follows`: e.g. `follows = { scenario = "duel_night",
/// endings = ["red_wins", "a_draw"] }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowsDef {
    /// The id of the scenario it follows.
    pub scenario: String,
    /// The keys of that scenario's endings, as written.
    pub endings: Vec<String>,
}

impl ScenarioDef {
    /// The keys of the characters which can be played, in the scenario's
    /// order.
    pub fn seats(&self) -> &[String] {
        if self.players.is_empty() && self.player.is_empty() {
            // A design's party still to come (see `load_design_sources`)
            &[]
        } else if self.players.is_empty() {
            std::slice::from_ref(&self.player)
        } else {
            &self.players
        }
    }
}

/// The least version of something which will do, in semver, e.g. "0.2.0",
/// or "^0.2.0" to keep below the next breaking version too (see
/// `version::Least`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MinVersion {
    pub version: String,
    /// Where it is written, for errors.
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Who answers requests for Game Time (see Time in docs/engine/time.md).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GmMode {
    /// Every request is approved as soon as the tick which made it is
    /// committed.
    #[default]
    Auto,
    /// Requests wait for the GM.
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityDef {
    /// The entity's name in the DSL, e.g. `rabbit`.
    pub key: String,
    pub entity_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definition: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// The slot or container of `location` it starts in, e.g. a panel in a
    /// deck (see Decks and making entities in docs/engine/decks.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holder: Option<String>,
    /// Where it stands on its map, if it says.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Where a barrier runs, if `at` is a list. `at` is then where it starts.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<WallLine>,
    /// Whole degrees clockwise from north.
    #[serde(default)]
    pub facing: i64,
    /// Written as a `map` block, which only a type with `is_map` can be.
    #[serde(default)]
    pub map_block: bool,
    /// A map's geometry. `None` for a map with `grid = "none"`, as for
    /// anything else.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map: Option<MapDef>,
    pub values: Vec<(String, Expr)>,
    /// Abilities it starts with, besides its definition's (see Abilities in docs/dsl/abilities.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub abilities: Vec<String>,
    /// Abilities it knows and has not made ready, as `learn` leaves one in
    /// play (see Abilities in docs/dsl/abilities.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub abilities_learnt: Vec<String>,
    /// The choices it is made by, in the game's `choice_process`, which the
    /// engine works out as the scenario loads (see Characters made by choices
    /// in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub choices: Option<ChoicesDef>,
    /// Abilities its choices taught it, each with where it came from, once
    /// they are worked out; none is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub learnt: Vec<LearntDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}
