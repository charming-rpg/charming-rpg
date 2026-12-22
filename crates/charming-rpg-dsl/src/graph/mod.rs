//! A graph of a game's content: each block a node, and what it reads,
//! changes, emits and calls wired between them (see The graph in MVP44.md).
//!
//! It is drawn from what the checker knows, without running anything, as
//! what every expression reads is known at load time (see Language limits
//! 6 in docs/dsl/language-rules.md). It reads, and changes nothing.
//!
//! It is built round a designer's questions (see What the graph answers
//! in MVP44.md): what a node leads to, what follows from it, and how one
//! reaches another. Blocks made from a table are folded into one node
//! after a question is answered, so a question can start at one row's.
//!
//! A read of `x.LIF` is wired to the `LIF` of the type `x` is, where that
//! can be known: `self`, `under`, `source`, an input chosen from a type,
//! a parameter of a type, and `each` in a selector, and through slots and
//! containers and attributes which hold an entity or a definition. Where it
//! cannot, e.g. through a function's value or a `for`, it is wired to every
//! type's `LIF`, so a read is never missed, though it may be too wide.

mod build;
mod findings;
pub mod layout;
mod states;
mod svg;

pub use findings::{Finding, FindingKind, findings};
pub use states::{
    Machine, MachineKind, Move, states, to_dot as states_to_dot, to_mermaid as states_to_mermaid,
};

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::Serialize;

use crate::diag::Span;
use crate::expr::{Expr, ExprKind};
use crate::model::{
    AttrType, EffectDef, EffectKind, EntitySource, GameDefinition, InputDef, ModifierEffect,
    ParamDef, ParamType, RequireDef, RollDef, RollModifierDef, StatusRef,
};

/// What a node is: the kind of block it was written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    Attribute,
    Derived,
    Event,
    Action,
    Command,
    Ask,
    Rule,
    Watcher,
    Reaction,
    Procedure,
    Function,
    Definition,
    Status,
    RollModifier,
    RollTag,
    Outcome,
    /// A prepared encounter (see The `encounter` block in MVP44.md).
    Encounter,
}

impl NodeKind {
    pub const ALL: [NodeKind; 17] = [
        NodeKind::Attribute,
        NodeKind::Derived,
        NodeKind::Event,
        NodeKind::Action,
        NodeKind::Command,
        NodeKind::Ask,
        NodeKind::Rule,
        NodeKind::Watcher,
        NodeKind::Reaction,
        NodeKind::Procedure,
        NodeKind::Function,
        NodeKind::Definition,
        NodeKind::Status,
        NodeKind::RollModifier,
        NodeKind::RollTag,
        NodeKind::Outcome,
        NodeKind::Encounter,
    ];

    /// Its name as written in the language, e.g. `rule`.
    pub fn word(self) -> &'static str {
        match self {
            NodeKind::Attribute => "attribute",
            NodeKind::Derived => "derived",
            NodeKind::Event => "event",
            NodeKind::Action => "action",
            NodeKind::Command => "command",
            NodeKind::Ask => "ask",
            NodeKind::Rule => "rule",
            NodeKind::Watcher => "watcher",
            NodeKind::Reaction => "reaction",
            NodeKind::Procedure => "procedure",
            NodeKind::Function => "function",
            NodeKind::Definition => "definition",
            NodeKind::Status => "status",
            NodeKind::RollModifier => "roll_modifier",
            NodeKind::RollTag => "roll_tag",
            NodeKind::Outcome => "outcome",
            NodeKind::Encounter => "encounter",
        }
    }
}

/// What a wire says of the two nodes it joins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WireKind {
    /// From an attribute to a block whose expressions read it, or from a
    /// function to one which uses its value.
    Reads,
    /// From a block to an attribute its effects set, change or reset, or
    /// from a status to one its bonuses and finals change.
    Changes,
    /// From a block to an event it emits, schedules, or sends a new entity
    /// or one it walks.
    Emits,
    /// From an event to a rule or reaction which hears it.
    Hears,
    /// From a block to a procedure it uses.
    Calls,
    /// From a definition to an ability it starts with or gives its holder.
    Grants,
    /// From a definition to one an entity made from it holds.
    Holds,
    /// From an ability's definition to an action it offers.
    Offers,
    /// From a block to a definition its `create` makes an entity from.
    Makes,
    /// From a block to a status it starts.
    Starts,
    /// From a block to a status it ends.
    Ends,
    /// From a status to a rule or roll modifier of its own, which counts
    /// only while it is on.
    Has,
    /// From a roll modifier to a roll tag whose rolls it changes, or from a
    /// rule or reaction which changes a roll to its tags, or to every block
    /// which rolls if it names none.
    Modifies,
    /// From a roll tag to a block which makes a roll with it, or names it,
    /// e.g. to give a procedure's roll its tags.
    Rolls,
    /// From an outcome to a block whose roll it grades.
    Grades,
}

impl WireKind {
    pub const ALL: [WireKind; 15] = [
        WireKind::Reads,
        WireKind::Changes,
        WireKind::Emits,
        WireKind::Hears,
        WireKind::Calls,
        WireKind::Grants,
        WireKind::Holds,
        WireKind::Offers,
        WireKind::Makes,
        WireKind::Starts,
        WireKind::Ends,
        WireKind::Has,
        WireKind::Modifies,
        WireKind::Rolls,
        WireKind::Grades,
    ];

    pub fn word(self) -> &'static str {
        match self {
            WireKind::Reads => "reads",
            WireKind::Changes => "changes",
            WireKind::Emits => "emits",
            WireKind::Hears => "hears",
            WireKind::Calls => "calls",
            WireKind::Grants => "grants",
            WireKind::Holds => "holds",
            WireKind::Offers => "offers",
            WireKind::Makes => "makes",
            WireKind::Starts => "starts",
            WireKind::Ends => "ends",
            WireKind::Has => "has",
            WireKind::Modifies => "modifies",
            WireKind::Rolls => "rolls",
            WireKind::Grades => "grades",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Node {
    /// `<kind>:<name>`, e.g. `rule:bonk_hurts` or `attribute:being.LIF`.
    pub id: String,
    pub kind: NodeKind,
    /// Its name, e.g. `bonk_hurts` or `being.LIF`. A node of blocks made
    /// from a table has the label of the block they were made from.
    pub name: String,
    /// How many blocks it stands for: more than 1 for blocks made from a
    /// table, each row's copy folded into one node.
    pub count: usize,
    /// Where it was written, as `file:line`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// For a block made from a table, with others, the id and name of the
    /// node they fold into (see `Graph::folded`).
    #[serde(skip)]
    pub made_from: Option<(String, String)>,
    /// Where it is written, as a span of its file, for its text.
    #[serde(skip)]
    pub span: Option<Span>,
    /// For a stack, the ids of the nodes in it: blocks of one kind with the
    /// same wires in and out, drawn as one (see `Graph::stacked`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stack: Vec<String>,
}

/// Which way from a focus to look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// What leads to it: "why does this happen?", "what can change HP?"
    Up,
    /// What follows from it: "what breaks if I change this?"
    Down,
    Both,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Wire {
    pub from: String,
    pub to: String,
    pub kind: WireKind,
    /// Where in the content it comes from: each block, and the line in it,
    /// which wrote what it says, e.g. the line of `attribute = self.LIF` in
    /// the procedure which changes it. At most `PLACES_AT_MOST`, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub made_by: Vec<Place>,
}

/// A wire into or out of one block, from the block's side (see
/// `Graph::touching`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Touch {
    pub wire: WireKind,
    /// Whether it goes out of the block, e.g. what it changes, or in, e.g.
    /// what it reads.
    pub out: bool,
    /// The node at its other end.
    pub id: String,
    pub kind: NodeKind,
    pub name: String,
    /// The lines of the block which wrote it, from 1.
    pub lines: Vec<usize>,
}

/// A place in the content a wire comes from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Place {
    pub file: String,
    pub line: usize,
    /// The node of the block it is written in, e.g. `procedure:bonk`; for a
    /// block made from a table, one of its copies.
    pub block: String,
}

