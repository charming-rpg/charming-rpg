//! Explain: attribute provenance (see Explain in docs/engine/explain.md). How a value was worked out,
//! and how a stored value came to be what it is, as a viewer may see it.
//! Nothing here changes the world or records anything.

use crate::words::possessive;
use serde::{Deserialize, Serialize};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::GameDefinition;

use crate::Game;
use crate::eval::{BonusPart, Eval, Named, Scope, Start, WatchedRead, Worked};
use crate::reading::Reading;
use crate::storage::Storage;
use crate::timeline::{Entry, EntryKind};
use crate::view::{Viewer, format_value};
use crate::world::{EntityId, Value};

/// What a viewer is told of something they may not see.
pub const UNSEEN: &str = "something you cannot see";

/// The cause of a value a change of Content Layers gave.
const CHANGED_RULES: &str = "the house rules changed";

/// How many changes a page of a value's history holds.
pub const HISTORY_PAGE: usize = 20;

/// How one attribute of one entity has its value, now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Explanation {
    pub entity: EntityId,
    pub attribute: String,
    pub label: String,
    /// The value, as the sheet shows it.
    pub value: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    pub start: Explained,
    /// Each status's bonus and final, in the order the instances started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// For the GM: where what was read differs from what the formula names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<Note>,
    /// The house rule which gave it, if a patch of a Content Layer, or of
    /// the scenario, wrote what it started from or its formula (see Content
    /// Layers in docs/dsl/content-layers.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_by: Option<SetBy>,
}

/// The patch which wrote what a value started from, or its formula, or
/// the layer which added it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetBy {
    /// The layer's name, or none for the scenario's own patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
    /// The patch, or none where the layer added what it started from, such
    /// as a homebrew item's value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
    /// What the game wrote, before the patch, if the patch set a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<String>,
}

/// What a stored value started from, as written: the entity's own value,
/// its definition's, or its type's default. Not in the browser's module,
/// whose games have no patches (see `GameDefinition::patched`).
#[cfg(not(target_arch = "wasm32"))]
fn started_from(eval: &Eval, id: EntityId, attr: &str) -> Option<charming_rpg_dsl::diag::Span> {
    let game = eval.game;
    let entity = eval.world.entity(id)?;
    let own = entity
        .key
        .as_ref()
        .and_then(|k| game.entities.iter().find(|e| e.key == *k))
        .and_then(|e| e.values.iter().find(|(n, _)| n == attr));
    let defined = || {
        entity
            .definition
            .as_ref()
            .and_then(|d| game.definition(d))
            .and_then(|d| d.values.iter().find(|(n, _)| n == attr))
    };
    match own.or_else(defined) {
        Some((_, e)) => e.span,
        None => game
            .default_of(&entity.entity_type, attr)
            .and_then(|e| e.span),
    }
}

/// What Explain says of a sheet's cell a patch wrote.
pub(crate) fn cell_set_by(
    game: &GameDefinition,
    span: Option<charming_rpg_dsl::diag::Span>,
) -> Option<SetBy> {
    set_by(game, span)
}

#[cfg(target_arch = "wasm32")]
fn started_from(_: &Eval, _: EntityId, _: &str) -> Option<charming_rpg_dsl::diag::Span> {
    None
}

/// What Explain says of a patch, if one wrote `span`.
#[cfg(not(target_arch = "wasm32"))]
fn set_by(game: &GameDefinition, span: Option<charming_rpg_dsl::diag::Span>) -> Option<SetBy> {
    let span = span?;
    match game.set_by(span) {
        Some(p) => Some(SetBy {
            layer: p.layer.as_ref().map(|id| {
                game.layer(id)
                    .map_or_else(|| id.clone(), |l| l.name.clone())
            }),
            patch: Some(p.patch.clone()),
            was: p.was.clone(),
        }),
        None => game.added_by(span).map(|l| SetBy {
            layer: Some(l.name.clone()),
            patch: None,
            was: None,
        }),
    }
}

