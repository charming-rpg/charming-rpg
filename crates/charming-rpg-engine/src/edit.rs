//! Edits: changing a finished character's choices, and applying the change
//! to the character as play has left it (see Editing a character in play in docs/engine/characters.md).
//!
//! An edit is a draft. The character is worked out twice, from the choices
//! it was made from and from the edit's, under the same version of its game
//! system, and what differs between the two is the change. Each attribute's
//! edit policy says how the change meets the character as it is now, so play
//! is never undone. Like the rest of drafts, nothing here touches storage or
//! a clock.

use std::collections::BTreeMap;

use charming_rpg_dsl::model::{AttrType, ChoiceProcessDef, EditPolicy, GameDefinition, Revisit};
use serde::{Deserialize, Serialize};

use crate::draft::{
    Choice, Draft, DraftError, DraftRoll, Finished, HeldItem, Level, Replayed, definition_name,
    finish_reads, step_writes,
};
use crate::eval::Eval;
use crate::view::format_value;
use crate::world::{Value, World};

type Result<T> = std::result::Result<T, DraftError>;

/// What an edit changes, carried by its draft.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Editing {
    /// The character: its id in the library, or its key in a world.
    pub character: String,
    /// Its name as the edit began, for "Editing Red".
    pub name: String,
    /// The world it is seated in; none for the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<String>,
    /// The library character it is, for a world's, which the seat's holder may
    /// change for another: an edit is of this one, not of whoever sits there
    /// later. None for an edit started before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    /// The choices and rolls it was made from, which the old finish is
    /// worked out from: creation's, or, for a level revised, the level's.
    pub choices: BTreeMap<String, Choice>,
    pub rolls: BTreeMap<String, DraftRoll>,
    /// A level being gained, which had no choices before (see Advancement in docs/engine/characters.md).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gaining: bool,
    /// The last level, taken back: the character had it before the edit,
    /// and has it no longer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_back: Option<Level>,
    /// How much of the log was there before the edit: the rest is what
    /// the edit rolled.
    #[serde(default)]
    pub log_from: usize,
    /// Clashes answered, by attribute.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub answers: BTreeMap<String, Keep>,
    /// Sent to the GM, and waiting: the player cannot change it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requested: bool,
    /// Why the GM sent it back, the last time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_back: Option<String>,
}

/// An edit applied to a character, as Review showed it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedEdit {
    /// Milliseconds since the Unix epoch. Only recorded: nothing reads it.
    pub at: u64,
    /// The world it was applied in; none for the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<String>,
    pub change: Change,
}

/// A seated library character's choices, as a world keeps them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeatChoices {
    pub made_from: Draft,
    /// Edits applied in this world, to go back to the library with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edits: Vec<AppliedEdit>,
}

/// Which value a clash keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// The character's, as play left it.
    Now,
    /// The edit's.
    Edit,
}

/// The character as it is now: in the library, or in play.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Current {
    pub name: String,
    pub attributes: BTreeMap<String, Value>,
    pub items: Vec<HeldItem>,
}

impl From<Finished> for Current {
    fn from(f: Finished) -> Self {
        Current {
            name: f.name,
            attributes: f.attributes,
            items: f.items,
        }
    }
}

/// One value the edit changes, on the character as it is now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ValueChange {
    /// `name`, or a stored attribute.
    pub attribute: String,
    pub label: String,
    pub was: String,
    pub will: String,
    /// What it is set to.
    pub value: Value,
    /// What changed it, where that was not a choice of its own, e.g. "Grit
    /// 3 → 4".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
}

/// Something held, taken away or made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemChange {
    #[serde(flatten)]
    pub item: HeldItem,
    pub label: String,
}

/// An ability the edit readies, or puts away, whether it is held or made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadyChange {
    #[serde(flatten)]
    pub item: ItemChange,
    pub ready: bool,
}

/// A value play has changed since the character was made, which the edit
/// changes too, under `replace`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clash {
    pub attribute: String,
    pub label: String,
    /// When the character was made.
    pub made: String,
    pub now: String,
    pub edit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Keep>,
}