/// The most places a wire keeps.
const PLACES_AT_MOST: usize = 20;

/// Wires with the same ends and kind made one, with all their places.
fn merged(wires: impl IntoIterator<Item = Wire>) -> Vec<Wire> {
    let mut by: BTreeMap<(String, String, WireKind), BTreeSet<Place>> = BTreeMap::new();
    for w in wires {
        if w.from == w.to {
            continue;
        }
        by.entry((w.from, w.to, w.kind))
            .or_default()
            .extend(w.made_by);
    }
    by.into_iter()
        .map(|((from, to, kind), places)| {
            // One place a line: copies made from a table share theirs
            let mut seen = BTreeSet::new();
            let made_by = places
                .into_iter()
                .filter(|p| seen.insert((p.file.clone(), p.line)))
                .take(PLACES_AT_MOST)
                .collect();
            Wire {
                from,
                to,
                kind,
                made_by,
            }
        })
        .collect()
}

/// The nodes in order of their ids, and the wires in order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub wires: Vec<Wire>,
}

/// How many blocks alike make a stack: more than three, as up to three
/// read as well side by side.
const STACKED_AT_LEAST: usize = 4;

/// The most of a block's text given, in bytes: a table of a game's rows
/// can be written as one long block.
const WRITTEN_AT_MOST: usize = 20_000;

/// A block as it is written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    pub file: String,
    /// The line it starts on, from 1, its comments first.
    pub line: usize,
    pub text: String,
    /// For a row of a table, each column, by the name in the file's first
    /// row, with its value as written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<(String, String)>,
    /// For a row of a table, the node of the block it was made from, e.g.
    /// `definition:monster`, whose text is the block.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made_from: Option<String>,
    /// The comment the file starts with, which says what it holds (see
    /// Write comments as terraform-docs reads them in
    /// docs/SCENARIO_DESIGN.md), as text, without its `#`s. None if the file
    /// has none, or if it is this block's own comment, already in `text`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
}

/// The comment a file starts with: where it starts, and its text without
/// the `#`s and the space after them, each paragraph one line.
fn file_header(text: &str) -> Option<(usize, String)> {
    let mut at = 0;
    let mut start = None;
    let mut lines = Vec::new();
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            start.get_or_insert(at);
            let words = trimmed.trim_start_matches('#');
            lines.push(words.strip_prefix(' ').unwrap_or(words).to_string());
        } else if !trimmed.is_empty() || start.is_some() {
            break;
        }
        at += line.len();
    }
    // Each paragraph one line, as the file's lines break where a line was
    // full, not where a thought ends; a bare `#` parts paragraphs
    let paragraphs: Vec<String> = lines
        .split(|l| l.trim().is_empty())
        .map(|p| p.join(" "))
        .filter(|p| !p.is_empty())
        .collect();
    Some((start?, paragraphs.join("\n\n")))
}

/// Text cut to at most `WRITTEN_AT_MOST` bytes, with `…` after if it was.
fn cut(mut text: String) -> String {
    if text.len() > WRITTEN_AT_MOST {
        let mut at = WRITTEN_AT_MOST;
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        text.truncate(at);
        text.push_str("\n…");
    }
    text
}

/// The CSV record starting at `from` (RFC 4180: a field in quotes may hold
/// commas, new lines and doubled quotes): its fields, and where it ends.
fn csv_record(text: &str, from: usize) -> (Vec<String>, usize) {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text[from..].char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek().is_some_and(|(_, n)| *n == '"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => fields.push(std::mem::take(&mut field)),
            (false, '\n') => {
                fields.push(field.trim_end_matches('\r').to_string());
                return (fields, from + i);
            }
            (false, c) => field.push(c),
        }
    }
    fields.push(field.trim_end_matches('\r').to_string());
    (fields, text.len())
}

/// What a graph is asked (see What the graph answers in MVP44.md).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// Everything, folded.
    Whole,
    /// What is within `steps` wires of a focus, looking up, down or both.
    Around {
        focus: String,
        steps: usize,
        look: Look,
    },
    /// Every way from one node to another.
    Between { from: String, to: String },
    /// What can affect a block's rolls.
    Rolls { focus: String },
    /// Each of these nodes, by id, and what is within `steps` wires of any
    /// of them, either way: a design's own blocks, and the game system's one
    /// step out from them. An id which is no node is left out.
    Nodes { ids: Vec<String>, steps: usize },
}

/// A focus which names no node, or more than one, or two with no way
/// between them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusError {
    NotFound(String),
    Ambiguous(String, Vec<String>),
    NoPath(String, String),
    /// A kind to hide which is no kind of card or wire.
    NoSuchKind(String),
}

