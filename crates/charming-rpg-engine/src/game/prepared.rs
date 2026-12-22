//! Prepared encounters (see The `encounter` block in MVP44.md): a
//! scenario's creatures made from definitions, or its entities moved, into
//! a place, each at its point or the nearest free cell to it, and an
//! Encounter started with them, in one tick. The GM starts one with those
//! they tick; a rule starts one with `start_encounter`'s `encounter`.

use crate::actor::Actor;
use std::collections::BTreeMap;

use serde::Serialize;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::geometry::Point;
use charming_rpg_dsl::model::{
    BlockKind, EncounterCreature, EncounterDef, GameDefinition, MOST_OF_A_CREATURE, RollDef,
};

use super::create::PlannedCreate;
use super::effects::MovedBy;
use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, EvalError, PREPARED, Ref, Scope};
use crate::storage::Storage;
use crate::timeline::{Answerer, EntryKind, Segment};
use crate::world::{Edit, EntityId, PreparedRun, Reminder, TickStart, TurnCommand, Value, World};

fn halt(message: String) -> Halt {
    Halt::Error(EvalError {
        message,
        span: None,
    })
}

/// A creature's points, worked out: one creature at each, or one with no
/// point.
fn points_of(eval: &Eval, c: &EncounterCreature) -> Result<Vec<Option<Point>>, Halt> {
    let Some(at) = &c.at else {
        return Ok(vec![None]);
    };
    match eval.eval(at, &Scope::new())? {
        Value::Point(p) => Ok(vec![Some(p)]),
        Value::List(items) => items
            .into_iter()
            .map(|v| match v {
                Value::Point(p) => Ok(Some(p)),
                other => Err(halt(format!(
                    "`at` of creature `{}` is a list of points, but has {}",
                    c.name,
                    other.type_name()
                ))),
            })
            .collect(),
        Value::Null => Ok(vec![None]),
        other => Err(halt(format!(
            "`at` of creature `{}` needs a point, or a list of them, but this is {}",
            c.name,
            other.type_name()
        ))),
    }
}

/// The definition a creature is made from, by name, if it is made.
fn definition_of(eval: &Eval, c: &EncounterCreature) -> Result<Option<String>, Halt> {
    let Some(d) = &c.definition else {
        return Ok(None);
    };
    match eval.eval(d, &Scope::new())? {
        Value::Block {
            kind: BlockKind::Definition,
            name,
        } => Ok(Some(name)),
        other => Err(halt(format!(
            "`definition` of creature `{}` needs a definition, but this is {}",
            c.name,
            other.type_name()
        ))),
    }
}

/// The scenario's entity a creature is, if it is one.
fn entity_of(eval: &Eval, c: &EncounterCreature) -> Result<Option<EntityId>, Halt> {
    let Some(e) = &c.entity else {
        return Ok(None);
    };
    match eval.eval(e, &Scope::new())? {
        Value::Entity(id) => Ok(Some(id)),
        // One the scenario no longer has is passed over.
        Value::Null => Ok(None),
        other => Err(halt(format!(
            "`entity` of creature `{}` needs an entity, but this is {}",
            c.name,
            other.type_name()
        ))),
    }
}

/// What a creature is, as the GM is shown it: its definition's display
/// name, or its entity's name, or else its own name.
fn creature_label(game: &GameDefinition, eval: &Eval, c: &EncounterCreature) -> String {
    if let (Some(label), None) = (&c.label, &c.entity) {
        return label.clone();
    }
    match (
        definition_of(eval, c).ok().flatten(),
        entity_of(eval, c).ok().flatten(),
    ) {
        (Some(d), _) => game
            .definition(&d)
            .and_then(|def| def.display_name.as_ref())
            .and_then(|e| eval.eval(e, &Scope::new()).ok())
            .map_or(d.clone(), |v| eval.value_text(&v)),
        (None, Some(id)) => eval.name(id).unwrap_or_else(|_| c.name.clone()),
        (None, None) => c.name.clone(),
    }
}

/// How many of a creature come, as its `count` is written.
enum Count {
    Fixed(usize),
    Dice(String),
}

/// A creature's `count`, worked out, if it has one which works out.
fn written_count(eval: &Eval, c: &EncounterCreature) -> Option<Count> {
    match eval.eval(c.count.as_ref()?, &Scope::new()).ok()? {
        Value::Number(n) => Some(Count::Fixed(usize::try_from(n.to_int()?).ok()?)),
        Value::String(dice) => Some(Count::Dice(dice)),
        _ => None,
    }
}

