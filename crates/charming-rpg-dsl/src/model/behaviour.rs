//! Behaviour a game system declares: reactions, functions, procedures, commands,
//! asks, rules, clocks and watchers, and the body they share (see Rules in docs/dsl/rules.md).

use super::*;

/// A `reaction` block (see Rolls in docs/engine/rolls.md): a choice offered to its actor through a
/// Prompt, in response to an event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReactionDef {
    pub name: String,
    pub actor: String,
    /// The event, e.g. `engine.roll_made`.
    pub on: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub requires: Vec<RequireDef>,
    /// Attributes of the actor, and the amount each is reduced by.
    pub costs: Vec<(String, Expr)>,
    /// The question in the Prompt.
    pub label: Expr,
    /// What is chosen as the Prompt is answered yes, each worked out as it
    /// is raised (see A choice in a reaction in docs/engine/rolls.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<InputDef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
    /// On `engine.moved`, whether it is offered for a walker its actor cannot
    /// find. By default it is not, as asking would tell them it is there.
    #[serde(default)]
    pub unseen: bool,
    /// May be taken by one who cannot act (see Who cannot act in docs/dsl/entity-types.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unable: bool,
    /// When the rules take it for an actor no seat plays, with no Prompt;
    /// with none, such an actor is not offered it (see Reactions for creatures nobody plays in docs/engine/turns.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unplayed: Option<Expr>,
    /// Its Prompt cannot be answered no: the player (or the GM for them)
    /// answers yes, with what it chooses, so what happens is theirs to roll
    /// or choose but not to skip (see Required reactions in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    /// Sends `engine.action_started` as it is taken, once paid, so a
    /// reaction may answer it, and stop it (see Stopping an act in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub announces: bool,
    /// The ability it is taken with, read once its inputs are chosen: its
    /// act's `source`, and `source` in its message and effects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A `ready` block: what a held action can wait for (see Readied actions in
