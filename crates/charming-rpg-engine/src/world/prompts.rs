//! Questions to a player, part way through a tick, and their answers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{EntityId, Input, Inputs, Value};

/// A question to a player, part way through a tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prompt {
    pub key: PromptKey,
    pub question: crate::timeline::Message,
    /// What a yes chooses, worked out as it was raised (see A choice in a reaction in docs/engine/rolls.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<PromptInput>,
    /// For a throw of a player's own dice, the dice it wants the faces of,
    /// in order (see Real dice in docs/engine/randomness.md). It is answered with faces, not
    /// yes or no.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dice: Vec<WantedDie>,
    /// Whether only the GM may answer it, as when accepting a throw.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gm: bool,
    /// Whether it cannot be answered no: its reaction is `required`, so a yes, with
    /// what it chooses, is the only answer (see Required reactions in docs/dsl/rolls.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    /// What went wrong in its question and labels, each shown as `ERROR`,
    /// recorded with the Prompt (see Null in docs/dsl/language-rules.md).
    #[serde(skip)]
    pub errors: Vec<String>,
}

/// The name a Prompt for faces has in place of a reaction's.
pub const THROW: &str = "engine.dice";

/// The name of the GM's Prompt to accept a throw a player entered.
pub const ACCEPT_THROW: &str = "engine.accept_dice";

/// A die a throw wants the face of: how many faces it has, and the
/// declared die it is, if it is one (see Dice in docs/dsl/dice.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WantedDie {
    pub sides: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub die: Option<String>,
}

impl WantedDie {
    /// e.g. `d20`, `d[boost]`
    pub fn text(&self) -> String {
        match &self.die {
            Some(name) => format!("d[{name}]"),
            None => format!("d{}", self.sides),
        }
    }
}

/// Dice as a throw says them, e.g. `2d20`, `1d6 + 1d[boost]`.
pub fn dice_text(dice: &[WantedDie]) -> String {
    let mut groups: Vec<(String, usize)> = Vec::new();
    for d in dice {
        let text = d.text();
        match groups.last_mut() {
            Some((last, n)) if *last == text => *n += 1,
            _ => groups.push((text, 1)),
        }
    }
    groups
        .iter()
        .map(|(t, n)| format!("{n}{t}"))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Whether `faces` fit `dice`: as many, each from 1 to its die's faces.
/// A face is a die's number for `NdM`, and its place among a declared
/// die's faces, from 1.
pub fn check_faces(dice: &[WantedDie], faces: &[u32]) -> Result<(), String> {
    if faces.len() != dice.len() {
        return Err(format!(
            "{} wants {} faces, and {} were given.",
            dice_text(dice),
            dice.len(),
            faces.len()
        ));
    }
    for (i, (d, f)) in dice.iter().zip(faces).enumerate() {
        if *f == 0 || *f > d.sides {
            return Err(format!(
                "Die {} is a {}, which has no face {f}: give one from 1 to {}.",
                i + 1,
                d.text(),
                d.sides
            ));
        }
    }
    Ok(())
}

/// An input of a reaction, as its Prompt asks it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptInput {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<crate::timeline::Message>,
    pub options: Vec<PromptOption>,
    /// Whether it chooses a list, between `min` and `max`.
    pub several: bool,
    /// Exactly this many, if it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    pub min: usize,
    /// `None` for no limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
}

/// One option of a Prompt's input: how it is named, and what it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptOption {
    pub label: crate::timeline::Message,
    pub value: Value,
    /// A few words beside it, from the input's `option_note`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<crate::timeline::Message>,
    /// A question to ask before it is chosen, from the input's `option_ask`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<crate::timeline::Message>,
}

/// What an answer chose, judged against its Prompt's inputs (see A choice in a reaction in docs/engine/rolls.md):
/// each value one of its options, as many as the input chooses, a list in
/// the order of the options. One which may be left empty, and is not
/// given, is empty. The reason, if it does not fit.
pub fn judge_answer(inputs: &[PromptInput], given: &Inputs) -> Result<Inputs, String> {
    if let Some(extra) = given.keys().find(|k| inputs.iter().all(|i| &i.name != *k)) {
        return Err(format!("That question has no input `{extra}`."));
    }
    let mut chosen = Inputs::new();
    for input in inputs {
        let name = &input.name;
        let place = |v: &Value| input.options.iter().position(|o| &o.value == v);
        let Some(given) = given.get(name) else {
            if input.several && input.min == 0 {
                chosen.insert(name.clone(), Input::List(Vec::new()));
                continue;
            }
            return Err(format!("Choose {name} first."));
        };
        if !input.several {
            match given.value().filter(|v| place(v).is_some()) {
                Some(v) => chosen.insert(name.clone(), Input::of(&v)),
                None => return Err(format!("That cannot be chosen for {name}.")),
            };
            continue;
        }
        let Input::List(items) = given else {
            return Err(format!("Choose a list for {name}."));
        };
        let mut placed = Vec::new();
        for item in items {
            match item.value().and_then(|v| place(&v).map(|i| (i, v))) {
                Some(p) => placed.push(p),
                None => return Err(format!("That cannot be chosen for {name}.")),
            }
        }
        let n = placed.len();
        if let Some(count) = input.count.filter(|c| *c != n) {
            return Err(format!("Choose {count} for {name}, not {n}."));
        }
        if n < input.min {
            return Err(format!(
                "Choose at least {} for {name}, not {n}.",
                input.min
            ));
        }
        if let Some(max) = input.max.filter(|m| n > *m) {
            return Err(format!("Choose at most {max} for {name}, not {n}."));
        }
        placed.sort_by_key(|(i, _)| *i);
        if !input.repeat && placed.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err(format!("Each can be chosen only once for {name}."));
        }
        let list = placed.into_iter().map(|(_, v)| Input::of(&v)).collect();
        chosen.insert(name.clone(), Input::List(list));
    }
    Ok(chosen)
}

/// The values of what an answer chose, as a reaction's effects read them.
pub fn answer_values(chosen: &Inputs) -> BTreeMap<String, Value> {
    chosen
        .iter()
        .filter_map(|(k, v)| v.value().map(|v| (k.clone(), v)))
        .collect()
}

/// Identifies a Prompt, so a rerun of its tick can check it reached the
/// same one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PromptKey {
    /// How many Prompts came before it in the tick.
    pub index: usize,
    pub reaction: String,
    /// Whose decision it is.
    pub actor: EntityId,
    /// The roll it is about, e.g. `check: 20`, or the step of a walk, e.g.
    /// `step 3 to (4, 5)`.
    pub roll: String,
}

/// An answer to a Prompt, and the Timeline entry recording it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Answer {
    pub key: PromptKey,
    pub yes: bool,
    /// What a yes chose (see A choice in a reaction in docs/engine/rolls.md).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: Inputs,
    pub by: crate::timeline::Answerer,
    pub entry: u64,
    /// For a throw, the faces entered, in the order of its dice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<u32>,
    /// For a throw, rolled by the generator after all: the faces were not
    /// entered, and the rest of the tick's throws are not asked for either.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub generator: bool,
}