/// The tag of the roll for how many of a creature come.
pub const COUNT_TAG: &str = "count";

fn place_of(eval: &Eval, enc: &EncounterDef) -> Result<EntityId, Halt> {
    match eval.eval(&enc.place, &Scope::new())? {
        Value::Entity(id) => Ok(id),
        other => Err(halt(format!(
            "the place of encounter `{}` needs an entity, but this is {}",
            enc.name,
            other.type_name()
        ))),
    }
}

impl TickRun<'_> {
    /// Gives the treasure of prepared encounter `name`: says what it gives,
    /// then runs its effects through the game's rules, each change caused
    /// by the encounter, as an ending's rewards are (see Encounters in
    /// DSL.md). An effect which fails halts the tick, so nothing is half
    /// given.
    pub(super) fn run_treasure(&mut self, name: &str, cause: u64) -> Result<(), Halt> {
        let game = self.game;
        let Some(enc) = game.encounter(name) else {
            return Err(halt(format!("there is no prepared encounter `{name}`")));
        };
        let actor = Actor::Encounter(name.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        // What it gives, in words, as its changes may not be logged
        if let Some(rewards) = &enc.rewards {
            let eval = Eval::new(self.game, &self.world);
            let message = eval.message_after("Treasure: ", rewards, &Scope::new());
            let errors = eval.take_message_errors();
            let said = self.push(&actor, Some(cause), None, EntryKind::Message { message });
            self.message_errors(errors, said, None);
        }
        let mut scope = Scope::of_self(None);
        let inner = self.work_out(enc.body(), &mut scope, &actor, cause, None)?;
        let steps = self.plan(&enc.effects, &scope, &actor, cause, inner)?;
        self.apply_all(steps)?;
        self.process()?;
        self.world.treasure_given.insert(name.to_string());
        Ok(())
    }

    /// How many of creature `c` an encounter makes: its `count`, a number,
    /// or dice rolled now, recorded as any roll is and said in the Event
    /// Log, e.g. "The Hall of Bones: 1d4 Goblin: 3."; or one at each of
    /// its `points`.
    fn count_of(
        &mut self,
        enc: &EncounterDef,
        c: &EncounterCreature,
        points: usize,
        actor: &Actor,
        cause: u64,
    ) -> Result<usize, Halt> {
        let Some(count) = &c.count else {
            return Ok(points);
        };
        let wrong = |what: String| {
            halt(format!(
                "`count` of creature `{}` is how many are made, a whole number from 0 to {MOST_OF_A_CREATURE}, or dice, e.g. \"1d4\", but this is {what}",
                c.name
            ))
        };
        let dice = match Eval::new(self.game, &self.world).eval(count, &Scope::new())? {
            Value::Number(n) => {
                return n
                    .to_int()
                    .and_then(|n| usize::try_from(n).ok())
                    .filter(|n| *n <= MOST_OF_A_CREATURE)
                    .ok_or_else(|| wrong(n.to_string()));
            }
            Value::String(dice) => dice,
            other => return Err(wrong(other.type_name().to_string())),
        };
        let r = RollDef {
            name: c.name.clone(),
            label: None,
            dice: Some(Expr::new(ExprKind::String(dice.clone()), count.span)),
            terms: Vec::new(),
            table: None,
            tags: vec![COUNT_TAG.to_string()],
            tags_expr: None,
            opposed_by: None,
            opposed_dice: None,
            against: None,
            when: None,
            succeeds: None,
            margin: None,
            outcome: None,
            grades: Vec::new(),
            extras: Vec::new(),
            span: count.span,
        };
        let record = self.roll(&r, &Scope::new(), actor, cause, None)?;
        let made = record
            .total
            .to_int()
            .and_then(|n| usize::try_from(n).ok())
            .filter(|n| *n <= MOST_OF_A_CREATURE)
            .ok_or_else(|| wrong(record.total.to_string()))?;
        let label = creature_label(self.game, &Eval::new(self.game, &self.world), c);
        let message = vec![Segment::Text(format!(
            "{}: {dice} {label}: {made}.",
            enc.label()
        ))];
        self.push(actor, Some(cause), None, EntryKind::Message { message });
        Ok(made)
    }

    /// Starts prepared encounter `name`: its creatures, but those in
    /// `leave_out`, made or moved into its place, as many of each as
    /// `counts` says, or its `count`, rolled if it is dice, or one at each
    /// point, then turns started with
    /// them and `with`, or those of `from` on the same map as them. If an
    /// Encounter is already running, its creatures and `with` join it, and
    /// the Event Log says so. A rule (`by_gm` false) starts each once: one
    /// already started is not started again, as a trigger may fire for each
    /// who enters. The GM may start one again.
    pub(super) fn start_prepared(
        &mut self,
        name: &str,
        with: Option<Vec<EntityId>>,
        leave_out: &[String],
        counts: &BTreeMap<String, u32>,
        by_gm: bool,
        cause: u64,
    ) -> Result<(), Halt> {
        let running = self.world.time.turns.is_some();
        if !PREPARED || (!by_gm && self.world.prepared_started.contains(name)) {
            return Ok(());
        }
        let game = self.game;
        let Some(enc) = game.encounter(name) else {
            return Err(halt(format!("there is no prepared encounter `{name}`")));
        };
        if enc.creatures.is_empty() {
            return Err(halt(format!(
                "prepared encounter `{name}` has no creature, so it starts nothing; add one to it first"
            )));
        }
        // Each entity made or moved is caused by the encounter, by name.
        let actor = Actor::Encounter(name.to_string());
        let place = place_of(&Eval::new(game, &self.world), enc)?;
        let mut taking = Vec::new();
        let mut came = BTreeMap::new();
        for c in enc
            .creatures
            .iter()
            .filter(|c| !leave_out.contains(&c.name))
        {
            let eval = Eval::new(game, &self.world);
            let points = points_of(&eval, c)?;
            let definition = definition_of(&eval, c)?;
            let entity = entity_of(&eval, c)?;
            let facing = match &c.facing {
                Some(f) => match eval.eval(f, &Scope::new())? {
                    Value::Number(n) => Some(n),
                    other => {
                        return Err(halt(format!(
                            "`facing` of creature `{}` needs a number of degrees, but this is {}",
                            c.name,
                            other.type_name()
                        )));
                    }
                },
                None => None,
            };
            let mut these = Vec::new();
            match (definition, entity) {
                (Some(definition), _) => {
                    let how_many = match counts.get(&c.name) {
                        Some(n) => *n as usize,
                        None => self.count_of(enc, c, points.len(), &actor, cause)?,
                    };
                    // One at each point, and those past the last point at
                    // the nearest free cell to it
                    let last = points.last().copied().flatten();
                    came.insert(c.name.clone(), u32::try_from(how_many).unwrap_or(u32::MAX));
                    for i in 0..how_many {
                        let at = points.get(i).copied().flatten().or(last);
                        let create =
                            PlannedCreate::near(definition.clone(), Ref::Entity(place), at)
                                .named(c.label.clone());
                        if let Some(id) = self.make(create, &actor, cause)? {
                            these.push(id);
                        }
                    }
                }
                (None, Some(id)) => {
                    let at = match points.first().copied().flatten() {
                        Some(spot) => {
                            let eval = Eval::new(game, &self.world);
                            crate::maps::nearest_free(&eval, place, id, spot)?.or(Some(spot))
                        }
                        None => None,
                    };
                    self.apply_move(
                        id,
                        Some(Ref::Entity(place)),
                        at,
                        MovedBy::Rules,
                        &actor,
                        cause,
                    )?;
                    these.push(id);
                }
                (None, None) => {}
            }
            if let Some(degrees) = facing {
                for id in &these {
                    self.apply_face(*id, degrees, &actor, cause)?;
                }
            }
            if c.group && these.len() > 1 {
                self.shared_rolls.push(these.clone());
            }
            taking.extend(these);
        }
        self.world.prepared_started.insert(name.to_string());
        // Started again, its treasure may be given again
        self.world.treasure_given.remove(name);
        let run = PreparedRun {
            name: name.to_string(),
            leave_out: leave_out.to_vec(),
            counts: came,
        };
        // A rule started it, so the GM was not shown its Start dialog: what
        // is read aloud waits for them as a note
        if let (false, Some(read)) = (by_gm, &enc.read_aloud) {
            let when = self.time_now();
            let eval = Eval::new(self.game, &self.world);
            let (read, errors) = eval.shown(read, &Scope::new(), false);
            self.message_errors(errors, cause, None);
            self.leave_note(
                Reminder {
                    id: 0,
                    entity: None,
                    map: Some(place),
                    at: None,
                    tick: *self.world.tick,
                    title: format!("{} starts.", enc.label()),
                    when,
                    trigger: None,
                    note: format!("Read aloud: {read}"),
                    command: None,
                },
                Some(cause),
            );
        }
        if running {
            if let Some(turns) = &mut *self.world.time.turns {
                turns.prepared.push(run);
            }
            // Each rolls for a slot of its own, or takes its group's
            for id in taking.into_iter().chain(with.into_iter().flatten()) {
                if super::turns::cannot_take_part(game, &self.world, id).is_none() {
                    self.join_turns(id, None, cause)?;
                }
            }
            let message = vec![Segment::Text(format!(
                "{}: more creatures join the fight.",
                enc.label()
            ))];
            self.push(&actor, Some(cause), None, EntryKind::Message { message });
            return Ok(());
        }
        match with {
            Some(mut with) => {
                with.retain(|id| !taking.contains(id));
                taking.extend(with);
                self.start_turns(Some(&taking), &[], Some(enc.label()), cause)?;
            }
            None => self.start_turns(None, &taking, Some(enc.label()), cause)?,
        }
        // What began the fight is what its end says it was
        if let Some(turns) = &mut *self.world.time.turns {
            turns.prepared.push(run);
        }
        Ok(())
    }
}