/// docs/engine/turns.md). Shaped like a reaction, with an action held in its place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadyDef {
    pub name: String,
    /// What it waits for, in words, e.g. "When one of the watch is hurt".
    pub label: Expr,
    /// Who can hold an action for it.
    pub actor: String,
    /// The event, e.g. `hurt` or `engine.moved`.
    pub on: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    /// Attributes of the holder, and the amount each is reduced by, as it
    /// fires.
    pub costs: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A `function` block (see Procedures and Functions in docs/dsl/procedures.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FunctionDef {
    pub name: String,
    /// What the workshop offers it as, where it is a condition on an item
    /// (see Conditions a game offers in docs/dsl/abilities.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub params: Vec<ParamDef>,
    pub value: Expr,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// A `procedure` block (see Procedures and Functions in docs/dsl/procedures.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcedureDef {
    pub name: String,
    /// What an ending offers it as, if a GM may give it as a reward (see
    /// Procedures offered as rewards in docs/dsl/procedures.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub params: Vec<ParamDef>,
    pub requires: Vec<RequireDef>,
    pub rolls: Vec<RollDef>,
    pub lets: Vec<(String, Expr)>,
    pub results: Vec<(String, Expr)>,
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParamDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ty: Option<ParamType>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Expr>,
    /// What the GM is asked, for a command's, an ask's, an event's or an
    /// offered procedure's parameter (see The GM in docs/engine/gm.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The values the GM chooses from, for a command's, an ask's or an
    /// event's parameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Expr>,
    /// How each of `options` is said to the GM, with `each` as the option,
    /// as an input's `option_label` says it (see Asks in docs/dsl/asks.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option_label: Option<Expr>,
    /// For a command's number: the GM's amount is shared between those the
    /// command runs on, each given their part (see Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub share: bool,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Something a game system offers the GM, run on each entity the GM
/// selects, with values the GM gives (see Commands in docs/engine/gm.md). An action
/// for the GM: `self` is the entity it runs on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommandDef {
    pub name: String,
    pub label: String,
    /// The entity type it runs on.
    pub on: String,
    /// Whether it is offered for the whole party at once, run on every
    /// character in a seat, as a rest is (see Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub party: bool,
    /// Whether it is offered where the GM looks at a fight, on a creature
    /// in it (see Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fight: bool,
    /// Whether it runs once, on the one entity the GM names, never on
    /// several (see `one` in Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one: bool,
    /// What it does and takes, in words, shown in its dialog (see Commands
    /// in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// A line for each it is run on, read with `self` as that one, shown in
    /// its dialog, e.g. the dice each has to spend.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<Expr>,
    /// The places of the GM's screen where it comes first among those for
    /// the whole party: `"party"`, `"time"` or `"fight"`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub party_at: Vec<String>,
    /// Whether it is offered on an entity at all, read with `self` as that
    /// one: a command whose `when` is false is not listed for it (see
    /// Commands in docs/dsl/commands.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub params: Vec<ParamDef>,
    pub requires: Vec<RequireDef>,
    pub rolls: Vec<RollDef>,
    pub lets: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What the GM may ask of an entity, answered by whoever plays it, with
/// values the GM gives and choices its player makes (see Asks in docs/dsl/asks.md). A
/// command its subject's player answers: `self` is the entity asked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskDef {
    pub name: String,
    pub label: String,
    /// The entity type it is asked of.
    pub on: String,
    /// What the player is asked. Reads `self` and `param`, not `input`.
    pub question: Expr,
    /// Whether the GM's Secret box starts ticked.
    pub secret: bool,
    /// The names of the parameters a player may choose when they ask the
    /// GM for it, which asks for it: empty when a player may not ask for
    /// it (see Asks a player may ask for in docs/dsl/asks.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub players_may_ask: Vec<String>,
    /// The GM's values, as a command's.
    pub params: Vec<ParamDef>,
    /// The player's choices, as an action's, chosen as they answer.
    pub inputs: Vec<InputDef>,
    pub requires: Vec<RequireDef>,
    pub rolls: Vec<RollDef>,
    pub lets: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
    /// What each answer gives `together`, as a procedure's `result`.
    pub results: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub together: Option<TogetherDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// What follows once everyone asked has answered, reading `answers` and
/// `param` (see Together in docs/engine/gm.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TogetherDef {
    pub lets: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParamType {
    /// A value of this type.
    Value(AttrType),
    /// An attribute itself, e.g. `self.THROW`, so effects can change it.
    Attribute(AttrType),
}

/// The parts an action and a procedure have in common, which are worked out
/// in the same order (see Rolls in procedures in docs/dsl/procedures.md).
#[derive(Debug, Clone, Copy)]
pub struct Body<'a> {
    pub requires: &'a [RequireDef],
    pub rolls: &'a [RollDef],
    pub lets: &'a [(String, Expr)],
    pub effects: &'a [EffectDef],
}

impl Body<'_> {
    /// The named calls, and the procedure each uses.
    pub fn calls(&self) -> std::collections::BTreeMap<String, String> {
        self.effects
            .iter()
            .filter_map(|e| match &e.kind {
                EffectKind::Call {
                    procedure,
                    name: Some(name),
                    ..
                } => Some((name.clone(), procedure.clone())),
                _ => None,
            })
            .collect()
    }

    /// For each `let` value which needs a roll or a call's results, directly
    /// or through other `let` values, what it needs, e.g. "roll `throw`".
    /// The others are worked out before the rolls (see Let values before and after rolls in docs/dsl/actions.md).
    pub fn lets_needing_rolls(&self) -> std::collections::BTreeMap<String, String> {
        let mut needs: std::collections::BTreeMap<String, String> =
            std::collections::BTreeMap::new();
        for (name, e) in self.lets {
            let mut found: Option<String> = None;
            e.walk(&mut |x| {
                if found.is_some() {
                    return;
                }
                match x.path() {
                    Some((root @ ("roll" | "call"), rest)) => {
                        let what = rest.first().map_or("", |r| *r);
                        found = Some(format!("{root} `{what}`"));
                    }
                    Some(("let", rest)) => {
                        if let Some(what) = rest.first().and_then(|l| needs.get(*l)) {
                            found = Some(what.clone());
                        }
                    }
                    _ => {}
                }
            });
            if let Some(what) = found {
                needs.insert(name.clone(), what);
            }
        }
        needs
    }

    /// When each `let` value which needs a roll or a call is worked out:
    /// `0` straight after the rolls, or `i + 1` straight after the call
    /// which is effect `i`, the last call whose results it reads, directly
    /// or through other `let` values, or past every call if it reads one
    /// which is not there. So a call written later can read it
    /// (see Let values before and after rolls in docs/dsl/actions.md).
    pub fn let_stages(&self) -> std::collections::BTreeMap<String, usize> {
        let needs = self.lets_needing_rolls();
        let at: std::collections::BTreeMap<&str, usize> = self
            .effects
            .iter()
            .enumerate()
            .filter_map(|(i, e)| match &e.kind {
                EffectKind::Call {
                    name: Some(name), ..
                } => Some((name.as_str(), i + 1)),
                _ => None,
            })
            .collect();
        let mut stages = std::collections::BTreeMap::new();
        for (name, e) in self.lets.iter().filter(|(n, _)| needs.contains_key(n)) {
            let mut stage = 0;
            for x in e.longest_paths() {
                match x.path() {
                    Some(("call", rest)) => {
                        let call = rest.first().copied().unwrap_or("");
                        // A call which is not there is an error said
                        // elsewhere; the value waits for every call.
                        let i = at.get(call).copied().unwrap_or(self.effects.len() + 1);
                        stage = stage.max(i);
                    }
                    Some(("let", rest)) => {
                        if let Some(s) = rest.first().and_then(|l| stages.get(*l)) {
                            stage = stage.max(*s);
                        }
                    }
                    _ => {}
                }
            }
            stages.insert(name.clone(), stage);
        }
        stages
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RuleTrigger {
    On(String),
    Becomes(Expr),
}

/// When a rule runs among the rules on the same event: `"first"`, `"last"`,
/// or between them. Ordered so that the later variants run first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    Last,
    #[default]
    Normal,
    First,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RuleDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applies_to: Option<String>,
    pub trigger: RuleTrigger,
    /// Worked out in order before its `when`, which may read them, as its
    /// message and effects may (see `let` in rules and functions in
    /// MVP36.md).
    #[serde(default)]
    pub lets: Vec<(String, Expr)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<Expr>,
    pub priority: Priority,
    /// Written to the Event Log when the rule runs, after its calls and before
    /// its effects, as an action's is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<Expr>,
    pub effects: Vec<EffectDef>,
    /// A status's own rule, run once for each instance of it, which hears
    /// events sent to its target or its source (see Rules of a status in
    /// DSL.md).
    #[serde(default)]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<StatusRule>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

impl RuleDef {
    /// The names of the `let` values its `when` reads, directly or through
    /// another, which are worked out before it (see `let` in rules and
    /// functions in MVP36.md).
    pub fn lets_before_when(&self) -> std::collections::BTreeSet<String> {
        let mut out = std::collections::BTreeSet::new();
        let mut pending: Vec<&Expr> = self.when.iter().collect();
        while let Some(e) = pending.pop() {
            e.walk(&mut |x| {
                if let Some(("let", rest)) = x.path()
                    && let Some(name) = rest.first()
                    && out.insert((*name).to_string())
                    && let Some((_, read)) = self.lets.iter().find(|(n, _)| n == name)
                {
                    pending.push(read);
                }
            });
        }
        out
    }
}

/// A `clock`: a GM's progress track for the scene, which belongs to no
/// character, e.g. the alarm being raised (see Clocks in MVP36.md). It is
/// read as `clock.<name>`, the segments filled, and changed by `set` and
/// `change`, held to its segments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClockDef {
    pub name: String,
    pub label: Expr,
    /// How many segments it has, a whole number above 0, read as the world
    /// begins.
    pub segments: Expr,
    /// Who sees it, besides the GM, with `viewer`; nobody else if it does
    /// not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// An attribute's `refill`: the events, sent to its entity or to every
/// one, and the recoveries, applied to it, on which it goes back to `to`, or else its `max`, or else its
/// default, before the rules on them run (see Budgets in MVP36.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefillDef {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub on: Vec<String>,
    /// The recoveries it fills again as they apply to its entity, before
    /// the recovery's own `refill`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub recovery: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Expr>,
    /// The most a number moves towards its target at a time, read on its
    /// entity; a list or a flag goes all the way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(target_arch = "wasm32", serde(skip))]
    pub by: Option<Expr>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Whose rule a status's rule is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusRule {
    pub status: String,
    /// Whose events it hears.
    pub of: Whose,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatcherDef {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applies_to: Option<String>,
    pub becomes: Expr,
    pub effects: Vec<EffectDef>,
    #[serde(skip_serializing_if = "crate::wire::no_span")]
    pub span: Option<Span>,
}

/// Whether an expression reads an input of `pending`, or a `let` of `lets`,
/// so it waits until they are chosen (see Several inputs in docs/dsl/actions.md).
pub fn reads_pending(
    e: &Expr,
    pending: &std::collections::BTreeSet<String>,
    lets: &std::collections::BTreeSet<String>,
) -> bool {
    let mut found = false;
    e.walk(&mut |x| {
        if found {
            return;
        }
        found = match x.path() {
            Some(("input", rest)) => rest.first().is_some_and(|n| pending.contains(*n)),
            Some(("let", rest)) => rest.first().is_some_and(|n| lets.contains(*n)),
            _ => false,
        };
    });
    found
}

impl CommandDef {
    pub fn body(&self) -> Body<'_> {
        Body {
            requires: &self.requires,
            rolls: &self.rolls,
            lets: &self.lets,
            effects: &self.effects,
        }
    }
}

impl AskDef {
    pub fn body(&self) -> Body<'_> {
        Body {
            requires: &self.requires,
            rolls: &self.rolls,
            lets: &self.lets,
            effects: &self.effects,
        }
    }
}

