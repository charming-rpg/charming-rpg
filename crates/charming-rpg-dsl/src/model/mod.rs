//! Checked definitions of a game system and scenario. This is what the engine
//! runs, and what is stored in a world file when a world is created.
//!
//! Every reference to another block is resolved to that block's name here,
//! whether the DSL used a bare name (`actor = character`) or the full form
//! (`actor = entity_type.character`). Lists keep the order of the source files
//! (by path, then position), which is the order rules and actions use.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::decimal::Decimal;
use crate::diag::{SourceMap, Span};
use crate::expr::Expr;
use crate::geometry::{Area, Grid, Point, WallLine};

mod abilities;
mod actions;
mod behaviour;
mod creation;
mod effects;
mod entities;
mod equip;
mod events;
mod inputs;
mod lookups;
pub use self::lookups::spoken;
mod maps;
mod panels;
mod rolls;
mod scenario;
mod sheets;
mod statuses;
mod system;
mod themes;
mod tilesets;

pub use self::abilities::*;
pub use self::actions::*;
pub use self::behaviour::*;
pub use self::creation::*;
pub use self::effects::*;
pub use self::entities::*;
pub use self::equip::*;
pub use self::events::*;
pub use self::inputs::*;
pub use self::maps::*;
pub use self::panels::*;
pub use self::rolls::*;
pub use self::scenario::*;
pub use self::sheets::*;
pub use self::statuses::*;
pub use self::system::*;
pub use self::themes::*;
pub use self::tilesets::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameDefinition {
    pub system: SystemDef,
    pub entity_types: Vec<EntityTypeDef>,
    pub definitions: Vec<DefinitionDef>,
    /// Those the server empties for the browser's module (see `for_module` in
    /// the engine's `draft`) are skipped there, so the module carries no code to read
    /// them: events, actions, rules, watchers, roll modifiers, procedures,
    /// reactions and entities, and with them effects, inputs, rolls and maps.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub events: Vec<EventDef>,
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub actions: Vec<ActionDef>,
    /// What can change an action as it is chosen (see Action modifiers in
    /// DSL.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub action_modifiers: Vec<ActionModifierDef>,
    /// What the game system offers the GM to run (see The GM in docs/engine/gm.md). The module
    /// for the browser does not read them, as only the server runs them.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub commands: Vec<CommandDef>,
    /// What the GM may ask a player to roll (see Asks in docs/dsl/asks.md). Only the server
    /// asks, so the module for the browser does not read them.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub asks: Vec<AskDef>,
    /// What a held action can wait for (see Turns and Encounters in docs/engine/turns.md). Only the server runs
    /// turns, so the module for the browser does not read them.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub ready: Vec<ReadyDef>,
    /// `recovery` blocks (see Abilities in docs/dsl/abilities.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub recoveries: Vec<RecoveryDef>,
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub rules: Vec<RuleDef>,
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub watchers: Vec<WatcherDef>,
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub roll_modifiers: Vec<RollModifierDef>,
    /// The tags a roll may have, and the flags a roll modifier may set, each
    /// declared so a misspelt one is found (see Roll tags and flags in
    /// DSL.md).
    #[serde(default)]
    pub roll_tags: Vec<NameDef>,
    #[serde(default)]
    pub roll_flags: Vec<NameDef>,
    /// Sets of statuses of which an entity has one at a time (see Several at once in
    /// DSL.md).
    #[serde(default)]
    pub groups: Vec<NameDef>,
    #[serde(default)]
    pub stackings: Vec<StackingDef>,
    /// How rolls can come out: ordered grades and extras (see Outcomes in docs/dsl/rolls.md).
    /// The module for the browser does not read them, as character creation
    /// makes no rolls.
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub outcomes: Vec<OutcomeDef>,
    /// The scene's clocks, which belong to no character (see Clocks in
    /// MVP36.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clocks: Vec<ClockDef>,
    /// The scenario's prepared encounters, which the GM or a rule starts in
    /// one step (see The `encounter` block in MVP44.md). The module never
    /// starts one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub encounters: Vec<EncounterDef>,
    /// The ways the scenario can end (see Endings in docs/dsl/scenarios.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub endings: Vec<EndingDef>,
    /// What the GM is asked as a session starts (see Session questions in
    /// DSL.md). The module never starts one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub session_questions: Vec<SessionQuestionDef>,
    /// What a game system offers a GM to make a feature in one step (see
    /// Recipes in docs/dsl/recipes.md). Only the server answers one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub recipes: Vec<RecipeDef>,
    /// How the workshop's Editor shows the kinds a scenario may add (see
    /// The workshop block in docs/dsl/workshop.md). Play never reads them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub workshops: Vec<WorkshopDef>,
    /// What faces of dice can show, beside numbers (see Dice in docs/dsl/dice.md).
    #[serde(default)]
    pub symbols: Vec<NameDef>,
    /// The dice a game declares, with their faces (see Dice in docs/dsl/dice.md).
    #[serde(default)]
    pub dice: Vec<DieDef>,
    /// The module for the browser does not read them, as it holds no layers
    /// (see What the module leaves out in docs/page/module.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub statuses: Vec<StatusDef>,
    /// Kinds of effort a source keeps up (see Sustaining in docs/dsl/statuses.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub sustains: Vec<SustainDef>,
    pub functions: Vec<FunctionDef>,
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub procedures: Vec<ProcedureDef>,
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub reactions: Vec<ReactionDef>,
    pub panels: Vec<PanelDef>,
    pub views: Vec<ViewDef>,
    /// `sheet` blocks: an entity's declared form, in pages (see Sheets in docs/dsl/sheets.md).
    /// The module for the browser reads them, to work out a draft's sheet.
    #[serde(default)]
    pub sheets: Vec<SheetDef>,
    /// The themes the sheets name, each with what it extends folded in. A
    /// client fetches a theme's files from the server.
    #[serde(default)]
    pub themes: Vec<ThemeDef>,
    /// How a character is made (see Creation in docs/engine/characters.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice_process: Option<ChoiceProcessDef>,
    /// The advancement, beside creation (see Advancement in docs/engine/characters.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub advancement: Option<ChoiceProcessDef>,
    pub scenario: ScenarioDef,
    /// The Content Layers it was loaded with, under the scenario then over
    /// it, each in order (see Content Layers in docs/dsl/content-layers.md).
    /// Not in the browser's module, which works out drafts and maps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub layers: Vec<ContentLayerDef>,
    /// What each patch did, of the layers' and the scenario's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub patched: Vec<Patched>,
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub entities: Vec<EntityDef>,
    /// `table` blocks, which expressions look up (see Tables in docs/dsl/tables.md).
    #[serde(default)]
    pub tables: Vec<TableDef>,
    /// The source files, so runtime errors can point to the DSL line which
    /// caused them.
    pub sources: SourceMap,
    /// Definitions, entity types, functions, actions, statuses and
    /// procedures by name, made when first asked for (see `Names`).
    #[serde(skip)]
    pub names: Names,
    /// What `charming-rpg check` warned of as it checked: allowed, and likely a
    /// mistake. Play does not need them.
    #[serde(skip)]
    pub warnings: Vec<crate::diag::Diagnostic>,
    /// Each block `for_each` made from a table's row, by its kind and name,
    /// e.g. `definition:ghoul`, with the span of the key which names it in
    /// its row, so the graph can show the row (see The graph in MVP44.md).
    /// Only as loaded: a world keeps its definitions, not where each was.
    #[serde(skip)]
    pub rows: Rows,
}

