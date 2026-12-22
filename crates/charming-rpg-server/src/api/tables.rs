//! Random tables: the GM lists those to roll on, and rolls one, in the open
//! or secretly (see Random tables in docs/API.md, and in DSL.md).

use std::sync::Arc;

use axum::extract::State;
use charming_rpg_dsl::wire::Wire;
use serde::Deserialize;

use super::Json;
use super::extract::{Gm, WorldRole};
use super::{Answer, Sent, on_world};
use crate::worlds::Worlds;

/// How the GM rolls on a table.
#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct RollRequest {
    /// Whether only the GM sees the roll and what it chose.
    #[serde(default)]
    secret: bool,
}

/// The random tables the GM may roll on, by label: each with its `name`,
/// `label` and `dice`.
pub(super) async fn tables(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, |g| {
        Ok(Json(serde_json::json!({ "tables": g.random_tables() })))
    })
    .await
}

/// The GM rolls on a random table. It answers as an action does, and once
/// accepted with `rolled`: the `total`, the `key` of the row chosen, the
/// `row` as content reads it, `said`, how it is said, and `encounters`, the
/// prepared encounters the row names, for the GM to start.
pub(super) async fn roll_table(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, table),
        ..
    }: WorldRole<Gm, (String, String)>,
    Sent(request): Sent<RollRequest>,
) -> Answer<serde_json::Value> {
    on_world(worlds, world, move |g| {
        let outcome = g.roll_table(&table, request.secret)?;
        let rolled = match &outcome {
            charming_rpg_engine::Outcome::Accepted { tick } => g.table_rolled(*tick)?,
            _ => None,
        };
        let mut answer = serde_json::to_value(&outcome).unwrap_or_default();
        if let (serde_json::Value::Object(fields), Some(roll)) = (&mut answer, rolled)
            && let Some(t) = roll.table
        {
            // Every row the roll chose, the first and then those it went on
            // to roll on other tables
            let chain = t.chain();
            let mut encounters = Vec::new();
            for t in &chain {
                for e in g.row_encounters(t) {
                    if !encounters.contains(&e) {
                        encounters.push(e);
                    }
                }
            }
            let then: Vec<serde_json::Value> = chain
                .iter()
                .skip(1)
                .map(|t| {
                    serde_json::json!({
                        "table": t.table,
                        "label": g.table_label(&t.table),
                        "total": t.total,
                        "key": t.key,
                        "row": Wire(&t.row),
                        "said": t.said,
                    })
                })
                .collect();
            fields.insert(
                "rolled".into(),
                serde_json::json!({
                    "total": roll.total,
                    "key": t.key,
                    "row": Wire(&t.row),
                    "said": t.said,
                    "then": then,
                    "encounters": encounters,
                }),
            );
        }
        Ok(Json(answer))
    })
    .await
}