impl std::fmt::Display for FocusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FocusError::NotFound(name) => write!(f, "nothing in the game is called `{name}`"),
            FocusError::Ambiguous(name, ids) => write!(
                f,
                "`{name}` could be any of {}; give one of them",
                ids.iter()
                    .map(|i| format!("`{i}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            FocusError::NoPath(from, to) => {
                write!(f, "nothing leads from `{from}` to `{to}`")
            }
            FocusError::NoSuchKind(kind) => write!(
                f,
                "`{kind}` is no kind of card or wire; the kinds are {}",
                NodeKind::ALL
                    .iter()
                    .map(|k| k.word())
                    .chain(WireKind::ALL.iter().map(|k| k.word()))
                    .map(|w| format!("`{w}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

impl Graph {
    /// The graph of a loaded game, with every block a node of its own. Most
    /// questions are asked of this, and the answer folded.
    pub fn of(game: &GameDefinition) -> Graph {
        let mut b = Builder::new(game);
        b.build();
        b.finish()
    }

    /// The nodes a focus names: one node's id, e.g. `rule:bonk_hurts`, or a
    /// name one node alone has, e.g. `bonk_hurts`, `being.LIF` or `LIF`; or
    /// the block blocks were made from by a table, e.g. `definition:monster`,
    /// which is every one of them.
    pub fn find(&self, focus: &str) -> Result<Vec<&Node>, FocusError> {
        if let Some(n) = self.nodes.iter().find(|n| n.id == focus) {
            return Ok(vec![n]);
        }
        let made: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.made_from.as_ref().is_some_and(|(id, _)| id == focus))
            .collect();
        if !made.is_empty() {
            return Ok(made);
        }
        let found: Vec<&Node> = self
            .nodes
            .iter()
            .filter(|n| n.name == focus || n.name.rsplit_once('.').is_some_and(|(_, a)| a == focus))
            .collect();
        match found.as_slice() {
            [] => Err(FocusError::NotFound(focus.to_string())),
            [_] => Ok(found),
            many => Err(FocusError::Ambiguous(
                focus.to_string(),
                many.iter().map(|n| n.id.clone()).collect(),
            )),
        }
    }

    /// The part of the graph within `steps` wires of a focus, looking up,
    /// down or both ways. Only wires the way it looks are kept, so looking
    /// up from Life shows what changes Life, and not what Life changes in turn.
    pub fn around(&self, focus: &str, steps: usize, look: Look) -> Result<Graph, FocusError> {
        let starts: Vec<&str> = self.find(focus)?.iter().map(|n| n.id.as_str()).collect();
        let mut near: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for w in &self.wires {
            if look != Look::Up {
                near.entry(&w.from).or_default().push(&w.to);
            }
            if look != Look::Down {
                near.entry(&w.to).or_default().push(&w.from);
            }
        }
        let found = spread(&starts, &near, steps);
        // A wire the way it looks: down from nearer to further, up from
        // further to nearer. Both ways, any wire between what was found.
        let keep = |w: &Wire| match (found.get(w.from.as_str()), found.get(w.to.as_str())) {
            (Some(a), Some(b)) => match look {
                Look::Down => b > a,
                Look::Up => a > b,
                Look::Both => true,
            },
            _ => false,
        };
        let ids: BTreeSet<&str> = found.keys().copied().collect();
        Ok(self.only(&ids, keep))
    }

    /// The part of the graph within `steps` wires of any of the nodes,
    /// whose ids are given, looking both ways, with every wire between what
    /// was found.
    pub fn within(&self, ids: &[String], steps: usize) -> Graph {
        let mut near: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for w in &self.wires {
            near.entry(&w.from).or_default().push(&w.to);
            near.entry(&w.to).or_default().push(&w.from);
        }
        let starts: Vec<&str> = self
            .nodes
            .iter()
            .map(|n| n.id.as_str())
            .filter(|id| ids.iter().any(|i| i == id))
            .collect();
        let found = spread(&starts, &near, steps);
        let all: BTreeSet<&str> = found.keys().copied().collect();
        self.only(&all, |w| {
            all.contains(w.from.as_str()) && all.contains(w.to.as_str())
        })
    }

    /// Every way from one node to another along the wires, as long as the
    /// shortest or one wire longer: "how does Throw reach Life?"
    pub fn between(&self, from: &str, to: &str) -> Result<Graph, FocusError> {
        let starts: Vec<&str> = self.find(from)?.iter().map(|n| n.id.as_str()).collect();
        let ends: Vec<&str> = self.find(to)?.iter().map(|n| n.id.as_str()).collect();
        let mut forward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut backward: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for w in &self.wires {
            forward.entry(&w.from).or_default().push(&w.to);
            backward.entry(&w.to).or_default().push(&w.from);
        }
        let after = distances(&starts, &forward);
        let before = distances(&ends, &backward);
        let shortest = ends
            .iter()
            .filter_map(|e| after.get(e))
            .min()
            .copied()
            .ok_or_else(|| FocusError::NoPath(from.to_string(), to.to_string()))?;
        let within = shortest + 1;
        let ids: BTreeSet<&str> = after
            .iter()
            .filter(|(id, a)| before.get(*id).is_some_and(|b| *a + b <= within))
            .map(|(id, _)| *id)
            .collect();
        Ok(self.only(&ids, |w| {
            match (after.get(w.from.as_str()), before.get(w.to.as_str())) {
                (Some(a), Some(b)) => a + 1 + b <= within,
                _ => false,
            }
        }))
    }

    /// What can affect a block's rolls (see What the graph answers, 5, in
    /// MVP44.md): the block and the procedures it calls, where its rolls
    /// are made, and for a definition, the actions its abilities offer; their roll tags and outcomes; every roll modifier, rule
    /// and reaction which changes them; and the statuses whose own those
    /// modifiers are.
    pub fn rolls_of(&self, focus: &str) -> Result<Graph, FocusError> {
        let mut makers: BTreeSet<&str> = self.find(focus)?.iter().map(|n| n.id.as_str()).collect();
        let mut queue: Vec<&str> = makers.iter().copied().collect();
        while let Some(id) = queue.pop() {
            for w in &self.wires {
                let leads = matches!(
                    w.kind,
                    WireKind::Calls | WireKind::Grants | WireKind::Holds | WireKind::Offers
                );
                if w.from == id && leads && makers.insert(&w.to) {
                    queue.push(&w.to);
                }
            }
        }
        let into = |kind: WireKind, to: &BTreeSet<&str>| -> BTreeSet<&str> {
            self.wires
                .iter()
                .filter(|w| w.kind == kind && to.contains(w.to.as_str()))
                .map(|w| w.from.as_str())
                .collect()
        };
        let tags = into(WireKind::Rolls, &makers);
        let outcomes = into(WireKind::Grades, &makers);
        let changed: BTreeSet<&str> = makers.union(&tags).copied().collect();
        let changers = into(WireKind::Modifies, &changed);
        let owners = into(WireKind::Has, &changers);
        let ids: BTreeSet<&str> = [&makers, &tags, &outcomes, &changers, &owners]
            .into_iter()
            .flatten()
            .copied()
            .collect();
        Ok(self.only(&ids, |w| {
            ids.contains(w.from.as_str())
                && ids.contains(w.to.as_str())
                && matches!(
                    w.kind,
                    WireKind::Calls
                        | WireKind::Grants
                        | WireKind::Holds
                        | WireKind::Offers
                        | WireKind::Rolls
                        | WireKind::Grades
                        | WireKind::Modifies
                        | WireKind::Has
                )
        }))
    }

    /// The answer to a question, as it is drawn: blocks made from a table
    /// folded into one, but what was asked about.
    pub fn answer(&self, question: &Question) -> Result<Graph, FocusError> {
        self.answer_without(question, &[])
    }

    /// The answer to a question with kinds of card and wire left out, by
    /// their words, e.g. `attribute` or `reads`, so a large game's answer
    /// reads more simply. A card left out takes its wires with it, and what
    /// is then no longer joined to what was asked about goes too, as it was
    /// there through them. They are
    /// left out before blocks are folded and stacked, so what is left is
    /// laid out afresh. What was asked about is never left out.
    pub fn answer_without(
        &self,
        question: &Question,
        hide: &[String],
    ) -> Result<Graph, FocusError> {
        let mut cards = BTreeSet::new();
        let mut wires = BTreeSet::new();
        for word in hide {
            if let Some(k) = NodeKind::ALL.iter().find(|k| k.word() == word) {
                cards.insert(*k);
            } else if let Some(k) = WireKind::ALL.iter().find(|k| k.word() == word) {
                wires.insert(*k);
            } else {
                return Err(FocusError::NoSuchKind(word.clone()));
            }
        }
        let answer = match question {
            Question::Whole => self.clone(),
            Question::Around { focus, steps, look } => self.around(focus, *steps, *look)?,
            Question::Between { from, to } => self.between(from, to)?,
            Question::Rolls { focus } => self.rolls_of(focus)?,
            Question::Nodes { ids, steps } => self.within(ids, *steps),
        };
        let asked: Vec<&str> = match question {
            Question::Whole => Vec::new(),
            Question::Nodes { ids, .. } => ids.iter().map(String::as_str).collect(),
            Question::Around { focus, .. } | Question::Rolls { focus } => vec![focus],
            Question::Between { from, to } => vec![from, to],
        };
        // A block made from a table stays itself when asked about by its
        // own id, not by the block it was made from
        let keep: BTreeSet<String> = asked
            .iter()
            .filter_map(|a| self.find(a).ok())
            .flatten()
            .filter(|n| n.made_from.is_none() || asked.contains(&n.id.as_str()))
            .map(|n| n.id.clone())
            .collect();
        let answer = if cards.is_empty() && wires.is_empty() {
            answer
        } else {
            let left: BTreeSet<&str> = answer
                .nodes
                .iter()
                .filter(|n| keep.contains(&n.id) || !cards.contains(&n.kind))
                .map(|n| n.id.as_str())
                .collect();
            let kept = answer.only(&left, |w| {
                !wires.contains(&w.kind)
                    && left.contains(w.from.as_str())
                    && left.contains(w.to.as_str())
            });
            // What was there only through what is left out goes with it:
            // what is no longer joined to what was asked about, or, asked
            // about nothing, what is wired to nothing
            let still: BTreeSet<&str> = if keep.is_empty() {
                kept.wires
                    .iter()
                    .flat_map(|w| [w.from.as_str(), w.to.as_str()])
                    .collect()
            } else {
                let mut near: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
                for w in &kept.wires {
                    near.entry(&w.from).or_default().push(&w.to);
                    near.entry(&w.to).or_default().push(&w.from);
                }
                let mut joined: BTreeSet<&str> = keep.iter().map(String::as_str).collect();
                let mut queue: Vec<&str> = joined.iter().copied().collect();
                while let Some(id) = queue.pop() {
                    for next in near.get(id).into_iter().flatten() {
                        if joined.insert(next) {
                            queue.push(next);
                        }
                    }
                }
                joined
            };
            kept.only(&still, |w| {
                still.contains(w.from.as_str()) && still.contains(w.to.as_str())
            })
        };
        Ok(answer.folded(&keep).stacked(&keep))
    }

    /// Blocks of one kind with the same wires in and out, from and to the
    /// same nodes, at least `STACKED_AT_LEAST` of them, drawn as one stack,
    /// e.g. the many spells' actions one function reads alike. Alike is in
    /// what this graph holds: an answer's edge leaves out what is further,
    /// so blocks which differ only beyond it stack there, and come apart as
    /// a step further is asked for. What was asked about stays itself. A
    /// stack is named by its first two, and counts every block in it.
    pub fn stacked(&self, keep: &BTreeSet<String>) -> Graph {
        type Ends = Vec<(String, WireKind)>;
        let mut ends: BTreeMap<&str, (Ends, Ends)> = BTreeMap::new();
        for w in &self.wires {
            ends.entry(&w.to)
                .or_default()
                .0
                .push((w.from.clone(), w.kind));
            ends.entry(&w.from)
                .or_default()
                .1
                .push((w.to.clone(), w.kind));
        }
        let mut alike: BTreeMap<(NodeKind, Ends, Ends), Vec<&Node>> = BTreeMap::new();
        for n in &self.nodes {
            if keep.contains(&n.id) {
                continue;
            }
            let Some((ins, outs)) = ends.get(n.id.as_str()) else {
                // Nothing wired to it says nothing alike
                continue;
            };
            let (mut ins, mut outs) = (ins.clone(), outs.clone());
            ins.sort();
            outs.sort();
            alike.entry((n.kind, ins, outs)).or_default().push(n);
        }
        let mut into: BTreeMap<&str, String> = BTreeMap::new();
        let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
        for ((kind, ..), members) in alike {
            if members.len() < STACKED_AT_LEAST {
                continue;
            }
            let id = format!("stack:{}:{}", kind.word(), members[0].name);
            let names: Vec<&str> = members.iter().take(2).map(|m| m.name.as_str()).collect();
            for m in &members {
                into.insert(&m.id, id.clone());
            }
            nodes.insert(
                id.clone(),
                Node {
                    id,
                    kind,
                    name: format!("{}, …", names.join(", ")),
                    count: members.iter().map(|m| m.count).sum(),
                    at: None,
                    made_from: None,
                    span: None,
                    stack: members.iter().map(|m| m.id.clone()).collect(),
                },
            );
        }
        for n in &self.nodes {
            if !into.contains_key(n.id.as_str()) {
                nodes.insert(n.id.clone(), n.clone());
            }
        }
        let to = |id: &str| into.get(id).cloned().unwrap_or_else(|| id.to_string());
        let wires = merged(self.wires.iter().map(|w| Wire {
            from: to(&w.from),
            to: to(&w.to),
            kind: w.kind,
            made_by: w.made_by.clone(),
        }));
        Graph {
            nodes: nodes.into_values().collect(),
            wires,
        }
    }

    /// Where a node is written: its own block, or for a node of blocks made
    /// from a table, the block they were made from.
    pub fn span_of(&self, id: &str) -> Option<Span> {
        self.nodes
            .iter()
            .find(|n| n.id == id)
            .or_else(|| {
                self.nodes
                    .iter()
                    .find(|n| n.made_from.as_ref().is_some_and(|(m, _)| m == id))
            })
            .and_then(|n| n.span)
    }

    /// What one block touches: each wire into or out of it, with the node
    /// at its other end, e.g. the event a rule hears, what it reads and
    /// what it changes, and the lines of the block which wrote each. The
    /// workshop's blocks show them beside the block (see the block editor
    /// study, docs/STUDY_BLOCK_EDITOR.md).
    pub fn touching(&self, id: &str) -> Vec<Touch> {
        self.wires
            .iter()
            .filter_map(|w| {
                let (other, out) = if w.from == id {
                    (&w.to, true)
                } else if w.to == id {
                    (&w.from, false)
                } else {
                    return None;
                };
                let node = self.nodes.iter().find(|n| &n.id == other)?;
                Some(Touch {
                    wire: w.kind,
                    out,
                    id: node.id.clone(),
                    kind: node.kind,
                    name: node.name.clone(),
                    lines: w
                        .made_by
                        .iter()
                        .filter(|p| p.block == id)
                        .map(|p| p.line)
                        .collect(),
                })
            })
            .collect()
    }

    /// The names of the events a rule's `on` can name, as they are written:
    /// the engine's own, e.g. `engine.turn_started`, then the game's, e.g.
    /// `event.bonked`, in order.
    pub fn events(game: &GameDefinition) -> Vec<String> {
        crate::model::ENGINE_EVENTS
            .iter()
            .map(|e| (*e).to_string())
            .chain(game.events.iter().map(|e| format!("event.{}", e.name)))
            .collect()
    }

    /// A node's block as it is written, with the comments just above it,
    /// which say what it is for: its file, the line it starts on, and its
    /// text. A block made from a table gives the block it was made from.
    pub fn written(&self, game: &GameDefinition, id: &str) -> Option<Written> {
        if let Some(row) = self.row_of(game, id) {
            return Some(row);
        }
        let span = self.span_of(id)?;
        let file = game.sources.file(span.file)?;
        let start = (span.start as usize).min(file.text.len());
        let end = (span.end as usize).clamp(start, file.text.len());
        // Back over whole lines of comments, to the line the block starts on
        let mut from = file.text[..start].rfind('\n').map_or(0, |i| i + 1);
        while from > 0 {
            let before = file.text[..from - 1].rfind('\n').map_or(0, |i| i + 1);
            let line = file.text[before..from - 1].trim_start();
            if line.starts_with('#') || line.starts_with("//") {
                from = before;
            } else {
                break;
            }
        }
        let text = file.text.get(from..end)?.to_string();
        // The file's header, unless it is this block's own comment
        let header = file_header(&file.text)
            .filter(|(at, _)| *at != from)
            .map(|(_, header)| header);
        Some(Written {
            file: file.path.clone(),
            line: file.text[..from].matches('\n').count() + 1,
            text: cut(text),
            fields: Vec::new(),
            made_from: None,
            header,
        })
    }

    /// A block made from a row of a table's CSV file: the row as written,
    /// each column with its value, and the block it was made from.
    fn row_of(&self, game: &GameDefinition, id: &str) -> Option<Written> {
        let span = &game.rows.0.get(id)?.span;
        let file = game.sources.file(span.file)?;
        if !crate::has_extension(&file.path, "csv") {
            return None;
        }
        let text = file.text.as_str();
        let at = (span.start as usize).min(text.len());
        let from = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let (cells, end) = csv_record(text, from);
        let body = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (header, _) = csv_record(body, 0);
        let made_from = self
            .nodes
            .iter()
            .find(|n| n.id == id)
            .and_then(|n| n.made_from.as_ref())
            .map(|(group, _)| group.clone());
        Some(Written {
            file: file.path.clone(),
            line: text[..from].matches('\n').count() + 1,
            text: cut(text[from..end].trim_end().to_string()),
            fields: header.into_iter().zip(cells).collect(),
            made_from,
            header: None,
        })
    }

    /// The nodes named, and the wires between them which `keep` keeps.
    fn only(&self, ids: &BTreeSet<&str>, keep: impl Fn(&Wire) -> bool) -> Graph {
        Graph {
            nodes: self
                .nodes
                .iter()
                .filter(|n| ids.contains(n.id.as_str()))
                .cloned()
                .collect(),
            wires: self.wires.iter().filter(|w| keep(w)).cloned().collect(),
        }
    }

    /// Blocks made from one block by a table folded into one node, with how
    /// many there are, e.g. `definition "monster"` ×332, but those in `keep`,
    /// such as the focus. A block whose others are not here stays itself.
    pub fn folded(&self, keep: &BTreeSet<String>) -> Graph {
        let mut groups: BTreeMap<&str, Vec<&Node>> = BTreeMap::new();
        for n in &self.nodes {
            if let Some((id, _)) = &n.made_from
                && !keep.contains(&n.id)
            {
                groups.entry(id).or_default().push(n);
            }
        }
        groups.retain(|_, members| members.len() > 1);
        let mut into: BTreeMap<&str, &str> = BTreeMap::new();
        let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
        for (id, members) in &groups {
            for m in members {
                into.insert(&m.id, id);
            }
            let first = members[0];
            let name = first
                .made_from
                .as_ref()
                .map_or_else(String::new, |(_, n)| n.clone());
            nodes.insert(
                (*id).to_string(),
                Node {
                    id: (*id).to_string(),
                    kind: first.kind,
                    name,
                    count: members.iter().map(|m| m.count).sum(),
                    at: first.at.clone(),
                    made_from: None,
                    span: first.span,
                    stack: Vec::new(),
                },
            );
        }
        for n in &self.nodes {
            if !into.contains_key(n.id.as_str()) {
                nodes.insert(n.id.clone(), n.clone());
            }
        }
        let fold = |id: &str| {
            into.get(id)
                .map_or_else(|| id.to_string(), |g| (*g).to_string())
        };
        let wires = merged(self.wires.iter().map(|w| Wire {
            from: fold(&w.from),
            to: fold(&w.to),
            kind: w.kind,
            made_by: w.made_by.clone(),
        }));
        Graph {
            nodes: nodes.into_values().collect(),
            wires,
        }
    }

    /// As Graphviz's DOT, left to right.
    pub fn to_dot(&self) -> String {
        let mut out = String::from("digraph charming {\n  rankdir=LR;\n  node [shape=box];\n");
        for n in &self.nodes {
            out.push_str(&format!(
                "  {} [label={}];\n",
                dot_quote(&n.id),
                dot_quote(&format!("{}\n{}", n.kind.word(), label(n)))
            ));
        }
        for w in &self.wires {
            let style = match w.kind {
                WireKind::Reads => "dashed",
                WireKind::Changes => "bold",
                WireKind::Emits | WireKind::Hears | WireKind::Calls => "solid",
                WireKind::Grants
                | WireKind::Holds
                | WireKind::Offers
                | WireKind::Makes
                | WireKind::Starts
                | WireKind::Ends
                | WireKind::Has
                | WireKind::Modifies
                | WireKind::Rolls
                | WireKind::Grades => "dotted",
            };
            out.push_str(&format!(
                "  {} -> {} [label={}, style={style}];\n",
                dot_quote(&w.from),
                dot_quote(&w.to),
                dot_quote(w.kind.word())
            ));
        }
        out.push_str("}\n");
        out
    }

    /// As a Mermaid flowchart, left to right, for documents.
    pub fn to_mermaid(&self) -> String {
        let mut out = String::from("flowchart LR\n");
        let index: BTreeMap<&str, usize> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.id.as_str(), i))
            .collect();
        for (i, n) in self.nodes.iter().enumerate() {
            let text = mermaid_text(&format!("{} {}", n.kind.word(), label(n)));
            let shape = match n.kind {
                NodeKind::Attribute | NodeKind::Derived => format!("[(\"{text}\")]"),
                NodeKind::Event => format!("{{{{\"{text}\"}}}}"),
                NodeKind::Function | NodeKind::Procedure => format!("[[\"{text}\"]]"),
                NodeKind::Definition => format!("[/\"{text}\"/]"),
                NodeKind::Status => format!("([\"{text}\"])"),
                NodeKind::RollTag => format!("((\"{text}\"))"),
                NodeKind::Outcome => format!("{{\"{text}\"}}"),
                _ => format!("[\"{text}\"]"),
            };
            out.push_str(&format!("  n{i}{shape}\n"));
        }
        for w in &self.wires {
            let (Some(from), Some(to)) = (index.get(w.from.as_str()), index.get(w.to.as_str()))
            else {
                continue;
            };
            let arrow = match w.kind {
                WireKind::Reads => "-.->",
                WireKind::Changes => "==>",
                WireKind::Emits
                | WireKind::Hears
                | WireKind::Calls
                | WireKind::Grants
                | WireKind::Holds
                | WireKind::Offers
                | WireKind::Makes
                | WireKind::Starts
                | WireKind::Ends
                | WireKind::Has
                | WireKind::Modifies
                | WireKind::Rolls
                | WireKind::Grades => "-->",
            };
            out.push_str(&format!("  n{from} {arrow}|{}| n{to}\n", w.kind.word()));
        }
        out
    }
}

/// A node's name, with how many blocks it stands for.
fn label(n: &Node) -> String {
    if n.count > 1 {
        format!("{} ×{}", n.name, n.count)
    } else {
        n.name.clone()
    }
}

fn dot_quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Text for inside a Mermaid label's quotes, which takes entities and no `"`.
fn mermaid_text(text: &str) -> String {
    text.replace('"', "#quot;")
}

/// A block as found, before copies made from a table are folded.
struct Block {
    kind: NodeKind,
    name: String,
    span: Option<Span>,
}

struct Builder<'g> {
    game: &'g GameDefinition,
    /// Each node's id, with what it is.
    blocks: BTreeMap<String, Block>,
    wires: BTreeSet<Wire>,
    /// Each attribute's and derived value's name, with the type which
    /// declares one and its node's id, for every type which does.
    attributes: BTreeMap<String, Vec<(String, String)>>,
    /// The blocks which make a roll.
    rollers: BTreeSet<String>,
    /// What the names of the block being read refer to, as the entity type
    /// they are: `self`, `under`, `source`, `each`, `input.<name>` and
    /// `param.<name>`.
    scope: BTreeMap<String, String>,
    /// Each `set` and `reset`, for the states view.
    sets: Vec<SetRecord>,
    /// The block being read, and where in it: what each wire made now is
    /// made by.
    owner: String,
    owner_span: Option<Span>,
    here: Option<Span>,
    /// Where each wire was made.
    made: BTreeMap<(String, String, WireKind), Vec<(String, Span)>>,
}

/// A `set` or `reset` of attributes, by a block: what it sets them to, if
/// that is written as it is (e.g. `true`), or `None` if it is worked out.
/// A reset sets each to its default, which `to` then names as `None` and
/// `reset` as true.
struct SetRecord {
    by: String,
    targets: Vec<String>,
    to: Option<String>,
    reset: bool,
}

impl<'g> Builder<'g> {
    fn new(game: &'g GameDefinition) -> Self {
        Builder {
            game,
            blocks: BTreeMap::new(),
            wires: BTreeSet::new(),
            attributes: BTreeMap::new(),
            rollers: BTreeSet::new(),
            scope: BTreeMap::new(),
            sets: Vec::new(),
            owner: String::new(),
            owner_span: None,
            here: None,
            made: BTreeMap::new(),
        }
    }

    /// The block whose wires are made next, which they are made by.
    fn begin(&mut self, id: &str, span: Option<Span>) {
        self.owner = id.to_string();
        self.owner_span = span;
        self.here = span;
    }

    /// Where in the block what is read next is written.
    fn at(&mut self, span: Option<Span>) {
        self.here = span.or(self.owner_span);
    }

    fn node(&mut self, kind: NodeKind, name: &str, span: Option<Span>) -> String {
        let id = format!("{}:{name}", kind.word());
        self.blocks.entry(id.clone()).or_insert(Block {
            kind,
            name: name.to_string(),
            span,
        });
        id
    }

    fn wire(&mut self, from: &str, to: &str, kind: WireKind) {
        if let Some(span) = self.here {
            self.made
                .entry((from.to_string(), to.to_string(), kind))
                .or_default()
                .push((self.owner.clone(), span));
        }
        self.wires.insert(Wire {
            from: from.to_string(),
            to: to.to_string(),
            kind,
            made_by: Vec::new(),
        });
    }

    fn event(&mut self, name: &str) -> String {
        let span = self
            .game
            .events
            .iter()
            .find(|e| e.name == name)
            .and_then(|e| e.span);
        self.node(NodeKind::Event, name, span)
    }

    /// A rule or reaction which changes a roll is one of what can affect it:
    /// its wires from the roll tags it is for turn round, into them, and
    /// one for no tag goes into every block which rolls.
    fn changes_rolls(&mut self, id: &str, effects: &[EffectDef]) {
        let changes = effects.iter().any(|e| {
            matches!(
                e.kind,
                EffectKind::Reroll { .. }
                    | EffectKind::AddToRoll { .. }
                    | EffectKind::ReplaceRoll { .. }
                    | EffectKind::SetOutcome { .. }
            )
        });
        if !changes {
            return;
        }
        let tags: Vec<Wire> = self
            .wires
            .iter()
            .filter(|w| w.to == id && w.kind == WireKind::Rolls)
            .cloned()
            .collect();
        if tags.is_empty() {
            for roller in self.rollers.clone() {
                self.wire(id, &roller, WireKind::Modifies);
            }
        }
        for w in tags {
            self.wires.remove(&w);
            self.wire(id, &w.from, WireKind::Modifies);
        }
    }

    /// A roll modifier's node, wired to the roll tags whose rolls it changes.
    fn roll_modifier(&mut self, name: &str, m: &RollModifierDef) -> String {
        let id = self.node(NodeKind::RollModifier, name, m.span);
        self.begin(&id, m.span);
        self.enter(&[("self", &m.applies_to)], &[]);
        if let Some(e) = &m.when {
            self.reads(&id, e);
        }
        if let ModifierEffect::Add(e) = &m.effect {
            self.reads(&id, e);
        }
        for tag in &m.rolls {
            let t = self.node(NodeKind::RollTag, tag, None);
            self.wire(&id, &t, WireKind::Modifies);
        }
        id
    }

    /// Wires each ability an action is offered for to it: one ability's
    /// definition, or every definition of an Ability Kind.
    fn offers(&mut self, ability: &str, action: &str) {
        let game = self.game;
        if game.definition(ability).is_some() {
            self.wire(&format!("definition:{ability}"), action, WireKind::Offers);
            return;
        }
        for d in &game.definitions {
            if game
                .type_chain(&d.entity_type)
                .iter()
                .any(|t| t.name == ability)
            {
                self.wire(&format!("definition:{}", d.name), action, WireKind::Offers);
            }
        }
    }

    /// What an action's inputs read to find their choices.
    fn inputs(&mut self, id: &str, inputs: &[InputDef]) {
        for input in inputs {
            let mut exprs: Vec<&Expr> = [
                &input.label,
                &input.option_label,
                &input.option_note,
                &input.option_ask,
                &input.count,
                &input.min,
                &input.max,
            ]
            .into_iter()
            .flatten()
            .collect();
            match &input.source {
                Some(EntitySource::Items(e)) => exprs.push(e),
                Some(EntitySource::Select(s)) => {
                    // `each` in a selector is one of what it selects
                    match &s.from {
                        Some(from) => self.scope.insert("each".into(), from.clone()),
                        None => self.scope.remove("each"),
                    };
                    for e in s.exprs() {
                        self.reads(id, e);
                    }
                    self.scope.remove("each");
                }
                None => {}
            }
            if let Some(w) = &input.wants {
                exprs.extend(w.exprs());
            }
            for e in exprs {
                self.reads(id, e);
            }
        }
    }

    fn body<'e>(
        &mut self,
        id: &str,
        requires: &'e [RequireDef],
        rolls: &'e [RollDef],
        lets: &'e [(String, Expr)],
        other: impl Iterator<Item = &'e Expr>,
        effects: &[EffectDef],
    ) {
        for r in requires {
            self.reads(id, &r.condition);
            self.reads(id, &r.reason);
        }
        if !rolls.is_empty() {
            self.rollers.insert(id.to_string());
        }
        for r in rolls {
            for e in r.exprs() {
                self.reads(id, e);
            }
            if let Some(outcome) = &r.outcome {
                self.wire(&format!("outcome:{outcome}"), id, WireKind::Grades);
            }
            // A tag written in `tags = [...]` is read as `roll_tag.<name>`
            for tag in &r.tags {
                let t = self.node(NodeKind::RollTag, tag, None);
                self.wire(&t, id, WireKind::Rolls);
            }
        }
        for (_, e) in lets {
            self.reads(id, e);
        }
        for e in other {
            self.reads(id, e);
        }
        self.effects(id, effects);
    }

    fn effects(&mut self, id: &str, effects: &[EffectDef]) {
        for effect in effects {
            self.at(effect.span);
            // What an effect sets is changed, not read: only what leads to
            // it is read, e.g. `input.target` in `input.target.LIF`.
            let written = match &effect.kind {
                EffectKind::Set { attribute, .. } | EffectKind::Change { attribute, .. } => {
                    Some(attribute)
                }
                _ => None,
            };
            for e in effect.exprs() {
                if written.is_some_and(|w| std::ptr::eq(w, e)) {
                    continue;
                }
                self.reads(id, e);
            }
            match &effect.kind {
                EffectKind::Set { attribute, .. } | EffectKind::Change { attribute, .. } => {
                    if let ExprKind::GetAttr(inner, name) = &attribute.kind {
                        self.reads(id, inner);
                        let ty = self.type_of(inner);
                        self.changes_of(id, ty.as_deref(), name);
                        if let EffectKind::Set { value, .. } = &effect.kind {
                            let to = match &value.kind {
                                ExprKind::Bool(b) => Some(b.to_string()),
                                ExprKind::String(text) => Some(text.clone()),
                                _ => None,
                            };
                            self.sets.push(SetRecord {
                                by: id.to_string(),
                                targets: self.declared(ty.as_deref(), name),
                                to,
                                reset: false,
                            });
                        }
                    }
                }
                EffectKind::Reset { entity, attributes } => {
                    let ty = self.type_of(entity);
                    for name in attributes {
                        self.changes_of(id, ty.as_deref(), name);
                        self.sets.push(SetRecord {
                            by: id.to_string(),
                            targets: self.declared(ty.as_deref(), name),
                            to: None,
                            reset: true,
                        });
                    }
                }
                EffectKind::Emit { event, .. } | EffectKind::Schedule { event, .. } => {
                    let ev = self.event(event);
                    self.wire(id, &ev, WireKind::Emits);
                }
                EffectKind::Create(c) => {
                    if let Some(("definition", path)) = c.definition.path()
                        && let [name] = path.as_slice()
                    {
                        self.wire(id, &format!("definition:{name}"), WireKind::Makes);
                    }
                    if let Some(event) = &c.then {
                        let ev = self.event(event);
                        self.wire(id, &ev, WireKind::Emits);
                    }
                }
                EffectKind::Walk(w) => {
                    if let Some(event) = &w.then {
                        let ev = self.event(event);
                        self.wire(id, &ev, WireKind::Emits);
                    }
                }
                EffectKind::StartEncounter {
                    encounter: Some(e), ..
                } => {
                    if let Some(("encounter", path)) = e.path()
                        && let [name] = path.as_slice()
                    {
                        self.wire(id, &format!("encounter:{name}"), WireKind::Starts);
                    }
                }
                EffectKind::StartStatus {
                    status: StatusRef::Named(status),
                    ..
                } => {
                    self.wire(id, &format!("status:{status}"), WireKind::Starts);
                }
                EffectKind::EndStatus {
                    status: StatusRef::Named(status),
                    ..
                } => {
                    self.wire(id, &format!("status:{status}"), WireKind::Ends);
                }
                EffectKind::Call { procedure, .. } => {
                    let to = format!("procedure:{procedure}");
                    self.wire(id, &to, WireKind::Calls);
                }
                _ => {}
            }
        }
        self.at(None);
    }

    /// Wires a change to an attribute of an entity of type `ty`, or of
    /// whatever type declares it if the type is not known.
    fn changes_of(&mut self, id: &str, ty: Option<&str>, name: &str) {
        for to in self.declared(ty, name) {
            self.wire(id, &to, WireKind::Changes);
        }
    }

    /// Sets what a block's names refer to: the roots given, and its typed
    /// parameters.
    fn enter(&mut self, roots: &[(&str, &str)], params: &[ParamDef]) {
        self.scope.clear();
        for (name, ty) in roots {
            self.scope.insert((*name).into(), (*ty).into());
        }
        for p in params {
            let ty = match &p.ty {
                Some(ParamType::Value(t) | ParamType::Attribute(t)) => self.entity_of(t),
                None => None,
            };
            if let Some(ty) = ty {
                self.scope.insert(format!("param.{}", p.name), ty);
            }
        }
    }

    /// What each input chosen from a type is.
    fn input_scope(&mut self, inputs: &[InputDef]) {
        for input in inputs {
            if let Some(EntitySource::Select(s)) = &input.source
                && let Some(from) = &s.from
            {
                self.scope
                    .insert(format!("input.{}", input.name), from.clone());
            }
        }
    }

    /// The entity type an attribute's type refers to, if it refers to one.
    fn entity_of(&self, t: &AttrType) -> Option<String> {
        match t {
            AttrType::Entity(ty) | AttrType::Definition(Some(ty)) => Some(ty.clone()),
            _ => None,
        }
    }

    /// The type of an ability, as `source` is in an action: a kind, or
    /// the type of one ability's definition.
    fn ability_type(&self, ability: &str) -> Option<String> {
        if self.game.entity_type(ability).is_some() {
            return Some(ability.to_string());
        }
        self.game.definition(ability).map(|d| d.entity_type.clone())
    }

    /// The entity type an expression gives, where it can be known: a name
    /// in scope, then each slot, container or attribute holding an entity
    /// or a definition it goes through, e.g. `self.hand` to `item`.
    fn type_of(&self, e: &Expr) -> Option<String> {
        let (root, path) = e.path()?;
        let (mut ty, rest) = match (root, path.as_slice()) {
            ("input" | "param", [name, rest @ ..]) => {
                (self.scope.get(&format!("{root}.{name}"))?.clone(), rest)
            }
            (_, rest) => (self.scope.get(root)?.clone(), rest),
        };
        for step in rest {
            ty = self.step(&ty, step)?;
        }
        Some(ty)
    }

    /// The type of what a slot, container or attribute of a type holds.
    fn step(&self, ty: &str, name: &str) -> Option<String> {
        for t in self.game.type_chain(ty) {
            if let Some(h) = t.slots.iter().chain(&t.containers).find(|h| h.name == name) {
                return Some(h.holds.clone());
            }
            if let Some(a) = t.attributes.iter().find(|a| a.name == name) {
                return self.entity_of(&a.ty);
            }
        }
        None
    }

    /// The nodes of an attribute or derived value `name` of a type: the one
    /// it inherits, or else those of types extending it; any type's if the
    /// type is not known, or none of these declares it.
    fn declared(&self, ty: Option<&str>, name: &str) -> Vec<String> {
        let all = self.attributes.get(name).cloned().unwrap_or_default();
        if let Some(ty) = ty {
            let chain: Vec<&str> = self
                .game
                .type_chain(ty)
                .iter()
                .map(|t| t.name.as_str())
                .collect();
            let inherited: Vec<String> = all
                .iter()
                .filter(|(t, _)| chain.contains(&t.as_str()))
                .map(|(_, id)| id.clone())
                .collect();
            if !inherited.is_empty() {
                return inherited;
            }
            let extending: Vec<String> = all
                .iter()
                .filter(|(t, _)| self.game.type_chain(t).iter().any(|c| c.name == ty))
                .map(|(_, id)| id.clone())
                .collect();
            if !extending.is_empty() {
                return extending;
            }
        }
        all.into_iter().map(|(_, id)| id).collect()
    }

    /// Wires in every attribute an expression reads, and every function
    /// whose value it uses, as the value flows from the function.
    fn reads(&mut self, id: &str, e: &Expr) {
        let mut found: Vec<(String, WireKind, Option<Span>)> = Vec::new();
        e.walk(&mut |x| match &x.kind {
            ExprKind::GetAttr(inner, tag) if matches!(&inner.kind, ExprKind::Var(v) if v == "roll_tag") => {
                found.push((format!("roll_tag:{tag}"), WireKind::Rolls, x.span));
            }
            ExprKind::GetAttr(inner, name) if matches!(&inner.kind, ExprKind::Var(v) if v == "outcome") => {
                found.push((format!("outcome:{name}"), WireKind::Reads, x.span));
            }
            ExprKind::GetAttr(inner, name) => {
                let ty = self.type_of(inner);
                for from in self.declared(ty.as_deref(), name) {
                    found.push((from, WireKind::Reads, x.span));
                }
            }
            ExprKind::Call(name, _) if self.game.function(name).is_some() => {
                found.push((format!("function:{name}"), WireKind::Reads, x.span));
            }
            _ => {}
        });
        let back = self.here;
        for (other, kind, span) in found {
            self.here = span.or(back);
            if kind == WireKind::Rolls {
                let tag = other.trim_start_matches("roll_tag:").to_string();
                self.node(NodeKind::RollTag, &tag, None);
            }
            self.wire(&other, id, kind);
        }
        self.here = back;
    }

    /// The nodes, each marked with the node it folds into if it was made
    /// from a table with others, and the wires between them, each once, and
    /// none to itself.
    fn finish(self) -> Graph {
        let sources = &self.game.sources;
        let where_at = |span: Option<Span>| {
            span.and_then(|s| sources.location(s))
                .map(|l| format!("{}:{}", l.path, l.line))
        };
        // Blocks of a kind written once and made for many rows share where
        // they were written.
        let mut copies: BTreeMap<(NodeKind, String), Vec<&str>> = BTreeMap::new();
        for (id, b) in &self.blocks {
            if let Some(at) = where_at(b.span)
                && !matches!(
                    b.kind,
                    NodeKind::Attribute | NodeKind::Derived | NodeKind::Event
                )
            {
                copies.entry((b.kind, at)).or_default().push(id);
            }
        }
        let mut made_from: BTreeMap<&str, (String, String)> = BTreeMap::new();
        for ((kind, _), ids) in &copies {
            if ids.len() < 2 {
                continue;
            }
            let written = self
                .blocks
                .get(ids[0])
                .and_then(|b| b.span)
                .and_then(|s| sources.text(s))
                .and_then(written_label)
                .unwrap_or_else(|| {
                    ids[0]
                        .trim_start_matches(&format!("{}:", kind.word()))
                        .to_string()
                });
            // Written as the name of one of them, it would be that one
            let id = format!("{}:{written}", kind.word());
            let id = if self.blocks.contains_key(&id) && !ids.contains(&id.as_str()) {
                format!("{id}*")
            } else {
                id
            };
            for i in ids {
                made_from.insert(i, (id.clone(), written.clone()));
            }
        }
        let nodes: Vec<Node> = self
            .blocks
            .iter()
            .map(|(id, b)| Node {
                id: id.clone(),
                kind: b.kind,
                name: b.name.clone(),
                count: 1,
                at: where_at(b.span),
                made_from: made_from.get(id.as_str()).cloned(),
                span: b.span,
                stack: Vec::new(),
            })
            .collect();
        let place = |(block, span): &(String, Span)| {
            let at = sources.location(*span)?;
            Some(Place {
                file: at.path.to_string(),
                line: at.line,
                block: block.clone(),
            })
        };
        let wires = merged(
            self.wires
                .iter()
                .filter(|w| self.blocks.contains_key(&w.from) && self.blocks.contains_key(&w.to))
                .map(|w| Wire {
                    made_by: self
                        .made
                        .get(&(w.from.clone(), w.to.clone(), w.kind))
                        .into_iter()
                        .flatten()
                        .filter_map(place)
                        .collect(),
                    ..w.clone()
                }),
        );
        Graph { nodes, wires }
    }
}

