//! Commands: what a game system offers the GM, run on the entities the GM
//! selects, with values the GM gives (see Commands in docs/engine/gm.md).

use std::collections::BTreeMap;

use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{
    AttrType, BlockKind, CommandDef, GameDefinition, ParamDef, ParamType,
};
use serde::{Deserialize, Serialize};

use super::effects::value_problem;
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, Scope};
use crate::storage::Storage;
use crate::world::{EntityId, TickStart, Value, World};

/// A command, as the GM is offered it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandOffer {
    pub command: String,
    pub label: String,
    /// The entity type it runs on.
    pub on: String,
    /// Whether the game offers it for the whole party at once, as a rest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub party: bool,
    /// Whether the game offers it on a creature in a fight, as Yield.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fight: bool,
    /// Whether it runs once, on the one entity the GM names, as a
    /// creature's reaction does (see `one` in Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one: bool,
    /// What it does and takes, in the game's words, for its dialog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// Where among the party's commands it comes first (see `party_at` in
    /// Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub party_at: Vec<String>,
    /// A line for each it was asked about, its `note` read as that one
    /// (see `GET .../commands?on=`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<CommandNote>,
    pub params: Vec<ParamOffer>,
}

/// One line of a command's `note`, for one entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandNote {
    pub entity: EntityId,
    pub text: String,
}

/// What the GM is asked for one value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamOffer {
    pub name: String,
    pub label: String,
    pub kind: ParamKind,
    /// What it is if the GM gives nothing, if it can be left out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    /// The values to choose from, if it is a choice. A definition of a
    /// type with no `options` is a choice of the game's definitions of that
    /// type, and of types extending it, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<Value>>,
    /// For a choice whose `default` works out as `null`: nothing is chosen
    /// until the GM chooses, not the first of `options` (see Commands in
    /// docs/dsl/commands.md). For several a command runs on, where it does
    /// for any of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub blank: bool,
    /// What each option is called, for options which are not shown as they
    /// are, as definitions are by their names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    /// For an entity, the type it is of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    /// For a definition, the type its definitions are of, when it names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub definition_of: Option<String>,
    /// A whole number shared between those it runs on, not given to each
    /// (see `share` in Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub share: bool,
    /// Whether its `options` or `default` read `self`, so they are worked out
    /// for each entity the command runs on (see Commands in
    /// docs/dsl/commands.md). Until the command is asked about those it runs
    /// on (`GET .../commands?on=`), its `options` and `default` are not given.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reads_self: bool,
    /// For a parameter which reads `self`, what each entity asked about is
    /// offered, in entity order. `options` and `default` are then what holds
    /// for every one of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub each: Vec<ParamEach>,
}

/// What one entity is offered for a parameter which reads `self`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamEach {
    pub entity: EntityId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<Value>>,
}

/// What Add a trigger offers the GM (see Triggers in docs/engine/maps.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerOffers {
    /// The events a GM may send, those with a `label`, in the order
    /// written.
    pub events: Vec<EventOffer>,
    /// The kinds Who offers: each entity type of something on one of the
    /// world's maps, and each type it extends, in the game's order.
    pub kinds: Vec<KindOffer>,
    /// The type Who starts at, if one covers all of `kinds`: the one type
    /// at the top of them, so anyone who steps on a cell, whatever side,
    /// is of it. None when the kinds have more than one top.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anyone: Option<String>,
    /// The places Move them to offers: each which holds a map and which the
    /// scenario names, in entity order.
    pub places: Vec<PlaceOffer>,
    /// The scenario's prepared encounters, in the order written.
    pub encounters: Vec<EncounterOffer>,
    /// The scenario's endings, in the order written, which a trigger may
    /// end it with.
    #[serde(default)]
    pub endings: Vec<EncounterOffer>,
    /// The labels of the game's recipes, which make more than a trigger can
    /// (a trap found and disarmed, a door), so the form can point there.
    #[serde(default)]
    pub recipes: Vec<String>,
}

