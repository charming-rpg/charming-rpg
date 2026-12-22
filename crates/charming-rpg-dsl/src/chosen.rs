//! Triggers chosen, not written: what a trigger made on the page does, and
//! who sets it off, as the `effect` and `who` its scenario's block would
//! have, and read back from them (see Triggers in docs/engine/maps.md).
//!
//! A trigger made so is the trigger its block would be: its effect is
//! built here as the loader builds `effect "emit"`, `effect "move"` or
//! `effect "start_encounter"` with `trigger.entity` as its target, so it
//! runs by the code which runs a written one. What a trigger made so is,
//! for the page's Edit, its list and Take its maps, is read from those
//! fields, not remembered apart.
//!
//! An ending's rewards are chosen the same way: a `Reward` is one of the
//! game's procedures offered by its `label`, with its values and whom it is
//! given to, built as the `effect` an ending's block would hold (see
//! Procedures offered as rewards in docs/dsl/procedures.md).

use serde::{Deserialize, Serialize};

use crate::decimal::Decimal;
use crate::expr::{Expr, ExprKind};
use crate::model::{AttrType, EffectDef, EffectKind, GameDefinition, ParamType};

/// What a trigger made on the page does, beside its note and stop: one
/// thing at most.
#[derive(Debug, Clone, PartialEq)]
pub enum Does {
    /// Sends `event` to whoever set it off, with these values, each a
    /// number, text, or true or false, in the order the event declares
    /// its parameters.
    Event {
        event: String,
        args: Vec<(String, Expr)>,
    },
    /// Moves whoever set it off to the entity with this key, which holds a
    /// map, where its `entry` says.
    Move(String),
    /// Starts the scenario's prepared encounter of this name.
    Encounter(String),
    /// Ends the scenario with the scenario's ending of this name.
    EndScenario(String),
}

/// A name read as the loader reads `<root>.<name>`.
fn path(root: &str, name: &str) -> Expr {
    Expr::new(
        ExprKind::GetAttr(
            Box::new(Expr::new(ExprKind::Var(root.to_string()), None)),
            name.to_string(),
        ),
        None,
    )
}

/// The name in `<root>.<name>`, if `e` is that.
fn path_name<'a>(e: &'a Expr, root: &str) -> Option<&'a str> {
    match &e.kind {
        ExprKind::GetAttr(inner, name) if matches!(&inner.kind, ExprKind::Var(r) if r == root) => {
            Some(name)
        }
        _ => None,
    }
}

/// Whoever set the trigger off: `trigger.entity`.
fn setter() -> Expr {
    path("trigger", "entity")
}

fn is_setter(e: &Expr) -> bool {
    path_name(e, "trigger") == Some("entity")
}

/// Whether a value is one a trigger can be given, written out: a number,
/// text, or true or false.
pub fn is_literal(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Number(_) | ExprKind::String(_) | ExprKind::Bool(_)
    )
}

impl Does {
    /// Its effects, as the loader builds them from the block `hcl` writes.
    pub fn effects(&self) -> Vec<EffectDef> {
        let kind = match self {
            Does::Event { event, args } => EffectKind::Emit {
                event: event.clone(),
                target: Some(setter()),
                targets: None,
                args: args.clone(),
            },
            Does::Move(to) => EffectKind::Move {
                entity: setter(),
                to: Some(path("entity", to)),
                at: None,
            },
            Does::Encounter(name) => EffectKind::StartEncounter {
                with: None,
                encounter: Some(path("encounter", name)),
            },
            Does::EndScenario(name) => EffectKind::EndScenario {
                message: None,
                ending: Some(path("ending", name)),
            },
        };
        vec![EffectDef {
            kind,
            for_each: None,
            when: None,
            span: None,
        }]
    }

