//! Asks a player may ask the GM for: a player chooses what an ask lets them
//! (`players_may_ask`), the request waits for the GM, and the GM approves it,
//! with values of their own, or refuses it (see Asks a player may ask for in
//! DSL.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::model::AskDef;
use serde::{Deserialize, Serialize};

use super::commands::ParamOffer;
use super::gm_asks::MAX_REASON;
use super::preview::first_failing;
use super::tick::TickRun;
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, Scope};
use crate::storage::Storage;
use crate::timeline::{Answerer, EntryKind};
use crate::view::Viewer;
use crate::world::{AskRequestAnswer, EntityId, TickStart, Value};

/// An ask a player may ask the GM for, with what the player chooses of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskRequestOffer {
    pub ask: String,
    pub label: String,
    /// The entity type it is asked of.
    pub on: String,
    /// What the player chooses, in the order the ask declares them.
    pub params: Vec<ParamOffer>,
}

/// A player's request to the GM, waiting for the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskRequestModel {
    /// What names it to the GM to approve or refuse it: its Timeline entry.
    pub id: u64,
    pub ask: String,
    pub label: String,
    /// The character who is to be asked.
    pub entity: EntityId,
    /// What it asks for in words, e.g. "Check (Insight)": the label, and
    /// what the player chose which is not the parameter's default.
    pub text: String,
    /// What the player chose.
    pub values: BTreeMap<String, Value>,
    /// What the player said it is for, if they did.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// The viewer's own character is the one to be asked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub yours: bool,
}

/// What an ask is called as it is requested: its label, and what was chosen
/// which is not what the parameter is without it, e.g. "Check (Insight)".
pub(crate) fn request_words(
    eval: &Eval<'_>,
    def: &AskDef,
    values: &BTreeMap<String, Value>,
) -> String {
    let scope = Scope::new();
    let chosen: Vec<String> = def
        .params
        .iter()
        .filter_map(|p| {
            let value = values.get(&p.name)?;
            let default = p.default.as_ref().and_then(|d| eval.eval(d, &scope).ok());
            (default.as_ref() != Some(value)).then(|| eval.value_text(value))
        })
        .collect();
    if chosen.is_empty() {
        def.label.clone()
    } else {
        format!("{} ({})", def.label, chosen.join(", "))
    }
}

impl<S: Storage> Game<S> {
    /// The asks a player may ask the GM for, with what they choose of each,
    /// in the order written: those for `entity`'s type, if one is given.
    /// None after the scenario has ended or between sessions, when a
    /// request would be refused (see Sessions in ENGINE.md).
    pub fn ask_request_offers(&self, entity: Option<EntityId>) -> Vec<AskRequestOffer> {
        if self.world.ended.is_some() || self.world.between_sessions() {
            return Vec::new();
        }
        self.game
            .asks
            .iter()
            .filter(|a| !a.players_may_ask.is_empty())
            .filter(|a| entity.is_none_or(|id| !self.of_type(&[id], &a.on).is_empty()))
            .map(|a| {
                let chosen: Vec<_> = a
                    .params
                    .iter()
                    .filter(|p| a.players_may_ask.contains(&p.name))
                    .cloned()
                    .collect();
                AskRequestOffer {
                    ask: a.name.clone(),
                    label: a.label.clone(),
                    on: a.on.clone(),
                    params: self.param_offers(&chosen),
                }
            })
            .collect()
    }

    /// What an ask is called as it is requested (see `request_words`).
    fn request_text(&self, def: &AskDef, values: &BTreeMap<String, Value>) -> String {
        request_words(&self.eval(), def, values)
    }

