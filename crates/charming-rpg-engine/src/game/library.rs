//! A library character filling a seat (see Bringing a library character into
//! a seat in docs/engine/characters.md). The engine knows nothing of the library or the person:
//! it is given a name and values.

use crate::actor::Actor;
use crate::words::possessive;
use std::collections::BTreeMap;

use charming_rpg_dsl::expr::{Expr, ExprKind};
use serde::{Deserialize, Serialize};

use super::edits::NewEntity;
use super::effects::{MovedBy, Planned, value_problem};
use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::draft::{Draft, HeldItem, names_an_entity};
use crate::edit::{AppliedEdit, Change, Current, SeatChoices, ValueChange};
use crate::eval::{EvalError, Ref, Scope};
use crate::storage::Storage;
use crate::timeline::{EntryKind, StatusEnd};
use crate::view::StatusChoice;
use crate::world::{EntityId, TickStart, Value};

/// What of a character can be used in a seat, and what cannot, in words.
/// The character replaces the seat's own whole (see Bringing a library
/// character into a seat in docs/engine/characters.md).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CharacterFit {
    pub used: BTreeMap<String, Value>,
    pub left_out: Vec<String>,
    /// What it has which the seat can hold.
    pub items: Vec<HeldItem>,
    /// The values it has not, which the seat goes back to: its definition's,
    /// else its type's default.
    #[serde(default)]
    pub defaults: BTreeMap<String, Value>,
    /// What of the seat's own character goes, in words.
    #[serde(default)]
    pub replaced: Vec<String>,
}

/// What goes back to a library from a seat, and what stays, in words.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ReturnedCharacter {
    pub name: String,
    pub attributes: BTreeMap<String, Value>,
    pub system_version: String,
    pub left_behind: Vec<String>,
    /// The statuses on it, which end first, in words.
    #[serde(default)]
    pub ending: Vec<String>,
    /// What it still has which came from a definition. The server keeps
    /// those of the game system, as a scenario's mean nothing in a library.
    pub items: Vec<HeldItem>,
    /// Its portrait, by the number of the world's picture, if it has one
    /// (see A character's portrait in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<u64>,
    /// The world's copy of the choices it was made from, and the edits
    /// applied to it here (see Editing a character in play in docs/engine/characters.md). Not sent: its generator would say
    /// what the dice will.
    #[serde(skip)]
    pub choices: Option<SeatChoices>,
}

/// What a seat is given of a character.
#[derive(Clone, Copy)]
struct Given<'a> {
    /// Who did it, as the Timeline says: `GM`, or the seat of the player
    /// who brought the character.
    actor: &'a Actor,
    name: &'a str,
    attributes: &'a BTreeMap<String, Value>,
    items: &'a [HeldItem],
    made_from: Option<&'a Draft>,
    /// Its portrait: the number of the world's picture, and its label.
    portrait: Option<(u64, &'a str)>,
    edited: &'a [String],
    /// Where it goes against what the scenario asks of its characters,
    /// in words (see Characters fitting a scenario in docs/dsl/scenarios.md).
    against: &'a [String],
}

impl<S: Storage> Game<S> {
    /// Whether a level is due for a character: the advancement's
    /// `available`, read on it, or always with none. False if the game has
    /// no advancement. Only a player is held to it; the GM can give a level
    /// whatever it says (see Advancement in docs/dsl/choice-processes.md).
    pub fn level_due(&self, id: EntityId) -> Result<bool, EvalError> {
        let Some(advancement) = &self.game.advancement else {
            return Ok(false);
        };
        match &advancement.available {
            None => Ok(true),
            Some(e) => self.eval().condition(e, &Scope::of_self(Some(id))),
        }
    }

    /// Whose companion it is, if its type goes with whoever commands it and
    /// something does (see Companions in docs/engine/characters.md).
    pub fn companion_of(&self, id: EntityId) -> Option<EntityId> {
        let entity = self.world.entity(id)?;
        if !self.game.is_companion(&entity.entity_type) {
            return None;
        }
        crate::commanders::commander_of(&self.game, &self.world, id)
    }

    /// The statuses the game has which can go on an entity.
    pub fn statuses_for(&self, id: EntityId) -> Vec<StatusChoice> {
        let eval = self.eval();
        let scope = Scope::of_self(Some(id));
        let Some(entity) = self.world.entity(id) else {
            return Vec::new();
        };
        self.game
            .statuses
            .iter()
            .filter(|o| self.game.is_a(&entity.entity_type, &o.applies_to))
            .map(|o| StatusChoice {
                status: o.name.clone(),
                label: eval
                    .text(&o.label, &scope)
                    .unwrap_or_else(|_| o.name.clone()),
                condition: o.condition,
            })
            .collect()
    }

    /// The statuses on an entity, in words.
    pub(super) fn statuses_on(&self, id: EntityId) -> Vec<String> {
        let eval = self.eval();
        let scope = Scope::of_self(Some(id));
        eval.instances(id)
            .iter()
            .map(|(_, def)| {
                eval.text(&def.label, &scope)
                    .unwrap_or_else(|_| def.name.clone())
            })
            .collect()
    }

