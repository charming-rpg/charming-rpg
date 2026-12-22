//! The sheet beside the steps, and Explain for a draft (see The sheet in character creation
//! in docs/engine/sheets.md).

use super::*;

/// What a draft's player may see of it: all of their own character, but
/// what a value's `visible` hides from them (see Explain in docs/engine/explain.md).
struct DraftSight<'a> {
    game: &'a GameDefinition,
    world: &'a World,
    hero: EntityId,
}

impl<'a> DraftSight<'a> {
    fn of(w: &'a Worked<'a>) -> Self {
        DraftSight {
            game: w.game,
            world: &w.world,
            hero: w.hero,
        }
    }
}

impl crate::explain::Sight for DraftSight<'_> {
    fn sees_entity(&self, _: EntityId) -> bool {
        true
    }

    fn sees_value(&self, id: EntityId, attr: &str) -> bool {
        let game = self.game;
        let Some(entity) = self.world.entity(id) else {
            return false;
        };
        let ty = &entity.entity_type;
        let visible = match (game.attribute(ty, attr), game.derived(ty, attr)) {
            (Some(a), _) => a.visible.as_ref(),
            (_, Some(d)) => d.visible.as_ref(),
            _ => None,
        };
        let viewer = Scope::of_self(Some(id)).with("viewer", Value::Entity(self.hero));
        visible.is_none_or(|e| {
            Eval::new(game, self.world)
                .condition(e, &viewer)
                .unwrap_or(false)
        })
    }

    fn sees_status(&self, _: EntityId) -> bool {
        true
    }

    fn gm(&self) -> bool {
        false
    }

    fn writes(&self, _: EntityId) -> bool {
        true
    }
}

/// How a value on a draft's sheet was worked out (see Explaining a draft in
/// docs/engine/explain.md). A stored value says which step set it. It is the same in the
/// browser's module as on the server, so it gives no formula, which the
/// module's rules do not carry the source of.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft explain", skip_all)
)]
pub fn explain(
    game: &GameDefinition,
    draft: &Draft,
    attribute: &str,
) -> Result<crate::explain::Explanation> {
    // A value of the sheet beside the steps, by its path, e.g.
    // `character/abilities/INT/stat` (see The sheet in character creation in docs/engine/sheets.md).
    if attribute.contains('/') {
        return explain_cell(game, draft, attribute);
    }
    let w = work(game, draft)?;
    let hero = w.hero;
    let ty = &w
        .world
        .entity(hero)
        .ok_or_else(|| broken("the draft has no character"))?
        .entity_type;
    let sight = DraftSight::of(&w);
    use crate::explain::Sight;
    if !crate::explain::explains(game, ty, attribute) || !sight.sees_value(hero, attribute) {
        return Err(DraftError::Refused(format!(
            "there is no `{attribute}` on this character to explain"
        )));
    }
    let eval = w.eval();
    let worked = eval
        .worked_out(hero, attribute)
        .map_err(|e| broken(e.message))?;
    let latest = w.live.iter().rev().find_map(|step| {
        let (sets, how) = match &step.kind {
            StepKind::Text { attribute: a, .. } => (a == attribute, "written at"),
            StepKind::Assign(a) => (
                a.options.iter().any(|o| o.attribute == attribute),
                "chosen at",
            ),
            StepKind::Roll(r) => (
                r.on.is_none()
                    && (r.attribute == attribute || r.also.iter().any(|a| a == attribute))
                    && draft.rolls.contains_key(&step.id),
                "rolled at",
            ),
            StepKind::Choose(_) | StepKind::Picture => (false, ""),
        };
        sets.then(|| crate::explain::Change {
            entry: 0,
            from: None,
            to: format_value(&eval, &worked.base),
            time: 0,
            cause: format!("{how} {}", step.label),
        })
    });
    let mut e = crate::explain::explanation(&eval, &sight, hero, attribute, &worked, latest);
    if let crate::explain::Explained::Derived { formula, .. } = &mut e.start {
        *formula = None;
    }
    Ok(e)
}

// ----- The sheet beside the steps (see The sheet in character creation in docs/engine/sheets.md)