impl TogetherDef {
    pub fn body(&self) -> Body<'_> {
        Body {
            requires: &[],
            rolls: &[],
            lets: &self.lets,
            effects: &self.effects,
        }
    }
}

impl ProcedureDef {
    pub fn body(&self) -> Body<'_> {
        Body {
            requires: &self.requires,
            rolls: &self.rolls,
            lets: &self.lets,
            effects: &self.effects,
        }
    }
}

impl GameDefinition {
    /// What a value needs which is only known once the rolls are made, if
    /// anything, e.g. "roll `check`". A roll's flags are known before it is
    /// made, and so are a call's results which need no roll. `lets` are the
    /// `let` values which need a roll, and `calls` the named calls in scope.
    pub fn needs_roll(
        &self,
        e: &Expr,
        lets: &std::collections::BTreeMap<String, String>,
        calls: &std::collections::BTreeMap<String, String>,
    ) -> Option<String> {
        self.needs_roll_at(e, lets, calls, 0)
    }

    fn needs_roll_at(
        &self,
        e: &Expr,
        lets: &std::collections::BTreeMap<String, String>,
        calls: &std::collections::BTreeMap<String, String>,
        depth: u32,
    ) -> Option<String> {
        e.longest_paths().into_iter().find_map(|x| {
            let (root, rest) = x.path()?;
            match (root, rest.as_slice()) {
                ("roll", [_, "flags", ..]) => None,
                ("roll", rest) => Some(format!("roll `{}`", rest.first().map_or("", |r| *r))),
                ("let", [name, ..]) => lets.get(*name).cloned(),
                ("call", [_, "roll", _, "flags", ..]) => None,
                ("call", [name, result, ..]) if *result != "roll" => {
                    let needs = calls
                        .get(*name)
                        .map(|p| self.results_needing_rolls_at(p, depth + 1))
                        .unwrap_or_default();
                    needs.get(*result).map(|_| format!("call `{name}`"))
                }
                ("call", rest) => Some(format!("call `{}`", rest.first().map_or("", |r| *r))),
                _ => None,
            }
        })
    }

    /// The results of a procedure which need a roll, each with what it
    /// needs, so labels can use the others (see Results in docs/dsl/procedures.md).
    pub fn results_needing_rolls(
        &self,
        procedure: &str,
    ) -> std::collections::BTreeMap<String, String> {
        self.results_needing_rolls_at(procedure, 0)
    }

    fn results_needing_rolls_at(
        &self,
        procedure: &str,
        depth: u32,
    ) -> std::collections::BTreeMap<String, String> {
        let mut out = std::collections::BTreeMap::new();
        // Recursion is a load error; this stops the analysis if it is there.
        let Some(p) = self.procedure(procedure).filter(|_| depth < 32) else {
            return out;
        };
        let body = p.body();
        let lets = body.lets_needing_rolls();
        let calls = body.calls();
        for (name, e) in &p.results {
            if let Some(what) = self.needs_roll_at(e, &lets, &calls, depth) {
                out.insert(name.clone(), what);
            }
        }
        out
    }
}