/// A fight to work out the difficulty of: creatures made from definitions,
/// each with how many, the world's own entities, and the party it is
/// measured against, of the world's characters or a stand-in.
#[derive(Debug, Clone, Default)]
pub struct Weighed {
    pub made: Vec<(String, usize)>,
    pub entities: Vec<EntityId>,
    pub party: Vec<EntityId>,
    pub stand_in: Option<StandIn>,
}

/// A party stood in for by the game system's `party` block: `count` made
/// from its definition, each with `set`, of those it may vary.
#[derive(Debug, Clone, Default)]
pub struct StandIn {
    pub count: usize,
    pub set: BTreeMap<String, Value>,
}

/// What a fight's creatures are worth, in all, as text, e.g. `"450"`, by
/// its attribute's label, e.g. "XP", and the party's budget, each with its
/// tier's label, if the game system names one, e.g. `Low 300`; or what
/// went wrong working it out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Worth {
    pub label: String,
    pub total: String,
    pub budget: Vec<Tier>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// One of a budget: its tier's label, and its value as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tier {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub value: String,
}

/// A prepared encounter as the GM's screen lists it.
#[derive(Debug, Clone, Serialize)]
pub struct PreparedEncounter {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    /// What the GM reads to the players as it starts, and what there is to
    /// find once it is over.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_aloud: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub treasure: Option<String>,
    /// What its effects give, in words, for the button which gives them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewards: Option<String>,
    /// Whether it has effects which give its treasure through the rules.
    pub gives: bool,
    /// Whether its treasure has been given since it started.
    pub given: bool,
    /// Whether it made up the Encounter which ended last, so the fight's end
    /// offers its treasure.
    pub last: bool,
    /// What went wrong working out its words, for the GM, each with where it
    /// is written. The words read `ERROR` there and are otherwise as written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<String>,
    /// Its place, if it can be worked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<EntityId>,
    pub creatures: Vec<PreparedCreature>,
    /// Whether it has been started in this world.
    pub started: bool,
    /// What starts it, besides the GM: the triggers on the world's maps,
    /// and the game's rules, whose effects start it.
    pub starts: Vec<PreparedStart>,
}