/// A page of the sheet a choice process names, for a draft, with what only
/// a draft shows: `drafting` is true, `draft.left` holds what is left of
/// each budget, each group says which steps fill it, and a value still to
/// choose says which step gives it. With `finished`, it is the character as
/// finishing would leave it, each value finishing changes marked with what
/// it was.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft sheet", skip_all)
)]
pub fn sheet(
    game: &GameDefinition,
    draft: &Draft,
    page: Option<&str>,
    finished: bool,
) -> Result<crate::sheet::SheetModel> {
    let w = work(game, draft)?;
    let now = w.sheet_model(draft, page)?;
    if !finished {
        return Ok(now);
    }
    // The page as it is is made, so the same worked draft can be finished,
    // with the levels gained after it, as finishing makes the character:
    // one made at a higher level, or opened again with its levels. The
    // module never asks for a finished sheet, which the server gives
    // Review, so the levels are left out of it (see Module budget in docs/page/module.md)
    let mut done = w;
    #[cfg_attr(target_arch = "wasm32", allow(unused_mut))]
    let mut reasons = done.finish_values()?;
    #[cfg(not(target_arch = "wasm32"))]
    if let (Some(mut last), _) = levelled(game, draft, &done)? {
        reasons.extend(last.finish_values()?);
        done.world = last.world;
    }
    let mut after = done.sheet_model(draft, page)?;
    // What a level was before is the character it advances, not the draft
    // with this level's choices already in it: an Expertise chosen doubles
    // the old proficiency in `now`, so "+5" read "+8 → +10". An edit has no
    // base, and is compared with its draft as it is
    if draft.base.is_some() {
        let mut bare = draft.clone();
        bare.choices.clear();
        bare.rolls.clear();
        bare.levels.clear();
        let old = work(game, &bare)?.sheet_model(&bare, page)?;
        mark_was(&mut after, &old);
    } else {
        mark_was(&mut after, &now);
    }
    // Each value finishing changes says why: what the finish read of the
    // things chosen, e.g. "set when you finish, from Hill dwarf".
    for cell in crate::sheet::cells_mut(&mut after) {
        if cell.was.is_none() {
            continue;
        }
        let reads = done.underneath(&cell.reads);
        let mut from: Vec<String> = Vec::new();
        for (attribute, names) in &reasons {
            if reads.contains(attribute) {
                for n in names {
                    if !from.contains(n) {
                        from.push(n.clone());
                    }
                }
            }
        }
        cell.because = Some(if from.is_empty() {
            "set when you finish".into()
        } else {
            format!("set when you finish, from {}", from.join(" and "))
        });
    }
    Ok(after)
}

/// The sheet as a choice would leave it, each value it changes marked with
/// what it was. Nothing is changed.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft preview", skip_all)
)]
pub fn preview_sheet(
    game: &GameDefinition,
    draft: &Draft,
    step: &str,
    request: &Request,
    page: Option<&str>,
) -> Result<crate::sheet::SheetModel> {
    preview_sheets(game, draft, step, request, &[page])?
        .pop()
        .ok_or_else(|| DraftError::Refused("no page of the sheet was asked for".into()))
}

/// The pages of the sheet as a choice would leave them, as `preview_sheet`
/// gives each, with the draft and the choice worked out once for them all:
/// the page previews the other pages of the sheet, where a choice changes
/// nothing on the one in view, and working the draft out is the cost.
pub fn preview_sheets(
    game: &GameDefinition,
    draft: &Draft,
    step: &str,
    request: &Request,
    pages: &[Option<&str>],
) -> Result<Vec<crate::sheet::SheetModel>> {
    // The options made once for both
    let _kept = keep_stand_ins(game);
    let w = work(game, draft)?;
    let mut trial = draft.clone();
    apply_unchecked(&w, &mut trial, step, request)?;
    let tried = work(game, &trial)?;
    // The choice is worked out again from the start, so what it adds or
    // takes away moves the numbers of everything made after it: each thing
    // is named as the one alike it, so it is compared with that one
    let segments = alike(&w.world, &tried.world);
    pages
        .iter()
        .map(|page| {
            let before = w.sheet_model(draft, *page)?;
            let mut after = tried.sheet_model_named(&trial, *page, segments.clone())?;
            mark_was(&mut after, &before);
            Ok(after)
        })
        .collect()
}

/// What a thing is, to find the one alike it in another world: its
/// definition, or its key or type.
fn kind_of(world: &World, id: EntityId) -> String {
    world
        .entity(id)
        .map(|e| {
            e.definition
                .clone()
                .or_else(|| e.key.clone())
                .unwrap_or_else(|| e.entity_type.clone())
        })
        .unwrap_or_default()
}

