//! Building view models from View Descriptions (see Panels and views in
//! DSL.md). Values are formatted as text here, in the format the MVP's TTY
//! shows (see Rendering in docs/server/terminal.md).

use serde::{Deserialize, Serialize};

use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{BlockKind, GameDefinition, PanelDef, PanelKind, ViewDef};

use crate::eval::{Eval, Scope};
use crate::game::{ActionOption, Game};
use crate::map_view::PanelToken;
use crate::reading::Reading;
use crate::storage::Storage;
use crate::world::{EntityId, Location, Value};

/// Who is looking (see Visibility in docs/engine/visibility.md): `viewer` in a `visible` expression, and
/// `player` in a view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewer {
    pub character: Option<EntityId>,
    /// Sees everything, whichever character they are looking from.
    pub gm: bool,
    /// The GM, looking as a character, who still edits what they look at.
    /// They are shown no more, but things have their real numbers.
    pub editing: bool,
    /// A player whose seat plays nothing for now. They see as `character`,
    /// and have nothing to do (see Swap and possession in docs/engine/seats.md).
    pub watching: bool,
}

impl Viewer {
    /// A player whose seat plays nothing.
    pub fn watching(character: Option<EntityId>) -> Self {
        Viewer {
            watching: true,
            ..Viewer::player(character)
        }
    }

    pub fn player(character: Option<EntityId>) -> Self {
        Viewer {
            character,
            gm: false,
            editing: false,
            watching: false,
        }
    }

    /// The GM, seeing only what `character` does.
    pub fn gm_as(character: Option<EntityId>) -> Self {
        Viewer {
            character,
            gm: false,
            editing: true,
            watching: false,
        }
    }

    pub fn gm(character: Option<EntityId>) -> Self {
        Viewer {
            character,
            gm: true,
            editing: true,
            watching: false,
        }
    }

    /// Nobody in particular, seeing everything, e.g. for the Timeline.
    pub fn everything() -> Self {
        Viewer::gm(None)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewModel {
    pub panels: Vec<PanelModel>,
    /// Why anything in the view shows `ERROR`, e.g. a Derived Attribute which
    /// could not be calculated. See `Game::record_errors`.
    pub errors: Vec<String>,
    /// The first page of the sheet a view shows in place of panels (see
    /// Sheets in docs/dsl/sheets.md). Its other pages are asked for by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheet: Option<Box<crate::sheet::SheetModel>>,
}

/// A panel, named in JSON by its `kind`, e.g. `"kind": "attributes"`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PanelModel {
    Attributes {
        /// What it is of, to ask why a value is what it is (see Explain in docs/engine/explain.md).
        entity: EntityId,
        title: String,
        description: String,
        /// The instances of statuses on it, as far as the viewer is told of
        /// them, in the order they started (see Statuses and sustaining in docs/page/playing.md).
        #[serde(default)]
        effects: Vec<StatusRow>,
        /// The uses it keeps up, for the GM and whoever plays it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sustaining: Vec<UseRow>,
        rows: Vec<AttributeRow>,
        /// Its abilities, in the order gained, as far as the viewer sees
        /// them (see Abilities in docs/dsl/abilities.md).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[cfg_attr(target_arch = "wasm32", serde(skip))]
        abilities: Vec<crate::game::AbilityView>,
    },
    Summary {
        title: String,
        text: String,
        lists: Vec<NamedList>,
        /// A client with a map shows it over the map (see Decks and making entities in docs/engine/decks.md).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        above_map: bool,
    },
    EntityList {
        title: String,
        lists: Vec<NamedList>,
    },
    Actions {
        actions: Vec<ActionOption>,
    },
    Log {
        lines: Vec<String>,
    },
    /// A map to show (see The `map` panel in docs/page/maps.md). What stands on it is
    /// here too, for clients with no map picture.
    Map {
        map: EntityId,
        name: String,
        grid: String,
        tokens: Vec<PanelToken>,
    },
    /// A kind this build does not know, from a newer server, which is left
    /// out.
    #[serde(other)]
    Unknown,
}

/// One attribute on an Attribute Panel, with its value as text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeRow {
    /// Its name, to ask why it is what it is (see Explain in docs/engine/explain.md).
    pub attribute: String,
    pub label: String,
    pub value: String,
    pub derived: bool,
    /// What it is beneath any statuses, if that differs, for those who may
    /// know: the GM, and whoever plays it (see Who sees a status in docs/engine/statuses.md).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underlying: Option<String>,
}

