//! What can be done: the actions on offer, and submitting one. The commands
//! of turns, of edits and of restarting are beside their ticks, in `turns.rs`,
//! `edits.rs` and `setup.rs`.

use crate::actor::Actor;
use std::collections::{BTreeMap, BTreeSet};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{
    ActionDef, ActionModifierDef, END_SUSTAIN, EffectKind, EntitySource, GameDefinition, GmMode,
    InputDef, SETTING, SOURCE, TurnMode, WITH, Wants, reads_pending,
};

use super::inputs::listed_with;
use super::preview::{preview_calls, roll_previews, with_inputs};
use super::{
    ActionCost, ActionOption, BROKEN_FOR_PLAYERS, ERROR_PREFIX, Game, GameError, Outcome,
    WantedInput,
};
use crate::eval::{EvalError, Ref, Scope};
use crate::reading::Reading;
use crate::storage::Storage;
use crate::timeline::{Answerer, Entry, EntryKind, Message, Segment};
use crate::view::Viewer;
use crate::world::{EntityId, Input, Inputs, TickStart, TurnCommand, Value, input_values};

/// Everything standing on any map.
pub(super) fn everything_standing(world: &crate::world::World) -> Vec<crate::world::EntityId> {
    let standing = world.things();
    standing
        .filter(|e| e.location.as_ref().is_some_and(|l| l.placement().is_some()))
        .map(|e| e.id)
        .collect()
}

/// The inputs not chosen yet, and the `let` values reading them, so what
/// reads them waits (see Several inputs in docs/dsl/actions.md).
pub(super) struct Waiting {
    pub(super) pending: BTreeSet<String>,
    pub(super) lets: BTreeSet<String>,
}

impl Waiting {
    pub(super) fn of(action: &ActionDef, values: &BTreeMap<String, Value>) -> Waiting {
        let pending: BTreeSet<String> = action
            .inputs
            .iter()
            .filter(|i| !values.contains_key(&i.name))
            .map(|i| i.name.clone())
            .collect();
        let lets = action.lets_waiting(&pending);
        Waiting { pending, lets }
    }

    pub(super) fn waits(&self, e: &Expr) -> bool {
        !self.pending.is_empty() && reads_pending(e, &self.pending, &self.lets)
    }

    /// Whether an input's options wait, or any of `bounds`, its limits.
    fn waits_for_options(&self, input: &InputDef, bounds: &[&Option<Expr>]) -> bool {
        let source = match &input.source {
            Some(EntitySource::Items(e)) => vec![e],
            Some(EntitySource::Select(s)) => s.exprs(),
            None => Vec::new(),
        };
        bounds
            .iter()
            .filter_map(|e| e.as_ref())
            .chain(source)
            .any(|e| self.waits(e))
    }
}

/// The kind of a wanted input chosen from options (see Several inputs in docs/dsl/actions.md).
pub const CHOOSE: &str = "choose";