/// What a thing is and where: its kind, the slot or container it is in,
/// and the same of what holds it.
fn kind_and_place(world: &World, id: EntityId) -> String {
    let mut out = String::new();
    let mut at = Some(id);
    // Bounded, as a place cannot hold itself
    for _ in 0..=world.entities.len() {
        let Some(e) = at.and_then(|i| world.entity(i)) else {
            break;
        };
        let (holder, parent) = match &e.location {
            Some(Location::Held { parent, holder }) => {
                (holder.as_deref().unwrap_or(""), Some(*parent))
            }
            Some(Location::On { target }) => ("on", Some(*target)),
            Some(Location::Map { .. }) | None => ("", None),
        };
        out.push_str(&format!("{}@{holder}/", kind_of(world, e.id)));
        at = parent;
    }
    out
}

/// Each entity of `after` named in a path as the one alike it in `before`:
/// of the same kind in the same place, else of the same kind, as a thing a
/// choice moves; the first of each as the first, and so on, both in order
/// of number. One with none alike is `new<id>`, so is never taken for one
/// which was there (see The sheet in character creation in docs/engine/sheets.md).
fn alike(before: &World, after: &World) -> BTreeMap<EntityId, String> {
    use std::collections::VecDeque;
    let mut named = BTreeMap::new();
    let mut paired = BTreeSet::new();
    let passes: [fn(&World, EntityId) -> String; 2] = [kind_and_place, kind_of];
    for what in passes {
        let mut was: BTreeMap<String, VecDeque<EntityId>> = BTreeMap::new();
        for e in before.entities.iter().filter(|e| !paired.contains(&e.id)) {
            was.entry(what(before, e.id)).or_default().push_back(e.id);
        }
        for e in after.entities.iter() {
            if named.contains_key(&e.id) {
                continue;
            }
            if let Some(id) = was
                .get_mut(&what(after, e.id))
                .and_then(VecDeque::pop_front)
            {
                paired.insert(id);
                named.insert(e.id, format!("e{}", id.0));
            }
        }
    }
    for e in after.entities.iter() {
        named
            .entry(e.id)
            .or_insert_with(|| format!("new{}", e.id.0));
    }
    named
}

/// A finished character's sheet, read only, as a library holds it (see
/// The sheet in character creation in docs/engine/sheets.md).
pub fn finished_sheet(
    game: &GameDefinition,
    character: &Finished,
    page: Option<&str>,
) -> Result<crate::sheet::SheetModel> {
    let (w, def) = finished_world(game, character)?;
    let eval = w.eval();
    let sight = DraftSight::of(&w);
    let scope = crate::sheet::base_scope(w.hero, Some(w.hero), None);
    let mut model =
        crate::sheet::Builder::new(&eval, &sight, None, crate::sheet::Viewing::Player, def)
            .build(def, page, w.hero, &scope)
            .map_err(broken)?;
    model.subject = w.hero;
    Ok(model)
}

/// A finished character's one line, as its sheet's `summary` says, for a
/// library to show beside its name: `None` if the sheet has none.
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft summary", skip_all)
)]
pub fn finished_summary(game: &GameDefinition, character: &Finished) -> Result<Option<String>> {
    let (w, def) = finished_world(game, character)?;
    if def.summary.is_none() {
        return Ok(None);
    }
    let eval = w.eval();
    let sight = DraftSight::of(&w);
    let scope = crate::sheet::base_scope(w.hero, Some(w.hero), None);
    Ok(
        crate::sheet::Builder::new(&eval, &sight, None, crate::sheet::Viewing::Player, def)
            .summary(def, &scope),
    )
}