    /// Ends the statuses on a seat, with their `on_end`, so that a library
    /// gets the character underneath (see Leaving a world in docs/engine/statuses.md). With
    /// none, no tick runs, and this gives nothing.
    pub fn end_statuses_of(&mut self, seat: EntityId) -> Result<Option<Outcome>, GameError> {
        let statuses = self
            .world
            .instances
            .iter()
            .filter(|l| l.target == seat)
            .map(|l| (l.status.clone(), l.target))
            .collect();
        let plays = self.world.plays.iter();
        let plays = plays.filter(|p| p.seat == seat || p.entity == Some(seat));
        self.leave(statuses, plays.map(|p| p.id).collect(), StatusEnd::Library)
    }

    /// Ends these statuses, as one tick.
    pub(super) fn leave(
        &mut self,
        statuses: Vec<(String, EntityId)>,
        plays: Vec<u64>,
        how: StatusEnd,
    ) -> Result<Option<Outcome>, GameError> {
        if statuses.is_empty() && plays.is_empty() {
            return Ok(None);
        }
        if let Some(reason) = self.waiting() {
            return Ok(Some(Outcome::Rejected { reason }));
        }
        let start = TickStart::Leaving {
            statuses,
            plays,
            how,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome).map(Some)
    }

    /// What this seat would give back to a library. Nothing changes.
    pub fn returned_character(&self, seat: EntityId) -> ReturnedCharacter {
        let mut back = ReturnedCharacter {
            name: self.eval().own_name(seat),
            system_version: self.game.system.version.clone(),
            ending: self.statuses_on(seat),
            choices: self.world.choices.get(&seat).cloned(),
            ..ReturnedCharacter::default()
        };
        // The module's world has no portraits (see What the module carries
        // in docs/page/module.md)
        #[cfg(not(target_arch = "wasm32"))]
        {
            back.portrait = self.world.portraits.get(&seat).map(|p| p.asset);
        }
        let Some(entity) = self.world.entity(seat) else {
            return back;
        };
        for (name, value) in &entity.stored {
            if names_an_entity(value) {
                let shown = self.eval().value_text(value);
                back.left_behind.push(format!("{name}, which is {shown}"));
            } else {
                back.attributes.insert(name.clone(), value.clone());
            }
        }
        // What it learnt goes back as the abilities below, not as things
        // left behind (the play-test of MVPs 55 and 56 played again)
        let learnt = |id: EntityId| self.world.abilities.iter().any(|k| k.id == id);
        for item in self.world.contents(seat).filter(|item| !learnt(item.id)) {
            let held = self.held_item(seat, item, None, &mut back.left_behind);
            back.items.extend(held);
        }
        // What goes with it, which it commands and holds nowhere (see
        // Companions in docs/engine/characters.md)
        for id in crate::commanders::companions_of(&self.game, &self.world, seat) {
            let Some(companion) = self.world.entity(id) else {
                continue;
            };
            back.items.extend(HeldItem::companion(
                &self.game,
                &self.world,
                seat,
                companion,
                &mut back.left_behind,
            ));
        }
        // What it learnt, as it was made or in play, held by its kind. What
        // is granted comes back with what grants it (see Abilities chosen as a character is made in docs/engine/characters.md).
        for known in &self.world.abilities {
            if known.holder != seat || known.granted {
                continue;
            }
            back.items
                .extend(HeldItem::ability(&self.game, &self.world, seat, known));
        }
        back
    }

    /// An item as a library keeps it (see `HeldItem::kept`).
    fn held_item(
        &self,
        seat: EntityId,
        item: &crate::world::Entity,
        bag: Option<&str>,
        left_behind: &mut Vec<String>,
    ) -> Option<HeldItem> {
        HeldItem::kept(&self.game, &self.world, seat, item, bag, left_behind)
    }

    /// The values of an item which its type has and can hold, and the
    /// reasons for the others, in words.
    fn fitting_values(&self, seat: EntityId, item: &HeldItem) -> (HeldItem, Vec<String>) {
        let mut fits = item.clone();
        let mut said = Vec::new();
        let Some(def) = self.game.definition(&item.definition) else {
            return (fits, said);
        };
        fits.values.clear();
        for (name, value) in &item.values {
            let problem = match self.game.attribute(&def.entity_type, name) {
                None => Some(format!("{name} is not part of it")),
                Some(a) => value_problem(&self.game, &self.world, value, &a.ty)
                    .map(|problem| format!("{name} is {}, but {problem}", a.ty.describe())),
            };
            match problem {
                Some(why) => said.push(format!("{}'s {why}", item.definition)),
                None => {
                    fits.values.insert(name.clone(), value.clone());
                }
            }
        }
        fits.of_holder.clear();
        for name in &item.of_holder {
            let problem = match self.game.attribute(&def.entity_type, name) {
                None => Some(format!("{name} is not part of it")),
                Some(a) => value_problem(&self.game, &self.world, &Value::Entity(seat), &a.ty)
                    .map(|problem| format!("{name} is {}, but {problem}", a.ty.describe())),
            };
            match problem {
                Some(why) => said.push(format!("{}'s {why}", item.definition)),
                None => fits.of_holder.push(name.clone()),
            }
        }
        (fits, said)
    }