/// What an edit does to the character as it is now (see Editing on the page in
/// docs/page/editing-a-character.md).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Change {
    /// The labels of the steps changed, in their order.
    pub steps: Vec<String>,
    /// A step marked `"gm"` changed, so in a world the GM must apply it.
    pub needs_gm: bool,
    /// By attribute name, `name` first.
    pub values: Vec<ValueChange>,
    /// What is taken away, and what is made.
    pub removed: Vec<ItemChange>,
    pub added: Vec<ItemChange>,
    /// Which abilities the edit readies or puts away, of those it leaves
    /// and those it makes: as a level's Prepared spells step chose (see
    /// Advancement in ENGINE.md).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub readied: Vec<ReadyChange>,
    pub clashes: Vec<Clash>,
    /// What the edit leaves alone, and why: values kept by `"keep"`, or
    /// which `"raise"` does not lower, and items which are no longer there
    /// to take away.
    pub notes: Vec<String>,
    /// What stops it being applied, besides an unanswered clash.
    pub problems: Vec<String>,
}

impl Change {
    /// Nothing stops it: every clash is answered, and nothing is refused.
    pub fn can_apply(&self) -> bool {
        self.problems.is_empty() && self.clashes.iter().all(|c| c.answer.is_some())
    }

    /// Whether it changes anything at all.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
            && self.removed.is_empty()
            && self.added.is_empty()
            && self.readied.is_empty()
    }

    /// One line for the Timeline and an offer: "Skills, Fencing 2 → 0,
    /// Lore 0 → 2".
    pub fn summary(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.steps.is_empty() {
            parts.push(self.steps.join(" and "));
        }
        for v in &self.values {
            parts.push(format!("{} {} → {}", v.label, v.was, v.will));
        }
        for i in &self.removed {
            parts.push(format!("{} taken away", i.label));
        }
        for i in &self.added {
            parts.push(format!("{} added", i.label));
        }
        parts.join(", ")
    }
}

/// An edit of a character made from `made_from`, under the version of the
/// game system it is played by now. It goes on from the stored draft: its
/// choices, the steps reached, its generator and its log.
pub fn start(
    game: &GameDefinition,
    made_from: &Draft,
    character: &str,
    name: &str,
    world: Option<&str>,
) -> Draft {
    let mut draft = made_from.clone();
    draft.version = game.system.version.clone();
    draft.revision = 1;
    // A finished character has been through every step, however it was made
    // (a client of the API need not reach them), so an edit may go to any.
    let steps = game.choice_process.iter().flat_map(|p| &p.steps);
    for id in steps.map(|s| s.id.as_str()).chain(["review"]) {
        if !draft.reached.iter().any(|r| r == id) {
            draft.reached.push(id.to_string());
        }
    }
    draft.editing = Some(Editing {
        character: character.to_string(),
        name: name.to_string(),
        world: world.map(str::to_string),
        library: None,
        choices: made_from.choices.clone(),
        rolls: made_from.rolls.clone(),
        gaining: false,
        taken_back: None,
        log_from: made_from.log.len(),
        answers: BTreeMap::new(),
        requested: false,
        sent_back: None,
    });
    draft
}

/// A level gained by a character made from `made_from`, as an edit of it:
/// the advancement's steps, worked out on the character replayed (see
/// Advancement in docs/engine/characters.md).
pub fn start_level(
    game: &GameDefinition,
    made_from: &Draft,
    character: &str,
    name: &str,
    world: Option<&str>,
) -> Result<Draft> {
    let mut draft = crate::draft::new_level(game, made_from)?;
    draft.editing = Some(Editing {
        character: character.to_string(),
        name: name.to_string(),
        world: world.map(str::to_string),
        library: None,
        choices: BTreeMap::new(),
        rolls: BTreeMap::new(),
        gaining: true,
        taken_back: None,
        log_from: made_from.log.len(),
        answers: BTreeMap::new(),
        requested: false,
        sent_back: None,
    });
    Ok(draft)
}