#[cfg(target_arch = "wasm32")]
fn set_by(_: &GameDefinition, _: Option<charming_rpg_dsl::diag::Span>) -> Option<SetBy> {
    None
}

/// Where a value starts, before any bonus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Explained {
    /// The entity holds it, and this is how it came to.
    Stored {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        latest: Option<Change>,
    },
    /// Worked out from a formula.
    Derived {
        value: String,
        /// As written, for those who may see all it reads.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        formula: Option<String>,
        reads: Vec<Read>,
        /// What it adds up from, if its formula is a sum, in order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        terms: Vec<Term>,
        /// For the largest or smallest of several: which it took,
        /// "largest" or "smallest", and each of them, in order. The one
        /// equal to the value is the one taken; the rest gave way to it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pick: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        picks: Vec<Term>,
    },
    /// A status gives it in place of what is beneath.
    Form {
        value: String,
        /// The status's label, or `UNSEEN`.
        label: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        status: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instance: Option<EntityId>,
    },
    /// The engine keeps it, e.g. what a slot holds.
    Kept { value: String },
}

/// Something a derived value read, or `hidden` if the viewer may not see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Read {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity: Option<EntityId>,
    /// Its entity's name, or `UNSEEN` if the viewer cannot see it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// As the sheet would show it, or nothing if reading it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// It has an explanation of its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub explains: bool,
}

/// One term of a sum, e.g. a shield's +2 in armour class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Term {
    /// What it adds, below zero if it takes away.
    pub by: String,
    /// What it read, as the viewer may see each.
    pub reads: Vec<Read>,
}

/// A status's part in a value: a bonus, or a final.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Part {
    /// The status's label, or `UNSEEN`.
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<EntityId>,
    /// What it adds, or for a final, the value it gives.
    pub by: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stacking: Option<String>,
    pub counted: bool,
    /// Why it did not count, or why its stacking's total was capped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, rename = "final", skip_serializing_if = "std::ops::Not::not")]
    pub fin: bool,
    /// What gives it, where a definition's `grant` does: the item's name,
    /// e.g. "Ring of the Everbright Warder" (see What a definition gives in
    /// DSL.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given_by: Option<String>,
    /// The grant's `label`, e.g. "While attuned: Wisdom 20, +2 AC".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given_as: Option<String>,
}

/// For the GM, where what a formula read differs from what it names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// Named in the formula, and not read, e.g. through an empty slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_read: Vec<String>,
    /// Read, and not named in the formula, e.g. in a function or a `for`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_named: Vec<String>,
}

/// A change to a stored value, from the Timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    /// The entry, as the viewer is told its number, to page back from.
    pub entry: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    pub to: String,
    /// Game Time when it changed.
    pub time: u64,
    /// What changed it, as the viewer may be told.
    pub cause: String,
}

/// A page of a stored value's changes, newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct History {
    pub changes: Vec<Change>,
    /// Whether there are earlier ones, before the last of these.
    pub more: bool,
}

/// Why there is no explanation.
#[derive(Debug, Clone, PartialEq)]
pub enum NotExplained {
    /// No such entity or attribute, or not one the viewer may see: the same
    /// answer, so asking tells them nothing.
    NotFound,
    /// Working the value out failed.
    Failed(String),
}

/// The label of an attribute, derived attribute, slot or container.
pub(crate) fn label_of(game: &GameDefinition, ty: &str, attr: &str) -> String {
    game.attribute(ty, attr)
        .and_then(|a| a.label.clone())
        .or_else(|| game.derived(ty, attr).and_then(|d| d.label.clone()))
        .unwrap_or_else(|| plain_label(attr))
}

/// A name with no label of its own, as a player reads it: a slot or a
/// container, `main_hand` as "Main hand", or what the engine keeps, an
/// entity's `definition` as "Kind", never the author's id.
fn plain_label(attr: &str) -> String {
    if attr == "definition" {
        return "Kind".into();
    }
    let words = attr.replace('_', " ");
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => words,
    }
}

