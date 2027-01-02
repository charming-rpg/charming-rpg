//! A map as the language writes it: what a world's map is now, written back
//! as a `map` block, so a map changed in play can become a scenario's (see
//! Exporting a map in docs/engine/maps.md).
//!
//! It writes what a map's geometry holds: its grid, light, fog, entries,
//! walls, terrain, regions and sites. Its layers and triggers hold expressions,
//! which a world does not keep as text, and its doors are entities, so they
//! are left for the scenario to keep as it has them. A trigger made on the
//! page holds only what Add a trigger chose, and is written by
//! `trigger_block` where a scenario can say the same.

use crate::chosen::{Does, type_of_who};
use crate::expr::{Expr, ExprKind};
use crate::geometry::{Area, Grid, Orientation, Point, WallLine};
use crate::model::{
    Coverage, FogMode, GameDefinition, MapDef, TriggerDef, TriggerOn, TriggerRepeat, TriggerWhere,
};

/// A `map` block for the map `key`, of type `entity_type`, with `name`, as
/// its geometry is now, formatted as `charming-rpg fmt` would.
pub fn map_block(key: &str, entity_type: &str, name: Option<&str>, def: &MapDef) -> String {
    map_block_with(key, entity_type, name, def, &[])
}

/// A `map` block as `map_block` writes it, with `triggers`, each a
/// `trigger` block as `trigger_block` writes one, after its regions.
pub fn map_block_with(
    key: &str,
    entity_type: &str,
    name: Option<&str>,
    def: &MapDef,
    triggers: &[String],
) -> String {
    let mut out = format!("map \"{key}\" {{\n");
    line(&mut out, "type", entity_type);
    if let Some(name) = name {
        line(&mut out, "name", &quoted(name));
    }
    match &def.grid {
        Grid::Square {
            columns,
            rows,
            scale,
        } => {
            line(&mut out, "grid", "\"square\"");
            line(&mut out, "columns", &columns.to_string());
            line(&mut out, "rows", &rows.to_string());
            line(&mut out, "scale", &scale.to_string());
        }
        Grid::Hex {
            columns,
            rows,
            scale,
            orientation,
        } => {
            line(&mut out, "grid", "\"hex\"");
            line(&mut out, "columns", &columns.to_string());
            line(&mut out, "rows", &rows.to_string());
            line(&mut out, "scale", &scale.to_string());
            let way = match orientation {
                Orientation::Flat => "\"flat\"",
                Orientation::Pointy => "\"pointy\"",
            };
            line(&mut out, "orientation", way);
        }
        Grid::Measured {
            width,
            height,
            step,
        } => {
            line(&mut out, "grid", "\"measured\"");
            line(&mut out, "width", &width.to_string());
            line(&mut out, "height", &height.to_string());
            line(&mut out, "step", &step.to_string());
        }
    }
    line(&mut out, "ambient", &def.ambient.to_string());
    let fog = match def.fog {
        FogMode::Off => "\"off\"",
        FogMode::Manual => "\"manual\"",
        FogMode::Sight => "\"sight\"",
    };
    line(&mut out, "fog", fog);
    if !def.tilesets.is_empty() {
        line(
            &mut out,
            "tilesets",
            &list(def.tilesets.iter().map(|s| quoted(s))),
        );
    }
    if let Some(base) = &def.base {
        line(&mut out, "base", &quoted(base));
    }
    if let Some(look) = &def.wall_look {
        line(&mut out, "wall_look", &quoted(look));
    }
    for entry in &def.entries {
        out.push_str("\n  entry {\n");
        if let Some(from) = &entry.from {
            inner(&mut out, "from", from);
        }
        inner(&mut out, "at", &point(entry.at));
        out.push_str("  }\n");
    }
    for wall in &def.walls {
        out.push_str("\n  wall {\n");
        inner(&mut out, "points", &line_hcl(&wall.line));
        inner(
            &mut out,
            "stops",
            &list(wall.stops.iter().map(|s| quoted(s))),
        );
        if let Some(look) = &wall.look {
            inner(&mut out, "look", &quoted(look));
        }
        out.push_str("  }\n");
    }
    for terrain in &def.terrain {
        out.push_str(&format!("\n  terrain \"{}\" {{\n", terrain.name));
        if let Some(label) = &terrain.label {
            inner(&mut out, "label", &quoted(label));
        }
        if let Some(color) = &terrain.color {
            inner(&mut out, "color", &quoted(color));
        }
        if let Some(ground) = &terrain.ground {
            inner(&mut out, "ground", &quoted(ground));
        }
        covers(&mut out, &terrain.covers);
        out.push_str("  }\n");
    }
    for ground in &def.grounds {
        out.push_str(&format!("\n  ground \"{}\" {{\n", ground.name));
        covers(&mut out, &ground.covers);
        out.push_str("  }\n");
    }
    for region in &def.regions {
        out.push_str(&format!("\n  region \"{}\" {{\n", region.name));
        if let Some(label) = &region.label {
            inner(&mut out, "label", &quoted(label));
        }
        covers(&mut out, &region.covers);
        if !region.visible {
            inner(&mut out, "visible", "false");
        }
        out.push_str("  }\n");
    }
    for site in &def.sites {
        out.push_str(&format!("\n  site \"{}\" {{\n", site.name));
        inner(&mut out, "at", &point(site.at));
        inner(&mut out, "to", &site.to);
        if site.icon != "pin" {
            inner(&mut out, "icon", &quoted(&site.icon));
        }
        if let Some(label) = &site.label {
            inner(&mut out, "label", &quoted(label));
        }
        if let Some(note) = &site.note {
            inner(&mut out, "note", &quoted(note));
        }
        if site.found {
            inner(&mut out, "found", "true");
        }
        if !site.visible {
            inner(&mut out, "visible", "false");
        }
        out.push_str("  }\n");
    }
    for trigger in triggers {
        out.push('\n');
        for text in trigger.lines() {
            out.push_str(&format!("  {text}\n"));
        }
    }
    out.push_str("}\n");
    crate::fmt::format(&out)
}

