//! Effects: what a rule, action or status does, and how each kind is read (see
//! Effects in docs/dsl/effects.md).

use super::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectDef {
    pub kind: EffectKind,
    /// A list it runs for, once for each item in order, with `each` the
    /// item in its `when` and arguments (see `for_each` on options and on
    /// effects in MVP36.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_each: Option<Expr>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl EffectDef {
    /// The expressions an effect works out, its `when` included.
    pub fn exprs(&self) -> Vec<&Expr> {
        let mut out: Vec<&Expr> = self.for_each.iter().chain(&self.when).collect();
        match &self.kind {
            EffectKind::StartEncounter { with, encounter } => {
                out.extend(with);
                out.extend(encounter);
            }
            EffectKind::EndEncounter => {}
            EffectKind::JoinEncounter { entity, after } => {
                out.push(entity);
                out.extend(after);
            }
            EffectKind::LeaveEncounter { entity } => out.push(entity),
            EffectKind::StartStatus {
                status,
                target,
                source,
                lasts,
                sustain_when,
                params,
                ..
            } => {
                out.push(target);
                out.extend(status.given().into_iter().chain(source).chain(lasts));
                out.extend(sustain_when);
                out.extend(params.iter().map(|(_, e)| e));
            }
            EffectKind::EndStatus {
                status,
                target,
                stacks,
                source,
                ..
            } => {
                out.push(target);
                out.extend(status.given().into_iter().chain(stacks).chain(source));
            }
            EffectKind::EndUse { of_use } => out.push(of_use),
            EffectKind::EndSustain { source, of_use, .. } => {
                out.extend(source.iter().chain(of_use))
            }
            EffectKind::Play {
                seat,
                entity,
                lasts,
            } => {
                out.extend([seat, entity]);
                out.extend(lasts);
            }
            EffectKind::EndPlay { seat } => out.push(seat),
            EffectKind::Set { attribute, value } => out.extend([attribute, value]),
            EffectKind::Change { attribute, by } => out.extend([attribute, by]),
            EffectKind::StopAct { act, .. } => out.push(act),
            EffectKind::Reset { entity, .. }
            | EffectKind::StopWalk { entity }
            | EffectKind::Remove { entity } => out.push(entity),
            EffectKind::Move { entity, to, at } => {
                out.push(entity);
                out.extend(to);
                out.extend(at);
            }
            EffectKind::Emit {
                target,
                targets,
                args,
                ..
            } => {
                out.extend(target);
                out.extend(targets);
                out.extend(args.iter().map(|(_, a)| a));
            }
            EffectKind::EndScenario { message, ending } => out.extend(message.iter().chain(ending)),
            EffectKind::Walk(w) => {
                out.extend([&w.entity, &w.path]);
                out.extend(
                    w.forced
                        .iter()
                        .chain(&w.spends)
                        .chain(&w.cost)
                        .chain(&w.with),
                );
            }
            EffectKind::Face { entity, degrees } => out.extend([entity, degrees]),
            EffectKind::Shuffle { container, gather } => {
                out.push(container);
                out.extend(gather);
            }
            EffectKind::Draw {
                from,
                to,
                count,
                until,
                refill,
            } => {
                out.extend([from, to]);
                out.extend(count.iter().chain(until).chain(refill));
            }
            EffectKind::Create(c) => {
                out.extend([&c.definition, &c.to]);
                out.extend(c.at.iter().chain(&c.lasts).chain(&c.source));
                out.extend(&c.sustain_when);
                out.extend(c.values.iter().chain(&c.args).map(|(_, a)| a));
            }
            EffectKind::RequestTime {
                amount,
                reason,
                long,
                key,
            } => {
                out.push(amount);
                out.extend(reason.iter().chain(long).chain(key));
            }
            EffectKind::Remind {
                note,
                title,
                entity,
                label,
                on,
                ..
            } => {
                out.push(note);
                out.extend(title.iter().chain(entity).chain(label).chain(on));
            }
            EffectKind::Unschedule { key } => out.push(key),
            EffectKind::Reroll { roll, dice, .. } => {
                out.push(roll);
                out.extend(dice);
            }
            EffectKind::AddToRoll {
                roll,
                add,
                source,
                tags,
            } => {
                out.extend([roll, add]);
                out.extend(source);
                out.extend(tags);
            }
            EffectKind::SetOutcome {
                roll,
                succeeded,
                source,
            } => {
                out.extend([roll, succeeded]);
                out.extend(source);
            }
            EffectKind::ReplaceRoll {
                roll,
                value,
                source,
            } => {
                out.extend([roll, value]);
                out.extend(source);
            }
            EffectKind::Schedule {
                target,
                after,
                args,
                key,
                ..
            } => {
                out.extend(target);
                out.push(after);
                out.extend(key);
                out.extend(args.iter().map(|(_, a)| a));
            }
            EffectKind::Call { args, .. } => out.extend(args.iter().map(|(_, a)| a)),
            EffectKind::Learn {
                ability,
                target,
                source,
            } => {
                out.push(ability);
                out.extend(target.iter().chain(source));
            }
            EffectKind::Forget { ability }
            | EffectKind::Use { ability }
            | EffectKind::RecoverUse { ability } => out.push(ability),
            EffectKind::Prepare { ability, ready } => out.extend([ability, ready]),
            EffectKind::Recover { targets, .. } => out.push(targets),
        }
        out
    }
}