/// The modifiers an action is taken with, by name, from its inputs (see
/// Action modifiers in docs/dsl/actions.md).
pub(crate) fn with_of(inputs: &Inputs) -> Vec<String> {
    match inputs.get(WITH) {
        Some(Input::List(items)) => items
            .iter()
            .filter_map(|i| match i.value() {
                Some(Value::String(s)) => Some(s),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The same, from the values an action is run with.
pub(crate) fn with_in(values: &BTreeMap<String, Value>) -> Vec<String> {
    match values.get(WITH) {
        Some(Value::List(items)) => items
            .iter()
            .filter_map(|v| match v {
                Value::String(s) => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// `with` as an input, each modifier by name.
fn with_input(with: &[String]) -> Input {
    Input::List(
        with.iter()
            .map(|w| Input::of(&Value::String(w.clone())))
            .collect(),
    )
}

/// An action as it is taken: as its modifiers change it, or as written.
/// `None` for one which does not exist, or which they cannot change.
pub(crate) fn as_taken<'g>(
    game: &'g GameDefinition,
    name: &str,
    with: &[String],
) -> Option<&'g ActionDef> {
    if with.is_empty() {
        return game.action(name);
    }
    game.changed_action(name, with)
}

/// An action's settings, worked out in `scope`, which has `self` and
/// `source`: every setting the game names, `null` where the action has none
/// (see Settings in docs/dsl/actions.md). `None` for an action with no settings.
pub(crate) fn settings_value(
    eval: &crate::eval::Eval,
    action: &ActionDef,
    scope: &Scope,
) -> Result<Option<Value>, EvalError> {
    let Some(settings) = &action.settings else {
        return Ok(None);
    };
    let mut values: BTreeMap<String, Value> = eval
        .game
        .setting_names()
        .into_iter()
        .map(|n| (n.to_string(), Value::Null))
        .collect();
    for (name, e) in settings {
        values.insert(name.clone(), eval.eval(e, scope)?);
    }
    Ok(Some(Value::Object(values)))
}

/// What a list of actions offers to change them (see Action modifiers in
/// DSL.md).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModifierOption {
    pub name: String,
    pub label: String,
    /// Those of a group are one choice.
    pub group: String,
}

/// What an action is being taken or listed with.
pub(super) struct Chosen<'a> {
    pub(super) inputs: &'a Inputs,
    pub(super) values: &'a BTreeMap<String, Value>,
    pub(super) wants: BTreeMap<String, WantedInput>,
}

/// What the module needs to preview each action for one mover, worked out
/// once for an action however many options and inputs it has.
struct PlansAsked<'g, S: Storage> {
    game: &'g Game<S>,
    mover: EntityId,
    viewer: Viewer,
    found: BTreeMap<String, Option<crate::previews::Plan>>,
}

impl<'g, S: Storage> PlansAsked<'g, S> {
    fn new(game: &'g Game<S>, mover: EntityId, viewer: Viewer) -> Self {
        PlansAsked {
            game,
            mover,
            viewer,
            found: BTreeMap::new(),
        }
    }

    fn of(&mut self, action: &str) -> Option<crate::previews::Plan> {
        let (game, mover, viewer) = (self.game, self.mover, self.viewer);
        self.found
            .entry(action.to_string())
            .or_insert_with(|| game.preview_plan(mover, action, viewer))
            .clone()
    }
}

impl<S: Storage> Game<S> {
    /// The player character's actions, in their defined order (see Action
    /// availability in docs/dsl/language-rules.md).
    pub fn actions(&self) -> Vec<ActionOption> {
        self.player()
            .map_or_else(Vec::new, |player| self.actions_for(player))
    }
    /// A character's actions, in their defined order, as a client is told
    /// of them: those wanting a point, path or area say how to preview it.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "actions", skip_all)
    )]
    pub fn actions_for(&self, player: EntityId) -> Vec<ActionOption> {
        self.kept_page(
            "actions",
            || format!("actions {player:?}"),
            || self.build_actions(player),
        )
    }

    fn build_actions(&self, player: EntityId) -> Vec<ActionOption> {
        let viewer = Viewer::player(Some(player));
        let mut options = self.options_told(player, viewer);
        let mut plans = PlansAsked::new(self, player, viewer);
        for option in &mut options {
            for wanted in option.wants.values_mut() {
                wanted.plan = plans.of(&option.action);
                wanted.server = wanted.plan.is_none();
            }
        }
        options
    }
    /// A character's actions as the modifiers `with` change them, as a
    /// client is told of them: only those they fit (see Action modifiers in
    /// DSL.md). With none, `actions_for`.
    pub fn actions_changed(&self, player: EntityId, with: &[String]) -> Vec<ActionOption> {
        let with = self.game.in_order(with);
        let viewer = Viewer::player(Some(player));
        let mut options = self.options_changed(player, &with);
        let mut plans = PlansAsked::new(self, player, viewer);
        for option in &mut options {
            for wanted in option.wants.values_mut() {
                wanted.plan = plans.of(&option.action);
                wanted.server = wanted.plan.is_none() || !with.is_empty();
            }
        }
        options
    }
    /// What a seat playing `player` may do: its own actions, then those of
    /// each entity it commands, each with its `actor` and labelled with
    /// who takes it, e.g. "Steed: Hooves on Goblin" (see Commanded entities
    /// in docs/dsl/maps.md).
    pub fn seat_actions(&self, player: EntityId) -> Vec<ActionOption> {
        let mut out = self.actions_for(player);
        for actor in self.commanding(player) {
            let name = self.name(actor);
            for mut option in self.actions_for(actor) {
                option.actor = Some(actor);
                option.label = format!("{name}: {}", option.label);
                out.push(option);
            }
        }
        self.mark_same_choices(&mut out, player);
        out
    }
    /// What a player is told of an error in the game's own rules, in the
    /// list of actions: the error's text names a file and a line, which only
    /// the GM is shown (see Errors in actions in docs/engine/worlds.md).
    pub fn hide_errors_from_player(&self, options: &mut [ActionOption]) {
        for option in options {
            if option
                .unavailable
                .as_deref()
                .is_some_and(|u| u.starts_with(ERROR_PREFIX))
            {
                option.unavailable = Some(BROKEN_FOR_PLAYERS.to_string());
                option.reason = Some(vec![Segment::Text(BROKEN_FOR_PLAYERS.to_string())]);
            }
        }
    }
    /// What the list a player is shown says of acting out of turn, so what is
    /// offered is what is accepted (see Out of turn in docs/engine/turns.md): with
    /// someone else's turn up, every action but stopping a sustained use is
    /// refused, so each is listed unavailable, with whose turn it is, unless
    /// a GM who answers by hand is asked to allow it, when it is listed live
    /// with that said beside it. `player` is the seat's own character. Not for
    /// the GM, who can act at any time.
    pub fn mark_out_of_turn(&self, options: &mut [ActionOption], player: EntityId) {
        let manual = super::turns::gm_mode(&self.game, &self.world) == GmMode::Manual;
        let looking = Viewer::player(Some(player));
        let mut told: BTreeMap<EntityId, Option<Message>> = BTreeMap::new();
        for option in options.iter_mut() {
            if option.action == END_SUSTAIN || option.unavailable.is_some() {
                continue;
            }
            let who = option.actor.unwrap_or(player);
            let why = told
                .entry(who)
                .or_insert_with(|| self.out_of_turn(Some(who), Answerer::Player));
            let Some(why) = why.clone() else {
                continue;
            };
            if manual {
                option.note.get_or_insert_with(|| {
                    "Not your turn: the GM is asked to allow it".to_string()
                });
            } else {
                option.unavailable = Some(self.render_for(&why, looking));
                option.reason = Some(why);
            }
        }
    }
    /// Gives each option which is the same choice as an earlier one where
    /// that one is in the list. Two are the same choice when they differ only
    /// in things the actor holds which nothing tells apart, e.g. a card held
    /// twice. Things which are not the actor's own, such as two goblins, are
    /// never the same choice, however alike (see Actions which are the same
    /// choice in docs/engine/worlds.md).
    fn mark_same_choices(&self, options: &mut [ActionOption], player: EntityId) {
        for i in 0..options.len() {
            let (earlier, rest) = options.split_at_mut(i);
            let option = &mut rest[0];
            option.same_as = earlier
                .iter()
                .position(|o| o.same_as.is_none() && self.same_choice(o, option, player));
        }
    }
    fn same_choice(&self, a: &ActionOption, b: &ActionOption, player: EntityId) -> bool {
        let actor = a.actor.unwrap_or(player);
        a.action == b.action
            && a.actor == b.actor
            && a.label == b.label
            && a.unavailable == b.unavailable
            && a.wants == b.wants
            && a.inputs.len() == b.inputs.len()
            && a.inputs
                .iter()
                .all(|(name, x)| match (x, b.inputs.get(name)) {
                    (Input::Entity(x), Some(Input::Entity(y))) => {
                        x == y || self.held_alike(*x, *y, actor)
                    }
                    (x, y) => Some(x) == y,
                })
    }
    /// Whether two things `actor` holds are alike in every way: in the same
    /// place, made from one definition, with the same values and name, and
    /// with no status on them and nothing in them.
    fn held_alike(&self, x: EntityId, y: EntityId, actor: EntityId) -> bool {
        let world = &self.world;
        let (Some(a), Some(b)) = (world.entity(x), world.entity(y)) else {
            return false;
        };
        let bare = |id: EntityId| {
            id != actor
                && world.is_inside(id, actor)
                && world.contents(id).next().is_none()
                && self.eval().instances(id).is_empty()
        };
        a.definition.is_some()
            && a.definition == b.definition
            && a.entity_type == b.entity_type
            && a.location == b.location
            && a.stored == b.stored
            && a.name == b.name
            && a.description == b.description
            && a.number.is_none()
            && b.number.is_none()
            && bare(x)
            && bare(y)
    }
    /// The entities what a seat plays commands, directly or through
    /// others, in entity order.
    pub fn commanding(&self, player: EntityId) -> Vec<EntityId> {
        self.reading().commanding(player)
    }
    /// Whether the seat playing `player` may act for `actor`: itself, or
    /// what it commands.
    pub fn may_act_for(&self, player: EntityId, actor: EntityId) -> bool {
        self.reading().may_act_for(player, actor)
    }
    /// A character's actions, as `viewer` is told of them. They read the
    /// world as it is, as every expression does, so an action is listed as it
    /// would be taken (see Conditions read the world as it is in docs/engine/visibility.md).
    /// Its inputs offer only what the character can see.
    pub(super) fn options_told(&self, player: EntityId, viewer: Viewer) -> Vec<ActionOption> {
        if viewer.watching {
            return Vec::new();
        }
        self.options_for(player)
    }
    /// A character's actions as the modifiers `with` change them: only
    /// those they fit, each with `with` in its inputs. With none, every
    /// action as written (see Action modifiers in docs/dsl/actions.md).
    pub(super) fn options_changed(&self, player: EntityId, with: &[String]) -> Vec<ActionOption> {
        if with.is_empty() {
            return self.options_for(player);
        }
        if self.world.ended.is_some() {
            return Vec::new();
        }
        let usable = with.iter().all(|name| {
            self.game
                .action_modifier(name)
                .is_some_and(|m| self.modifier_is_for(player, m))
        });
        if !usable {
            return Vec::new();
        }
        let eval = self.eval();
        let mut out = Vec::new();
        for action in self.game.actions.iter().filter(|a| a.settings.is_some()) {
            if !eval.can_take(player, action) {
                continue;
            }
            let Some(changed) = self.game.changed_action(&action.name, with) else {
                continue;
            };
            let mut options = Vec::new();
            self.options_of(changed, player, &mut options);
            for mut option in options {
                option.inputs.insert(WITH.to_string(), with_input(with));
                out.push(option);
            }
        }
        out
    }
    /// Whether a modifier is one `player` could use: of its `actor`'s type,
    /// with an ability of its `ability`, if it names one.
    fn modifier_is_for(&self, player: EntityId, m: &ActionModifierDef) -> bool {
        let of_type = self
            .world
            .entity(player)
            .is_some_and(|e| self.game.is_a(&e.entity_type, &m.actor));
        let holds = m
            .ability
            .as_ref()
            .is_none_or(|a| self.world.abilities_of(player).any(|k| k.ability == *a));
        of_type && holds
    }
    /// The modifiers `player` can choose now: each which changes at least
    /// one of its actions (see Action modifiers in docs/dsl/actions.md).
    pub fn modifiers_for(&self, player: EntityId) -> Vec<ModifierOption> {
        let mut out = Vec::new();
        for m in &self.game.action_modifiers {
            if !self.modifier_is_for(player, m) {
                continue;
            }
            let with = [m.name.clone()];
            if self.options_changed(player, &with).is_empty() {
                continue;
            }
            let scope = Scope::of_self(Some(player));
            let label = self
                .eval()
                .text(&m.label, &scope)
                .unwrap_or_else(|_| m.name.clone());
            out.push(ModifierOption {
                name: m.name.clone(),
                label,
                group: m.group().to_string(),
            });
        }
        out
    }
    /// An action's settings, worked out from `self` and `source`, as one
    /// value read as `setting`: every setting the game names, `null` where
    /// the action has none (see Settings in docs/dsl/actions.md). `None` for an action
    /// with no settings.
    pub(super) fn settings_of(
        &self,
        action: &ActionDef,
        player: EntityId,
        source: Option<&Value>,
    ) -> Result<Option<Value>, EvalError> {
        let mut scope = Scope::of_self(Some(player));
        if let Some(source) = source {
            scope.set(SOURCE, source.clone());
        }
        settings_value(&self.eval(), action, &scope)
    }
    /// A character's actions, in their defined order.
    pub(super) fn options_for(&self, player: EntityId) -> Vec<ActionOption> {
        self.options_named(player, None)
    }
    /// A character's actions, in their defined order, or only those of the
    /// action `only` names, as taking one asks for no more.
    fn options_named(&self, player: EntityId, only: Option<&str>) -> Vec<ActionOption> {
        // Once the scenario has ended, only what says `after_end` (see
        // Endings in docs/dsl/scenarios.md)
        let ended = self.world.ended.is_some();
        // Between sessions, only downtime (see Sessions in docs/engine/seats.md)
        let between = self.world.between_sessions();
        let eval = self.eval();
        let mut out = Vec::new();
        // A seat set aside takes nothing until it is back (see A seat set
        // aside in docs/engine/seats.md)
        if self.world.aside(player) {
            return out;
        }
        let named = self
            .game
            .actions
            .iter()
            .filter(|a| only.is_none_or(|name| a.name == name));
        for action in named {
            if (!ended || action.after_end)
                && (!between || action.downtime)
                && eval.can_take(player, action)
            {
                self.options_of(action, player, &mut out);
            }
        }
        if !ended && only.is_none_or(|name| name == END_SUSTAIN) {
            out.extend(self.stop_options(player));
        }
        out
    }
    /// One action's options: one for each choice of its input, and with
    /// `ability`, for each ready ability it is for first (see Abilities in
    /// DSL.md). What cannot be worked out is offered as broken, not hidden.
    fn options_of(&self, action: &ActionDef, player: EntityId, out: &mut Vec<ActionOption>) {
        let Some(ability) = &action.ability else {
            self.options_with(action, player, None, out);
            return;
        };
        if !crate::eval::ABILITIES {
            return;
        }
        let game = &self.game;
        let matching = self.world.abilities_of(player).filter(|k| {
            k.ready
                && (k.ability == *ability
                    || self
                        .world
                        .entity(k.id)
                        .is_some_and(|e| game.is_a(&e.entity_type, ability)))
        });
        let ids: Vec<EntityId> = matching.map(|k| k.id).collect();
        for id in ids {
            self.options_with(action, player, Some(id), out);
        }
    }
    fn options_with(
        &self,
        action: &ActionDef,
        player: EntityId,
        source: Option<EntityId>,
        out: &mut Vec<ActionOption>,
    ) {
        let name = &action.name;
        let mut base = Scope::of_self(Some(player));
        if let Some(source) = source {
            base.set(SOURCE, Value::Entity(source));
        }
        let source_value = source.map(Value::Entity);
        match self.settings_of(action, player, source_value.as_ref()) {
            Ok(Some(settings)) => base.set(SETTING, settings),
            Ok(None) => {}
            Err(e) => {
                let mut inputs = BTreeMap::new();
                if let Some(source) = source {
                    inputs.insert(SOURCE.to_string(), Input::Entity(source));
                }
                out.push(self.broken_option(name, inputs, name, &e));
                return;
            }
        }
        let with_source = |mut inputs: Inputs| {
            if let Some(source) = source {
                inputs.insert(SOURCE.to_string(), Input::Entity(source));
            }
            inputs
        };
        let choices = match self.choices_of(action, player, &base) {
            Ok(choices) => choices,
            Err(e) => {
                out.push(self.broken_option(name, with_source(BTreeMap::new()), name, &e));
                return;
            }
        };
        for inputs in choices.into_iter().map(with_source) {
            out.push(
                self.option_of(action, player, &base, &inputs)
                    .unwrap_or_else(|e| self.broken_option(name, inputs, name, &e)),
            );
        }
    }
    /// The inputs an action can be taken with, if it can now be taken.
    fn choices_of(
        &self,
        action: &ActionDef,
        player: EntityId,
        base: &Scope,
    ) -> Result<Vec<Inputs>, EvalError> {
        let eval = self.eval();
        if let Some(when) = &action.when
            && !eval.condition(when, base)?
        {
            return Ok(Vec::new());
        }
        let Some(input) = action.listing_input() else {
            return Ok(vec![BTreeMap::new()]);
        };
        Ok(self
            .input_options(input, base, player)?
            .iter()
            .map(|v| BTreeMap::from([(input.name.clone(), Input::of(v))]))
            .collect())
    }
    fn option_of(
        &self,
        action: &ActionDef,
        player: EntityId,
        base: &Scope,
        inputs: &Inputs,
    ) -> Result<ActionOption, EvalError> {
        let values = input_values(inputs);
        // The rest are chosen as it is taken (see Several inputs in docs/dsl/actions.md),
        // but one which may be left empty and has nothing to choose
        let skipped = self.empty_inputs(action, player, base, &values)?;
        let wants = action
            .wanted_inputs()
            .filter(|input| !skipped.contains(&input.name))
            .map(|input| {
                let kind = input.wants.as_ref().map_or(CHOOSE, Wants::kind);
                let counts = match &input.wants {
                    Some(Wants::Path(path)) => path.counts.clone().filter(|c| c == "time"),
                    _ => None,
                };
                let asks = matches!(&input.wants, Some(Wants::Area(a)) if a.ask.is_some());
                let wanted = WantedInput {
                    kind: kind.to_string(),
                    counts,
                    plan: None,
                    server: false,
                    asks,
                };
                (input.name.clone(), wanted)
            })
            .collect();
        let chosen = Chosen {
            inputs,
            values: &values,
            wants,
        };
        let mut option = self.option_with(action, player, base, chosen)?;
        if option.unavailable.is_none()
            && let Some(short) = self.short_of_options(action, player, base, &values)?
        {
            option.unavailable = Some(short.clone());
            option.reason = Some(vec![Segment::Text(short)]);
        }
        Ok(option)
    }
    /// The wanted inputs which may be left empty and have nothing to choose,
    /// as far as can be known now: they read no input still to be chosen.
    fn empty_inputs(
        &self,
        action: &ActionDef,
        player: EntityId,
        base: &Scope,
        values: &BTreeMap<String, Value>,
    ) -> Result<Vec<String>, EvalError> {
        let waiting = Waiting::of(action, values);
        let scope = with_inputs(base.clone(), values);
        let mut empty = Vec::new();
        for input in action.wanted_inputs().filter(|i| i.wants.is_none()) {
            if waiting.waits_for_options(input, &[&input.min, &input.max]) {
                continue;
            }
            if self.may_be_empty(input, &scope)?
                && self.input_options(input, &scope, player)?.is_empty()
            {
                empty.push(input.name.clone());
            }
        }
        Ok(empty)
    }
    /// Why a wanted input has too few options to choose from, if it does and
    /// can be known now: it reads no input still to be chosen.
    fn short_of_options(
        &self,
        action: &ActionDef,
        player: EntityId,
        base: &Scope,
        values: &BTreeMap<String, Value>,
    ) -> Result<Option<String>, EvalError> {
        let eval = self.eval();
        let waiting = Waiting::of(action, values);
        let scope = with_inputs(base.clone(), values);
        for input in action.wanted_inputs().filter(|i| i.wants.is_none()) {
            if waiting.waits_for_options(input, &[&input.count, &input.min, &input.max]) {
                continue;
            }
            let have = self.input_options(input, &scope, player)?.len();
            let (min, _) = super::inputs::bounds(&eval, input, &scope)?;
            let needs = if input.repeat { min.min(1) } else { min };
            if have < needs {
                let name = &input.name;
                return Ok(Some(if have == 0 {
                    format!("Nothing to choose for {name}")
                } else {
                    format!("Needs {needs} for {name}, has {have}")
                }));
            }
        }
        Ok(None)
    }
    /// An option, with its inputs' values, to list or to take.
    pub(super) fn option_with(
        &self,
        action: &ActionDef,
        player: EntityId,
        base: &Scope,
        chosen: Chosen,
    ) -> Result<ActionOption, EvalError> {
        let Chosen {
            inputs,
            values,
            wants,
        } = chosen;
        let eval = self.eval();
        // What is not chosen yet reads as `null`, and what reads it waits.
        let waiting = Waiting::of(action, values);
        let mut values = values.clone();
        for name in &waiting.pending {
            values.insert(name.clone(), Value::Null);
        }
        let mut scope = with_inputs(base.clone(), &values);
        // The `let` values which do not need a roll, so the label and
        // requirements can use them, e.g. to show a chance.
        let mut needs = action.lets_needing_rolls();
        let mut lets = BTreeMap::new();
        for (n, e) in action.lets.iter().filter(|(n, _)| !needs.contains_key(n)) {
            if waiting.lets.contains(n) {
                lets.insert(n.clone(), Value::Null);
                continue;
            }
            let scope = scope.clone().with("let", Value::Object(lets.clone()));
            let value = eval.eval(e, &scope)?;
            lets.insert(n.clone(), value);
        }
        scope.set("let", Value::Object(lets));
        let rolls: Vec<_> = action
            .rolls
            .iter()
            .filter(|r| !r.exprs().into_iter().any(|e| waiting.waits(e)))
            .cloned()
            .collect();
        let previews = roll_previews(&self.game, &self.world, &rolls, &scope, Some(player))?;
        scope.set("roll", previews);
        // What the calls to procedures give before their rolls, and their
        // requirements (see Results in docs/dsl/procedures.md). A call reading what is
        // not chosen yet is not known yet either.
        for n in &waiting.lets {
            needs.insert(n.clone(), "an input not yet chosen".into());
        }
        let call_reason = preview_calls(
            &self.game,
            &self.world,
            &action.effects,
            &mut scope,
            Some(player),
            &needs,
            &waiting.pending,
        )?;
        // In the character's own sight, as its inputs are, also for the GM.
        let looking = Viewer::player(Some(player));
        let label = eval.message(&action.label, &scope);
        let mut label = self.render_for(&label, looking);
        // What starting a sustained status would end, or refuse (see
        // Sustaining in docs/dsl/statuses.md).
        let (ends, full) = self.sustain_preview(&action.effects, &scope, player, looking);
        if !ends.is_empty() {
            label = format!("{label} (ends {})", ends.join(", "));
        }
        // The note and the question of the option which lists it, its first
        // input's.
        let listed = action
            .inputs
            .first()
            .filter(|i| i.chooses_one())
            .and_then(|i| {
                values
                    .get(&i.name)
                    .filter(|v| !matches!(v, Value::Null))
                    .map(|v| (i, v))
            });
        let note = listed
            .and_then(|(i, v)| super::inputs::option_note(&eval, i, &scope, v))
            .map(|m| self.render_for(&m, looking));
        let ask = listed
            .and_then(|(i, v)| super::inputs::option_ask(&eval, i, &scope, v))
            .map(|m| self.render_for(&m, looking));
        let unavailable = self
            .cannot_act_now(action, player)
            .or_else(|| self.first_unmet(action, &scope, &waiting))
            .or(call_reason)
            .or(full)
            .or_else(|| self.ability_unmet(action, player, &scope, &waiting));
        Ok(ActionOption {
            action: action.name.clone(),
            inputs: inputs.clone(),
            wants,
            label,
            unavailable: unavailable.as_ref().map(|m| self.render_for(m, looking)),
            reason: unavailable,
            actor: None,
            same_as: None,
            note,
            housekeeping: action.housekeeping,
            in_sight: action.in_sight,
            ask,
            costs: self.listed_costs(action, player, &scope, &waiting),
        })
    }
    /// What an action costs, as far as is known as it is listed: a cost
    /// which reads an input not chosen yet, or fails, is left out, and so is
    /// one of nothing.
    fn listed_costs(
        &self,
        action: &ActionDef,
        player: EntityId,
        scope: &Scope,
        waiting: &Waiting,
    ) -> Vec<ActionCost> {
        let eval = self.eval();
        let Some(entity) = self.world.entity(player) else {
            return Vec::new();
        };
        let each_turn: Vec<&str> = self
            .game
            .attributes_of(&entity.entity_type)
            .into_iter()
            .filter(|a| self.game.refills_each_turn(a))
            .map(|a| a.name.as_str())
            .collect();
        let mut costs = Vec::new();
        let way = self.way_to_pay(action, player, scope, waiting);
        for (attr, e) in way.iter().filter(|(_, e)| !waiting.waits(e)) {
            let amount = match eval.eval(e, scope) {
                Ok(Value::Number(n)) => n,
                Ok(Value::Object(fields)) => match fields.get("by") {
                    Some(Value::Number(n)) => *n,
                    _ => continue,
                },
                _ => continue,
            };
            if amount <= Decimal::ZERO {
                continue;
            }
            let label = self
                .game
                .attribute(&entity.entity_type, attr)
                .and_then(|a| a.label.clone())
                .unwrap_or_else(|| attr.clone());
            costs.push(ActionCost {
                attribute: attr.clone(),
                label,
                amount,
                turn: each_turn.iter().position(|n| n == attr),
            });
        }
        // A walk which `spends` a budget as it goes costs it too, by as much
        // as the path chosen later takes, so none is said (see Actions
        // listed by what they cost in docs/engine/worlds.md)
        for effect in &action.effects {
            let EffectKind::Walk(walk) = &effect.kind else {
                continue;
            };
            let Some(spends) = &walk.spends else {
                continue;
            };
            if effect.for_each.is_some()
                || walk.forced.is_some()
                || !effect
                    .when
                    .as_ref()
                    .is_none_or(|w| eval.condition(w, scope).unwrap_or(false))
            {
                continue;
            }
            let Ok(Ref::Attribute(id, attr)) = eval.reference(spends, scope) else {
                continue;
            };
            let Some(turn) = each_turn.iter().position(|n| *n == attr) else {
                continue;
            };
            if id != player || costs.iter().any(|c| c.attribute == attr) {
                continue;
            }
            let label = self
                .game
                .attribute(&entity.entity_type, &attr)
                .and_then(|a| a.label.clone())
                .unwrap_or_else(|| attr.clone());
            costs.push(ActionCost {
                attribute: attr,
                label,
                amount: Decimal::ZERO,
                turn: Some(turn),
            });
        }
        costs
    }
    /// The costs an action is listed with: its own, or those of the first
    /// `instead` which can be paid if they cannot (see Costs in docs/dsl/abilities.md). A
    /// cost which waits for an input not chosen yet is not counted.
    fn way_to_pay<'a>(
        &self,
        action: &'a ActionDef,
        player: EntityId,
        scope: &Scope,
        waiting: &Waiting,
    ) -> &'a [(String, charming_rpg_dsl::expr::Expr)] {
        let eval = self.eval();
        let payable = |costs: &[(String, charming_rpg_dsl::expr::Expr)]| {
            costs
                .iter()
                .filter(|(_, e)| !waiting.waits(e))
                .all(|(attr, e)| {
                    matches!(
                        super::roll::cost_left(&eval, attr, e, scope, player),
                        Ok(super::roll::CostLeft::Paid(_))
                    )
                })
        };
        if action.instead.is_empty() || payable(&action.costs) {
            return &action.costs;
        }
        action
            .instead
            .iter()
            .map(|w| &w.costs[..])
            .find(|costs| payable(costs))
            .unwrap_or(&action.costs)
    }
    /// Why an action cannot be paid for: its ability has no uses left, or its
    /// actor cannot pay its costs (see Abilities in docs/dsl/abilities.md).
    fn ability_unmet(
        &self,
        action: &ActionDef,
        player: EntityId,
        scope: &Scope,
        waiting: &Waiting,
    ) -> Option<Message> {
        if !crate::eval::ABILITIES {
            return None;
        }
        let eval = self.eval();
        let error = |e: &EvalError| vec![Segment::Text(format!("Error: {}", self.error_text(e)))];
        if action.ability.is_some()
            && let Some(Value::Entity(id)) = scope.get(SOURCE)
            && let Some(known) = self.world.ability(*id)
        {
            match super::abilities::uses_left(&self.game, &self.world, known) {
                Ok(Some(0)) => {
                    return Some(vec![
                        Segment::Entity(*id),
                        Segment::Text(" has no uses left".into()),
                    ]);
                }
                Ok(_) => {}
                Err(e) => return Some(error(&e)),
            }
        }
        let way = self.way_to_pay(action, player, scope, waiting);
        for (attr, e) in way.iter().filter(|(_, e)| !waiting.waits(e)) {
            let (amount, has) = match super::roll::cost_left(&eval, attr, e, scope, player) {
                Ok(super::roll::CostLeft::Paid(_)) => continue,
                Ok(super::roll::CostLeft::Short { needs, has }) => (needs, has),
                Err(e) => return Some(error(&e)),
            };
            {
                let ty = self.world.entity(player).map(|e| e.entity_type.clone());
                let def = ty.and_then(|t| self.game.attribute(&t, attr));
                // The attribute's own words, if it has them
                if let Some(unpaid) = def.and_then(|a| a.unpaid.as_ref()) {
                    return Some(eval.message(unpaid, &Scope::of_self(Some(player))));
                }
                let label = def
                    .and_then(|a| a.label.clone())
                    .unwrap_or_else(|| attr.clone());
                return Some(vec![Segment::Text(format!(
                    "{label}: needs {amount}, has {has}"
                ))]);
            }
        }
        None
    }
    /// Why an actor cannot act at all, if it cannot and the action is not
    /// one `unable` lets it take (see Who cannot act in docs/dsl/entity-types.md).
    fn cannot_act_now(&self, action: &ActionDef, player: EntityId) -> Option<Message> {
        if action.unable {
            return None;
        }
        match self.eval().cannot_act(player) {
            Ok(false) => None,
            Ok(true) => {
                let mut said = vec![
                    Segment::Entity(player),
                    Segment::Text(" cannot act now".into()),
                ];
                // Which statuses stop it, in their own words (`stops_acting`)
                let eval = self.eval();
                let scope = Scope::of_self(Some(player));
                let why: Vec<String> = eval
                    .stopping(player)
                    .into_iter()
                    .map(|(instance, def)| {
                        let own = scope
                            .clone()
                            .with("instance", Value::Entity(instance.id))
                            .with("source", instance.source.map_or(Value::Null, Value::Entity));
                        let label = eval
                            .text(&def.label, &scope)
                            .unwrap_or_else(|_| def.name.clone());
                        match def
                            .description
                            .as_ref()
                            .and_then(|d| eval.prose(d, &own).ok())
                        {
                            // A long one, a rule's paragraphs, is read on the status itself
                            Some(d) if !d.is_empty() && !d.trim().contains('\n') => {
                                format!("{label}. {}", d.trim())
                            }
                            _ => format!("{label}."),
                        }
                    })
                    .collect();
                if !why.is_empty() {
                    said.push(Segment::Text(format!(": {}", why.join(" "))));
                }
                Some(said)
            }
            Err(e) => Some(vec![Segment::Text(format!(
                "Error: {}",
                self.error_text(&e)
            ))]),
        }
    }
    /// Why an action's requirements are not met, if they are not.
    fn first_unmet(&self, action: &ActionDef, scope: &Scope, waiting: &Waiting) -> Option<Message> {
        let eval = self.eval();
        let error = |e: &EvalError| vec![Segment::Text(format!("Error: {}", self.error_text(e)))];
        for r in action
            .requires
            .iter()
            .filter(|r| !waiting.waits(&r.condition))
        {
            match eval.condition(&r.condition, scope) {
                Ok(true) => {}
                Ok(false) => {
                    return Some(eval.message(&r.reason, scope));
                }
                Err(e) => return Some(error(&e)),
            }
        }
        None
    }
    pub(super) fn broken_option(
        &self,
        action: &str,
        inputs: Inputs,
        label: &str,
        e: &EvalError,
    ) -> ActionOption {
        let reason = format!("{ERROR_PREFIX}{}", self.error_text(e));
        // An action whose label cannot be worked out is called by its name,
        // not by its id.
        let label = if label == action {
            let spaced = action.replace('_', " ");
            let mut letters = spaced.chars();
            letters
                .next()
                .map(|c| c.to_uppercase().chain(letters).collect())
                .unwrap_or(spaced)
        } else {
            label.to_string()
        };
        ActionOption {
            action: action.to_string(),
            inputs,
            wants: BTreeMap::new(),
            label,
            unavailable: Some(reason.clone()),
            reason: Some(vec![Segment::Text(reason)]),
            actor: None,
            same_as: None,
            note: None,
            housekeeping: false,
            in_sight: false,
            ask: None,
            costs: Vec::new(),
        }
    }
    pub(super) fn entry(
        &self,
        actor: &Actor,
        cause: Option<u64>,
        target: Option<EntityId>,
        kind: EntryKind,
    ) -> Entry {
        let (apart, present) = self
            .world
            .apart_from(&self.game, crate::timeline::subject_of(&kind, target));
        let apart = Some(apart);
        Entry {
            id: self.timeline.last().map_or(1, |e| e.id + 1),
            tick: *self.world.tick,
            pass: 0,
            sequence: 0,
            time: self.clock.now(),
            actor: actor.to_string(),
            cause,
            target,
            apart,
            present,
            kind,
        }
    }
    /// Submits an action for the player character. One action is one tick.
    pub fn submit(&mut self, action: &str, inputs: &Inputs) -> Result<Outcome, GameError> {
        let player = self.player();
        self.submit_as(player, action, inputs, Answerer::Player)
    }
    /// Submits an action for a character, by its player or the GM.
    pub fn submit_as(
        &mut self,
        character: Option<EntityId>,
        action: &str,
        inputs: &Inputs,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.passing_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        if self.world.time.turns.is_none()
            && self.world.ended.is_none()
            && self.world.stopped.is_none()
            && self
                .game
                .system
                .turns
                .as_ref()
                .is_some_and(|t| t.mode == TurnMode::Always)
        {
            let start = TickStart::Turns {
                command: TurnCommand::Start { with: None },
                character: None,
                by: Answerer::Gm,
            };
            let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
            if !matches!(outcome, Outcome::Accepted { .. }) {
                return Ok(outcome);
            }
        }
        // Stopping a sustained use can be done at any time.
        let out_of_turn = if action == END_SUSTAIN {
            None
        } else {
            self.out_of_turn(character, by)
        };
        let with = with_of(inputs);
        let option = character
            .map_or_else(Vec::new, |c| {
                // Only this action's options are worked out, with no
                // modifiers
                if with.is_empty() {
                    self.options_named(c, Some(action))
                } else {
                    self.options_changed(c, &with)
                }
            })
            .into_iter()
            .find(|o| o.action == action && listed_with(o, inputs));
        // What a client gave is looked at only if the action is on offer.
        let def = as_taken(&self.game, action, &with).cloned();
        let def = def.as_ref();
        let given = match (&option, character, def) {
            // One left empty is wanted no longer, but is judged, as empty
            (Some(o), Some(c), Some(d))
                if d.wanted_inputs().next().is_some() && o.unavailable.is_none() =>
            {
                Some(self.judge_inputs(d, c, inputs, by, false))
            }
            _ => None,
        };
        let resolved = match &given {
            Some(Ok(Ok(resolved))) => Some(resolved),
            _ => None,
        };
        let refused = match given.as_ref() {
            Some(Ok(Err(reason))) => Some(vec![Segment::Text(reason.clone())]),
            Some(Err(e)) => Some(vec![Segment::Text(format!(
                "Error: {}",
                self.error_text(e)
            ))]),
            _ => None,
        };
        // Its requirements and costs can read what was chosen.
        let option = match (option, resolved, character, def) {
            (Some(_), Some(r), Some(c), Some(d)) => {
                let base = Scope::of_self(Some(c));
                let chosen = Chosen {
                    inputs,
                    values: &r.values,
                    wants: BTreeMap::new(),
                };
                Some(
                    self.option_with(d, c, &base, chosen)
                        .unwrap_or_else(|e| self.broken_option(action, inputs.clone(), action, &e)),
                )
            }
            (option, ..) => option,
        };
        // Refused for being out of turn and nothing else, so the GM can
        // allow it (see Accommodating players in docs/engine/gm.md).
        let turn_only = self.world.stopped.is_none()
            && self.world.ended.is_none()
            && out_of_turn.is_some()
            && option.as_ref().is_some_and(|o| o.reason.is_none());
        // A seat set aside takes nothing (see A seat set aside in docs/engine/seats.md)
        let aside = character.filter(|c| self.world.aside(*c));
        let rejection = match (&option, &self.world.ended) {
            _ if self.world.stopped.is_some() => self
                .waiting()
                .map(|w| vec![Segment::Text(format!("{w} Answer first."))]),
            (_, Some(_)) if !self.game.action(action).is_some_and(|a| a.after_end) => {
                Some(vec![Segment::Text("The scenario has ended.".into())])
            }
            _ if aside.is_some() => aside.map(|c| {
                vec![
                    Segment::Entity(c),
                    Segment::Text(" is set aside for now.".into()),
                ]
            }),
            _ if self.world.between_sessions()
                && !self.game.action(action).is_some_and(|a| a.downtime) =>
            {
                Some(vec![Segment::Text(
                    "Between sessions, only downtime.".into(),
                )])
            }
            (None, _) => {
                let gone = character.and_then(|c| self.had_by_another(c, inputs, inputs));
                let why = gone.unwrap_or_else(|| "That action is not available.".into());
                Some(vec![Segment::Text(why)])
            }
            // Where a GM answers by hand, they are asked to allow it
            _ if turn_only && super::turns::gm_mode(&self.game, &self.world) == GmMode::Manual => {
                out_of_turn.map(|mut m| {
                    m.push(Segment::Text(" The GM is asked to allow it.".into()));
                    m
                })
            }
            _ if out_of_turn.is_some() => out_of_turn,
            (Some(o), _) => o.reason.clone().or(refused),
        };
        if let Some(reason) = rejection {
            let actor = self.acted_by(character, by);
            let entry = self.entry(
                &actor,
                None,
                character,
                EntryKind::RejectedAction {
                    action: action.into(),
                    inputs: inputs.clone(),
                    reason: reason.clone(),
                    out_of_turn: turn_only,
                },
            );
            self.storage.append(std::slice::from_ref(&entry))?;
            self.timeline.push(entry);
            // The Timeline holds it whole, and whoever asked reads their own.
            let looking = Self::chooser(character, by);
            let reason = match self.waiting_as(looking) {
                Some(waiting) => format!("{waiting} Answer first."),
                None => self.render_for(&reason, looking),
            };
            return Ok(Outcome::Rejected { reason });
        }

        let (values, recorded) = match resolved {
            Some(r) => (r.values.clone(), r.recorded.clone()),
            None => (input_values(inputs), inputs.clone()),
        };

        let start = TickStart::Action {
            action: action.into(),
            inputs: values,
            actor: character,
            by: Some(by),
            recorded,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }
}

impl<'a> Reading<'a> {
    /// The entities what a seat plays commands, directly or through
    /// others, in entity order.
    pub fn commanding(&self, player: EntityId) -> Vec<EntityId> {
        crate::commanders::commanded_by(self.game, self.world, player)
    }

    /// Whether the seat playing `player` may act for `actor`: itself, or
    /// what it commands.
    pub fn may_act_for(&self, player: EntityId, actor: EntityId) -> bool {
        player == actor || self.commanding(player).contains(&actor)
    }
}
