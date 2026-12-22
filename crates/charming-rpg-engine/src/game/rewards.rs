//! Rewards a GM may give: what the game offers an ending to give, whom it
//! may be given to in this world, and rewards chosen put into words (see
//! Procedures offered as rewards in docs/dsl/procedures.md, and Endings in ENGINE.md).

use serde::Serialize;

use charming_rpg_dsl::chosen::{Given, GivenTo, Reward};
use charming_rpg_dsl::model::{AttrType, ParamType, ProcedureDef};

use super::Game;
use super::commands::ParamOffer;
use crate::storage::Storage;
use crate::world::EntityId;

/// A procedure the game offers as a reward, with what the GM is asked for
/// each of its values. The parameter given to is `kind` `entity`, with its
/// `entity_type`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RewardOffer {
    pub name: String,
    pub label: String,
    pub params: Vec<ParamOffer>,
}

/// A scenario's own entity a reward may be given to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OwnOffer {
    pub key: String,
    pub name: String,
}

/// A type of entity New... may make, to give a reward to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewOffer {
    pub entity_type: String,
    pub label: String,
}

/// A number a new definition may be given beside its name, from what its
/// type declares: an attribute which is labelled, not hidden, and a number,
/// e.g. an item's Weight and Cost (gp) in a fifth edition game. `default` is what it is if not
/// set, where the type writes it as a number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewField {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

/// A type of definition New item... may make, with the numbers it may be
/// given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewDefinition {
    pub entity_type: String,
    pub label: String,
    pub fields: Vec<NewField>,
}

/// Whom a reward may be given to, where a procedure's parameter is of
/// `entity_type`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToOffer {
    pub entity_type: String,
    /// Whether each character in a seat fits: each is of the type.
    pub seated: bool,
    /// The scenario's own of the type, which no seat plays.
    pub own: Vec<OwnOffer>,
    /// The types an entity may be made of: each extends the type, is not
    /// abstract, is played by no seat, and has every attribute defaulted.
    pub new: Vec<NewOffer>,
}

/// The kinds of definition New item... may make, where a reward chooses
/// one of definitions of `definition_of`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DefinitionOffer {
    pub definition_of: String,
    /// Each type which is, or extends, it, is not abstract, and has every
    /// attribute defaulted.
    pub new: Vec<NewDefinition>,
}

/// What the Endings tab offers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RewardOffers {
    pub offers: Vec<RewardOffer>,
    pub to: Vec<ToOffer>,
    pub definitions: Vec<DefinitionOffer>,
}

/// An attribute a condition may compare, as the game labels it. `kind` is
/// `number`, `text` (a string, or one of an enum's `options`) or `bool`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttrOffer {
    pub name: String,
    pub label: String,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// For a `text` attribute with no `options`, what the world's creatures
    /// hold for it, in order, if only a few do: a side's name, say. Offered
    /// to choose from, and no more than that.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seen: Vec<String>,
}

/// A status a condition may ask for, as the game labels it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusOffer {
    pub name: String,
    pub label: String,
}

/// What a condition may say of one entity, or of each character in a seat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Subject {
    pub attributes: Vec<AttrOffer>,
    pub statuses: Vec<StatusOffer>,
}

/// A scenario's own entity a condition may speak of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WhoOffer {
    pub key: String,
    pub name: String,
    pub entity_type: String,
    #[serde(flatten)]
    pub subject: Subject,
}

/// What an ending's `likely` may say, chosen from the game's own words:
/// of whom, `who`, and of each character in a seat, `seated`, which is
/// `None` where no seat is played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConditionOffers {
    pub who: Vec<WhoOffer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seated: Option<Subject>,
    /// The scenario's maps, to say where someone is: `entity.<key>`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub maps: Vec<PlaceOffer>,
    /// The regions of the scenario's maps, by name: `region.<key>`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<PlaceOffer>,
}

/// A map or a region a condition may say someone is on or in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaceOffer {
    pub key: String,
    pub name: String,
}