/// A trigger made on the page, with **Add a trigger**, as a map's `trigger`
/// block, or why a scenario cannot say the same, in a GM's words: one on
/// cells, around a token, for one character with no key, or on something
/// done or seen names what a scenario does not, so it is left out (see
/// Exporting a map in docs/engine/maps.md). One chosen is named by its key, from
/// `key_of`; what it does is written as its `effect` block, each value
/// left at its default in `game` left out.
pub fn trigger_block(
    trigger: &TriggerDef,
    game: &GameDefinition,
    key_of: impl Fn(u64) -> Option<String>,
) -> Result<String, String> {
    trigger_block_on(trigger, game, key_of, None)
}

/// A trigger as `trigger_block` writes it, but for one on cells, which is
/// put on the area of `region`, a region made of those cells, if one is given.
pub fn trigger_block_on(
    trigger: &TriggerDef,
    game: &GameDefinition,
    key_of: impl Fn(u64) -> Option<String>,
    region: Option<&str>,
) -> Result<String, String> {
    let place = match &trigger.place {
        Some(TriggerWhere::Region(region)) if is_identifier(region) => format!("region.{region}"),
        Some(TriggerWhere::Region(region)) => {
            return Err(format!(
                "it is on the area `{region}`, which a scenario cannot name"
            ));
        }
        Some(TriggerWhere::Cells(_)) => match region {
            Some(region) if is_identifier(region) => format!("region.{region}"),
            _ => {
                return Err(
                    "it is on cells, and a scenario's is on an area: mark them with Areas, and add it there"
                        .into(),
                );
            }
        },
        Some(TriggerWhere::Around { .. }) => {
            return Err("it goes where a token goes, which is written in the text".into());
        }
        Some(TriggerWhere::Area(_)) | None => {
            return Err("it is on something done or seen, which is written in the text".into());
        }
    };
    let who = match (trigger.who_entity, trigger.who.as_ref()) {
        (Some(id), _) => match key_of(id) {
            Some(key) if is_identifier(&key) => Some(format!("each == entity.{key}")),
            _ => {
                return Err(
                    "it is for one character alone, who has no name in the scenario, which is written in the text"
                        .into(),
                );
            }
        },
        (None, Some(who)) => match type_of_who(who) {
            Some(ty) => Some(format!("is_a(each, entity_type.{ty})")),
            None => {
                return Err(
                    "it says more than Add a trigger can, which is written in the text".into(),
                );
            }
        },
        (None, None) => None,
    };
    let Some(does) = Does::of(&trigger.effects) else {
        return Err("it says more than Add a trigger can, which is written in the text".into());
    };
    if trigger.target_entity.is_some()
        || trigger.target.is_some()
        || trigger.action.is_some()
        || trigger.when.is_some()
        || trigger.message.is_some()
    {
        return Err("it says more than Add a trigger can, which is written in the text".into());
    }
    let remind = match trigger.remind.as_ref().map(|e| &e.kind) {
        None => None,
        Some(ExprKind::String(text)) => Some(quoted(text)),
        Some(_) => return Err("its note is worked out, which is written in the text".into()),
    };
    let on = match trigger.on {
        TriggerOn::Enter => "enter",
        TriggerOn::Leave => "leave",
        TriggerOn::Stop => "stop",
        TriggerOn::Step => "step",
        TriggerOn::Turn => "turn",
        TriggerOn::TurnEnd => "turn_end",
        TriggerOn::Sees | TriggerOn::Action | TriggerOn::Appear => {
            return Err("it is on something done or seen, which is written in the text".into());
        }
    };
    let mut out = format!("trigger \"{}\" {{\n", trigger.name);
    if let Some(label) = &trigger.label {
        line(&mut out, "label", &quoted(label));
    }
    line(&mut out, "on", &quoted(on));
    line(&mut out, "where", &place);
    if let Some(who) = who {
        line(&mut out, "who", &who);
    }
    match trigger.repeat {
        TriggerRepeat::Once => {}
        TriggerRepeat::Each => line(&mut out, "repeat", "\"each\""),
        TriggerRepeat::EachEntity => line(&mut out, "repeat", "\"each_entity\""),
        TriggerRepeat::EachTurn => line(&mut out, "repeat", "\"each_turn\""),
    }
    if !trigger.enabled {
        line(&mut out, "enabled", "false");
    }
    if let Some(remind) = remind {
        line(&mut out, "remind", &remind);
    }
    if trigger.stop {
        line(&mut out, "stop", "true");
    }
    if let Some(does) = does {
        // A value left at its default is not written
        let at_default = |event: &str, name: &str, value: &Expr| {
            game.event(event)
                .and_then(|e| e.params.iter().find(|p| p.name == name))
                .and_then(|p| p.default.as_ref())
                .is_some_and(|d| d.kind == value.kind)
        };
        let event = match &does {
            Does::Event { event, .. } => event.clone(),
            _ => String::new(),
        };
        out.push('\n');
        out.push_str(&does.hcl("  ", |name, value| at_default(&event, name, value)));
    }
    out.push_str("}\n");
    Ok(out)
}