/// Whether an attribute of this type has an explanation of its own: an
/// attribute or a derived attribute, not a slot or what the engine keeps.
pub(crate) fn explains(game: &GameDefinition, ty: &str, attr: &str) -> bool {
    game.attribute(ty, attr).is_some() || game.derived(ty, attr).is_some()
}

/// A formula as written, from its source.
pub(crate) fn formula_text(game: &GameDefinition, formula: &Expr) -> Option<String> {
    let span = formula.span?;
    let file = game.sources.file(span.file)?;
    file.text
        .get(span.start as usize..span.end as usize)
        .map(str::to_string)
}

/// The GM's note: what the formula names and did not read, and what it
/// read and does not name.
pub(crate) fn note(eval: &Eval, reads: &[WatchedRead], named: &[Named]) -> Option<Note> {
    let mut note = Note::default();
    for n in named {
        let read = n.entity.is_some_and(|e| {
            reads
                .iter()
                .any(|r| r.entity == e && r.attribute == n.attribute)
        });
        if !read {
            note.not_read.push(match n.entity {
                Some(_) => n.path.clone(),
                None => format!("{} (what it is of is nothing)", n.path),
            });
        }
    }
    for r in reads {
        let named = named
            .iter()
            .any(|n| n.entity == Some(r.entity) && n.attribute == r.attribute);
        if !named {
            note.not_named.push(format!(
                "{} of {}",
                r.attribute,
                eval.name_or_error(r.entity)
            ));
        }
    }
    (!note.not_read.is_empty() || !note.not_named.is_empty()).then_some(note)
}

/// What a viewer may see, for explaining: the GM sees all; a draft's player
/// sees what `visible` lets them; a world's player as the sheet does.
pub(crate) trait Sight {
    fn sees_entity(&self, id: EntityId) -> bool;
    fn sees_value(&self, id: EntityId, attr: &str) -> bool;
    fn sees_status(&self, instance: EntityId) -> bool;
    fn gm(&self) -> bool;
    /// Whether the viewer may write what its player may write of `id`, e.g.
    /// notes (see Notes in docs/engine/sheets.md).
    fn writes(&self, id: EntityId) -> bool;
}

