//! Entity types and what they carry: abilities' neighbours (zones, tokens),
//! attributes, derived values, holders, definitions and progressions (see Entity
//! types in DSL.md).

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityTypeDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    pub is_abstract: bool,
    /// Its name as said to people, else its key spoken. Inherited through
    /// `extends` unless a type says its own (see Entity types and
    /// attributes in docs/dsl/entity-types.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// One line, always shown where it is chosen. Inherited as `label` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    /// More, shown on request. Inherited as `label` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Entities of this type are maps (see Maps in docs/engine/maps.md). Inherited through
    /// `extends`.
    pub is_map: bool,
    /// Entities of this type are what the party holds together, such as its
    /// treasure: the GM's Party tab shows them and what they hold, and gives
    /// to them as to a character (see Entity types and attributes in
    /// DSL.md). Inherited through `extends`.
    #[serde(default)]
    pub party_store: bool,
    /// Who can see entities of this type (see Visibility in docs/engine/visibility.md). Everyone, if
    /// neither it nor a parent says.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    /// Who can see the attributes of entities of this type, for those which
    /// do not say (see Visibility in docs/engine/visibility.md). Everyone, if neither it nor a parent says.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attributes_visible: Option<Expr>,
    /// How its entities stand on a map (see Maps in docs/engine/maps.md). Inherited through
    /// `extends`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<TokenDef>,
    /// Makes its entities walls which rules can change (see Doors are entities
    /// in docs/engine/maps.md). Inherited through `extends`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub barrier: Option<BarrierDef>,
    /// An area which goes where its entities go, and what it does to those
    /// in it (see Zones in docs/dsl/maps.md). Inherited through `extends`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<ZoneDef>,
    /// Who gives its entities their orders: an expression over `self`
    /// giving an entity or `null`, whose seat takes their actions and turns
    /// (see Commanded entities in docs/dsl/maps.md). Inherited through `extends`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commanded_by: Option<Expr>,
    /// Its entities go with the one commanding them: a library character
    /// carries them, and a chapter keeps them with it (see Companions in
    /// docs/dsl/maps.md). Needs `commanded_by` to be an attribute of its own,
    /// `self.OWNER`. Inherited through `extends`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub companion: bool,
    /// What its entities cannot have: an expression over `self` giving
    /// statuses (see Immunity in docs/dsl/statuses.md). A type which extends another has
    /// both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub immune_to: Option<Expr>,
    /// Whether one of its entities can act now: an expression over `self`
    /// (see Who cannot act in docs/dsl/entity-types.md). The nearest on the chain applies; with
    /// none, they can always act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acts: Option<Expr>,
    /// Defaults of its own for attributes it inherits, by name, e.g. a
    /// monster's `SIDE` "monsters" where a creature's is "party" (see
    /// Defaults of a type's own in docs/dsl/entity-types.md). The nearest on the chain
    /// applies, before the attribute's own `default`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub defaults: Vec<(String, Expr)>,
    pub attributes: Vec<AttributeDef>,
    pub derived: Vec<DerivedDef>,
    pub slots: Vec<HolderDef>,
    pub containers: Vec<HolderDef>,
    /// The type of a status's instances, made for it as the game loads, so
    /// an instance is an entity like any other inside the engine. It is not
    /// written as an `entity_type`, and nothing lists it as one (see
    /// Instances in docs/engine/statuses.md).
    #[serde(default)]
    pub status: bool,
    /// Makes it an Ability Kind: its definitions are abilities (see
    /// Abilities in docs/dsl/abilities.md). Inherited through `extends`. The module for the browser
    /// has it too, as a draft can choose abilities (see Abilities chosen as a character is made in docs/engine/characters.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ability: Option<AbilityDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A `zone` block: an area which goes where its bearer goes, who it
/// reaches, and triggers on them (see Zones in docs/dsl/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneDef {
    /// Its name on the map and the Timeline, if not its type's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// An area, read with `self` the bearer.
    pub area: Expr,
    /// Who it reaches, a condition on `each`.
    pub who: Expr,
    /// Who is shown it, besides those who perceive its bearer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    /// A status each one it reaches has while inside.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// Names on every cell it covers, as a map's terrain has: a list of
    /// text, read with `self` the bearer, as a barrier's `stops` is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terrain: Option<Expr>,
    /// `"move"` and senses by name, or `"senses"`, as a wall's `stops`:
    /// nothing so stopped goes into, out of or across it. Read with `self`
    /// the bearer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops: Option<Expr>,
    pub triggers: Vec<ZoneTriggerDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A trigger in a zone: a map's trigger, with its `where` and `who` the