/// A finished character in a world of its own, to show, and the sheet it
/// is shown on.
fn finished_world<'g>(
    game: &'g GameDefinition,
    character: &Finished,
) -> Result<(Worked<'g>, &'g SheetDef)> {
    let process = process(game)?;
    let def = game.process_sheet(process).ok_or_else(|| {
        broken(format!(
            "{} shows its characters in a view",
            game.system.name
        ))
    })?;
    let mut world = World::empty(0);
    let hero_def = entity_def("character".into(), &character.entity_type, None);
    add_entities(game, &mut world, std::iter::once(&hero_def), 1).map_err(broken)?;
    let hero = EntityId(1);
    set_name(&mut world, hero, &character.name);
    for (name, value) in &character.attributes {
        if game.attribute(&character.entity_type, name).is_some() {
            set(&mut world, hero, name, value.clone());
        }
    }
    // Items first, so an ability's source is there to be its source.
    for item in character.items.iter().filter(|i| !is_ability(game, i)) {
        let id = add_definition(game, &mut world, &item.definition)?;
        if let Some(e) = world.entity_mut(id) {
            e.location = Some(Location::Held {
                parent: hero,
                holder: Some(item.holder.clone()),
            });
        }
        grant(game, &mut world)?;
    }
    let mut learnt = Vec::new();
    for item in character.items.iter().filter(|i| is_ability(game, i)) {
        let source = item.source_in(&world, hero);
        let id = learn(game, &mut world, hero, &item.definition, source)?;
        if let Some(k) = world.abilities.iter_mut().find(|k| k.id == id) {
            k.used = item.used;
            if source.is_none()
                && let Some(name) = &item.from_name
            {
                k.source_name.clone_from(name);
            }
        }
        learnt.push((String::new(), id));
    }
    let mut w = Worked {
        game,
        process,
        world,
        hero,
        live: Vec::new(),
        learnt,
        readied: Vec::new(),
        ready_learnt: Vec::new(),
        placed: Vec::new(),
        settled: None,
        class: None,
        prior: Vec::new(),
        prior_ready: Vec::new(),
        unchosen_ready: BTreeSet::new(),
        defaulted: BTreeMap::new(),
        taken_off: BTreeMap::new(),
        forgetting: BTreeMap::new(),
    };
    // Its values are finished already.
    w.ready_as_seated(false);
    Ok((w, def))
}

/// Marks each cell whose text differs from the same cell, by path, before.
fn mark_was(after: &mut crate::sheet::SheetModel, before: &crate::sheet::SheetModel) {
    let mut before = before.clone();
    let was: BTreeMap<String, String> = crate::sheet::cells_mut(&mut before)
        .into_iter()
        .map(|c| (c.path.clone(), c.text.clone()))
        .collect();
    for cell in crate::sheet::cells_mut(after) {
        if let Some(old) = was.get(&cell.path)
            && *old != cell.text
        {
            cell.was = Some(old.clone());
        }
    }
}