/// One of the levels a character made from `made_from` has gained, by its
/// place among them from 0, revised as an edit: its choices and rolls,
/// worked out on the character as the levels before it left it, and the
/// levels after it replayed after (see A level's record in docs/engine/characters.md).
pub fn start_level_edit(
    game: &GameDefinition,
    made_from: &Draft,
    index: usize,
    character: &str,
    name: &str,
    world: Option<&str>,
) -> Result<Draft> {
    let Some(level) = made_from.levels.get(index) else {
        return Err(DraftError::Refused(format!(
            "{name} has gained {} levels, so there is no level {} to revise",
            made_from.levels.len(),
            index + 1
        )));
    };
    let mut before = made_from.clone();
    before.levels.truncate(index);
    let mut draft = crate::draft::new_level(game, &before)?;
    draft.choices = level.choices.clone();
    draft.rolls = level.rolls.clone();
    draft.levels = made_from.levels[index + 1..].to_vec();
    // Every step of the level has been reached, as for any edit
    if let Some(process) = &game.advancement {
        for id in process
            .steps
            .iter()
            .map(|s| s.id.as_str())
            .chain(["review"])
        {
            if !draft.reached.iter().any(|r| r == id) {
                draft.reached.push(id.to_string());
            }
        }
    }
    draft.editing = Some(Editing {
        character: character.to_string(),
        name: name.to_string(),
        world: world.map(str::to_string),
        library: None,
        choices: level.choices.clone(),
        rolls: level.rolls.clone(),
        gaining: false,
        taken_back: None,
        log_from: made_from.log.len(),
        answers: BTreeMap::new(),
        requested: false,
        sent_back: None,
    });
    Ok(draft)
}

/// The last level a character made from `made_from` gained, taken back, as
/// an edit: the character without it, the difference applied as any edit's
/// is, so what play did since stays (see A level's record in docs/engine/characters.md).
pub fn take_back_level(
    game: &GameDefinition,
    made_from: &Draft,
    character: &str,
    name: &str,
    world: Option<&str>,
) -> Result<Draft> {
    let mut draft = start(game, made_from, character, name, world);
    let Some(last) = draft.levels.pop() else {
        return Err(DraftError::Refused(format!(
            "{name} has gained no levels to take back"
        )));
    };
    if let Some(e) = &mut draft.editing {
        e.taken_back = Some(last);
    }
    Ok(draft)
}

/// The levels a character made from `made_from` has gained, in order, each
/// by the name of the class its `advance` step chose, e.g. "Warden" (see A level's record in docs/engine/characters.md). Empty for a game with no advancement.
pub fn levels_gained(game: &GameDefinition, made_from: &Draft) -> Vec<String> {
    let Some(advancement) = game.advancement.as_ref() else {
        return Vec::new();
    };
    // A level of an advancement with no class is said by its number alone
    let Some(step) = advancement
        .steps
        .first()
        .filter(|_| !advancement.classless())
    else {
        return vec![String::new(); made_from.levels.len()];
    };
    made_from
        .levels
        .iter()
        .map(|level| match level.choices.get(&step.id) {
            Some(Choice::Picked(chosen)) => chosen
                .first()
                .map(|d| definition_name(game, d))
                .unwrap_or_default(),
            _ => String::new(),
        })
        .collect()
}

/// What the character keeps of an applied edit: its choices, rolls and log,
/// to be edited again later. A level gained is kept as one more level.
pub fn made_from(draft: &Draft) -> Draft {
    if let Some(base) = &draft.base {
        let mut kept = (**base).clone();
        kept.levels.push(Level {
            choices: draft.choices.clone(),
            rolls: draft.rolls.clone(),
        });
        kept.levels.extend(draft.levels.iter().cloned());
        kept.log.clone_from(&draft.log);
        kept.rng = draft.rng;
        kept.editing = None;
        kept.design.clone_from(&draft.design);
        return kept;
    }
    let mut kept = draft.clone();
    kept.editing = None;
    kept
}

