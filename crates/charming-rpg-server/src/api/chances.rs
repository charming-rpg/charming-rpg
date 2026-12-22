//! The chances of dice, for the GM (see The dice pool builder in MVP44.md):
//! the world's dice, a pool's chances, and the chances of a roll made.
//! Counting is the engine's, kept by `Worlds::chances`; nothing here is
//! game state, nor on the Timeline.

use std::sync::Arc;

use super::Json;
use super::extract::{Gm, Queried, WorldRole};
use axum::extract::State;
use serde::{Deserialize, Serialize};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::dice::{Dice, Face};
use charming_rpg_engine::chances::{AtTotal, DiceTable, Part, Report, Uncountable, pool_of};
use charming_rpg_engine::timeline::EntryKind;

use super::{Answer, ApiError, blocking, on_world};
use crate::worlds::Worlds;

/// The longest notation the builder sends.
pub(super) const MAX_NOTATION: usize = 200;

/// A die the game declares, for the builder's buttons.
#[derive(Serialize)]
pub(super) struct DieShown {
    name: String,
    label: String,
    faces: Vec<Face>,
}

/// A symbol the game declares, by its name and label.
#[derive(Serialize)]
pub(super) struct SymbolShown {
    name: String,
    label: String,
}

/// What the builder offers in a world: its game system, and its dice and
/// symbols.
#[derive(Serialize)]
pub(super) struct WorldDice {
    system: String,
    dice: Vec<DieShown>,
    symbols: Vec<SymbolShown>,
}

pub(super) async fn world_dice(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
) -> Answer<WorldDice> {
    on_world(worlds, world, |g| {
        let game = g.definition();
        Ok(Json(WorldDice {
            system: game.system.id.clone(),
            // Not one only the rules throw (see Dice in docs/dsl/dice.md)
            dice: game
                .dice
                .iter()
                .filter(|d| d.tray)
                .map(|d| DieShown {
                    name: d.name.clone(),
                    label: d.label.clone().unwrap_or_else(|| d.name.clone()),
                    faces: d.faces.clone(),
                })
                .collect(),
            symbols: game
                .symbols
                .iter()
                .map(|s| SymbolShown {
                    name: s.name.clone(),
                    label: s.label().to_string(),
                })
                .collect(),
        }))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ChancesQuery {
    /// Dice notation, e.g. `2d20kh1` or `3d[ability] + 2d[difficulty]`.
    dice: String,
    /// Two symbols, one less the other, e.g. `success,failure`.
    #[serde(default)]
    less: Option<String>,
}

/// Two symbols, one less the other, from `less`.
fn less_of(less: Option<&str>) -> Result<Option<(String, String)>, ApiError> {
    let Some(text) = less.filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    match text.split(',').map(str::trim).collect::<Vec<_>>()[..] {
        [one, other] if !one.is_empty() && !other.is_empty() => {
            Ok(Some((one.to_string(), other.to_string())))
        }
        _ => Err(ApiError::bad_request(
            "`less` is two symbols, one less the other, e.g. `less=success,failure`",
        )),
    }
}

fn uncountable(e: &Uncountable) -> ApiError {
    ApiError::unprocessable(e.to_string())
}

/// Counts `parts` with `table`, away from the world, kept by the server.
async fn report(
    worlds: Arc<Worlds>,
    parts: Vec<Part>,
    table: DiceTable,
    fixed: Decimal,
    less: Option<(String, String)>,
    thrown: Option<Decimal>,
) -> Result<(Report, Option<AtTotal>), ApiError> {
    // A symbol the game does not declare is a mistake; one it declares
    // which these dice cannot show counts nothing.
    if let Some((one, other)) = &less {
        for s in [one, other] {
            if !table.symbols.contains(s) {
                return Err(ApiError::bad_request(format!(
                    "the game has no symbol `{s}`; it has {}",
                    if table.symbols.is_empty() {
                        "none".to_string()
                    } else {
                        table.symbols.join(", ")
                    }
                )));
            }
        }
    }
    blocking(move || {
        let chances = worlds
            .chances(&parts, &table)
            .map_err(|e| uncountable(&e))?;
        // Given only when the dice show either symbol.
        let less = less
            .as_ref()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .filter(|(a, b)| chances.symbols.iter().any(|s| s == a || s == b));
        let at = thrown.map(|t| Report::at(&chances, fixed, t));
        Ok((Report::of(&chances, fixed, less), at))
    })
    .await
}

pub(super) async fn world_chances(
    State(worlds): State<Arc<Worlds>>,
    WorldRole { path: world, .. }: WorldRole<Gm>,
    Queried(query): Queried<ChancesQuery>,
) -> Answer<Report> {
    if query.dice.len() > MAX_NOTATION {
        return Err(ApiError::bad_request(format!(
            "dice notation is at most {MAX_NOTATION} characters"
        )));
    }
    let dice = Dice::parse(&query.dice).map_err(ApiError::bad_request)?;
    let less = less_of(query.less.as_deref())?;
    let table = on_world(Arc::clone(&worlds), world, |g| {
        Ok(DiceTable::of(Some(g.definition())))
    })
    .await?;
    let parts = vec![Part {
        dice,
        negative: false,
    }];
    let (report, _) = report(worlds, parts, table, Decimal::ZERO, less, None).await?;
    Ok(Json(report))
}

/// The chances of a roll made, with what it threw marked.
#[derive(Serialize)]
pub(super) struct RollChances {
    /// The roll's name in its block, e.g. `attack`.
    name: String,
    /// Its total, and the chance of at least and at most it.
    thrown: AtTotal,
    #[serde(flatten)]
    report: Report,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RollQuery {
    #[serde(default)]
    less: Option<String>,
}

pub(super) async fn roll_chances(
    State(worlds): State<Arc<Worlds>>,
    WorldRole {
        path: (world, entry),
        ..
    }: WorldRole<Gm, (String, u64)>,
    Queried(query): Queried<RollQuery>,
) -> Answer<RollChances> {
    let less = less_of(query.less.as_deref())?;
    let (name, pool, total, table) = on_world(Arc::clone(&worlds), world, move |g| {
        let found = g.find_entry(entry)?;
        let Some(EntryKind::Roll { name, record, .. }) = found.as_ref().map(|e| &e.kind) else {
            return Err(ApiError::not_found(format!(
                "there is no roll at entry {entry} of the Timeline"
            )));
        };
        let pool = pool_of(record).ok_or_else(|| {
            ApiError::not_found(format!("the roll at entry {entry} threw no dice"))
        })?;
        Ok((
            name.clone(),
            pool,
            record.total,
            DiceTable::of(Some(g.definition())),
        ))
    })
    .await?;
    let (report, at) = report(worlds, pool.parts, table, pool.fixed, less, Some(total)).await?;
    let thrown = at.ok_or_else(|| ApiError::failed("the roll's total was not marked"))?;
    Ok(Json(RollChances {
        name,
        thrown,
        report,
    }))
}