impl Worked<'_> {
    /// What each step writes: attributes, and the slot or container a
    /// choice goes in.
    pub(super) fn writes(&self, step: &StepDef) -> Vec<String> {
        match &step.kind {
            StepKind::Text { attribute, .. } => vec![attribute.clone()],
            // Only the options it offers: one it does not is never given,
            // so would wait for ever (A sixth play, 3, in
            // the play-test reviews of a fifth edition game)
            StepKind::Assign(a) => a
                .options
                .iter()
                .filter(|o| self.assign_offered(o).unwrap_or(true))
                .map(|o| o.attribute.clone())
                .collect(),
            // A finished character lists an ability as held by its own
            // kind, which may extend the step's (see Abilities chosen as a character is made in docs/engine/characters.md).
            // Readying changes only the order of what is learnt.
            StepKind::Choose(c) if c.readies_learnt() => Vec::new(),
            StepKind::Choose(c) if c.learns() || c.forgets() => self
                .game
                .entity_types
                .iter()
                .filter(|t| self.game.is_a(&t.name, &c.from))
                .map(|t| t.name.clone())
                .collect(),
            // A companion is held nowhere: a finished character lists it
            // with no holder
            StepKind::Choose(c) if c.makes_companions() => vec![String::new()],
            StepKind::Choose(c) => vec![c.to.clone()],
            // A companion's value is the companion's, not the character's
            StepKind::Roll(r) if r.on.is_some() => Vec::new(),
            StepKind::Roll(r) => std::iter::once(&r.attribute)
                .chain(&r.also)
                .cloned()
                .collect(),
            StepKind::Picture => Vec::new(),
        }
    }

    /// The attributes of the character these read, and what each derived
    /// one among them reads in turn, so a step is found for a value worked
    /// out from what it chose.
    pub(super) fn underneath(&self, reads: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut next: Vec<String> = reads.to_vec();
        let eval = self.eval();
        while let Some(attr) = next.pop() {
            if out.contains(&attr) || out.len() > 200 {
                continue;
            }
            out.push(attr.clone());
            match eval.worked_out(self.hero, &attr) {
                Ok(worked) => {
                    if let crate::eval::Start::Derived { reads, .. } = worked.start {
                        next.extend(
                            reads
                                .into_iter()
                                .filter(|r| r.entity == self.hero)
                                .map(|r| r.attribute),
                        );
                    }
                }
                // It cannot be worked out yet, e.g. from a score not given:
                // what its formula names of `self` is what it reads.
                Err(_) => {
                    if let Some(d) = self.game.derived(&self.process.creates, &attr) {
                        self_names(&d.value, &mut next);
                    }
                }
            }
        }
        out
    }

    /// Sets what finishing sets, as far as it can be worked out, for Review.
    /// Gives each attribute set, and the names of the things other than the
    /// character which what set it read, e.g. its race.
    fn finish_values(&mut self) -> Result<Vec<(String, Vec<String>)>> {
        let spent = self.spent()?;
        self.settled = Some(spent.clone());
        let mut left = BTreeMap::new();
        for b in &self.process.budgets {
            left.insert(b.id.clone(), Value::Number(self.budget_left(b, &spent)?.1));
        }
        let this = BTreeMap::from([("left".to_string(), Value::Object(left))]);
        let scope = self.with_this(this);
        let mut values = Vec::new();
        let mut reasons = Vec::new();
        for (name, e) in &self.process.finish {
            let eval = self.eval();
            let (out, reads) = eval.watching(|| eval.eval(e, &scope));
            if let Ok(v) = out {
                let mut from: Vec<String> = Vec::new();
                for r in reads.iter().filter(|r| r.entity != self.hero) {
                    let n = eval.name_or_error(r.entity);
                    if !from.contains(&n) {
                        from.push(n);
                    }
                }
                reasons.push((name.clone(), from));
                values.push((name.clone(), v));
            }
        }
        for (name, v) in values {
            set(&mut self.world, self.hero, &name, v);
        }
        // What a slot grants by a level, such as a subclass's features, is
        // given by the level `finish` sets, as `settle` does
        super::work::grant(self.game, &mut self.world)?;
        Ok(reasons)
    }

    /// What a draft's sheet reads: the character, as subject and viewer,
    /// `drafting`, what is left of each budget, as `draft.left`, and whether it
    /// is a level being gained, as `draft.advancing`.
    fn sheet_scope(&self) -> Result<Scope> {
        let spent = self.spent()?;
        let mut left = BTreeMap::new();
        for b in &self.process.budgets {
            left.insert(b.id.clone(), Value::Number(self.budget_left(b, &spent)?.1));
        }
        // `advancing`: a character gaining a level, not yet finished with it
        // (finishing has set the level it reaches), so its sheet can say
        // the level it is reaching (see Sheets in docs/dsl/sheets.md)
        let drafting = Value::Object(BTreeMap::from([
            ("left".to_string(), Value::Object(left)),
            (
                "advancing".to_string(),
                Value::Bool(self.process.advances && self.settled.is_none()),
            ),
        ]));
        Ok(crate::sheet::base_scope(
            self.hero,
            Some(self.hero),
            Some(drafting),
        ))
    }

    fn sheet_model(&self, draft: &Draft, page: Option<&str>) -> Result<crate::sheet::SheetModel> {
        self.sheet_model_named(draft, page, BTreeMap::new())
    }

    /// The sheet, with an entity named in its paths by `segments` in place
    /// of `e<id>`.
    fn sheet_model_named(
        &self,
        draft: &Draft,
        page: Option<&str>,
        segments: BTreeMap<EntityId, String>,
    ) -> Result<crate::sheet::SheetModel> {
        let def = self.game.process_sheet(self.process).ok_or_else(|| {
            broken(format!(
                "{} shows a character being made in a view, not a sheet",
                self.game.system.name
            ))
        })?;
        let allowed = &self.process.sheet_pages;
        let page = page.or(allowed.first().map(String::as_str));
        let eval = self.eval();
        let sight = DraftSight::of(self);
        let scope = self.sheet_scope()?;
        let mut builder =
            crate::sheet::Builder::new(&eval, &sight, None, crate::sheet::Viewing::Player, def);
        builder.keep_reads = Some(self.hero);
        builder.segments = segments;
        let mut model = builder
            .build(def, page, self.hero, &scope)
            .map_err(broken)?;
        if !allowed.is_empty() {
            model.pages.retain(|p| allowed.contains(&p.name));
        }
        // Not its key, before it has a name.
        let named = self
            .world
            .entity(self.hero)
            .is_some_and(|e| e.name.is_some());
        if !named {
            model.title = "Unnamed".into();
        }
        // What each step fills, and what is still to choose.
        // Each step, what it writes, and what of that is still to give: all
        // of it until it is chosen, and of values handed out, those not
        // given yet.
        let steps: Vec<(&StepDef, Vec<String>, Vec<String>)> = self
            .live
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let writes = self.writes(s);
                // A choice of none at all, gone past, is chosen.
                let passed = matches!(&s.kind, StepKind::Choose(c) if self.counts(c).is_ok_and(|(least, _)| least == 0))
                    && (draft.reached.iter().any(|r| r == "review")
                        || self.live[i + 1..]
                            .iter()
                            .any(|l| draft.reached.contains(&l.id)));
                let chosen = draft.choices.contains_key(&s.id)
                    || draft.rolls.contains_key(&s.id)
                    || self.defaulted.get(&s.id).is_some_and(|d| !d.is_empty())
                    || passed;
                let pending = match (&s.kind, draft.choices.get(&s.id)) {
                    (StepKind::Assign(_), Some(Choice::Values(given))) => writes
                        .iter()
                        .filter(|w| !matches!(given.get(*w), Some(Some(_))))
                        .cloned()
                        .collect(),
                    _ if chosen => Vec::new(),
                    _ => writes.clone(),
                };
                (*s, writes, pending)
            })
            .collect();
        for group in model.columns.iter_mut().flat_map(|c| &mut c.groups) {
            // Those whose values the group reads as they are come first,
            // the latest of a cell's first, as the more particular: Attacks
            // is filled by Weapon before Class, and before Race, though the
            // race's Dexterity is in it. Then those it works something out
            // from.
            let mut fills: Vec<String> = Vec::new();
            let mut behind: Vec<String> = Vec::new();
            for cell in crate::sheet::group_cells_mut(group) {
                let reads = self.underneath(&cell.reads);
                let mut direct: Vec<String> = Vec::new();
                for (step, writes, pending) in &steps {
                    if !reads.iter().any(|r| writes.contains(r)) {
                        continue;
                    }
                    let shown = cell.reads.iter().any(|r| writes.contains(r));
                    if shown {
                        direct.push(step.id.clone());
                    } else if !behind.contains(&step.id) {
                        behind.push(step.id.clone());
                    }
                    let waits = reads.iter().any(|r| pending.contains(r));
                    let missing = cell.text == crate::sheet::NO_VALUE || cell.error.is_some();
                    if waits && missing && cell.step.is_none() {
                        // What the step gives is to choose; what is worked
                        // out from it, such as a modifier, needs it.
                        cell.text = if shown {
                            "To choose".into()
                        } else {
                            format!("Needs {}", step.label)
                        };
                        cell.error = None;
                        cell.step = Some(step.id.clone());
                    }
                }
                for id in direct.into_iter().rev() {
                    if !fills.contains(&id) {
                        fills.push(id);
                    }
                }
            }
            for id in behind {
                if !fills.contains(&id) {
                    fills.push(id);
                }
            }
            // A step's own `group` says where it is, in place of finding it.
            for (step, _, _) in &steps {
                match step.group.as_deref() {
                    Some(g) if g == group.name => {
                        if !fills.contains(&step.id) {
                            fills.push(step.id.clone());
                        }
                    }
                    Some(_) => fills.retain(|f| *f != step.id),
                    None => {}
                }
            }
            group.steps = fills;
        }
        Ok(model)
    }
}