/// Where each definition, entity type, function, action, status and
/// procedure is in its list, by name,
/// so finding one by name does not search the list: a game with hundreds of
/// spells and items looks them up millions of times as a character is made.
///
/// Made from the lists when first asked for. Changing a list afterwards
/// calls `GameDefinition::forget_names`. Even without it, a lookup never
/// finds the wrong one, as a hit is checked by its name, and a list whose
/// length has changed is searched instead; but a name changed in place is
/// not found until the index is forgotten. A clone starts without one.
#[derive(Debug, Default)]
pub struct Names {
    built: std::sync::OnceLock<NameIndex>,
    /// Each action which has settings, as each set of modifiers changes it,
    /// by its name and theirs in the order declared (see Action modifiers
    /// in docs/dsl/actions.md).
    changed: std::sync::OnceLock<BTreeMap<(String, Vec<String>), ActionDef>>,
}

/// The most actions changed by modifiers a game keeps: past it, a set of
/// modifiers changes nothing.
pub const MOST_CHANGED: usize = 20_000;

#[derive(Debug)]
struct NameIndex {
    definitions: (usize, BTreeMap<String, usize>),
    entity_types: (usize, BTreeMap<String, usize>),
    /// Each entity type's chain, nearest first, as places in `entity_types`.
    chains: Vec<Vec<usize>>,
    functions: (usize, BTreeMap<String, usize>),
    actions: (usize, BTreeMap<String, usize>),
    statuses: (usize, BTreeMap<String, usize>),
    procedures: (usize, BTreeMap<String, usize>),
    /// Whether any attribute has a `max` or `min`.
    limits: bool,
}