/// Builds an explanation from how a value was worked out, as `sight` lets
/// it be told.
pub(crate) fn explanation(
    eval: &Eval,
    sight: &dyn Sight,
    id: EntityId,
    attr: &str,
    worked: &Worked,
    latest: Option<Change>,
) -> Explanation {
    let game = eval.game;
    let ty = eval
        .world
        .entity(id)
        .map(|e| e.entity_type.clone())
        .unwrap_or_default();
    let scope = Scope::of_self(Some(id));
    let text = |e: &Option<Expr>| e.as_ref().and_then(|e| eval.text(e, &scope).ok());
    let prose = |e: &Option<Expr>| e.as_ref().and_then(|e| eval.prose(e, &scope).ok());
    let (short, help) = match (game.attribute(&ty, attr), game.derived(&ty, attr)) {
        (Some(a), _) => (text(&a.short), prose(&a.help)),
        (_, Some(d)) => (text(&d.short), prose(&d.help)),
        _ => (None, None),
    };
    let shown = |v: &Value| format_value(eval, v);
    let base = shown(&worked.base);
    let mut note_out = None;
    // What a house rule gave, while nothing has changed it since
    let set_by_out = match &worked.start {
        Start::Stored
            if latest
                .as_ref()
                .is_none_or(|c| c.cause == "as it started" || c.cause == CHANGED_RULES) =>
        {
            set_by(game, started_from(eval, id, attr))
        }
        Start::Derived { formula, .. } => set_by(game, formula.span),
        _ => None,
    };
    let start = match &worked.start {
        Start::Stored => Explained::Stored {
            value: base,
            latest,
        },
        Start::Kept => Explained::Kept { value: base },
        Start::Form { instance } => {
            let told = sight.sees_status(*instance);
            let status = eval.world.instance(*instance);
            let label = status
                .and_then(|i| game.status(&i.status))
                .and_then(|def| eval.text(&def.label, &scope).ok());
            Explained::Form {
                value: base,
                label: if told {
                    label.unwrap_or_default()
                } else {
                    UNSEEN.into()
                },
                status: status.filter(|_| told).map(|i| i.status.clone()),
                instance: told.then_some(*instance),
            }
        }
        Start::Derived {
            formula,
            reads,
            named,
            terms,
            picks,
        } => {
            let shown_reads: Vec<Read> = reads.iter().map(|r| read(eval, sight, r)).collect();
            let all_seen = shown_reads.iter().all(|r| !r.hidden)
                && named
                    .iter()
                    .all(|n| n.entity.is_none_or(|e| sight.sees_value(e, &n.attribute)));
            if sight.gm() {
                note_out = note(eval, reads, named);
            }
            Explained::Derived {
                value: base,
                // The formula is the author's text: the GM reads it, a player the parts
                formula: (all_seen && sight.gm())
                    .then(|| formula_text(game, formula))
                    .flatten(),
                reads: shown_reads,
                terms: shown_terms(eval, sight, terms),
                pick: picks
                    .as_ref()
                    .filter(|_| terms.is_empty())
                    .map(|p| pick_word(p.largest)),
                picks: picks
                    .as_ref()
                    .filter(|_| terms.is_empty())
                    .map(|p| shown_terms(eval, sight, &p.among))
                    .unwrap_or_default(),
            }
        }
    };
    Explanation {
        entity: id,
        attribute: attr.to_string(),
        label: label_of(game, &ty, attr),
        value: shown(&worked.value),
        short,
        help,
        start,
        parts: {
            let mut shown = parts(eval, sight, id, &worked.parts);
            // What its `max` or `min` held it to, last, as the value it gives
            if let Some((limit, most)) = worked.held {
                shown.push(Part {
                    label: if most {
                        "Held at its maximum"
                    } else {
                        "Held at its minimum"
                    }
                    .into(),
                    status: None,
                    instance: None,
                    by: limit.to_string(),
                    stacking: None,
                    counted: true,
                    why: None,
                    fin: true,
                    given_by: None,
                    given_as: None,
                });
            }
            shown
        },
        note: note_out,
        set_by: set_by_out,
    }
}

/// A sum's terms, as the viewer may see them: none if any term reads what
/// the viewer may not see, as its amount would tell them the value.
/// What a `max` or `min` took, as the page says it.
pub(crate) fn pick_word(largest: bool) -> String {
    if largest { "largest" } else { "smallest" }.to_string()
}

fn shown_terms(eval: &Eval, sight: &dyn Sight, terms: &[crate::eval::Term]) -> Vec<Term> {
    let seen = terms
        .iter()
        .flat_map(|t| &t.reads)
        .all(|r| sight.sees_value(r.entity, &r.attribute));
    if !seen {
        return Vec::new();
    }
    terms
        .iter()
        .map(|t| Term {
            by: t.by.to_string(),
            reads: t.reads.iter().map(|r| read(eval, sight, r)).collect(),
        })
        .collect()
}

/// One read, as the viewer may see it.
pub(crate) fn read(eval: &Eval, sight: &dyn Sight, r: &WatchedRead) -> Read {
    if !sight.sees_value(r.entity, &r.attribute) {
        return Read {
            hidden: true,
            entity: None,
            name: None,
            attribute: None,
            label: None,
            value: None,
            explains: false,
        };
    }
    let ty = eval
        .world
        .entity(r.entity)
        .map(|e| e.entity_type.clone())
        .unwrap_or_default();
    // What a slot holds is named only if the viewer can see it.
    let value = r.value.as_ref().map(|v| match v {
        Value::Entity(e) if !sight.sees_entity(*e) => UNSEEN.to_string(),
        other => format_value(eval, other),
    });
    Read {
        hidden: false,
        entity: Some(r.entity),
        name: Some(eval.name_or_error(r.entity)),
        attribute: Some(r.attribute.clone()),
        label: Some(label_of(eval.game, &ty, &r.attribute)),
        value,
        explains: explains(eval.game, &ty, &r.attribute),
    }
}