/// An event a GM may send, with what the GM is asked for each value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventOffer {
    pub name: String,
    pub label: String,
    pub params: Vec<ParamOffer>,
}

/// Anyone of a kind, for Who, e.g. `{"entity_type": "creature", "label":
/// "Any creature"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KindOffer {
    pub entity_type: String,
    pub label: String,
}

/// A place a trigger can move someone to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaceOffer {
    pub id: EntityId,
    pub name: String,
}

/// A prepared encounter a trigger can start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncounterOffer {
    pub name: String,
    pub label: String,
}

/// The kind of value the GM is asked for, as a client offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamKind {
    Number,
    Text,
    Bool,
    Point,
    Region,
    Status,
    Entity,
    Definition,
    List,
}

/// The value given a parameter, or its default worked out. A default which
/// reads nothing yet, as the worth of a fight which has not ended, is no
/// default.
fn given_or_default(
    game: &GameDefinition,
    eval: &Eval,
    p: &ParamDef,
    given: Option<&Value>,
    label: &str,
    scope: &Scope,
) -> Result<Value, String> {
    let value = match (given, &p.default) {
        (Some(v), _) => return Ok(v.clone()),
        (None, Some(d)) => eval
            .eval(d, scope)
            .map_err(|e| super::error_text(game, &e))?,
        (None, None) => Value::Null,
    };
    match value {
        Value::Null => Err(format!("{label} needs a value.")),
        v => Ok(v),
    }
}

/// What a parameter's `options` are, worked out.
fn allowed_options(
    game: &GameDefinition,
    eval: &Eval,
    options: &Expr,
    label: &str,
    scope: &Scope,
) -> Result<Vec<Value>, String> {
    match eval.eval(options, scope) {
        Ok(Value::List(items)) => Ok(items),
        Ok(other) => Err(format!(
            "The options of {label} must be a list, but are {}.",
            other.type_name()
        )),
        Err(e) => Err(super::error_text(game, &e)),
    }
}

/// The values a command is run with on `id`: those the GM gave, and for a
/// parameter whose `default` or `options` read `self`, its default worked out
/// for `id` where the GM gave none, and the value held to `id`'s own options.
/// Or why `id` is skipped (see Commands in docs/dsl/commands.md).
pub(super) fn own_values(
    game: &GameDefinition,
    world: &World,
    command: &CommandDef,
    id: EntityId,
    values: &BTreeMap<String, Value>,
) -> Result<BTreeMap<String, Value>, String> {
    let mut own = values.clone();
    let eval = Eval::new(game, world);
    let scope = Scope::of_self(Some(id));
    for p in command.params.iter().filter(|p| param_reads_self(p)) {
        let label = p.label.clone().unwrap_or_else(|| p.name.clone());
        let value = given_or_default(game, &eval, p, own.get(&p.name), &label, &scope)?;
        if let Some(options) = &p.options {
            let allowed = allowed_options(game, &eval, options, &label, &scope)?;
            if !allowed.contains(&value) {
                let name = match eval.get(None, &Value::Entity(id), "name") {
                    Ok(Value::String(name)) => name,
                    _ => format!("#{}", id.0),
                };
                let words: Vec<String> = allowed
                    .iter()
                    .map(|v| match eval.get(None, v, "name") {
                        Ok(Value::String(name))
                            if matches!(v, Value::Entity(_))
                                || v.block_name(BlockKind::Definition).is_some() =>
                        {
                            name
                        }
                        _ => eval.value_text(v),
                    })
                    .collect();
                return Err(if words.is_empty() {
                    format!("{label} has nothing to choose from for {name}.")
                } else {
                    format!("{label} must be one of {} for {name}.", words.join(", "))
                });
            }
        }
        own.insert(p.name.clone(), value);
    }
    Ok(own)
}

/// Whether a parameter's `options` or `default` read `self`.
pub(super) fn param_reads_self(p: &ParamDef) -> bool {
    p.options.iter().chain(&p.default).any(|e| e.reads_self())
}

