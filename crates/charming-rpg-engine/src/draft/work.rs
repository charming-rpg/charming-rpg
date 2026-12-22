//! Replaying a draft: the world of the character as far as each step, and what
//! a step offers and asks for.

use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::Arc;

use super::*;
use crate::world::Entities;

/// What a step's `this` holds besides the option: the class an advancement
/// has chosen, and how many abilities each `forget` step has taken away,
/// by step (see Choice processes in docs/dsl/choice-processes.md).
#[derive(Clone, Default)]
pub(super) struct Standing {
    pub(super) class: Option<EntityId>,
    pub(super) forgot: BTreeMap<String, u64>,
}

/// The scope a draft's expressions are read in: the character as `self`,
/// and an advancement's `this.class`, beside any other fields of `this`.
fn draft_scope(hero: EntityId, at: &Standing, mut this: BTreeMap<String, Value>) -> Scope {
    if let Some(class) = at.class {
        this.insert("class".to_string(), Value::Entity(class));
    }
    // What each `forget` step took away, once the process has one
    if !at.forgot.is_empty() {
        let forgot = at
            .forgot
            .iter()
            .map(|(step, n)| {
                let n = Decimal::from_int(i64::try_from(*n).unwrap_or(i64::MAX));
                (step.clone(), n.map_or(Value::Null, Value::Number))
            })
            .collect();
        this.insert("forgot".to_string(), Value::Object(forgot));
    }
    let scope = Scope::of_self(Some(hero));
    if this.is_empty() {
        scope
    } else {
        scope.with("this", Value::Object(this))
    }
}

pub(super) fn entity_def(key: String, entity_type: &str, definition: Option<&str>) -> EntityDef {
    EntityDef {
        abilities: Vec::new(),
        abilities_learnt: Vec::new(),
        holder: None,
        key,
        entity_type: entity_type.to_string(),
        definition: definition.map(str::to_string),
        display_name: None,
        description: None,
        location: None,
        at: None,
        line: None,
        facing: 0,
        map_block: false,
        map: None,
        values: Vec::new(),
        choices: None,
        learnt: Vec::new(),
        span: None,
    }
}

/// Adds an entity made from a definition, located nowhere yet.
pub(crate) fn add_definition(
    game: &GameDefinition,
    world: &mut World,
    definition: &str,
) -> Result<EntityId> {
    let def = game
        .definition(definition)
        .ok_or_else(|| DraftError::Refused(format!("`{definition}` is no longer in this game")))?;
    let id = world.entities.iter().map(|e| e.id.0).max().unwrap_or(0) + 1;
    let entity = entity_def(format!("draft_{id}"), &def.entity_type, Some(definition));
    add_entities(game, world, std::iter::once(&entity), id).map_err(broken)?;
    Ok(EntityId(id))
}

/// Adds an entity of each definition, in one go: each of a step's options,
/// to be judged in a trial world. One at a time, each would look over every
/// entity before it, which for hundreds of spells is slow.
pub(super) fn add_definitions<'g>(
    game: &GameDefinition,
    world: &mut World,
    definitions: impl Iterator<Item = &'g charming_rpg_dsl::model::DefinitionDef>,
) -> Result<Vec<EntityId>> {
    let first = world.entities.iter().map(|e| e.id.0).max().unwrap_or(0) + 1;
    add_definitions_at(game, world, definitions, first)
}

/// As `add_definitions`, numbering them from `first`.
fn add_definitions_at<'g>(
    game: &GameDefinition,
    world: &mut World,
    definitions: impl Iterator<Item = &'g charming_rpg_dsl::model::DefinitionDef>,
    first: u64,
) -> Result<Vec<EntityId>> {
    let entities: Vec<EntityDef> = definitions
        .enumerate()
        .map(|(i, d)| {
            let key = format!("draft_{}", first + i as u64);
            entity_def(key, &d.entity_type, Some(&d.name))
        })
        .collect();
    add_entities(game, world, entities.iter(), first).map_err(broken)?;
    Ok((0..entities.len() as u64)
        .map(|i| EntityId(first + i))
        .collect())
}

/// The first id of the options a step judges, made apart from any world:
/// far past any id a world gives, so none is taken for another.
const STAND_IN_IDS: u64 = 1 << 48;

/// Each option made, by its definition, with the id it is found by, in the
/// definitions' order.
pub(super) fn options_in<'g>(
    game: &'g GameDefinition,
    made: &'g Entities,
) -> impl Iterator<Item = (&'g charming_rpg_dsl::model::DefinitionDef, EntityId)> {
    made.iter()
        .filter_map(|e| Some((game.definition(e.definition.as_deref()?)?, e.id)))
}

/// A copy of `world` which finds the options made.
pub(super) fn with_stand_ins(world: &World, made: &Arc<Entities>) -> World {
    let mut trial = world.clone();
    trial.stand_ins = Some(Arc::clone(made));
    trial
}

/// The game's address, and the options made for each type they are of.
type Kept = (usize, BTreeMap<String, Arc<Entities>>);

thread_local! {
    /// The options made for each type they are of, kept while a draft is
    /// worked out, for the game it is of, by its address.
    static STAND_INS: RefCell<Option<Kept>> =
        const { RefCell::new(None) };
}

/// Keeps the options made, for `game`, until it is dropped: what works a
/// draft out holds it, so each kind of option is made once however often
/// the draft is worked out. One kept already, for the same game, goes on.
pub(super) struct KeepStandIns<'g> {
    opened: bool,
    _game: std::marker::PhantomData<&'g GameDefinition>,
}

pub(super) fn keep_stand_ins(game: &GameDefinition) -> KeepStandIns<'_> {
    let at = std::ptr::from_ref(game) as usize;
    let opened = STAND_INS.with_borrow_mut(|kept| {
        if kept.is_some() {
            return false;
        }
        *kept = Some((at, BTreeMap::new()));
        true
    });
    KeepStandIns {
        opened,
        _game: std::marker::PhantomData,
    }
}

impl Drop for KeepStandIns<'_> {
    fn drop(&mut self) {
        if self.opened {
            STAND_INS.with_borrow_mut(|kept| *kept = None);
        }
    }
}