/// The parameter of a procedure which is of an entity type, and its type.
fn given_to(p: &ProcedureDef) -> Option<(&str, &str)> {
    p.params.iter().find_map(|p| match &p.ty {
        Some(ParamType::Value(AttrType::Entity(t))) => Some((p.name.as_str(), t.as_str())),
        _ => None,
    })
}

/// "Treasure" for `treasure`, "Dungeon master" for `dungeon_master`.
fn named_for(entity_type: &str) -> String {
    let words = entity_type.replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => words,
    }
}

impl<S: Storage> Game<S> {
    /// The procedures the game offers as rewards, those with a `label`, in
    /// the order written, with their options worked out in this world, and
    /// whom each may be given to here.
    pub fn reward_offers(&self) -> RewardOffers {
        let procedures: Vec<&ProcedureDef> = self
            .game
            .procedures
            .iter()
            .filter(|p| p.label.is_some())
            .collect();
        let offers = procedures
            .iter()
            .filter_map(|p| {
                Some(RewardOffer {
                    name: p.name.clone(),
                    label: p.label.clone()?,
                    params: self.param_offers(&p.params),
                })
            })
            .collect();
        let mut types: Vec<&str> = procedures
            .iter()
            .filter_map(|p| given_to(p).map(|(_, t)| t))
            .collect();
        types.sort_unstable();
        types.dedup();
        let played = self.world.played();
        let to = types
            .into_iter()
            .map(|t| self.to_offer(t, &played))
            .collect();
        let mut kinds: Vec<&str> = procedures
            .iter()
            .flat_map(|p| p.params.iter())
            .filter_map(|p| match &p.ty {
                Some(ParamType::Value(AttrType::Definition(Some(of)))) => Some(of.as_str()),
                _ => None,
            })
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        let definitions = kinds
            .into_iter()
            .map(|of| DefinitionOffer {
                definition_of: of.to_string(),
                new: self.new_definitions(of),
            })
            .collect();
        RewardOffers {
            offers,
            to,
            definitions,
        }
    }

    /// The types one of `of` may be made of with nothing more asked: each is,
    /// or extends, it, is not abstract, and has every attribute defaulted, the
    /// nearest to `of` first, as the likeliest, then as written.
    fn makeable(&self, of: &str) -> Vec<&charming_rpg_dsl::model::EntityTypeDef> {
        let game = &self.game;
        let defaulted = |ty: &str| {
            game.attributes_of(ty)
                .iter()
                .all(|a| game.default_of(ty, &a.name).is_some())
        };
        let mut kinds: Vec<_> = game
            .entity_types
            .iter()
            .filter(|t| !t.is_abstract && game.is_a(&t.name, of) && defaulted(&t.name))
            .collect();
        kinds.sort_by_key(|t| self.steps_below(&t.name, of));
        kinds
    }

    /// The kinds a definition of `of` may be made of (as New... of a holder).
    fn new_definitions(&self, of: &str) -> Vec<NewDefinition> {
        self.makeable(of)
            .into_iter()
            .map(|t| NewDefinition {
                entity_type: t.name.clone(),
                label: named_for(&t.name),
                fields: self.number_fields(&t.name),
            })
            .collect()
    }

    /// The numbers a definition of `ty` may be given: what the game
    /// declares for it, which the engine does not know the meaning of.
    fn number_fields(&self, ty: &str) -> Vec<NewField> {
        use charming_rpg_dsl::expr::ExprKind;
        self.game
            .settable_attributes(ty)
            .into_iter()
            .filter(|a| matches!(a.ty, AttrType::Number))
            .map(|a| NewField {
                name: a.name.clone(),
                label: a.label.clone().unwrap_or_else(|| a.name.clone()),
                default: match self.game.default_of(ty, &a.name).map(|e| &e.kind) {
                    Some(ExprKind::Number(n)) => Some(n.to_string()),
                    _ => None,
                },
            })
            .collect()
    }

