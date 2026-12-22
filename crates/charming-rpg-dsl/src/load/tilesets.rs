//! Reading `tileset` blocks, the grounds and walls maps are drawn with (see
//! Tile sets in docs/dsl/maps.md). A set lives in a folder, `content/tilesets/<name>`,
//! beside `content/systems`, with its pictures; any map can name it. A world
//! keeps only the names, so the server reads the sets again with
//! [`load_tilesets`].

use std::path::Path;

use hcl_edit::structure::{Attribute, Block};

use super::reader::{Reader, label_text};
use super::{Failure, Loader};
use crate::decimal::Decimal;
use crate::diag::{Diagnostic, SourceMap, Span};
use crate::model::{MapDef, TileGroundDef, TileWallDef, TilesetDef, is_art_file};
use crate::shapes;

/// How many cells a ground's picture covers if it does not say, and a
/// wall's; and the most either may.
const GROUND_SPAN: u32 = 4;
const WALL_SPAN: u32 = 2;
const MAX_SPAN: i64 = 64;

/// Every set in `tilesets` beside the `systems` folder of each of `dirs`.
pub(super) fn shared_tilesets(dirs: &[std::path::PathBuf]) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        let Some(systems) = dir.parent() else {
            continue;
        };
        if systems.file_name().is_none_or(|n| n != "systems") {
            continue;
        }
        let Some(root) = systems.parent() else {
            continue;
        };
        for path in tileset_files(&root.join("tilesets")) {
            if !found.contains(&path) {
                found.push(path);
            }
        }
    }
    found
}

/// The `tileset.charmrpg` of each folder of `dir`, in the order of their names.
fn tileset_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<_> = entries
        .flatten()
        .map(|e| e.path().join("tileset.charmrpg"))
        .filter(|p| p.is_file())
        .collect();
    found.sort();
    found
}

/// Every tile set in `dir`, e.g. `content/tilesets`, as the server reads
/// them: none if there is no such folder, or what is wrong with any.
pub fn load_tilesets(dir: &Path) -> Result<Vec<TilesetDef>, Failure> {
    let mut sources = SourceMap::default();
    let mut diagnostics = Vec::new();
    for path in tileset_files(dir) {
        super::read_into(&mut sources, &mut diagnostics, &path);
    }
    if !diagnostics.is_empty() {
        return Err(Failure {
            sources,
            diagnostics,
        });
    }
    let mut loader = Loader::new(sources);
    loader.from_disk = true;
    let bodies = loader.parse_all();
    let blocks = loader.collect_blocks(&bodies);
    let sets = blocks.get("tileset").cloned().unwrap_or_default();
    let others: Vec<String> = blocks
        .keys()
        .filter(|k| **k != "tileset")
        .map(|k| k.to_string())
        .collect();
    for ident in others {
        for (file, b) in blocks.get(ident.as_str()).cloned().unwrap_or_default() {
            let span = loader.span(file, b);
            loader.error(
                span,
                format!("a `tileset.charmrpg` holds only a `tileset`, not `{ident}`"),
            );
        }
    }
    let read = loader.read_tilesets(&sets);
    if loader.diags.is_empty() {
        Ok(read)
    } else {
        Err(Failure {
            sources: loader.sources,
            diagnostics: loader.diags,
        })
    }
}

impl Loader {
    /// Every `tileset` block, checked, and each name once.
    pub(super) fn read_tilesets(&mut self, blocks: &[(u32, &Block)]) -> Vec<TilesetDef> {
        let mut sets: Vec<TilesetDef> = Vec::new();
        for (file, block) in blocks {
            let Some(set) = self.read_tileset(*file, block) else {
                continue;
            };
            if sets.iter().any(|s| s.name == set.name) {
                self.error(
                    set.span,
                    format!("there is more than one tile set `{}`", set.name),
                );
                continue;
            }
            sets.push(set);
        }
        sets
    }