    /// The requests `viewer` may read, oldest first: every one, for the GM,
    /// and for a player, those for what their seat plays or commands.
    pub fn ask_requests(&self, viewer: Viewer) -> Vec<AskRequestModel> {
        self.world
            .ask_requests
            .iter()
            .filter(|r| self.may_answer(viewer, r.entity))
            .filter_map(|r| {
                let def = self.game.ask(&r.ask)?;
                Some(AskRequestModel {
                    id: self.seen_entry(r.entry, viewer),
                    ask: r.ask.clone(),
                    label: def.label.clone(),
                    entity: r.entity,
                    text: self.request_text(def, &r.values),
                    values: r.values.clone(),
                    note: r.note.clone(),
                    yours: !viewer.watching && viewer.character == Some(r.entity),
                })
            })
            .collect()
    }

    /// `ask` is requested by `by`, whose character `entity` is to be asked,
    /// with the player's choice of `values`, as a tick of its own. Nothing
    /// is asked of anyone until the GM approves it: an automatic GM does at
    /// once, with the ask's own values for the rest.
    pub fn request_ask(
        &mut self,
        ask: &str,
        entity: EntityId,
        values: BTreeMap<String, Value>,
        note: &str,
        by: Answerer,
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        let Some(def) = self.game.ask(ask) else {
            return rejected(format!("This game system has no ask `{ask}`."));
        };
        let label = def.label.clone();
        if def.players_may_ask.is_empty() {
            return rejected(format!("A player cannot ask the GM for {label}."));
        }
        if let Some(why) = self.tick_refusal() {
            return rejected(why);
        }
        // Between sessions, only downtime (see Sessions in docs/engine/seats.md), and a request is
        // none
        if self.world.between_sessions() {
            return rejected("Between sessions, only downtime.".into());
        }
        if self.of_type(&[entity], &def.on).is_empty() {
            return rejected(format!(
                "{label} is only for a {}, and that is not one.",
                def.on
            ));
        }
        if let Some(extra) = values.keys().find(|k| !def.players_may_ask.contains(k)) {
            return rejected(format!(
                "A player chooses only {} of {label}; the GM gives `{extra}`.",
                def.players_may_ask.join(", ")
            ));
        }
        let note = note.trim().to_string();
        if note.chars().count() > MAX_REASON {
            return rejected(format!(
                "Say what it is for in {MAX_REASON} letters or fewer."
            ));
        }
        // The values with the ask's own for the rest, as the GM would be
        // offered them: they must fit, and the ask must be one its subject
        // can be asked for
        let given = match self.judge_params(&def.params, &label, &values) {
            Ok(given) => given,
            Err(reason) => return rejected(reason),
        };
        let eval = Eval::new(&self.game, &self.world);
        let scope = Scope::of_self(Some(entity)).with("param", Value::Object(given.clone()));
        match first_failing(&eval, &def.requires, &scope) {
            Ok(Some(reason)) => return rejected(self.render(&reason)),
            Ok(None) => {}
            Err(e) => return rejected(format!("Error: {}", self.error_text(&e))),
        }
        let chosen: BTreeMap<String, Value> = given
            .into_iter()
            .filter(|(k, _)| def.players_may_ask.contains(k))
            .collect();
        if self
            .world
            .ask_requests
            .iter()
            .any(|r| r.ask == ask && r.entity == entity && r.values == chosen)
        {
            return rejected(format!(
                "The GM has this request already: {}.",
                self.request_text(def, &chosen)
            ));
        }
        let start = TickStart::AskRequest {
            ask: ask.to_string(),
            entity,
            values: chosen,
            note,
            by,
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        if matches!(outcome, Outcome::Accepted { .. })
            && super::gm_mode(&self.game, &self.world) == charming_rpg_dsl::model::GmMode::Auto
            && let Some(id) = self.world.ask_requests.last().map(|r| r.entry)
        {
            return self.approve_ask_request(id, BTreeMap::new());
        }
        Ok(outcome)
    }

    /// The GM approves the request at `id`, asking its character with what
    /// the player chose, and `values` over it, which the GM may change, as
    /// a DC the player never sees. The ask opens as the GM's own ask does.
    pub fn approve_ask_request(
        &mut self,
        id: u64,
        values: BTreeMap<String, Value>,
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        let Some(request) = self.world.ask_requests.iter().find(|r| r.entry == id) else {
            return rejected("Nothing is asked of the GM as that now.".into());
        };
        let Some(def) = self.game.ask(&request.ask) else {
            return rejected(format!("This game system has no ask `{}`.", request.ask));
        };
        if let Some(why) = self.tick_refusal() {
            return rejected(why);
        }
        let mut merged = request.values.clone();
        merged.extend(values);
        let given = match self.judge_params(&def.params, &def.label, &merged) {
            Ok(given) => given,
            Err(reason) => return rejected(reason),
        };
        let start = TickStart::AskRequestAnswer {
            request: id,
            answer: AskRequestAnswer::Approved { values: given },
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The GM refuses the request at `id`, saying why if they like, which
    /// the player is told.
    pub fn refuse_ask_request(&mut self, id: u64, reason: &str) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        if !self.world.ask_requests.iter().any(|r| r.entry == id) {
            return rejected("Nothing is asked of the GM as that now.".into());
        }
        if let Some(why) = self.tick_refusal() {
            return rejected(why);
        }
        let reason = reason.trim().to_string();
        if reason.chars().count() > MAX_REASON {
            return rejected(format!("Say why in {MAX_REASON} letters or fewer."));
        }
        let start = TickStart::AskRequestAnswer {
            request: id,
            answer: AskRequestAnswer::Refused { reason },
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The request named `id` as `viewer` was told it, if it waits.
    pub fn ask_request_named(&self, id: u64, viewer: Viewer) -> Option<u64> {
        let entry = self.entry_seen_as(id, viewer);
        self.world
            .ask_requests
            .iter()
            .any(|r| r.entry == entry)
            .then_some(entry)
    }
}

impl TickRun<'_> {
    /// A request is made: recorded, and kept for the GM.
    pub(super) fn run_ask_request(
        &mut self,
        acted: &Actor,
        ask: &str,
        entity: EntityId,
        values: &BTreeMap<String, Value>,
        note: &str,
    ) {
        let what = EntryKind::AskRequested {
            ask: ask.to_string(),
            values: values.clone(),
            note: note.to_string(),
        };
        let entry = self.push(acted, None, Some(entity), what);
        self.world.ask_requests.push(crate::world::AskRequest {
            entry,
            ask: ask.to_string(),
            entity,
            values: values.clone(),
            note: note.to_string(),
        });
    }

    /// The GM answers a request: refused, or approved, when the ask runs as
    /// if the GM had asked it, caused by the answer.
    pub(super) fn run_ask_request_answer(
        &mut self,
        request: u64,
        answer: &AskRequestAnswer,
    ) -> Result<(), super::tick::Halt> {
        let Some(at) = self
            .world
            .ask_requests
            .iter()
            .position(|r| r.entry == request)
        else {
            return Ok(());
        };
        let asked = self.world.ask_requests.remove(at);
        let (approved, values, reason) = match answer {
            AskRequestAnswer::Approved { values } => (true, values.clone(), String::new()),
            AskRequestAnswer::Refused { reason } => (false, BTreeMap::new(), reason.clone()),
        };
        let what = EntryKind::AskRequestAnswered {
            ask: asked.ask.clone(),
            requested: request,
            approved,
            values: values.clone(),
            reason,
        };
        let answered = self.push(&Actor::Gm, Some(request), Some(asked.entity), what);
        if !approved {
            return Ok(());
        }
        let what = EntryKind::Asked {
            ask: asked.ask.clone(),
            on: vec![asked.entity],
            values: values.clone(),
            secret: false,
        };
        let entry = self.push(&Actor::Gm, Some(answered), None, what);
        self.run_asking(&asked.ask, &[asked.entity], &values, None, entry)?;
        self.settle_encounter(entry)
    }
}
