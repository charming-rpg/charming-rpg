//! Commanded entities: one whose type has `commanded_by` takes its actions,
//! turns and Prompts by the seat playing its commander, which still plays
//! one entity (see Commanded entities in docs/dsl/maps.md).

use charming_rpg_dsl::model::GameDefinition;

use crate::eval::{Eval, Scope};
use crate::world::{EntityId, Value, World};

/// How many commanders are followed to find a seat. A loop, or a longer
/// chain, means nobody commands it.
pub(crate) const MAX_CHAIN: usize = 4;

/// Whether a game has any commanded entities at all, so nothing is worked
/// out in one which has none.
fn commands_anything(game: &GameDefinition) -> bool {
    game.entity_types.iter().any(|t| t.commanded_by.is_some())
}

/// Who gives an entity its orders: what its type's `commanded_by` reads as,
/// if that is another entity which exists. One which cannot be worked out
/// gives none, as nobody can then be said to command it.
pub(crate) fn commander_of(game: &GameDefinition, world: &World, id: EntityId) -> Option<EntityId> {
    let entity = world.entity(id)?;
    let by = game.commanded_by_of(&entity.entity_type)?;
    match Eval::new(game, world).eval(by, &Scope::of_self(Some(id))) {
        Ok(Value::Entity(c)) if c != id && world.entity(c).is_some() => Some(c),
        _ => None,
    }
}

/// What a seat plays which commands `id`, through up to `MAX_CHAIN`
/// commanders. None for what a seat plays itself.
pub(crate) fn played_commander(
    game: &GameDefinition,
    world: &World,
    id: EntityId,
) -> Option<EntityId> {
    if !commands_anything(game) {
        return None;
    }
    commander_among(game, world, &world.played(), id)
}

/// As `played_commander`, given what the seats play, for each of many.
fn commander_among(
    game: &GameDefinition,
    world: &World,
    played: &[EntityId],
    id: EntityId,
) -> Option<EntityId> {
    if played.contains(&id) {
        return None;
    }
    let mut at = id;
    for _ in 0..MAX_CHAIN {
        let next = commander_of(game, world, at)?;
        if played.contains(&next) {
            return Some(next);
        }
        if next == id {
            return None;
        }
        at = next;
    }
    None
}

/// What `played` commands, directly or through others, in entity order.
pub(crate) fn commanded_by(
    game: &GameDefinition,
    world: &World,
    played: EntityId,
) -> Vec<EntityId> {
    if !commands_anything(game) {
        return Vec::new();
    }
    let seats = world.played();
    world
        .things()
        .filter(|e| commander_among(game, world, &seats, e.id) == Some(played))
        .map(|e| e.id)
        .collect()
}

/// Every entity a seat controls: what each seat plays, in seat order, then
/// what each commands. Reactions are offered to these, and the rules leave
/// their turns to their seats.
pub(crate) fn controlled(game: &GameDefinition, world: &World) -> Vec<EntityId> {
    let played = world.played();
    let mut out = played.clone();
    if !commands_anything(game) {
        return out;
    }
    // Who commands each thing is worked out once, not once for each seat
    let commanders: Vec<(EntityId, EntityId)> = world
        .things()
        .filter_map(|e| Some((e.id, commander_among(game, world, &played, e.id)?)))
        .collect();
    for p in &played {
        for (id, _) in commanders.iter().filter(|(_, by)| by == p) {
            if !out.contains(id) {
                out.push(*id);
            }
        }
    }
    out
}

/// The companions of `id`: what it commands directly, of the types which go
/// with whoever commands them, in entity order (see Companions in
/// docs/engine/characters.md).
pub(crate) fn companions_of(game: &GameDefinition, world: &World, id: EntityId) -> Vec<EntityId> {
    world
        .things()
        .filter(|e| game.is_companion(&e.entity_type))
        .filter(|e| commander_of(game, world, e.id) == Some(id))
        .map(|e| e.id)
        .collect()
}