/// zone's, and `on` one moment or several.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneTriggerDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub on: Vec<TriggerOn>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub repeat: TriggerRepeat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remind: Option<Expr>,
    pub stop: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// An entity type's `barrier` block: where it runs is `at` of each entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BarrierDef {
    /// What it stops now: as a wall's `stops`, as an expression over `self`.
    /// `"move"` and every sense, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stops: Option<Expr>,
    /// Whether it is locked now: true or false, an expression over `self`,
    /// which the page draws with a lock mark. Never locked, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locked: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// An entity type's `token` block (see Maps in docs/engine/maps.md). Each argument is an
/// expression over `self`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TokenDef {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Expr>,
    /// How far above the ground it is, in the game's unit; 0 if it does not
    /// say (see The `token` block in docs/dsl/maps.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenery: Option<Expr>,
    /// It is out of the fight, e.g. dead, so the map draws it beneath the
    /// living, marked (see The `token` block in docs/dsl/maps.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub down: Option<Expr>,
    /// A mover cannot enter here. These two also read `mover`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Expr>,
    /// A mover cannot stop here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crowds: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stops: Option<Expr>,
    pub bars: Vec<BarDef>,
    pub badges: Vec<BadgeDef>,
    /// The lights it gives, each its own level and radius: a lamp's Bright
    /// Light and the Dim Light beyond it are two.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lights: Vec<LightDef>,
    pub sees: Vec<SeesDef>,
    pub appears: Vec<AppearsDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BarDef {
    pub name: String,
    pub value: Expr,
    /// Its most; the `max` of the attribute `value` reads, if it does not
    /// say (see An attribute's `max` and `min` in MVP36.md).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<Expr>,
    /// Who can see it, besides the GM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BadgeDef {
    pub name: String,
    pub text: Expr,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// Who can see it, besides the GM.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// The light a token gives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightDef {
    pub level: Expr,
    pub radius: Expr,
    /// The sense whose walls stop this light. `sight`, if it does not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped_by: Option<String>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A sense an entity has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeesDef {
    pub sense: String,
    /// `null` or missing is no limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// How an entity looks to a sense.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppearsDef {
    pub sense: String,
    /// False means that sense does not find it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeDef {
    pub name: String,
    pub ty: AttrType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub hidden: bool,
    /// Who can see it (see Visibility in docs/engine/visibility.md). Everyone, if it does not say.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    /// Whether its changes are told in the Event Log at all.
    pub logged: bool,
    /// Who is told them, besides the GM, if `logged` says a condition (with
    /// `self` the entity and `viewer` the one reading). Everyone, if it does not.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logged_to: Option<Expr>,
    /// One line, always shown where this is chosen (see Help in docs/page/making-a-character.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<Expr>,
    /// More, shown on request.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<Expr>,
    /// What is said, read on the entity which pays, when a cost of this
    /// cannot be paid, in place of "<Label>: needs N, has M" (see Costs in docs/dsl/abilities.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unpaid: Option<Expr>,
    /// It belongs to the seat, as a scenario sets it up, and a character from
    /// a library does not bring a value of its own (see Decks and making entities in docs/engine/decks.md).
    pub seat: bool,
    /// Who besides the GM may write it, outside the rules: its player, for
    /// notes (see Notes in docs/engine/sheets.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub written_by_player: bool,
    /// The most and least it may be, read on the entity, which every
    /// write and bonus is held to (see An attribute's `max` and `min` in
    /// MVP36.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<Expr>,
    /// When it fills again, a budget's refill: on these events, to its
    /// `to`, or its `max`, or its default (see Budgets in MVP36.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refill: Option<RefillDef>,
    /// The section of the editor's form it is in, e.g. "Abilities" (see
    /// Forms derived from the game system in MVP44.md). Text for the
    /// editor, as `label` is: it changes nothing in play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Whether the editor's form folds it, with the rest of its section,
    /// until opened: a rare field. It changes nothing in play.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub folded: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DerivedDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// As for an attribute.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub short: Option<Expr>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<Expr>,
    /// Not shown in views, e.g. a value used only to work out others.
    #[serde(default)]
    pub hidden: bool,
    /// Who can see it (see Visibility in docs/engine/visibility.md). Everyone, if it does not say.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    pub value: Expr,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A slot (holds at most one entity) or a container (holds any number).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HolderDef {
    pub name: String,
    /// Its name as the game says it, e.g. "Main hand"; its key spoken if
    /// there is none (see `GameDefinition::holder_label`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub label: Option<String>,
    pub holds: String,
    /// A container with a top and a bottom, e.g. a deck (see Decks and making entities in docs/engine/decks.md).
    pub ordered: bool,
    /// The most a container can hold, with `self` as the entity which has it.
    /// Missing, likewise.
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacity: Option<Expr>,
    /// Who sees into it, with `self` as the entity which has it, e.g. a hand
    /// its holder, and a discard pile everyone (see Who sees into a container
    /// in docs/dsl/containers.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contents_visible: Option<Expr>,
    /// A container whose contents grant, as a slot's do (see Several classes
    /// in docs/engine/characters.md). A slot always grants, so it is false for one.
    #[serde(default)]
    pub grants: bool,
    /// Whether it holds what an entity was made by (a background, a skill
    /// chosen, a class), not what it carries, so the GM's Give an item
    /// lists what it holds after what is carried (see Slots and
    /// containers in DSL.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub record: bool,
    /// Of an ordered container, another which holds the same cards, with
    /// `self` as the entity which has it: where a card the GM asks a player
    /// to draw goes, and what a `draw` with no `refill` gathers again when
    /// this runs out (see Decks in docs/dsl/containers.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub discard: Option<Expr>,
    /// Of a container, how much of its `capacity` each entity in it takes,
    /// with `self` as the entity which has the container and `each` as the
    /// one held. Missing, 1 (see Sizes in docs/dsl/containers.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub size: Option<Expr>,
    /// Of a container, whether it may be filled past its `capacity`, and is
    /// then over it, not refused (see Sizes in docs/dsl/containers.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub overfill: bool,
    /// Of a slot, the names of the other slots of the same entity which
    /// what is put in it also fills, with `self` as the entity which has the
    /// slot and `each` as the one put in (see Filling several slots in docs/dsl/containers.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub spans: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefinitionDef {
    pub name: String,
    pub entity_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<Expr>,
    /// What it does, in more words than its description (see Help in
    /// docs/page/making-a-character.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<Expr>,
    /// A picture in the game system's `art` folder, e.g. `leap.webp`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// How far down the picture its subject is, as a percentage from 0 to
    /// 100, where a picture is cropped to a box wider than it is tall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_focus: Option<u8>,
    pub values: Vec<(String, Expr)>,
    /// Abilities an entity made from it starts with (see Abilities in docs/dsl/abilities.md).
    #[serde(default)]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub abilities: Vec<String>,
    /// Abilities it gives whoever holds it in a slot. The module for the
    /// browser has them too, as a draft shows what it grants (see Abilities chosen as a character is made in docs/engine/characters.md).
    #[serde(default)]
    pub grants: Vec<String>,
    /// What an entity made from it holds, made with it: each slot or
    /// container, and the definitions in it (see Definitions in
    /// DSL.md). The module for the browser makes no entities from them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub holds: Vec<(String, Vec<String>)>,
    /// How an ability made from it gets its uses back, in place of its
    /// kind's `recovers` (see Abilities in docs/dsl/abilities.md). The module for the
    /// browser makes no recoveries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub recharge: Vec<RechargeDef>,
    /// What it grants by its level, from a table (see Advancement in docs/engine/characters.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progression: Option<ProgressionDef>,
    /// Its `grant` blocks: a status or an ability each, given while a
    /// condition holds, and perhaps hidden from the player until it is (see
    /// What a definition gives in docs/dsl/abilities.md). The module for the browser
    /// makes no statuses, so has none (see Module budget in docs/page/module.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub gives: Vec<GrantDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A definition's `grant` block: one status or one ability, given to the
/// first holder up the chain who can have it, its bearer, while `when`
/// holds (see What a definition gives in docs/dsl/abilities.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrantDef {
    pub name: String,
    pub gives: Given,
    /// What the item's sheet says it gives, e.g. "While attuned: +2 AC".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Expr>,
    /// With `self` the definition's entity and `bearer` the one it would
    /// reach. With none, it always gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// Not told to the bearer's player until it is given.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What a `grant` gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Given {
    /// A status, by name.
    Status(String),
    /// An ability, by its definition's name.
    Ability(String),
}

impl Given {
    /// The status's or the definition's name.
    pub fn name(&self) -> &str {
        match self {
            Given::Status(n) | Given::Ability(n) => n,
        }
    }
}

/// One way an ability gets its uses back: by a recovery, `gives` of them,
/// dice or a number, or all of them; or by an event sent to its holder,
/// rolling `roll` and getting them all back on `needs` or more (see
/// Abilities in docs/dsl/abilities.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RechargeDef {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gives: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub roll: Option<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A definition's `progression`: each row of `table` whose key is no more
/// than `level`, read on the entity made from it, grants the definitions in
/// its `column` (see Abilities in docs/dsl/abilities.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgressionDef {
    pub table: String,
    pub level: Expr,
    pub column: String,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Whether a name can be a picture in a game system's `art` folder. It is a
/// file name and no more, so it can never lead out of that folder.
pub fn is_art_file(name: &str) -> bool {
    let Some((stem, kind)) = name.rsplit_once('.') else {
        return false;
    };
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-';
    !stem.is_empty() && stem.chars().all(plain) && matches!(kind, "webp" | "png" | "jpg")
}