/// A parameter as it is offered, before its default and options are worked
/// out.
fn plain_offer(p: &ParamDef) -> ParamOffer {
    let (entity_type, definition_of) = match &p.ty {
        Some(ParamType::Value(AttrType::Entity(t))) => (Some(t.clone()), None),
        Some(ParamType::Value(AttrType::Definition(Some(t)))) => (None, Some(t.clone())),
        _ => (None, None),
    };
    ParamOffer {
        name: p.name.clone(),
        label: p.label.clone().unwrap_or_else(|| p.name.clone()),
        kind: match &p.ty {
            Some(ParamType::Value(ty) | ParamType::Attribute(ty)) => kind_of(ty),
            None => ParamKind::Text,
        },
        default: None,
        options: None,
        blank: false,
        labels: None,
        entity_type,
        definition_of,
        share: p.share,
        reads_self: param_reads_self(p),
        each: Vec::new(),
    }
}

fn kind_of(ty: &AttrType) -> ParamKind {
    match ty {
        AttrType::Number => ParamKind::Number,
        AttrType::String | AttrType::Enum(_) => ParamKind::Text,
        AttrType::Bool => ParamKind::Bool,
        AttrType::Point => ParamKind::Point,
        AttrType::Region => ParamKind::Region,
        AttrType::Status => ParamKind::Status,
        // Never a parameter's: only a table's column holds one (see Random
        // tables in docs/dsl/tables.md)
        AttrType::Encounter => ParamKind::Text,
        AttrType::Entity(_) => ParamKind::Entity,
        AttrType::Definition(_) => ParamKind::Definition,
        AttrType::List(_) | AttrType::Set(_) => ParamKind::List,
    }
}

/// The values the GM gave a command, an ask, or an event a trigger sends,
/// called `label`, each checked against its param, with its options
/// worked out in the world as it is, and with the defaults of those not
/// given; or why they cannot be taken.
pub(super) fn judge_values(
    game: &GameDefinition,
    world: &World,
    params: &[ParamDef],
    label: &str,
    values: &BTreeMap<String, Value>,
) -> Result<BTreeMap<String, Value>, String> {
    if let Some(name) = values
        .keys()
        .find(|k| !params.iter().any(|p| &p.name == *k))
    {
        return Err(format!("{label} has no value `{name}`."));
    }
    let eval = Eval::new(game, world);
    let scope = Scope::new();
    let mut given = BTreeMap::new();
    for p in params {
        let label = p.label.clone().unwrap_or_else(|| p.name.clone());
        // A default which reads `self` is worked out for each entity the
        // command runs on, as it runs, and its options are held to then
        let own_default = p.default.as_ref().is_some_and(|d| d.reads_self());
        if own_default && !values.contains_key(&p.name) {
            continue;
        }
        let value = given_or_default(game, &eval, p, values.get(&p.name), &label, &scope)?;
        if let Some(ParamType::Value(ty)) = &p.ty
            && let Some(problem) = value_problem(game, world, &value, ty)
        {
            return Err(format!("{label} is {}, but {problem}.", ty.describe()));
        }
        if let Some(options) = p.options.as_ref().filter(|o| !o.reads_self()) {
            let allowed = allowed_options(game, &eval, options, &label, &scope)?;
            if !allowed.contains(&value) {
                // A definition is called by its name, as the GM reads it, and
                // an option the game names in words by them
                let words: Vec<String> = allowed
                    .iter()
                    .map(|v| match eval.get(None, v, "name") {
                        _ if p.option_label.is_some() => p
                            .option_label
                            .as_ref()
                            .and_then(|named| {
                                eval.text(named, &scope.clone().with("each", v.clone()))
                                    .ok()
                            })
                            .unwrap_or_else(|| eval.value_text(v)),
                        Ok(Value::String(name))
                            if v.block_name(BlockKind::Definition).is_some() =>
                        {
                            name
                        }
                        _ => eval.value_text(v),
                    })
                    .collect();
                return Err(format!("{label} must be one of {}.", words.join(", ")));
            }
        }
        given.insert(p.name.clone(), value);
    }
    Ok(given)
}