    fn to_offer(&self, of: &str, played: &[EntityId]) -> ToOffer {
        let is_of = |id: &EntityId| {
            self.world
                .entity(*id)
                .is_some_and(|e| self.game.is_a(&e.entity_type, of))
        };
        let seated = played.iter().all(is_of);
        let own = self
            .world
            .entities
            .iter()
            .filter(|e| !e.is_instance() && self.game.is_a(&e.entity_type, of))
            .filter(|e| !played.contains(&e.id))
            .filter_map(|e| {
                Some(OwnOffer {
                    key: e.key.clone()?,
                    name: self.name(e.id),
                })
            })
            .collect();
        let played_types: Vec<&str> = played
            .iter()
            .filter_map(|id| self.world.entity(*id).map(|e| e.entity_type.as_str()))
            .collect();
        // A reward goes to what holds things, not to a creature which fights
        // in encounters (a monster, as a fifth edition game's), unless the type given to is
        // itself one
        let taking_part = self
            .game
            .system
            .turns
            .as_ref()
            .filter(|t| t.mode == charming_rpg_dsl::model::TurnMode::Encounter)
            .map(|t| t.from.as_str())
            .filter(|from| !self.game.is_a(of, from));
        let new = self
            .makeable(of)
            .into_iter()
            .filter(|t| t.name != of)
            .filter(|t| taking_part.is_none_or(|from| !self.game.is_a(&t.name, from)))
            .filter(|t| !played_types.iter().any(|p| self.game.is_a(p, &t.name)))
            .map(|t| NewOffer {
                entity_type: t.name.clone(),
                label: named_for(&t.name),
            })
            .collect();
        ToOffer {
            entity_type: of.to_string(),
            seated,
            own,
            new,
        }
    }

    /// How many `extends` lie between a type and one it extends.
    fn steps_below(&self, name: &str, of: &str) -> usize {
        let mut steps = 0;
        let mut current = self.game.entity_type(name);
        while let Some(t) = current {
            if t.name == of {
                break;
            }
            steps += 1;
            current = t.extends.as_deref().and_then(|p| self.game.entity_type(p));
            if steps > self.game.entity_types.len() {
                break;
            }
        }
        steps
    }

    /// The values the world's entities of a type hold for a text
    /// attribute, sorted, if there are few: each is one a condition may
    /// name, as a side's name.
    fn seen_text(&self, of: &str, attribute: &str) -> Vec<String> {
        let mut seen: Vec<String> = self
            .world
            .entities
            .iter()
            .filter(|e| !e.is_instance() && self.game.is_a(&e.entity_type, of))
            .filter_map(|e| match self.attribute(e.id, attribute) {
                Ok(crate::world::Value::String(s)) if !s.trim().is_empty() => Some(s),
                _ => None,
            })
            .collect();
        seen.sort();
        seen.dedup();
        if seen.len() > 12 {
            seen.clear();
        }
        seen
    }

    /// The attributes and statuses a type's `token` shows or reads, by
    /// name: what the game itself looks at to draw a creature, as its hit
    /// points and being dead.
    fn token_reads(&self, of: &str) -> (Vec<String>, Vec<String>) {
        use charming_rpg_dsl::expr::ExprKind;
        let (mut attributes, mut statuses) = (Vec::new(), Vec::new());
        let Some(token) = self
            .game
            .type_chain(of)
            .into_iter()
            .find_map(|t| t.token.as_ref())
        else {
            return (attributes, statuses);
        };
        fn read(
            e: &charming_rpg_dsl::expr::Expr,
            attributes: &mut Vec<String>,
            statuses: &mut Vec<String>,
        ) {
            e.walk(&mut |x| {
                if let ExprKind::GetAttr(inner, name) = &x.kind
                    && let ExprKind::Var(v) = &inner.kind
                {
                    let list = match v.as_str() {
                        "self" => &mut *attributes,
                        "status" => &mut *statuses,
                        _ => return,
                    };
                    if !list.contains(name) {
                        list.push(name.clone());
                    }
                }
            });
        }
        // What it draws, bar and all, is what a GM reads of it. What it
        // reads to move (`blocks`, `crowds`) is a rule, as a side is, and
        // comes in only where it draws nothing
        for bar in &token.bars {
            read(&bar.value, &mut attributes, &mut statuses);
            if let Some(max) = &bar.max {
                read(max, &mut attributes, &mut statuses);
            }
        }
        if let Some(down) = &token.down {
            read(down, &mut attributes, &mut statuses);
        }
        if attributes.is_empty() && statuses.is_empty() {
            for e in [&token.blocks, &token.crowds].into_iter().flatten() {
                read(e, &mut attributes, &mut statuses);
            }
        }
        (attributes, statuses)
    }

