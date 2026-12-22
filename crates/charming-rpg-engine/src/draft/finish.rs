//! Finishing a draft, and the levels gained after (see Advancement in docs/engine/characters.md).

use super::*;

/// A finished character, or every problem which stops it, joined.
pub fn finish(game: &GameDefinition, draft: &Draft) -> Result<Finished> {
    Replayed::new(game, draft)?.finish()
}

/// A draft replayed once, to be asked what its steps write, what `finish`
/// reads, and what it finishes as: an edit asks all of them of one draft.
pub struct Replayed<'g, 'd> {
    game: &'g GameDefinition,
    draft: &'d Draft,
    worked: Worked<'g>,
}

impl<'g, 'd> Replayed<'g, 'd> {
    pub fn new(game: &'g GameDefinition, draft: &'d Draft) -> Result<Self> {
        Ok(Replayed {
            game,
            draft,
            worked: work(game, draft)?,
        })
    }

    /// As `finish`.
    pub fn finish(&self) -> Result<Finished> {
        let (game, draft, w) = (self.game, self.draft, &self.worked);
        let mut problems: Vec<String> = w.problems(draft)?.into_iter().map(|p| p.text).collect();
        problems.extend(fit::level_problem(game, draft));
        let (last, later) = levelled(game, draft, w)?;
        problems.extend(later);
        if !problems.is_empty() {
            return Err(DraftError::Refused(problems.join("; ")));
        }
        let finished = last.as_ref().unwrap_or(w).finished()?;
        Ok(w.with_portrait(draft, finished))
    }

    /// As `finish_unchecked`.
    pub fn finish_unchecked(&self) -> Result<Finished> {
        let w = &self.worked;
        let (last, _) = levelled(self.game, self.draft, w)?;
        let finished = last.as_ref().unwrap_or(w).finished()?;
        Ok(w.with_portrait(self.draft, finished))
    }

    /// As `step_writes`.
    pub fn step_writes(&self) -> Vec<(String, Vec<String>)> {
        let w = &self.worked;
        w.live.iter().map(|s| (s.id.clone(), w.writes(s))).collect()
    }

    /// As `finish_reads`.
    pub fn finish_reads(&self) -> BTreeMap<String, Vec<String>> {
        let w = &self.worked;
        let mut out = BTreeMap::new();
        for (name, e) in &w.process.finish {
            let mut reads = Vec::new();
            self_names(e, &mut reads);
            out.insert(name.clone(), w.underneath(&reads));
        }
        out
    }
}

/// A character's draft worked out with the levels gained after it, each
/// replayed in order, with what is wrong with each now: what a change
/// before it broke, such as a choice which needed a score (see Advancement in docs/engine/characters.md).
pub(super) fn levelled<'g>(
    game: &'g GameDefinition,
    draft: &Draft,
    worked: &Worked<'g>,
) -> Result<(Option<Worked<'g>>, Vec<String>)> {
    // The levels before them: none after creation, and those in the base
    // and this one after a level
    let before = draft.base.as_ref().map_or(0, |b| b.levels.len() + 1);
    let mut problems = Vec::new();
    // The last level's, once there is one
    let mut last: Option<Worked<'g>> = None;
    for (i, level) in draft.levels.iter().enumerate() {
        let (world, prior) = last.as_ref().unwrap_or(worked).settle()?;
        let w = work_on(
            game,
            advancement(game)?,
            world,
            worked.hero,
            prior,
            &level.choices,
            &level.rolls,
        )?;
        let which = ordinal(before + i + 1);
        for Problem { step, text, .. } in w.problems(&draft.kept_level(level))? {
            let label = w.step(&step).map_or(step.clone(), |s| s.label.clone());
            problems.push(format!("The {which} level gained, {label}: {text}"));
        }
        last = Some(w);
    }
    Ok((last, problems))
}

/// The character a draft makes, problems and all: what a character's stored
/// choices make under a newer version of its game system, which they may no
/// longer fully satisfy (see How an edit is worked out in docs/engine/characters.md).
pub fn finish_unchecked(game: &GameDefinition, draft: &Draft) -> Result<Finished> {
    Replayed::new(game, draft)?.finish_unchecked()
}