/// Something which starts a prepared encounter, as the GM is told it.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PreparedStart {
    /// A trigger on a map: its label, when it fires (`enter`, `stop`...),
    /// where, in words, and whether it has fired already or is off.
    Trigger {
        map: EntityId,
        label: String,
        on: crate::map_view::TriggerKind,
        place: String,
        spent: bool,
        enabled: bool,
    },
    /// One of the game's rules, by its name.
    Rule { name: String },
}

/// One creature of a prepared encounter, as the GM is shown it.
#[derive(Debug, Clone, Serialize)]
pub struct PreparedCreature {
    pub name: String,
    /// What it is: its definition's name, or its entity's.
    pub label: String,
    /// How many it makes, or 1 for an entity moved; 0 where it rolls.
    pub count: usize,
    /// The dice it rolls for how many come, as it starts, e.g. `"1d4"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dice: Option<String>,
    /// The entity it moves, if it is one of the scenario's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityId>,
}

impl<S: Storage> Game<S> {
    /// The scenario's prepared encounters, for the GM.
    pub fn prepared(&self) -> Vec<PreparedEncounter> {
        if !PREPARED {
            return Vec::new();
        }
        let eval = self.eval();
        self.game
            .encounters
            .iter()
            .map(|enc| {
                // Worked out as they are shown: a renamed character is named
                // as they are now (see The `encounter` block in DSL.md)
                let mut problems = Vec::new();
                let mut shown = |words: &Option<Expr>, prose: bool| {
                    let (text, errors) = eval.shown(words.as_ref()?, &Scope::new(), prose);
                    problems.extend(errors.iter().map(|e| self.error_text(e)));
                    Some(text)
                };
                let (notes, read_aloud, treasure, rewards) = (
                    shown(&enc.notes, true),
                    shown(&enc.read_aloud, true),
                    shown(&enc.treasure, true),
                    shown(&enc.rewards, false),
                );
                PreparedEncounter {
                    name: enc.name.clone(),
                    label: enc.label().to_string(),
                    notes,
                    read_aloud,
                    treasure,
                    rewards,
                    gives: !enc.effects.is_empty(),
                    given: self.world.treasure_given.contains(&enc.name),
                    last: self.world.last_encounter.iter().any(|r| r.name == enc.name),
                    problems,
                    place: place_of(&eval, enc).ok(),
                    creatures: enc
                        .creatures
                        .iter()
                        .map(|c| {
                            let entity = entity_of(&eval, c).ok().flatten();
                            let (count, dice) = match (entity, written_count(&eval, c)) {
                                (Some(_), _) => (1, None),
                                (None, Some(Count::Fixed(n))) => (n, None),
                                (None, Some(Count::Dice(dice))) => (0, Some(dice)),
                                (None, None) => (points_of(&eval, c).map_or(1, |p| p.len()), None),
                            };
                            PreparedCreature {
                                name: c.name.clone(),
                                label: creature_label(&self.game, &eval, c),
                                count,
                                dice,
                                entity,
                            }
                        })
                        .collect(),
                    started: self.world.prepared_started.contains(&enc.name),
                    starts: self.starts_of(&enc.name),
                }
            })
            .collect()
    }