    fn read_tileset(&mut self, file: u32, block: &Block) -> Option<TilesetDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("tile set `{name}`");
        let path = self.sources.files.get(file as usize)?.path.clone();
        let dir = Path::new(&path)
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let span = self.span(file, block);
        if Path::new(&dir)
            .file_name()
            .is_some_and(|f| f != name.as_str())
        {
            self.diags.push(
                Diagnostic::new(span, format!("{what} is in a folder of another name")).with_help(
                    format!(
                        "a tile set lives in `tilesets/{name}`, so it can be found by its name"
                    ),
                ),
            );
        }
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::TILESET, None);
        let label = r.attribute("label");
        let licence = r.attribute("licence");
        let credit = r.attribute("credit");
        let source = r.attribute("source");
        let order = r.attribute("order");
        let ground_blocks = r.blocks("ground");
        let wall_blocks = r.blocks("wall");
        r.finish(&mut self.diags);
        let licence = self.string(file, licence);
        let mut grounds = Vec::new();
        for b in ground_blocks {
            if let Some(g) = self.read_tile_ground(file, b, &dir) {
                if grounds
                    .iter()
                    .any(|o: &(TileGroundDef, Option<Span>)| o.0.name == g.0.name)
                {
                    self.error(
                        g.1,
                        format!("{what} has more than one ground `{}`", g.0.name),
                    );
                } else {
                    grounds.push(g);
                }
            }
        }
        let mut walls: Vec<TileWallDef> = Vec::new();
        for b in wall_blocks {
            if let Some(w) = self.read_tile_wall(file, b, &dir) {
                if walls.iter().any(|o| o.name == w.name) {
                    let span = self.span(file, b);
                    self.error(span, format!("{what} has more than one wall `{}`", w.name));
                } else {
                    walls.push(w);
                }
            }
        }
        if licence.is_none()
            && let Some((g, gspan)) = grounds.iter().find(|(g, _)| g.licence.is_none())
        {
            {
                self.diags.push(
                    Diagnostic::new(*gspan, format!("{what} gives no licence, nor does its ground `{}`", g.name))
                        .with_help("give the set a `licence`, an SPDX identifier, e.g. `licence = \"CC0-1.0\"`, or each ground its own"),
                );
            }
        }
        // Grounds are kept in `order`, lowest first
        let order_span = order.and_then(|a| self.span(file, a));
        if order.is_none() {
            self.missing(file, block, "order", format!("{what} needs `order`"));
        }
        let order = match self.expr(file, order) {
            Some(e) => self.names(&e, "`order`").unwrap_or_default(),
            None => Vec::new(),
        };
        let mut ordered = Vec::new();
        for n in &order {
            match grounds.iter().position(|(g, _)| &g.name == n) {
                Some(i) if !ordered.iter().any(|g: &TileGroundDef| &g.name == n) => {
                    ordered.push(grounds[i].0.clone());
                }
                Some(_) => self.error(order_span, format!("`order` names the ground `{n}` twice")),
                None => {
                    let mut d = Diagnostic::new(order_span, format!("{what} has no ground `{n}`"));
                    if let Some(c) =
                        crate::diag::closest(n, grounds.iter().map(|(g, _)| g.name.as_str()))
                    {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                }
            }
        }
        if !order.is_empty() || order_span.is_some() {
            for (g, gspan) in &grounds {
                if !order.contains(&g.name) {
                    self.diags.push(
                        Diagnostic::new(*gspan, format!("the ground `{}` is not in `order`", g.name))
                            .with_help("`order` names every ground once, lowest first, so the page knows which is drawn over which"),
                    );
                }
            }
        }
        Some(TilesetDef {
            label: self.string(file, label),
            licence,
            credit: self.string(file, credit),
            source: self.string(file, source),
            grounds: ordered,
            walls,
            dir,
            span,
            name,
        })
    }

    fn read_tile_ground(
        &mut self,
        file: u32,
        block: &Block,
        dir: &str,
    ) -> Option<(TileGroundDef, Option<Span>)> {
        let name = self.nested_name(file, block)?;
        let what = format!("ground `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::TILESET_GROUND, Some("tileset"));
        let label = r.attribute("label");
        let image = r.attribute("image");
        let span = r.attribute("span");
        let turn = r.attribute("turn");
        let color = r.attribute("color");
        let licence = r.attribute("licence");
        let credit = r.attribute("credit");
        r.finish(&mut self.diags);
        if image.is_none() {
            self.missing(file, block, "image", format!("{what} needs `image`"));
        }
        let e = self.expr(file, image)?;
        let images = self.names(&e, "`image`")?;
        let image_span = image.and_then(|a| self.span(file, a));
        if images.is_empty() {
            self.error(image_span, format!("{what} needs at least one picture"));
        }
        for picture in &images {
            self.check_tile_picture(image_span, dir, picture);
        }
        let color_span = color.and_then(|a| self.span(file, a));
        let color = self.string(file, color);
        if let Some(c) = &color {
            self.check_colour(color_span, c);
        }
        Some((
            TileGroundDef {
                label: self.string(file, label),
                images,
                span_cells: self.tile_span(file, span, GROUND_SPAN),
                turn: self.bool(file, turn),
                color,
                licence: self.string(file, licence),
                credit: self.string(file, credit),
                name,
            },
            self.span(file, block),
        ))
    }

    fn read_tile_wall(&mut self, file: u32, block: &Block, dir: &str) -> Option<TileWallDef> {
        let name = self.nested_name(file, block)?;
        let what = format!("wall `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::TILESET_WALL, Some("tileset"));
        let label = r.attribute("label");
        let image = r.attribute("image");
        let width = r.attribute("width");
        let span = r.attribute("span");
        r.finish(&mut self.diags);
        let image_span = image.and_then(|a| self.span(file, a));
        let image = self.required_string(file, image, block, "image", &what)?;
        self.check_tile_picture(image_span, dir, &image);
        if width.is_none() {
            self.missing(file, block, "width", format!("{what} needs `width`"));
        }
        let e = self.expr(file, Some(width?))?;
        let width = match e.number() {
            Some(n) if n > Decimal::ZERO && Decimal::from_int(1).is_some_and(|one| n <= one) => n,
            _ => {
                self.error(
                    e.span,
                    "`width` must be above 0 and at most 1, a fraction of a cell",
                );
                return None;
            }
        };
        Some(TileWallDef {
            label: self.string(file, label),
            image,
            width,
            span_cells: self.tile_span(file, span, WALL_SPAN),
            name,
        })
    }

    /// A picture's name, which must be a file of the set's folder.
    fn check_tile_picture(&mut self, span: Option<Span>, dir: &str, picture: &str) {
        if !is_art_file(picture) {
            self.diags.push(
                Diagnostic::new(span, format!("`{picture}` cannot be a tile set's picture"))
                    .with_help("name a file in the set's folder, in lower case, ending .webp, .png or .jpg, e.g. \"grass.webp\""),
            );
        } else if self.from_disk && !dir.is_empty() && !Path::new(dir).join(picture).is_file() {
            self.error(span, format!("there is no picture `{picture}` in {dir}"));
        }
    }

    fn tile_span(&mut self, file: u32, attr: Option<&Attribute>, default: u32) -> u32 {
        let Some(a) = attr else {
            return default;
        };
        match self.number(file, Some(a)) {
            Some(n) if (1..=MAX_SPAN).contains(&n) => u32::try_from(n).unwrap_or(default),
            Some(_) => {
                let span = self.span(file, a);
                self.error(span, format!("`span` must be from 1 to {MAX_SPAN} cells"));
                default
            }
            None => default,
        }
    }

    /// A map's grounds, base and walls' looks, held to the tile sets it
    /// names, where the sets were read.
    pub(super) fn check_map_tilesets(&mut self, map: &MapDef) {
        if map.tilesets.is_empty() {
            let named = map.base.is_some()
                || map.wall_look.is_some()
                || !map.grounds.is_empty()
                || map.terrain.iter().any(|t| t.ground.is_some())
                || map.walls.iter().any(|w| w.look.is_some());
            if named {
                self.diags.push(
                    Diagnostic::new(
                        map.span,
                        "this map paints grounds or walls' looks, but names no tile sets",
                    )
                    .with_help("name the sets they are from, e.g. `tilesets = [\"plains\"]`"),
                );
            }
            return;
        }
        // A design in memory has no sets to hold it to
        if self.tilesets.is_empty() && !self.from_disk {
            return;
        }
        let mut grounds: Vec<String> = Vec::new();
        let mut walls: Vec<String> = Vec::new();
        for name in &map.tilesets {
            match self.tilesets.iter().find(|s| &s.name == name) {
                Some(set) => {
                    grounds.extend(set.grounds.iter().map(|g| g.name.clone()));
                    walls.extend(set.walls.iter().map(|w| w.name.clone()));
                }
                None => {
                    let mut d = Diagnostic::new(map.span, format!("there is no tile set `{name}`"));
                    d = match crate::diag::closest(
                        name,
                        self.tilesets.iter().map(|s| s.name.as_str()),
                    ) {
                        Some(c) => d.with_help(format!("did you mean `{c}`?")),
                        None => {
                            d.with_help("a tile set is a folder of `tilesets`, beside `systems`")
                        }
                    };
                    self.diags.push(d);
                }
            }
        }
        let ground_named = |this: &mut Self, name: &str, span: Option<Span>| {
            if !grounds.iter().any(|g| g == name) {
                let mut d = Diagnostic::new(
                    span,
                    format!("no tile set of this map has a ground `{name}`"),
                );
                if let Some(c) = crate::diag::closest(name, grounds.iter().map(String::as_str)) {
                    d = d.with_help(format!("did you mean `{c}`?"));
                }
                this.diags.push(d);
            }
        };
        if let Some(base) = &map.base {
            ground_named(self, base, map.span);
        }
        for g in &map.grounds {
            ground_named(self, &g.name, g.span);
        }
        for t in &map.terrain {
            if let Some(g) = &t.ground {
                ground_named(self, g, t.span);
            }
        }
        let wall_named = |this: &mut Self, name: &str, span: Option<Span>| {
            if !walls.iter().any(|w| w == name) {
                let mut d =
                    Diagnostic::new(span, format!("no tile set of this map has a wall `{name}`"));
                if let Some(c) = crate::diag::closest(name, walls.iter().map(String::as_str)) {
                    d = d.with_help(format!("did you mean `{c}`?"));
                }
                this.diags.push(d);
            }
        };
        if let Some(look) = &map.wall_look {
            wall_named(self, look, map.span);
        }
        for w in &map.walls {
            if let Some(look) = &w.look {
                wall_named(self, look, w.span);
            }
        }
    }
}
