//! What a player chooses for an action: each input's options, what was
//! chosen checked in order, and what a client is told while choosing (see
//! Several inputs in docs/dsl/actions.md).

use std::collections::BTreeMap;

use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{ActionDef, EntitySource, InputDef, SETTING, SOURCE, WITH, Wants};
use serde::{Deserialize, Serialize};

use super::actions::{CHOOSE, Chosen};
use super::preview::with_inputs;
use super::{ActionOption, Game, GameError};
use crate::eval::{Eval, EvalError, Scope};
use crate::previews::Refusable;
use crate::storage::Storage;
use crate::timeline::{Answerer, Message, Segment};
use crate::view::Viewer;
use crate::world::{EntityId, Input, Inputs, Location, Value};

/// What a client is told while choosing an action's inputs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choosing {
    /// The action's label, with what is chosen so far.
    pub label: String,
    /// Why it cannot be taken as it stands, if it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<String>,
    /// The next input to choose, or `None` once every input is chosen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<NextInput>,
}

impl Choosing {
    /// What a player is told while choosing: an error in the game's rules is
    /// not shown with its file and line (see `hide_errors_from_player`).
    pub fn for_player(mut self) -> Self {
        if self
            .unavailable
            .as_deref()
            .is_some_and(|u| u.starts_with(super::ERROR_PREFIX))
        {
            self.unavailable = Some(super::BROKEN_FOR_PLAYERS.to_string());
        }
        self
    }
}

/// An input to choose next.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NextInput {
    pub name: String,
    /// `choose`, or `path`, `point` or `area`, which a client asks for on the
    /// map, as before.
    pub kind: String,
    /// What the player is asked.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<InputOption>,
    /// True for an area which asks a question before it is taken, as
    /// `asks` of an action's wanted input does.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asks: bool,
}

/// One option of an input: its name, and what a client sends back for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InputOption {
    pub label: String,
    pub input: Input,
    /// A few words beside it, from the input's `option_note`, e.g.
    /// "Neutral" (see Several inputs in docs/dsl/actions.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// A question to ask before it is taken, from the input's `option_ask`,
    /// e.g. "Hssik is not your enemy. Attack anyway?" (see Several inputs in
    /// DSL.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
}

/// An option's note, from the input's `option_note` with `each` as the
/// option: none where it says nothing.
pub(super) fn option_note(
    eval: &Eval<'_>,
    input: &InputDef,
    scope: &Scope,
    v: &Value,
) -> Option<Message> {
    worked_out(eval, input.option_note.as_ref()?, scope, v)
}

/// An option's question, from the input's `option_ask`, as its note is: none
/// where it says nothing.
pub(super) fn option_ask(
    eval: &Eval<'_>,
    input: &InputDef,
    scope: &Scope,
    v: &Value,
) -> Option<Message> {
    worked_out(eval, input.option_ask.as_ref()?, scope, v)
}

/// What a template of an option says, `each` being the option: none where it
/// gives `null`, or only blanks.
fn worked_out(eval: &Eval<'_>, e: &Expr, scope: &Scope, v: &Value) -> Option<Message> {
    let scope = scope.clone().with("each", v.clone());
    if matches!(eval.eval(e, &scope), Ok(Value::Null)) {
        return None;
    }
    let note = eval.message(e, &scope);
    let blank = note
        .iter()
        .all(|s| matches!(s, Segment::Text(t) if t.trim().is_empty()));
    (!blank).then_some(note)
}

/// The inputs given, worked out in order: for the tick, and the Timeline.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Judged {
    pub(super) values: BTreeMap<String, Value>,
    pub(super) recorded: Inputs,
    /// The first input not given, while choosing.
    pub(super) next: Option<usize>,
}

