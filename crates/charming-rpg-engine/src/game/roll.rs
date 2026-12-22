//! Making a roll: its modifiers, moments and reactions (see Random numbers in docs/engine/randomness.md and
//! Rolls in ENGINE.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::diag::Span;
use charming_rpg_dsl::dice::{Addition, Dice, Keep, MOST_DICE, MOST_THROWN};
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::model::{
    AttrType, GameDefinition, ModifierEffect, ORIGIN, ROLL_SETTLED, ReactionDef, RollDef,
    RollModifierDef, RuleTrigger, SOURCE,
};

use super::effects::{CHARGES, TOO_LARGE};
use super::hands::Hands;
use super::preview::{
    active_modifiers, first_failing, modifier_scope, no_flags, roll_tags, tags_of,
};
use super::tick::{Halt, Rolling, TickRun};
use super::{ROLL_DEPTH_LIMIT, error_text};
use crate::eval::{Eval, EvalError, Scope};
use crate::throw;
use crate::timeline::{
    Adjust, AdjustHow, Answerer, DieRecord, EntryKind, RollGrade, RollPart, RollRecord, RollStep,
    RollStepKind, Segment, StatusEnd, TableRolled,
};
use crate::world::{
    EntityId, Input, Inputs, Prompt, PromptInput, PromptKey, PromptOption, Value, World,
    answer_values, judge_answer,
};

pub(super) const ROLL_MADE: &str = "engine.roll_made";

/// What a roll's outcome read: its `succeeds`, or every grade's condition,
/// for the entry's text; and the margin, each grade and each extra, by name
/// (see Outcomes in docs/dsl/rolls.md).
#[derive(Default)]
pub(super) struct Reads {
    outcome_reads: Vec<String>,
    graded_reads: Vec<(String, Vec<String>)>,
}

/// A roll's outcome as it stood, to tell whether working it out again
/// changed it, and to record it as a step if so.
#[derive(PartialEq)]
struct Outcome {
    succeeded: Option<bool>,
    margin: Option<Decimal>,
    grade: Option<String>,
    extras: BTreeMap<String, Value>,
}

impl Outcome {
    fn of(record: &RollRecord) -> Self {
        Outcome {
            succeeded: record.succeeded,
            margin: record.margin,
            grade: record.grade.as_ref().map(|g| g.grade.clone()),
            extras: record.extras.clone(),
        }
    }

    /// Whether the roll has an outcome to work out again.
    fn decided(&self) -> bool {
        self.succeeded.is_some() || self.margin.is_some()
    }

    /// The step which records it, e.g. "success" or "partial, margin 2".
    fn step(&self) -> RollStep {
        let first = match (&self.grade, self.succeeded) {
            (Some(g), _) => g.clone(),
            (None, Some(true)) => "success".into(),
            (None, Some(false)) => "failure".into(),
            (None, None) => String::new(),
        };
        let detail = match self.margin {
            Some(m) if first.is_empty() => format!("margin {m}"),
            Some(m) => format!("{first}, margin {m}"),
            None => first,
        };
        RollStep {
            kind: RollStepKind::Outcome,
            source: "engine".into(),
            detail,
        }
    }
}

/// An extra before the outcome, or one a roll does not give: false, or 0.
fn unset_extra(number: bool) -> Value {
    if number {
        Value::Number(Decimal::ZERO)
    } else {
        Value::Bool(false)
    }
}
const ROLL_RESOLVED: &str = "engine.roll_resolved";

fn halt(e: impl Into<EvalError>, span: Option<Span>) -> Halt {
    Halt::Error(e.into().or_at(span))
}

/// Throws dice added to a roll, e.g. by a modifier or `add_to_roll`, onto
/// the end of the roll's dice. Gives the amount they add, and how to show
/// them: `1d4 = 3`, or with their faces when they say more, e.g. `1d[boost]:
/// advantage = 0`.
pub(super) fn throw_addition(
    src: &mut Hands,
    game: &GameDefinition,
    addition: &Addition,
    tags: &[String],
    source: &str,
    dice: &mut Vec<DieRecord>,
) -> Result<(Decimal, String), Halt> {
    let too_large = || Halt::Error(TOO_LARGE.into());
    addition
        .dice
        .check(|n| game.die_faces(n))
        .map_err(|e| Halt::Error(e.into()))?;
    let start = dice.len();
    let at = throw::For {
        source: Some(source),
        negative: addition.negative,
        ..Default::default()
    };
    let stopped = throw::throw(src, game, &addition.dice, at, dice)?;
    let added = &dice[start..];
    let sum = added
        .iter()
        .filter(|d| d.kept)
        .try_fold(0i64, |sum, d| sum.checked_add(d.face))
        .ok_or_else(too_large)?;
    let value =
        Decimal::from_int(if addition.negative { -sum } else { sum }).ok_or_else(too_large)?;
    let plain = added
        .iter()
        .all(|d| d.symbols.is_empty() && d.parts.is_empty() && d.exploded_from.is_none());
    let tagged = tags_text(tags);
    let mut detail = if plain {
        format!("{addition}{tagged} = {value}")
    } else {
        format!(
            "{addition}{tagged}: {} = {value}",
            throw::shown(added.iter())
        )
    };
    if stopped {
        detail.push_str(&format!(", stopped exploding at {MOST_THROWN} dice"));
    }
    Ok((value, detail))
}

/// A roll's record as content reads it, as `this`, `roll.<name>` or
/// `trigger.roll`, with the origin of the act it is made in, and the roll
/// it was made against likewise (see Origins in docs/dsl/rules.md).
pub(super) fn record_value(record: &RollRecord, origin: &Value) -> Value {
    let mut value = record.to_value();
    if let Value::Object(fields) = &mut value {
        if let Some(Value::Object(opposed)) = fields.get_mut("opposed") {
            opposed.insert(ORIGIN.into(), origin.clone());
        }
        fields.insert(ORIGIN.into(), origin.clone());
    }
    value
}

/// The row of a random table a total chooses, and how it is said: by the
/// table's `said`, else its first column of text after the key, else its
/// key (see Random tables in docs/dsl/tables.md).
pub(super) fn rolled_on(
    game: &GameDefinition,
    world: &World,
    name: &str,
    total: Decimal,
    scope: &Scope,
) -> Result<TableRolled, Halt> {
    let eval = Eval::new(game, world);
    let table = game
        .table(name)
        .ok_or_else(|| halt(format!("there is no table `{name}`"), None))?;
    let row = table
        .row_rolled(total)
        .ok_or_else(|| halt(format!("table `{name}` has no rows to roll on"), table.span))?;
    let value = eval.row_value(table, row, scope)?;
    let key_column = table.column(&table.key);
    let key = key_column
        .and_then(|k| row.cells.get(k))
        .map(|c| match &c.kind {
            ExprKind::String(s) => s.clone(),
            _ => c.number().map(|n| n.to_string()).unwrap_or_default(),
        })
        .unwrap_or_default();
    let said = match &table.said {
        Some(said) => {
            let at = scope.clone().with("row", value.clone());
            eval.text(said, &at)?
        }
        None => table
            .columns
            .iter()
            .zip(&row.cells)
            .enumerate()
            .find(|(i, (c, _))| Some(*i) != key_column && !c.template && c.ty == AttrType::String)
            .and_then(|(_, (c, _))| match &value {
                Value::Object(fields) => match fields.get(&c.name) {
                    Some(Value::String(s)) => Some(s.clone()),
                    _ => None,
                },
                _ => None,
            })
            .unwrap_or_else(|| key.clone()),
    };
    Ok(TableRolled {
        table: name.to_string(),
        key,
        row: value,
        said,
        total: None,
        then: None,
    })
}