/// Each status's part, as the viewer may see it: its amount always, as it
/// changes the value they see, and what it is only if they are told of it.
fn parts(eval: &Eval, sight: &dyn Sight, id: EntityId, parts: &[BonusPart]) -> Vec<Part> {
    let game = eval.game;
    let scope = Scope::of_self(Some(id));
    parts
        .iter()
        .map(|p| {
            let told = sight.sees_status(p.instance);
            let instance = eval.world.instance(p.instance);
            let def = instance.and_then(|i| game.status(&i.status));
            let given = given(eval, p.instance);
            let label = def
                .and_then(|d| eval.text(&d.label, &scope).ok())
                .unwrap_or_default();
            let stacking = p.stacking.as_deref().and_then(|s| game.stacking(s));
            let why = match stacking {
                Some(s) if !p.counted => Some(eval.not_counted(s, id)),
                Some(s) if s.cap.is_some() && capped(eval, id, s, parts, p) => {
                    Some(eval.not_counted(s, id))
                }
                _ => None,
            };
            Part {
                label: if told { label } else { UNSEEN.into() },
                status: instance.filter(|_| told).map(|i| i.status.clone()),
                instance: told.then_some(p.instance),
                by: p.by.to_string(),
                // A stacking is named after what it is, which a hidden
                // status's may give away.
                stacking: p.stacking.clone().filter(|_| told),
                counted: p.counted,
                why: why.filter(|_| told || !p.counted),
                fin: p.fin,
                given_by: given.as_ref().filter(|_| told).map(|g| g.0.clone()),
                given_as: given.and_then(|g| g.1).filter(|_| told),
            }
        })
        .collect()
}

/// What gives an instance, where a grant does: its item's name, and the
/// grant's label, worked out with `self` the item and `bearer` its target.
fn given(eval: &Eval, instance: EntityId) -> Option<(String, Option<String>)> {
    let g = eval
        .world
        .grant_given
        .iter()
        .find(|g| g.instance == Some(instance))?;
    let item = eval.world.entity(g.item)?;
    let grant = item
        .definition
        .as_deref()
        .and_then(|d| eval.game.definition(d))
        .and_then(|d| d.gives.iter().find(|x| x.name == g.grant));
    let label = grant.and_then(|x| x.label.as_ref()).and_then(|l| {
        let scope = Scope::of_self(Some(g.item)).with("bearer", Value::Entity(g.bearer));
        eval.text(l, &scope).ok()
    });
    Some((eval.name_or_error(g.item), label))
}

/// Whether the bonuses under a capped stacking add up to more than its cap.
fn capped(
    eval: &Eval,
    id: EntityId,
    s: &charming_rpg_dsl::model::StackingDef,
    parts: &[BonusPart],
    p: &BonusPart,
) -> bool {
    let Some(Ok(Value::Number(cap))) = s
        .cap
        .as_ref()
        .map(|c| eval.eval(c, &Scope::of_self(Some(id))))
    else {
        return false;
    };
    let sum = parts
        .iter()
        .filter(|q| !q.fin && q.stacking == p.stacking)
        .try_fold(Decimal::ZERO, |sum, q| sum.checked_add(q.by));
    sum.is_some_and(|sum| sum > cap || Decimal::ZERO.checked_sub(cap).is_some_and(|low| sum < low))
}

/// Game Time after `entries`: that the last of them to pass time gave, or
/// 0. Read from the end back, only as far as it needs to.
/// A world's viewer, as the sheet sees.
pub(crate) struct InWorld<'g> {
    pub(crate) game: Reading<'g>,
    pub(crate) viewer: Viewer,
}