/// What the rules choose for an input choosing several: the first `wanted`
/// options, and where there are too few and it may repeat, the first one
/// again, as often as wanted. The same for a reaction (see A choice in a reaction in docs/engine/rolls.md) and an
/// ask (see Asks in docs/dsl/asks.md).
pub(super) fn first_options<T: Clone>(options: &[T], wanted: usize, repeat: bool) -> Vec<T> {
    match options.first() {
        Some(first) if repeat && options.len() < wanted => {
            std::iter::repeat_n(first.clone(), wanted).collect()
        }
        _ => options.iter().take(wanted).cloned().collect(),
    }
}

/// An input's options, as worked out now, before Visibility. Entities from
/// `options` or a `select`, or values from `options`.
pub(super) fn raw_options(
    eval: &Eval,
    input: &InputDef,
    scope: &Scope,
) -> Result<Vec<Value>, EvalError> {
    Ok(match &input.source {
        None => Vec::new(),
        Some(source @ EntitySource::Select(_)) => eval
            .source(source, scope)?
            .into_iter()
            .map(Value::Entity)
            .collect(),
        Some(EntitySource::Items(e)) => match eval.eval(e, scope)? {
            Value::Null => Vec::new(),
            Value::List(items) => items.into_iter().filter(|v| *v != Value::Null).collect(),
            single => vec![single],
        },
    })
}

/// How many an input chooses: at least, and at most. One, unless it says.
pub(super) fn bounds(
    eval: &Eval,
    input: &InputDef,
    scope: &Scope,
) -> Result<(usize, usize), EvalError> {
    let whole = |e: &charming_rpg_dsl::expr::Expr| -> Result<usize, EvalError> {
        match eval.eval(e, scope)? {
            Value::Number(n) => n
                .to_int()
                .and_then(|n| usize::try_from(n).ok())
                .ok_or_else(|| {
                    EvalError::new(
                        e.span,
                        format!(
                            "how many an input chooses must be a whole number, 0 or more, not {n}"
                        ),
                    )
                }),
            other => Err(EvalError::new(
                e.span,
                format!(
                    "how many an input chooses must be a number, but is {}",
                    other.type_name()
                ),
            )),
        }
    };
    if let Some(c) = &input.count {
        let c = whole(c)?;
        return Ok((c, c));
    }
    let max = input.max.as_ref().map(whole).transpose()?;
    let min = input.min.as_ref().map(whole).transpose()?.unwrap_or(1);
    Ok((
        min,
        max.unwrap_or(if input.several() { usize::MAX } else { 1 }),
    ))
}

/// Whether what was given for an input is among its options, and as many as
/// it chooses. A list is put in the order of the options, so the same choice
/// is always the same input.
pub(super) fn judge_choice(
    eval: &Eval,
    input: &InputDef,
    scope: &Scope,
    options: &[Value],
    given: &Input,
) -> Refusable<Value> {
    let name = &input.name;
    let place = |v: &Value| options.iter().position(|o| o == v);
    if !input.several() {
        return Ok(match given.value() {
            Some(v) if place(&v).is_some() => Ok(v),
            _ => Err(format!("That cannot be chosen for {name}.")),
        });
    }
    let Input::List(items) = given else {
        return Ok(Err(format!("Choose a list for {name}.")));
    };
    let Some(values) = items.iter().map(Input::value).collect::<Option<Vec<_>>>() else {
        return Ok(Err(format!("That cannot be chosen for {name}.")));
    };
    let mut placed = Vec::new();
    for v in values {
        match place(&v) {
            Some(i) => placed.push((i, v)),
            None => return Ok(Err(format!("That cannot be chosen for {name}."))),
        }
    }
    let (min, max) = bounds(eval, input, scope)?;
    let n = placed.len();
    if input.count.is_some() && n != min {
        return Ok(Err(format!("Choose {min} for {name}, not {n}.")));
    }
    if n < min {
        return Ok(Err(format!("Choose at least {min} for {name}, not {n}.")));
    }
    if n > max {
        return Ok(Err(format!("Choose at most {max} for {name}, not {n}.")));
    }
    placed.sort_by_key(|(i, _)| *i);
    if !input.repeat && placed.windows(2).any(|w| w[0].0 == w[1].0) {
        return Ok(Err(format!("Each can be chosen only once for {name}.")));
    }
    Ok(Ok(Value::List(
        placed.into_iter().map(|(_, v)| v).collect(),
    )))
}