impl Clone for Names {
    fn clone(&self) -> Self {
        Names::default()
    }
}

/// Two games are the same whatever they have looked up.
/// Where each block made from a table's row was written: the span of the
/// key which names it, by the block's kind and name, e.g. `definition:ghoul`.
/// It is about how a game was loaded, not the game, so two games with the
/// same definitions are equal whatever it holds, as one read back from a
/// world, which does not keep it, is to the one loaded.
#[derive(Debug, Clone, Default)]
pub struct Rows(pub BTreeMap<String, RowAt>);

/// Where a block made from a table's row was written, and the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowAt {
    /// The key which names it, in its row.
    pub span: crate::diag::Span,
    pub table: String,
}

impl PartialEq for Rows {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl PartialEq for Names {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Each name's place in a list; the first, if a name is there twice, as a
/// search finds.
fn places<'a>(names: impl Iterator<Item = &'a str>) -> (usize, BTreeMap<String, usize>) {
    let mut map = BTreeMap::new();
    let mut count = 0;
    for (i, name) in names.enumerate() {
        map.entry(name.to_string()).or_insert(i);
        count = i + 1;
    }
    (count, map)
}

/// Where each entity type is in the list, by name.
fn places_of(types: &[EntityTypeDef]) -> BTreeMap<String, usize> {
    places(types.iter().map(|t| t.name.as_str())).1
}

/// The chain of the type at `i`, nearest first, as places in `types`. A loop
/// of `extends`, which the checker refuses, ends where it comes round.
fn chain_from(types: &[EntityTypeDef], places: &BTreeMap<String, usize>, i: usize) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut current = Some(i);
    while let Some(at) = current {
        if chain.contains(&at) {
            break;
        }
        chain.push(at);
        current = types
            .get(at)
            .and_then(|t| t.extends.as_deref())
            .and_then(|p| places.get(p).copied());
    }
    chain
}

/// Finds by name in a list through its index, or by searching it if the
/// index is from a list of another length.
fn by_name<'a, T>(
    list: &'a [T],
    index: &(usize, BTreeMap<String, usize>),
    name: &str,
    name_of: impl Fn(&T) -> &str,
) -> Option<&'a T> {
    if index.0 == list.len() {
        let found = index.1.get(name).and_then(|i| list.get(*i))?;
        if name_of(found) == name {
            return Some(found);
        }
    }
    list.iter().find(|t| name_of(t) == name)
}

impl GameDefinition {
    /// The patch which wrote the value or the block at `span`, if a patch
    /// did: what Explain says of a value a house rule gave (see Content
    /// Layers in docs/dsl/content-layers.md).
    pub fn set_by(&self, span: Span) -> Option<&Patched> {
        if self.patched.is_empty() {
            return None;
        }
        let (file, offset) = self.sources.written_at(span.file, span.start as usize);
        let offset = u32::try_from(offset).ok()?;
        self.patched.iter().find(|p| {
            p.at.is_some_and(|a| a.file == file && a.start <= offset && offset < a.end)
        })
    }

    /// The layer whose own files wrote the value or the block at `span`,
    /// if one did: something a layer adds, such as a homebrew item, rather
    /// than patches, for Explain to name (see Content Layers in docs/dsl/content-layers.md).
    pub fn added_by(&self, span: Span) -> Option<&ContentLayerDef> {
        if self.layers.is_empty() {
            return None;
        }
        let (file, _) = self.sources.written_at(span.file, span.start as usize);
        let path = &self.sources.file(file)?.path;
        self.layers
            .iter()
            .find(|l| !l.folder.is_empty() && path.starts_with(&l.folder))
    }