/// The rolls an edit made, as its log says them.
pub fn rolled(draft: &Draft) -> Vec<String> {
    let from = draft
        .editing
        .as_ref()
        .map_or(draft.log.len(), |e| e.log_from);
    draft.log.iter().skip(from).cloned().collect()
}

/// What an edit would do to the character as it is now. The new finish must
/// follow the rules; the old is worked out as the stored choices make it
/// now, whatever is wrong with it.
pub fn change(game: &GameDefinition, draft: &Draft, now: &Current) -> Result<Change> {
    let Some(editing) = &draft.editing else {
        return Err(DraftError::Broken("this draft is not an edit".into()));
    };
    let before = original(draft, editing);
    let was = Replayed::new(game, &before)?;
    let old = was.finish_unchecked()?;
    // The draft is replayed once, for what its steps write, what `finish`
    // reads and what it finishes as
    let (steps, now_replayed) = Steps::of(game, draft, &was, editing)?;
    let replayed = match now_replayed {
        Some(r) => r,
        None => Replayed::new(game, draft)?,
    };
    let new = match replayed.finish() {
        Ok(f) => f,
        Err(DraftError::Refused(why)) => {
            // Review lists what is wrong with the draft itself; the change
            // is worked out from it as far as it goes.
            let mut change = diff(
                game,
                &steps,
                &replayed.finish_unchecked()?,
                &old,
                now,
                editing,
            )?;
            change.problems.insert(0, why);
            return Ok(change);
        }
        Err(e) => return Err(e),
    };
    diff(game, &steps, &new, &old, now, editing)
}

/// The character as it was before the edit, as a draft: a level's old
/// finish is the character it advances, or, revised, with its old choices
/// and the levels after it; an edit's is the stored choices, with the levels
/// gained after them, the last too if it is taken back.
fn original(draft: &Draft, editing: &Editing) -> Draft {
    let old_level = || Level {
        choices: editing.choices.clone(),
        rolls: editing.rolls.clone(),
    };
    match &draft.base {
        Some(base) if editing.gaining => (**base).clone(),
        Some(base) => {
            let mut before = (**base).clone();
            before.levels.push(old_level());
            before.levels.extend(draft.levels.iter().cloned());
            before
        }
        None => {
            let mut before = draft.clone();
            before.choices = editing.choices.clone();
            before.rolls = editing.rolls.clone();
            before.levels.extend(editing.taken_back.clone());
            before
        }
    }
}

/// What the steps of an edit wrote, and its old choices wrote, by step,
/// and what `finish` read: of creation's steps, or a level's.
struct Steps {
    level: bool,
    writes: Vec<(String, Vec<String>)>,
    old_writes: Vec<(String, Vec<String>)>,
    reads: BTreeMap<String, Vec<String>>,
}

impl Steps {
    /// What the steps write and read, and, unless the level was taken back,
    /// the draft replayed to find out, for what it finishes as.
    fn of<'g, 'd>(
        game: &'g GameDefinition,
        draft: &'d Draft,
        before: &Replayed<'g, '_>,
        editing: &Editing,
    ) -> Result<(Self, Option<Replayed<'g, 'd>>)> {
        if let Some(taken) = &editing.taken_back {
            // The level taken back, on the character without it: every
            // step it had goes
            let mut without = draft.clone();
            without.editing = None;
            let mut level = crate::draft::new_level(game, &without)?;
            level.choices = taken.choices.clone();
            level.rolls = taken.rolls.clone();
            let steps = Steps {
                level: true,
                writes: Vec::new(),
                old_writes: step_writes(game, &level)?,
                reads: finish_reads(game, &level)?,
            };
            return Ok((steps, None));
        }
        let old_writes = match &draft.base {
            Some(_) if editing.gaining => Vec::new(),
            Some(_) => {
                let mut old = draft.clone();
                old.choices = editing.choices.clone();
                old.rolls = editing.rolls.clone();
                step_writes(game, &old)?
            }
            None => before.step_writes(),
        };
        let replayed = Replayed::new(game, draft)?;
        let steps = Steps {
            level: draft.base.is_some(),
            writes: replayed.step_writes(),
            old_writes,
            reads: replayed.finish_reads(),
        };
        Ok((steps, Some(replayed)))
    }
}