/// Whether an option on offer was listed with these inputs: the same
/// listing input and ability, and with nothing more if it wants nothing.
pub(super) fn listed_with(option: &ActionOption, inputs: &Inputs) -> bool {
    option.inputs.iter().all(|(k, v)| inputs.get(k) == Some(v))
        && (!option.wants.is_empty() || inputs.len() == option.inputs.len())
}

/// Whose inputs are judged, what they gave, who gave it, and whether to
/// stop at the first not given.
pub(super) struct Judging<'a> {
    pub(super) player: EntityId,
    pub(super) given: &'a Inputs,
    pub(super) by: Answerer,
    pub(super) partial: bool,
}

impl<S: Storage> Game<S> {
    /// An input's options, of what the character can see.
    pub(super) fn input_options(
        &self,
        input: &InputDef,
        scope: &Scope,
        player: EntityId,
    ) -> Result<Vec<Value>, EvalError> {
        let looking = Viewer::player(Some(player));
        let options = raw_options(&self.eval(), input, scope)?;
        Ok(options
            .into_iter()
            .filter(|v| match v {
                Value::Entity(id) => self.can_see(*id, looking),
                _ => true,
            })
            .collect())
    }

    /// Whether an input may be left empty: it chooses a list, with `min`
    /// 0 (see Several inputs in docs/dsl/actions.md).
    pub(super) fn may_be_empty(&self, input: &InputDef, scope: &Scope) -> Result<bool, EvalError> {
        if input.wants.is_some() || input.count.is_some() || input.min.is_none() {
            return Ok(false);
        }
        Ok(bounds(&self.eval(), input, scope)?.0 == 0)
    }

    /// The inputs given, worked out in order, each against its options as
    /// worked out with those before it. With `partial`, it stops at the first
    /// not given, and says which.
    pub(super) fn judge_inputs(
        &self,
        action: &ActionDef,
        player: EntityId,
        given: &Inputs,
        by: Answerer,
        partial: bool,
    ) -> Refusable<Judged> {
        if let Some(extra) = given
            .keys()
            .find(|k| *k != SOURCE && *k != WITH && action.input(k).is_none())
        {
            return Ok(Err(format!("That action has no input `{extra}`.")));
        }
        let mut values = BTreeMap::new();
        let mut recorded = BTreeMap::new();
        if let Some(source) = given.get(SOURCE) {
            values.extend(source.value().map(|v| (SOURCE.to_string(), v)));
            recorded.insert(SOURCE.to_string(), source.clone());
        }
        // The modifiers it is taken with, and its settings as they change
        // them, worked out before every input (see Action modifiers in docs/dsl/actions.md)
        if let Some(with) = given.get(WITH) {
            values.extend(with.value().map(|v| (WITH.to_string(), v)));
            recorded.insert(WITH.to_string(), with.clone());
        }
        if let Some(settings) = self.settings_of(action, player, values.get(SOURCE))? {
            values.insert(SETTING.to_string(), settings);
        }
        let base = Scope::of_self(Some(player));
        let start = Judged {
            values,
            recorded,
            next: None,
        };
        let judging = Judging {
            player,
            given,
            by,
            partial,
        };
        self.judge_each(&action.inputs, &base, start, &judging)
    }