impl Sight for InWorld<'_> {
    fn sees_entity(&self, id: EntityId) -> bool {
        self.viewer.gm || self.game.can_see(id, self.viewer)
    }

    fn sees_value(&self, id: EntityId, attr: &str) -> bool {
        self.game.sees_value(id, attr, self.viewer)
    }

    fn sees_status(&self, instance: EntityId) -> bool {
        self.viewer.gm || self.game.visible_to_all_but_fog(instance, self.viewer)
    }

    fn gm(&self) -> bool {
        self.viewer.gm
    }

    fn writes(&self, id: EntityId) -> bool {
        self.viewer.gm || self.viewer.editing || self.viewer.character == Some(id)
    }
}

impl<S: Storage> Game<S> {
    /// How an attribute of an entity has its value now, as `viewer` may be
    /// told it (see Explain in docs/engine/explain.md).
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "explain", skip_all)
    )]
    pub fn explain(
        &self,
        id: EntityId,
        attr: &str,
        viewer: Viewer,
    ) -> Result<Explanation, NotExplained> {
        self.reading().explain(id, attr, viewer)
    }
    /// A page of a stored value's changes, newest first, before the entry
    /// numbered `before` as the viewer was told it, or the latest.
    pub fn history(
        &self,
        id: EntityId,
        attr: &str,
        viewer: Viewer,
        before: Option<u64>,
    ) -> Result<History, NotExplained> {
        self.reading().history(id, attr, viewer, before)
    }
    /// What led to a change, as `viewer` may be told: the action, and who
    /// took it, if they can see who; the GM; or the rules. The GM is also
    /// told which rule, or what recorded it.
    pub(crate) fn cause_of(&self, entry: &Entry, viewer: Viewer) -> String {
        self.reading().cause_of(entry, viewer)
    }
    /// An action's label, for the actor who took it, or its name if the
    /// label needs what was chosen.
    pub(crate) fn action_label(
        &self,
        action: &charming_rpg_dsl::model::ActionDef,
        actor: Option<EntityId>,
    ) -> String {
        self.reading().action_label(action, actor)
    }
}

impl<'a> Reading<'a> {
    /// Whether `viewer` may see an attribute of an entity, as the sheet
    /// shows it: the entity, and the attribute's own `visible` or its
    /// type's. What a slot holds and what the engine keeps are seen with
    /// the entity.
    pub(crate) fn sees_value(&self, id: EntityId, attr: &str, viewer: Viewer) -> bool {
        if viewer.gm {
            return self.world().entity(id).is_some();
        }
        if !self.can_see(id, viewer) {
            return false;
        }
        let Some(entity) = self.world().entity(id) else {
            return false;
        };
        let game = self.definition();
        let ty = &entity.entity_type;
        match (game.attribute(ty, attr), game.derived(ty, attr)) {
            (Some(a), _) => self.sees_attribute(a.visible.as_ref(), id, viewer),
            (_, Some(d)) => self.sees_attribute(d.visible.as_ref(), id, viewer),
            _ => true,
        }
    }

    /// How an attribute of an entity has its value now, as `viewer` may be
    /// told it (see Explain in docs/engine/explain.md).
    pub fn explain(
        &self,
        id: EntityId,
        attr: &str,
        viewer: Viewer,
    ) -> Result<Explanation, NotExplained> {
        let ty = self
            .world()
            .entity(id)
            .map(|e| e.entity_type.clone())
            .ok_or(NotExplained::NotFound)?;
        if !explains(self.definition(), &ty, attr) || !self.sees_value(id, attr, viewer) {
            return Err(NotExplained::NotFound);
        }
        let eval = self.eval();
        let worked = eval
            .worked_out(id, attr)
            .map_err(|e| NotExplained::Failed(e.message))?;
        let latest = match worked.start {
            Start::Stored => self.changes(id, attr, viewer, None, 1).0.into_iter().next(),
            _ => None,
        };
        let sight = InWorld {
            game: *self,
            viewer,
        };
        Ok(explanation(&eval, &sight, id, attr, &worked, latest))
    }