/// A part's tags as the Timeline shows them after its dice, e.g.
/// ` [fire]`, or nothing (see A roll's parts in docs/dsl/rolls.md).
pub(super) fn tags_text(tags: &[String]) -> String {
    if tags.is_empty() {
        String::new()
    } else {
        format!(" [{}]", tags.join(", "))
    }
}

/// A term as it is thrown: dice, or a number (see A roll's parts in docs/dsl/rolls.md).
enum Thrown {
    Dice(Dice),
    Number(Decimal),
}

impl<'g> TickRun<'g> {
    /// Makes one roll: finds the roll modifiers which apply, works out the
    /// dice from the flags, rolls, keeps the highest or lowest, adds what
    /// modifiers add, and works out the outcome (see Before the roll: roll modifiers in docs/dsl/rolls.md).
    pub(super) fn roll(
        &mut self,
        r: &RollDef,
        scope: &Scope,
        source: &Actor,
        cause: u64,
        player: Option<EntityId>,
    ) -> Result<RollRecord, Halt> {
        let game = self.game;
        let roller = player;
        // Whose hands throw it, if anyone's: nobody is asked to throw what
        // the GM runs secretly, as being asked would say it happened.
        let thrower = roller.filter(|_| !self.secret.contains(&cause));
        // Who opposes it rolls first, against the roller (see Opposed rolls
        // in MVP36.md)
        let opposed = self
            .opposed_roll(r, scope, source, cause, roller)?
            .map(Box::new);
        let target = self.roll_target(r, scope)?;
        let tags = roll_tags(&Eval::new(game, &self.world), r, scope)?;
        let term_tags = r
            .terms
            .iter()
            .map(|t| {
                tags_of(
                    &Eval::new(game, &self.world),
                    &t.tags,
                    t.tags_expr.as_ref(),
                    scope,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        // The act the roll is made in, as its modifiers and its record read it
        let origin = self.origin_value(cause);
        let applied = self.active_modifiers(&tags, roller, target, &origin)?;
        self.modifier_holders = applied
            .iter()
            .map(|(_, holder)| {
                (
                    *holder,
                    Eval::new(self.game, &self.world).name_or_error(*holder),
                )
            })
            .collect();
        self.spend_charges(&applied, source, cause)?;
        let (flags, mut steps) = self.roll_flags(&applied);
        let dice = self.roll_dice(r, scope, &flags)?;
        let rng_before = *self.world.rng;
        // What a player reads the roll as, if it has a label, for the
        // question a throw by hand asks (its key stays the prompt's)
        self.roll_label = r.label.clone().map(|label| (r.name.clone(), label));
        let (mut records, natural, mut parts) =
            self.throw(&dice, &term_tags, source, &mut steps, (thrower, &r.name))?;
        let mut total = parts
            .iter()
            .try_fold(natural, |sum, p| sum.checked_add(p.fixed))
            .ok_or_else(|| halt(TOO_LARGE, r.dice_span()))?;
        // What roll modifiers add, after the roll's own dice. Each is a
        // part, of its own tags or the first term's (see A roll's parts in docs/dsl/rolls.md).
        for (m, holder) in &applied {
            let ModifierEffect::Add(e) = &m.effect else {
                continue;
            };
            let at = modifier_scope(&self.world, *holder, roller, target, &origin);
            let by = self.modifier_source(m, *holder);
            let part_tags = if m.tags.is_empty() {
                parts.first().map(|p| p.tags.clone()).unwrap_or_default()
            } else {
                m.tags.clone()
            };
            let start = records.len();
            let (amount, detail, shown, fixed) =
                self.modifier_amount(e, &at, &part_tags, &by, &mut records, (thrower, &r.name))?;
            for d in &mut records[start..] {
                d.part = parts.len();
            }
            parts.push(RollPart {
                name: m.name.clone(),
                dice: shown,
                total: amount,
                tags: part_tags,
                source: Some(*holder),
                fixed,
                own: false,
            });
            steps.push(RollStep {
                kind: RollStepKind::Added,
                source: by,
                detail,
            });
            total = total
                .checked_add(amount)
                .ok_or_else(|| halt(TOO_LARGE, e.span))?;
        }
        let mut natural = natural;
        self.maximise_dice(&applied, &mut records, &mut steps, &mut natural, &mut total)?;
        let adjusts = self.adjust_roll(
            &applied,
            (roller, target, &origin),
            &mut parts,
            &mut steps,
            &mut total,
        )?;
        let notation: Vec<String> = dice
            .iter()
            .filter_map(|(_, d)| match d {
                Thrown::Dice(d) => Some(d.to_string()),
                Thrown::Number(_) => None,
            })
            .collect();
        let mut record = RollRecord {
            notation: notation.join(" + "),
            tags,
            dice: records,
            steps,
            natural,
            total,
            flags,
            succeeded: None,
            margin: None,
            grade: None,
            // Until the outcome, each extra is false, or 0 (see Outcomes in docs/dsl/rolls.md).
            extras: r
                .outcome
                .as_deref()
                .and_then(|o| game.outcome(o))
                .map(|o| {
                    o.extras
                        .iter()
                        .map(|x| (x.name.clone(), unset_extra(x.number)))
                        .collect()
                })
                .unwrap_or_default(),
            symbols: game.symbols.iter().map(|s| (s.name.clone(), 0)).collect(),
            terms: dice
                .iter()
                .filter_map(|(name, d)| {
                    let shown = match d {
                        Thrown::Dice(d) => d.to_string(),
                        Thrown::Number(n) => n.to_string(),
                    };
                    Some((name.clone()?, shown))
                })
                .collect(),
            decided: None,
            decided_grade: None,
            parts,
            opposed,
            adjusts,
            table: None,
        };
        record.count_symbols();
        record
            .count_parts()
            .ok_or_else(|| halt(TOO_LARGE, r.dice_span()))?;
        let (
            record,
            Reads {
                outcome_reads,
                graded_reads,
            },
        ) = self.roll_moment(r, record, scope, (roller, target), (cause, &origin))?;
        // Its row, by the total it came to (see Random tables in docs/dsl/tables.md)
        let mut record = record;
        self.table_row(r, &mut record, scope)?;
        let rng_after = *self.world.rng;
        let id = self.push(
            source,
            Some(cause),
            player,
            EntryKind::Roll {
                name: r.name.clone(),
                record: Box::new(record.clone()),
                rng_before,
                rng_after,
                outcome_reads,
                graded_reads,
                // Filled in as the run ends, once every pin is known
                origin: None,
            },
        );
        self.roll_then(&mut record, id, source)?;
        Ok(record)
    }

    /// The roll a random table's row makes on another table, if its `rolls`
    /// column names one: a roll of its own, caused by the first, as the
    /// world's roll, with no one's roll modifiers. Kept in the first's
    /// record, as its `then` (see Random tables in docs/dsl/tables.md).
    fn roll_then(
        &mut self,
        record: &mut RollRecord,
        first: u64,
        source: &Actor,
    ) -> Result<(), Halt> {
        let game = self.game;
        let Some(rolled) = &record.table else {
            return Ok(());
        };
        let Some(next) = game
            .table(&rolled.table)
            .and_then(|t| t.rolls.as_deref())
            .and_then(|column| match &rolled.row {
                Value::Object(row) => match row.get(column) {
                    Some(Value::String(name)) if !name.is_empty() => Some(name.clone()),
                    _ => None,
                },
                _ => None,
            })
        else {
            return Ok(());
        };
        let table = game
            .table(&next)
            .ok_or_else(|| halt(format!("there is no table `{next}` to roll on"), None))?;
        let def = super::tables::table_roll(table);
        let then = self.roll(&def, &Scope::new(), source, first, None)?;
        let total = then.total;
        let Some(mut then) = then.table else {
            return Ok(());
        };
        then.total = Some(total);
        if let Some(t) = &mut record.table {
            t.then = Some(Box::new(then));
        }
        // The first's entry says what it rolled next, as its record does
        if let Some(entry) = self
            .written
            .entries
            .iter_mut()
            .rev()
            .find(|e| e.id == first)
            && let EntryKind::Roll { record: kept, .. } = &mut entry.kind
        {
            kept.table = record.table.clone();
        }
        Ok(())
    }

    /// The roll whoever opposes this one makes first, with its dice or its
    /// own, against the roller, as a roll of theirs: their roll modifiers
    /// count, and the Timeline records it. None if nobody opposes it.
    fn opposed_roll(
        &mut self,
        r: &RollDef,
        scope: &Scope,
        source: &Actor,
        cause: u64,
        roller: Option<EntityId>,
    ) -> Result<Option<RollRecord>, Halt> {
        let Some(by) = &r.opposed_by else {
            return Ok(None);
        };
        let opponent = match Eval::new(self.game, &self.world).eval(by, scope)? {
            Value::Entity(id) => id,
            Value::Null => return Ok(None),
            other => {
                return Err(halt(
                    format!(
                        "`opposed_by` must be an entity, but is {}",
                        other.type_name()
                    ),
                    by.span,
                ));
            }
        };
        const ROLLER: &str = "opposing roller";
        let against = Expr::new(ExprKind::Var(ROLLER.into()), by.span);
        let theirs = RollDef {
            table: None,
            name: format!("{} (opposed)", r.name),
            label: None,
            dice: r.opposed_dice.clone().or_else(|| r.dice.clone()),
            terms: if r.opposed_dice.is_some() {
                Vec::new()
            } else {
                r.terms.clone()
            },
            tags: r.tags.clone(),
            tags_expr: r.tags_expr.clone(),
            against: Some(against),
            opposed_by: None,
            opposed_dice: None,
            when: None,
            succeeds: None,
            margin: None,
            outcome: None,
            grades: Vec::new(),
            extras: Vec::new(),
            span: r.span,
        };
        let at = scope
            .clone()
            .with(ROLLER, roller.map_or(Value::Null, Value::Entity));
        self.roll(&theirs, &at, source, cause, Some(opponent))
            .map(Some)
    }

    /// Who a roll is `against`, if anyone.
    fn roll_target(&self, r: &RollDef, scope: &Scope) -> Result<Option<EntityId>, Halt> {
        let Some(e) = &r.against else {
            return Ok(None);
        };
        match Eval::new(self.game, &self.world).eval(e, scope)? {
            Value::Entity(id) => Ok(Some(id)),
            Value::Null => Ok(None),
            other => Err(halt(
                format!("`against` must be an entity, but is {}", other.type_name()),
                e.span,
            )),
        }
    }

    /// How many active modifiers set each flag, and a step for each of them.
    fn roll_flags(
        &self,
        applied: &[(&RollModifierDef, EntityId)],
    ) -> (BTreeMap<String, u32>, Vec<RollStep>) {
        let mut steps = Vec::new();
        let mut flags = no_flags(self.game);
        for (m, holder) in applied {
            if let ModifierEffect::Flag(flag) = &m.effect {
                *flags.entry(flag.clone()).or_insert(0) += 1;
                steps.push(RollStep {
                    kind: RollStepKind::Flag,
                    source: self.modifier_source(m, *holder),
                    detail: flag.clone(),
                });
            }
        }
        (flags, steps)
    }

    /// The dice of a roll, which its flags may change: its `dice`, or each
    /// of its `terms`, with its name.
    fn roll_dice(
        &self,
        r: &RollDef,
        scope: &Scope,
        flags: &BTreeMap<String, u32>,
    ) -> Result<Vec<(Option<String>, Thrown)>, Halt> {
        let flags = Value::Object(
            flags
                .iter()
                .map(|(k, v)| (k.clone(), Value::whole(i64::from(*v))))
                .collect(),
        );
        let this = Value::Object(BTreeMap::from([("flags".to_string(), flags)]));
        let eval = Eval::new(self.game, &self.world);
        let at = scope.clone().with("this", this);
        let mut out = Vec::new();
        for (name, e) in r.notations() {
            let dice = match eval.eval(e, &at)? {
                Value::String(s) => Thrown::Dice(
                    Dice::parse(&s)
                        .and_then(|d| d.check(|n| self.game.die_faces(n)).map(|()| d))
                        .map_err(|m| halt(m, e.span))?,
                ),
                // A term may be a number, and throws no dice (see A roll's parts in docs/dsl/rolls.md).
                Value::Number(n) if name.is_some() => Thrown::Number(n),
                other if name.is_some() => {
                    return Err(halt(
                        format!(
                            "a term's `dice` must be dice notation, e.g. \"1d8\", or a number, but is {}",
                            other.type_name()
                        ),
                        e.span,
                    ));
                }
                other => {
                    return Err(halt(
                        format!(
                            "`dice` must be dice notation, e.g. \"1d100\", but is {}",
                            other.type_name()
                        ),
                        e.span,
                    ));
                }
            };
            out.push((name.map(str::to_string), dice));
        }
        let count: u32 = out
            .iter()
            .map(|(_, d)| match d {
                Thrown::Dice(d) => d.count(),
                Thrown::Number(_) => 0,
            })
            .sum();
        if count > MOST_DICE {
            return Err(halt(
                format!(
                    "roll `{}` throws {count} dice; from 1 to {} dice can be rolled",
                    r.name, MOST_DICE
                ),
                r.dice_span(),
            ));
        }
        Ok(out)
    }

    /// Throws a roll's own dice, term by term. Each throw is a step at the
    /// start; which dice are kept comes after the steps there are. Gives the
    /// dice and their sum.
    fn throw(
        &mut self,
        dice: &[(Option<String>, Thrown)],
        term_tags: &[Vec<String>],
        source: &Actor,
        steps: &mut Vec<RollStep>,
        (roller, roll): (Option<EntityId>, &str),
    ) -> Result<(Vec<DieRecord>, Decimal, Vec<RollPart>), Halt> {
        let game = self.game;
        let mut records = Vec::new();
        let mut parts = Vec::new();
        let mut group = 0;
        let mut thrown = Vec::new();
        let mut kept_steps = Vec::new();
        for (place, (name, d)) in dice.iter().enumerate() {
            let tags = term_tags.get(place).cloned().unwrap_or_default();
            let named = name.as_ref().map(|n| format!("{n} ")).unwrap_or_default();
            let tagged = tags_text(&tags);
            let d = match d {
                Thrown::Dice(d) => d,
                // A number is its part's whole, with no dice to throw.
                Thrown::Number(n) => {
                    thrown.push(RollStep {
                        kind: RollStepKind::Added,
                        source: source.to_string(),
                        detail: format!("{named}{n}{tagged}"),
                    });
                    parts.push(RollPart {
                        name: name.clone().unwrap_or_else(|| "dice".into()),
                        dice: n.to_string(),
                        total: *n,
                        tags,
                        source: None,
                        fixed: *n,
                        own: false,
                    });
                    continue;
                }
            };
            let start = records.len();
            let at = throw::For {
                term: name.as_deref(),
                group,
                ..Default::default()
            };
            let stopped = throw::throw(&mut self.hands(roller, roll), game, d, at, &mut records)?;
            for r in &mut records[start..] {
                r.part = place;
            }
            parts.push(RollPart {
                name: name.clone().unwrap_or_else(|| "dice".into()),
                dice: d.to_string(),
                total: Decimal::ZERO,
                tags,
                source: None,
                fixed: Decimal::ZERO,
                own: true,
            });
            group += u32::try_from(d.terms.len()).unwrap_or(u32::MAX);
            let mut detail = format!(
                "{named}{d}{tagged}: {}",
                throw::shown(records[start..].iter())
            );
            if records[start..].iter().any(|r| r.entered.is_some()) {
                detail.push_str(", by hand");
            }
            if stopped {
                detail.push_str(&format!("; stopped exploding at {MOST_THROWN} dice"));
            }
            thrown.push(RollStep {
                kind: RollStepKind::Rolled,
                source: source.to_string(),
                detail,
            });
            if d.terms.iter().any(|t| t.keep != Keep::All) {
                let held = throw::shown(records[start..].iter().filter(|r| r.kept));
                kept_steps.push(RollStep {
                    kind: RollStepKind::Kept,
                    source: source.to_string(),
                    detail: format!("{named}{held}"),
                });
            }
        }
        for (i, step) in thrown.into_iter().enumerate() {
            steps.insert(i, step);
        }
        steps.extend(kept_steps);
        let sum = records
            .iter()
            .filter(|d| d.kept)
            .try_fold(0i64, |sum, d| sum.checked_add(d.face))
            .and_then(Decimal::from_int)
            .ok_or_else(|| halt(TOO_LARGE, None))?;
        Ok((records, sum, parts))
    }

    /// What a modifier adds, and how to show it. Dice it adds are thrown, and
    /// kept with the roll's.
    /// Gives the amount, the step's detail, the part's notation, and the
    /// number it adds beside its dice.
    fn modifier_amount(
        &mut self,
        e: &Expr,
        scope: &Scope,
        tags: &[String],
        source: &str,
        records: &mut Vec<DieRecord>,
        (roller, roll): (Option<EntityId>, &str),
    ) -> Result<(Decimal, String, String, Decimal), Halt> {
        let game = self.game;
        match Eval::new(game, &self.world).eval(e, scope)? {
            Value::Number(n) => Ok((n, format!("{n}{}", tags_text(tags)), n.to_string(), n)),
            Value::String(text) => {
                let addition = Addition::parse(&text).map_err(|m| halt(m, e.span))?;
                let mut src = self.hands(roller, roll);
                let (amount, detail) = throw_addition(
                    &mut src, game, &addition, tags, source, records,
                )
                .map_err(|h| match h {
                    Halt::Error(m) => halt(m, e.span),
                    other => other,
                })?;
                Ok((amount, detail, addition.to_string(), Decimal::ZERO))
            }
            other => Err(halt(
                format!(
                    "`add` must be dice or a number, but is {}",
                    other.type_name()
                ),
                e.span,
            )),
        }
    }

    /// The roll's moment (see Rolls in docs/engine/rolls.md): rules and reactions on the roll
    /// events may change the roll, before and after its outcome. Gives the
    /// roll, and what its outcome read.
    fn roll_moment(
        &mut self,
        r: &RollDef,
        record: RollRecord,
        scope: &Scope,
        (roller, target): (Option<EntityId>, Option<EntityId>),
        (cause, origin): (u64, &Value),
    ) -> Result<(RollRecord, Reads), Halt> {
        self.rolling.push(Rolling {
            name: r.name.clone(),
            record,
            roller,
        });
        self.roll_event(ROLL_MADE, roller, target, cause)?;
        self.use_decided(r, roller, cause)?;
        let mut outcome_reads = self.outcome(r, scope, origin)?;
        let before = self.rolling.last().map_or(0, |r| r.record.steps.len());
        let heard = self.written.entries.len();
        let first = self.rolling.last().map(|r| Outcome::of(&r.record));
        self.roll_event(ROLL_RESOLVED, roller, target, cause)?;
        let Some(first) = first else {
            return Err(halt("the roll was lost during its moment", r.dice_span()));
        };
        let changed = self
            .rolling
            .last()
            .is_some_and(|r| r.record.steps.len() > before);
        // Changed after its outcome, so the outcome is worked out again; or
        // what heard it changed something else, such as the AC it is
        // against, which decides it again only if the outcome changes (see
        // The roll's moment in docs/engine/rolls.md).
        if first.decided() && (changed || self.written.entries.len() > heard + 1) {
            let reads = self.outcome(r, scope, origin)?;
            if let Some(Rolling { record, .. }) = self.rolling.last_mut()
                && (changed || Outcome::of(record) != first)
            {
                record.steps.insert(before, first.step());
            }
            outcome_reads = reads;
        }
        // The final outcome, which what hears it cannot change, so it is
        // heard once (see The roll's moment in docs/engine/rolls.md)
        let settled = self.rolling.last().map_or(0, |r| r.record.steps.len());
        self.roll_event(ROLL_SETTLED, roller, target, cause)?;
        if self
            .rolling
            .last()
            .is_some_and(|r| r.record.steps.len() > settled)
        {
            return Err(halt(
                "a roll was changed once it was settled; change it at `engine.roll_resolved`",
                r.dice_span(),
            ));
        }
        let Some(Rolling { record, .. }) = self.rolling.pop() else {
            return Err(halt("the roll was lost during its moment", r.dice_span()));
        };
        Ok((record, outcome_reads))
    }

    /// The GM's decision for this roll, if one waits for it: its outcome is
    /// what the GM said, whatever the dice, with the GM as the source, and
    /// the decision is used up (see Deciding a roll in docs/engine/gm.md).
    fn use_decided(
        &mut self,
        r: &RollDef,
        roller: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let Some(roller) = roller else {
            return Ok(());
        };
        let Some(at) = self
            .world
            .decided_rolls
            .iter()
            .position(|d| d.roller == roller && d.roll == r.name)
        else {
            return Ok(());
        };
        let decision = self.world.decided_rolls.remove(at);
        let Some(Rolling { record, .. }) = self.rolling.last_mut() else {
            return Ok(());
        };
        record.decided = Some(decision.succeeded);
        record.decided_grade = decision.grade.clone();
        record.succeeded = Some(decision.succeeded);
        let detail = match &decision.grade {
            Some(g) => g.clone(),
            None if decision.succeeded => "success".into(),
            None => "failure".into(),
        };
        self.roll_changed(
            RollStepKind::Decided,
            "the GM".into(),
            detail,
            &Actor::Gm,
            cause,
        )
        .map_err(|e| halt(e, r.dice_span()))
    }

    /// Works out the outcome of the roll being made: its margin first, then
    /// its `succeeds`, or its grades and extras (see Outcomes in docs/dsl/rolls.md). Gives what
    /// each read. `this` has the roll's `origin`.
    pub(super) fn outcome(
        &mut self,
        r: &RollDef,
        scope: &Scope,
        origin: &Value,
    ) -> Result<Reads, Halt> {
        let game = self.game;
        let mut out = Reads::default();
        let Some(Rolling { mut record, .. }) = self.rolling.last().cloned() else {
            return Ok(out);
        };
        self.table_row(r, &mut record, scope)?;
        let eval = Eval::new(game, &self.world);
        if let Some(margin) = &r.margin {
            let at = scope.clone().with("this", record_value(&record, origin));
            record.margin = Some(eval.number(margin, &at)?);
            out.graded_reads
                .push(("margin".into(), eval.reads(margin, &at)));
        }
        let at = scope.clone().with("this", record_value(&record, origin));
        if let Some(decided) = record.decided {
            // Decided by `set_outcome`, whatever the dice say
            record.succeeded = Some(decided);
        } else if let Some(succeeds) = &r.succeeds {
            record.succeeded = Some(eval.condition(succeeds, &at)?);
            out.outcome_reads = eval.reads(succeeds, &at);
        }
        if let Some(o) = r.outcome.as_deref().and_then(|o| game.outcome(o)) {
            // The highest grade whose condition holds, else the default,
            // which may be above it, e.g. a failure above a fumble. Every
            // condition is worked out, so each can be explained.
            // Recorded in the outcome's order, however the roll writes them
            // (see Ordering in docs/dsl/language-rules.md).
            let mut highest: Option<&str> = None;
            let conditions = o
                .grades
                .iter()
                .filter_map(|g| r.grades.iter().find(|(n, _)| n == &g.name));
            for (name, condition) in conditions {
                let holds = eval.condition(condition, &at)?;
                let reads = eval.reads(condition, &at);
                for read in &reads {
                    if !out.outcome_reads.contains(read) {
                        out.outcome_reads.push(read.clone());
                    }
                }
                out.graded_reads.push((format!("grade.{name}"), reads));
                if holds && highest.is_none_or(|h| o.rank(name) > o.rank(h)) {
                    highest = Some(name);
                }
            }
            let decided = record
                .decided_grade
                .clone()
                .filter(|g| o.grades.iter().any(|x| &x.name == g));
            let grade = decided.as_deref().or(highest).unwrap_or(&o.default);
            record.succeeded = Some(o.succeeds(grade));
            record.grade = Some(RollGrade {
                outcome: o.name.clone(),
                grade: grade.to_string(),
            });
            for x in &o.extras {
                let value = match r.extras.iter().find(|(n, _)| n == &x.name) {
                    None => unset_extra(x.number),
                    Some((_, e)) => {
                        let value = if x.number {
                            Value::Number(eval.number(e, &at)?)
                        } else {
                            Value::Bool(eval.condition(e, &at)?)
                        };
                        out.graded_reads
                            .push((format!("extra.{}", x.name), eval.reads(e, &at)));
                        value
                    }
                };
                record.extras.insert(x.name.clone(), value);
            }
        }
        if let Some(last) = self.rolling.last_mut() {
            last.record = record;
        }
        Ok(out)
    }

    /// The row of its random table a roll's total chooses, if it rolls on
    /// one, kept in its record with how it is said (see Random tables in
    /// DSL.md).
    fn table_row(&self, r: &RollDef, record: &mut RollRecord, scope: &Scope) -> Result<(), Halt> {
        let Some(name) = &r.table else {
            return Ok(());
        };
        record.table = Some(rolled_on(
            self.game,
            &self.world,
            name,
            record.total,
            scope,
        )?);
        Ok(())
    }

    /// `trigger` for a roll event: the roller, and the roll being made, as
    /// `roll.<name>` is, with its name, roller and what it is against.
    pub(super) fn roll_trigger(
        &self,
        roller: Option<EntityId>,
        against: Option<EntityId>,
        cause: u64,
    ) -> Value {
        // The roll's origin is the event's, as the event is sent in the roll
        let origin = self.origin_value(cause);
        let mut roll = match self.rolling.last() {
            Some(Rolling { name, record, .. }) => match record_value(record, &origin) {
                Value::Object(mut fields) => {
                    fields.insert("name".into(), Value::String(name.clone()));
                    fields
                }
                _ => BTreeMap::new(),
            },
            None => BTreeMap::new(),
        };
        roll.insert("roller".into(), roller.map_or(Value::Null, Value::Entity));
        roll.insert("against".into(), against.map_or(Value::Null, Value::Entity));
        Value::Object(BTreeMap::from([
            (
                "target".to_string(),
                roller.map_or(Value::Null, Value::Entity),
            ),
            ("roll".to_string(), Value::Object(roll)),
            (ORIGIN.to_string(), origin),
        ]))
    }

    /// Sends a roll event at once: the rules on it run, in priority order,
    /// then its reactions are offered (see The roll's moment in docs/engine/rolls.md).
    /// With neither, nothing is recorded, so rolls in game systems which do
    /// not use the roll events are recorded as before.
    pub(super) fn roll_event(
        &mut self,
        event: &str,
        roller: Option<EntityId>,
        against: Option<EntityId>,
        cause: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let on = RuleTrigger::On(event.to_string());
        let reactions: Vec<&'g ReactionDef> =
            game.reactions.iter().filter(|x| x.on == event).collect();
        if reactions.is_empty() && !game.rules.iter().any(|r| r.trigger == on) {
            return Ok(());
        }
        if self.rolling.len() > ROLL_DEPTH_LIMIT {
            return Err(Halt::Error(EvalError {
                message: format!(
                    "rolls were made inside the moments of other rolls more than {ROLL_DEPTH_LIMIT} deep, as rules or reactions on the roll events kept rolling"
                ),
                span: None,
            }));
        }
        let shown = match self.rolling.last() {
            Some(Rolling { name, record, .. }) => {
                vec![format!("roll = {name}: {}", record.total)]
            }
            None => Vec::new(),
        };
        let id = self.push(
            &Actor::Engine,
            Some(cause),
            roller,
            EntryKind::Event {
                event: event.to_string(),
                args: shown,
                // Filled in as the run ends, once every pin is known
                origin: None,
            },
        );
        let mut runs = Vec::new();
        for (index, rule) in game.rules.iter().enumerate() {
            if rule.trigger != on {
                continue;
            }
            for (this, instance) in self.selves(rule, roller, false) {
                runs.push((rule.priority, index, this, instance));
            }
        }
        runs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, index, this, instance) in runs {
            let rule = &game.rules[index];
            let Some(mut scope) = self.rule_scope(this, instance) else {
                continue;
            };
            // Read again for each rule, as an earlier one may have changed it.
            scope.set("trigger", self.roll_trigger(roller, against, id));
            let Some(lets) = self.rule_holds(rule, &mut scope)? else {
                continue;
            };
            self.rule_runs(rule, this, &scope, id, lets)?;
        }
        // Read again for each actor, as an earlier reaction may have changed it.
        let occasion = |run: &Self| {
            let roll = run
                .rolling
                .last()
                .map(|r| format!("{}: {}", r.name, r.record.total))
                .unwrap_or_default();
            (run.roll_trigger(roller, against, id), roll)
        };
        self.offer_reactions(reactions, id, occasion, |_, _, _| Ok(false))
    }

    /// Those a reaction is for whom no seat plays, in entity order, if it
    /// says when the rules take it for them (see Reactions for creatures nobody plays in docs/engine/turns.md).
    pub(super) fn unplayed(&self, reaction: &ReactionDef) -> Vec<EntityId> {
        if reaction.unplayed.is_none() {
            return Vec::new();
        }
        let game = self.game;
        let played = crate::commanders::controlled(game, &self.world);
        self.world
            .entities
            .iter()
            .filter(|e| !e.is_instance() && !played.contains(&e.id))
            .filter(|e| game.ability_of(&e.entity_type).is_none())
            .filter(|e| game.is_a(&e.entity_type, &reaction.actor))
            .map(|e| e.id)
            .collect()
    }

    /// The rules take a reaction for an actor nobody plays, with no Prompt,
    /// when its `when`, `require`, costs and `unplayed` hold (see Reactions for creatures nobody plays in docs/engine/turns.md).
    pub(super) fn take_unplayed(
        &mut self,
        reaction: &'g ReactionDef,
        actor: EntityId,
        trigger: Value,
        cause: u64,
    ) -> Result<(), Halt> {
        self.take_by_rules(reaction, actor, trigger, cause, true)
    }

    /// As `take_unplayed`, and for a required reaction to what the GM runs
    /// secretly, where asking its player would say it happened, `unplayed`
    /// not being held to (see Required reactions in docs/dsl/rolls.md).
    fn take_by_rules(
        &mut self,
        reaction: &'g ReactionDef,
        actor: EntityId,
        trigger: Value,
        cause: u64,
        unplayed_only: bool,
    ) -> Result<(), Halt> {
        let game = self.game;
        let scope = Scope::of_self(Some(actor)).with("trigger", trigger);
        {
            if !self.reaction_open(reaction, actor, &scope)? {
                return Ok(());
            }
            let eval = Eval::new(game, &self.world);
            if unplayed_only
                && let Some(unplayed) = &reaction.unplayed
                && !eval.condition(unplayed, &scope)?
            {
                return Ok(());
            }
        }
        let Some(costs) = self.costs_left(&reaction.costs, actor, &scope)? else {
            return Ok(());
        };
        // The rules choose the first options (see A choice in a reaction in docs/engine/rolls.md)
        let eval = Eval::new(game, &self.world);
        let Some(inputs) = Self::prompt_inputs(&eval, reaction, &scope)? else {
            return Ok(());
        };
        let taken = ReactionAnswer {
            yes: true,
            by: Answerer::Rules,
            inputs: rules_choice(&inputs),
        };
        self.react(reaction, actor, scope, costs, taken, cause)
    }

    /// Whether a reaction is open to an actor now: its `when` holds, they
    /// can act, and its requirements hold.
    fn reaction_open(
        &self,
        reaction: &ReactionDef,
        actor: EntityId,
        scope: &Scope,
    ) -> Result<bool, Halt> {
        let eval = Eval::new(self.game, &self.world);
        if let Some(when) = &reaction.when
            && !eval.condition(when, scope)?
        {
            return Ok(false);
        }
        if !reaction.unable && eval.cannot_act(actor)? {
            return Ok(false);
        }
        Ok(first_failing(&eval, &reaction.requires, scope)?.is_none())
    }

    /// Records an answer to a reaction, and if it is yes, pays its costs and
    /// runs it.
    fn react(
        &mut self,
        reaction: &'g ReactionDef,
        actor: EntityId,
        scope: Scope,
        costs: Vec<(String, Value)>,
        ReactionAnswer { yes, by, inputs }: ReactionAnswer,
        cause: u64,
    ) -> Result<(), Halt> {
        let mut scope = with_answer(scope, &inputs);
        let mut inputs = inputs;
        // The ability it is taken with, once its inputs are chosen: its
        // act's `source`, kept with them, as an action's is
        if yes && let Some(source) = &reaction.source {
            let source = Eval::new(self.game, &self.world).eval(source, &scope)?;
            if let Value::Entity(id) = source {
                inputs.insert(SOURCE.to_string(), Input::Entity(id));
            }
            scope.set(SOURCE, source);
        }
        let name = Actor::Reaction(reaction.name.to_string());
        let id = self.push(
            &name,
            Some(cause),
            Some(actor),
            EntryKind::Reaction {
                reaction: reaction.name.clone(),
                yes,
                by,
                inputs,
            },
        );
        if !yes {
            return Ok(());
        }
        self.pay(costs, actor, &name, id, reaction.span)?;
        // One which announces may be stopped as it begins, and then does
        // nothing more (see An action's start in docs/engine/rolls.md)
        if reaction.announces {
            let input = scope.get("input").cloned().unwrap_or(Value::Null);
            if self.announce(Some(actor), input, &name, id)? {
                return Ok(());
            }
        }
        self.run_body(
            &reaction.effects,
            reaction.message.as_ref(),
            &scope,
            &name,
            id,
        )
    }

    /// Asks those a reaction on a turn's event is for, seats then those
    /// nobody plays, with `trigger.target` whose turn it is (see Reactions for creatures nobody plays in docs/engine/turns.md).
    pub(super) fn offer_turn(
        &mut self,
        event: &str,
        target: Option<EntityId>,
        args: &BTreeMap<String, Value>,
        cause: u64,
    ) -> Result<(), Halt> {
        let trigger = self.trigger_of(event, target, args, cause);
        let about = format!(
            "{event} of {}",
            target.map_or(String::new(), |t| self.name_of(t))
        );
        let reactions = self.game.reactions.iter().filter(|r| r.on == event);
        let occasion = |_: &Self| (trigger.clone(), about.clone());
        self.offer_reactions(reactions, cause, occasion, |_, _, _| Ok(false))
    }

    /// Asks each reaction of `reactions` of those it is for, seats in
    /// order, then takes it for those nobody plays. `occasion` gives what
    /// it is in answer to, its trigger and the words which let a rerun tell
    /// it reached the same question (see `offer`), and `unseen` says that an
    /// actor is not to be asked, as they cannot see what happened.
    pub(super) fn offer_reactions(
        &mut self,
        reactions: impl IntoIterator<Item = &'g ReactionDef>,
        cause: u64,
        occasion: impl Fn(&Self) -> (Value, String),
        unseen: impl Fn(&Self, &ReactionDef, EntityId) -> Result<bool, Halt>,
    ) -> Result<(), Halt> {
        let game = self.game;
        // Only player characters are asked, in seat order, then what each
        // commands (see Zones in docs/dsl/maps.md).
        let seats: Vec<(EntityId, String)> = (crate::commanders::controlled(game, &self.world)
            .into_iter())
        .filter_map(|id| self.world.entity(id))
        .map(|e| (e.id, e.entity_type.clone()))
        .collect();
        for reaction in reactions {
            for (seat, entity_type) in &seats {
                if game.is_a(entity_type, &reaction.actor) && !unseen(self, reaction, *seat)? {
                    let (trigger, about) = occasion(self);
                    self.offer(reaction, *seat, trigger, about, cause)?;
                }
            }
            for actor in self.unplayed(reaction) {
                if !unseen(self, reaction, actor)? {
                    let (trigger, _) = occasion(self);
                    self.take_unplayed(reaction, actor, trigger, cause)?;
                }
            }
        }
        Ok(())
    }

    /// Offers a reaction to its actor, if it is available and its costs can
    /// be paid: uses the answer from an earlier run of the tick, or stops
    /// the tick to ask (see How a stopped tick is kept: replay in docs/engine/rolls.md). `about`
    /// says what it is in answer to, so that a rerun can tell it reached the
    /// same question.
    pub(super) fn offer(
        &mut self,
        reaction: &'g ReactionDef,
        actor: EntityId,
        trigger: Value,
        about: String,
        cause: u64,
    ) -> Result<(), Halt> {
        // Nobody is offered a reaction to what the GM runs secretly, as
        // being asked would say it happened (see Secret rolls in docs/engine/visibility.md).
        if self.secret.contains(&cause) {
            // What must be made is made, by the rules, not asked
            if reaction.required {
                return self.take_by_rules(reaction, actor, trigger, cause, false);
            }
            return Ok(());
        }
        let game = self.game;
        let scope = Scope::of_self(Some(actor)).with("trigger", trigger);
        if !self.reaction_open(reaction, actor, &scope)? {
            return Ok(());
        }
        // A cost which cannot be paid makes the reaction unavailable, as an
        // input with too few options does.
        let Some(costs) = self.costs_left(&reaction.costs, actor, &scope)? else {
            return Ok(());
        };
        let eval = Eval::new(game, &self.world);
        let Some(inputs) = Self::prompt_inputs(&eval, reaction, &scope)? else {
            return Ok(());
        };
        let key = PromptKey {
            index: self.replay.prompts,
            reaction: reaction.name.clone(),
            actor,
            roll: about,
        };
        self.replay.prompts += 1;
        let (yes, by, chosen) = match self.replay.answers.get(key.index) {
            Some(a) if a.key == key => {
                // Judged again, against the same options worked out again
                let chosen = if a.yes {
                    judge_answer(&inputs, &a.inputs).map_err(|reason| {
                        Halt::Error(EvalError {
                            message: format!("the tick was run again with its answers, but the choice no longer fits: {reason}"),
                            span: reaction.span,
                        })
                    })?
                } else {
                    Inputs::new()
                };
                (a.yes, a.by, chosen)
            }
            Some(a) => {
                return Err(Halt::Error(EvalError {
                    message: format!(
                        "the tick was run again with its answers, but reached a different question (reaction {} on {}) from the one answered (reaction {} on {}), so it was abandoned",
                        key.reaction, key.roll, a.key.reaction, a.key.roll
                    ),
                    span: reaction.span,
                }));
            }
            None => {
                let question = eval.message(&reaction.label, &scope);
                let errors = eval.take_message_errors();
                return Err(Halt::Prompt(Box::new(Prompt {
                    key,
                    question,
                    inputs,
                    dice: Vec::new(),
                    gm: false,
                    required: reaction.required,
                    errors: errors.iter().map(|e| error_text(game, e)).collect(),
                })));
            }
        };
        let answer = ReactionAnswer {
            yes,
            by,
            inputs: chosen,
        };
        self.react(reaction, actor, scope, costs, answer, cause)
    }

    /// A reaction's inputs, as its Prompt asks them (see A choice in a reaction in docs/engine/rolls.md): each
    /// one's options, named, and how many it chooses, worked out now. None
    /// if one has too few options, so the reaction is not offered.
    pub(super) fn prompt_inputs(
        eval: &Eval<'_>,
        reaction: &ReactionDef,
        scope: &Scope,
    ) -> Result<Option<Vec<PromptInput>>, Halt> {
        let mut out = Vec::new();
        for input in &reaction.inputs {
            let values = super::inputs::raw_options(eval, input, scope)?;
            let (min, max) = super::inputs::bounds(eval, input, scope)?;
            let needs = if !input.several() {
                1
            } else if input.repeat {
                min.min(1)
            } else {
                min
            };
            if values.len() < needs {
                return Ok(None);
            }
            let mut options = Vec::new();
            for v in values {
                let label = match &input.option_label {
                    Some(e) => eval.message(e, &scope.clone().with("each", v.clone())),
                    None => match &v {
                        Value::Entity(id) => vec![Segment::Entity(*id)],
                        other => vec![Segment::Text(eval.value_text(other))],
                    },
                };
                let note = super::inputs::option_note(eval, input, scope, &v);
                let ask = super::inputs::option_ask(eval, input, scope, &v);
                options.push(PromptOption {
                    label,
                    value: v,
                    note,
                    ask,
                });
            }
            out.push(PromptInput {
                name: input.name.clone(),
                label: input.label.as_ref().map(|e| eval.message(e, scope)),
                options,
                several: input.several(),
                count: input.count.is_some().then_some(min),
                min,
                max: (max != usize::MAX).then_some(max),
                repeat: input.repeat,
            });
        }
        Ok(Some(out))
    }

    /// What each cost leaves of its attribute of `actor`, or None if one
    /// cannot be paid.
    pub(super) fn costs_left(
        &self,
        costs: &[(String, Expr)],
        actor: EntityId,
        scope: &Scope,
    ) -> Result<Option<Vec<(String, Value)>>, Halt> {
        let eval = Eval::new(self.game, &self.world);
        let mut left_over = Vec::new();
        for (attr, e) in costs {
            match cost_left(&eval, attr, e, scope, actor)? {
                CostLeft::Paid(left) => left_over.push((attr.clone(), left)),
                CostLeft::Short { .. } => return Ok(None),
            }
        }
        Ok(Some(left_over))
    }

    /// Pays costs worked out by `costs_left`.
    pub(super) fn pay(
        &mut self,
        costs: Vec<(String, Value)>,
        actor: EntityId,
        name: &Actor,
        cause: u64,
        span: Option<Span>,
    ) -> Result<(), Halt> {
        for (attr, left) in costs {
            let error = |e: EvalError| Halt::Error(e.or_at(span));
            let target = self.change_target(actor, &attr).map_err(error)?;
            self.change_attribute(actor, &attr, target, left, name, cause);
            self.rework_bonuses(target.unwrap_or(actor))
                .map_err(error)?;
        }
        Ok(())
    }

    pub(super) fn active_modifiers(
        &self,
        tags: &[String],
        roller: Option<EntityId>,
        target: Option<EntityId>,
        origin: &Value,
    ) -> Result<Vec<(&'g RollModifierDef, EntityId)>, Halt> {
        Ok(active_modifiers(
            self.game,
            &self.world,
            tags,
            roller,
            target,
            origin,
        )?)
    }

    /// Each status whose modifiers count in a roll uses one of its
    /// `charges`, however many of them count, and ends when none are left
    /// (see A status's own roll modifiers and charges in docs/dsl/statuses.md). Working out a chance for a label
    /// spends nothing, as it does not come here.
    fn spend_charges(
        &mut self,
        applied: &[(&RollModifierDef, EntityId)],
        actor: &Actor,
        cause: u64,
    ) -> Result<(), Halt> {
        let mut used = std::collections::BTreeSet::new();
        for (_, holder) in applied {
            let Some(instance) = self.world.instance(*holder) else {
                continue;
            };
            let charged = self
                .game
                .status(&instance.status)
                .is_some_and(|d| d.charges.is_some());
            if charged {
                used.insert(*holder);
            }
        }
        for id in used {
            let left = match self.world.entity(id).and_then(|e| e.stored.get(CHARGES)) {
                Some(Value::Number(n)) => n.to_int().unwrap_or(0),
                _ => 0,
            };
            let target = self
                .world
                .instances
                .iter()
                .find(|l| l.id == id)
                .map(|l| l.target);
            let Some(target) = target else {
                continue;
            };
            let after = (left - 1).max(0);
            self.change_attribute(target, CHARGES, Some(id), Value::whole(after), actor, cause);
            self.rework_bonuses(id).map_err(Halt::Error)?;
            if after == 0 {
                self.finish_instance(id, StatusEnd::Used, actor, cause)?;
            }
        }
        Ok(())
    }

    /// e.g. `roll modifier shiny_shell on Shiny shell`.
    /// What modifiers' `scale` and `at_least` make of a roll's total, after
    /// every addition: each scale in the order they apply, each rounding as
    /// it says, then the highest floor. Each is a part, the difference it
    /// makes, and a step (see A roll scaled in docs/dsl/rolls.md).
    /// A modifier's `maximise`: every die of the roll, those a modifier
    /// added too, counts at its highest face, the face thrown kept beside it
    /// (see A roll's dice maximised in docs/dsl/rolls.md). A die with no number, and one
    /// which compounds, is left as it was. Done once, however many modifiers
    /// say it; the step names each.
    fn maximise_dice(
        &self,
        applied: &[(&RollModifierDef, EntityId)],
        records: &mut [DieRecord],
        steps: &mut Vec<RollStep>,
        natural: &mut Decimal,
        total: &mut Decimal,
    ) -> Result<(), Halt> {
        let by: Vec<String> = applied
            .iter()
            .filter(|(m, _)| matches!(m.effect, ModifierEffect::Maximise))
            .map(|(m, holder)| self.modifier_source(m, *holder))
            .collect();
        let span = applied
            .iter()
            .find(|(m, _)| matches!(m.effect, ModifierEffect::Maximise))
            .and_then(|(m, _)| m.span);
        if by.is_empty() {
            return Ok(());
        }
        let (mut was, mut now) = (Vec::new(), Vec::new());
        let (mut own, mut all) = (0i64, 0i64);
        for d in records
            .iter_mut()
            .filter(|d| d.kept && !d.dropped && !d.no_number && d.parts.is_empty())
        {
            let most = match &d.die {
                Some(name) => self
                    .game
                    .die_numbers(name)
                    .and_then(|faces| faces.into_iter().max()),
                None => Some(i64::from(d.sides)),
            };
            let Some(most) = most.filter(|m| *m > d.face) else {
                continue;
            };
            let gain = most - d.face;
            was.push(d.face);
            now.push(most);
            d.maximised_from = Some(d.face);
            d.face = most;
            let gain = if d.negative { -gain } else { gain };
            all = all.checked_add(gain).ok_or_else(|| halt(TOO_LARGE, span))?;
            if d.source.is_none() {
                own = own.checked_add(gain).ok_or_else(|| halt(TOO_LARGE, span))?;
            }
        }
        let join = |faces: &[i64]| {
            faces
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(" and ")
        };
        let add = |n: Decimal, by: i64| {
            Decimal::from_int(by)
                .and_then(|b| n.checked_add(b))
                .ok_or_else(|| halt(TOO_LARGE, span))
        };
        *natural = add(*natural, own)?;
        *total = add(*total, all)?;
        let detail = if was.is_empty() {
            "every die was already at its highest".to_string()
        } else {
            format!("rolled {}, counted as {}", join(&was), join(&now))
        };
        steps.push(RollStep {
            kind: RollStepKind::Maximised,
            source: by.join(", "),
            detail,
        });
        Ok(())
    }

    fn adjust_roll(
        &mut self,
        applied: &[(&RollModifierDef, EntityId)],
        (roller, target, origin): (Option<EntityId>, Option<EntityId>, &Value),
        parts: &mut Vec<RollPart>,
        steps: &mut Vec<RollStep>,
        total: &mut Decimal,
    ) -> Result<Vec<Adjust>, Halt> {
        let mut adjusts = Vec::new();
        let number =
            |this: &Self, e: &charming_rpg_dsl::expr::Expr, holder: EntityId, what: &str| {
                let at = modifier_scope(&this.world, holder, roller, target, origin);
                match Eval::new(this.game, &this.world).eval(e, &at)? {
                    Value::Number(n) => Ok(n),
                    other => Err(Halt::Error(EvalError::new(
                        e.span,
                        format!("`{what}` is a number, and this is {}", other.type_name()),
                    ))),
                }
            };
        let mut part = |m: &RollModifierDef,
                        holder: EntityId,
                        how: AdjustHow,
                        kind: RollStepKind,
                        detail: &dyn Fn(Decimal, Decimal) -> String,
                        source: String,
                        total: &mut Decimal|
         -> Result<(), Halt> {
            let next = how.apply(*total).ok_or_else(|| halt(TOO_LARGE, m.span))?;
            let by = next
                .checked_sub(*total)
                .ok_or_else(|| halt(TOO_LARGE, m.span))?;
            // Named for what it is, `scale` or `at_least`, with it in words
            // as its dice, e.g. "at least 0", and its holder as its source
            let (name, words) = match &how {
                AdjustHow::Scale { by, round } => (
                    "scale".to_string(),
                    format!("x {by}, rounded {}", round.word()),
                ),
                AdjustHow::Floor { at } => ("at_least".to_string(), format!("at least {at}")),
            };
            adjusts.push(Adjust {
                part: parts.len(),
                how,
            });
            parts.push(RollPart {
                name,
                dice: words,
                total: by,
                tags: parts.first().map(|p| p.tags.clone()).unwrap_or_default(),
                source: Some(holder),
                fixed: by,
                own: false,
            });
            steps.push(RollStep {
                kind,
                source,
                detail: detail(*total, next),
            });
            *total = next;
            Ok(())
        };
        for (m, holder) in applied {
            let Some((by, round)) = &m.scale else {
                continue;
            };
            let by = number(self, by, *holder, "scale")?;
            let source = self.modifier_source(m, *holder);
            let round = *round;
            let words = move |from: Decimal, to: Decimal| {
                format!("{from} x {by}, rounded {}: {to}", round.word())
            };
            let how = AdjustHow::Scale { by, round };
            part(m, *holder, how, RollStepKind::Scaled, &words, source, total)?;
        }
        let mut floor: Option<(Decimal, &RollModifierDef, EntityId)> = None;
        for (m, holder) in applied {
            let Some(at) = &m.at_least else {
                continue;
            };
            let at = number(self, at, *holder, "at_least")?;
            if floor.is_none_or(|(f, _, _)| at > f) {
                floor = Some((at, m, *holder));
            }
        }
        if let Some((at, m, holder)) = floor {
            let source = self.modifier_source(m, holder);
            let words = move |from: Decimal, to: Decimal| format!("{from}, at least {at}: {to}");
            let how = AdjustHow::Floor { at };
            part(m, holder, how, RollStepKind::Floored, &words, source, total)?;
        }
        Ok(adjusts)
    }

    pub(super) fn modifier_source(&self, m: &RollModifierDef, holder: EntityId) -> String {
        format!(
            "roll modifier {} on {}",
            m.name,
            self.modifier_holders
                .get(&holder)
                .cloned()
                .unwrap_or_else(|| Eval::new(self.game, &self.world).name_or_error(holder))
        )
    }
}

/// What a cost leaves of its attribute: paid, with the attribute's new
/// value, or short, with what it needs and has.
pub(super) enum CostLeft {
    Paid(Value),
    Short { needs: Decimal, has: Decimal },
}

/// One cost of an action, reaction or ready block, worked out on `actor`: a
/// number taken from a number attribute, or `{ at = <index>, by = <number> }`
/// taken from one item of a list of numbers, e.g. a spell slot of one level
/// (see Abilities in docs/dsl/abilities.md).
pub(super) fn cost_left(
    eval: &Eval,
    attr: &str,
    e: &Expr,
    scope: &Scope,
    actor: EntityId,
) -> Result<CostLeft, EvalError> {
    let wrong = |what: String| EvalError {
        message: format!(
            "a cost must be a number, or `{{ at = <index>, by = <number> }}` of a list, but {what}"
        ),
        span: e.span,
    };
    let has = eval.attribute(e.span, actor, attr)?;
    match eval.eval(e, scope)? {
        Value::Number(amount) => {
            let had = match has {
                Value::Number(n) => n,
                _ => Decimal::ZERO,
            };
            Ok(match had.checked_sub(amount) {
                Some(left) if left >= Decimal::ZERO => CostLeft::Paid(Value::Number(left)),
                _ => CostLeft::Short {
                    needs: amount,
                    has: had,
                },
            })
        }
        Value::Object(fields) => {
            let (Some(Value::Number(at)), Some(Value::Number(by))) =
                (fields.get("at"), fields.get("by"))
            else {
                return Err(wrong("this has no whole `at` and number `by`".to_string()));
            };
            let Value::List(mut items) = has else {
                return Err(wrong(format!("`{attr}` is not a list")));
            };
            let Some(index) = at
                .to_int()
                .and_then(|i| usize::try_from(i).ok())
                .filter(|i| *i < items.len())
            else {
                return Err(wrong(format!("`{attr}` has no item {at}")));
            };
            let had = match &items[index] {
                Value::Number(n) => *n,
                _ => Decimal::ZERO,
            };
            Ok(match had.checked_sub(*by) {
                Some(left) if left >= Decimal::ZERO => {
                    items[index] = Value::Number(left);
                    CostLeft::Paid(Value::List(items))
                }
                _ => CostLeft::Short {
                    needs: *by,
                    has: had,
                },
            })
        }
        other => Err(wrong(format!("this is {}", other.type_name()))),
    }
}

/// The rules' choice for an actor nobody plays (see A choice in a reaction in docs/engine/rolls.md): the first
/// options, as many as each input needs, at least one where it may choose
/// one.
/// What was answered to a reaction: whether it is taken, who said so, and
/// what they chose.
struct ReactionAnswer {
    yes: bool,
    by: Answerer,
    inputs: Inputs,
}

fn rules_choice(inputs: &[PromptInput]) -> Inputs {
    inputs
        .iter()
        .map(|i| {
            let chosen = if i.several {
                let n = i
                    .count
                    .unwrap_or(i.min.max(1))
                    .min(i.max.unwrap_or(usize::MAX));
                let values: Vec<&Value> = i.options.iter().map(|o| &o.value).collect();
                Input::List(
                    super::inputs::first_options(&values, n, i.repeat)
                        .into_iter()
                        .map(Input::of)
                        .collect(),
                )
            } else {
                Input::of(&i.options[0].value)
            };
            (i.name.clone(), chosen)
        })
        .collect()
}

/// A reaction's scope with what its answer chose, as `input`.
fn with_answer(scope: Scope, chosen: &Inputs) -> Scope {
    if chosen.is_empty() {
        return scope;
    }
    scope.with("input", Value::Object(answer_values(chosen)))
}