/// The status a `status` or `end_status` effect starts or ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StatusRef {
    /// By name.
    Named(String),
    /// By an expression which gives it, in place of a name: a parameter, a
    /// field, `trigger.status` (see Statuses as values in docs/dsl/statuses.md).
    Given(Expr),
}

impl StatusRef {
    /// Its name, if it is named.
    pub fn named(&self) -> Option<&str> {
        match self {
            StatusRef::Named(name) => Some(name),
            StatusRef::Given(_) => None,
        }
    }

    /// The expression which gives it, if one does.
    pub fn given(&self) -> Option<&Expr> {
        match self {
            StatusRef::Named(_) => None,
            StatusRef::Given(e) => Some(e),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum EffectKind {
    /// Turns start (see Encounters in docs/engine/turns.md), with `with` taking part, or
    /// those on the same map as `self` (see The GM in docs/engine/gm.md).
    StartEncounter {
        #[serde(skip_serializing_if = "Option::is_none")]
        with: Option<Expr>,
        /// A prepared encounter, `encounter.<name>`, whose creatures are
        /// made and placed first (see The `encounter` block in MVP44.md).
        #[serde(skip_serializing_if = "Option::is_none")]
        encounter: Option<Expr>,
    },
    /// Turns end.
    EndEncounter,
    /// Someone joins the Encounter part way through (see The GM in docs/engine/gm.md).
    JoinEncounter {
        entity: Expr,
        /// Whose slot it comes straight after, sharing its total (see
        /// Commanded entities in docs/dsl/maps.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<Expr>,
    },
    /// Someone leaves it, and their slot goes.
    LeaveEncounter {
        entity: Expr,
    },
    /// Starts a status on an entity, or on each of a list (see Statuses in docs/dsl/statuses.md).
    StartStatus {
        status: StatusRef,
        /// One entity, or with `many`, a list of them: written as `targets`.
        target: Expr,
        #[serde(default)]
        many: bool,
        /// Where it came from: the one taking the action, or whose rule it
        /// is, if it does not say.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
        /// Units of Game Time. With none, it lasts until ended.
        #[serde(skip_serializing_if = "Option::is_none")]
        lasts: Option<Expr>,
        /// The sustain its use counts towards.
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        sustain: Option<String>,
        /// Whether it is kept up at all, where that is worked out in play:
        /// the condition of `sustain = cond ? concentration : null`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sustain_when: Option<Expr>,
        /// What it is given, for the params its status declares (see A
        /// status's own params in docs/dsl/statuses.md).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        params: Vec<(String, Expr)>,
    },
    /// Ends it, if it is there: every instance of it on the target, or
    /// `stacks` of them, or every instance of a use.
    EndStatus {
        #[serde(default)]
        #[serde(skip_serializing_if = "Option::is_none")]
        stacks: Option<Expr>,
        status: StatusRef,
        target: Expr,
        /// Only those from this source, as a pair kept by a status ends
        /// one side's (see Pairs kept by statuses in MVP36.md).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
    },
    /// Ends every instance of one use, each with its `on_end`: `end_status`
    /// with `use` (see Uses in docs/engine/statuses.md).
    EndUse {
        of_use: Expr,
    },
    /// Ends a sustained use, or every use of a sustain a source keeps up.
    EndSustain {
        #[serde(skip_serializing_if = "Option::is_none")]
        sustain: Option<String>,
        /// Whose. The one taking the action, or whose rule it is, if it does
        /// not say.
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
        #[serde(skip_serializing_if = "Option::is_none")]
        of_use: Option<Expr>,
    },
    /// A seat plays something else (see Swap and possession in docs/engine/seats.md). The `play` effects of
    /// one list of effects apply together, after the others in it.
    Play {
        seat: Expr,
        /// What it plays. `null` is nothing.
        entity: Expr,
        /// Units of Game Time. With none, it lasts until ended.
        #[serde(skip_serializing_if = "Option::is_none")]
        lasts: Option<Expr>,
    },
    /// The latest `play` of a seat ends, if it has one.
    EndPlay {
        seat: Expr,
    },
    /// `attribute` is a reference, e.g. `input.target.LIF`.
    Set {
        attribute: Expr,
        value: Expr,
    },
    Change {
        attribute: Expr,
        by: Expr,
    },
    /// Attributes of an entity back to their declared defaults (see Effects in docs/dsl/effects.md).
    Reset {
        entity: Expr,
        attributes: Vec<String>,
    },
    /// `to` is a reference to a place, or to a slot or container. With none,
    /// it stays on its map, at `at`.
    Move {
        entity: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<Expr>,
        /// Where on the map it goes.
        #[serde(skip_serializing_if = "Option::is_none")]
        at: Option<Expr>,
    },
    Emit {
        event: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<Expr>,
        /// A list of entities, each sent the event in turn, in place of
        /// `target`.
        #[serde(skip_serializing_if = "Option::is_none")]
        targets: Option<Expr>,
        /// The event's parameters, in written order.
        #[serde(default)]
        args: Vec<(String, Expr)>,
    },
    /// Ends the scenario, with a message, an ending, or both (see
    /// Endings in docs/dsl/scenarios.md).
    EndScenario {
        #[serde(skip_serializing_if = "Option::is_none")]
        message: Option<Expr>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ending: Option<Expr>,
    },
    /// Moves an entity along a route, one step at a time (see The `walk` effect in docs/engine/maps.md). `path` is a list of points.
    Walk(Box<WalkDef>),
    /// Ends an entity's walk.
    StopWalk {
        entity: Expr,
    },
    /// Stops the act which is beginning, giving back what it paid on
    /// `refund`'s attributes (see Stopping an act in docs/dsl/rolls.md). `act` is
    /// `trigger.origin`, or what carries it.
    StopAct {
        act: Expr,
        refund: Vec<String>,
    },
    /// Turns an entity to whole degrees clockwise from north.
    Face {
        entity: Expr,
        degrees: Expr,
    },
    /// Puts an ordered container in a random order, having moved in what is
    /// in `gather` (see Decks and making entities in docs/engine/decks.md). All of these are references.
    Shuffle {
        container: Expr,
        gather: Vec<Expr>,
    },
    /// Moves entities from the top of an ordered container. `from`, `to` and
    /// `refill` are references.
    Draw {
        from: Expr,
        to: Expr,
        /// How many. One, if neither this nor `until` says.
        #[serde(skip_serializing_if = "Option::is_none")]
        count: Option<Expr>,
        /// Goes on until `to` holds this many, in place of `count`.
        #[serde(skip_serializing_if = "Option::is_none")]
        until: Option<Expr>,
        /// Shuffled into `from` when it runs out.
        #[serde(skip_serializing_if = "Option::is_none")]
        refill: Option<Expr>,
    },
    /// Makes a new entity from a definition, in play (see Decks and making entities in docs/engine/decks.md).
    Create(Box<CreateDef>),
    /// Takes an entity out of the world, as a GM's edit can.
    Remove {
        entity: Expr,
    },
    /// Asks the GM for Game Time to pass (see Time in docs/engine/time.md).
    RequestTime {
        amount: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<Expr>,
        /// Time asked for at length on purpose, such as a rest, which the
        /// automatic GM does not limit
        #[serde(default, skip_serializing_if = "Option::is_none")]
        long: Option<Expr>,
        /// What asked for it, so that `unschedule` of the same key withdraws
        /// it while it waits
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<Expr>,
    },
    /// Leaves a note waiting for the GM, which changes nothing else, as a
    /// map trigger's `remind` does (see Reminders in docs/dsl/effects.md).
    Remind {
        note: Expr,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<Expr>,
        /// Who it is about, so the GM can find them.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        entity: Option<Expr>,
        /// A command the GM may run from the note, by name, with its
        /// button's words in `label` and who it runs on in `on`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<Expr>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Expr>,
    },
    /// Re-rolls the dice of the roll being made (see Rolls in docs/engine/rolls.md) for which
    /// `dice` is true, with `each` as the die.
    Reroll {
        roll: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        dice: Option<Expr>,
        keep: RerollKeep,
    },
    /// Adds dice or a number to the roll being made.
    AddToRoll {
        roll: Expr,
        add: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
        /// The tags of the part it adds, if it gives its own (see A roll's parts in docs/dsl/rolls.md).
        #[serde(skip_serializing_if = "Option::is_none")]
        tags: Option<Expr>,
    },
    /// Replaces the kept dice of the roll being made with a number.
    ReplaceRoll {
        roll: Expr,
        value: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
    },
    /// Decides the outcome of the roll being made, whatever its dice: a
    /// failed save made a success, as Legendary Resistance does.
    SetOutcome {
        roll: Expr,
        succeeded: Expr,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
    },
    /// Emits an event later in Game Time.
    Schedule {
        event: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<Expr>,
        after: Expr,
        args: Vec<(String, Expr)>,
        /// A name for it, which `unschedule` cancels it by
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<Expr>,
    },
    /// Cancels every event waiting on the Queue which was scheduled with
    /// the key, and withdraws a request for time asked for with it.
    Unschedule {
        key: Expr,
    },
    /// Gives an entity an ability, from a definition (see Abilities in docs/dsl/abilities.md). The
    /// module for the browser knows no abilities, so these four stay out of
    /// it (see What the module carries in docs/page/module.md).
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    Learn {
        ability: Expr,
        /// Who learns it. The one taking the action, or whose rule it is, if
        /// it does not say.
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<Expr>,
        /// What it came from.
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Expr>,
    },
    /// Takes an ability away.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    Forget {
        ability: Expr,
    },
    /// Spends one use of an ability, as an action for it does, so a rule
    /// or a reaction can spend one.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    Use {
        ability: Expr,
    },
    /// Makes an ability ready, or not.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    Prepare {
        ability: Expr,
        ready: Expr,
    },
    /// One use of an ability given back, the opposite of `Use`: `recover`
    /// with `ability` (see Abilities in docs/dsl/abilities.md).
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    RecoverUse {
        ability: Expr,
    },
    /// A recovery for each of a list (see Recovery in docs/engine/abilities.md).
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    Recover {
        recovery: String,
        targets: Expr,
    },
    /// A procedure used as an effect, with its arguments in written order.
    /// A named call's results can be read as `call.<name>.<result>`.
    Call {
        procedure: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        args: Vec<(String, Expr)>,
    },
}

