//! Maps, and what a game system says of them: the `map` block, `space` and
//! `token` (see Maps in docs/engine/maps.md). What needs the whole game is checked in
//! `check/maps.rs`.

use hcl_edit::structure::{Attribute, Block};

use super::reader::Reader;
use super::{Kind, Loader};
use crate::decimal::Decimal;
use crate::diag::{Diagnostic, Span};
use crate::expr::{Expr, ExprKind};
use crate::geometry::{Grid, HexEdge, Orientation, Point, WallLine};
use crate::model::{
    AppearsDef, BadgeDef, BarDef, BarrierDef, Coverage, FogMode, GroundDef, LayerDef, LayerFilter,
    LightDef, MAX_MAP_SIDE, MapDef, MapEntryDef, MarkDef, RegionDef, SITE_ICONS, STOPS_MOVE,
    STOPS_SENSES, SeesDef, SenseDef, SiteDef, SpaceDef, SpaceUnitDef, TerrainDef, TokenDef,
    TriggerDef, TriggerOn, TriggerRepeat, TriggerWhere, WallDef, ZoneDef, ZoneTriggerDef,
};
use crate::shapes;

/// The first layer made by a map's own `image`.
const IMAGE_LAYER: &str = "image";

/// How many numbers `diagonals` may have, and the most each may be. The
/// pattern repeats, so a long one says nothing a short one does not, and
/// these keep a distance's sum of them far from overflowing.
const MAX_DIAGONALS: usize = 64;
const MAX_DIAGONAL_COST: u64 = 1_000_000;

/// The icons a mark can have.
pub const MARK_ICONS: &[&str] = &["pin", "note", "danger", "door", "stairs", "treasure"];

/// What a `map` block adds to an entity's arguments.
pub(super) struct MapArgs<'a> {
    grid: Option<&'a Attribute>,
    columns: Option<&'a Attribute>,
    rows: Option<&'a Attribute>,
    scale: Option<&'a Attribute>,
    width: Option<&'a Attribute>,
    height: Option<&'a Attribute>,
    step: Option<&'a Attribute>,
    orientation: Option<&'a Attribute>,
    ambient: Option<&'a Attribute>,
    fog: Option<&'a Attribute>,
    free_move: Option<&'a Attribute>,
    image: Option<&'a Attribute>,
    tilesets: Option<&'a Attribute>,
    base: Option<&'a Attribute>,
    wall_look: Option<&'a Attribute>,
    layers: Vec<&'a Block>,
    entries: Vec<&'a Block>,
    walls: Vec<&'a Block>,
    terrain: Vec<&'a Block>,
    regions: Vec<&'a Block>,
    grounds: Vec<&'a Block>,
    triggers: Vec<&'a Block>,
    sites: Vec<&'a Block>,
}

pub(super) fn map_args<'a>(r: &mut Reader<'a>) -> MapArgs<'a> {
    MapArgs {
        grid: r.attribute("grid"),
        columns: r.attribute("columns"),
        rows: r.attribute("rows"),
        scale: r.attribute("scale"),
        width: r.attribute("width"),
        height: r.attribute("height"),
        step: r.attribute("step"),
        orientation: r.attribute("orientation"),
        ambient: r.attribute("ambient"),
        fog: r.attribute("fog"),
        free_move: r.attribute("free_move"),
        image: r.attribute("image"),
        tilesets: r.attribute("tilesets"),
        base: r.attribute("base"),
        wall_look: r.attribute("wall_look"),
        layers: r.blocks("layer"),
        entries: r.blocks("entry"),
        walls: r.blocks("wall"),
        terrain: r.blocks("terrain"),
        regions: r.blocks("region"),
        grounds: r.blocks("ground"),
        triggers: r.blocks("trigger"),
        sites: r.blocks("site"),
    }
}

impl Loader {
    /// A `space` block.
    pub(super) fn read_space(&mut self, file: u32, block: &Block) -> SpaceDef {
        self.no_labels(file, block, "space");
        let mut r = Reader::new(file, &block.body, "the `space` block")
            .shaped(&shapes::SPACE, Some("system"));
        let unit = r.attribute("unit");
        let units = r.attribute("units");
        let diagonals = r.attribute("diagonals");
        let free_move = r.attribute("free_move");
        let fog_group = r.attribute("fog_group");
        let senses = r.blocks("sense");
        let larger_blocks = r.blocks("larger");
        r.finish(&mut self.diags);
        let unit = self.string(file, unit).unwrap_or_else(|| "unit".into());
        let larger = self.read_larger_units(file, &larger_blocks, &unit);
        SpaceDef {
            larger,
            units: self
                .string(file, units)
                .unwrap_or_else(|| format!("{unit}s")),
            unit,
            diagonals: self.diagonals(file, diagonals),
            free_move: self.bool(file, free_move),
            fog_group: self.expr(file, fog_group),
            senses: senses
                .iter()
                .filter_map(|b| self.read_sense(file, b))
                .collect(),
            span: self.span(file, block),
        }
    }

    /// The `larger` units of a `space` block, smallest first.
    fn read_larger_units(&mut self, file: u32, blocks: &[&Block], unit: &str) -> Vec<SpaceUnitDef> {
        let mut larger: Vec<SpaceUnitDef> = Vec::new();
        for &b in blocks {
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let mut lr = Reader::new(file, &b.body, format!("larger unit `{name}`"))
                .shaped(&shapes::SPACE_LARGER, Some("space"));
            let of = lr.attribute("of");
            let units = lr.attribute("units");
            lr.finish(&mut self.diags);
            let span = self.span(file, b);
            if of.is_none() {
                self.missing(
                    file,
                    b,
                    "of",
                    format!("larger unit `{name}` needs `of`, how many of the unit below make one"),
                );
            }
            let of = of.and_then(|a| {
                let n = self.count(file, a, "`of` must be 2 or more")?;
                if n < 2 {
                    let at = self.span(file, a);
                    self.error(at, "`of` must be 2 or more");
                    return None;
                }
                Some(n)
            });
            let said_before = name == unit || larger.iter().any(|l| l.name == name);
            if said_before {
                self.error(
                    span,
                    format!("larger unit `{name}` is already a unit of this `space` block"),
                );
            }
            if let Some(of) = of.filter(|_| !said_before) {
                larger.push(SpaceUnitDef {
                    units: self
                        .string(file, units)
                        .unwrap_or_else(|| format!("{name}s")),
                    name,
                    of,
                });
            }
        }
        larger
    }