/// How many wires from the nearest of `starts` each node is, going the way
/// `next` goes.
fn distances<'a>(
    starts: &[&'a str],
    next: &BTreeMap<&'a str, Vec<&'a str>>,
) -> BTreeMap<&'a str, usize> {
    let mut found: BTreeMap<&str, usize> = starts.iter().map(|s| (*s, 0)).collect();
    let mut queue: VecDeque<&str> = starts.iter().copied().collect();
    while let Some(id) = queue.pop_front() {
        let d = found.get(id).copied().unwrap_or(0);
        for n in next.get(id).into_iter().flatten() {
            if !found.contains_key(n) {
                found.insert(n, d + 1);
                queue.push_back(n);
            }
        }
    }
    found
}

/// The label of a block as written, e.g. `monster` from
/// `definition "monster" {`.
fn written_label(text: &str) -> Option<String> {
    let line = text.lines().next()?;
    let start = line.find('"')? + 1;
    let len = line[start..].find('"')?;
    Some(line[start..start + len].to_string())
}

/// How many wires each node is from the nearest of `starts`, for those within
/// `steps`, by what each is `near`.
fn spread<'a>(
    starts: &[&'a str],
    near: &BTreeMap<&str, Vec<&'a str>>,
    steps: usize,
) -> BTreeMap<&'a str, usize> {
    let mut found: BTreeMap<&str, usize> = starts.iter().map(|s| (*s, 0)).collect();
    let mut queue: VecDeque<(&str, usize)> = starts.iter().map(|s| (*s, 0)).collect();
    while let Some((id, d)) = queue.pop_front() {
        if d == steps {
            continue;
        }
        for next in near.get(id).into_iter().flatten() {
            if !found.contains_key(next) {
                found.insert(next, d + 1);
                queue.push_back((next, d + 1));
            }
        }
    }
    found
}