    /// Whether an entity is carried by a creature, or by what it carries:
    /// its skills, kit and items, which a sentence about the world is not
    /// about. A creature is one of the seats, or one which takes part in
    /// encounters.
    fn held_by_creature(&self, id: EntityId, played: &[EntityId]) -> bool {
        let from = self.game.system.turns.as_ref().map(|t| t.from.as_str());
        let mut current = id;
        for _ in 0..=self.world.entities.len() {
            let Some(crate::world::Location::Held { parent, .. }) =
                self.world.entity(current).and_then(|e| e.location.as_ref())
            else {
                return false;
            };
            let Some(holder) = self.world.entity(*parent) else {
                return false;
            };
            if played.contains(parent)
                || from.is_some_and(|f| self.game.is_a(&holder.entity_type, f))
            {
                return true;
            }
            current = *parent;
        }
        false
    }

    /// What an ending's `likely` may say: the scenario's own entities, and
    /// the characters in the seats, each with the game's attributes it may
    /// compare and statuses it may have, labelled as the game labels them.
    pub fn condition_offers(&self) -> ConditionOffers {
        let played = self.world.played();
        let subject = |of: &str| {
            let (read_attrs, read_statuses) = self.token_reads(of);
            let attributes = self.game.attributes_of(of);
            // What the game labels is what it means a GM to read; with
            // nothing labelled (a small game) every attribute is offered
            let labelled = attributes.iter().any(|a| a.label.is_some());
            let mut subject = Subject {
                attributes: attributes
                    .iter()
                    .filter(|a| !labelled || a.label.is_some())
                    .filter_map(|a| {
                        let (kind, options) = match &a.ty {
                            AttrType::Number => ("number", Vec::new()),
                            AttrType::String => ("text", Vec::new()),
                            AttrType::Enum(options) => ("text", options.clone()),
                            AttrType::Bool => ("bool", Vec::new()),
                            _ => return None,
                        };
                        let seen = if matches!(a.ty, AttrType::String) {
                            self.seen_text(of, &a.name)
                        } else {
                            Vec::new()
                        };
                        Some(AttrOffer {
                            name: a.name.clone(),
                            label: a
                                .label
                                .clone()
                                .unwrap_or_else(|| a.name.replace('_', " ").to_lowercase()),
                            kind,
                            options,
                            seen,
                        })
                    })
                    .collect(),
                statuses: self
                    .game
                    .statuses
                    .iter()
                    .filter(|s| self.game.is_a(of, &s.applies_to))
                    .map(|s| StatusOffer {
                        name: s.name.clone(),
                        label: crate::eval::Eval::new(&self.game, &self.world)
                            .text(&s.label, &crate::eval::Scope::of_self(None))
                            .unwrap_or_else(|_| named_for(&s.name)),
                    })
                    .collect(),
            };
            // What the game's own token shows and reads, as hit points and
            // being dead, comes first, then the rest as written
            subject.attributes.sort_by_key(|a| {
                read_attrs
                    .iter()
                    .position(|n| *n == a.name)
                    .unwrap_or(usize::MAX)
            });
            subject.statuses.sort_by_key(|s| {
                read_statuses
                    .iter()
                    .position(|n| *n == s.name)
                    .unwrap_or(usize::MAX)
            });
            subject
        };
        let who = self
            .world
            .entities
            .iter()
            .filter(|e| !e.is_instance())
            .filter(|e| !self.held_by_creature(e.id, &played))
            .filter_map(|e| {
                let key = e.key.clone()?;
                let subject = subject(&e.entity_type);
                (!subject.attributes.is_empty() || !subject.statuses.is_empty()).then(|| WhoOffer {
                    key,
                    name: self.name(e.id),
                    entity_type: e.entity_type.clone(),
                    subject,
                })
            })
            .collect();
        // What every character in a seat has in common
        let mut subjects = played
            .iter()
            .filter_map(|id| self.world.entity(*id).map(|e| subject(&e.entity_type)));
        let seated = subjects.next().map(|first| {
            subjects.fold(first, |mut common, next| {
                // What is said of each is the same, but for what is seen of it
                common.attributes.retain_mut(|a| {
                    let same = next.attributes.iter().find(|n| {
                        (&n.name, &n.label, n.kind, &n.options)
                            == (&a.name, &a.label, a.kind, &a.options)
                    });
                    if let Some(n) = same {
                        a.seen.extend(n.seen.iter().cloned());
                        a.seen.sort();
                        a.seen.dedup();
                    }
                    same.is_some()
                });
                common.statuses.retain(|s| next.statuses.contains(s));
                common
            })
        });
        let maps: Vec<PlaceOffer> = self
            .world
            .maps
            .keys()
            .filter_map(|id| {
                Some(PlaceOffer {
                    key: self.world.entity(*id)?.key.clone()?,
                    name: self.name(*id),
                })
            })
            .collect();
        // A region's name is the same on every map which has one
        let mut regions: Vec<PlaceOffer> = Vec::new();
        for map in self.world.maps.values() {
            for r in &map.def.regions {
                if !regions.iter().any(|x| x.key == r.name) {
                    regions.push(PlaceOffer {
                        key: r.name.clone(),
                        name: r.label.clone().unwrap_or_else(|| named_for(&r.name)),
                    });
                }
            }
        }
        ConditionOffers {
            who,
            seated,
            maps,
            regions,
        }
    }