    /// Works out `inputs` in order, from what is in `start`, each against
    /// its options with those before it and `base`, as `judge_inputs` does
    /// for an action, and an answer does for an ask (see Asks in docs/dsl/asks.md).
    pub(super) fn judge_each(
        &self,
        inputs: &[InputDef],
        base: &Scope,
        start: Judged,
        judging: &Judging,
    ) -> Refusable<Judged> {
        let Judging {
            player,
            given,
            by,
            partial,
        } = *judging;
        let eval = self.eval();
        let Judged {
            mut values,
            mut recorded,
            ..
        } = start;
        let mut next = None;
        for (i, input) in inputs.iter().enumerate() {
            let scope = with_inputs(base.clone(), &values);
            let Some(chosen) = given.get(&input.name) else {
                // One which may be left empty is empty, and asked for only
                // with something to choose
                if self.may_be_empty(input, &scope)? {
                    if partial && !self.input_options(input, &scope, player)?.is_empty() {
                        next = Some(i);
                        break;
                    }
                    values.insert(input.name.clone(), Value::List(Vec::new()));
                    recorded.insert(input.name.clone(), Input::List(Vec::new()));
                    continue;
                }
                if partial {
                    next = Some(i);
                    break;
                }
                return Ok(Err(match &input.wants {
                    Some(wanted) => format!("This action needs a {}.", wanted.kind()),
                    None => format!("Choose {} first.", input.name),
                }));
            };
            let (value, record) = if input.wants.is_some() {
                match self.resolve_map_input(input, player, Some(chosen), by, &values)? {
                    Ok(done) => done,
                    Err(why) => return Ok(Err(why)),
                }
            } else {
                let options = self.input_options(input, &scope, player)?;
                match judge_choice(&eval, input, &scope, &options, chosen)? {
                    Ok(v) => {
                        let record = Input::of(&v);
                        (v, record)
                    }
                    Err(why) => {
                        let gone = Inputs::from([(input.name.clone(), chosen.clone())]);
                        return Ok(Err(self
                            .had_by_another(player, &gone, given)
                            .unwrap_or(why)));
                    }
                }
            };
            values.insert(input.name.clone(), value);
            recorded.insert(input.name.clone(), record);
        }
        Ok(Ok(Judged {
            values,
            recorded,
            next,
        }))
    }