/// An instance of a status on something, as a client shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusRow {
    pub instance: EntityId,
    /// The name of its `status` block.
    pub status: String,
    pub label: String,
    /// How long is left, in `unit`s of Game Time, if it ends by itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// `left` in the game's words, as its larger units say it, e.g. "10
    /// minutes" for 100 rounds, for a client to show a player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_text: Option<String>,
    /// How many, for a status which stacks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stacks: Option<u64>,
    /// What players read of it, on pointing at it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A status a game has, which the GM can start on something.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusChoice {
    pub status: String,
    pub label: String,
    /// One of the game's conditions, which the GM's list puts first.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub condition: bool,
}

/// A use an entity keeps up, as a client shows it, e.g. "Concentrating:
/// Blessed (2 targets)". `instance` is its first, which the engine's
/// `end_sustain` action and the GM's edit name it by.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UseRow {
    pub instance: EntityId,
    pub text: String,
}

/// A labelled list of entity names, e.g. "Items: Stone, Tree branch".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NamedList {
    pub label: String,
    pub names: Vec<String>,
    /// Each one's description, in step with `names`, for a client to show on
    /// request. Empty for those with none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
    /// Each one's picture, in step with `names`, in its game system's `art`
    /// folder. Empty if none has one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<Option<String>>,
}

/// Why a view, or looking at an entity, shows nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewError {
    /// There is no view of this name, or none the viewer may see.
    NoView(String),
    /// There is no such entity, or nothing for the view to show.
    NotFound(String),
    /// The view cannot show what it was asked to, e.g. an entity of another
    /// type.
    Refused(String),
    /// The game's content could not be worked out, with where it is.
    Failed(String),
}

impl std::fmt::Display for ViewError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ViewError::NoView(name) => write!(f, "there is no view `{name}`"),
            ViewError::NotFound(m) | ViewError::Refused(m) | ViewError::Failed(m) => f.write_str(m),
        }
    }
}

fn no_entity() -> ViewError {
    ViewError::NotFound("that entity does not exist".to_string())
}

