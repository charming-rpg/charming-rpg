//! Entities a scenario holds in the slots and containers of its definitions.

use super::*;

/// Each scenario entity made from a definition which `holds` things gets an
/// entity for each, just after it, in that slot or container: keyed by its
/// own key, the holder and a number, e.g. `goblin_1_main_hand_1`. A slot or
/// container the scenario puts something in itself is left as it says (see
/// Definitions in docs/dsl/definitions.md).
pub fn equip_entities(game: &mut GameDefinition) {
    let mut out: Vec<EntityDef> = Vec::with_capacity(game.entities.len());
    let placed: Vec<(String, String)> = game
        .entities
        .iter()
        .filter_map(|e| Some((e.location.clone()?, e.holder.clone()?)))
        .collect();
    let keys: std::collections::BTreeSet<String> =
        game.entities.iter().map(|e| e.key.clone()).collect();
    for e in std::mem::take(&mut game.entities) {
        let holds = e
            .definition
            .as_deref()
            .and_then(|d| game.definition(d))
            .map(|d| d.holds.clone())
            .unwrap_or_default();
        let key = e.key.clone();
        let span = e.span;
        out.push(e);
        for (holder, definitions) in holds {
            if placed.iter().any(|(l, h)| *l == key && *h == holder) {
                continue;
            }
            for (i, d) in definitions.iter().enumerate() {
                let Some(def) = game.definition(d) else {
                    continue;
                };
                let made = format!("{key}_{holder}_{}", i + 1);
                if keys.contains(&made) {
                    continue;
                }
                out.push(EntityDef {
                    abilities: Vec::new(),
                    abilities_learnt: Vec::new(),
                    holder: Some(holder.clone()),
                    key: made,
                    entity_type: def.entity_type.clone(),
                    definition: Some(d.clone()),
                    display_name: None,
                    description: None,
                    location: Some(key.clone()),
                    at: None,
                    line: None,
                    facing: 0,
                    map_block: false,
                    map: None,
                    values: Vec::new(),
                    choices: None,
                    learnt: Vec::new(),
                    span,
                });
            }
        }
    }
    game.entities = out;
}