    /// Who has what `looked` names, where another player's character took it
    /// first, as of two who reach for one ring: "Nettle has Silver ring now,
    /// so it cannot be chosen." Only what `player` can see is said, and
    /// nothing where `given` names the one who has it, as a theft does.
    pub(super) fn had_by_another(
        &self,
        player: EntityId,
        looked: &Inputs,
        given: &Inputs,
    ) -> Option<String> {
        let looking = Viewer::player(Some(player));
        let entities = |inputs: &Inputs| -> Vec<EntityId> {
            let of = |i: &Input| match i.value() {
                Some(Value::Entity(id)) => vec![id],
                Some(Value::List(items)) => items
                    .iter()
                    .filter_map(|v| match v {
                        Value::Entity(id) => Some(*id),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            inputs
                .iter()
                .filter(|(name, _)| *name != SOURCE && *name != WITH)
                .flat_map(|(_, i)| of(i))
                .collect()
        };
        let played = self.world.played();
        let named = entities(given);
        entities(looked).into_iter().find_map(|thing| {
            let mut at = thing;
            let holder = loop {
                // In a pack within a pack, whoever carries it all
                let Location::Held { parent, .. } = self.world.entity(at)?.location.as_ref()?
                else {
                    return None;
                };
                at = *parent;
                if played.contains(&at) {
                    break at;
                }
            };
            let told = holder != player
                && !named.contains(&holder)
                && self.can_see(thing, looking)
                && self.can_see(holder, looking);
            told.then(|| {
                format!(
                    "{} has {} now, so it cannot be chosen.",
                    self.name(holder),
                    self.name(thing)
                )
            })
        })
    }

    /// What a client is told while choosing an action's inputs: its label
    /// and reason as they stand, and the next input with its options. It
    /// changes nothing.
    pub fn choosing(
        &self,
        character: EntityId,
        action: &str,
        inputs: &Inputs,
        by: Answerer,
    ) -> Result<Choosing, GameError> {
        let not_available = |label: &str, why: String| Choosing {
            label: label.to_string(),
            unavailable: Some(why),
            next: None,
        };
        let with = super::actions::with_of(inputs);
        let option = self
            .options_changed(character, &with)
            .into_iter()
            .find(|o| o.action == action && listed_with(o, inputs));
        let def = super::actions::as_taken(&self.game, action, &with);
        let (Some(option), Some(def)) = (option, def) else {
            let gone = self.had_by_another(character, inputs, inputs);
            return Ok(not_available(
                action,
                gone.unwrap_or_else(|| "That action is not available.".into()),
            ));
        };
        let judged = match self.judge_inputs(def, character, inputs, by, true) {
            Ok(Ok(judged)) => judged,
            Ok(Err(why)) => return Ok(not_available(&option.label, why)),
            Err(e) => {
                let why = format!("Error: {}", self.error_text(&e));
                return Ok(not_available(&option.label, why));
            }
        };
        let base = Scope::of_self(Some(character));
        let chosen = Chosen {
            inputs,
            values: &judged.values,
            wants: BTreeMap::new(),
        };
        let now = self
            .option_with(def, character, &base, chosen)
            .unwrap_or_else(|e| self.broken_option(action, inputs.clone(), action, &e));
        let next = judged
            .next
            .map(|i| self.next_input(&def.inputs[i], character, &judged.values))
            .transpose();
        Ok(match next {
            Ok(next) => Choosing {
                label: now.label,
                unavailable: now.unavailable,
                next,
            },
            Err(e) => not_available(&now.label, format!("Error: {}", self.error_text(&e))),
        })
    }

    fn next_input(
        &self,
        input: &InputDef,
        character: EntityId,
        values: &BTreeMap<String, Value>,
    ) -> Result<NextInput, EvalError> {
        let base = Scope::of_self(Some(character));
        self.next_input_in(input, &base, character, values)
    }

    /// The next input to choose, with its options as `character` sees
    /// them, from `base` and the inputs chosen before it.
    pub(super) fn next_input_in(
        &self,
        input: &InputDef,
        base: &Scope,
        character: EntityId,
        values: &BTreeMap<String, Value>,
    ) -> Result<NextInput, EvalError> {
        let eval = self.eval();
        let looking = Viewer::player(Some(character));
        let scope = with_inputs(base.clone(), values);
        let label = match &input.label {
            Some(e) => self.render_for(&eval.message(e, &scope), looking),
            None => input.name.clone(),
        };
        let kind = input.wants.as_ref().map_or(CHOOSE, Wants::kind).to_string();
        let mut next = NextInput {
            name: input.name.clone(),
            kind,
            label,
            count: None,
            min: None,
            max: None,
            repeat: input.repeat,
            options: Vec::new(),
            asks: matches!(&input.wants, Some(Wants::Area(a)) if a.ask.is_some()),
        };
        if input.wants.is_some() {
            return Ok(next);
        }
        let options = self.input_options(input, &scope, character)?;
        for v in options {
            let label = match &input.option_label {
                Some(e) => {
                    let each = scope.clone().with("each", v.clone());
                    self.render_for(&eval.message(e, &each), looking)
                }
                None => self.option_text(&v, looking),
            };
            let note = option_note(&eval, input, &scope, &v).map(|m| self.render_for(&m, looking));
            let ask = option_ask(&eval, input, &scope, &v).map(|m| self.render_for(&m, looking));
            next.options.push(InputOption {
                label,
                input: Input::of(&v),
                note,
                ask,
            });
        }
        if input.several() {
            let (min, max) = bounds(&eval, input, &scope)?;
            if input.count.is_some() {
                next.count = Some(min);
            } else {
                next.min = Some(min);
                next.max = (max != usize::MAX).then_some(max);
            }
        }
        Ok(next)
    }

    /// An option as a player reads it: an entity by its name, as they may
    /// see it, and a value as text.
    fn option_text(&self, v: &Value, looking: Viewer) -> String {
        match v {
            Value::Entity(id) => self.render_for(&vec![Segment::Entity(*id)], looking),
            other => self.eval().value_text(other),
        }
    }
}