    /// What starts prepared encounter `name`, besides the GM.
    fn starts_of(&self, name: &str) -> Vec<PreparedStart> {
        let triggers =
            self.triggers_starting(name)
                .into_iter()
                .map(|(map, t)| PreparedStart::Trigger {
                    map,
                    label: t.label,
                    on: t.on,
                    place: t.place,
                    spent: t.spent,
                    enabled: t.enabled,
                });
        let rules = self
            .game
            .rules
            .iter()
            .filter(|r| crate::map_view::starts_encounter(&r.effects, name))
            .map(|r| PreparedStart::Rule {
                name: r.name.clone(),
            });
        triggers.chain(rules).collect()
    }

    /// How hard prepared encounter `name` would be, with its creatures but
    /// those left out, beside `with`, as the game's `difficulty` says:
    /// worked out on a copy of the world with the creatures made in it,
    /// which changes nothing.
    pub fn prepared_difficulty(
        &self,
        name: &str,
        with: &[EntityId],
        leave_out: &[String],
        counts: &BTreeMap<String, u32>,
    ) -> Option<String> {
        self.difficulty_of(&self.prepared_weighed(name, with, leave_out, counts)?)
    }

    /// What prepared encounter `name`'s creatures, but those left out, are
    /// worth, and the budget of `with` beside them, as `worth_of` says.
    pub fn prepared_worth(
        &self,
        name: &str,
        with: &[EntityId],
        leave_out: &[String],
        counts: &BTreeMap<String, u32>,
    ) -> Option<Worth> {
        self.worth_of(&self.prepared_weighed(name, with, leave_out, counts)?)
    }

    /// Prepared encounter `name` as a fight to weigh: its creatures, but
    /// those left out, beside `with`.
    fn prepared_weighed(
        &self,
        name: &str,
        with: &[EntityId],
        leave_out: &[String],
        counts: &BTreeMap<String, u32>,
    ) -> Option<Weighed> {
        if self.refuse_counts(name, counts).is_some() {
            return None;
        }
        // The seats' characters already in the running fight are the party
        // too, wherever they are: they are not offered again, so `with` has
        // not got them
        let mut party = with.to_vec();
        for who in self.world.played() {
            if self.is_participant(who) && !party.contains(&who) {
                party.push(who);
            }
        }
        weighed_encounter(&self.game, &self.world, name, &party, leave_out, counts)
    }

    /// How hard a fight would be, as the game's `difficulty` says: worked
    /// out on a copy of the world with its creatures, and any stand-in
    /// party, made in it, which changes nothing. The encounter builder asks
    /// this of creatures not yet written (see The builder in MVP44.md).
    pub fn difficulty_of(&self, weighed: &Weighed) -> Option<String> {
        let (world, party, creatures) = self.weighed_world(weighed)?;
        let mut taking = party;
        taking.extend(creatures);
        difficulty_in(&self.game, &world, &taking, |e| self.error_text(e))
    }