    /// Rewards chosen, in words, as "100 XP each, 50 gold pieces to the
    /// party's treasure": each value with its label, and whom it is given
    /// to; or why a reward cannot be given. A label, and the article of a
    /// name, are lower-case mid-sentence; an acronym such as "XP", and a
    /// name with no article, such as a character's, keep their capitals.
    pub fn reward_words(&self, rewards: &[Reward]) -> Result<String, String> {
        let mut said = Vec::new();
        for reward in rewards {
            said.push(self.reward_in_words(reward)?);
        }
        Ok(said.join(", "))
    }

    fn reward_in_words(&self, reward: &Reward) -> Result<String, String> {
        let Some(p) = self
            .game
            .procedure(&reward.procedure)
            .filter(|p| p.label.is_some())
        else {
            return Err(format!(
                "`{}` is not a reward the game offers.",
                reward.procedure
            ));
        };
        let label = p.label.clone().unwrap_or_default();
        let entity = given_to(p);
        let mut parts: Vec<String> = Vec::new();
        // A number which says how many of what is given, as "2 × Ruby"
        let mut times: Option<String> = None;
        for given in &reward.values {
            let Some(param) = p.params.iter().find(|x| x.name == given.name) else {
                return Err(format!("{label} has no value `{}`.", given.name));
            };
            let what = param.label.clone().unwrap_or_else(|| param.name.clone());
            let what = lower_label(&what);
            let ty = match &param.ty {
                Some(ParamType::Value(ty)) => ty,
                _ => return Err(format!("{what} is not a value a reward gives.")),
            };
            if let (Given::Number(n), AttrType::Number) = (&given.value, ty)
                && is_how_many(&what)
            {
                times = Some(n.to_string());
                continue;
            }
            parts.push(match (&given.value, ty) {
                (Given::Number(n), AttrType::Number) => format!("{n} {what}"),
                (Given::Text(t), AttrType::String | AttrType::Enum(_)) => format!("{what}: {t}"),
                (Given::Bool(true), AttrType::Bool) => what,
                (Given::Bool(false), AttrType::Bool) => format!("not {what}"),
                (Given::Definition(key), AttrType::Definition(Some(of))) => self
                    .definitions_of(of)
                    .into_iter()
                    .find(|(v, _)| {
                        v.block_name(charming_rpg_dsl::model::BlockKind::Definition) == Some(key)
                    })
                    .map(|(_, name)| name)
                    .ok_or_else(|| format!("{what} has no definition `{key}`."))?,
                _ => return Err(format!("{what} is given a value of another kind.")),
            });
        }
        if let Some(n) = times {
            match parts.first_mut() {
                Some(first) if n != "1" => *first = format!("{n} × {first}"),
                Some(_) => {}
                None => parts.push(n),
            }
        }
        for param in &p.params {
            let given = reward.values.iter().any(|v| v.name == param.name);
            let to_it = entity.is_some_and(|(name, _)| name == param.name);
            if !given && !to_it && param.default.is_none() {
                let what = param.label.clone().unwrap_or_else(|| param.name.clone());
                return Err(format!("{what} needs a value."));
            }
        }
        match (&reward.to, entity) {
            (Some(to), Some((name, _))) if to.param == name => match &to.whom {
                GivenTo::Seated => parts.push("each".into()),
                GivenTo::Entity(key) => {
                    let id = self
                        .world
                        .entities
                        .iter()
                        .find(|e| e.key.as_deref() == Some(key.as_str()))
                        .map(|e| e.id)
                        .ok_or_else(|| format!("The scenario has no `{key}`."))?;
                    parts.push(format!("to {}", lower_article(&self.name(id))));
                }
            },
            (None, None) => {}
            (Some(to), _) => {
                return Err(format!("{label} is not given by `{}`.", to.param));
            }
            (None, Some((name, _))) => {
                return Err(format!("{label} needs to say who `{name}` is."));
            }
        }
        Ok(if parts.is_empty() {
            label
        } else {
            parts.join(" ")
        })
    }
}