impl<S: Storage> Game<S> {
    /// The game system's commands, in the order written.
    pub fn commands(&self) -> Vec<CommandOffer> {
        self.game
            .commands
            .iter()
            .map(|c| self.command_offer(c))
            .collect()
    }

    /// One command, as the GM is offered it, by name.
    pub fn command_named(&self, name: &str) -> Option<CommandOffer> {
        self.game.command(name).map(|c| self.command_offer(c))
    }

    fn command_offer(&self, c: &CommandDef) -> CommandOffer {
        CommandOffer {
            command: c.name.clone(),
            label: c.label.clone(),
            on: c.on.clone(),
            party: c.party,
            fight: c.fight,
            one: c.one,
            help: c.help.clone(),
            party_at: c.party_at.clone(),
            notes: Vec::new(),
            params: self.param_offers(&c.params),
        }
    }

    /// The `note` of each command which has one, read for each of `on` it is
    /// for, in entity order: what a dialog says of each it is to run on. A
    /// note which cannot be worked out is left out.
    pub fn command_notes(&self, on: &[EntityId]) -> BTreeMap<String, Vec<CommandNote>> {
        let eval = Eval::new(&self.game, &self.world);
        let mut out = BTreeMap::new();
        for c in self.game.commands.iter().filter(|c| c.note.is_some()) {
            let Some(note) = &c.note else { continue };
            let notes: Vec<CommandNote> = self
                .of_type(on, &c.on)
                .into_iter()
                .filter_map(|id| {
                    let text = eval.text(note, &Scope::of_self(Some(id))).ok()?;
                    Some(CommandNote { entity: id, text })
                })
                .collect();
            out.insert(c.name.clone(), notes);
        }
        out
    }

    /// What Add a trigger offers: the events the game gives a `label`, with
    /// their options worked out in the world as it is now, as a command's
    /// are; who by kind; where to move them; and which encounter to start.
    pub fn trigger_offers(&self) -> TriggerOffers {
        let events = self
            .game
            .events
            .iter()
            .filter_map(|e| {
                Some(EventOffer {
                    name: e.name.clone(),
                    label: e.label.clone()?,
                    params: self.param_offers(&e.params),
                })
            })
            .collect();
        // What stands on a map itself, not as something held by one which does
        // (a background, a skill, an item carried), and each type it is
        let mut types = std::collections::BTreeSet::new();
        for e in &self.world.entities {
            if e.is_instance() || e.location.as_ref().and_then(|l| l.placement()).is_none() {
                continue;
            }
            let mut ty = Some(e.entity_type.as_str());
            while let Some(t) = ty.filter(|t| types.insert(t.to_string())) {
                ty = self.game.entity_type(t).and_then(|d| d.extends.as_deref());
            }
        }
        let standing: Vec<&charming_rpg_dsl::model::EntityTypeDef> = self
            .game
            .entity_types
            .iter()
            .filter(|t| types.contains(&t.name))
            .collect();
        let mut tops = standing.iter().filter(|t| t.extends.is_none());
        let anyone = match (tops.next(), tops.next()) {
            (Some(top), None) => Some(top.name.clone()),
            _ => None,
        };
        let kinds = standing
            .iter()
            .map(|t| KindOffer {
                entity_type: t.name.clone(),
                label: super::triggers::any_of_type(&self.game, &t.name),
            })
            .collect();
        let places = self
            .world
            .entities
            .iter()
            .filter(|e| e.key.is_some() && self.world.maps.contains_key(&e.id))
            .map(|e| PlaceOffer {
                id: e.id,
                name: self.name(e.id),
            })
            .collect();
        let encounters = self
            .game
            .encounters
            .iter()
            .map(|e| EncounterOffer {
                name: e.name.clone(),
                label: e.label.clone().unwrap_or_else(|| e.name.clone()),
            })
            .collect();
        let endings = self
            .game
            .endings
            .iter()
            .map(|e| EncounterOffer {
                name: e.name.clone(),
                label: e.label().to_string(),
            })
            .collect();
        TriggerOffers {
            events,
            kinds,
            anyone,
            places,
            encounters,
            endings,
            recipes: self.game.recipes.iter().map(|r| r.label.clone()).collect(),
        }
    }