    /// What a fight's creatures are worth, in all, and the party's budget,
    /// as the game system's `worth` says (see What a creature is worth in
    /// MVP44.md), worked out as `difficulty_of` is. A creature without the
    /// attribute, e.g. a character among monsters, is worth nothing.
    pub fn worth_of(&self, weighed: &Weighed) -> Option<Worth> {
        let worth = self.game.system.turns.as_ref()?.worth.as_ref()?;
        let (world, party, creatures) = self.weighed_world(weighed)?;
        let eval = Eval::new(&self.game, &world);
        let label = worth_label(&self.game, &worth.value);
        let Some(total) = creatures_worth(&eval, &creatures, &worth.value) else {
            return Some(Worth {
                label,
                total: String::new(),
                budget: Vec::new(),
                error: Some("what they are worth is more than a number holds".into()),
            });
        };
        let mut out = Worth {
            label,
            total: eval.value_text(&Value::Number(total)),
            budget: Vec::new(),
            error: None,
        };
        let Some(name) = &worth.budget else {
            return Some(out);
        };
        let Some(f) = self.game.function(name) else {
            return Some(out);
        };
        let Some(param) = f.params.first() else {
            return Some(out);
        };
        let list = Value::List(party.iter().map(|id| Value::Entity(*id)).collect());
        let scope = Scope::new().with(
            "param",
            Value::Object(BTreeMap::from([(param.name.clone(), list)])),
        );
        match eval.eval(&f.value, &scope) {
            Ok(Value::List(values)) => {
                out.budget = values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| Tier {
                        label: worth.tiers.get(i).cloned(),
                        value: eval.value_text(v),
                    })
                    .collect();
            }
            Ok(v) => out.budget.push(Tier {
                label: worth.tiers.first().cloned(),
                value: eval.value_text(&v),
            }),
            Err(e) => out.error = Some(self.error_text(&e)),
        }
        Some(out)
    }

    /// A copy of the world with a fight's creatures, and any stand-in
    /// party, made in it: the world, the party, and the creatures.
    fn weighed_world(&self, weighed: &Weighed) -> Option<(World, Vec<EntityId>, Vec<EntityId>)> {
        weighed_world_in(&self.game, &self.world, weighed)
    }

    /// Why the GM's numbers of creatures for prepared encounter `name` are
    /// refused, if they are: a creature the encounter does not make from a
    /// definition, or more than `MOST_OF_A_CREATURE`. Starting it and
    /// weighing it before it starts both ask.
    pub fn refuse_counts(&self, name: &str, counts: &BTreeMap<String, u32>) -> Option<String> {
        let enc = self.game.encounter(name)?;
        for (creature, n) in counts {
            let made = enc
                .creatures
                .iter()
                .find(|c| &c.name == creature)
                .is_some_and(|c| c.definition.is_some());
            if !made {
                return Some(format!(
                    "{} has no creature `{creature}` made from a definition, so there is no number of them to set.",
                    enc.label()
                ));
            }
            if *n as usize > MOST_OF_A_CREATURE {
                return Some(format!(
                    "{n} is too many of `{creature}`: a creature of an encounter makes from 0 to {MOST_OF_A_CREATURE}."
                ));
            }
        }
        None
    }

    /// The GM starts prepared encounter `name`, with its creatures but
    /// those left out, and `with` beside them, or as the rules choose. While
    /// an Encounter runs, they join it.
    pub fn start_prepared(
        &mut self,
        name: &str,
        with: Option<Vec<EntityId>>,
        leave_out: Vec<String>,
        counts: BTreeMap<String, u32>,
    ) -> Result<Outcome, GameError> {
        if self.game.encounter(name).is_none() {
            return Ok(Outcome::Rejected {
                reason: format!("There is no prepared encounter `{name}`."),
            });
        }
        if let Some(why) = with
            .iter()
            .flatten()
            .find_map(|id| super::turns::cannot_take_part(&self.game, &self.world, *id))
        {
            return Ok(Outcome::Rejected { reason: why });
        }
        if let Some(reason) = self.refuse_counts(name, &counts) {
            return Ok(Outcome::Rejected { reason });
        }
        let command = TurnCommand::StartPrepared {
            encounter: name.to_string(),
            with,
            leave_out,
            counts,
        };
        self.turn_tick(command, None, Answerer::Gm)
    }

    /// The GM gives the treasure of prepared encounter `name`, through the
    /// game's rules: what its effects give is on the Timeline, caused by
    /// this. Only an encounter which has started, which has effects, and
    /// whose treasure has not been given since it started, gives it; a
    /// second press is refused, saying so, and the GM may still give each
    /// thing by its own command (see Encounters in DSL.md).
    pub fn give_treasure(&mut self, name: &str) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        let Some(enc) = self.game.encounter(name) else {
            return rejected(format!("There is no prepared encounter `{name}`."));
        };
        let label = enc.label().to_string();
        if enc.effects.is_empty() {
            return rejected(format!("{label} has no treasure to give."));
        }
        if !self.world.prepared_started.contains(name) {
            return rejected(format!(
                "{label} has not been started, so its treasure has not been found."
            ));
        }
        if self.world.treasure_given.contains(name) {
            return rejected(format!(
                "The treasure of {label} has been given already. Give each thing by its own command to give more, or start it again."
            ));
        }
        if let Some(reason) = self.tick_refusal() {
            return rejected(reason);
        }
        let start = TickStart::Treasure {
            encounter: name.to_string(),
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// Starts prepared encounter `name` with the party in it, to try a fight
    /// in a test world: each seat's character not on the encounter's map is
    /// brought to it first, as the GM's Bring everyone here does (at an
    /// `entry`, or in the tray if the map has none), and each is a
    /// participant, as Start's "Also taking part" ticks them.
    pub fn start_prepared_with_party(&mut self, name: &str) -> Result<Outcome, GameError> {
        let game = self.game.clone();
        let Some(enc) = game.encounter(name) else {
            return Ok(Outcome::Rejected {
                reason: format!("There is no prepared encounter `{name}`."),
            });
        };
        let place = place_of(&Eval::new(&game, &self.world), enc)
            .ok()
            .filter(|map| {
                self.world
                    .entity(*map)
                    .is_some_and(|e| game.is_map(&e.entity_type))
            });
        if let Some(map) = place {
            let brought = self.edit(
                Edit::Bring {
                    map,
                    leave_out: Vec::new(),
                },
                None,
            )?;
            if let Outcome::Rejected { .. } = brought {
                return Ok(brought);
            }
        }
        let (_, ticked) = self.could_take_part_prepared();
        self.start_prepared(name, Some(ticked), Vec::new(), BTreeMap::new())
    }
}