/// Whether a name can follow `region.` as it is.
fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn line(out: &mut String, name: &str, value: &str) {
    out.push_str(&format!("  {name} = {value}\n"));
}

fn inner(out: &mut String, name: &str, value: &str) {
    out.push_str(&format!("    {name} = {value}\n"));
}

fn covers(out: &mut String, covers: &Coverage) {
    match covers {
        Coverage::Cells(cells) => inner(out, "cells", &list(compact(cells).into_iter())),
        Coverage::Area(area) => inner(out, "area", &shape(area)),
    }
}

/// Cells written as few entries as is easy: each run along a row, and runs
/// of the same columns on rows one after another, as one `rect`; a lone cell
/// as a `point`. Whole cells only, as a `rect`'s corners are, in order of
/// row, then column, so the same cells always read the same.
fn compact(cells: &[Point]) -> Vec<String> {
    type N = crate::decimal::Decimal;
    let whole = |n: N| n.thousandths() % 1000 == 0;
    let (mut grid, mut odd): (Vec<Point>, Vec<Point>) = cells
        .iter()
        .copied()
        .partition(|p| whole(p.x) && whole(p.y));
    grid.sort_by_key(|p| (p.y, p.x));
    grid.dedup();
    let next = |n: N| N::from_thousandths(n.thousandths() + 1000);
    // Runs along a row: (y, first x, last x)
    let mut runs: Vec<(N, N, N)> = Vec::new();
    for p in grid {
        match runs.last_mut() {
            Some((y, _, last)) if *y == p.y && p.x == next(*last) => *last = p.x,
            _ => runs.push((p.y, p.x, p.x)),
        }
    }
    // Rows one after another with the same columns: (x0, x1, y0, y1)
    let mut rects: Vec<(N, N, N, N)> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut now: Vec<usize> = Vec::new();
    let mut row: Option<N> = None;
    for (y, x0, x1) in runs {
        if row != Some(y) {
            open = std::mem::take(&mut now);
            row = Some(y);
        }
        let above = open
            .iter()
            .copied()
            .find(|i| rects[*i].0 == x0 && rects[*i].1 == x1 && next(rects[*i].3) == y);
        match above {
            Some(i) => {
                rects[i].3 = y;
                now.push(i);
            }
            None => {
                rects.push((x0, x1, y, y));
                now.push(rects.len() - 1);
            }
        }
    }
    let mut out: Vec<String> = rects
        .into_iter()
        .map(|(x0, x1, y0, y1)| {
            if x0 == x1 && y0 == y1 {
                point(Point::new(x0, y0))
            } else {
                format!(
                    "rect({}, {})",
                    point(Point::new(x0, y0)),
                    point(Point::new(x1, y1))
                )
            }
        })
        .collect();
    odd.dedup();
    out.extend(odd.into_iter().map(point));
    out
}