/// A `create` effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateDef {
    /// Gives the definition's name, e.g. `definition.leap`.
    pub definition: Expr,
    /// A reference to a place, or to a slot or container.
    pub to: Expr,
    /// Where on the map it stands, if `to` is one with positions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<Expr>,
    /// Attributes which differ from the definition, in written order. The
    /// module for the browser never runs this, so these three stay out of
    /// it (see What the module leaves out in docs/page/module.md).
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub values: Vec<(String, Expr)>,
    /// Sent to the new entity, the one way for rules to find it.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub then: Option<String>,
    /// The parameters of `then`, in written order.
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub args: Vec<(String, Expr)>,
    /// The sustain whose use keeps it, which removes it when the use ends
    /// (see Keeping up what was made in docs/dsl/statuses.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub sustain: Option<String>,
    /// Whether it is kept up at all, as a status's is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub sustain_when: Option<Expr>,
    /// Units of Game Time, after which it goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub lasts: Option<Expr>,
    /// Who keeps it up: the one taking the action, or whose rule it is, if
    /// it does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub source: Option<Expr>,
}

/// A `walk` effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WalkDef {
    pub entity: Expr,
    pub path: Expr,
    /// A push or pull: it pays nothing, and only walls stop it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub forced: Option<Expr>,
    /// A stored attribute, paid at each step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spends: Option<Expr>,
    /// What one step costs, with `each` as the step. Its distance, if it does
    /// not say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<Expr>,
    /// Sent to the entity when the walk stops, however it stops.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
    /// Those who step with it, onto the same cell, at each step: a list of
    /// entities, worked out as the walk starts (see Walking in docs/dsl/maps.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<Expr>,
}

