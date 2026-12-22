//! Maps, `space` and `token`: what needs the whole game to check (see
//! Maps in docs/engine/maps.md).

use std::collections::{BTreeMap, BTreeSet};

use super::Checker;
use super::shapes::{Kind, Scope, Shape, scope_with_self};
use crate::diag::{Diagnostic, Span, closest};
use crate::expr::{Expr, ExprKind};
use crate::geometry::{Grid, Point, WallLine};
use crate::load::is_colour;
use crate::model::{
    BarDef, EntityDef, MAX_ENTITIES_ON_MAP, MAX_LAYERS, MAX_MAP_SIDE, MAX_MARKS, MAX_SENSES,
    MAX_SITES, MAX_WALLS, MAX_ZONES, MapDef, STOPS_MOVE, STOPS_SENSES, TokenDef, TriggerDef,
    TriggerWhere, ZoneDef,
};

impl Checker<'_> {
    pub(super) fn check_space(&mut self) {
        let game = self.game;
        let Some(space) = &game.system.space else {
            return;
        };
        if space.senses.len() > MAX_SENSES {
            self.error(
                space.span,
                format!("a game system can have at most {MAX_SENSES} senses"),
            );
        }
        let mut seen = BTreeMap::new();
        for s in &space.senses {
            if let Some(first) = seen.insert(s.name.as_str(), s.span) {
                self.diags.push(
                    self.game
                        .sources
                        .defined_twice("sense", &s.name, s.span, first),
                );
            }
        }
        if let Some(e) = &space.fog_group {
            self.expr(e, &scope_with_self(Shape::Unknown));
        }
    }

    /// The names of what can be stopped, and of the senses.
    fn sense_names(&self) -> Vec<String> {
        self.game.senses().into_iter().map(|s| s.name).collect()
    }

    pub(super) fn check_sense(&mut self, span: Option<Span>, name: &str) {
        let senses = self.sense_names();
        if senses.iter().any(|s| s == name) {
            return;
        }
        let mut d = Diagnostic::new(span, format!("unknown sense `{name}`"));
        if let Some(c) = closest(name, senses.iter().map(String::as_str)) {
            d = d.with_help(format!("did you mean `{c}`?"));
        } else {
            d = d.with_help(format!(
                "declare it in the system's `space` block, or use one of {}",
                senses.join(", ")
            ));
        }
        self.diags.push(d);
    }

    fn check_stop(&mut self, span: Option<Span>, name: &str) {
        if name != STOPS_MOVE && name != STOPS_SENSES {
            self.check_sense(span, name);
        }
    }

    pub(super) fn check_tokens(&mut self) {
        let game = self.game;
        for t in &game.entity_types {
            if let Some(token) = &t.token {
                self.check_token(&t.name, token);
            }
            if let Some(stops) = t.barrier.as_ref().and_then(|b| b.stops.as_ref()) {
                let scope = scope_with_self(Shape::Entity(t.name.clone()));
                self.check_stops_expr(stops, &scope);
            }
            if let Some(locked) = t.barrier.as_ref().and_then(|b| b.locked.as_ref()) {
                let scope = scope_with_self(Shape::Entity(t.name.clone()));
                self.expr(locked, &scope);
            }
            if let Some(zone) = &t.zone {
                let scope = scope_with_self(Shape::Entity(t.name.clone()));
                self.check_zone(scope, zone);
            }
            // What it cannot have: statuses (see Immunity in docs/dsl/statuses.md).
            if let Some(given) = &t.immune_to {
                let scope = scope_with_self(Shape::Entity(t.name.clone()));
                let shape = self.expr(given, &scope);
                if !matches!(
                    shape,
                    Shape::Value(Kind::List) | Shape::AnyOf(_) | Shape::Unknown
                ) {
                    self.error(
                        given.span,
                        format!(
                            "`immune_to` must give statuses, e.g. `self.IMMUNE` or `[status.poisoned]`, but this is {}",
                            shape.describe()
                        ),
                    );
                }
            }
            // Whether it can act: a condition of `self` (see Who cannot act in docs/dsl/entity-types.md).
            if let Some(acts) = &t.acts {
                let scope = scope_with_self(Shape::Entity(t.name.clone()));
                self.condition(acts, &scope, "`acts`");
            }
            // A companion goes with its commander, which it names in an
            // attribute of its own (see Companions in docs/dsl/maps.md)
            if t.companion && self.game.companion_attribute(&t.name).is_none() {
                self.diags.push(
                    Diagnostic::new(
                        t.span,
                        format!(
                            "`{}` is a `companion`, so its `commanded_by` must be an attribute of its own, such as `self.OWNER`",
                            t.name
                        ),
                    )
                    .with_help("a library character carries a companion and makes it again by setting that attribute to its character"),
                );
            }
            // Who commands it: an entity, or `null` (see Zones in docs/dsl/maps.md).
            if let Some(by) = &t.commanded_by {
                let scope = scope_with_self(Shape::Entity(t.name.clone()));
                let shape = self.expr(by, &scope);
                if !matches!(shape, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown) {
                    self.error(
                        by.span,
                        format!(
                            "`commanded_by` must be an entity, but this is {}",
                            shape.describe()
                        ),
                    );
                }
            }
        }
    }

    /// A zone, with `self` its bearer: an entity of the type declaring it,
    /// or a status's target, with its `instance` and `source` (see
    /// Zones in docs/dsl/maps.md).
    pub(super) fn check_zone(&mut self, mut scope: Scope, zone: &ZoneDef) {
        if let Some(stops) = &zone.stops {
            self.check_stops_expr(stops, &scope);
        }
        if let Some(terrain) = &zone.terrain {
            let shape = self.expr(terrain, &scope);
            if !matches!(shape, Shape::Value(Kind::List) | Shape::Unknown) {
                self.error(
                    terrain.span,
                    format!(
                        "a zone's `terrain` must be a list of names, but this is {}",
                        shape.describe()
                    ),
                );
            }
        }
        let shape = self.expr(&zone.area, &scope);
        if !matches!(
            shape,
            Shape::Value(Kind::Area | Kind::List)
                | Shape::Block(crate::model::BlockKind::Region)
                | Shape::Unknown
        ) {
            self.diags.push(
                Diagnostic::new(
                    zone.area.span,
                    format!(
                        "a zone's `area` must be an area or a region, or a list of them, but this is {}",
                        shape.describe()
                    ),
                )
                .with_help("e.g. `circle(self, 15)`, `along(self, 10)` for a wall, or `region.pit`"),
            );
        }
        let mut each = scope.clone();
        each.insert("each".into(), Shape::Unknown);
        self.condition(&zone.who, &each, "`who`");
        if let Some(visible) = &zone.visible {
            let mut viewer = scope.clone();
            viewer.insert("viewer".into(), Shape::Unknown);
            self.condition(visible, &viewer, "`visible`");
        }
        let mut trigger = match self.trigger_shape(None) {
            Shape::Fields(fields) => fields,
            _ => Default::default(),
        };
        trigger.insert("entity".into(), Shape::Unknown);
        trigger.insert("action".into(), Shape::Unknown);
        scope.insert("trigger".into(), Shape::Fields(trigger));
        for t in &zone.triggers {
            if let Some(when) = &t.when {
                self.condition(when, &scope, "`when`");
            }
            if let Some(remind) = &t.remind {
                self.expr(remind, &scope);
            }
            if let Some(message) = &t.message {
                self.expr(message, &scope);
            }
            let mut scope = scope.clone();
            self.calls(&t.effects, &mut scope, false, None);
            self.effects(&t.effects, &scope);
        }
    }

    fn check_token(&mut self, type_name: &str, token: &TokenDef) {
        let scope = scope_with_self(Shape::Entity(type_name.to_string()));
        let mut moving = scope.clone();
        moving.insert("mover".into(), Shape::Unknown);
        let mut seeing = scope.clone();
        seeing.insert("viewer".into(), Shape::Unknown);

        if let Some(e) = &token.size {
            self.number(e, &scope, "`size`");
        }
        if let Some(e) = &token.height {
            self.number(e, &scope, "`height`");
        }
        if let Some(e) = &token.color {
            self.check_colour_expr(e, &scope);
        }
        if let Some(e) = &token.label {
            self.expr(e, &scope);
        }
        if let Some(e) = &token.scenery {
            self.condition(e, &scope, "`scenery`");
        }
        if let Some(e) = &token.down {
            self.condition(e, &scope, "`down`");
        }
        if let Some(e) = &token.blocks {
            self.condition(e, &moving, "`blocks`");
        }
        if let Some(e) = &token.crowds {
            self.condition(e, &moving, "`crowds`");
        }
        if let Some(e) = &token.stops {
            self.check_stops_expr(e, &scope);
        }
        for b in &token.bars {
            self.check_bar(b, &scope, &seeing);
        }
        for b in &token.badges {
            self.expr(&b.text, &scope);
            if let Some(e) = &b.when {
                self.condition(e, &scope, "`when`");
            }
            if let Some(e) = &b.visible {
                self.expr(e, &seeing);
            }
        }
        for l in &token.lights {
            self.number(&l.level, &scope, "`level`");
            self.number(&l.radius, &scope, "`radius`");
            if let Some(sense) = &l.stopped_by {
                self.check_sense(l.span, sense);
            }
        }
        self.check_token_senses(token, &scope);
    }

    fn check_bar(&mut self, b: &BarDef, scope: &Scope, seeing: &Scope) {
        self.number(&b.value, scope, "a bar's `value`");
        match &b.max {
            Some(max) => {
                self.number(max, scope, "a bar's `max`");
            }
            None if !self.reads_a_limited_attribute(&b.value, scope) => {
                self.diags.push(
                    Diagnostic::new(
                        b.value.span,
                        "a bar needs `max`, unless what it shows is an attribute with a `max`",
                    )
                    .with_help("give the bar `max`, or the attribute one"),
                );
            }
            None => {}
        }
        if let Some(e) = &b.visible {
            self.expr(e, seeing);
        }
    }

    /// A token's `sees` and `appears`, each sense once.
    fn check_token_senses(&mut self, token: &TokenDef, scope: &Scope) {
        let mut seen = BTreeSet::new();
        for s in &token.sees {
            self.check_sense(s.span, &s.sense);
            if !seen.insert(s.sense.as_str()) {
                self.error(s.span, format!("`sees \"{}\"` is here twice", s.sense));
            }
            if let Some(e) = &s.range {
                self.number(e, scope, "`range`");
            }
            if let Some(e) = &s.when {
                self.condition(e, scope, "`when`");
            }
        }
        let mut seen = BTreeSet::new();
        for a in &token.appears {
            self.check_sense(a.span, &a.sense);
            if !seen.insert(a.sense.as_str()) {
                self.error(a.span, format!("`appears \"{}\"` is here twice", a.sense));
            }
            if let Some(e) = &a.when {
                self.condition(e, scope, "`when`");
            }
            if let Some(e) = &a.color {
                self.check_colour_expr(e, scope);
            }
        }
    }

    fn check_colour_expr(&mut self, e: &Expr, scope: &Scope) {
        self.expr(e, scope);
        if let ExprKind::String(s) = &e.kind
            && !is_colour(s)
        {
            self.diags.push(
                Diagnostic::new(e.span, format!("`{s}` is not a colour"))
                    .with_help("write a colour as #rrggbb, e.g. \"#b5482c\""),
            );
        }
    }

    fn check_stops_expr(&mut self, e: &Expr, scope: &Scope) {
        self.expr(e, scope);
        if let ExprKind::Array(items) = &e.kind {
            for item in items {
                if let ExprKind::String(s) = &item.kind {
                    self.check_stop(item.span, s);
                }
            }
        }
    }

    pub(super) fn check_maps(&mut self) {
        let game = self.game;
        for e in &game.entities {
            if e.map_block && !game.is_map(&e.entity_type) {
                self.diags.push(
                    Diagnostic::new(
                        e.span,
                        format!(
                            "`{}` is a `map`, but its type `{}` is not",
                            e.key, e.entity_type
                        ),
                    )
                    .with_help("add `is_map = true` to the entity type"),
                );
            }
            self.check_placing(e);
            if let Some(map) = &e.map {
                self.check_map(e, map);
            }
        }
    }

    /// Where a barrier runs: corners of cells, or on a hex map their edges.
    fn check_barrier_line(&mut self, e: &EntityDef, map: &MapDef) {
        let on_hex = matches!(map.grid, Grid::Hex { .. });
        match &e.line {
            Some(WallLine::Points(_)) if on_hex => {
                self.error(
                    e.span,
                    "on a hex map a barrier follows cell edges, each [q, r, side]",
                );
            }
            Some(WallLine::Points(corners)) => {
                if let Some(p) = corners.iter().find(|p| !map.grid.contains_corner(**p)) {
                    self.error(
                        e.span,
                        format!("the corner ({}, {}) is not on this map", p.x, p.y),
                    );
                }
            }
            Some(WallLine::Edges(edges)) if on_hex => {
                let off = edges.iter().find(|edge| {
                    Point::whole(edge.q, edge.r).is_none_or(|c| !map.grid.contains(c))
                });
                if let Some(edge) = off {
                    self.error(
                        e.span,
                        format!("the cell ({}, {}) is not on this map", edge.q, edge.r),
                    );
                }
            }
            Some(WallLine::Edges(_)) => {
                self.error(e.span, "only a hex map has cell edges; give corners");
            }
            None => {}
        }
    }

    /// An entity's `at` and `facing`.
    fn check_placing(&mut self, e: &EntityDef) {
        let game = self.game;
        let Some(at) = e.at else {
            if e.facing != 0 {
                self.error(
                    e.span,
                    format!("`{}` has `facing`, so it needs `at`", e.key),
                );
            }
            return;
        };
        if game.is_map(&e.entity_type) {
            self.error(e.span, format!("`{}` is a map, so it has no `at`", e.key));
            return;
        }
        if !(0..360).contains(&e.facing) {
            self.error(e.span, "`facing` is whole degrees, from 0 to 359");
        }
        let Some(location) = &e.location else {
            self.error(
                e.span,
                format!(
                    "`{}` has `at`, so it needs a `location` to be at it on",
                    e.key
                ),
            );
            return;
        };
        let Some(place) = game.entities.iter().find(|o| &o.key == location) else {
            return; // Reported already.
        };
        if !game.is_map(&place.entity_type) {
            self.error(
                e.span,
                format!(
                    "`{}` is held by `{location}`, so it cannot have `at`",
                    e.key
                ),
            );
            return;
        }
        let Some(map) = &place.map else {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!(
                        "`{}` has `at`, but `{location}` has `grid = \"none\"`, so nothing has a position there",
                        e.key
                    ),
                )
                .with_help("remove `at`, or give the map a `grid`"),
            );
            return;
        };
        if game.barrier_of(&e.entity_type).is_some() {
            self.check_barrier_line(e, map);
            return;
        }
        if e.line.is_some() {
            self.error(
                e.span,
                format!(
                    "`{}` has a list for `at`, which is only for something with a `barrier`",
                    e.key
                ),
            );
            return;
        }
        if !map.grid.contains(at) {
            self.error(
                e.span,
                format!("the point ({}, {}) is not on `{location}`", at.x, at.y),
            );
        } else if matches!(map.grid, Grid::Hex { .. }) && e.facing % 60 != 0 {
            self.error(e.span, "on a hex map, `facing` is a multiple of 60");
        }
    }

    fn check_map(&mut self, e: &EntityDef, map: &MapDef) {
        let game = self.game;
        match map.grid.cells_across() {
            Some((across, down)) if across.max(down) <= MAX_MAP_SIDE => {}
            _ => self.error(
                map.span,
                format!("a map can be at most {MAX_MAP_SIDE} cells on a side"),
            ),
        }
        if map.walls.len() > MAX_WALLS {
            self.error(
                map.span,
                format!("a map can have at most {MAX_WALLS} walls"),
            );
        }
        if map.layers.len() > MAX_LAYERS {
            self.error(
                map.span,
                format!("a map can have at most {MAX_LAYERS} layers"),
            );
        }
        let marks: usize = map.layers.iter().map(|l| l.marks.len()).sum();
        if marks > MAX_MARKS {
            self.error(
                map.span,
                format!("a map can have at most {MAX_MARKS} marks"),
            );
        }
        if map.sites.len() > MAX_SITES {
            self.error(
                map.span,
                format!("a map can have at most {MAX_SITES} sites"),
            );
        }
        let on_it = game
            .entities
            .iter()
            .filter(|o| o.location.as_ref() == Some(&e.key))
            .count();
        if on_it > MAX_ENTITIES_ON_MAP {
            self.error(
                map.span,
                format!("a map can have at most {MAX_ENTITIES_ON_MAP} entities on it"),
            );
        }
        // What bears a zone, as it starts (see Zones in docs/dsl/maps.md)
        let zoned = game
            .entities
            .iter()
            .filter(|o| o.location.as_ref() == Some(&e.key))
            .filter(|o| game.zone_of(&o.entity_type).is_some())
            .count();
        if zoned > MAX_ZONES {
            self.error(
                map.span,
                format!(
                    "a map can have at most {MAX_ZONES} zones in play, and this starts with {zoned}"
                ),
            );
        }
        for wall in &map.walls {
            for stop in &wall.stops {
                self.check_stop(wall.span, stop);
            }
        }
        let mut seeing = scope_with_self(Shape::Entity(e.entity_type.clone()));
        seeing.insert("viewer".into(), Shape::Unknown);
        for layer in &map.layers {
            if let Some(sense) = &layer.sense {
                self.check_sense(layer.span, sense);
            }
            if let Some(v) = &layer.visible {
                self.expr(v, &seeing);
            }
        }
        for entry in &map.entries {
            let Some(from) = &entry.from else {
                continue;
            };
            let from_map = game.entities.iter().find(|o| &o.key == from);
            if from_map.is_some_and(|o| !game.is_map(&o.entity_type)) {
                self.error(entry.span, format!("`{from}` is not a map"));
            }
        }
        for t in &map.triggers {
            self.check_trigger(&e.entity_type, t);
        }
        for site in &map.sites {
            if site.to == e.key {
                self.error(
                    site.span,
                    format!("site `{}` leads to its own map, `{}`", site.name, e.key),
                );
                continue;
            }
            let to = game.entities.iter().find(|o| o.key == site.to);
            if to.is_some_and(|o| !game.is_map(&o.entity_type)) {
                self.error(
                    site.span,
                    format!(
                        "site `{}` leads to `{}`, which is not a map",
                        site.name, site.to
                    ),
                );
            }
        }
    }

    pub(super) fn check_trigger(&mut self, map_type: &str, t: &TriggerDef) {
        let e = map_type;
        let mut scope = scope_with_self(Shape::Entity(e.to_string()));
        if let Some(TriggerWhere::Area(area)) = &t.place {
            let shape = self.expr(area, &scope);
            if !matches!(shape, Shape::Value(Kind::Area) | Shape::Unknown) {
                self.diags.push(
                    Diagnostic::new(
                        area.span,
                        format!(
                            "`where` must be a region or an area, but this is {}",
                            shape.describe()
                        ),
                    )
                    .with_help("e.g. `region.crypt`, or `circle(entity.guard, 15)`"),
                );
            }
        }
        let mut trigger = match self.trigger_shape(None) {
            Shape::Fields(fields) => fields,
            _ => Default::default(),
        };
        trigger.insert("entity".into(), Shape::Unknown);
        trigger.insert("action".into(), Shape::Unknown);
        scope.insert("trigger".into(), Shape::Fields(trigger));
        if let Some(who) = &t.who {
            let mut each = scope.clone();
            each.insert("each".into(), Shape::Unknown);
            self.condition(who, &each, "`who`");
        }
        if let Some(when) = &t.when {
            self.condition(when, &scope, "`when`");
        }
        if let Some(remind) = &t.remind {
            self.expr(remind, &scope);
        }
        if let Some(message) = &t.message {
            self.expr(message, &scope);
        }
        self.calls(&t.effects, &mut scope, false, None);
        self.effects(&t.effects, &scope);
    }
}