impl Worked<'_> {
    /// What `finish` sets, as the draft is now.
    pub(super) fn finish_set(&self) -> Result<BTreeMap<String, Value>> {
        let w = self;
        // A level sets nothing until its class is chosen, as its later
        // steps apply only then: `finish` reads `this.class`
        if w.process.advances && !w.process.classless() && w.class.is_none() {
            return Ok(BTreeMap::new());
        }
        let spent = w.spent()?;
        let mut left = BTreeMap::new();
        for b in &w.process.budgets {
            left.insert(b.id.clone(), Value::Number(w.budget_left(b, &spent)?.1));
        }
        let this = BTreeMap::from([("left".to_string(), Value::Object(left))]);
        let scope = w.with_this(this);
        let mut values = BTreeMap::new();
        for (name, e) in &w.process.finish {
            let v = w.eval().eval(e, &scope).map_err(|e| broken(e.message))?;
            values.insert(name.clone(), v);
        }
        Ok(values)
    }

    /// Readies what the steps learnt as a seat will: in order, as far as
    /// each kind's `limit` allows, read on the character as finishing leaves
    /// it, or as it is, while it cannot be finished yet (see Abilities chosen as a character is made in docs/engine/characters.md).
    /// While a step with `ready` has still to choose for a kind, only what
    /// is readied first is ready: those learnt ready, those ready before,
    /// and those chosen so far.
    pub(super) fn ready_as_seated(&mut self, finishing: bool) {
        let limited = |k: &crate::world::Known| {
            self.world
                .entity(k.id)
                .and_then(|e| self.game.ability_of(&e.entity_type))
                .is_some_and(|a| a.ready.as_ref().is_some_and(|r| r.limit.is_some()))
        };
        if !self
            .world
            .abilities
            .iter()
            .any(|k| !k.granted && limited(k))
        {
            return;
        }
        let mut finished = self.world.clone();
        if finishing && let Ok(values) = self.finish_set() {
            for (name, value) in values {
                set(&mut finished, self.hero, &name, value);
            }
        }
        let chosen: Vec<EntityId> = self
            .readied
            .iter()
            .filter_map(|(_, d)| self.has_learnt(d))
            .chain(self.ready_learnt.iter().copied())
            .chain(self.prior_ready.iter().copied())
            .collect();
        let mut readied: BTreeMap<String, u64> = BTreeMap::new();
        let mut ready = Vec::new();
        for id in &self.seat_order() {
            let Some(kind) = self.world.entity(*id).map(|e| e.entity_type.clone()) else {
                continue;
            };
            if self.unchosen_ready.contains(&kind) && !chosen.contains(id) {
                ready.push((*id, false));
                continue;
            }
            let limit = self
                .game
                .ability_of(&kind)
                .and_then(|a| a.ready.as_ref())
                .and_then(|r| r.limit.as_ref())
                .map(|limit| {
                    let scope = Scope::new().with("holder", Value::Entity(self.hero));
                    let at =
                        |world: &World| eval_number(&Eval::new(self.game, world), limit, &scope);
                    at(&finished).or_else(|_| at(&self.world)).ok()
                });
            let so_far = readied.entry(kind).or_insert(0);
            let fits = match limit {
                // No limit, or none to be worked out yet
                None | Some(None) => true,
                Some(Some(n)) => Decimal::from_int(i64::try_from(*so_far).unwrap_or(i64::MAX))
                    .is_some_and(|have| have < n),
            };
            if fits {
                *so_far += 1;
            }
            ready.push((*id, fits));
        }
        for (id, fits) in ready {
            if let Some(k) = self.world.abilities.iter_mut().find(|k| k.id == id) {
                k.ready = fits;
            }
        }
    }
}

impl Worked<'_> {
    pub(super) fn finished(&self) -> Result<Finished> {
        let w = self;
        let values = w.finish_set()?;
        let entity = w
            .world
            .entity(w.hero)
            .ok_or_else(|| broken("the character has gone"))?;
        let mut attributes = entity.stored.clone();
        attributes.extend(values);
        let mut items: Vec<HeldItem> = w
            .world
            .contents(w.hero)
            .filter_map(|e| {
                Some(HeldItem {
                    definition: e.definition.clone()?,
                    holder: e.location.as_ref()?.holder()?.to_string(),
                    ..HeldItem::default()
                })
            })
            .collect();
        // Companions, which go with it and are held nowhere (see Companions
        // in docs/engine/characters.md), in the order they were made
        let mut left_behind = Vec::new();
        items.extend(
            w.world
                .things()
                .filter(|e| e.definition.is_some() && w.game.is_companion(&e.entity_type))
                .filter(|e| crate::commanders::commander_of(w.game, &w.world, e.id) == Some(w.hero))
                .filter_map(|e| HeldItem::companion(w.game, &w.world, w.hero, e, &mut left_behind)),
        );
        // Abilities, held by their kind, in the order a seat readies them.
        for id in &w.seat_order() {
            let Some(known) = w.world.ability(*id) else {
                continue;
            };
            items.extend(
                HeldItem::ability(w.game, &w.world, w.hero, known).map(|item| HeldItem {
                    ready: Some(known.ready),
                    ..item
                }),
            );
        }
        Ok(Finished {
            name: w.eval().name_or_error(w.hero),
            entity_type: w.process.creates.clone(),
            attributes,
            items,
            portrait: None,
        })
    }

    /// The character with the picture its `picture` step chose, if that
    /// step is in the draft now. One of the game system's own is kept only
    /// if the step still offers it, as the choices before it may have
    /// changed what it shows of.
    fn with_portrait(&self, draft: &Draft, mut finished: Finished) -> Finished {
        finished.portrait = self
            .live
            .iter()
            .filter(|s| matches!(s.kind, StepKind::Picture))
            .find_map(|s| match draft.choices.get(&s.id) {
                Some(Choice::Picture(id)) if id.starts_with(ART_PREFIX) => self
                    .picture_offers(s)
                    .ok()?
                    .iter()
                    .any(|o| &o.id == id)
                    .then(|| id.clone()),
                Some(Choice::Picture(id)) => Some(id.clone()),
                _ => None,
            });
        finished
    }
}

/// What a definition is called, as a draft's options show it.
pub fn definition_name(game: &GameDefinition, definition: &str) -> String {
    let mut world = World::empty(0);
    match add_definition(game, &mut world, definition) {
        Ok(id) => Eval::new(game, &world).name_or_error(id),
        Err(_) => definition.to_string(),
    }
}

/// What each step of a draft writes, as it applies now: by step id, the
/// attributes, and the slots and containers its choices go in.
pub(crate) fn step_writes(
    game: &GameDefinition,
    draft: &Draft,
) -> Result<Vec<(String, Vec<String>)>> {
    Ok(Replayed::new(game, draft)?.step_writes())
}

/// What each value `finish` sets reads of the character's stored values,
/// through what is derived, so a change to it can say what caused it.
pub(crate) fn finish_reads(
    game: &GameDefinition,
    draft: &Draft,
) -> Result<BTreeMap<String, Vec<String>>> {
    Ok(Replayed::new(game, draft)?.finish_reads())
}