    /// What the GM is asked for each of a command's, an ask's or an
    /// event's values.
    pub(super) fn param_offers(&self, params: &[ParamDef]) -> Vec<ParamOffer> {
        self.param_offers_on(params, &[])
    }

    /// What the GM is asked for each value of a command, as it is for
    /// `on`, each of its type: a parameter which reads `self` is worked
    /// out for each, and offers what holds for all of them.
    pub fn command_params_on(&self, command: &str, on: &[EntityId]) -> Option<Vec<ParamOffer>> {
        let def = self.game.command(command)?;
        let on = self.of_type(on, &def.on);
        Some(self.param_offers_on(&def.params, &on))
    }

    /// `param_offers`, with a parameter which reads `self` worked out for
    /// each of `on`.
    fn param_offers_on(&self, params: &[ParamDef], on: &[EntityId]) -> Vec<ParamOffer> {
        let eval = self.eval();
        let scope = Scope::new();
        params
            .iter()
            .map(|p| {
                if param_reads_self(p) {
                    return self.param_offer_each(p, on);
                }
                let mut options = p.options.as_ref().map(|o| match eval.eval(o, &scope) {
                    Ok(Value::List(items)) => items,
                    _ => Vec::new(),
                });
                let mut labels = None;
                // Options of a definition are called by their names, as
                // all of its type are
                if let (Some(items), Some(ParamType::Value(AttrType::Definition(_)))) =
                    (&options, &p.ty)
                {
                    let named: Option<Vec<String>> = items
                        .iter()
                        .map(|v| match eval.get(None, v, "name") {
                            Ok(Value::String(s)) => Some(s),
                            _ => None,
                        })
                        .collect();
                    labels = named;
                }
                // Options the game names in words, as an input's are, while
                // the value stays the key
                if let (Some(items), Some(named)) = (&options, &p.option_label) {
                    labels = Some(
                        items
                            .iter()
                            .map(|v| {
                                eval.text(named, &scope.clone().with("each", v.clone()))
                                    .unwrap_or_else(|_| eval.value_text(v))
                            })
                            .collect(),
                    );
                }
                if options.is_none()
                    && let Some(ParamType::Value(AttrType::Definition(Some(of)))) = &p.ty
                {
                    let named = self.definitions_of(of);
                    labels = Some(named.iter().map(|(_, label)| label.clone()).collect());
                    options = Some(named.into_iter().map(|(v, _)| v).collect());
                }
                let default = p.default.as_ref().and_then(|d| eval.eval(d, &scope).ok());
                ParamOffer {
                    blank: options.is_some() && default == Some(Value::Null),
                    default: default.filter(|v| *v != Value::Null),
                    options,
                    labels,
                    ..plain_offer(p)
                }
            })
            .collect()
    }