    /// The layer of this id the game was loaded with.
    pub fn layer(&self, id: &str) -> Option<&ContentLayerDef> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// Rules with nothing in them but functions and how distance works: what
    /// a preview in the browser reads (see Map previews in docs/page/maps.md).
    pub fn only_maths(functions: Vec<FunctionDef>, space: Option<SpaceDef>) -> Self {
        GameDefinition {
            system: SystemDef {
                id: String::new(),
                name: String::new(),
                version: String::new(),
                kind: Default::default(),
                description: None,
                time: None,
                turns: None,
                space,
                log_rolls: Vec::new(),
                log_rolls_span: None,
            },
            entity_types: Vec::new(),
            definitions: Vec::new(),
            events: Vec::new(),
            actions: Vec::new(),
            action_modifiers: Vec::new(),
            commands: Vec::new(),
            asks: Vec::new(),
            ready: Vec::new(),
            recoveries: Vec::new(),
            rules: Vec::new(),
            watchers: Vec::new(),
            roll_modifiers: Vec::new(),
            roll_tags: Vec::new(),
            roll_flags: Vec::new(),
            groups: Vec::new(),
            stackings: Vec::new(),
            outcomes: Vec::new(),
            clocks: Vec::new(),
            encounters: Vec::new(),
            endings: Vec::new(),
            session_questions: Vec::new(),
            recipes: Vec::new(),
            workshops: Vec::new(),
            symbols: Vec::new(),
            dice: Vec::new(),
            sustains: Vec::new(),
            statuses: Vec::new(),
            functions,
            procedures: Vec::new(),
            reactions: Vec::new(),
            panels: Vec::new(),
            views: Vec::new(),
            sheets: Vec::new(),
            themes: Vec::new(),
            choice_process: None,
            advancement: None,
            scenario: ScenarioDef {
                id: String::new(),
                name: String::new(),
                version: String::new(),
                description: None,
                system: String::new(),
                min_system_version: None,
                content_notes: Vec::new(),
                min_age: None,
                starting_level: None,
                player: String::new(),
                players: Vec::new(),
                gm: GmMode::default(),
                free_move: None,
                follows: None,
                span: None,
            },
            layers: Vec::new(),
            patched: Vec::new(),
            entities: Vec::new(),
            tables: Vec::new(),
            sources: SourceMap::default(),
            names: Names::default(),
            warnings: Vec::new(),
            rows: Default::default(),
        }
    }

    fn names(&self) -> &NameIndex {
        self.names.built.get_or_init(|| {
            let entity_types = places(self.entity_types.iter().map(|t| t.name.as_str()));
            let chains = (0..self.entity_types.len())
                .map(|i| chain_from(&self.entity_types, &entity_types.1, i))
                .collect();
            NameIndex {
                definitions: places(self.definitions.iter().map(|d| d.name.as_str())),
                entity_types,
                chains,
                functions: places(self.functions.iter().map(|f| f.name.as_str())),
                actions: places(self.actions.iter().map(|a| a.name.as_str())),
                statuses: places(self.statuses.iter().map(|o| o.name.as_str())),
                procedures: places(self.procedures.iter().map(|p| p.name.as_str())),
                limits: self
                    .entity_types
                    .iter()
                    .flat_map(|t| &t.attributes)
                    .any(|a| a.max.is_some() || a.min.is_some()),
            }
        })
    }

    /// Whether any attribute has a `max` or `min`, so a read need look for
    /// none where none has (see An attribute's `max` and `min` in MVP36.md).
    /// The names of the regions every map declares, in the order written (see Regions as references in
    /// MVP36.md).
    pub fn region_names(&self) -> Vec<&str> {
        let maps = self.entities.iter().filter_map(|e| e.map.as_ref());
        let mut out: Vec<&str> = Vec::new();
        for r in maps.flat_map(|m| &m.regions) {
            if !out.contains(&r.name.as_str()) {
                out.push(&r.name);
            }
        }
        out
    }

    pub fn has_limits(&self) -> bool {
        self.names().limits
    }

    /// Drops the index of names, after a list in it has changed.
    pub fn forget_names(&mut self) {
        self.names = Names::default();
    }
}