    /// What a trigger's effects do, if a trigger made on the page could
    /// have them: `Some(None)` for none, and `None` for effects written in
    /// the text which do more.
    pub fn of(effects: &[EffectDef]) -> Option<Option<Does>> {
        let effect = match effects {
            [] => return Some(None),
            [one] if one.when.is_none() && one.for_each.is_none() => one,
            _ => return None,
        };
        let does = match &effect.kind {
            EffectKind::Emit {
                event,
                target: Some(target),
                targets: None,
                args,
            } if is_setter(target) && args.iter().all(|(_, e)| is_literal(e)) => Does::Event {
                event: event.clone(),
                args: args.clone(),
            },
            EffectKind::Move {
                entity,
                to: Some(to),
                at: None,
            } if is_setter(entity) => Does::Move(path_name(to, "entity")?.to_string()),
            EffectKind::StartEncounter {
                with: None,
                encounter: Some(encounter),
            } => Does::Encounter(path_name(encounter, "encounter")?.to_string()),
            EffectKind::EndScenario {
                message: None,
                ending: Some(ending),
            } => Does::EndScenario(path_name(ending, "ending")?.to_string()),
            _ => return None,
        };
        Some(Some(does))
    }

    /// Its `effect` block, as a scenario writes it, each line indented by
    /// `indent`, leaving out each value given which is `left_out`, such as
    /// one at its default.
    pub fn hcl(&self, indent: &str, left_out: impl Fn(&str, &Expr) -> bool) -> String {
        let mut out = String::new();
        let mut line = |text: &str| {
            out.push_str(indent);
            out.push_str(text);
            out.push('\n');
        };
        match self {
            Does::Event { event, args } => {
                line("effect \"emit\" {");
                line(&format!("  event  = {event}"));
                line("  target = trigger.entity");
                let written: Vec<&(String, Expr)> =
                    args.iter().filter(|(n, e)| !left_out(n, e)).collect();
                if !written.is_empty() {
                    let width = written.iter().map(|(n, _)| n.len()).max().unwrap_or(0);
                    line("  args {");
                    for (name, value) in written {
                        line(&format!("    {name:width$} = {}", literal_hcl(value)));
                    }
                    line("  }");
                }
                line("}");
            }
            Does::Move(to) => {
                line("effect \"move\" {");
                line("  entity = trigger.entity");
                line(&format!("  to     = entity.{to}"));
                line("}");
            }
            Does::Encounter(name) => {
                line("effect \"start_encounter\" {");
                line(&format!("  encounter = encounter.{name}"));
                line("}");
            }
            Does::EndScenario(name) => {
                line("effect \"end_scenario\" {");
                line(&format!("  ending = ending.{name}"));
                line("}");
            }
        }
        out
    }
}

/// A value written out as the language writes it.
pub fn literal_hcl(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Number(n) => n.to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::String(s) => crate::map_hcl::quoted(s),
        _ => "null".to_string(),
    }
}

/// `who` for anyone of a type: `is_a(each, entity_type.<type>)`.
pub fn who_of_type(entity_type: &str) -> Expr {
    Expr::new(
        ExprKind::Call(
            "is_a".to_string(),
            vec![
                Expr::new(ExprKind::Var("each".to_string()), None),
                path("entity_type", entity_type),
            ],
        ),
        None,
    )
}

/// The type a `who` is for, if it is `is_a(each, entity_type.<type>)`.
pub fn type_of_who(who: &Expr) -> Option<&str> {
    match &who.kind {
        ExprKind::Call(f, args) if f == "is_a" => match args.as_slice() {
            [each, ty] if matches!(&each.kind, ExprKind::Var(v) if v == "each") => {
                path_name(ty, "entity_type")
            }
            _ => None,
        },
        _ => None,
    }
}

/// A value a reward is given, written out: a number, text, true or false,
/// or a definition of the game's by its key, tagged by `kind`, e.g.
/// `{"kind": "number", "value": "100"}`, as the API tags every enum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Given {
    Number(Decimal),
    Text(String),
    Bool(bool),
    Definition(String),
}

impl Given {
    fn expr(&self) -> Expr {
        match self {
            Given::Number(n) => Expr::new(ExprKind::Number(*n), None),
            Given::Text(s) => Expr::new(ExprKind::String(s.clone()), None),
            Given::Bool(b) => Expr::new(ExprKind::Bool(*b), None),
            Given::Definition(key) => path("definition", key),
        }
    }