/// Which face a re-rolled die keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RerollKeep {
    New,
    Higher,
    Lower,
}

impl GameDefinition {
    /// Every effect written anywhere in the game: in actions, commands, asks, rules
    /// (a status's own among them), watchers, procedures, reactions, endings, a
    /// status's `on_start` and `on_end`, map triggers, and zones' triggers.
    pub fn all_effects(&self) -> impl Iterator<Item = &EffectDef> {
        self.effect_lists().flatten()
    }

    /// Every list of effects written in the game, each in written order, for
    /// what looks across them (see `all_effects`).
    pub fn effect_lists(&self) -> impl Iterator<Item = &[EffectDef]> {
        let hooks = self
            .statuses
            .iter()
            .flat_map(|o| [o.on_start.effects.as_slice(), &o.on_end.effects]);
        let triggers = self
            .entities
            .iter()
            .filter_map(|e| e.map.as_ref())
            .flat_map(|m| m.triggers.iter().map(|t| t.effects.as_slice()));
        let zones = self
            .entity_types
            .iter()
            .filter_map(|t| t.zone.as_ref())
            .chain(self.statuses.iter().filter_map(|s| s.zone.as_ref()))
            .flat_map(|z| z.triggers.iter().map(|t| t.effects.as_slice()));
        self.actions
            .iter()
            .map(|a| a.effects.as_slice())
            .chain(self.commands.iter().map(|c| c.effects.as_slice()))
            .chain(self.asks.iter().flat_map(|a| {
                std::iter::once(a.effects.as_slice())
                    .chain(a.together.iter().map(|t| t.effects.as_slice()))
            }))
            .chain(self.rules.iter().map(|r| r.effects.as_slice()))
            .chain(self.watchers.iter().map(|w| w.effects.as_slice()))
            .chain(self.procedures.iter().map(|p| p.effects.as_slice()))
            .chain(self.reactions.iter().map(|r| r.effects.as_slice()))
            .chain(self.endings.iter().map(|e| e.effects.as_slice()))
            .chain(self.encounters.iter().map(|e| e.effects.as_slice()))
            .chain(hooks)
            .chain(triggers)
            .chain(zones)
    }
}