/// The options a step offers, each an entity made from its definition,
/// apart from any world, to be judged in a trial world which finds them by
/// id (see Options judged in docs/engine/characters.md): as kept, or made now. They are the
/// same for every draft of the game, so made once while a draft is worked
/// out, not for each step which offers them nor for each choice a preview
/// tries: a fifth edition game's 503 weapons were made twice each time its draft was
/// worked out, which previewing 27 spells did 28 times.
pub(super) fn stand_ins(game: &GameDefinition, c: &ChooseStep) -> Result<Arc<Entities>> {
    let at = std::ptr::from_ref(game) as usize;
    let kept = STAND_INS.with_borrow(|kept| match kept {
        Some((g, made)) if *g == at => made.get(&c.from).cloned(),
        _ => None,
    });
    if let Some(made) = kept {
        return Ok(made);
    }
    let mut world = World::empty(0);
    add_definitions_at(game, &mut world, options_of(game, c), STAND_IN_IDS)?;
    let made = Arc::new(std::mem::take(&mut world.entities));
    STAND_INS.with_borrow_mut(|kept| {
        if let Some((g, all)) = kept
            && *g == at
        {
            all.insert(c.from.clone(), Arc::clone(&made));
        }
    });
    Ok(made)
}

pub(super) fn set(world: &mut World, id: EntityId, attribute: &str, value: Value) {
    if let Some(e) = world.entity_mut(id) {
        e.stored.insert(attribute.to_string(), value);
    }
}

pub(super) fn set_name(world: &mut World, id: EntityId, name: &str) {
    if let Some(e) = world.entity_mut(id) {
        e.name = Some(Expr {
            kind: ExprKind::String(name.to_string()),
            span: None,
        });
    }
}

pub(super) fn eval_number(eval: &Eval<'_>, e: &Expr, scope: &Scope) -> Result<Decimal> {
    match eval.eval(e, scope).map_err(|e| broken(e.message))? {
        Value::Number(n) => Ok(n),
        other => Err(broken(format!(
            "expected a number, not {}",
            other.type_name()
        ))),
    }
}

pub(super) fn work<'g>(game: &'g GameDefinition, draft: &Draft) -> Result<Worked<'g>> {
    let _kept = keep_stand_ins(game);
    let process = process_of(game, draft)?;
    let (world, hero, prior) = match &draft.base {
        Some(base) => replay(game, base)?,
        None => {
            let (world, hero) = fresh(game, process)?;
            (world, hero, Vec::new())
        }
    };
    work_on(
        game,
        process,
        world,
        hero,
        prior,
        &draft.choices,
        &draft.rolls,
    )
}

/// A world with only a new character, for creation to make.
fn fresh(game: &GameDefinition, process: &ChoiceProcessDef) -> Result<(World, EntityId)> {
    let mut world = World::empty(0);
    let hero_def = entity_def("draft".into(), &process.creates, None);
    add_entities(game, &mut world, std::iter::once(&hero_def), 1).map_err(broken)?;
    Ok((world, EntityId(1)))
}

/// The character a draft makes, as finishing leaves it, and then each of
/// its levels gained, in order, each as its run of the advancement leaves
/// it: the world an edit or a new level starts from (see Advancement in docs/engine/characters.md).
#[cfg_attr(
    feature = "trace",
    tracing::instrument(level = "info", name = "draft replay", skip_all)
)]
fn replay(game: &GameDefinition, made_from: &Draft) -> Result<(World, EntityId, Vec<EntityId>)> {
    let creation = process(game)?;
    let (world, hero) = fresh(game, creation)?;
    let mut w = work_on(
        game,
        creation,
        world,
        hero,
        Vec::new(),
        &made_from.choices,
        &made_from.rolls,
    )?;
    for level in &made_from.levels {
        let (world, prior) = w.settle()?;
        w = work_on(
            game,
            advancement(game)?,
            world,
            hero,
            prior,
            &level.choices,
            &level.rolls,
        )?;
    }
    let (world, prior) = w.settle()?;
    Ok((world, hero, prior))
}

/// The steps of a process, with their choices and rolls, on the character
/// in `world`.
pub(super) fn work_on<'g>(
    game: &'g GameDefinition,
    process: &'g ChoiceProcessDef,
    mut world: World,
    hero: EntityId,
    prior: Vec<EntityId>,
    choices: &BTreeMap<String, Choice>,
    rolls: &BTreeMap<String, DraftRoll>,
) -> Result<Worked<'g>> {
    let ready_at_start: Vec<EntityId> = world
        .abilities
        .iter()
        .filter(|k| k.ready)
        .map(|k| k.id)
        .collect();
    let mut progress = Progress {
        at: Standing {
            class: None,
            forgot: forgot_by_step(process, |_| 0),
        },
        ..Progress::default()
    };
    for step in &process.steps {
        // An advancement's steps after the first apply once it has chosen
        // the class gaining the level, which they read as `this.class`
        let advance = matches!(&step.kind, StepKind::Choose(c) if c.advances());
        if process.advances && !process.classless() && progress.at.class.is_none() && !advance {
            continue;
        }
        // A roll for a companion applies while its step has made one
        if let StepKind::Roll(RollStep { on: Some(on), .. }) = &step.kind
            && !progress.placed.iter().any(|(s, _)| s == on)
        {
            continue;
        }
        if let Some(when) = &step.when {
            let eval = Eval::new(game, &world);
            if !eval
                .condition(when, &draft_scope(hero, &progress.at, BTreeMap::new()))
                .map_err(|e| broken(e.message))?
            {
                continue;
            }
        }
        let choice = step_choice(game, &world, hero, step, choices, &mut progress)?;
        apply_step(
            game,
            &mut world,
            hero,
            step,
            choice.as_deref(),
            rolls,
            &mut progress,
        )?;
    }
    let mut worked = Worked {
        game,
        process,
        world,
        hero,
        live: progress.live,
        learnt: progress.learnt,
        readied: progress.readied,
        ready_learnt: progress.ready_learnt,
        placed: progress.placed,
        settled: None,
        class: progress.at.class,
        prior_ready: prior
            .iter()
            .copied()
            .filter(|id| ready_at_start.contains(id))
            .collect(),
        prior,
        unchosen_ready: progress.unchosen_ready,
        defaulted: progress.defaulted,
        taken_off: progress.taken_off,
        forgetting: progress.forgetting,
    };
    worked.ready_as_seated(true);
    Ok(worked)
}

/// What each `forget` step of a process has taken away, by step, as
/// `count` says: none for a process with no such step.
fn forgot_by_step(
    process: &ChoiceProcessDef,
    count: impl Fn(&str) -> u64,
) -> BTreeMap<String, u64> {
    process
        .steps
        .iter()
        .filter(|s| matches!(&s.kind, StepKind::Choose(c) if c.forgets()))
        .map(|s| (s.id.clone(), count(&s.id)))
        .collect()
}

/// What `work_on` gathers as it goes through the steps.
#[derive(Default)]
struct Progress<'g> {
    at: Standing,
    live: Vec<&'g StepDef>,
    learnt: Vec<(String, EntityId)>,
    readied: Vec<(String, String)>,
    ready_learnt: Vec<EntityId>,
    unchosen_ready: BTreeSet<String>,
    defaulted: BTreeMap<String, Vec<String>>,
    taken_off: BTreeMap<String, Vec<String>>,
    placed: Vec<(String, EntityId)>,
    forgetting: BTreeMap<String, Forgetting>,
}