    fn of(e: &Expr) -> Option<Given> {
        match &e.kind {
            ExprKind::Number(n) => Some(Given::Number(*n)),
            ExprKind::String(s) => Some(Given::Text(s.clone())),
            ExprKind::Bool(b) => Some(Given::Bool(*b)),
            _ => path_name(e, "definition").map(|k| Given::Definition(k.to_string())),
        }
    }

    fn hcl(&self) -> String {
        match self {
            Given::Number(n) => n.to_string(),
            Given::Text(s) => crate::map_hcl::quoted(s),
            Given::Bool(b) => b.to_string(),
            Given::Definition(key) => format!("definition.{key}"),
        }
    }
}

/// Whom a reward is given to: `{"kind": "seated"}`, or `{"kind": "entity",
/// "value": "treasure"}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum GivenTo {
    /// Each of the characters in the seats, `for_each = seated()`, whoever
    /// fills them.
    Seated,
    /// The scenario's entity with this key.
    Entity(String),
}

/// What a reward made on the page gives, as the ending's effect its block
/// would have: one of the game's procedures which it offers, with the
/// values given to its parameters, and whom it is given to (see
/// Procedures offered as rewards in docs/dsl/procedures.md).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reward {
    pub procedure: String,
    /// Whom it is given to, if the procedure has a parameter of an entity
    /// type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Recipient>,
    /// The values given to its other parameters, each a number, text,
    /// true or false, or a definition, in the order they are written. One
    /// at its default need not be given.
    #[serde(default)]
    pub values: Vec<Named>,
}

/// A value given to a parameter, by its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    pub value: Given,
}

/// The parameter of an entity type a reward is given by, and whom it is
/// given to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recipient {
    pub param: String,
    pub whom: GivenTo,
}

impl Reward {
    /// Its effect, as the loader builds `effect "<procedure>"` from the
    /// block `hcl` writes: a call with its arguments in written order, whom
    /// it is given to first.
    pub fn effects(&self) -> Vec<EffectDef> {
        let mut args = Vec::new();
        let mut for_each = None;
        if let Some(Recipient { param, whom }) = &self.to {
            match whom {
                GivenTo::Seated => {
                    for_each = Some(Expr::new(
                        ExprKind::Call("seated".to_string(), vec![]),
                        None,
                    ));
                    args.push((
                        param.clone(),
                        Expr::new(ExprKind::Var("each".to_string()), None),
                    ));
                }
                GivenTo::Entity(key) => args.push((param.clone(), path("entity", key))),
            }
        }
        args.extend(self.values.iter().map(|v| (v.name.clone(), v.value.expr())));
        vec![EffectDef {
            kind: EffectKind::Call {
                procedure: self.procedure.clone(),
                name: None,
                args,
            },
            for_each,
            when: None,
            span: None,
        }]
    }

    /// The rewards an ending's effects are, if the page could have made
    /// them all, or why not: each effect a call to a procedure the game
    /// offers, with nothing but written values, and given to each character
    /// in a seat or to one entity named.
    pub fn of(game: &GameDefinition, effects: &[EffectDef]) -> Result<Vec<Reward>, String> {
        let mut rewards = Vec::new();
        for (i, e) in effects.iter().enumerate() {
            let which = format!("its effect {}", i + 1);
            let EffectKind::Call {
                procedure,
                name: None,
                args,
            } = &e.kind
            else {
                return Err(format!(
                    "{which} is not a call to one of the game's procedures"
                ));
            };
            let Some(p) = game.procedure(procedure).filter(|p| p.label.is_some()) else {
                return Err(format!(
                    "{which} is `{procedure}`, which the game does not offer as a reward"
                ));
            };
            if e.when.is_some() {
                return Err(format!("{which} has a `when`"));
            }
            let entity = p
                .params
                .iter()
                .find(|p| matches!(p.ty, Some(ParamType::Value(AttrType::Entity(_)))))
                .map(|p| p.name.as_str());
            let seated = match &e.for_each {
                None => false,
                Some(list) if is_seated(list) => true,
                Some(_) => {
                    return Err(format!(
                        "{which} is for something other than the characters in the seats"
                    ));
                }
            };
            let mut to = None;
            let mut values = Vec::new();
            for (name, value) in args {
                if Some(name.as_str()) == entity {
                    let whom = if seated {
                        matches!(&value.kind, ExprKind::Var(v) if v == "each")
                            .then_some(GivenTo::Seated)
                    } else {
                        path_name(value, "entity").map(|k| GivenTo::Entity(k.to_string()))
                    };
                    let Some(whom) = whom else {
                        return Err(format!(
                            "{which} gives `{name}` to something other than each character in a seat or one entity"
                        ));
                    };
                    to = Some(Recipient {
                        param: name.clone(),
                        whom,
                    });
                } else if let Some(given) = Given::of(value) {
                    values.push(Named {
                        name: name.clone(),
                        value: given,
                    });
                } else {
                    return Err(format!("{which} gives `{name}` a value worked out"));
                }
            }
            if let Some(param) = entity
                && to.is_none()
            {
                return Err(format!("{which} does not say who `{param}` is"));
            }
            if seated && entity.is_none() {
                return Err(format!(
                    "{which} is for each character, but gives to no one"
                ));
            }
            rewards.push(Reward {
                procedure: procedure.clone(),
                to,
                values,
            });
        }
        Ok(rewards)
    }

