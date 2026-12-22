//! A world's sheets, for a viewer (see Sheets in docs/dsl/sheets.md): the sheet model, a value
//! explained by its path, and what only a world in play has, its actions,
//! abilities, Timeline, seats and previews of commands.

use charming_rpg_dsl::expr::Expr;
use charming_rpg_dsl::model::{ActionDef, PlaceName, SOURCE};

use super::{ActionOption, Game};
use crate::eval::Scope;
use crate::explain::{Explanation, NotExplained};
use crate::game::AbilityView;
use crate::sheet::{
    Builder, CellExplained, FormModel, Place, Play, PreviewRow, SeatModel, SheetModel, Viewing,
    base_scope,
};
use crate::storage::Storage;
use crate::timeline::Entry;
use crate::view::Viewer;
use crate::world::{EntityId, Input, Inputs, Value};

/// A world, as one viewer sees it, for the parts of a sheet only play has.
struct InPlay<'g, S: Storage> {
    game: &'g Game<S>,
    viewer: Viewer,
}

impl<S: Storage> InPlay<'_, S> {
    /// Who takes the actions a sheet offers: the viewer's character, while
    /// they play it.
    fn actor(&self) -> Option<EntityId> {
        self.viewer
            .character
            .filter(|_| !self.viewer.watching && !self.viewer.gm)
    }
}

impl<S: Storage> Play for InPlay<'_, S> {
    fn entry_actions(&self, action: &str, entry: EntityId) -> Vec<ActionOption> {
        let Some(actor) = self.actor() else {
            return Vec::new();
        };
        let Some(def) = self.game.game.action(action) else {
            return Vec::new();
        };
        let first = def.listing_input().map(|i| i.name.as_str());
        let mut options: Vec<ActionOption> = self
            .game
            .actions_for(actor)
            .into_iter()
            .filter(|o| o.action == action)
            .filter(|o| {
                let is = |name: &str| matches!(o.inputs.get(name), Some(Input::Entity(id)) if *id == entry);
                is(SOURCE) || first.is_some_and(is)
            })
            .collect();
        if !self.viewer.gm {
            self.game.hide_errors_from_player(&mut options);
        }
        options
    }

    fn button(&self, action: &str, given: &[(String, Value)]) -> Result<ActionOption, String> {
        let Some(actor) = self.actor() else {
            return Err("Only its player can do this.".into());
        };
        let def: &ActionDef = self
            .game
            .game
            .action(action)
            .ok_or_else(|| format!("there is no action `{action}`"))?;
        let given: Inputs = given
            .iter()
            .map(|(name, v)| (name.clone(), Input::of(v)))
            .collect();
        let listed = self
            .game
            .actions_for(actor)
            .into_iter()
            .filter(|o| o.action == def.name)
            .find(|o| {
                given
                    .iter()
                    .all(|(k, v)| o.inputs.get(k).is_none_or(|x| x == v))
            });
        match listed {
            Some(mut o) => {
                for (k, v) in given {
                    o.inputs.entry(k).or_insert(v);
                }
                if !self.viewer.gm {
                    self.game
                        .hide_errors_from_player(std::slice::from_mut(&mut o));
                }
                Ok(o)
            }
            None => Err("This cannot be done now.".into()),
        }
    }

    fn abilities(&self, of: EntityId, kind: Option<&str>) -> Vec<AbilityView> {
        let game = &self.game.game;
        self.game
            .abilities_of(of, self.viewer)
            .into_iter()
            .filter(|a| {
                kind.is_none_or(|k| {
                    self.game
                        .world
                        .entity(a.id)
                        .is_some_and(|e| game.is_a(&e.entity_type, k))
                })
            })
            .collect()
    }

    fn journal(&self, about: EntityId, limit: Option<u64>) -> Vec<String> {
        self.game.journal(about, self.viewer, limit)
    }

    fn seats(&self) -> Vec<SeatModel> {
        let game = self.game;
        game.seats()
            .into_iter()
            .filter(|seat| self.viewer.gm || game.can_see(*seat, self.viewer))
            .map(|seat| {
                let character = game.playing(seat);
                SeatModel {
                    seat,
                    key: game.world.entity(seat).and_then(|e| e.key.clone()),
                    seat_name: game.name(seat),
                    character,
                    name: character.map_or_else(|| "nobody".into(), |c| game.name(c)),
                    player: None,
                }
            })
            .collect()
    }

    fn command(&self, name: &str, on: Option<EntityId>) -> Option<super::CommandOffer> {
        if !self.viewer.gm {
            return None;
        }
        let mut offer = self.game.command_named(name)?;
        if let Some(on) = on
            && let Some(params) = self.game.command_params_on(name, &[on])
        {
            offer.params = params;
        }
        Some(offer)
    }

    fn ask(&self, name: &str) -> Option<super::AskOffer> {
        if !self.viewer.gm {
            return None;
        }
        self.game.asks().into_iter().find(|a| a.ask == name)
    }

    fn preview(
        &self,
        command: &str,
        rows: &[Expr],
        scope: &Scope,
    ) -> Result<Vec<PreviewRow>, String> {
        self.game.preview_command(command, rows, scope, self.viewer)
    }
}