/// The attributes of `self` an expression names, e.g. `STR` in
/// `floor((self.STR - 10) / 2)`.
pub(super) fn self_names(e: &Expr, out: &mut Vec<String>) {
    e.walk(&mut |x| {
        if let ExprKind::GetAttr(inner, name) = &x.kind
            && matches!(&inner.kind, ExprKind::Var(v) if v == "self")
        {
            out.push(name.clone());
        }
    });
}

/// A value of a draft's sheet explained by its path: by its own formula, or
/// as the one attribute it shows.
fn explain_cell(
    game: &GameDefinition,
    draft: &Draft,
    path: &str,
) -> Result<crate::explain::Explanation> {
    let w = work(game, draft)?;
    let none = || DraftError::Refused(format!("the sheet has no value at `{path}` to explain"));
    let def = game.process_sheet(w.process).ok_or_else(none)?;
    let eval = w.eval();
    let sight = DraftSight::of(&w);
    let scope = w.sheet_scope()?;
    match crate::sheet::Builder::new(&eval, &sight, None, crate::sheet::Viewing::Player, def)
        .explain(def, path, w.hero, &scope)
    {
        Some(crate::sheet::CellExplained::Cell(e)) => Ok(*e),
        Some(crate::sheet::CellExplained::Attribute(id, attr)) if id == w.hero => {
            explain(game, draft, &attr)
        }
        _ => Err(none()),
    }
}