/// The choice a step is worked with: what it takes, what it starts with, or
/// what the player chose. A step the player goes through is live.
fn step_choice<'c, 'g>(
    game: &GameDefinition,
    world: &World,
    hero: EntityId,
    step: &'g StepDef,
    choices: &'c BTreeMap<String, Choice>,
    progress: &mut Progress<'g>,
) -> Result<Option<Cow<'c, Choice>>> {
    let at = progress.at.clone();
    // A step taking all it offers asks nothing, so it is not one the
    // player goes through.
    Ok(match &step.kind {
        StepKind::Choose(c) if c.all => {
            let mut taken = take_all(game, world, hero, &at, c, None)?;
            // What an earlier step of the level forgot is not learnt again
            // (see Choice processes in docs/dsl/choice-processes.md)
            if c.learns() && !progress.forgetting.is_empty() {
                let source = source_in(game, world, hero, &at, c)?.flatten();
                taken.retain(|definition| {
                    !progress.forgetting.values().any(|f| {
                        f.gone.iter().any(|id| {
                            f.before
                                .ability(*id)
                                .is_some_and(|k| k.ability == *definition && k.source == source)
                        })
                    })
                });
            }
            Some(Cow::Owned(Choice::Picked(taken)))
        }
        // Not chosen yet, what the step starts with (see Choice
        // processes in docs/dsl/choice-processes.md)
        StepKind::Choose(c) if !choices.contains_key(&step.id) && c.default.is_some() => {
            progress.live.push(step);
            let most = {
                let eval = Eval::new(game, world);
                eval_number(&eval, &c.max, &draft_scope(hero, &at, BTreeMap::new()))?
            };
            let mut start = take_all(game, world, hero, &at, c, c.default.as_deref())?;
            start.truncate(
                most.to_int()
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0),
            );
            progress.defaulted.insert(step.id.clone(), start.clone());
            Some(Cow::Owned(Choice::Picked(start)))
        }
        _ => {
            progress.live.push(step);
            let chosen = choices.get(&step.id);
            // What the step would have started with, and the player
            // chose without (see Choice processes in docs/dsl/choice-processes.md)
            if let (StepKind::Choose(c), Some(Choice::Picked(picked))) = (&step.kind, chosen)
                && c.default.is_some()
            {
                let start = take_all(game, world, hero, &at, c, c.default.as_deref())?;
                let gone: Vec<String> = start.into_iter().filter(|o| !picked.contains(o)).collect();
                if !gone.is_empty() {
                    progress.taken_off.insert(step.id.clone(), gone);
                }
            }
            chosen.map(Cow::Borrowed)
        }
    })
}