impl<S: Storage> Game<S> {
    /// A page of a sheet of an entity, as `viewer` sees it: the first they
    /// may open, if `page` does not say.
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "sheet", skip_all)
    )]
    pub fn sheet_for(
        &self,
        sheet: &str,
        subject: EntityId,
        page: Option<&str>,
        viewer: Viewer,
    ) -> Result<SheetModel, String> {
        self.kept_page(
            "sheet",
            || format!("sheet {sheet:?} {subject:?} {page:?} {viewer:?}"),
            || self.build_sheet(sheet, subject, page, viewer),
        )
    }

    fn build_sheet(
        &self,
        sheet: &str,
        subject: EntityId,
        page: Option<&str>,
        viewer: Viewer,
    ) -> Result<SheetModel, String> {
        let def = self
            .game
            .sheet(sheet)
            .ok_or_else(|| format!("there is no sheet `{sheet}`"))?;
        let entity = self
            .world
            .entity(subject)
            .filter(|_| viewer.gm || self.can_see(subject, viewer))
            .ok_or("that entity does not exist")?;
        if !self.game.is_a(&entity.entity_type, &def.subject_type) {
            return Err(format!(
                "sheet `{sheet}` shows {} entities",
                def.subject_type
            ));
        }
        let eval = self.eval();
        let sight = crate::explain::InWorld {
            game: self.reading(),
            viewer,
        };
        let play = InPlay { game: self, viewer };
        let scope = base_scope(subject, viewer.character, None);
        Builder::new(&eval, &sight, Some(&play), Viewing::of(viewer.gm), def)
            .build(def, page, subject, &scope)
    }

    /// A form of an entity, as `viewer` sees it in a place, by the sheet
    /// nearest on its type's chain (see Forms and Forms in docs/dsl/sheets.md). An
    /// entity whose type has no sheet is its name alone.
    pub fn form_of(
        &self,
        subject: EntityId,
        place: Place,
        viewer: Viewer,
    ) -> Result<FormModel, String> {
        self.kept_page(
            "form",
            || format!("form {subject:?} {place:?} {viewer:?}"),
            || self.build_form(subject, place.clone(), viewer),
        )
    }

    fn build_form(
        &self,
        subject: EntityId,
        place: Place,
        viewer: Viewer,
    ) -> Result<FormModel, String> {
        let entity = self
            .world
            .entity(subject)
            .filter(|_| viewer.gm || self.can_see(subject, viewer))
            .ok_or("that entity does not exist")?;
        let Some(def) = self.game.sheet_of(&entity.entity_type) else {
            return Ok(FormModel {
                sheet: None,
                form: place.name.form(),
                place: Some(place),
                drawn: None,
                subject,
                title: self.name(subject),
                summary: None,
                theme: None,
                parts: Vec::new(),
                errors: Vec::new(),
            });
        };
        let eval = self.eval();
        let sight = crate::explain::InWorld {
            game: self.reading(),
            viewer,
        };
        let play = InPlay { game: self, viewer };
        let scope = base_scope(subject, viewer.character, None);
        Ok(
            Builder::new(&eval, &sight, Some(&play), Viewing::of(viewer.gm), def)
                .form(def, place, subject, &scope),
        )
    }

    /// The turn order's forms, a `line` for each slot whose roller `viewer`
    /// can see, first to last, each knowing its slot, its Initiative, and
    /// whether it is up or on deck.
    pub fn turn_forms(&self, viewer: Viewer) -> Vec<FormModel> {
        self.kept_page(
            "turn forms",
            || format!("turn forms {viewer:?}"),
            || self.build_turn_forms(viewer),
        )
    }

    fn build_turn_forms(&self, viewer: Viewer) -> Vec<FormModel> {
        let Some(turns) = &*self.world.time.turns else {
            return Vec::new();
        };
        turns
            .slots
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| {
                let place = self.turn_place(i)?;
                self.form_of(slot.rolled_by, place, viewer).ok()
            })
            .collect()
    }

    /// A slot of the turn order as a place: its Initiative, and whether it
    /// is up or on deck. On deck is the next slot someone can take (see
    /// `next_up`), round to the first, and the first once the round is over.
    fn turn_place(&self, i: usize) -> Option<Place> {
        let turns = self.world.time.turns.as_ref()?;
        let slot = turns.slots.get(i)?;
        let next = super::next_up(&self.game, &self.world, turns);
        Some(Place {
            slot: Some(i),
            up: i == turns.current,
            next: next == Some(i) && i != turns.current,
            initiative: slot.rolled.then_some(slot.total),
            ranked: slot.ranked.clone(),
            ..Place::at(PlaceName::Turns)
        })
    }

    /// Where an entity is drawn, as a place knows it: its first slot, for
    /// the turn order; who acts, for a token pointed at or a target, the
    /// viewer's own if `actor` does not say.
    pub fn place_of(
        &self,
        name: PlaceName,
        subject: EntityId,
        actor: Option<EntityId>,
        action: Option<String>,
        viewer: Viewer,
    ) -> Place {
        match name {
            PlaceName::Turns => self
                .world
                .time
                .turns
                .as_ref()
                .and_then(|t| t.slots.iter().position(|s| s.rolled_by == subject))
                .and_then(|i| self.turn_place(i))
                .unwrap_or_else(|| Place::at(name)),
            PlaceName::Hover | PlaceName::Target => Place {
                actor: actor.or_else(|| self.place_actor(viewer)),
                action: action.filter(|_| name == PlaceName::Target),
                ..Place::at(name)
            },
            _ => Place::at(name),
        }
    }

    /// Who acts, for a place which asks: the viewer's character, while they
    /// play it, or for the GM the one whose turn it is.
    pub fn place_actor(&self, viewer: Viewer) -> Option<EntityId> {
        match viewer.character {
            Some(c) if !viewer.gm && !viewer.watching => Some(c),
            _ if viewer.gm => self.turn_of().first().copied(),
            _ => None,
        }
    }

    /// How a value of a sheet was worked out, by its path, as `viewer` may
    /// be told it (see Help and Explain in docs/engine/sheets.md).
    pub fn explain_sheet(
        &self,
        sheet: &str,
        subject: EntityId,
        path: &str,
        viewer: Viewer,
    ) -> Result<Explanation, NotExplained> {
        self.explain_sheet_at(sheet, subject, path, None, viewer)
    }

    /// A value of a sheet explained, as drawn in a place: a form's values
    /// may read `place` (see Forms in docs/dsl/sheets.md).
    #[cfg_attr(
        feature = "trace",
        tracing::instrument(level = "info", name = "explain", skip_all)
    )]
    pub fn explain_sheet_at(
        &self,
        sheet: &str,
        subject: EntityId,
        path: &str,
        place: Option<&Place>,
        viewer: Viewer,
    ) -> Result<Explanation, NotExplained> {
        let def = self.game.sheet(sheet).ok_or(NotExplained::NotFound)?;
        let entity = self
            .world
            .entity(subject)
            .filter(|_| viewer.gm || self.can_see(subject, viewer))
            .ok_or(NotExplained::NotFound)?;
        if !self.game.is_a(&entity.entity_type, &def.subject_type) {
            return Err(NotExplained::NotFound);
        }
        let eval = self.eval();
        let sight = crate::explain::InWorld {
            game: self.reading(),
            viewer,
        };
        let play = InPlay { game: self, viewer };
        let mut scope = base_scope(subject, viewer.character, None);
        if let Some(place) = place {
            scope = scope.with("place", place.value());
        }
        match Builder::new(&eval, &sight, Some(&play), Viewing::of(viewer.gm), def)
            .explain(def, path, subject, &scope)
        {
            Some(CellExplained::Cell(e)) => Ok(*e),
            Some(CellExplained::Attribute(id, attr)) => self.explain(id, &attr, viewer),
            None => Err(NotExplained::NotFound),
        }
    }

    /// The Event Log of what an entity did and what was done to it, as
    /// `viewer` reads it, the latest `limit` lines (see The journal in
    /// docs/engine/sheets.md).
    pub fn journal(&self, about: EntityId, viewer: Viewer, limit: Option<u64>) -> Vec<String> {
        // What it is, and the instances of statuses on it, which an entry
        // about is about it too
        let mut targets = self.timeline.instances_on(about);
        targets.push(about);
        let ours = |e: &Entry| e.target.is_some_and(|t| targets.contains(&t));
        let keep = limit.and_then(|l| usize::try_from(l).ok());
        let held = self.timeline.held();
        let mut lines = self.log_lines(held.iter().filter(|e| ours(e)), viewer);
        // Those not held are read, only the entries about it, newest first,
        // until there are lines enough
        let mut before = held.first().map_or(0, |e| e.id);
        while !self.timeline.whole() && before > 1 && keep.is_none_or(|k| lines.len() < k) {
            let page = crate::entries::PAGE;
            let read = match self.storage.entries_of(Some(&targets), None, before, page) {
                Ok(read) => read,
                Err(e) if viewer.gm => {
                    return vec![format!("(The journal could not be read: {e}.)")];
                }
                Err(_) => return vec!["(The journal could not be read.)".into()],
            };
            let Some(oldest) = read.last() else {
                break;
            };
            before = oldest.id;
            let more = read.len() == page;
            lines.splice(0..0, self.log_lines(read.iter().rev(), viewer));
            if !more {
                break;
            }
        }
        let keep = keep.unwrap_or(lines.len());
        lines[lines.len().saturating_sub(keep)..].to_vec()
    }

    /// What a command would make of some values, read before and after, as
    /// `viewer` may see them (see Sheets in docs/dsl/sheets.md). It runs on a copy
    /// of the world, which is kept nowhere. A command left to chance, which
    /// rolls dice or shuffles, is not previewed, as the copy would use the
    /// world's own generator and tell what it will give.
    pub(crate) fn preview_command(
        &self,
        command: &str,
        rows: &[Expr],
        scope: &Scope,
        viewer: Viewer,
    ) -> Result<Vec<PreviewRow>, String> {
        let def = self
            .game
            .command(command)
            .ok_or_else(|| format!("there is no command `{command}`"))?;
        let subject = match scope.get("subject") {
            Some(Value::Entity(id)) => *id,
            _ => return Err("a preview needs its sheet's subject".into()),
        };
        let mut copy = Game {
            game: self.game.clone(),
            world: self.world.clone(),
            timeline: self.timeline.clone(),
            storage: crate::storage::MemoryStorage::default(),
            clock: Box::new(crate::storage::FixedClock(self.clock.now())),
            stopped_run: Vec::new(),
            held: None,
            in_parts: false,
            stretch: None,
            jumping: self.jumping,
            jumped: 0,
            noted: Vec::new(),
            sight: Default::default(),
            secrets: Default::default(),
            pages: Default::default(),
        };
        match copy.run_command(command, &[subject], Default::default()) {
            Ok(super::Outcome::Rejected { reason }) => return Err(reason),
            Ok(_) => {}
            Err(e) => return Err(e.to_string()),
        }
        // Anything random, dice or a shuffle, would tell what is to come.
        if copy.world.rng != self.world.rng {
            return Err(format!(
                "{} is left to chance, so it is not worked out ahead",
                def.label
            ));
        }
        let sight = crate::explain::InWorld {
            game: self.reading(),
            viewer,
        };
        let read = |game: &Game<crate::storage::MemoryStorage>, e: &Expr| {
            let eval = game.eval();
            let (out, reads) = eval.watching(|| eval.eval(e, scope));
            use crate::explain::Sight;
            if reads
                .iter()
                .any(|r| !sight.sees_value(r.entity, &r.attribute))
            {
                return None;
            }
            Some(out.map_or_else(
                |_| crate::sheet::NO_VALUE.to_string(),
                |v| crate::view::format_value(&eval, &v),
            ))
        };
        let eval = self.eval();
        let mut out = Vec::new();
        for row in rows {
            let (Some(after), Some(before)) = (read(&copy, row), {
                let (got, reads) = eval.watching(|| eval.eval(row, scope));
                use crate::explain::Sight;
                if reads
                    .iter()
                    .any(|r| !sight.sees_value(r.entity, &r.attribute))
                {
                    None
                } else {
                    Some(got.map_or_else(
                        |_| crate::sheet::NO_VALUE.to_string(),
                        |v| crate::view::format_value(&eval, &v),
                    ))
                }
            }) else {
                continue;
            };
            out.push(PreviewRow {
                label: row_label(self, row, scope),
                before,
                after,
            });
        }
        Ok(out)
    }
}

/// What a row of a preview is called: the label of the one attribute it
/// reads, or the expression as written.
fn row_label<S: Storage>(game: &Game<S>, e: &Expr, scope: &Scope) -> String {
    if let charming_rpg_dsl::expr::ExprKind::GetAttr(inner, attr) = &e.kind
        && let Ok(Value::Entity(id)) = game.eval().eval(inner, scope)
        && let Some(entity) = game.world.entity(id)
    {
        return crate::explain::label_of(&game.game, &entity.entity_type, attr);
    }
    crate::explain::formula_text(&game.game, e).unwrap_or_default()
}