    /// A page of a stored value's changes, newest first, before the entry
    /// numbered `before` as the viewer was told it, or the latest.
    pub fn history(
        &self,
        id: EntityId,
        attr: &str,
        viewer: Viewer,
        before: Option<u64>,
    ) -> Result<History, NotExplained> {
        let ty = self
            .world()
            .entity(id)
            .map(|e| e.entity_type.clone())
            .ok_or(NotExplained::NotFound)?;
        if self.definition().attribute(&ty, attr).is_none() || !self.sees_value(id, attr, viewer) {
            return Err(NotExplained::NotFound);
        }
        let before = before.map(|b| self.entry_seen_as(b, viewer));
        let (changes, more) = self.changes(id, attr, viewer, before, HISTORY_PAGE);
        Ok(History { changes, more })
    }

    /// Up to `count` changes to an attribute, newest first, before entry
    /// `before`, and whether there are more. Only the entries which changed
    /// it are read, as the Timeline's index has them, from the newest back,
    /// only as far as it needs to.
    fn changes(
        &self,
        id: EntityId,
        attr: &str,
        viewer: Viewer,
        before: Option<u64>,
        count: usize,
    ) -> (Vec<Change>, bool) {
        let end = before.unwrap_or(u64::MAX);
        let mut out = Vec::new();
        let mut more = false;
        let eval = self.eval();
        // What was undone did not happen (see Undo in docs/engine/gm.md).
        let undone = self.undone();
        // Only the entries which changed it are read, from the index, as
        // far back as the page goes
        let ids = self.entries().changes_of(id, attr);
        let ids = &ids[..ids.partition_point(|c| *c < end)];
        for cid in ids.iter().rev() {
            if undone
                .iter()
                .any(|(first, last)| (*first..=*last).contains(cid))
            {
                continue;
            }
            if out.len() == count {
                more = true;
                break;
            }
            let Ok(Some(e)) = self.entries().get(*cid, self.stored) else {
                continue;
            };
            let EntryKind::AttributeChanged { before, after, .. } = &e.kind else {
                continue;
            };
            out.push(Change {
                entry: self.seen_entry(e.id, viewer),
                from: Some(format_value(&eval, before)),
                to: format_value(&eval, after),
                time: self.entries().time_at(e.id, self.stored).unwrap_or(0),
                cause: self.cause_of(&e, viewer),
            });
        }
        (out, more)
    }