/// A copy of `world` with a fight's creatures, and any stand-in party,
/// made in it: the world, the party, and the creatures.
fn weighed_world_in(
    game: &GameDefinition,
    world: &World,
    weighed: &Weighed,
) -> Option<(World, Vec<EntityId>, Vec<EntityId>)> {
    if !PREPARED {
        return None;
    }
    let mut world: World = world.clone();
    let mut party: Vec<EntityId> = weighed.party.clone();
    if let Some(stand_in) = &weighed.stand_in {
        let def = game.system.turns.as_ref()?.party.as_ref()?;
        for _ in 0..stand_in.count {
            let id = crate::draft::add_definition(game, &mut world, &def.definition).ok()?;
            if let Some(e) = world.entity_mut(id) {
                for (name, value) in &stand_in.set {
                    if def.vary.contains(name) {
                        e.stored.insert(name.clone(), value.clone());
                    }
                }
            }
            party.push(id);
        }
    }
    let mut creatures = Vec::new();
    for id in &weighed.entities {
        if !party.contains(id) && !creatures.contains(id) {
            creatures.push(*id);
        }
    }
    for (definition, count) in &weighed.made {
        for _ in 0..*count {
            creatures.push(crate::draft::add_definition(game, &mut world, definition).ok()?);
        }
    }
    crate::draft::grant(game, &mut world).ok()?;
    Some((world, party, creatures))
}

/// What `creatures` are worth in all, by their attribute `value`: a creature
/// without it is worth nothing; `None` if the sum is more than a number holds.
fn creatures_worth(eval: &Eval, creatures: &[EntityId], value: &str) -> Option<Decimal> {
    let mut total = Decimal::ZERO;
    for id in creatures {
        let Ok(Value::Number(n)) = eval.attribute(None, *id, value) else {
            continue;
        };
        total = total.checked_add(n)?;
    }
    Some(total)
}