    /// Its `effect` block, as a scenario writes it, each line indented by
    /// `indent`.
    pub fn hcl(&self, indent: &str) -> String {
        let mut lines: Vec<(String, String)> = Vec::new();
        if let Some(Recipient { param, whom }) = &self.to {
            match whom {
                GivenTo::Seated => {
                    lines.push(("for_each".into(), "seated()".into()));
                    lines.push((param.clone(), "each".into()));
                }
                GivenTo::Entity(key) => lines.push((param.clone(), format!("entity.{key}"))),
            }
        }
        lines.extend(self.values.iter().map(|v| (v.name.clone(), v.value.hcl())));
        let width = lines.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
        let mut out = format!(
            "{indent}effect {} {{\n",
            crate::map_hcl::quoted(&self.procedure)
        );
        for (key, value) in lines {
            out.push_str(&format!("{indent}  {key:width$} = {value}\n"));
        }
        out.push_str(&format!("{indent}}}\n"));
        out
    }
}

/// Whether a list is `seated()`.
fn is_seated(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Call(f, args) if f == "seated" && args.is_empty())
}

/// An ending's words, as its block holds them: each `None` is left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EndingWords {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_aloud: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rewards: Option<String>,
    /// A condition on the world, as written, kept as it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub likely: Option<String>,
    /// The words (`read_aloud`, `notes`, `rewards`) which are templates, held
    /// as the language writes them, `"${entity.wren.name} wins"`, so a form
    /// which changes another of the block's words keeps them. Every other
    /// word is text as typed, which is written literally.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templated: Vec<String>,
}

/// The `ending` block a scenario holds for `name`: its words, then each
/// reward as its `effect` block.
pub fn ending_hcl(name: &str, words: &EndingWords, rewards: &[Reward]) -> String {
    let mut lines: Vec<(&str, String)> = Vec::new();
    let mut put = |key: &'static str, value: &Option<String>| {
        if let Some(v) = value {
            let text = if !words.templated.iter().any(|t| t == key) {
                crate::map_hcl::quoted(v)
            } else if v.starts_with("<<") {
                v.clone()
            } else {
                format!("\"{}\"", v.replace('\n', "\\n"))
            };
            lines.push((key, text));
        }
    };
    put("label", &words.label);
    put("read_aloud", &words.read_aloud);
    put("notes", &words.notes);
    put("rewards", &words.rewards);
    if let Some(likely) = &words.likely {
        lines.push(("likely", likely.clone()));
    }
    let width = lines.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
    let mut out = format!("ending {} {{\n", crate::map_hcl::quoted(name));
    for (key, value) in &lines {
        out.push_str(&format!("  {key:width$} = {value}\n"));
    }
    for (i, reward) in rewards.iter().enumerate() {
        if i == 0 && !lines.is_empty() {
            out.push('\n');
        }
        out.push_str(&reward.hcl("  "));
    }
    out.push_str("}\n");
    out
}