// ----- An option drawn by its type's card (see An option drawn by its game's card in ENGINE.md)

impl Worked<'_> {
    /// The `card` form of each option which has one, in the place
    /// `"option"`, drawn of its definition, which is read as an entity made
    /// from it (see Forms in docs/dsl/sheets.md). An option whose type has no sheet with
    /// a `card` is left as it is, and drawn from its short help.
    ///
    /// Only the page's options are drawn, so a step of 300 spells makes a
    /// page's cards, in one world with one entity made from each, and one
    /// reading of it.
    pub(super) fn option_cards(&self, options: &mut [OptionView]) -> Result<()> {
        let drawn: Vec<(usize, &charming_rpg_dsl::model::DefinitionDef, &SheetDef)> = options
            .iter()
            .enumerate()
            .filter_map(|(i, o)| {
                let d = self.game.definition(&o.id)?;
                let sheet = self.game.sheet_of(&d.entity_type)?;
                sheet.form(charming_rpg_dsl::model::FormKind::Card)?;
                Some((i, d, sheet))
            })
            .collect();
        if drawn.is_empty() {
            return Ok(());
        }
        let mut world = self.world.clone();
        let ids = add_definitions(self.game, &mut world, drawn.iter().map(|(_, d, _)| *d))?;
        let specimens = drawn
            .iter()
            .zip(&ids)
            .map(|((_, d, _), id)| (d.name.clone(), *id))
            .collect();
        let eval = Eval::new(self.game, &world).with_specimens(specimens);
        let sight = DraftSight {
            game: self.game,
            world: &world,
            hero: self.hero,
        };
        let place = crate::sheet::Place::at(charming_rpg_dsl::model::PlaceName::Option);
        for ((i, d, sheet), id) in drawn.into_iter().zip(ids) {
            let scope = crate::sheet::base_scope(id, Some(self.hero), None);
            options[i].card = Some(Box::new(
                crate::sheet::Builder::new(
                    &eval,
                    &sight,
                    None,
                    crate::sheet::Viewing::Player,
                    sheet,
                )
                .definition_form(sheet, place.clone(), &d.name, id, &scope),
            ));
        }
        Ok(())
    }
}

// ----- A definition's preview, for the editor (see The editor in MVP44.md)

/// What a designer sees of a definition being made: everything, as its GM.
struct DesignerSight;

impl crate::explain::Sight for DesignerSight {
    fn sees_entity(&self, _: EntityId) -> bool {
        true
    }

    fn sees_value(&self, _: EntityId, _: &str) -> bool {
        true
    }

    fn sees_status(&self, _: EntityId) -> bool {
        true
    }

    fn gm(&self) -> bool {
        true
    }

    fn writes(&self, _: EntityId) -> bool {
        false
    }
}

/// An entity made from a definition, alone in an empty world, with what it
/// grants: a definition as it would be in play, before anything is done.
fn made_alone(game: &GameDefinition, definition: &str) -> Result<(World, EntityId)> {
    let mut world = World::empty(0);
    let id = add_definition(game, &mut world, definition)?;
    grant(game, &mut world)?;
    Ok((world, id))
}