/// A step's choice made on the character in `world`.
fn apply_step<'g>(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    step: &'g StepDef,
    choice: Option<&Choice>,
    rolls: &BTreeMap<String, DraftRoll>,
    progress: &mut Progress<'g>,
) -> Result<()> {
    match (&step.kind, choice) {
        (StepKind::Text { attribute, .. }, Some(Choice::Text(text))) => {
            if attribute == "name" {
                set_name(world, hero, text);
            } else {
                set(world, hero, attribute, Value::String(text.clone()));
            }
        }
        (StepKind::Assign(a), choice) => assign_values(game, world, hero, a, choice, &progress.at)?,
        (StepKind::Choose(c), choice) if c.readies_learnt() => {
            ready_learnt_step(game, world, hero, step, c, choice, progress)?;
        }
        (StepKind::Choose(c), choice) if c.forgets() => {
            let chosen: &[String] = match choice {
                Some(Choice::Picked(chosen)) => chosen,
                _ => &[],
            };
            forget_step(game, world, hero, step, c, chosen, progress)?;
        }
        (StepKind::Choose(c), Some(Choice::Picked(chosen))) if c.learns() => {
            learn_step(game, world, hero, step, c, chosen, progress)?;
        }
        // The class gaining the level: one held already, or a new one
        (StepKind::Choose(c), Some(Choice::Picked(chosen))) if c.advances() => {
            advance_step(game, world, hero, step, c, chosen, progress)?;
        }
        // What is chosen is made as the character's companions
        (StepKind::Choose(c), Some(Choice::Picked(chosen))) if c.makes_companions() => {
            for definition in chosen {
                if game.definition(definition).is_none() {
                    continue;
                }
                make_companion(game, world, hero, step, definition, progress)?;
            }
        }
        (StepKind::Choose(c), Some(Choice::Picked(chosen))) => {
            for definition in chosen {
                if game.definition(definition).is_none() {
                    continue;
                }
                place_held(game, world, hero, step, c, definition, progress)?;
            }
        }
        (StepKind::Roll(r), _) => {
            if let Some(roll) = rolls.get(&step.id) {
                // The companion a step made, or the character
                let on = r.on.as_ref().and_then(|on| {
                    let made = progress.placed.iter().find(|(s, _)| s == on);
                    made.map(|(_, id)| *id)
                });
                let who = on.unwrap_or(hero);
                for attribute in std::iter::once(&r.attribute).chain(&r.also) {
                    set(world, who, attribute, roll.value(r.times, r.in_order));
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// An assignment's values given, and the options not given yet at the start.
fn assign_values(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    a: &AssignStep,
    choice: Option<&Choice>,
    at: &Standing,
) -> Result<()> {
    let start = {
        let eval = Eval::new(game, world);
        eval_number(&eval, &a.min, &draft_scope(hero, at, BTreeMap::new()))?
    };
    for o in &a.options {
        let value = match choice {
            Some(Choice::Values(values)) => values.get(&o.attribute).copied(),
            _ => None,
        };
        match value {
            Some(Some(v)) => set(world, hero, &o.attribute, Value::Number(v)),
            // Not given yet: a list of values starts empty, and
            // otherwise an option starts at its least.
            _ if a.values.is_some() => set(world, hero, &o.attribute, Value::Null),
            _ => set(world, hero, &o.attribute, Value::Number(start)),
        }
    }
    Ok(())
}

/// A step choosing from what was learnt, which readies them.
fn ready_learnt_step<'g>(
    game: &GameDefinition,
    world: &World,
    hero: EntityId,
    step: &'g StepDef,
    c: &ChooseStep,
    choice: Option<&Choice>,
    progress: &mut Progress<'g>,
) -> Result<()> {
    let chosen: &[String] = match choice {
        Some(Choice::Picked(chosen)) => chosen,
        _ => &[],
    };
    progress
        .readied
        .extend(chosen.iter().map(|d| (step.id.clone(), d.clone())));
    let least = {
        let eval = Eval::new(game, world);
        eval_number(
            &eval,
            &c.min,
            &draft_scope(hero, &progress.at, BTreeMap::new()),
        )?
    };
    let have = Decimal::from_int(i64::try_from(chosen.len()).unwrap_or(i64::MAX));
    if have.is_some_and(|have| have < least) {
        progress.unchosen_ready.insert(c.from.clone());
    }
    Ok(())
}

/// A step whose picks are learnt, from the source it names.
fn learn_step<'g>(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    step: &'g StepDef,
    c: &ChooseStep,
    chosen: &[String],
    progress: &mut Progress<'g>,
) -> Result<()> {
    let source = match &c.source {
        Some(e) => match Eval::new(game, world)
            .eval(e, &draft_scope(hero, &progress.at, BTreeMap::new()))
        {
            Ok(Value::Entity(id)) => Some(id),
            Ok(_) => None,
            Err(e) => return Err(broken(e.message)),
        },
        None => None,
    };
    for definition in chosen {
        if game.definition(definition).is_none() {
            continue;
        }
        let id = learn(game, world, hero, definition, source)?;
        progress.learnt.push((step.id.clone(), id));
        if c.readies() {
            progress.ready_learnt.push(id);
        }
    }
    Ok(())
}

/// A step whose picks are taken away, of what the character has learnt:
/// each of the first of its abilities which is that definition, from the
/// source the step names. What the step found is kept, as it offers from it.
fn forget_step<'g>(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    step: &'g StepDef,
    c: &ChooseStep,
    chosen: &[String],
    progress: &mut Progress<'g>,
) -> Result<()> {
    let before = world.clone();
    let source = source_in(game, world, hero, &progress.at, c)?;
    let mut gone: Vec<EntityId> = Vec::new();
    for definition in chosen {
        let found = forgettable_in(game, &before, hero, c, source)
            .into_iter()
            .find(|(d, id)| d == definition && !gone.contains(id));
        let Some((_, id)) = found else {
            continue;
        };
        gone.push(id);
        if let Some(at) = world.abilities.iter().position(|k| k.id == id) {
            world.abilities.remove(at);
        }
        world.entities.retain(|e| e.id != id);
    }
    progress
        .at
        .forgot
        .insert(step.id.clone(), gone.len() as u64);
    progress
        .forgetting
        .insert(step.id.clone(), Forgetting { before, gone });
    Ok(())
}

/// What a step's `source` is, in this world, if it names one.
fn source_in(
    game: &GameDefinition,
    world: &World,
    hero: EntityId,
    at: &Standing,
    c: &ChooseStep,
) -> Result<Option<Option<EntityId>>> {
    let Some(e) = &c.source else {
        return Ok(None);
    };
    match Eval::new(game, world).eval(e, &draft_scope(hero, at, BTreeMap::new())) {
        Ok(Value::Entity(id)) => Ok(Some(Some(id))),
        Ok(_) => Ok(Some(None)),
        Err(e) => Err(broken(e.message)),
    }
}

/// The abilities in `world` a `forget` step may take away, as definition
/// and id, in the order they were learnt: those of its kind which the
/// character learnt, and were not granted, from the source it names, if it
/// names one.
fn forgettable_in(
    game: &GameDefinition,
    world: &World,
    hero: EntityId,
    c: &ChooseStep,
    source: Option<Option<EntityId>>,
) -> Vec<(String, EntityId)> {
    world
        .abilities
        .iter()
        .filter(|k| k.holder == hero && !k.granted)
        .filter(|k| source.is_none_or(|s| k.source == s))
        .filter(|k| {
            world
                .entity(k.id)
                .is_some_and(|e| game.is_a(&e.entity_type, &c.from))
        })
        .map(|k| (k.ability.clone(), k.id))
        .collect()
}

/// The class gaining the level, picked: held already, or added.
fn advance_step<'g>(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    step: &'g StepDef,
    c: &ChooseStep,
    chosen: &[String],
    progress: &mut Progress<'g>,
) -> Result<()> {
    let Some(definition) = chosen.first() else {
        return Ok(());
    };
    if game.definition(definition).is_none() {
        return Ok(());
    }
    let held = world
        .held(hero, &c.to)
        .find(|e| e.definition.as_deref() == Some(definition.as_str()))
        .map(|e| e.id);
    let id = match held {
        Some(id) => id,
        None => place_held(game, world, hero, step, c, definition, progress)?,
    };
    progress.at.class = Some(id);
    Ok(())
}

/// A definition made as a companion of the character: commanded by it, by
/// the attribute its type names (see Companions in docs/dsl/choice-processes.md).
fn make_companion<'g>(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    step: &'g StepDef,
    definition: &str,
    progress: &mut Progress<'g>,
) -> Result<EntityId> {
    let id = add_definition(game, world, definition)?;
    let kind = world.entity(id).map(|e| e.entity_type.clone());
    let attribute = kind
        .as_deref()
        .and_then(|k| game.companion_attribute(k))
        .ok_or_else(|| {
            broken(format!(
                "`{definition}` is no companion: its type says no `commanded_by = self.OWNER`"
            ))
        })?;
    set(world, id, attribute, Value::Entity(hero));
    progress.placed.push((step.id.clone(), id));
    // What its definition holds comes with it, as it does in play
    let holds = game.definition(definition).map(|d| d.holds.clone());
    for (holder, definitions) in holds.unwrap_or_default() {
        for held in definitions {
            let inner = add_definition(game, world, &held)?;
            if let Some(e) = world.entity_mut(inner) {
                e.location = Some(Location::Held {
                    parent: id,
                    holder: Some(holder.clone()),
                });
            }
        }
    }
    grant(game, world)?;
    Ok(id)
}

/// A definition added to the character as held in `c.to`, and what it grants.
fn place_held<'g>(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    step: &'g StepDef,
    c: &ChooseStep,
    definition: &str,
    progress: &mut Progress<'g>,
) -> Result<EntityId> {
    let id = add_definition(game, world, definition)?;
    if let Some(e) = world.entity_mut(id) {
        e.location = Some(Location::Held {
            parent: hero,
            holder: Some(c.to.clone()),
        });
    }
    progress.placed.push((step.id.clone(), id));
    grant(game, world)?;
    Ok(id)
}