/// Writes a value as the page does.
fn text(game: &GameDefinition, v: &Value) -> String {
    let world = World::empty(0);
    format_value(&Eval::new(game, &world), v)
}

/// What a revision is worked out against: the game, the process whose steps
/// and policies it follows, and the character as it was made, is now and
/// would be.
struct Revision<'a> {
    game: &'a GameDefinition,
    steps: &'a Steps,
    creation: &'a ChoiceProcessDef,
    process: &'a ChoiceProcessDef,
    new: &'a Finished,
    old: &'a Finished,
    now: &'a Current,
    editing: &'a Editing,
}

fn diff(
    game: &GameDefinition,
    steps: &Steps,
    new: &Finished,
    old: &Finished,
    now: &Current,
    editing: &Editing,
) -> Result<Change> {
    let creation = game
        .choice_process
        .as_ref()
        .ok_or_else(|| DraftError::Broken("no character creation".into()))?;
    // A level's steps are the advancement's, and its policies too, then
    // creation's (see Advancement in docs/engine/characters.md)
    let process = match &game.advancement {
        Some(a) if steps.level => a,
        _ => creation,
    };
    let revision = Revision {
        game,
        steps,
        creation,
        process,
        new,
        old,
        now,
        editing,
    };
    let mut change = Change::default();
    let direct = revision.changed_steps(&mut change);
    // A level gained, revised or taken back waits for the GM in a world, if
    // the advancement says so, whichever steps it changed (see Advancement in docs/engine/characters.md)
    change.needs_gm |= steps.level && process.gm_approves;
    revision.changed_values(&direct, &mut change);
    revision.changed_items(&mut change);
    Ok(change)
}

/// A character's value of an attribute, `name` among them.
fn value_of(f: &Finished, a: &str) -> Value {
    if a == "name" {
        Value::String(f.name.clone())
    } else {
        f.attributes.get(a).cloned().unwrap_or(Value::Null)
    }
}

/// The definitions of what a character holds in a holder, in order.
fn held(f: &Finished, holder: &str) -> Vec<String> {
    let mut out: Vec<String> = f
        .items
        .iter()
        .filter(|i| i.holder == holder)
        .map(|i| i.definition.clone())
        .collect();
    out.sort();
    out
}