    /// Which of what `item` holds fits where it is, kept on `fits`; the rest
    /// is said in `left_out`.
    fn fit_inside(
        &self,
        seat: EntityId,
        item: &HeldItem,
        fits: &mut HeldItem,
        left_out: &mut Vec<String>,
    ) {
        let kind = self
            .game
            .definition(&item.definition)
            .map_or("", |d| d.entity_type.as_str());
        let mut kept: Vec<HeldItem> = Vec::new();
        for inner in &item.inside {
            match self.holder_problem(kind, inner, &kept, false) {
                Some(why) => {
                    left_out.push(format!("{why}, in {}", item.definition));
                    self.left_out_inside(inner, left_out);
                }
                None => {
                    let (mut inner_fits, said) = self.fitting_values(seat, inner);
                    left_out.extend(said);
                    self.fit_inside(seat, inner, &mut inner_fits, left_out);
                    kept.push(inner_fits);
                }
            }
        }
        fits.inside = kept;
    }

    /// Says that what an item held goes with it, when it is left out.
    fn left_out_inside(&self, item: &HeldItem, left_out: &mut Vec<String>) {
        for inner in &item.inside {
            left_out.push(format!(
                "{} was in {}, which is left out",
                inner.definition, item.definition
            ));
            self.left_out_inside(inner, left_out);
        }
    }

    /// Says which of these values and items fit this seat. Nothing changes.
    pub fn fit_character(
        &self,
        seat: EntityId,
        attributes: &BTreeMap<String, Value>,
        items: &[HeldItem],
    ) -> CharacterFit {
        let mut fit = CharacterFit::default();
        let Some(entity) = self.world.entity(seat) else {
            return fit;
        };
        let kind = &entity.entity_type;
        for (name, value) in attributes {
            let stored = self.game.attribute(kind, name);
            // What the scenario set up stays, and this is no fault of theirs.
            if stored.is_some_and(|a| a.seat) {
                continue;
            }
            let left_out = match stored {
                None if self.game.derived(kind, name).is_some() => {
                    Some(format!("{name} is worked out, so it is not used"))
                }
                None => Some(format!("{name} is not part of this seat")),
                Some(a) => value_problem(&self.game, &self.world, value, &a.ty)
                    .map(|problem| format!("{name} is {}, but {problem}", a.ty.describe())),
            };
            match left_out {
                Some(why) => fit.left_out.push(why),
                None => {
                    fit.used.insert(name.clone(), value.clone());
                }
            }
        }
        fit.defaults = self.seat_defaults(seat, &fit.used);
        for item in items {
            let problem = if item.companion {
                self.companion_problem(seat, item)
            } else {
                self.item_problem(seat, kind, item, &fit.items)
            };
            match problem {
                Some(why) => {
                    fit.left_out.push(why);
                    self.left_out_inside(item, &mut fit.left_out);
                }
                None => {
                    let (mut fits, said) = self.fitting_values(seat, item);
                    fit.left_out.extend(said);
                    self.fit_inside(seat, item, &mut fits, &mut fit.left_out);
                    fit.items.push(fits);
                }
            }
        }
        fit.replaced = self.replaced(seat, &fit.defaults);
        fit
    }

    /// What the seat goes back to for each value a character brings none of,
    /// as a new entity of its type would have it: its definition's, else
    /// its type's default. One with neither, which the scenario must write,
    /// stays as it is, and so does one which belongs to the seat.
    fn seat_defaults(
        &self,
        seat: EntityId,
        used: &BTreeMap<String, Value>,
    ) -> BTreeMap<String, Value> {
        let mut defaults = BTreeMap::new();
        let Some(entity) = self.world.entity(seat) else {
            return defaults;
        };
        let definition = entity
            .definition
            .as_deref()
            .and_then(|d| self.game.definition(d));
        let eval = self.eval();
        let scope = Scope::of_self(Some(seat));
        for a in self.game.attributes_of(&entity.entity_type) {
            if a.seat || used.contains_key(&a.name) {
                continue;
            }
            let written = definition
                .and_then(|d| d.values.iter().find(|(n, _)| *n == a.name))
                .map(|(_, v)| v);
            let Some(expr) = written.or(self.game.default_of(&entity.entity_type, &a.name)) else {
                continue;
            };
            let Ok(value) = eval.eval(expr, &scope) else {
                continue;
            };
            if entity.stored.get(&a.name) != Some(&value) {
                defaults.insert(a.name.clone(), value);
            }
        }
        defaults
    }