    fn diagonals(&mut self, file: u32, attr: Option<&Attribute>) -> Vec<u64> {
        let Some(e) = self.expr(file, attr) else {
            return vec![1];
        };
        if let ExprKind::Array(items) = &e.kind
            && items.len() > MAX_DIAGONALS
        {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!("`diagonals` may have at most {MAX_DIAGONALS} numbers"),
                )
                .with_help("it repeats, so a short list says as much"),
            );
            return vec![1];
        }
        let costs: Option<Vec<u64>> = match &e.kind {
            ExprKind::Array(items) if !items.is_empty() => items
                .iter()
                .map(|i| {
                    let n = i.number()?.to_int()?;
                    u64::try_from(n).ok().filter(|n| *n > 0)
                })
                .collect(),
            _ => None,
        };
        if costs
            .as_ref()
            .is_some_and(|c| c.iter().any(|n| *n > MAX_DIAGONAL_COST))
        {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    format!("a diagonal step in `diagonals` may cost at most {MAX_DIAGONAL_COST}"),
                )
                .with_help("each is the cost of a diagonal step in cells, e.g. 1 or 2"),
            );
            return vec![1];
        }
        costs.unwrap_or_else(|| {
            self.diags.push(
                Diagnostic::new(e.span, "`diagonals` must be a list of whole numbers above 0")
                    .with_help(
                        "each is the cost of a diagonal step, repeating, e.g. `[1, 2]` for one, then two",
                    ),
            );
            vec![1]
        })
    }

    fn read_sense(&mut self, file: u32, block: &Block) -> Option<SenseDef> {
        let name = self.nested_name(file, block)?;
        let mut r = Reader::new(file, &block.body, format!("sense `{name}`"))
            .shaped(&shapes::SENSE, Some("space"));
        let label = r.attribute("label");
        let light = r.attribute("light");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        if name == STOPS_MOVE || name == STOPS_SENSES {
            self.error(
                span,
                format!("a sense cannot be called `{name}`, which a wall's `stops` uses"),
            );
        }
        Some(SenseDef {
            label: self.string(file, label).unwrap_or_else(|| name.clone()),
            light: self.bool(file, light),
            span,
            name,
        })
    }

    /// A `token` block.
    pub(super) fn read_token(&mut self, file: u32, block: &Block) -> Option<TokenDef> {
        self.no_labels(file, block, "token");
        let mut r = Reader::new(file, &block.body, "a `token` block")
            .shaped(&shapes::TOKEN, Some("entity_type"));
        let size = r.attribute("size");
        let height = r.attribute("height");
        let color = r.attribute("color");
        let label = r.attribute("label");
        let scenery = r.attribute("scenery");
        let down = r.attribute("down");
        let blocks = r.attribute("blocks");
        let crowds = r.attribute("crowds");
        let stops = r.attribute("stops");
        let bars = r.blocks("bar");
        let badges = r.blocks("badge");
        let lights = r.blocks("light");
        let sees = r.blocks("sees");
        let appears = r.blocks("appears");
        r.finish(&mut self.diags);
        Some(TokenDef {
            size: self.expr(file, size),
            height: self.expr(file, height),
            color: self.expr(file, color),
            label: self.expr(file, label),
            scenery: self.expr(file, scenery),
            down: self.expr(file, down),
            blocks: self.expr(file, blocks),
            crowds: self.expr(file, crowds),
            stops: self.expr(file, stops),
            bars: bars.iter().filter_map(|b| self.read_bar(file, b)).collect(),
            badges: badges
                .iter()
                .filter_map(|b| self.read_badge(file, b))
                .collect(),
            lights: lights
                .iter()
                .filter_map(|b| self.read_light(file, b))
                .collect(),
            sees: sees
                .iter()
                .filter_map(|b| self.read_sees(file, b))
                .collect(),
            appears: appears
                .iter()
                .filter_map(|b| self.read_appears(file, b))
                .collect(),
            span: self.span(file, block),
        })
    }

    fn read_bar(&mut self, file: u32, block: &Block) -> Option<BarDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("bar `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::BAR, Some("token"));
        let value = r.attribute("value");
        let max = r.attribute("max");
        let visible = r.attribute("visible");
        r.finish(&mut self.diags);
        let value = self.required_expr(file, value, block, "value", &what);
        Some(BarDef {
            value: value?,
            max: self.expr(file, max),
            visible: self.expr(file, visible),
            span: self.span(file, block),
            name,
        })
    }

    fn read_badge(&mut self, file: u32, block: &Block) -> Option<BadgeDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("badge `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::BADGE, Some("token"));
        let text = r.attribute("text");
        let when = r.attribute("when");
        let visible = r.attribute("visible");
        r.finish(&mut self.diags);
        Some(BadgeDef {
            text: self.required_expr(file, text, block, "text", &what)?,
            when: self.expr(file, when),
            visible: self.expr(file, visible),
            span: self.span(file, block),
            name,
        })
    }

    fn read_light(&mut self, file: u32, block: &Block) -> Option<LightDef> {
        self.no_labels(file, block, "light");
        let what = "a `light` block";
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::LIGHT, Some("token"));
        let level = r.attribute("level");
        let radius = r.attribute("radius");
        let stopped_by = r.attribute("stopped_by");
        r.finish(&mut self.diags);
        let level = self.required_expr(file, level, block, "level", what);
        let radius = self.required_expr(file, radius, block, "radius", what);
        Some(LightDef {
            level: level?,
            radius: radius?,
            stopped_by: self.string(file, stopped_by),
            span: self.span(file, block),
        })
    }

    fn read_sees(&mut self, file: u32, block: &Block) -> Option<SeesDef> {
        let sense = self.nested_name(file, block)?;
        let mut r = Reader::new(file, &block.body, format!("sees `{sense}`"))
            .shaped(&shapes::SEES, Some("token"));
        let range = r.attribute("range");
        let when = r.attribute("when");
        r.finish(&mut self.diags);
        Some(SeesDef {
            range: self.expr(file, range),
            when: self.expr(file, when),
            span: self.span(file, block),
            sense,
        })
    }

    fn read_appears(&mut self, file: u32, block: &Block) -> Option<AppearsDef> {
        let sense = self.nested_name(file, block)?;
        let mut r = Reader::new(file, &block.body, format!("appears `{sense}`"))
            .shaped(&shapes::APPEARS, Some("token"));
        let when = r.attribute("when");
        let color = r.attribute("color");
        r.finish(&mut self.diags);
        Some(AppearsDef {
            when: self.expr(file, when),
            color: self.expr(file, color),
            span: self.span(file, block),
            sense,
        })
    }

    /// What a `map` block says. `None` for a map with no positions, which
    /// has nothing to store.
    pub(super) fn read_map(
        &mut self,
        file: u32,
        block: &Block,
        args: MapArgs<'_>,
    ) -> Option<MapDef> {
        let Some(grid) = self.read_grid(file, block, &args) else {
            if let Some(t) = args.triggers.first() {
                let span = self.span(file, *t);
                self.error(
                    span,
                    "a trigger needs a map with positions, so give this map a `grid`",
                );
            }
            return None;
        };
        let ambient = match args.ambient {
            Some(a) => self.at_least_zero(file, a, "ambient"),
            None => Decimal::from_int(2),
        };
        let free_move = args.free_move.map(|a| self.bool(file, Some(a)));
        let words = [
            ("off", FogMode::Off),
            ("manual", FogMode::Manual),
            ("sight", FogMode::Sight),
        ];
        let fog = self
            .keyword(file, args.fog, "fog", &words)
            .unwrap_or(FogMode::Off);
        let mut layers = Vec::new();
        if let Some(image) = args.image {
            let picture = self.string(file, Some(image));
            if let Some(picture) = picture {
                self.check_image(self.span(file, image), &picture);
                layers.push(LayerDef {
                    name: IMAGE_LAYER.into(),
                    label: None,
                    image: Some(picture),
                    from: None,
                    sense: None,
                    visible: None,
                    opacity: Decimal::from_int(1).unwrap_or(Decimal::ZERO),
                    tint: None,
                    filter: None,
                    above: false,
                    marks: Vec::new(),
                    span: self.span(file, image),
                });
            }
        }
        let mut marks = 0;
        for b in &args.layers {
            if let Some(layer) = self.read_layer(file, b, &grid, &mut marks) {
                layers.push(layer);
            }
        }
        self.check_layers(&layers);
        let entries = args
            .entries
            .iter()
            .filter_map(|b| self.read_entry(file, b, &grid))
            .collect();
        let walls = args
            .walls
            .iter()
            .enumerate()
            .filter_map(|(i, b)| self.read_wall(file, b, &grid, i as u64 + 1))
            .collect();
        let terrain: Vec<TerrainDef> = args
            .terrain
            .iter()
            .filter_map(|b| self.read_terrain(file, b, &grid))
            .collect();
        let regions: Vec<RegionDef> = args
            .regions
            .iter()
            .filter_map(|b| self.read_region(file, b, &grid))
            .collect();
        let region_names: Vec<&str> = regions.iter().map(|r| r.name.as_str()).collect();
        let triggers: Vec<TriggerDef> = args
            .triggers
            .iter()
            .enumerate()
            .filter_map(|(i, b)| self.read_trigger(file, b, &region_names, i as u64 + 1))
            .collect();
        let grounds: Vec<GroundDef> = args
            .grounds
            .iter()
            .filter_map(|b| self.read_ground(file, b, &grid))
            .collect();
        let tilesets = match self.expr(file, args.tilesets) {
            Some(e) => self.names(&e, "`tilesets`").unwrap_or_default(),
            None => Vec::new(),
        };
        self.unique("terrain", terrain.iter().map(|t| (t.name.as_str(), t.span)));
        self.unique("ground", grounds.iter().map(|g| (g.name.as_str(), g.span)));
        self.unique("region", regions.iter().map(|r| (r.name.as_str(), r.span)));
        self.unique(
            "trigger",
            triggers.iter().map(|t| (t.name.as_str(), t.span)),
        );
        let sites: Vec<SiteDef> = args
            .sites
            .iter()
            .filter_map(|b| self.read_site(file, b, &grid))
            .collect();
        self.unique("site", sites.iter().map(|s| (s.name.as_str(), s.span)));
        for (i, site) in sites.iter().enumerate() {
            if let Some(other) = sites[..i].iter().find(|o| o.at == site.at) {
                self.error(
                    site.span,
                    format!(
                        "site `{}` is on the same cell as site `{}`, ({}, {}), and a cell holds one",
                        site.name, other.name, site.at.x, site.at.y
                    ),
                );
            }
        }
        Some(MapDef {
            grid,
            ambient: ambient.unwrap_or(Decimal::ZERO),
            fog,
            free_move,
            layers,
            entries,
            walls,
            terrain,
            regions,
            triggers,
            tilesets,
            base: self.string(file, args.base),
            wall_look: self.string(file, args.wall_look),
            grounds,
            sites,
            span: self.span(file, block),
        })
        .inspect(|map| self.check_map_tilesets(map))
    }

    fn read_grid(&mut self, file: u32, block: &Block, args: &MapArgs<'_>) -> Option<Grid> {
        let kind = self.string(file, args.grid);
        let grid_span = args.grid.and_then(|a| self.span(file, a));
        match kind.as_deref().unwrap_or("none") {
            "none" => {
                self.only_with_a_grid(file, args);
                None
            }
            kind @ ("square" | "hex") => self.read_cell_grid(file, block, args, kind),
            "measured" => {
                self.not_for(
                    file,
                    "measured",
                    &[
                        ("columns", args.columns),
                        ("rows", args.rows),
                        ("scale", args.scale),
                        ("orientation", args.orientation),
                    ],
                );
                let width = self.required_size(file, block, args.width, "width");
                let height = self.required_size(file, block, args.height, "height");
                let step = self.required_size(file, block, args.step, "step");
                Some(Grid::Measured {
                    width: width?,
                    height: height?,
                    step: step?,
                })
            }
            other => {
                self.diags.push(
                    Diagnostic::new(grid_span, format!("unknown kind of map, `{other}`"))
                        .with_help("use \"square\", \"hex\", \"measured\" or \"none\""),
                );
                None
            }
        }
    }

    /// Reads a `square` or `hex` grid: its columns, rows and scale, and a hex grid's orientation.
    fn read_cell_grid(
        &mut self,
        file: u32,
        block: &Block,
        args: &MapArgs<'_>,
        kind: &str,
    ) -> Option<Grid> {
        self.not_for(
            file,
            kind,
            &[
                ("width", args.width),
                ("height", args.height),
                ("step", args.step),
            ],
        );
        if kind == "square" {
            self.not_for(file, kind, &[("orientation", args.orientation)]);
        }
        let columns = self.required_cells(file, block, args.columns, "columns");
        let rows = self.required_cells(file, block, args.rows, "rows");
        let scale = self.required_size(file, block, args.scale, "scale");
        if kind == "square" {
            return Some(Grid::Square {
                columns: columns?,
                rows: rows?,
                scale: scale?,
            });
        }
        if args.orientation.is_none() {
            self.missing(
                file,
                block,
                "orientation",
                "a hex map needs `orientation`, \"flat\" or \"pointy\"".into(),
            );
        }
        let words = [("flat", Orientation::Flat), ("pointy", Orientation::Pointy)];
        let orientation = self.keyword(file, args.orientation, "orientation", &words);
        Some(Grid::Hex {
            columns: columns?,
            rows: rows?,
            scale: scale?,
            orientation: orientation?,
        })
    }

    /// With `grid = "none"`, there is nothing for these to be about.
    fn only_with_a_grid(&mut self, file: u32, args: &MapArgs<'_>) {
        for (name, attr) in [
            ("columns", args.columns),
            ("rows", args.rows),
            ("scale", args.scale),
            ("width", args.width),
            ("height", args.height),
            ("step", args.step),
            ("orientation", args.orientation),
            ("ambient", args.ambient),
            ("fog", args.fog),
            ("free_move", args.free_move),
            ("image", args.image),
            ("tilesets", args.tilesets),
            ("base", args.base),
            ("wall_look", args.wall_look),
        ] {
            if let Some(a) = attr {
                let span = self.span(file, a);
                self.nothing_on_no_grid(span, name);
            }
        }
        for (name, blocks) in [
            ("layer", &args.layers),
            ("entry", &args.entries),
            ("wall", &args.walls),
            ("terrain", &args.terrain),
            ("region", &args.regions),
            ("ground", &args.grounds),
            ("trigger", &args.triggers),
            ("site", &args.sites),
        ] {
            for b in blocks {
                let span = self.span(file, *b);
                self.nothing_on_no_grid(span, name);
            }
        }
    }

    fn nothing_on_no_grid(&mut self, span: Option<Span>, name: &str) {
        self.diags.push(
            Diagnostic::new(
                span,
                format!("`{name}` needs a map with positions, and this has `grid = \"none\"`"),
            )
            .with_help("give the map a `grid`: \"square\", \"hex\" or \"measured\""),
        );
    }

    fn not_for(&mut self, file: u32, kind: &str, args: &[(&str, Option<&Attribute>)]) {
        for (name, attr) in args {
            if let Some(a) = attr {
                let span = self.span(file, *a);
                self.error(span, format!("a {kind} map has no `{name}`"));
            }
        }
    }

    fn required_cells(
        &mut self,
        file: u32,
        block: &Block,
        attr: Option<&Attribute>,
        name: &str,
    ) -> Option<u32> {
        if attr.is_none() {
            self.missing(file, block, name, format!("a map needs `{name}`"));
        }
        let n = self.number(file, attr)?;
        match u32::try_from(n) {
            Ok(n) if n > 0 => Some(n),
            _ => {
                let span = attr.and_then(|a| self.span(file, a));
                self.error(span, format!("`{name}` must be a whole number above 0"));
                None
            }
        }
    }

    fn required_size(
        &mut self,
        file: u32,
        block: &Block,
        attr: Option<&Attribute>,
        name: &str,
    ) -> Option<Decimal> {
        if attr.is_none() {
            self.missing(file, block, name, format!("a map needs `{name}`"));
        }
        let e = self.expr(file, attr)?;
        match e.number() {
            Some(n) if n > Decimal::ZERO => Some(n),
            _ => {
                self.error(e.span, format!("`{name}` must be a number above 0"));
                None
            }
        }
    }

    fn at_least_zero(&mut self, file: u32, attr: &Attribute, name: &str) -> Option<Decimal> {
        let e = self.expr(file, Some(attr))?;
        match e.number() {
            Some(n) if n >= Decimal::ZERO => Some(n),
            _ => {
                self.error(e.span, format!("`{name}` must be 0 or more"));
                None
            }
        }
    }

    fn check_image(&mut self, span: Option<Span>, path: &str) {
        let outside = path.starts_with('/') || path.split('/').any(|part| part == "..");
        if outside {
            self.diags.push(
                Diagnostic::new(
                    span,
                    format!("the picture `{path}` is outside the scenario"),
                )
                .with_help("give a path relative to the scenario, e.g. \"maps/cave.webp\""),
            );
        }
    }

    fn read_layer(
        &mut self,
        file: u32,
        block: &Block,
        grid: &Grid,
        marks: &mut u64,
    ) -> Option<LayerDef> {
        let name = self.nested_name(file, block)?;
        let mut r = Reader::new(file, &block.body, format!("layer `{name}`"))
            .shaped(&shapes::LAYER, Some("map"));
        let label = r.attribute("label");
        let image = r.attribute("image");
        let from = r.attribute("from");
        let sense = r.attribute("sense");
        let visible = r.attribute("visible");
        let opacity = r.attribute("opacity");
        let tint = r.attribute("tint");
        let filter = r.attribute("filter");
        let above = r.attribute("above");
        let mark_blocks = r.blocks("mark");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        if image.is_some() && from.is_some() {
            self.error(
                span,
                format!("layer `{name}` gives both `image` and `from`"),
            );
        }
        let picture = self.string(file, image);
        if let Some(path) = &picture {
            self.check_image(image.and_then(|a| self.span(file, a)), path);
        }
        let opacity = match opacity {
            Some(a) => {
                let value = self.at_least_zero(file, a, "opacity");
                let one = Decimal::from_int(1).unwrap_or(Decimal::ZERO);
                if value.is_some_and(|v| v > one) {
                    let span = self.span(file, a);
                    self.error(span, "`opacity` must be from 0 to 1");
                }
                value.unwrap_or(one)
            }
            None => Decimal::from_int(1).unwrap_or(Decimal::ZERO),
        };
        let tint_span = tint.and_then(|a| self.span(file, a));
        let tint = self.string(file, tint);
        if let Some(colour) = &tint {
            self.check_colour(tint_span, colour);
        }
        let filter = self.keyword(file, filter, "filter", &[("grey", LayerFilter::Grey)]);
        let marks = mark_blocks
            .iter()
            .filter_map(|b| {
                *marks += 1;
                self.read_mark(file, b, grid, *marks)
            })
            .collect();
        Some(LayerDef {
            label: self.string(file, label),
            image: picture,
            from: self.string(file, from),
            sense: self.string(file, sense),
            visible: self.expr(file, visible),
            opacity,
            tint,
            filter,
            above: self.bool(file, above),
            marks,
            span,
            name,
        })
    }

    fn check_layers(&mut self, layers: &[LayerDef]) {
        self.unique("layer", layers.iter().map(|l| (l.name.as_str(), l.span)));
        for l in layers {
            let Some(from) = &l.from else {
                continue;
            };
            let found = layers.iter().find(|o| &o.name == from);
            if found.is_none_or(|o| o.image.is_none()) {
                self.diags.push(
                    Diagnostic::new(
                        l.span,
                        format!(
                            "layer `{}` takes its picture from `{from}`, which has none",
                            l.name
                        ),
                    )
                    .with_help("`from` names another layer of this map with an `image`"),
                );
            }
        }
    }

    fn read_mark(&mut self, file: u32, block: &Block, grid: &Grid, id: u64) -> Option<MarkDef> {
        self.no_labels(file, block, "mark");
        let what = "a `mark` block";
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::MARK, Some("layer"));
        let at = r.attribute("at");
        let area = r.attribute("area");
        let text = r.attribute("text");
        let icon = r.attribute("icon");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        if at.is_some() == area.is_some() {
            self.error(span, "a `mark` needs `at` or `area`, and not both");
        }
        if text.is_none() {
            self.missing(file, block, "text", format!("{what} needs `text`"));
        }
        let icon_span = icon.and_then(|a| self.span(file, a));
        let icon = self.string(file, icon);
        if let Some(name) = &icon
            && !MARK_ICONS.contains(&name.as_str())
        {
            self.diags.push(
                Diagnostic::new(icon_span, format!("unknown icon `{name}`"))
                    .with_help(format!("use one of {}", MARK_ICONS.join(", "))),
            );
        }
        Some(MarkDef {
            id,
            at: at.and_then(|a| self.point_on(file, a, grid)),
            area: area.and_then(|a| self.area(file, a)),
            text: self.string(file, text)?,
            icon,
            span,
        })
    }

    fn read_entry(&mut self, file: u32, block: &Block, grid: &Grid) -> Option<MapEntryDef> {
        self.no_labels(file, block, "entry");
        let what = "an `entry` block";
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::ENTRY, Some("map"));
        let from = r.attribute("from");
        let at = r.attribute("at");
        r.finish(&mut self.diags);
        if at.is_none() {
            self.missing(file, block, "at", format!("{what} needs `at`"));
        }
        Some(MapEntryDef {
            from: self.reference(file, from, &[Kind::Entity]),
            at: self.point_on(file, at?, grid)?,
            span: self.span(file, block),
        })
    }

    fn read_wall(&mut self, file: u32, block: &Block, grid: &Grid, id: u64) -> Option<WallDef> {
        self.no_labels(file, block, "wall");
        let what = "a `wall` block";
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::WALL, Some("map"));
        let points = r.attribute("points");
        let stops = r.attribute("stops");
        let look = r.attribute("look");
        r.finish(&mut self.diags);
        if points.is_none() {
            self.missing(file, block, "points", format!("{what} needs `points`"));
        }
        let line = match grid {
            Grid::Hex { .. } => WallLine::Edges(self.hex_edges(file, points?, Some(grid))?),
            _ => {
                let corners = self.fixed_points(file, points?)?;
                let span = self.span(file, block);
                if corners.len() < 2 {
                    self.error(span, "a wall needs at least two corners");
                }
                if let Some(p) = corners.iter().find(|p| !grid.contains_corner(**p)) {
                    self.error(
                        span,
                        format!("the corner ({}, {}) is not on this map", p.x, p.y),
                    );
                }
                WallLine::Points(corners)
            }
        };
        let stops = match self.expr(file, stops) {
            None => vec![STOPS_MOVE.to_string(), STOPS_SENSES.to_string()],
            Some(e) => self.names(&e, "`stops`")?,
        };
        Some(WallDef {
            id,
            line,
            stops,
            look: self.string(file, look),
            span: self.span(file, block),
        })
    }

    pub(super) fn read_barrier(&mut self, file: u32, block: &Block) -> BarrierDef {
        self.no_labels(file, block, "barrier");
        let mut r = Reader::new(file, &block.body, "a `barrier` block")
            .shaped(&shapes::BARRIER, Some("entity_type"));
        let stops = r.attribute("stops");
        let locked = r.attribute("locked");
        r.finish(&mut self.diags);
        BarrierDef {
            stops: self.expr(file, stops),
            locked: self.expr(file, locked),
            span: self.span(file, block),
        }
    }

    /// `at` of an entity: a point, or for a barrier, a list of corners or of
    /// the edges of hex cells, which is where it runs.
    pub(super) fn placing(
        &mut self,
        file: u32,
        attr: Option<&Attribute>,
    ) -> (Option<Point>, Option<WallLine>) {
        let Some(attr) = attr else {
            return (None, None);
        };
        let Some(e) = self.expr(file, Some(attr)) else {
            return (None, None);
        };
        let ExprKind::Array(items) = &e.kind else {
            return (self.point(file, attr), None);
        };
        if matches!(items.first().map(|i| &i.kind), Some(ExprKind::Array(_))) {
            let Some(edges) = self.hex_edges(file, attr, None) else {
                return (None, None);
            };
            let first = edges.first().and_then(|e| Point::whole(e.q, e.r));
            return (first, Some(WallLine::Edges(edges)));
        }
        let Some(corners) = self.fixed_points(file, attr) else {
            return (None, None);
        };
        if corners.len() < 2 {
            self.error(e.span, "a barrier needs at least two corners");
        }
        (corners.first().copied(), Some(WallLine::Points(corners)))
    }

    fn hex_edges(
        &mut self,
        file: u32,
        attr: &Attribute,
        grid: Option<&Grid>,
    ) -> Option<Vec<HexEdge>> {
        let e = self.expr(file, Some(attr))?;
        let edge = |item: &Expr| -> Option<HexEdge> {
            let ExprKind::Array(parts) = &item.kind else {
                return None;
            };
            let [q, r, side] = parts.as_slice() else {
                return None;
            };
            let side = u8::try_from(side.number()?.to_int()?).ok()?;
            Some(HexEdge {
                q: q.number()?.to_int()?,
                r: r.number()?.to_int()?,
                side,
            })
            .filter(|edge| edge.side < 6)
        };
        let items = match &e.kind {
            ExprKind::Array(items) if !items.is_empty() => items,
            _ => {
                self.hex_edge_form(e.span);
                return None;
            }
        };
        let mut edges = Vec::new();
        for item in items {
            match edge(item) {
                Some(found) => {
                    let cell = Point::whole(found.q, found.r);
                    if !cell.is_some_and(|c| grid.is_none_or(|g| g.contains(c))) {
                        self.error(
                            item.span,
                            format!("the cell ({}, {}) is not on this map", found.q, found.r),
                        );
                    }
                    edges.push(found);
                }
                None => self.hex_edge_form(item.span),
            }
        }
        Some(edges)
    }

    fn hex_edge_form(&mut self, span: Option<Span>) {
        self.diags.push(
            Diagnostic::new(span, "on a hex map, a wall follows the edges of cells")
                .with_help("give a list of `[q, r, side]`, with `side` from 0 to 5, clockwise"),
        );
    }

    fn coverage(
        &mut self,
        file: u32,
        block: &Block,
        cells: Option<&Attribute>,
        area: Option<&Attribute>,
        grid: &Grid,
        what: &str,
    ) -> Option<Coverage> {
        let span = self.span(file, block);
        let measured = matches!(grid, Grid::Measured { .. });
        match (cells, area) {
            (Some(_), Some(_)) => {
                self.error(span, format!("{what} gives both `cells` and `area`"));
                None
            }
            (Some(a), None) if measured => {
                let span = self.span(file, a);
                self.diags.push(
                    Diagnostic::new(span, "a measured map has no cells")
                        .with_help("use `area`, e.g. `area = circle(point(5, 5), 3)`"),
                );
                None
            }
            (Some(a), None) => {
                let points = self.fixed_cells(file, a, grid)?;
                if let Some(p) = points.iter().find(|p| !grid.contains(**p)) {
                    let span = self.span(file, a);
                    self.error(
                        span,
                        format!("the cell ({}, {}) is not on this map", p.x, p.y),
                    );
                }
                Some(Coverage::Cells(points))
            }
            (None, Some(a)) => self.area(file, a).map(Coverage::Area),
            (None, None) => {
                self.error(span, format!("{what} needs `cells` or `area`"));
                None
            }
        }
    }

    fn read_terrain(&mut self, file: u32, block: &Block, grid: &Grid) -> Option<TerrainDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("terrain `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::TERRAIN, Some("map"));
        let label = r.attribute("label");
        let color = r.attribute("color");
        let ground = r.attribute("ground");
        let cells = r.attribute("cells");
        let area = r.attribute("area");
        r.finish(&mut self.diags);
        let color_span = color.and_then(|a| self.span(file, a));
        let color = self.string(file, color);
        if let Some(c) = &color {
            self.check_colour(color_span, c);
        }
        Some(TerrainDef {
            label: self.string(file, label),
            color,
            ground: self.string(file, ground),
            covers: self.coverage(file, block, cells, area, grid, &what)?,
            span: self.span(file, block),
            name,
        })
    }

    fn read_ground(&mut self, file: u32, block: &Block, grid: &Grid) -> Option<GroundDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("ground `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::MAP_GROUND, Some("map"));
        let cells = r.attribute("cells");
        let area = r.attribute("area");
        r.finish(&mut self.diags);
        Some(GroundDef {
            covers: self.coverage(file, block, cells, area, grid, &what)?,
            span: self.span(file, block),
            name,
        })
    }

    fn read_region(&mut self, file: u32, block: &Block, grid: &Grid) -> Option<RegionDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("region `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::REGION, Some("map"));
        let label = r.attribute("label");
        let cells = r.attribute("cells");
        let area = r.attribute("area");
        let visible = r.attribute("visible");
        r.finish(&mut self.diags);
        Some(RegionDef {
            label: self.string(file, label),
            covers: self.coverage(file, block, cells, area, grid, &what)?,
            visible: visible.is_none() || self.bool(file, visible),
            span: self.span(file, block),
            name,
        })
    }

    fn read_site(&mut self, file: u32, block: &Block, grid: &Grid) -> Option<SiteDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("site `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::SITE, Some("map"));
        let at = r.attribute("at");
        let to = r.attribute("to");
        let icon = r.attribute("icon");
        let label = r.attribute("label");
        let note = r.attribute("note");
        let found = r.attribute("found");
        let visible = r.attribute("visible");
        r.finish(&mut self.diags);
        if at.is_none() {
            self.missing(file, block, "at", format!("{what} needs `at`, its cell"));
        }
        if to.is_none() {
            self.missing(
                file,
                block,
                "to",
                format!("{what} needs `to`, the map it leads to, e.g. `entity.millford`"),
            );
        }
        let icons: Vec<(&str, &str)> = SITE_ICONS.iter().map(|i| (*i, *i)).collect();
        let icon = match icon {
            Some(_) => self.keyword(file, icon, "icon", &icons)?,
            None => "pin",
        };
        let at = self.point_on(file, at?, grid);
        let to = self.reference(file, to, &[Kind::Entity]);
        Some(SiteDef {
            at: at?,
            to: to?,
            to_entity: None,
            icon: icon.to_string(),
            label: self.string(file, label),
            note: self.string(file, note),
            found: found.is_some() && self.bool(file, found),
            visible: visible.is_none() || self.bool(file, visible),
            span: self.span(file, block),
            name,
        })
    }

    fn read_trigger(
        &mut self,
        file: u32,
        block: &Block,
        regions: &[&str],
        id: u64,
    ) -> Option<TriggerDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("trigger `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::MAP_TRIGGER, Some("map"));
        let label = r.attribute("label");
        let on = r.attribute("on");
        let place = r.attribute("where");
        let action = r.attribute("action");
        let target = r.attribute("target");
        let who = r.attribute("who");
        let when = r.attribute("when");
        let repeat = r.attribute("repeat");
        let enabled = r.attribute("enabled");
        let remind = r.attribute("remind");
        let stop = r.attribute("stop");
        let message = r.attribute("message");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        if on.is_none() {
            self.missing(file, block, "on", format!("{what} needs `on`"));
        }
        let on_span = on.and_then(|a| self.span(file, a));
        let on = self.string(file, on)?;
        let on = match self.trigger_on(&on, on_span, false)? {
            TriggerOn::Appear => {
                self.diags.push(
                    Diagnostic::new(on_span, "a map's trigger cannot be on \"appear\"").with_help(
                        "a map's triggers are there from the start; \"appear\" is for a zone",
                    ),
                );
                return None;
            }
            on => on,
        };
        let repeat = self.trigger_repeat(file, repeat);
        let place = self
            .expr(file, place)
            .and_then(|e| self.trigger_place(e, regions));
        let needs_place = !matches!(on, TriggerOn::Action | TriggerOn::Sees);
        if needs_place && place.is_none() {
            self.missing(file, block, "where", format!("{what} needs `where`"));
        }
        if on == TriggerOn::Sees && place.is_some() {
            self.error(
                span,
                format!("{what} has `where`, which `\"sees\"` does not use"),
            );
        }
        if on == TriggerOn::Action && action.is_none() {
            self.missing(
                file,
                block,
                "action",
                format!("{what} needs `action`, which action it watches for"),
            );
        }
        if on != TriggerOn::Action
            && let Some(a) = action
        {
            let span = self.span(file, a);
            self.error(span, "`action` is only for `on = \"action\"`");
        }
        if on == TriggerOn::Sees && target.is_none() {
            self.missing(
                file,
                block,
                "target",
                format!("{what} needs `target`, what is seen"),
            );
        }
        if !matches!(on, TriggerOn::Action | TriggerOn::Sees)
            && let Some(a) = target
        {
            let span = self.span(file, a);
            self.error(
                span,
                "`target` is only for `on = \"action\"` and `\"sees\"`",
            );
        }
        let stop = self.bool(file, stop);
        if remind.is_none() && !stop && effects.is_empty() {
            self.diags.push(
                Diagnostic::new(span, format!("{what} does nothing"))
                    .with_help("give it at least one of `remind`, `stop` and `effect`"),
            );
        }
        Some(TriggerDef {
            id,
            label: self.string(file, label),
            on,
            place,
            action: self.reference(file, action, &[Kind::Action]),
            target: self.reference(file, target, &[Kind::Entity]),
            who: self.expr(file, who),
            when: self.expr(file, when),
            repeat,
            enabled: enabled.is_none() || self.bool(file, enabled),
            remind: self.expr(file, remind),
            stop,
            message: self.expr(file, message),
            effects: self.read_effects(file, &effects),
            who_entity: None,
            target_entity: None,
            span,
            name,
        })
    }

    /// One moment a trigger is on. A zone's triggers can be on `"appear"`,
    /// but not on `"sees"` or `"action"`, which have no place.
    fn trigger_on(&mut self, on: &str, span: Option<Span>, zone: bool) -> Option<TriggerOn> {
        let found = match on {
            "enter" => TriggerOn::Enter,
            "leave" => TriggerOn::Leave,
            "stop" => TriggerOn::Stop,
            "step" => TriggerOn::Step,
            "turn" => TriggerOn::Turn,
            "turn_end" => TriggerOn::TurnEnd,
            "appear" => TriggerOn::Appear,
            "sees" if !zone => TriggerOn::Sees,
            "action" if !zone => TriggerOn::Action,
            other => {
                let help = if zone {
                    "use \"appear\", \"enter\", \"leave\", \"stop\", \"step\", \"turn\" or \"turn_end\""
                } else {
                    "use \"enter\", \"leave\", \"stop\", \"step\", \"turn\", \"turn_end\", \"sees\" or \"action\""
                };
                self.diags.push(
                    Diagnostic::new(span, format!("unknown `on`, `{other}`")).with_help(help),
                );
                return None;
            }
        };
        Some(found)
    }

    fn trigger_repeat(&mut self, file: u32, repeat: Option<&Attribute>) -> TriggerRepeat {
        let words = [
            ("once", TriggerRepeat::Once),
            ("each", TriggerRepeat::Each),
            ("each_entity", TriggerRepeat::EachEntity),
            ("each_turn", TriggerRepeat::EachTurn),
        ];
        self.keyword(file, repeat, "repeat", &words)
            .unwrap_or(TriggerRepeat::Once)
    }

    /// An entity type's `zone` block (see Zones in docs/dsl/maps.md).
    pub(super) fn read_zone(&mut self, file: u32, block: &Block) -> Option<ZoneDef> {
        self.no_labels(file, block, "zone");
        let what = "a `zone` block";
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::ZONE, None);
        let label = r.attribute("label");
        let color = r.attribute("color");
        let area = r.attribute("area");
        let who = r.attribute("who");
        let visible = r.attribute("visible");
        let status = r.attribute("status");
        let terrain = r.attribute("terrain");
        let stops = r.attribute("stops");
        let triggers = r.blocks("trigger");
        r.finish(&mut self.diags);
        let terrain = self.expr(file, terrain);
        let stops = self.expr(file, stops);
        let status = match status {
            Some(_) => Some(self.reference(file, status, &[Kind::Status])?),
            None => None,
        };
        let color_span = color.and_then(|a| self.span(file, a));
        let color = self.string(file, color);
        if let Some(c) = &color {
            self.check_colour(color_span, c);
        }
        let area = self.required_expr(file, area, block, "area", what);
        let who = match who {
            Some(_) => self.expr(file, who),
            None => {
                self.missing(
                    file,
                    block,
                    "who",
                    "a `zone` needs `who`, a condition on `each` saying who it reaches".into(),
                );
                None
            }
        };
        let triggers = triggers
            .iter()
            .filter_map(|b| self.read_zone_trigger(file, b))
            .collect::<Vec<_>>();
        self.unique(
            "zone trigger",
            triggers.iter().map(|t| (t.name.as_str(), t.span)),
        );
        Some(ZoneDef {
            label: self.string(file, label),
            color,
            area: area?,
            who: who?,
            visible: self.expr(file, visible),
            status,
            terrain,
            stops,
            triggers,
            span: self.span(file, block),
        })
    }

    fn read_zone_trigger(&mut self, file: u32, block: &Block) -> Option<ZoneTriggerDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("trigger `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::ZONE_TRIGGER, Some("zone"));
        let label = r.attribute("label");
        let on = r.attribute("on");
        let when = r.attribute("when");
        let repeat = r.attribute("repeat");
        let remind = r.attribute("remind");
        let stop = r.attribute("stop");
        let message = r.attribute("message");
        let effects = r.blocks("effect");
        let place = r.attribute("where");
        let who = r.attribute("who");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        for (name, attr) in [("where", place), ("who", who)] {
            if let Some(a) = attr {
                let span = self.span(file, a);
                self.error(
                    span,
                    format!("a zone's trigger takes `{name}` from its zone, so cannot say it"),
                );
            }
        }
        if on.is_none() {
            self.missing(file, block, "on", format!("{what} needs `on`"));
        }
        let on_span = on.and_then(|a| self.span(file, a));
        let written = self.expr(file, on)?;
        let moments = match &written.kind {
            ExprKind::String(one) => vec![one.clone()],
            _ => self.names(&written, "`on`")?,
        };
        let mut ons = Vec::new();
        for moment in &moments {
            let on = self.trigger_on(moment, on_span, true)?;
            if ons.contains(&on) {
                self.error(on_span, format!("`on` names \"{moment}\" twice"));
            }
            ons.push(on);
        }
        if ons.is_empty() {
            self.error(on_span, format!("{what} needs at least one moment in `on`"));
        }
        let stop = self.bool(file, stop);
        if remind.is_none() && !stop && effects.is_empty() {
            self.diags.push(
                Diagnostic::new(span, format!("{what} does nothing"))
                    .with_help("give it at least one of `remind`, `stop` and `effect`"),
            );
        }
        Some(ZoneTriggerDef {
            label: self.string(file, label),
            on: ons,
            when: self.expr(file, when),
            // A zone acts on whoever it reaches, each time, unless it says
            // (see Zones in docs/dsl/maps.md); a map's trigger fires once by default.
            repeat: match repeat {
                Some(_) => self.trigger_repeat(file, repeat),
                None => TriggerRepeat::Each,
            },
            remind: self.expr(file, remind),
            stop,
            message: self.expr(file, message),
            effects: self.read_effects(file, &effects),
            span,
            name,
        })
    }

    /// `where`: a region of this map, or an area.
    fn trigger_place(&mut self, e: Expr, regions: &[&str]) -> Option<TriggerWhere> {
        let region = match e.path() {
            Some(("region", rest)) if rest.len() == 1 => rest[0].to_string(),
            _ => return Some(TriggerWhere::Area(e)),
        };
        if regions.contains(&region.as_str()) {
            return Some(TriggerWhere::Region(region));
        }
        let mut d = Diagnostic::new(e.span, format!("unknown region `{region}`"));
        if let Some(c) = crate::diag::closest(&region, regions.iter().copied()) {
            d = d.with_help(format!("did you mean `region.{c}`?"));
        }
        self.diags.push(d);
        None
    }

    fn unique<'n>(&mut self, noun: &str, items: impl Iterator<Item = (&'n str, Option<Span>)>) {
        let mut seen = std::collections::BTreeSet::new();
        for (name, span) in items {
            if !seen.insert(name) {
                self.error(
                    span,
                    format!("{noun} `{name}` is on this map more than once"),
                );
            }
        }
    }

    fn no_labels(&mut self, file: u32, block: &Block, ident: &str) {
        if !block.labels.is_empty() {
            let span = self.span(file, block);
            self.error(
                span,
                format!("a `{ident}` block has no name, e.g. `{ident} {{ ... }}`"),
            );
        }
    }

    pub(super) fn check_colour(&mut self, span: Option<Span>, colour: &str) {
        if !is_colour(colour) {
            self.diags.push(
                Diagnostic::new(span, format!("`{colour}` is not a colour"))
                    .with_help("write a colour as #rrggbb, e.g. \"#b5482c\""),
            );
        }
    }

    /// A list of text, which must be fixed.
    pub(super) fn names(&mut self, e: &Expr, what: &str) -> Option<Vec<String>> {
        let names = match &e.kind {
            ExprKind::Array(items) => items
                .iter()
                .map(|i| match &i.kind {
                    ExprKind::String(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            _ => None,
        };
        if names.is_none() {
            self.diags.push(
                Diagnostic::new(e.span, format!("{what} must be a list of text in quotes"))
                    .with_help("e.g. `[\"move\", \"senses\"]`"),
            );
        }
        names
    }

    /// A map's `cells`: points, and `rect(from, to)` for every cell between
    /// two corners, both included, in order and each once.
    fn fixed_cells(&mut self, file: u32, attr: &Attribute, grid: &Grid) -> Option<Vec<Point>> {
        let e = self.expr(file, Some(attr))?;
        let ExprKind::Array(items) = &e.kind else {
            self.diags.push(
                Diagnostic::new(e.span, "expected a list of points with fixed numbers")
                    .with_help("e.g. `[point(3, 3), rect(point(4, 3), point(6, 5))]`"),
            );
            return None;
        };
        // A map larger than a map may be is said by `check_map`, and its
        // cells are not listed: a `rect` on it could be more than memory holds
        if grid
            .cells_across()
            .is_none_or(|(across, down)| across.max(down) > MAX_MAP_SIDE)
        {
            return None;
        }
        let mut cells: Vec<Point> = Vec::new();
        let mut seen: std::collections::BTreeSet<Point> = std::collections::BTreeSet::new();
        let mut ok = true;
        for item in items {
            let found = match &item.kind {
                ExprKind::Call(f, args) if f == "rect" => {
                    let corners = match args.as_slice() {
                        [a, b] => a.point().zip(b.point()),
                        _ => None,
                    };
                    let Some((a, b)) = corners else {
                        self.diags.push(
                            Diagnostic::new(
                                item.span,
                                "expected `rect` of two corners with fixed numbers",
                            )
                            .with_help("e.g. `rect(point(0, 0), point(1, 35))`"),
                        );
                        ok = false;
                        continue;
                    };
                    if let Some(p) = [a, b].iter().find(|p| !grid.contains(**p)) {
                        self.error(
                            item.span,
                            format!(
                                "the corner ({}, {}) of this `rect` is not on this map",
                                p.x, p.y
                            ),
                        );
                        ok = false;
                        continue;
                    }
                    match rect_cells(a, b) {
                        Some(found) => found,
                        None => {
                            self.diags.push(
                                Diagnostic::new(
                                    item.span,
                                    "the corners of a `rect` must be whole cells",
                                )
                                .with_help("e.g. `rect(point(0, 0), point(1, 35))`"),
                            );
                            ok = false;
                            continue;
                        }
                    }
                }
                _ => match item.point() {
                    Some(p) => vec![p],
                    None => {
                        self.diags.push(
                            Diagnostic::new(
                                item.span,
                                "expected a point or a `rect` with fixed numbers",
                            )
                            .with_help("e.g. `point(3, 3)` or `rect(point(4, 3), point(6, 5))`"),
                        );
                        ok = false;
                        continue;
                    }
                },
            };
            for p in found {
                if seen.insert(p) {
                    cells.push(p);
                }
            }
        }
        ok.then_some(cells)
    }

    fn fixed_points(&mut self, file: u32, attr: &Attribute) -> Option<Vec<Point>> {
        let e = self.expr(file, Some(attr))?;
        let points = match &e.kind {
            ExprKind::Array(items) => items.iter().map(Expr::point).collect(),
            _ => None,
        };
        if points.is_none() {
            self.diags.push(
                Diagnostic::new(e.span, "expected a list of points with fixed numbers")
                    .with_help("e.g. `[point(3, 3), point(4, 3)]`"),
            );
        }
        points
    }

    /// A fixed point, e.g. an entity's `at`.
    pub(super) fn point(&mut self, file: u32, attr: &Attribute) -> Option<Point> {
        let e = self.expr(file, Some(attr))?;
        let point = e.point();
        if point.is_none() {
            self.diags.push(
                Diagnostic::new(e.span, "expected a point with fixed numbers")
                    .with_help("e.g. `point(2, 7)`"),
            );
        }
        point
    }

    fn point_on(&mut self, file: u32, attr: &Attribute, grid: &Grid) -> Option<Point> {
        let p = self.point(file, attr)?;
        if !grid.contains(p) {
            let span = self.span(file, attr);
            self.error(
                span,
                format!("the point ({}, {}) is not on this map", p.x, p.y),
            );
        }
        Some(p)
    }

    fn area(&mut self, file: u32, attr: &Attribute) -> Option<crate::geometry::Area> {
        let e = self.expr(file, Some(attr))?;
        let area = e.area();
        if area.is_none() {
            self.diags.push(
                Diagnostic::new(e.span, "expected an area with fixed points and numbers")
                    .with_help("e.g. `circle(point(5, 5), 3)`"),
            );
        }
        area
    }
}

/// The whole cells from one corner to the other, column by column along each
/// row from the top, or `None` if a corner is not a whole cell.
pub(crate) fn rect_cells(a: Point, b: Point) -> Option<Vec<Point>> {
    let whole = |n: crate::decimal::Decimal| n.thousandths() % 1000 == 0;
    if ![a.x, a.y, b.x, b.y].into_iter().all(whole) {
        return None;
    }
    let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
    let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
    let (x0, x1, y0, y1) = (
        x0.thousandths() / 1000,
        x1.thousandths() / 1000,
        y0.thousandths() / 1000,
        y1.thousandths() / 1000,
    );
    let mut out = Vec::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            out.push(Point::new(
                crate::decimal::Decimal::from_thousandths(x * 1000),
                crate::decimal::Decimal::from_thousandths(y * 1000),
            ));
        }
    }
    Some(out)
}

/// Whether text is a colour in #rrggbb.
pub(crate) fn is_colour(text: &str) -> bool {
    let digits = text.strip_prefix('#').unwrap_or("");
    digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit())
}