    /// What led to a change, as `viewer` may be told: the action, and who
    /// took it, if they can see who; the GM; or the rules. The GM is also
    /// told which rule, or what recorded it.
    pub(crate) fn cause_of(&self, entry: &Entry, viewer: Viewer) -> String {
        let find = |id: u64| self.entries().get(id, self.stored).ok().flatten();
        let mut at = Some(std::borrow::Cow::Borrowed(entry));
        while let Some(e) = at {
            // What the GM ran secretly says nothing more (see Secret rolls
            // in docs/engine/visibility.md).
            let run_secretly = e.kind.secret_start() || e.kind.secret_with_cause();
            if !viewer.gm && run_secretly && self.secret_entry(e.id) {
                return "the GM".into();
            }
            match &e.kind {
                EntryKind::Action { action, .. } => {
                    let label = self
                        .definition()
                        .action(action)
                        .map_or_else(|| action.clone(), |a| self.action_label(a, e.target));
                    let said = match e.target {
                        Some(who) if viewer.gm || self.can_see(who, viewer) => {
                            format!("{label}, by {}", self.name(who))
                        }
                        Some(_) => format!("{label}, by {UNSEEN}"),
                        None => label,
                    };
                    return self.with_decision(&e, said);
                }
                EntryKind::Command { command, .. } => {
                    let label = self
                        .definition()
                        .command(command)
                        .map_or_else(|| command.clone(), |c| c.label.clone());
                    return format!("{label}, by the GM");
                }
                // e.g. "Weather it, by Ann", "Weather it, by the GM for Ann"
                EntryKind::AskAnswered { ask, by, .. } => {
                    let label = crate::game::ask_label(self.definition(), ask);
                    let who = match e.target {
                        Some(id) if viewer.gm || self.can_see(id, viewer) => self.name(id),
                        Some(_) => UNSEEN.to_string(),
                        None => String::new(),
                    };
                    let said = match by {
                        crate::timeline::Answerer::Player => format!("{label}, by {who}"),
                        crate::timeline::Answerer::Gm => format!("{label}, by the GM for {who}"),
                        crate::timeline::Answerer::Rules => {
                            format!("{label}, by the rules for {who}")
                        }
                    };
                    return self.with_decision(&e, said);
                }
                EntryKind::Asked { ask, .. } | EntryKind::Together { ask, .. } => {
                    let label = crate::game::ask_label(self.definition(), ask);
                    return format!("{label}, asked by the GM");
                }
                // e.g. "Check, asked for by Wren", "Check, approved by the GM"
                EntryKind::AskRequested { ask, .. } => {
                    let label = crate::game::ask_label(self.definition(), ask);
                    let who = match e.target {
                        Some(id) if viewer.gm || self.can_see(id, viewer) => self.name(id),
                        _ => UNSEEN.to_string(),
                    };
                    return format!("{label}, asked for by {who}");
                }
                EntryKind::AskRequestAnswered { ask, approved, .. } => {
                    let label = crate::game::ask_label(self.definition(), ask);
                    let how = if *approved { "approved" } else { "refused" };
                    return format!("{label}, {how} by the GM");
                }
                EntryKind::Edited { by: Some(who), .. } => {
                    return if viewer.gm || self.can_see(*who, viewer) {
                        format!("written by {} player", possessive(&self.name(*who)))
                    } else {
                        format!("written by the player of {UNSEEN}")
                    };
                }
                EntryKind::Edited { reason, .. } => {
                    return match reason.as_ref().filter(|_| viewer.gm) {
                        Some(r) => format!("the GM: {r}"),
                        None => "the GM".into(),
                    };
                }
                EntryKind::Lifecycle { .. } | EntryKind::ChapterStarted { .. } => {
                    return "as it started".into();
                }
                EntryKind::LayersChanged { .. } => {
                    return CHANGED_RULES.into();
                }
                _ => {}
            }
            at = e.cause.and_then(find);
        }
        if viewer.gm {
            entry.actor.clone()
        } else {
            "the game's rules".into()
        }
    }

    /// `said`, with the GM named where the GM decided a roll of this act's
    /// tick, as the Timeline names them (see Deciding a roll in docs/engine/gm.md): a
    /// value it fed is not the dice's alone.
    fn with_decision(&self, act: &Entry, said: String) -> String {
        let decided = self.entries().on_from(act.id, self.stored).any(|next| {
            next.is_ok_and(|n| {
                n.tick == act.tick
                    && matches!(&n.kind, EntryKind::RollChanged { step, .. }
                        if step.kind == crate::timeline::RollStepKind::Decided)
            })
        });
        if decided {
            format!("{said}, the roll decided by the GM")
        } else {
            said
        }
    }

    /// An action's label, for the actor who took it, or its name if the
    /// label needs what was chosen.
    pub(crate) fn action_label(
        &self,
        action: &charming_rpg_dsl::model::ActionDef,
        actor: Option<EntityId>,
    ) -> String {
        let eval = self.eval();
        let scope = Scope::of_self(actor);
        // A label which cannot be worked out here, as it names what an
        // action is granted by, reads as its key spoken: "misty_step" is
        // "Misty step", never the key itself
        eval.text(&action.label, &scope)
            .unwrap_or_else(|_| spoken_key(&action.name))
    }
}

/// A key as words: underscores are spaces and the first letter is a capital.
pub(crate) fn spoken_key(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut chars = words.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}