    /// A parameter which reads `self`, as each of `on` is offered it: what
    /// they are all offered, and what each is (see Commands in
    /// docs/dsl/commands.md).
    fn param_offer_each(&self, p: &ParamDef, on: &[EntityId]) -> ParamOffer {
        let eval = self.eval();
        let mut offer = plain_offer(p);
        for id in on {
            let own = Scope::of_self(Some(*id));
            let default = p.default.as_ref().and_then(|d| eval.eval(d, &own).ok());
            offer.blank |= p.options.is_some() && default == Some(Value::Null);
            offer.each.push(ParamEach {
                entity: *id,
                default: default.filter(|v| *v != Value::Null),
                options: p.options.as_ref().map(|o| match eval.eval(o, &own) {
                    Ok(Value::List(items)) => items,
                    _ => Vec::new(),
                }),
            });
        }
        let Some(first) = offer.each.first() else {
            return offer;
        };
        // What every one is offered, in the order of the first's list
        offer.options = first.options.as_ref().map(|list| {
            list.iter()
                .filter(|v| {
                    offer
                        .each
                        .iter()
                        .all(|e| e.options.as_ref().is_none_or(|o| o.contains(v)))
                })
                .cloned()
                .collect()
        });
        offer.default = first
            .default
            .clone()
            .filter(|d| offer.each.iter().all(|e| e.default.as_ref() == Some(d)))
            .filter(|d| offer.options.as_ref().is_none_or(|o| o.contains(d)));
        // Options the game names in words, read with the first as `self`
        // (see `option_label` in Asks in docs/dsl/asks.md)
        if let (Some(items), Some(named), Some(id)) = (&offer.options, &p.option_label, on.first())
        {
            let own = Scope::of_self(Some(*id));
            offer.labels = Some(
                items
                    .iter()
                    .map(|v| {
                        eval.text(named, &own.clone().with("each", v.clone()))
                            .unwrap_or_else(|_| eval.value_text(v))
                    })
                    .collect(),
            );
            return offer;
        }
        // Each is called by its name, as a definition or an entity is
        offer.labels = offer.options.as_ref().and_then(|items| {
            items
                .iter()
                .map(|v| match v {
                    Value::Entity(_) | Value::Block { .. } => match eval.get(None, v, "name") {
                        Ok(Value::String(s)) => Some(s),
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        });
        offer
    }

    /// The game's definitions of type `of`, or of a type extending it, each
    /// with its name, in order of name, then key (see Ordering in docs/dsl/language-rules.md).
    pub(super) fn definitions_of(&self, of: &str) -> Vec<(Value, String)> {
        self.named_definitions(|d| self.game.is_a(&d.entity_type, of))
            .into_iter()
            .map(|(key, name)| (Value::block(BlockKind::Definition, &key), name))
            .collect()
    }

    /// Every definition of the game, by its key, with its name, in order of
    /// name, then key, as the GM chooses one to make (see The GM's screen
    /// in docs/page/gm-screen.md).
    pub fn definitions_named(&self) -> Vec<(String, String)> {
        self.named_definitions(|_| true)
    }

    /// The definitions `keep` keeps, each with its name, or its key if it
    /// has none, in order of name, then key.
    fn named_definitions(
        &self,
        keep: impl Fn(&charming_rpg_dsl::model::DefinitionDef) -> bool,
    ) -> Vec<(String, String)> {
        let eval = self.eval();
        let scope = Scope::new();
        let mut named: Vec<(String, String)> = self
            .game
            .definitions
            .iter()
            .filter(|d| keep(d))
            .map(|d| {
                let name = d
                    .display_name
                    .as_ref()
                    .and_then(|n| match eval.eval(n, &scope) {
                        Ok(Value::String(s)) => Some(s),
                        _ => None,
                    });
                (d.name.clone(), name.unwrap_or_else(|| d.name.clone()))
            })
            .collect();
        named.sort_by(|(a, x), (b, y)| x.cmp(y).then_with(|| a.cmp(b)));
        named
    }

    /// The values the GM gave a command or an ask, called `label`, each
    /// checked against its param, with the defaults of those not given; or
    /// why they cannot be taken.
    pub(super) fn judge_params(
        &self,
        params: &[ParamDef],
        label: &str,
        values: &BTreeMap<String, Value>,
    ) -> Result<BTreeMap<String, Value>, String> {
        judge_values(&self.game, &self.world, params, label, values)
    }

    /// Those of `on` which are entities of `on_type`, not instances, in
    /// entity order, each once (see Ordering in docs/dsl/language-rules.md).
    pub(super) fn of_type(&self, on: &[EntityId], on_type: &str) -> Vec<EntityId> {
        let mut targets: Vec<EntityId> = on
            .iter()
            .copied()
            .filter(|id| {
                self.world
                    .entity(*id)
                    .is_some_and(|e| !e.is_instance() && self.game.is_a(&e.entity_type, on_type))
            })
            .collect();
        let order = |id: &EntityId| self.world.entities.iter().position(|e| e.id == *id);
        targets.sort_by_key(order);
        targets.dedup();
        targets
    }

    /// Of `on`, those a command does not run on, as they are not of its
    /// type, or not there.
    pub fn left_out_of(&self, command: &str, on: &[EntityId]) -> Vec<EntityId> {
        match self.game.command(command) {
            Some(def) => self.not_a(on, &def.on),
            None => on.to_vec(),
        }
    }

    /// Those of `on` a command is not offered on: those it is not for, and
    /// those its `when` is false of, read with `self` as each (see Commands
    /// in docs/dsl/commands.md). A `when` which cannot be worked out offers it.
    pub fn not_offered_on(&self, command: &str, on: &[EntityId]) -> Vec<EntityId> {
        let Some(def) = self.game.command(command) else {
            return on.to_vec();
        };
        let mut out = self.not_a(on, &def.on);
        if let Some(when) = &def.when {
            let eval = Eval::new(&self.game, &self.world);
            let off: Vec<EntityId> = on
                .iter()
                .copied()
                .filter(|id| {
                    !out.contains(id)
                        && !eval
                            .condition(when, &Scope::of_self(Some(*id)))
                            .unwrap_or(true)
                })
                .collect();
            out.extend(off);
        }
        out
    }

    /// Those of `on` an ask is not for (see Asks in docs/dsl/asks.md).
    pub fn left_out_of_ask(&self, ask: &str, on: &[EntityId]) -> Vec<EntityId> {
        match self.game.ask(ask) {
            Some(def) => self.not_a(on, &def.on),
            None => on.to_vec(),
        }
    }

    /// Those of `on` which are not of type `ty`.
    fn not_a(&self, on: &[EntityId], ty: &str) -> Vec<EntityId> {
        on.iter()
            .copied()
            .filter(|id| {
                !self
                    .world
                    .entity(*id)
                    .is_some_and(|e| !e.is_instance() && self.game.is_a(&e.entity_type, ty))
            })
            .collect()
    }

    /// The GM runs a command on each of `on` it fits, in entity order, with
    /// `values`, as one tick. It sets things off as an action does, asks for
    /// no time, and uses up nobody's turn.
    pub fn run_command(
        &mut self,
        command: &str,
        on: &[EntityId],
        values: BTreeMap<String, Value>,
    ) -> Result<Outcome, GameError> {
        self.command_tick(command, on, values, false)
    }

    /// `run_command`, run secretly: what it works out, its rolls, values
    /// and messages, is for the GM alone, and no seat is offered a reaction
    /// to it. What it changes is seen as ever (see Secret rolls in
    /// docs/engine/visibility.md).
    pub fn run_command_secretly(
        &mut self,
        command: &str,
        on: &[EntityId],
        values: BTreeMap<String, Value>,
    ) -> Result<Outcome, GameError> {
        self.command_tick(command, on, values, true)
    }

    fn command_tick(
        &mut self,
        command: &str,
        on: &[EntityId],
        values: BTreeMap<String, Value>,
        secret: bool,
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        let Some(def) = self.game.command(command) else {
            return rejected(format!("This game system has no command `{command}`."));
        };
        if let Some(reason) = self.tick_refusal() {
            return rejected(reason);
        }
        let targets = self.of_type(on, &def.on);
        if targets.is_empty() {
            return rejected(format!(
                "{} is only for a {}, and none is chosen.",
                def.label, def.on
            ));
        }
        if def.one && targets.len() > 1 {
            return rejected(format!(
                "{} is run on one {}, which the GM names, and {} are chosen.",
                def.label,
                def.on,
                targets.len()
            ));
        }
        let given = match self.judge_params(&def.params, &def.label, &values) {
            Ok(given) => given,
            Err(reason) => return rejected(reason),
        };
        for p in def.params.iter().filter(|p| p.share) {
            if let Some(Value::Number(n)) = given.get(&p.name)
                && n.to_int().is_none()
            {
                return rejected(format!(
                    "{} is shared between those chosen, so it is a whole number.",
                    p.name
                ));
            }
        }
        let start = TickStart::Command {
            command: command.to_string(),
            on: targets,
            values: given,
            secret,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }
}