    /// What of the seat's own character goes as a character replaces it, in
    /// words: what it holds from a definition, what it learnt, the choices
    /// it was made by, and the values going back to their defaults.
    fn replaced(&self, seat: EntityId, defaults: &BTreeMap<String, Value>) -> Vec<String> {
        let mut said = Vec::new();
        let Some(entity) = self.world.entity(seat) else {
            return said;
        };
        let eval = self.eval();
        let own = eval.own_name(seat);
        // Each thing once, with how many, in the order it was made
        let mut things: Vec<(String, usize)> = Vec::new();
        for item in self.world.contents(seat).filter(|e| e.definition.is_some()) {
            let name = eval.own_name(item.id);
            match things.iter_mut().find(|(n, _)| *n == name) {
                Some((_, count)) => *count += 1,
                None => things.push((name, 1)),
            }
        }
        if !things.is_empty() {
            let listed: Vec<String> = things
                .iter()
                .map(|(name, count)| match count {
                    1 => name.clone(),
                    n => format!("{name} ({n})"),
                })
                .collect();
            said.push(format!(
                "{} things go: {}",
                possessive(&own),
                listed.join(", ")
            ));
        }
        let companions: Vec<String> =
            crate::commanders::companions_of(&self.game, &self.world, seat)
                .into_iter()
                .map(|id| eval.own_name(id))
                .collect();
        if !companions.is_empty() {
            said.push(format!(
                "{} companions go: {}",
                possessive(&own),
                companions.join(", ")
            ));
        }
        let learnt: Vec<String> = self
            .world
            .abilities
            .iter()
            .filter(|k| k.holder == seat && !k.granted)
            .map(|k| eval.own_name(k.id))
            .collect();
        if !learnt.is_empty() {
            said.push(format!("What {own} learnt goes: {}", learnt.join(", ")));
        }
        if self.world.choices.contains_key(&seat) {
            said.push(format!("The choices {own} was made by go"));
        }
        if !defaults.is_empty() {
            let back: Vec<String> = defaults
                .iter()
                .map(|(name, value)| {
                    let label = self
                        .game
                        .attribute(&entity.entity_type, name)
                        .and_then(|a| a.label.clone())
                        .unwrap_or_else(|| name.clone());
                    let was = entity
                        .stored
                        .get(name)
                        .map_or_else(String::new, |v| eval.value_text(v));
                    format!("{label} {was} → {}", eval.value_text(value))
                })
                .collect();
            said.push(format!(
                "Back to their defaults, as the character has none: {}",
                back.join(", ")
            ));
        }
        said
    }

    /// Why a seat cannot have this companion, if it cannot: its definition
    /// is not in this world, is not of a type which goes with whoever
    /// commands it, or its commander is not what the seat plays.
    fn companion_problem(&self, seat: EntityId, item: &HeldItem) -> Option<String> {
        let game = &self.game;
        let Some(def) = game.definition(&item.definition) else {
            return Some(format!("{} is not in this world", item.definition));
        };
        if !game.is_companion(&def.entity_type) {
            return Some(format!(
                "{} is not a companion in this world, so it cannot go with the character",
                item.definition
            ));
        }
        let by = game.companion_attribute(&def.entity_type)?;
        let a = game.attribute(&def.entity_type, by)?;
        value_problem(game, &self.world, &Value::Entity(seat), &a.ty).map(|problem| {
            format!(
                "{} is commanded by {by}, which is {}, but {problem}",
                item.definition,
                a.ty.describe()
            )
        })
    }

    /// Why a seat cannot hold this item, if it cannot.
    fn item_problem(
        &self,
        seat: EntityId,
        kind: &str,
        item: &HeldItem,
        already: &[HeldItem],
    ) -> Option<String> {
        let game = &self.game;
        let Some(def) = game.definition(&item.definition) else {
            return Some(format!("{} is not in this world", item.definition));
        };
        // An ability is learnt, by whoever its kind allows (see Abilities chosen as a character is made in docs/engine/characters.md).
        if let Some(ab) = game.ability_of(&def.entity_type) {
            return (!game.is_a(kind, &ab.holder)).then(|| {
                format!(
                    "{} is a {}, which only a {} can have",
                    item.definition, def.entity_type, ab.holder
                )
            });
        }
        // What the seat holds from a definition goes, as the character
        // replaces it; only a thing of the world's own stays.
        let taken = self
            .world
            .held(seat, &item.holder)
            .any(|e| e.definition.is_none());
        self.holder_problem(kind, item, already, taken)
    }

    /// Why something of this type cannot be where `item` says, a slot or
    /// container of `kind`, if it cannot. `taken` says the slot is held
    /// already, as `already` are, which are in the same place.
    fn holder_problem(
        &self,
        kind: &str,
        item: &HeldItem,
        already: &[HeldItem],
        taken: bool,
    ) -> Option<String> {
        let game = &self.game;
        let Some(def) = game.definition(&item.definition) else {
            return Some(format!("{} is not in this world", item.definition));
        };
        let chain = game.type_chain(kind);
        let slot = chain
            .iter()
            .flat_map(|t| &t.slots)
            .find(|h| h.name == item.holder);
        let container = chain
            .iter()
            .flat_map(|t| &t.containers)
            .find(|h| h.name == item.holder);
        let Some(holder) = slot.or(container) else {
            return Some(format!(
                "{} needs a `{}`, which this seat has not",
                item.definition, item.holder
            ));
        };
        if !game.is_a(&def.entity_type, &holder.holds) {
            return Some(format!(
                "{} does not fit in `{}`",
                item.definition, item.holder
            ));
        }
        let taken = taken || already.iter().any(|i| i.holder == item.holder);
        (slot.is_some() && taken).then(|| {
            format!(
                "{} cannot go in `{}`, which is taken",
                item.definition, item.holder
            )
        })
    }