fn point(p: Point) -> String {
    format!("point({}, {})", p.x, p.y)
}

fn shape(area: &Area) -> String {
    match *area {
        Area::Circle { centre, radius } => format!("circle({}, {radius})", point(centre)),
        Area::Ring {
            centre,
            outer,
            inner,
        } => format!("ring({}, {outer}, {inner})", point(centre)),
        Area::Square {
            centre,
            side,
            start,
        } => {
            let start = start.map_or_else(String::new, |at| format!(", {}", point(at)));
            format!("square({}, {side}{start})", point(centre))
        }
        Area::Line { from, to, width } => {
            format!("line({}, {}, {width})", point(from), point(to))
        }
        Area::Cone {
            from,
            towards,
            length,
            spread,
        } => format!(
            "cone({}, {}, {length}, {spread})",
            point(from),
            point(towards)
        ),
    }
}

fn list(items: impl Iterator<Item = String>) -> String {
    format!("[{}]", items.collect::<Vec<_>>().join(", "))
}

/// A string as the language writes one: `"` and `\` escaped, and `${` and
/// `%{` doubled so they are not read as templates.
pub(crate) fn quoted(text: &str) -> String {
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace("${", "$${")
        .replace("%{", "%%{");
    format!("\"{escaped}\"")
}

/// Where a door runs, as an entity's `at` writes it: its corners, or the
/// edges of hex cells.
pub fn line_hcl(line: &WallLine) -> String {
    match line {
        WallLine::Points(corners) => list(corners.iter().map(|p| point(*p))),
        WallLine::Edges(edges) => list(
            edges
                .iter()
                .map(|e| format!("[{}, {}, {}]", e.q, e.r, e.side)),
        ),
    }
}