/// What the Encounter which ended last was worth, as the game system's
/// `worth` says, if it was made of prepared encounters: all their creatures
/// together, as many of each as came (see `last_encounter_worth` in docs/dsl/commands.md).
pub(crate) fn last_encounter_worth(game: &GameDefinition, world: &World) -> Option<Decimal> {
    if !PREPARED {
        return None;
    }
    let worth = game.system.turns.as_ref()?.worth.as_ref()?;
    let mut all = Weighed::default();
    for run in &world.last_encounter {
        let one = weighed_encounter(game, world, &run.name, &[], &run.leave_out, &run.counts)?;
        all.made.extend(one.made);
        for id in one.entities {
            if !all.entities.contains(&id) {
                all.entities.push(id);
            }
        }
    }
    if world.last_encounter.is_empty() {
        return None;
    }
    let (made, _, creatures) = weighed_world_in(game, world, &all)?;
    creatures_worth(&Eval::new(game, &made), &creatures, &worth.value)
}

/// The label of the Encounter which ended last, if it was made of prepared
/// encounters: theirs, joined by " and " (see `last_encounter_label` in docs/dsl/commands.md).
pub(crate) fn last_encounter_label(game: &GameDefinition, world: &World) -> Option<String> {
    if !PREPARED {
        return None;
    }
    let labels: Vec<&str> = world
        .last_encounter
        .iter()
        .filter_map(|run| game.encounter(&run.name))
        .map(|enc| enc.label())
        .collect();
    (!labels.is_empty()).then(|| labels.join(" and "))
}

/// Prepared encounter `name` as a fight to weigh in `world`: its creatures,
/// but those left out, as many of each made from a definition as `counts`
/// says, or as it writes, beside `with`.
fn weighed_encounter(
    game: &GameDefinition,
    world: &World,
    name: &str,
    with: &[EntityId],
    leave_out: &[String],
    counts: &BTreeMap<String, u32>,
) -> Option<Weighed> {
    if !PREPARED {
        return None;
    }
    let enc = game.encounter(name)?;
    let eval = Eval::new(game, world);
    let mut weighed = Weighed {
        party: with.to_vec(),
        ..Weighed::default()
    };
    for c in enc
        .creatures
        .iter()
        .filter(|c| !leave_out.contains(&c.name))
    {
        let points = points_of(&eval, c).ok()?;
        if let Some(id) = entity_of(&eval, c).ok().flatten() {
            weighed.entities.push(id);
        } else if let Some(definition) = definition_of(&eval, c).ok().flatten() {
            let count = match (counts.get(&c.name), written_count(&eval, c)) {
                (Some(n), _) => *n as usize,
                (None, Some(Count::Fixed(n))) => n,
                // Dice at their mean, rounded half away from zero
                (None, Some(Count::Dice(dice))) => {
                    let mean = charming_rpg_dsl::dice::Dice::parse(&dice)
                        .ok()?
                        .mean_thousandths(|d| game.die_numbers(d))?;
                    usize::try_from(
                        Decimal::from_thousandths(mean)
                            .round_whole(charming_rpg_dsl::decimal::Rounding::HalfAwayFromZero)?
                            .to_int()?,
                    )
                    .ok()?
                }
                (None, None) => points.len(),
            };
            weighed.made.push((definition, count));
        }
    }
    Some(weighed)
}

/// The label of attribute `name` of the type which takes part, or of the
/// first which extends it to have it, or its name in words, e.g. "XP
/// value" (see What a creature is worth in MVP44.md).
pub fn worth_label(game: &charming_rpg_dsl::model::GameDefinition, name: &str) -> String {
    let from = game.system.turns.as_ref().map_or("", |t| t.from.as_str());
    game.entity_types
        .iter()
        .filter(|t| game.is_a(&t.name, from))
        .find_map(|t| game.attribute(&t.name, name))
        .and_then(|a| a.label.clone())
        .unwrap_or_else(|| charming_rpg_dsl::design::field_words(name))
}

/// The game's `difficulty` of `with` in `world`.
pub(super) fn difficulty_in(
    game: &charming_rpg_dsl::model::GameDefinition,
    world: &World,
    with: &[EntityId],
    error_text: impl Fn(&EvalError) -> String,
) -> Option<String> {
    let name = game.system.turns.as_ref()?.difficulty.as_ref()?;
    let f = game.function(name)?;
    let param = f.params.first()?;
    let list = Value::List(with.iter().map(|id| Value::Entity(*id)).collect());
    let params = BTreeMap::from([(param.name.clone(), list)]);
    let scope = Scope::new().with("param", Value::Object(params));
    let eval = Eval::new(game, world);
    Some(match eval.eval(&f.value, &scope) {
        Ok(value) => eval.value_text(&value),
        Err(e) => format!("Error: {}", error_text(&e)),
    })
}