impl<S: Storage> Game<S> {
    /// Whether a panel or view's `visible` lets `viewer` see it.
    fn sees_in(&self, visible: Option<&Expr>, scope: &Scope, viewer: Viewer) -> bool {
        let Some(visible) = visible.filter(|_| !viewer.gm) else {
            return true;
        };
        self.eval().condition(visible, scope).unwrap_or(false)
    }
    /// Whether a `visible` expression lets `viewer` see part of `subject`.
    /// The GM sees everything, and with no expression so does everyone. One
    /// which fails shows nothing, so a mistake keeps a secret.
    pub(crate) fn sees(&self, visible: Option<&Expr>, subject: EntityId, viewer: Viewer) -> bool {
        self.reading().sees(visible, subject, viewer)
    }
    /// Whether `viewer` can see an attribute of `id`, which says `own`, or
    /// if it says nothing, as its entity's type says of its attributes.
    pub(crate) fn sees_attribute(&self, own: Option<&Expr>, id: EntityId, viewer: Viewer) -> bool {
        self.reading().sees_attribute(own, id, viewer)
    }
    /// Whether `viewer` can see that an entity is there. Everyone can see
    /// themselves. On a map with fog, a character of theirs must also find it
    /// (see Who sees what in docs/engine/maps.md).
    pub fn can_see(&self, id: EntityId, viewer: Viewer) -> bool {
        self.reading().can_see(id, viewer)
    }
    /// What looking at an entity shows: the first view whose `subject_type`
    /// it is, or, if the game system has none for it, its name and
    /// description.
    pub fn look(&self, id: EntityId) -> Result<ViewModel, ViewError> {
        self.look_for(id, Viewer::player(self.player()))
    }
    /// What looking at an entity shows, to a character.
    pub fn look_for(&self, id: EntityId, viewer: Viewer) -> Result<ViewModel, ViewError> {
        let entity = self.world.entity(id).ok_or_else(no_entity)?;
        let game = &self.game;
        let view = game.views.iter().find(|v| {
            v.subject_type
                .as_ref()
                .is_some_and(|t| game.is_a(&entity.entity_type, t))
                && self.can_see_view(&v.name, Some(id), viewer)
        });
        if let Some(view) = view {
            return self.view_for(&view.name, Some(id), viewer);
        }
        let text = match self.attribute(id, "description") {
            Ok(Value::String(d)) => d,
            _ => String::new(),
        };
        Ok(ViewModel {
            panels: vec![PanelModel::Summary {
                title: self.name(id),
                text,
                lists: Vec::new(),
                above_map: false,
            }],
            errors: Vec::new(),
            sheet: None,
        })
    }
    /// What a view's expressions can read, and the entity it shows.
    pub(crate) fn view_scope(
        &self,
        view: &ViewDef,
        subject: Option<EntityId>,
        viewer: Viewer,
    ) -> Result<(Scope, EntityId), ViewError> {
        self.reading().view_scope(view, subject, viewer)
    }
    /// Whether `viewer` can see a view. One which says who, and cannot be
    /// worked out, is kept from them.
    pub fn can_see_view(&self, name: &str, subject: Option<EntityId>, viewer: Viewer) -> bool {
        let Some(view) = self.game.view(name) else {
            return false;
        };
        if viewer.gm || view.visible.is_none() {
            return true;
        }
        self.view_scope(view, subject, viewer)
            .is_ok_and(|(scope, _)| self.sees_in(view.visible.as_ref(), &scope, viewer))
    }
    /// Builds a view. Views with `subject_type` need a subject entity.
    pub fn view(&self, name: &str, subject: Option<EntityId>) -> Result<ViewModel, ViewError> {
        self.view_for(name, subject, Viewer::player(self.player()))
    }
    /// A view, as a character sees it: `player` in the view is `viewer`.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "view", skip_all)
    )]
    pub fn view_for(
        &self,
        name: &str,
        subject: Option<EntityId>,
        viewer: Viewer,
    ) -> Result<ViewModel, ViewError> {
        let game = &self.game;
        let view = game
            .view(name)
            .filter(|_| self.can_see_view(name, subject, viewer))
            .ok_or_else(|| ViewError::NoView(name.to_string()))?;
        let eval = self.eval();
        let (scope, subject) = self.view_scope(view, subject, viewer)?;
        if let Some(sheet) = &view.sheet {
            let model = self
                .sheet_for(sheet, subject, None, viewer)
                .map_err(ViewError::Failed)?;
            return Ok(ViewModel {
                panels: Vec::new(),
                errors: Vec::new(),
                sheet: Some(Box::new(model)),
            });
        }
        let mut errors = Vec::new();
        let panels = view
            .panels
            .iter()
            .filter_map(|c| game.panel(c))
            .filter(|c| self.sees_in(c.visible.as_ref(), &scope, viewer))
            .filter_map(|c| self.panel(c, &eval, &scope, subject, viewer, &mut errors))
            .collect();
        Ok(ViewModel {
            panels,
            errors,
            sheet: None,
        })
    }
    fn panel(
        &self,
        panel: &PanelDef,
        eval: &Eval<'_>,
        scope: &Scope,
        subject: EntityId,
        viewer: Viewer,
        errors: &mut Vec<String>,
    ) -> Option<PanelModel> {
        let text = |e: &Option<charming_rpg_dsl::expr::Expr>, errors: &mut Vec<String>| match e {
            Some(e) => eval.text(e, scope).unwrap_or_else(|err| {
                errors.push(self.error_text(&err));
                crate::eval::ERROR_TEXT.into()
            }),
            None => String::new(),
        };
        let lists = |errors: &mut Vec<String>| {
            panel
                .lists
                .iter()
                .map(|l| {
                    let (names, details, images) = match eval.source(&l.source, scope) {
                        Ok(ids) => {
                            let seen = ids.into_iter().filter(|id| self.can_see(*id, viewer));
                            let seen: Vec<EntityId> = seen.collect();
                            let details =
                                seen.iter()
                                    .map(|id| match self.attribute(*id, "description") {
                                        Ok(Value::String(d)) => d,
                                        _ => String::new(),
                                    });
                            let details: Vec<String> = details.collect();
                            let any = details.iter().any(|d| !d.is_empty());
                            let image = |id: &EntityId| {
                                let of = self.world.entity(*id)?.definition.as_deref()?;
                                self.game.definition(of)?.image.clone()
                            };
                            let images: Vec<Option<String>> = seen.iter().map(image).collect();
                            let pictured = images.iter().any(Option::is_some);
                            let names = seen.iter().map(|id| self.name(*id)).collect();
                            (
                                names,
                                if any { details } else { Vec::new() },
                                if pictured { images } else { Vec::new() },
                            )
                        }
                        Err(err) => {
                            errors.push(format!("{}: {}", l.label, self.error_text(&err)));
                            (vec![crate::eval::ERROR_TEXT.into()], Vec::new(), Vec::new())
                        }
                    };
                    NamedList {
                        label: l.label.clone(),
                        names,
                        details,
                        images,
                    }
                })
                .collect()
        };
        Some(match panel.kind {
            PanelKind::Map => {
                let shown = panel.map.as_ref().map(|e| eval.eval(e, scope));
                let map = match shown {
                    Some(Ok(Value::Entity(id))) => id,
                    Some(Err(err)) => {
                        errors.push(self.error_text(&err));
                        return None;
                    }
                    _ => return None,
                };
                return self.map_panel(map, viewer, errors);
            }
            PanelKind::Attributes => PanelModel::Attributes {
                entity: subject,
                title: self.name(subject),
                description: eval.description(subject).unwrap_or_else(|err| {
                    errors.push(format!("description: {}", self.error_text(&err)));
                    crate::eval::ERROR_TEXT.into()
                }),
                effects: self.status_rows(subject, viewer),
                sustaining: self.use_rows(subject, viewer),
                rows: self.attribute_rows(eval, subject, viewer, errors),
                abilities: self.abilities_of(subject, viewer),
            },
            PanelKind::Summary => PanelModel::Summary {
                title: text(&panel.title, errors),
                text: text(&panel.text, errors),
                lists: lists(errors),
                above_map: panel.above_map,
            },
            PanelKind::EntityList => PanelModel::EntityList {
                title: text(&panel.title, errors),
                lists: lists(errors),
            },
            PanelKind::Actions => {
                let actor = panel
                    .actor
                    .as_ref()
                    .and_then(|a| match eval.eval(a, scope) {
                        Ok(actor) => Some(actor),
                        Err(err) => {
                            errors.push(self.error_text(&err));
                            None
                        }
                    });
                let actions = match viewer.character {
                    Some(id) if actor == Some(Value::Entity(id)) && !viewer.watching => {
                        let mut actions = self.seat_actions(id);
                        // What a player may not take now is said, as the list
                        // of the API's `actions` says it
                        if !viewer.gm {
                            self.mark_out_of_turn(&mut actions, id);
                            self.hide_errors_from_player(&mut actions);
                        }
                        actions
                    }
                    _ => Vec::new(),
                };
                PanelModel::Actions { actions }
            }
            PanelKind::Log => {
                let log = self.event_log_since_restart_for(viewer);
                let limit = panel
                    .limit
                    .and_then(|l| usize::try_from(l).ok())
                    .unwrap_or(log.len());
                PanelModel::Log {
                    lines: log[log.len().saturating_sub(limit)..].to_vec(),
                }
            }
        })
    }
    /// The instances on an entity, in the order they started, as `viewer`
    /// is told of them.
    pub fn status_rows(&self, id: EntityId, viewer: Viewer) -> Vec<StatusRow> {
        let eval = self.eval();
        let scope = Scope::of_self(Some(id));
        let now = *self.world().time.now;
        let unit = self
            .definition()
            .system
            .time
            .as_ref()
            .map(|t| t.unit.clone());
        eval.instances(id)
            .into_iter()
            .filter(|(_, def)| self.sees(def.visible.as_ref(), id, viewer))
            .map(|(instance, def)| {
                let own = scope
                    .clone()
                    .with("instance", Value::Entity(instance.id))
                    .with("source", instance.source.map_or(Value::Null, Value::Entity));
                let stacks = (def.repeat == charming_rpg_dsl::model::Repeat::Stack)
                    .then(|| eval.attribute(None, instance.id, "stacks").ok())
                    .flatten()
                    .and_then(|v| match v {
                        Value::Number(n) => n.to_int().and_then(|n| u64::try_from(n).ok()),
                        _ => None,
                    });
                StatusRow {
                    instance: instance.id,
                    status: def.name.clone(),
                    label: eval
                        .text(&def.label, &scope)
                        .unwrap_or_else(|_| def.name.clone()),
                    left: instance.due.map(|due| due.saturating_sub(now)),
                    unit: instance.due.and(unit.clone()),
                    left_text: instance
                        .due
                        .map(|due| self.time_amount(due.saturating_sub(now))),
                    stacks,
                    description: def
                        .description
                        .as_ref()
                        .and_then(|d| eval.prose(d, &own).ok()),
                }
            })
            .collect()
    }
    /// The uses an entity keeps up, for the GM and whoever plays it.
    pub fn use_rows(&self, id: EntityId, viewer: Viewer) -> Vec<UseRow> {
        if !(viewer.gm || viewer.editing || viewer.character == Some(id)) {
            return Vec::new();
        }
        let uses = self.world().uses_by(id, |u| u.sustain.is_some());
        uses.iter()
            .filter_map(|u| {
                Some(UseRow {
                    instance: u.handle()?,
                    text: self.use_text(u.id),
                })
            })
            .collect()
    }
    /// What a row should say is beneath its value, if the viewer may know:
    /// `told` is whether they are told of it at all, worked out once for
    /// all an entity's rows.
    fn underlying_text(
        eval: &Eval<'_>,
        id: EntityId,
        attribute: &str,
        value: &str,
        told: bool,
    ) -> Option<String> {
        if !told {
            return None;
        }
        let beneath = eval.underlying_value(id, attribute).ok()?;
        let beneath = format_value(eval, &beneath);
        (beneath != value).then_some(beneath)
    }
    /// The rows of an entity's attributes, as an attributes panel shows
    /// them to `viewer`.
    pub fn attribute_rows_for(&self, id: EntityId, viewer: Viewer) -> Vec<AttributeRow> {
        let eval = self.eval();
        self.attribute_rows(&eval, id, viewer, &mut Vec::new())
    }
    fn attribute_rows(
        &self,
        eval: &Eval<'_>,
        id: EntityId,
        viewer: Viewer,
        errors: &mut Vec<String>,
    ) -> Vec<AttributeRow> {
        let game: &GameDefinition = &self.game;
        let Some(entity) = eval.world.entity(id) else {
            return Vec::new();
        };
        // What is beneath a value is told only under a status the viewer
        // can see.
        let told = (viewer.gm || viewer.editing || viewer.character == Some(id))
            && !self.status_rows(id, viewer).is_empty();
        // As reading it gives: forms, then bonuses and finals (see Bonuses and final values
        // in docs/dsl/statuses.md), as Explain shows it (see Explain in docs/engine/explain.md). A mistake shows
        // as one, and never as what is stored beneath, which may be secret.
        let mut row = |name: &str, label: Option<&String>, derived: bool| {
            let label = label.cloned().unwrap_or_else(|| name.to_string());
            let value = match eval.attribute(None, id, name) {
                Ok(v) => format_value(eval, &v),
                Err(err) => {
                    errors.push(format!(
                        "{} of {}: {}",
                        label,
                        self.name(id),
                        self.error_text(&err)
                    ));
                    crate::eval::ERROR_TEXT.into()
                }
            };
            AttributeRow {
                attribute: name.to_string(),
                label,
                underlying: Self::underlying_text(eval, id, name, &value, told),
                value,
                derived,
            }
        };
        let mut rows = Vec::new();
        for a in game
            .attributes_of(&entity.entity_type)
            .into_iter()
            .filter(|a| !a.hidden && self.sees_attribute(a.visible.as_ref(), id, viewer))
        {
            rows.push(row(&a.name, a.label.as_ref(), false));
        }
        for d in game
            .derived_of(&entity.entity_type)
            .into_iter()
            .filter(|d| !d.hidden && self.sees_attribute(d.visible.as_ref(), id, viewer))
        {
            rows.push(row(&d.name, d.label.as_ref(), true));
        }
        rows
    }
}