/// Whether a label asks for a number of what is given, "How many", "Count"
/// or "Quantity", rather than naming what it counts, as "Gold pieces" does.
fn is_how_many(label: &str) -> bool {
    let label = label.trim().trim_end_matches('?').to_lowercase();
    label.starts_with("how many") || matches!(label.as_str(), "count" | "quantity" | "number")
}

/// A label as it reads mid-sentence: "Gold pieces" as "gold pieces", but
/// "XP" as it is, as its second letter is not lower-case.
fn lower_label(label: &str) -> String {
    let mut chars = label.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if first.is_uppercase() && second.is_lowercase() => first
            .to_lowercase()
            .chain(second.to_lowercase())
            .chain(chars)
            .collect(),
        _ => label.to_string(),
    }
}

/// A name as it reads mid-sentence: "The party's treasure" as "the party's
/// treasure". Only a leading "The " is lowered, so a character's name,
/// "Wren", keeps its capital.
fn lower_article(name: &str) -> String {
    match name.strip_prefix("The ") {
        Some(rest) => format!("the {rest}"),
        None => name.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_and_articles_lower_but_acronyms_and_names_keep_capitals() {
        assert_eq!(lower_label("Gold pieces"), "gold pieces");
        assert_eq!(lower_label("XP"), "XP");
        assert_eq!(lower_label("D"), "D");
        assert!(is_how_many("how many"));
        assert!(is_how_many("How many?"));
        assert!(!is_how_many("gold pieces"));
        assert_eq!(
            lower_article("The party's treasure"),
            "the party's treasure"
        );
        assert_eq!(lower_article("Wren"), "Wren");
        assert_eq!(lower_article("Theodric"), "Theodric");
    }
}