impl Revision<'_> {
    fn label(&self, attribute: &str) -> String {
        match attribute {
            "name" => "Name".to_string(),
            a => self
                .game
                .attribute(&self.process.creates, a)
                .and_then(|d| d.label.clone())
                .unwrap_or_else(|| a.to_string()),
        }
    }

    /// The steps changed: those whose values or items differ. Gives the
    /// attributes and holders they write.
    fn changed_steps(&self, change: &mut Change) -> Vec<String> {
        let (new, old) = (self.new, self.old);
        let (writes, old_writes) = (&self.steps.writes, &self.steps.old_writes);
        let mut direct: Vec<String> = Vec::new();
        for step in &self.process.steps {
            let mine = writes.iter().find(|(id, _)| *id == step.id).map(|w| &w.1);
            let theirs = old_writes
                .iter()
                .find(|(id, _)| *id == step.id)
                .map(|w| &w.1);
            let targets: Vec<&String> = mine.into_iter().chain(theirs).flatten().collect();
            let differs =
                |t: &str| value_of(new, t) != value_of(old, t) || held(new, t) != held(old, t);
            // A step which applied and no longer does, or the other way, changed
            // too, as what it chose comes or goes.
            let came_or_went = mine.is_some() != theirs.is_some();
            if came_or_went || targets.iter().any(|t| differs(t)) {
                change.steps.push(step.label.clone());
                change.needs_gm |= step.revisit == Revisit::Gm;
                direct.extend(targets.into_iter().cloned());
            }
        }
        direct
    }

    /// Values, `name` first, then by attribute, each as its policy says.
    fn changed_values(&self, direct: &[String], change: &mut Change) {
        let (new, old) = (self.new, self.old);
        let mut names: Vec<String> = vec!["name".to_string()];
        for a in old.attributes.keys().chain(new.attributes.keys()) {
            if !names.contains(a) {
                names.push(a.clone());
            }
        }
        names[1..].sort();
        // The choices changed, by attribute, which other values follow from.
        let mut causes: Vec<(&String, String)> = Vec::new();
        for a in &names {
            let (o, n) = (value_of(old, a), value_of(new, a));
            if o != n && direct.contains(a) {
                causes.push((
                    a,
                    format!(
                        "{} {} → {}",
                        self.label(a),
                        text(self.game, &o),
                        text(self.game, &n)
                    ),
                ));
            }
        }
        for a in &names {
            self.changed_value(a, direct, &causes, change);
        }
    }

    /// One attribute's change, if it has one.
    fn changed_value(
        &self,
        a: &String,
        direct: &[String],
        causes: &[(&String, String)],
        change: &mut Change,
    ) {
        let (game, now, creation, process) = (self.game, self.now, self.creation, self.process);
        let (o, n) = (value_of(self.old, a), value_of(self.new, a));
        if o == n {
            return;
        }
        let def = game.attribute(&process.creates, a);
        // A seat's own value is the seat's (see Decks and making entities in docs/engine/decks.md).
        if def.is_some_and(|d| d.seat) {
            return;
        }
        let number = def.is_some_and(|d| d.ty == AttrType::Number);
        let own = process.on_edit.iter().any(|o| o.attribute == *a);
        let policy = if own {
            process.edit_policy(a, number)
        } else {
            creation.edit_policy(a, number)
        };
        let current = if a == "name" {
            Value::String(now.name.clone())
        } else {
            now.attributes.get(a).cloned().unwrap_or(Value::Null)
        };
        let because = if direct.contains(a) {
            None
        } else {
            // What `finish` read to set it, or every choice changed, if it
            // is not one `finish` sets.
            let read = self.steps.reads.get(a);
            let mine: Vec<&str> = causes
                .iter()
                .filter(|(x, _)| read.is_none_or(|r| r.contains(x)))
                .map(|(_, c)| c.as_str())
                .collect();
            (!mine.is_empty()).then(|| mine.join(", "))
        };
        let added = match (&o, &n, &current) {
            (Value::Number(o), Value::Number(n), Value::Number(c)) => n
                .checked_sub(*o)
                .and_then(|d| c.checked_add(d))
                .map(Value::Number),
            _ => None,
        };
        let set = |change: &mut Change, value: Value| {
            if value != current {
                change.values.push(ValueChange {
                    attribute: a.clone(),
                    label: self.label(a),
                    was: text(game, &current),
                    will: text(game, &value),
                    value,
                    because: because.clone(),
                });
            }
        };
        match policy {
            EditPolicy::Keep => {
                let would = added.clone().unwrap_or_else(|| n.clone());
                if would != current {
                    change.notes.push(format!(
                        "{}: kept at {} (the edit would have made it {})",
                        self.label(a),
                        text(game, &current),
                        text(game, &would)
                    ));
                }
            }
            // The new value is a floor, never a difference: what play added
            // since stays, so a level gained after experience awarded
            // leaves it, where `add` would count the level's threshold twice
            EditPolicy::Raise if number => match (&n, &current) {
                (Value::Number(new), Value::Number(c)) if new > c => set(change, n.clone()),
                (Value::Number(new), Value::Number(_)) => {
                    if matches!(&o, Value::Number(old) if new < old) {
                        change.notes.push(format!(
                            "{}: kept at {}, as an edit never lowers it (it would have been {})",
                            self.label(a),
                            text(game, &current),
                            text(game, &n)
                        ));
                    }
                }
                _ if current == Value::Null => set(change, n.clone()),
                _ => change.problems.push(format!(
                    "{} cannot be worked out: it is {} now",
                    self.label(a),
                    text(game, &current)
                )),
            },
            EditPolicy::Add if number => match added {
                Some(v) => set(change, v),
                None if current == Value::Null => set(change, n),
                None => change.problems.push(format!(
                    "{} cannot be worked out: it is {} now",
                    self.label(a),
                    text(game, &current)
                )),
            },
            EditPolicy::Add | EditPolicy::Raise | EditPolicy::Replace => {
                if current == o {
                    set(change, n);
                } else if current != n {
                    let answer = self.editing.answers.get(a).copied();
                    if answer == Some(Keep::Edit) {
                        set(change, n.clone());
                    }
                    change.clashes.push(Clash {
                        attribute: a.clone(),
                        label: self.label(a),
                        made: text(game, &o),
                        now: text(game, &current),
                        edit: text(game, &n),
                        answer,
                    });
                }
            }
        }
    }

    /// Items: one taken away for each no longer chosen, and one made for each
    /// newly chosen, by definition and where it goes.
    fn changed_items(&self, change: &mut Change) {
        let game = self.game;
        let mut left_now: Vec<HeldItem> = self.now.items.clone();
        let mut new_left: Vec<HeldItem> = self.new.items.clone();
        for item in &self.old.items {
            if let Some(i) = new_left.iter().position(|x| x == item) {
                new_left.remove(i);
                continue;
            }
            match left_now.iter().position(|x| x == item) {
                Some(i) => {
                    left_now.remove(i);
                    change.removed.push(ItemChange {
                        item: item.clone(),
                        label: item_label(game, &item.definition),
                    });
                }
                None => change.notes.push(format!(
                    "{}: not taken away, as the character no longer has it",
                    item_label(game, &item.definition)
                )),
            }
        }
        change.added = new_left
            .into_iter()
            .map(|item| ItemChange {
                label: item_label(game, &item.definition),
                item,
            })
            .collect();
        self.changed_ready(change);
    }

    /// The abilities the draft readies or puts away, by what it finished
    /// with before and after, so in a world, where the abilities are held
    /// already, a level's choice of what to prepare is what is prepared,
    /// not whatever its limit lets the new ones be.
    fn changed_ready(&self, change: &mut Change) {
        let game = self.game;
        let mut was: Vec<&HeldItem> = self.old.items.iter().collect();
        for item in &self.new.items {
            let Some(ready) = item.ready else {
                continue;
            };
            if !crate::draft::is_ability(game, item) {
                continue;
            }
            let before = was
                .iter()
                .position(|x| *x == item)
                .map(|i| was.remove(i))
                .and_then(|x| x.ready);
            // One made is readied by its limit as it is learnt, so says
            // what the draft says of it, unless it is ready at that
            if before == Some(ready) {
                continue;
            }
            change.readied.push(ReadyChange {
                item: ItemChange {
                    label: item_label(game, &item.definition),
                    item: item.clone(),
                },
                ready,
            });
        }
    }
}

fn item_label(game: &GameDefinition, definition: &str) -> String {
    definition_name(game, definition)
}

/// The character as the change leaves it: a library's character, or a copy
/// of one in play, for Review's sheet.
pub fn apply(change: &Change, now: &Current) -> Current {
    let mut out = now.clone();
    for v in &change.values {
        if v.attribute == "name" {
            out.name = match &v.value {
                Value::String(s) => s.clone(),
                other => format!("{other:?}"),
            };
        } else {
            out.attributes.insert(v.attribute.clone(), v.value.clone());
        }
    }
    for removed in &change.removed {
        if let Some(i) = out.items.iter().position(|x| *x == removed.item) {
            out.items.remove(i);
        }
    }
    out.items
        .extend(change.added.iter().map(|a| a.item.clone()));
    out
}