/// Formats a value for the Attribute Panel (see Rendering in docs/server/terminal.md).
pub(crate) fn format_value(eval: &Eval<'_>, v: &Value) -> String {
    match v {
        Value::Null => "nothing".into(),
        Value::Bool(true) => "yes".into(),
        Value::Bool(false) => "no".into(),
        Value::List(items) if items.is_empty() => "none".into(),
        Value::List(items) => items
            .iter()
            .map(|i| format_value(eval, i))
            .collect::<Vec<_>>()
            .join(", "),
        // A definition by the name a player knows, e.g. "Martial Arts", not
        // its id
        Value::Block {
            kind: BlockKind::Definition,
            name,
        } => eval
            .game
            .definition(name)
            .and_then(|d| d.display_name.as_ref())
            .and_then(|n| match &n.kind {
                charming_rpg_dsl::expr::ExprKind::String(s) => Some(s.clone()),
                _ => None,
            })
            .unwrap_or_else(|| name.clone()),
        other => eval.value_text(other),
    }
}

/// How many statuses on statuses are followed to what they are on.
const ON_DEPTH: usize = 8;

impl<'a> Reading<'a> {
    /// Whether a `visible` expression lets `viewer` see part of `subject`.
    /// The GM sees everything, and with no expression so does everyone. One
    /// which fails shows nothing, so a mistake keeps a secret.
    pub(crate) fn sees(&self, visible: Option<&Expr>, subject: EntityId, viewer: Viewer) -> bool {
        let Some(visible) = visible.filter(|_| !viewer.gm) else {
            return true;
        };
        let looking = viewer.character.map_or(Value::Null, Value::Entity);
        let scope = Scope::of_self(Some(subject)).with("viewer", looking);
        self.eval().condition(visible, &scope).unwrap_or(false)
    }