/// What a step with `all` takes: every option it offers whose requirements
/// hold, as the draft is before it. With `only`, a step's `default`, those
/// of them it is true of, one of each.
fn take_all(
    game: &GameDefinition,
    world: &World,
    hero: EntityId,
    at: &Standing,
    c: &ChooseStep,
    only: Option<&Expr>,
) -> Result<Vec<String>> {
    let made = stand_ins(game, c)?;
    let trial = with_stand_ins(world, &made);
    let mut out = Vec::new();
    for (d, id) in options_in(game, &made) {
        let this = BTreeMap::from([("option".to_string(), Value::Entity(id))]);
        let scope = draft_scope(hero, at, this);
        let eval = Eval::new(game, &trial);
        let holds = |e: &Expr| eval.condition(e, &scope).map_err(|e| broken(e.message));
        let mut takes = match &c.offered {
            Some(e) => holds(e)?,
            None => true,
        };
        for r in &c.requires {
            takes = takes && holds(&r.condition)?;
        }
        if let Some(e) = only {
            takes = takes && holds(e)?;
        }
        if !takes {
            continue;
        }
        if only.is_some() {
            out.push(d.name.clone());
            continue;
        }
        // How many of it: one, or as many as `count` says, each a thing
        // of its own
        let times = match &c.count {
            Some(e) => {
                let n = eval_number(&eval, e, &scope)?;
                n.to_int()
                    .and_then(|n| u64::try_from(n).ok())
                    .filter(|n| *n <= MOST_TAKEN)
                    .ok_or_else(|| {
                        broken(format!(
                            "`count` must be a whole number from 0 to {MOST_TAKEN}, not {n}"
                        ))
                    })?
            }
            None => 1,
        };
        for _ in 0..times {
            out.push(d.name.clone());
        }
    }
    Ok(out)
}

/// The most of one option a step with `all` and `count` takes, so a
/// mistaken count cannot fill the world.
const MOST_TAKEN: u64 = 100;

/// Whether something a character has is an ability, which it has learnt,
/// rather than an item it holds (see Abilities chosen as a character is made in docs/engine/characters.md).
pub(crate) fn is_ability(game: &GameDefinition, item: &HeldItem) -> bool {
    game.definition(&item.definition)
        .is_some_and(|d| game.ability_of(&d.entity_type).is_some())
}

/// Gives the character an ability, ready, as a step which learns does (see
/// Abilities chosen as a character is made in docs/engine/characters.md). Its source is named as it is now.
pub(super) fn learn(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    definition: &str,
    source: Option<EntityId>,
) -> Result<EntityId> {
    gain(game, world, hero, definition, source, false)
}

/// What an item put in a slot grants, as it would in play: always ready,
/// with the item as its source (see Abilities chosen as a character is made in docs/engine/characters.md).
pub(crate) fn grant(game: &GameDefinition, world: &mut World) -> Result<()> {
    crate::game::grant_held(game, world).map_err(broken)
}

fn gain(
    game: &GameDefinition,
    world: &mut World,
    hero: EntityId,
    definition: &str,
    source: Option<EntityId>,
    granted: bool,
) -> Result<EntityId> {
    let id = add_definition(game, world, definition)?;
    if let Some(e) = world.entity_mut(id) {
        e.location = Some(Location::On { target: hero });
    }
    let source_name = source
        .map(|s| Eval::new(game, world).name_or_error(s))
        .unwrap_or_default();
    world.abilities.push(crate::world::Known {
        id,
        holder: hero,
        ability: definition.to_string(),
        source,
        source_name,
        granted,
        ready: true,
        used: 0,
    });
    Ok(id)
}