    /// Gives a seat this character's name, what fits of its values, and what
    /// it has, and keeps the choices it was made from beside it, with the
    /// edits made to it since it last played, in words, on the Timeline. It is an
    /// edit, so it sets nothing off.
    pub fn seat_character(
        &mut self,
        seat: EntityId,
        name: &str,
        attributes: &BTreeMap<String, Value>,
        items: &[HeldItem],
        made_from: Option<&Draft>,
        edited: &[String],
    ) -> Result<Outcome, GameError> {
        let given = Given {
            actor: &Actor::Gm,
            name,
            attributes,
            items,
            made_from,
            portrait: None,
            edited,
            against: &[],
        };
        self.fill_from(seat, None, &given)
    }

    /// The same, for library character `library`, by its id in the users'
    /// store, which the world keeps beside the seat until it goes back, as
    /// `actor` did it: `GM`, or the player's seat.
    #[allow(clippy::too_many_arguments)]
    pub fn seat_library_character(
        &mut self,
        seat: EntityId,
        actor: &str,
        library: &str,
        name: &str,
        attributes: &BTreeMap<String, Value>,
        items: &[HeldItem],
        made_from: Option<&Draft>,
        portrait: Option<(u64, &str)>,
        edited: &[String],
        against: &[String],
    ) -> Result<Outcome, GameError> {
        let given = Given {
            actor: &Actor::Recorded(actor.to_string()),
            name,
            attributes,
            items,
            made_from,
            portrait,
            edited,
            against,
        };
        self.fill_from(seat, Some(library), &given)
    }

    /// The library character in each seat, by its id in the users' store.
    pub fn library_seats(&self) -> &BTreeMap<EntityId, String> {
        &self.world.library
    }

    /// A seat's library character is no longer in it, as it went back to
    /// its library, or the library has it elsewhere: the entity stays, as
    /// the world's own. One tick, with `reason` on the Timeline. Nothing
    /// runs if the seat has none.
    pub fn release_library_seat(
        &mut self,
        seat: EntityId,
        reason: &str,
    ) -> Result<Option<Outcome>, GameError> {
        if !self.world.library.contains_key(&seat) {
            return Ok(None);
        }
        if let Some(reason) = self.prompt_refusal() {
            return Ok(Some(Outcome::Rejected { reason }));
        }
        let mut run = super::tick::TickRun::new(
            &self.game,
            &self.world,
            &self.timeline,
            self.clock.now(),
            "seat released",
        );
        run.push(
            &Actor::Gm,
            None,
            Some(seat),
            EntryKind::Edited {
                reason: Some(reason.to_string()),
                secret: false,
                by: None,
                edit: None,
            },
        );
        run.world.library.remove(&seat);
        let result = run.accept_as_it_is();
        let (world, entries, result) = run.end(result);
        self.finish(world, entries, result, "").map(Some)
    }