    /// Whether `viewer` can see an attribute of `id`, which says `own`, or
    /// if it says nothing, as its entity's type says of its attributes.
    pub(crate) fn sees_attribute(&self, own: Option<&Expr>, id: EntityId, viewer: Viewer) -> bool {
        let by_type = || {
            let entity = self.world().entity(id)?;
            self.definition().attributes_visible_of(&entity.entity_type)
        };
        self.sees(own.or_else(by_type), id, viewer)
    }

    /// Whether `viewer` can see that an entity is there. Everyone can see
    /// themselves. On a map with fog, a character of theirs must also find it
    /// (see Who sees what in docs/engine/maps.md).
    pub fn can_see(&self, id: EntityId, viewer: Viewer) -> bool {
        // A status instance is on no map, but where what it is on is: it
        // is as fogged, or as much in the tray, as its target
        let mut on = id;
        for _ in 0..ON_DEPTH {
            let Some(Location::On { target }) =
                self.world().entity(on).and_then(|e| e.location.as_ref())
            else {
                break;
            };
            on = *target;
        }
        self.visible_to_all_but_fog(id, viewer)
            && !self.fog_hides(on, viewer)
            && !self.waits_in_tray(on, viewer)
    }

    /// What `visible` says of an entity, leaving fog out.
    pub(crate) fn visible_to_all_but_fog(&self, id: EntityId, viewer: Viewer) -> bool {
        if viewer.character == Some(id) {
            return true;
        }
        let Some(entity) = self.world().entity(id) else {
            return false;
        };
        // An instance is seen by those who see what it is on, and are told
        // of its status (see Who sees a status in docs/engine/statuses.md).
        if let Some(Location::On { target }) = &entity.location {
            let told = self
                .definition()
                .status(&entity.entity_type)
                .and_then(|s| s.visible.as_ref());
            return self.visible_to_all_but_fog(*target, viewer)
                && self.sees(told, *target, viewer);
        }
        let own = self.definition().visible_of(&entity.entity_type);
        // In a slot or container which says who sees into it, those it lets
        // in see it, and so do those its own `visible` lets see it (see Who sees into a container in docs/dsl/containers.md).
        if let Some(Location::Held {
            parent,
            holder: Some(holder),
        }) = &entity.location
            && let Some(inside) = self.contents_visible(*parent, holder)
        {
            return self.sees(Some(inside), *parent, viewer)
                || own.is_some_and(|own| self.sees(Some(own), id, viewer));
        }
        self.sees(own, id, viewer)
    }