impl Worked<'_> {
    pub(super) fn eval(&self) -> Eval<'_> {
        Eval::new(self.game, &self.world)
    }

    pub(super) fn scope(&self) -> Scope {
        draft_scope(self.hero, &self.standing(), BTreeMap::new())
    }

    /// The scope with `this` holding these, and an advancement's class.
    pub(super) fn with_this(&self, this: BTreeMap<String, Value>) -> Scope {
        draft_scope(self.hero, &self.standing(), this)
    }

    /// How many may be chosen in a `choose` step, at least and at most,
    /// worked out from the draft as it is.
    pub(super) fn counts(&self, c: &ChooseStep) -> Result<(u64, u64)> {
        let count = |e: &Expr, what: &str| -> Result<u64> {
            let n = eval_number(&self.eval(), e, &self.scope())?;
            n.to_int()
                .and_then(|n| u64::try_from(n).ok())
                .ok_or_else(|| {
                    broken(format!(
                        "`{what}` must be a whole number, 0 or more, not {n}"
                    ))
                })
        };
        Ok((count(&c.min, "min")?, count(&c.max, "max")?))
    }

    /// As `text`, for prose (see `Eval::prose`).
    pub(super) fn prose(&self, e: Option<&Expr>, scope: &Scope) -> Result<Option<String>> {
        e.map(|e| self.eval().prose(e, scope).map_err(|e| broken(e.message)))
            .transpose()
    }

    pub(super) fn text(&self, e: Option<&Expr>, scope: &Scope) -> Result<Option<String>> {
        e.map(|e| self.eval().text(e, scope).map_err(|e| broken(e.message)))
            .transpose()
    }

    /// What an assign step calls one of its options: its own `label`, or
    /// its attribute's.
    pub(super) fn option_label(&self, o: &AssignOption) -> Result<String> {
        match &o.label {
            Some(l) => Ok(self.text(Some(l), &self.scope())?.unwrap_or_default()),
            None => Ok(self.attribute_label(&o.attribute)),
        }
    }

    fn attribute_label(&self, attribute: &str) -> String {
        let kind = &self.process.creates;
        let stored = self
            .game
            .attribute(kind, attribute)
            .and_then(|a| a.label.clone());
        let derived = || {
            self.game
                .derived(kind, attribute)
                .and_then(|d| d.label.clone())
        };
        stored
            .or_else(derived)
            .unwrap_or_else(|| attribute.to_string())
    }

    pub(super) fn number(&self, attribute: &str) -> Option<Decimal> {
        match self.world.entity(self.hero)?.stored.get(attribute) {
            Some(Value::Number(n)) => Some(*n),
            _ => None,
        }
    }

    /// What a value costs, by budget.
    pub(super) fn assign_scope(&self, value: Decimal) -> Scope {
        let this = BTreeMap::from([("value".to_string(), Value::Number(value))]);
        self.with_this(this)
    }

    pub(super) fn option_scope(&self, option: EntityId) -> Scope {
        let this = BTreeMap::from([("option".to_string(), Value::Entity(option))]);
        self.with_this(this)
    }

    /// What a `choose` step has chosen which counts: what it put in its
    /// slot or container, or the abilities it learnt.
    pub(super) fn chosen_in(&self, step: &StepDef, c: &ChooseStep) -> Vec<&Entity> {
        if c.readies_learnt() {
            return self
                .readied
                .iter()
                .filter(|(s, _)| *s == step.id)
                .filter_map(|(_, d)| self.has_learnt(d))
                .filter_map(|id| self.world.entity(id))
                .collect();
        }
        // What a step took away is no longer in the world: it is as the
        // step found it
        if c.forgets() {
            return self
                .forgetting
                .get(&step.id)
                .into_iter()
                .flat_map(|f| f.gone.iter().filter_map(|id| f.before.entity(*id)))
                .collect();
        }
        // An advance step's choice is the class gaining the level, held
        // already or added by it
        if c.advances() {
            return self
                .class
                .and_then(|id| self.world.entity(id))
                .into_iter()
                .collect();
        }
        let by = if c.learns() {
            &self.learnt
        } else {
            &self.placed
        };
        by.iter()
            .filter(|(s, _)| *s == step.id)
            .filter_map(|(_, id)| self.world.entity(*id))
            .collect()
    }

    /// What is spent of each budget by the choices which count.
    pub(super) fn spent(&self) -> Result<BTreeMap<String, Decimal>> {
        if let Some(settled) = &self.settled {
            return Ok(settled.clone());
        }
        let mut spent: BTreeMap<String, Decimal> = BTreeMap::new();
        let mut add = |budget: &str, n: Decimal| -> Result<()> {
            let so_far = spent.entry(budget.to_string()).or_insert(Decimal::ZERO);
            *so_far = so_far
                .checked_add(n)
                .ok_or_else(|| too_large(&format!("what is spent of `{budget}`")))?;
            Ok(())
        };
        for step in &self.live {
            match &step.kind {
                StepKind::Assign(a) => {
                    for o in &a.options {
                        let Some(value) = self.number(&o.attribute) else {
                            continue;
                        };
                        for (budget, cost) in &a.cost {
                            add(
                                budget,
                                eval_number(&self.eval(), cost, &self.assign_scope(value))?,
                            )?;
                        }
                    }
                }
                StepKind::Choose(c) => {
                    for item in self.chosen_in(step, c) {
                        for (budget, cost) in &c.cost {
                            add(
                                budget,
                                eval_number(&self.eval(), cost, &self.option_scope(item.id))?,
                            )?;
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(spent)
    }

    pub(super) fn budget_left(
        &self,
        b: &BudgetDef,
        spent: &BTreeMap<String, Decimal>,
    ) -> Result<(Decimal, Decimal)> {
        let total = if self.applies(b)? {
            eval_number(&self.eval(), &b.total, &self.scope())?
        } else {
            Decimal::ZERO
        };
        let used = spent.get(&b.id).copied().unwrap_or(Decimal::ZERO);
        let left = total
            .checked_sub(used)
            .ok_or_else(|| too_large(&format!("what is left of `{}`", b.id)))?;
        Ok((total, left))
    }

    /// Whether a budget applies: one which does not is not shown, and has
    /// nothing to spend.
    pub(super) fn applies(&self, b: &BudgetDef) -> Result<bool> {
        b.when.as_ref().map_or(Ok(true), |w| {
            self.eval()
                .condition(w, &self.scope())
                .map_err(|e| broken(e.message))
        })
    }

    pub(super) fn budgets(&self) -> Result<Vec<BudgetView>> {
        let spent = self.spent()?;
        let mut out = Vec::new();
        for b in &self.process.budgets {
            if !self.applies(b)? {
                continue;
            }
            out.push({
                let (total, left) = self.budget_left(b, &spent)?;
                BudgetView {
                    id: b.id.clone(),
                    label: b.label.clone(),
                    short: self.text(b.short.as_ref(), &self.scope())?,
                    help: self.text(b.help.as_ref(), &self.scope())?,
                    left: left.to_string(),
                    total: total.to_string(),
                    left_shown: b.show.as_ref().map(|_| amount(self, b, left)),
                    total_shown: b.show.as_ref().map(|_| amount(self, b, total)),
                    unspent: match b.unspent {
                        Unspent::MustSpend => "must_spend",
                        Unspent::Lost => "lost",
                        Unspent::Carried => "carried",
                    }
                    .to_string(),
                }
            });
        }
        Ok(out)
    }
}

impl Worked<'_> {
    /// An item's name, description and long help, in one line.
    pub(super) fn about_item(&self, id: EntityId) -> Result<Option<String>> {
        let eval = self.eval();
        let Some(entity) = self.world.entity(id) else {
            return Ok(None);
        };
        let help = entity
            .definition
            .as_deref()
            .and_then(|d| self.game.definition(d));
        let help = help.and_then(|d| d.help.clone());
        let scope = Scope::of_self(Some(id));
        let description = eval.description(id).map_err(|e| broken(e.message))?;
        let long = self.text(help.as_ref(), &scope)?.unwrap_or_default();
        Ok(Some(
            format!("{}: {description} {long}", eval.name_or_error(id))
                .trim()
                .to_string(),
        ))
    }

    /// Whether a `choose` step offers the option in this scope at all.
    pub(super) fn offers(&self, c: &ChooseStep, scope: &Scope) -> Result<bool> {
        match &c.offered {
            Some(e) => self
                .eval()
                .condition(e, scope)
                .map_err(|e| broken(e.message)),
            None => Ok(true),
        }
    }

    /// What the scenario says of this option, if one of its `prefer` rules
    /// for the step is met by it (see Characters fitting a scenario in
    /// docs/dsl/scenarios.md): the first which is.
    pub(super) fn preferred(&self, c: &ChooseStep, scope: &Scope) -> Result<Option<String>> {
        for rule in c.rules.iter().filter(|r| !r.required) {
            if self
                .eval()
                .condition(&rule.condition, scope)
                .map_err(|e| broken(e.message))?
            {
                return Ok(Some(rule.reason.clone()));
            }
        }
        Ok(None)
    }

    /// Whether an `assign` step's option is offered: its `when`, if it has
    /// one, is true.
    pub(super) fn assign_offered(&self, o: &AssignOption) -> Result<bool> {
        match &o.when {
            Some(e) => self
                .eval()
                .condition(e, &self.scope())
                .map_err(|e| broken(e.message)),
            None => Ok(true),
        }
    }

    pub(super) fn failing<'r>(
        &self,
        requires: &'r [RequireDef],
        scope: &Scope,
    ) -> Result<Option<&'r RequireDef>> {
        for r in requires {
            if !self
                .eval()
                .condition(&r.condition, scope)
                .map_err(|e| broken(e.message))?
            {
                return Ok(Some(r));
            }
        }
        Ok(None)
    }

    /// Why this requirement fails, and what stands in the way, by which
    /// parts of its condition failed (see Choice processes in docs/dsl/choice-processes.md).
    pub(super) fn refusal(&self, r: &RequireDef, scope: &Scope) -> Result<(String, Vec<Blocker>)> {
        let text = self
            .eval()
            .text(&r.reason, scope)
            .map_err(|e| broken(e.message))?;
        let mut blockers = Vec::new();
        self.blockers(&r.condition, scope, &mut blockers);
        Ok((text, blockers))
    }

    pub(super) fn blockers(&self, e: &Expr, scope: &Scope, out: &mut Vec<Blocker>) {
        let eval = self.eval();
        match &e.kind {
            ExprKind::Binary(BinaryOp::And, a, b) => {
                for side in [a, b] {
                    if !eval.condition(side, scope).unwrap_or(true) {
                        self.blockers(side, scope, out);
                    }
                }
            }
            ExprKind::Binary(BinaryOp::Or, a, b) => {
                self.blockers(a, scope, out);
                self.blockers(b, scope, out);
            }
            ExprKind::Binary(BinaryOp::GreaterEq | BinaryOp::Greater | BinaryOp::Eq, a, b) => {
                if let Some(("self", rest)) = a.path()
                    && rest.len() == 1
                {
                    let needs = eval.eval(b, scope).ok().map(|v| format_value(&eval, &v));
                    out.push(Blocker {
                        label: self.attribute_label(rest[0]),
                        needs,
                        budget: false,
                    });
                }
            }
            _ => {}
        }
    }
}

impl<'g> Worked<'g> {
    /// What a step has chosen: the player's choice, or, until there is
    /// one, what its `default` starts it with.
    pub(super) fn picked<'d>(&'d self, draft: &'d Draft, step: &str) -> &'d [String] {
        match draft.choices.get(step) {
            Some(Choice::Picked(p)) => p,
            Some(_) => &[],
            None => self.defaulted.get(step).map_or(&[], Vec::as_slice),
        }
    }

    /// Whether an ability learnt by an earlier process was ready when
    /// this one began.
    fn ready_before(&self, id: EntityId) -> bool {
        self.prior_ready.contains(&id)
    }

    /// The first ability from this definition which a step learnt, or an
    /// earlier process did and is not ready yet, if any: what a step with
    /// `ready` may choose to ready.
    pub(super) fn has_learnt(&self, definition: &str) -> Option<EntityId> {
        let learnt = self.learnt.iter().map(|(_, id)| *id);
        learnt.chain(self.prior.iter().copied()).find(|id| {
            !self.ready_before(*id)
                && self
                    .world
                    .abilities
                    .iter()
                    .any(|k| k.id == *id && k.ability == definition)
        })
    }

    /// What the steps learnt, in the order a seat readies them: those
    /// learnt ready, then those of earlier processes already ready, then
    /// those a step with `ready` chose, then the rest, each in the order
    /// learnt.
    pub(super) fn seat_order(&self) -> Vec<EntityId> {
        let first: Vec<EntityId> = self
            .readied
            .iter()
            .filter_map(|(_, d)| self.has_learnt(d))
            .filter(|id| !self.ready_learnt.contains(id))
            .collect();
        let rest = self
            .learnt
            .iter()
            .map(|(_, id)| *id)
            .filter(|id| !first.contains(id) && !self.ready_learnt.contains(id))
            .collect::<Vec<_>>();
        // What is learnt ready comes before all else, those of earlier
        // processes after it, as they were
        let prior_ready = self
            .prior
            .iter()
            .filter(|id| !self.ready_learnt.contains(id) && self.ready_before(**id));
        let prior_rest = self
            .prior
            .iter()
            .filter(|id| !self.ready_learnt.contains(id) && !self.ready_before(**id));
        let mut order: Vec<EntityId> = Vec::new();
        for id in self
            .ready_learnt
            .iter()
            .chain(prior_ready)
            .chain(first.iter())
            .chain(prior_rest)
            .chain(rest.iter())
        {
            if !order.contains(id) && self.world.ability(*id).is_some() {
                order.push(*id);
            }
        }
        order
    }

    /// The world as finishing leaves it, `finish`'s values set and what they
    /// grant given, and what has been learnt so far in seat order: where
    /// the next level starts (see Advancement in docs/engine/characters.md).
    pub(super) fn settle(&self) -> Result<(World, Vec<EntityId>)> {
        let values = self.finish_set()?;
        let mut world = self.world.clone();
        if let Some(e) = world.entity_mut(self.hero) {
            e.stored.extend(values);
        }
        grant(self.game, &mut world)?;
        Ok((world, self.seat_order()))
    }

    /// Whether this learnt ability is that definition, from that source.
    pub(super) fn same_ability(
        &self,
        id: EntityId,
        ability: &str,
        source: Option<EntityId>,
    ) -> bool {
        self.world
            .abilities
            .iter()
            .any(|k| k.id == id && k.ability == ability && k.source == source)
    }

    /// "You have Fire Bolt already, from Wizard."
    pub(super) fn already(&self, name: &str, source: Option<EntityId>) -> String {
        match source {
            Some(s) => format!(
                "You have {name} already, from {}.",
                self.eval().name_or_error(s)
            ),
            None => format!("You have {name} already."),
        }
    }

    /// What `this` holds besides the option, as the draft is.
    pub(super) fn standing(&self) -> Standing {
        Standing {
            class: self.class,
            forgot: forgot_by_step(self.process, |step| {
                self.forgetting.get(step).map_or(0, |f| f.gone.len() as u64)
            }),
        }
    }

    /// The step which forgot this ability, from this source, if one did: a
    /// step which learns cannot give it back, as that is forgetting nothing
    /// (see Choice processes in docs/dsl/choice-processes.md).
    pub(super) fn forgot_by(&self, definition: &str, source: Option<EntityId>) -> Option<&StepDef> {
        self.process.steps.iter().find(|step| {
            self.forgetting.get(&step.id).is_some_and(|f| {
                f.gone.iter().any(|id| {
                    f.before
                        .ability(*id)
                        .is_some_and(|k| k.ability == definition && k.source == source)
                })
            })
        })
    }

    /// What a `forget` step found of the character, and took away.
    pub(super) fn forgotten_from(&self, step: &str) -> Option<&Forgetting> {
        self.forgetting.get(step)
    }

    /// The abilities in `before`, the world a `forget` step found, which it
    /// may take away: the definition and the ability's id.
    pub(super) fn forgettable(
        &self,
        before: &World,
        c: &ChooseStep,
    ) -> Result<Vec<(String, EntityId)>> {
        let source = source_in(self.game, before, self.hero, &self.standing(), c)?;
        Ok(forgettable_in(self.game, before, self.hero, c, source))
    }

    /// This draft as it is, with the character's world another: what a
    /// step judges its options in.
    pub(super) fn with_world(&self, world: World) -> Worked<'g> {
        Worked {
            game: self.game,
            process: self.process,
            world,
            hero: self.hero,
            live: self.live.clone(),
            learnt: self.learnt.clone(),
            readied: self.readied.clone(),
            ready_learnt: self.ready_learnt.clone(),
            placed: self.placed.clone(),
            settled: self.settled.clone(),
            class: self.class,
            prior: self.prior.clone(),
            prior_ready: self.prior_ready.clone(),
            unchosen_ready: self.unchosen_ready.clone(),
            defaulted: self.defaulted.clone(),
            taken_off: self.taken_off.clone(),
            forgetting: self.forgetting.clone(),
        }
    }

    /// What a step which learns gives as the source, as the draft is.
    pub(super) fn source_of(&self, c: &ChooseStep) -> Result<Option<EntityId>> {
        let Some(e) = &c.source else {
            return Ok(None);
        };
        match self.eval().eval(e, &self.scope()) {
            Ok(Value::Entity(id)) => Ok(Some(id)),
            Ok(_) => Ok(None),
            Err(e) => Err(broken(e.message)),
        }
    }

    pub(super) fn dice(&self, r: &RollStep) -> Result<String> {
        match self
            .eval()
            .eval(&r.dice, &self.scope())
            .map_err(|e| broken(e.message))?
        {
            Value::String(s) => {
                Dice::parse(&s)
                    .and_then(|d| d.check(|n| self.game.die_faces(n)))
                    .map_err(broken)?;
                Ok(s)
            }
            other => Err(broken(format!(
                "`dice` must be dice notation, not {}",
                other.type_name()
            ))),
        }
    }

    pub(super) fn step(&self, id: &str) -> Result<&StepDef> {
        self.live
            .iter()
            .find(|s| s.id == id)
            .copied()
            .ok_or_else(|| DraftError::Refused(format!("there is no step `{id}` now")))
    }

    /// The groups of a step's options, in order.
    pub(super) fn groups(&self, c: &ChooseStep) -> Result<Vec<String>> {
        let Some(group) = &c.group else {
            return Ok(Vec::new());
        };
        let made = stand_ins(self.game, c)?;
        let world = with_stand_ins(&self.world, &made);
        let mut groups: Vec<String> = Vec::new();
        for (_, id) in options_in(self.game, &made) {
            let eval = Eval::new(self.game, &world);
            let scope = self.option_scope(id);
            let offered = match &c.offered {
                Some(e) => eval.condition(e, &scope).map_err(|e| broken(e.message))?,
                None => true,
            };
            if !offered {
                continue;
            }
            let g = eval
                .text(group, &self.option_scope(id))
                .map_err(|e| broken(e.message))?;
            if !groups.contains(&g) {
                groups.push(g);
            }
        }
        Ok(groups)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

    use super::super::{choose, new_draft, previews};
    use super::*;

    /// A game whose kit is many wares, each of many values, which a step
    /// taking all judges each time the draft is worked out, after a
    /// trinket chosen from three.
    fn game() -> GameDefinition {
        let values: String = (0..40)
            .map(|i| {
                format!("  attribute \"V{i}\" {{\n    type    = number\n    default = {i}\n  }}\n")
            })
            .collect();
        let wares: String = (0..150)
            .map(|i| format!("definition \"ware_{i}\" {{\n  type = ware\n  name = \"Ware {i}\"\n  description = \"For the kit.\"\n}}\n"))
            .collect();
        let text = format!(
            r#"
system "stall" {{
  name    = "Stall"
  version = "1"
}}
entity_type "hero" {{
  container "pack" {{
    holds = thing
  }}
}}
entity_type "thing" {{}}
entity_type "trinket" {{
  extends = thing
}}
entity_type "ware" {{
  extends = thing
{values}}}
{wares}
definition "bell" {{
  type = trinket
  name = "Bell"
  description = "Rings."
}}
definition "comb" {{
  type = trinket
  name = "Comb"
  description = "Combs."
}}
definition "die" {{
  type = trinket
  name = "Die"
  description = "Rolls."
}}
sheet "hero_sheet" {{
  subject_type = hero
  page "main" {{
    label = "Main"
  }}
}}
choice_process "making" {{
  label   = "Make one"
  creates = hero
  sheet   = hero_sheet
  step "name" {{
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }}
  step "trinket" {{
    kind  = "choose"
    label = "Trinket"
    short = "Choose one."
    from  = trinket
    to    = self.pack
    max   = 1
  }}
  step "kit" {{
    kind  = "choose"
    label = "Kit"
    short = "What everyone has."
    from  = ware
    to    = self.pack
    all   = true
    where = this.option.V1 == 0
  }}
}}
"#
        );
        charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], false)
            .unwrap_or_else(|f| panic!("{}", f.render()))
    }

    #[test]
    fn a_steps_options_are_made_once_for_all_the_choices_a_preview_tries() {
        let game = game();
        let mut draft = new_draft(&game, 1).unwrap();
        choose(
            &game,
            &mut draft,
            "name",
            &Request::Text {
                text: "Vale".into(),
            },
        )
        .unwrap();
        // The steps the engine counts, never time, so the same on every computer
        let steps = |tried: usize| {
            let requests: Vec<Request> = ["bell", "comb", "die"]
                .iter()
                .cycle()
                .take(tried)
                .map(|t| Request::Picked {
                    chosen: vec![(*t).to_string()],
                })
                .collect();
            let mut metered = crate::budget::start(u64::MAX / 2);
            let tried = previews(&game, &draft, "trinket", &requests).unwrap();
            assert!(tried.iter().all(Option::is_some));
            metered.end().used
        };
        let one = steps(1);
        let ten = steps(10);
        // The draft is worked out again for each, but its 150 wares, of 40
        // values, are made once for them all: made each time, ten took five
        // and a half times one
        assert!(ten < 3 * one, "one choice took {one} steps, and ten {ten}");
    }

    #[test]
    fn an_option_judged_is_no_part_of_the_characters_world() {
        let game = game();
        let mut draft = new_draft(&game, 1).unwrap();
        choose(
            &game,
            &mut draft,
            "name",
            &Request::Text {
                text: "Vale".into(),
            },
        )
        .unwrap();
        let w = work(&game, &draft).unwrap();
        let process = w.process;
        let StepKind::Choose(kit) = &process.steps[2].kind else {
            panic!("the kit is a choose step");
        };
        let made = stand_ins(&game, kit).unwrap();
        let trial = with_stand_ins(&w.world, &made);
        // Found by id, as `this.option`, but not among its entities
        let (_, first) = options_in(&game, &made).next().unwrap();
        assert_eq!(
            trial.entity(first).unwrap().definition.as_deref(),
            Some("ware_0")
        );
        assert_eq!(trial.entities.len(), w.world.entities.len());
        assert!(trial.entities.iter().all(|e| e.id != first));
    }
}