    fn fill_from(
        &mut self,
        seat: EntityId,
        library: Option<&str>,
        given: &Given<'_>,
    ) -> Result<Outcome, GameError> {
        let Given {
            actor,
            name,
            attributes,
            items,
            made_from,
            portrait,
            edited,
            against,
        } = *given;
        if let Some(reason) = self.prompt_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        let fit = self.fit_character(seat, attributes, items);
        let mut run = super::tick::TickRun::new(
            &self.game,
            &self.world,
            &self.timeline,
            self.clock.now(),
            "seat filled",
        );
        // What its player changed away from the table (see Edits on an offer in docs/engine/characters.md).
        let mut reason = format!("{name} takes this seat");
        if !edited.is_empty() {
            reason.push_str(&format!(
                ", edited since it last played: {}",
                edited.join("; ")
            ));
        }
        // Where it goes against what the scenario asks, for Explain to say
        if !against.is_empty() {
            reason.push_str(&format!(
                ", against what this scenario asks: {}",
                against.join("; ")
            ));
        }
        let reason = Some(reason);
        let entry = run.push(
            actor,
            None,
            Some(seat),
            EntryKind::Edited {
                reason,
                secret: false,
                by: None,
                edit: None,
            },
        );
        match made_from {
            Some(d) => {
                let kept = SeatChoices {
                    made_from: d.clone(),
                    edits: Vec::new(),
                };
                run.world.choices.insert(seat, kept);
            }
            None => {
                run.world.choices.remove(&seat);
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = portrait;
        #[cfg(not(target_arch = "wasm32"))]
        {
            // Its own portrait, if it has one: the world's copy of its picture
            // and none of the seat's own character's if it has none
            match portrait {
                Some((asset, label)) => {
                    run.world.portraits.insert(
                        seat,
                        crate::world::Portrait {
                            asset,
                            label: label.to_string(),
                        },
                    );
                }
                None if library.is_some() => {
                    run.world.portraits.remove(&seat);
                }
                None => {}
            }
        }
        match library {
            Some(id) => run.world.library.insert(seat, id.to_string()),
            None => run.world.library.remove(&seat),
        };
        let result = run
            .fill_seat(seat, name, fit, entry)
            .map_err(Halt::Error)
            .and_then(|()| run.accept_as_it_is());
        let (world, entries, result) = run.end(result);
        self.finish(world, entries, result, "")
    }

    /// A seated character as an edit sees it: its name, values and items.
    pub fn current_character(&self, seat: EntityId) -> Current {
        let back = self.returned_character(seat);
        Current {
            name: back.name,
            attributes: back.attributes,
            items: back.items,
        }
    }

    /// The choices a seated library character was made from, if the world
    /// has them.
    pub fn seat_choices(&self, seat: EntityId) -> Option<&SeatChoices> {
        self.world.choices.get(&seat)
    }

    /// Applies an edit of a seated character, as one GM edit (see In a world: the GM's approval
    /// in docs/engine/characters.md): its values, the items it takes away and makes, and the
    /// rolls it made, all caused by the `edited` entry. The world's copy of
    /// its choices becomes the edit's. It sets nothing off.
    pub fn apply_character_edit(
        &mut self,
        seat: EntityId,
        reason: String,
        applied: AppliedEdit,
        made_from: Draft,
        rolls: &[String],
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.prompt_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        let mut run = super::tick::TickRun::new(
            &self.game,
            &self.world,
            &self.timeline,
            self.clock.now(),
            "character edit",
        );
        let entry = run.push(
            &Actor::Gm,
            None,
            Some(seat),
            EntryKind::Edited {
                reason: Some(reason),
                secret: false,
                by: None,
                edit: None,
            },
        );
        for line in rolls {
            let line = line.clone();
            run.push(
                &Actor::Gm,
                Some(entry),
                Some(seat),
                EntryKind::EditRolled { line },
            );
        }
        let result = run
            .apply_character_change(seat, &applied.change, entry)
            .map_err(Halt::Error)
            .and_then(|()| run.accept_as_it_is());
        let kept = run
            .world
            .choices
            .entry(seat)
            .or_insert_with(|| SeatChoices {
                made_from: made_from.clone(),
                edits: Vec::new(),
            });
        kept.made_from = made_from;
        kept.edits.push(applied);
        let (world, entries, result) = run.end(result);
        self.finish(world, entries, result, "")
    }

    /// Records that the GM sent back an edit of a seated character, and why.
    /// Only the GM sees it on the Timeline; the player sees the reason on
    /// their edit.
    pub fn record_sent_back(
        &mut self,
        seat: EntityId,
        reason: String,
    ) -> Result<Outcome, GameError> {
        let mut run = super::tick::TickRun::new(
            &self.game,
            &self.world,
            &self.timeline,
            self.clock.now(),
            "sent back",
        );
        run.push(
            &Actor::Gm,
            None,
            Some(seat),
            EntryKind::EditSentBack { reason },
        );
        let (world, entries, result) = run.end(Ok(()));
        self.finish(world, entries, result, "")
    }
}

impl TickRun<'_> {
    /// Applies an edit's change to a seat: values in the change's order,
    /// then items taken away, then items made.
    fn apply_character_change(
        &mut self,
        seat: EntityId,
        change: &Change,
        cause: u64,
    ) -> Result<(), EvalError> {
        // What each ability learnt came from, by the slot holding it, so an
        // ability whose source the change replaces can follow it.
        let sources: Vec<(EntityId, String, EntityId)> = self
            .world
            .abilities
            .iter()
            .filter(|k| k.holder == seat && !k.granted)
            .filter_map(|k| {
                let source = k.source?;
                // A slot holds one thing, so what replaces it is the source's
                // successor; a container's other things are not.
                let seat_type = &self.world.entity(seat)?.entity_type;
                let slot = match &self.world.entity(source)?.location {
                    Some(crate::world::Location::Held {
                        parent,
                        holder: Some(slot),
                    }) if *parent == seat && self.game.slot_of(seat_type, slot).is_some() => {
                        slot.clone()
                    }
                    _ => return None,
                };
                Some((k.id, slot, source))
            })
            .collect();
        let mut values: Vec<&ValueChange> = change.values.iter().collect();
        values.sort_by_key(|v| self.is_limited(seat, &v.attribute));
        for v in values {
            if v.attribute == "name" {
                let Value::String(name) = &v.value else {
                    return Err("a name must be text".into());
                };
                self.rename(seat, name, &Actor::Gm, cause)?;
                continue;
            }
            let attribute = Ref::Attribute(seat, v.attribute.clone());
            let value = v.value.clone();
            self.apply(Planned::Set { attribute, value }, &Actor::Gm, cause)?;
        }
        for gone in &change.removed {
            if gone.item.companion {
                // Gone in play since: nothing to do
                let found = crate::commanders::companions_of(self.game, &self.world, seat)
                    .into_iter()
                    .find(|id| {
                        self.world.entity(*id).is_some_and(|e| {
                            e.definition.as_deref() == Some(gone.item.definition.as_str())
                        })
                    });
                if let Some(id) = found {
                    self.remove_with_contents(id, cause)?;
                }
                continue;
            }
            if crate::draft::is_ability(self.game, &gone.item) {
                // The one from the same slot's source, if there are two.
                let from = gone.item.source_in(&self.world, seat);
                let mut mine = self.world.abilities.iter().filter(|k| {
                    k.holder == seat && !k.granted && k.ability == gone.item.definition
                });
                let found = mine
                    .clone()
                    .find(|k| k.source == from)
                    .or_else(|| mine.next());
                // Forgotten in play since: nothing to do.
                if let Some(id) = found.map(|k| k.id) {
                    self.forget(id, &Actor::Gm, cause)?;
                }
                continue;
            }
            let found = self
                .world
                .held(seat, &gone.item.holder)
                .find(|e| e.definition.as_deref() == Some(gone.item.definition.as_str()));
            // It went in play since the change was worked out: nothing to do.
            let Some(id) = found.map(|e| e.id) else {
                continue;
            };
            self.remove_entity(id, &Actor::Gm, cause)?;
        }
        for made in &change.added {
            if made.item.companion {
                self.make_companion(seat, &made.item, cause)?;
            } else if crate::draft::is_ability(self.game, &made.item) {
                self.learn_held(seat, &made.item, cause)?;
            } else {
                self.make_held(seat, &made.item, cause)?;
            }
        }
        self.apply_readied(seat, change, cause)?;
        for (id, slot, was) in sources {
            let now = self.world.held(seat, &slot).next().map(|e| e.id);
            match now {
                Some(now) if now != was && self.world.abilities.iter().any(|k| k.id == id) => {
                    self.move_source(id, now, &Actor::Gm, cause)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Readies and puts away what the change says, of the abilities the
    /// character holds now, those put away first so what is readied fits
    /// the limit. A level's Prepared spells step chose them: learning what
    /// the level adds had readied the first which fitted instead.
    fn apply_readied(
        &mut self,
        seat: EntityId,
        change: &Change,
        cause: u64,
    ) -> Result<(), EvalError> {
        for ready in [false, true] {
            for r in change.readied.iter().filter(|r| r.ready == ready) {
                let item = &r.item.item;
                let from = item.source_in(&self.world, seat);
                let mut mine = self
                    .world
                    .abilities
                    .iter()
                    .filter(|k| k.holder == seat && !k.granted && k.ability == item.definition);
                let found = mine
                    .clone()
                    .find(|k| k.source == from)
                    .or_else(|| mine.next())
                    .map(|k| k.id);
                // Gone in play since: nothing to do. A kind with no limit,
                // or the limit reached by what play changed since, is left
                if let Some(id) = found {
                    let _ = self.prepare(id, ready, &Actor::Gm, cause);
                }
            }
        }
        Ok(())
    }

    /// Gives it this name, in place of its own and any number it had (see
    /// Names told apart in docs/engine/worlds.md).
    pub(super) fn rename(
        &mut self,
        seat: EntityId,
        name: &str,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let before = self.name_of(seat);
        let Some(entity) = self.world.entity_mut(seat) else {
            return Err(format!("there is no entity {}", seat.0).into());
        };
        entity.name = Some(Expr {
            kind: ExprKind::String(name.to_string()),
            span: None,
        });
        entity.number = None;
        let after = name.to_string();
        self.push(
            actor,
            Some(cause),
            Some(seat),
            EntryKind::Renamed { before, after },
        );
        Ok(())
    }

    /// Makes something from its definition, held by the seat.
    fn make_held(&mut self, seat: EntityId, item: &HeldItem, cause: u64) -> Result<(), EvalError> {
        self.make_held_in(seat, seat, item, cause)
    }

    /// Makes something from its definition, held by `parent`, which is the
    /// seat or what is inside it, and what it held in turn.
    fn make_held_in(
        &mut self,
        seat: EntityId,
        parent: EntityId,
        item: &HeldItem,
        cause: u64,
    ) -> Result<(), EvalError> {
        // Its definition's name, as it reads on the item, not as written
        // out once with no item to read (see Abilities chosen as a character is made in docs/engine/characters.md).
        self.create_entity(
            NewEntity {
                key: None,
                name: None,
                description: None,
                entity_type: None,
                definition: Some(item.definition.clone()),
                location: None,
                values: BTreeMap::new(),
            },
            &Actor::Gm,
            cause,
        )?;
        let made = self.world.entities.last().map(|e| e.id);
        if let Some(made) = made {
            let to = Some(Ref::Holder(parent, item.holder.clone()));
            let planned = Planned::Move {
                entity: made,
                to,
                at: None,
                by: MovedBy::Edit,
            };
            self.apply(planned, &Actor::Gm, cause)?;
            // What it held of its own in the world it came from
            let of_holder = item
                .of_holder
                .iter()
                .map(|name| (name, Value::Entity(seat)));
            let own = item
                .values
                .iter()
                .map(|(name, value)| (name, value.clone()));
            for (name, value) in own.chain(of_holder) {
                let attribute = Ref::Attribute(made, name.clone());
                self.apply(Planned::Set { attribute, value }, &Actor::Gm, cause)?;
            }
            // What it held
            for inner in &item.inside {
                self.make_held_in(seat, made, inner, cause)?;
            }
        }
        Ok(())
    }

    /// Makes a companion from its definition, commanded by the seat and
    /// standing beside it, with the values it has of its own and what it
    /// held (see Companions in docs/engine/characters.md).
    fn make_companion(
        &mut self,
        seat: EntityId,
        item: &HeldItem,
        cause: u64,
    ) -> Result<(), EvalError> {
        let game = self.game;
        let kind = game
            .definition(&item.definition)
            .map(|d| d.entity_type.clone())
            .ok_or_else(|| format!("there is no definition `{}`", item.definition))?;
        let by = game
            .companion_attribute(&kind)
            .ok_or_else(|| format!("`{kind}` has no `commanded_by = self.OWNER`"))?;
        let mut values = item.values.clone();
        for name in item.of_holder.iter().map(String::as_str).chain([by]) {
            values.insert(name.to_string(), Value::Entity(seat));
        }
        // In the place its commander is, and beside it on a map
        let parent = self
            .world
            .entity(seat)
            .and_then(|e| e.location.as_ref())
            .map(|l| l.parent());
        let made = NewEntity {
            key: None,
            name: None,
            description: None,
            entity_type: None,
            definition: Some(item.definition.clone()),
            location: parent,
            values,
        };
        let id = self.create_entity(made, &Actor::Gm, cause)?;
        if let (Some(map), Some(spot)) = (self.world.map_of(game, seat), self.world.position(seat))
        {
            let eval = crate::eval::Eval::new(game, &self.world);
            let at = crate::maps::nearest_free(&eval, map, id, spot)?;
            let planned = Planned::Move {
                entity: id,
                to: Some(Ref::Entity(map)),
                at,
                by: MovedBy::Edit,
            };
            self.apply(planned, &Actor::Gm, cause)?;
        }
        for inner in &item.inside {
            self.make_held_in(seat, id, inner, cause)?;
        }
        Ok(())
    }

    /// Whether the seat's attribute is held to a `max` or `min`, which reads
    /// other values.
    fn is_limited(&self, seat: EntityId, attribute: &str) -> bool {
        self.world
            .entity(seat)
            .and_then(|e| self.game.attribute(&e.entity_type, attribute))
            .is_some_and(|a| a.max.is_some() || a.min.is_some())
    }

    /// Values in the order to write them: those held to a `max` or `min`
    /// last, so each is held to the limit its character's other new values
    /// make, not to the old one (hit points to the new Hit Point maximum).
    fn limits_last(&self, seat: EntityId, values: BTreeMap<String, Value>) -> Vec<(String, Value)> {
        let mut values: Vec<(String, Value)> = values.into_iter().collect();
        values.sort_by_key(|(name, _)| self.is_limited(seat, name));
        values
    }

    fn fill_seat(
        &mut self,
        seat: EntityId,
        name: &str,
        fit: CharacterFit,
        cause: u64,
    ) -> Result<(), EvalError> {
        self.rename(seat, name, &Actor::Gm, cause)?;
        let mut values = fit.used;
        values.extend(fit.defaults);
        for (attribute, value) in self.limits_last(seat, values) {
            let attribute = Ref::Attribute(seat, attribute);
            self.apply(Planned::Set { attribute, value }, &Actor::Gm, cause)?;
        }
        // The seat's own character goes, once its values no longer name
        // what it held: what it learnt, and what it holds from a definition,
        // with whatever is inside it. What those granted goes as the Pass
        // ends.
        let learnt: Vec<EntityId> = self
            .world
            .abilities
            .iter()
            .filter(|k| k.holder == seat && !k.granted)
            .map(|k| k.id)
            .collect();
        for id in learnt {
            self.forget(id, &Actor::Gm, cause)?;
        }
        let held: Vec<EntityId> = self
            .world
            .contents(seat)
            .filter(|e| e.definition.is_some())
            .map(|e| e.id)
            .collect();
        for id in held {
            self.remove_with_contents(id, cause)?;
        }
        // Its companions go with it
        for id in crate::commanders::companions_of(self.game, &self.world, seat) {
            self.remove_with_contents(id, cause)?;
        }
        // Items first, so an ability's source is there to be its source.
        let (companions, rest): (Vec<&HeldItem>, Vec<&HeldItem>) =
            fit.items.iter().partition(|i| i.companion);
        let (abilities, items): (Vec<&HeldItem>, Vec<&HeldItem>) = rest
            .into_iter()
            .partition(|i| crate::draft::is_ability(self.game, i));
        for item in items {
            self.make_held(seat, item, cause)?;
        }
        for item in companions {
            self.make_companion(seat, item, cause)?;
        }
        for ability in abilities {
            self.learn_held(seat, ability, cause)?;
        }
        Ok(())
    }

    /// Removes something, and everything inside it first.
    fn remove_with_contents(&mut self, id: EntityId, cause: u64) -> Result<(), EvalError> {
        let inside: Vec<EntityId> = self.world.contents(id).map(|e| e.id).collect();
        for id in inside {
            self.remove_with_contents(id, cause)?;
        }
        self.remove_entity(id, &Actor::Gm, cause)
    }

    /// Learns an ability a library character has, from what it holds in
    /// the slot it came from, if anything.
    fn learn_held(
        &mut self,
        seat: EntityId,
        ability: &HeldItem,
        cause: u64,
    ) -> Result<(), EvalError> {
        let source = ability.source_in(&self.world, seat);
        let learnt = super::abilities::Learnt {
            source,
            source_name: source
                .is_none()
                .then(|| ability.from_name.clone())
                .flatten(),
            used: ability.used,
        };
        self.learn_ready(&ability.definition, seat, &learnt, &Actor::Gm, cause)
    }
}