    /// Who sees into a slot or container, if it says.
    fn contents_visible(&self, parent: EntityId, holder: &str) -> Option<&Expr> {
        let game = self.definition();
        let ty = &self.world().entity(parent)?.entity_type;
        game.slot_of(ty, holder)
            .or_else(|| game.container_of(ty, holder))?
            .contents_visible
            .as_ref()
    }

    /// What a view's expressions can read, and the entity it shows.
    pub(crate) fn view_scope(
        &self,
        view: &ViewDef,
        subject: Option<EntityId>,
        viewer: Viewer,
    ) -> Result<(Scope, EntityId), ViewError> {
        let name = &view.name;
        let eval = self.eval();
        let player = viewer.character.map_or(Value::Null, Value::Entity);
        let base = Scope::new().with("viewer", player);
        let subject = match (&view.subject, &view.subject_type, subject) {
            (Some(e), _, _) => match eval.eval(e, &base) {
                Ok(Value::Entity(id)) => id,
                Ok(_) => return Err(ViewError::NotFound(format!("view `{name}` has no subject"))),
                Err(e) => return Err(ViewError::Failed(self.error_text(&e))),
            },
            (None, Some(t), Some(id)) => {
                let entity = self.world.entity(id).ok_or_else(no_entity)?;
                if !self.game.is_a(&entity.entity_type, t) {
                    return Err(ViewError::Refused(format!(
                        "view `{name}` shows {t} entities"
                    )));
                }
                id
            }
            _ => {
                return Err(ViewError::Refused(format!(
                    "view `{name}` needs an entity to show"
                )));
            }
        };
        Ok((base.with("subject", Value::Entity(subject)), subject))
    }
}