/// A definition as its sheet's card shows it, every derived value worked
/// out, for the editor's preview beside its form. A value which cannot be
/// worked out says why, as a GM is told.
pub fn definition_card(
    game: &GameDefinition,
    definition: &str,
    sheet: &str,
) -> Result<crate::sheet::FormModel> {
    let def = game
        .sheet(sheet)
        .ok_or_else(|| DraftError::Refused(format!("there is no sheet `{sheet}`")))?;
    let (world, id) = made_alone(game, definition)?;
    let eval = Eval::new(game, &world);
    let scope = crate::sheet::base_scope(id, Some(id), None);
    let place = crate::sheet::Place::at(charming_rpg_dsl::model::PlaceName::Hover);
    Ok(
        crate::sheet::Builder::new(&eval, &DesignerSight, None, crate::sheet::Viewing::Gm, def)
            .form(def, place, id, &scope),
    )
}

/// A definition as its type's `card` form for the place `"option"` draws it,
/// for a GM's picker of definitions (Give an item, Add to the world, an
/// ending's rewards): made alone in an empty world, with what it grants,
/// and read as the GM does, as the character maker draws an option. `None`
/// where its type has no sheet with a `card`, which a client draws as
/// before (see An option drawn by its game's card in ENGINE.md).
pub fn option_card(
    game: &GameDefinition,
    definition: &str,
) -> Result<Option<crate::sheet::FormModel>> {
    let Some(d) = game.definition(definition) else {
        return Err(DraftError::Refused(format!(
            "there is no definition `{definition}`"
        )));
    };
    let Some(sheet) = game.sheet_of(&d.entity_type) else {
        return Ok(None);
    };
    if sheet
        .form(charming_rpg_dsl::model::FormKind::Card)
        .is_none()
    {
        return Ok(None);
    }
    let (world, id) = made_alone(game, definition)?;
    let specimens = std::iter::once((definition.to_string(), id)).collect();
    let eval = Eval::new(game, &world).with_specimens(specimens);
    let scope = crate::sheet::base_scope(id, Some(id), None);
    let place = crate::sheet::Place::at(charming_rpg_dsl::model::PlaceName::Option);
    Ok(Some(
        crate::sheet::Builder::new(
            &eval,
            &DesignerSight,
            None,
            crate::sheet::Viewing::Gm,
            sheet,
        )
        .definition_form(sheet, place, definition, id, &scope),
    ))
}

/// One of a kind on its sheet, a page of it, every value worked out, for
/// the editor's preview to show it whole, as a stat block: made alone in an
/// empty world, as its card is (see The editor in MVP44.md).
pub fn definition_sheet(
    game: &GameDefinition,
    definition: &str,
    sheet: &str,
    page: Option<&str>,
) -> Result<crate::sheet::SheetModel> {
    let def = game
        .sheet(sheet)
        .ok_or_else(|| DraftError::Refused(format!("there is no sheet `{sheet}`")))?;
    let (world, id) = made_alone(game, definition)?;
    let eval = Eval::new(game, &world);
    let scope = crate::sheet::base_scope(id, Some(id), None);
    crate::sheet::Builder::new(&eval, &DesignerSight, None, crate::sheet::Viewing::Gm, def)
        .build(def, page, id, &scope)
        .map_err(DraftError::Refused)
}

/// How a value of a definition's preview was worked out (see Explain in
/// docs/engine/explain.md).
pub fn explain_definition(
    game: &GameDefinition,
    definition: &str,
    attribute: &str,
) -> Result<crate::explain::Explanation> {
    let (world, id) = made_alone(game, definition)?;
    let ty = &world
        .entity(id)
        .ok_or_else(|| broken("the definition made nothing"))?
        .entity_type;
    if !crate::explain::explains(game, ty, attribute) {
        return Err(DraftError::Refused(format!(
            "there is no `{attribute}` on `{definition}` to explain"
        )));
    }
    let eval = Eval::new(game, &world);
    let worked = eval
        .worked_out(id, attribute)
        .map_err(|e| broken(e.message))?;
    Ok(crate::explain::explanation(
        &eval,
        &DesignerSight,
        id,
        attribute,
        &worked,
        None,
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use charming_rpg_dsl::expr::template_from_text;

    use super::self_names;

    #[test]
    fn self_names_are_found_in_a_template() {
        let e = template_from_text("${self.FIRST} ${floor(self.AGE / 2)}", None).unwrap();
        let mut out = Vec::new();
        self_names(&e, &mut out);
        assert_eq!(out, ["FIRST", "AGE"]);
    }
}
