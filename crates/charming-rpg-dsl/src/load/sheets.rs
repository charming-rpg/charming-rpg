//! Reading `sheet` blocks: pages, columns, groups and components (see
//! Sheets in docs/dsl/sheets.md).

use hcl_edit::structure::{Attribute, Block};

use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::diag::Diagnostic;
use crate::expr::{Expr, ExprKind};
use crate::model::{
    ButtonDoes, ColumnWidth, Component, ComponentKind, EmbedDef, FigureDef, FigureSide, FigureSlot,
    FormKind, GroupLayout, ListColumn, ListFilter, SheetButton, SheetColumn, SheetDef, SheetForm,
    SheetGroup, SheetList, SheetPage, SheetPart, TrackStyle, ValueFormat,
};
use crate::shapes::{self, Shape};

/// The blocks a group or a card can hold, in the order they are written.
const PARTS: &[&str] = &[
    "card",
    "repeat",
    "stat",
    "row",
    "track",
    "chips",
    "text",
    "list",
    "abilities",
    "figure",
    "actions",
    "journal",
    "seats",
    "preview",
    "sheet",
];

/// The most a sheet's `repeat`s nest, so a sheet stays readable.
const MAX_REPEAT_DEPTH: usize = 3;

/// The shape of a part's block, which has the id of its kind, but for the
/// `sheet` which shows another sheet.
fn part_shape(ident: &str) -> Option<&'static Shape> {
    shapes::by_id(match ident {
        "sheet" => "embed",
        other => other,
    })
}

impl Loader {
    pub(super) fn read_sheet(&mut self, file: u32, block: &Block) -> Option<SheetDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("sheet `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::SHEET, None);
        let subject_type = r.attribute("subject_type");
        let theme = r.attribute("theme");
        let summary = r.attribute("summary");
        let pages = r.blocks("page");
        let forms: Vec<(FormKind, Vec<&Block>)> = FormKind::ALL
            .into_iter()
            .map(|k| (k, r.blocks(k.noun())))
            .collect();
        r.finish(&mut self.diags);
        let forms: Vec<SheetForm> = forms
            .into_iter()
            .filter_map(|(kind, blocks)| self.read_form(file, kind, &blocks, &what))
            .collect();
        if subject_type.is_none() {
            self.missing(
                file,
                block,
                "subject_type",
                format!("{what} needs `subject_type`, the type of entity it shows"),
            );
        }
        if pages.is_empty() {
            let span = self.span(file, block);
            self.diags.push(
                Diagnostic::new(span, format!("{what} has no pages"))
                    .with_help("add a `page \"<name>\" { label = \"...\" ... }` block"),
            );
        }
        let pages = pages
            .iter()
            .filter_map(|p| self.read_page(file, p, &name, &forms))
            .collect();
        Some(SheetDef {
            subject_type: self.reference(file, subject_type, &[Kind::EntityType])?,
            theme: self.string(file, theme),
            summary: self.expr(file, summary),
            pages,
            forms,
            span: self.span(file, block),
            name,
        })
    }

    /// A sheet's form of one kind, of which it has at most one.
    fn read_form(
        &mut self,
        file: u32,
        kind: FormKind,
        blocks: &[&Block],
        sheet: &str,
    ) -> Option<SheetForm> {
        let noun = kind.noun();
        let (first, more) = blocks.split_first()?;
        if let Some(again) = more.first() {
            let span = self.span(file, *again);
            self.diags.push(
                Diagnostic::new(span, format!("{sheet} has two `{noun}` forms")).with_help(
                    format!("a sheet has at most one `{noun}`, drawn wherever a `{noun}` is"),
                ),
            );
        }
        if !first.labels.is_empty() {
            let span = self.span(file, *first);
            self.error(
                span,
                format!("a `{noun}` has no name, e.g. `{noun} {{ stat {{ ... }} }}`"),
            );
        }
        let shape = match kind {
            FormKind::Line => &shapes::LINE,
            FormKind::Card => &shapes::CARD_FORM,
            FormKind::Badge => &shapes::SHEET_BADGE,
        };
        let mut r =
            Reader::new(file, &first.body, format!("the `{noun}` of {sheet}")).shaped(shape, None);
        let parts = self.part_blocks(&mut r);
        r.finish(&mut self.diags);
        Some(SheetForm {
            kind,
            parts: self.read_parts(file, &parts, 0),
            span: self.span(file, *first),
        })
    }

    fn read_page(
        &mut self,
        file: u32,
        block: &Block,
        sheet: &str,
        forms: &[SheetForm],
    ) -> Option<SheetPage> {
        let name = self.nested_name(file, block)?;
        let what = format!("page `{name}` of sheet `{sheet}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::PAGE, None);
        let label = r.attribute("label");
        let when = r.attribute("when");
        let visible = r.attribute("visible");
        let columns = r.blocks("column");
        let groups = r.blocks("group");
        r.finish(&mut self.diags);
        if label.is_none() {
            self.missing(
                file,
                block,
                "label",
                format!("{what} needs `label`, the name on its tab"),
            );
        }
        let columns = match (columns.is_empty(), groups.is_empty()) {
            // Groups written straight in a page are one column of them.
            (true, _) => vec![SheetColumn {
                width: ColumnWidth::Wide,
                groups: groups
                    .iter()
                    .filter_map(|g| self.read_group(file, g, forms))
                    .collect(),
            }],
            (false, true) => columns
                .iter()
                .map(|c| self.read_sheet_column(file, c, &what, forms))
                .collect(),
            (false, false) => {
                let span = self.span(file, groups[0]);
                self.diags.push(
                    Diagnostic::new(
                        span,
                        format!("{what} has both columns and groups outside them"),
                    )
                    .with_help(
                        "put every group in a `column`, or write no columns, for one column",
                    ),
                );
                Vec::new()
            }
        };
        Some(SheetPage {
            label: self.string(file, label)?,
            when: self.expr(file, when),
            visible: self.expr(file, visible),
            columns,
            span: self.span(file, block),
            name,
        })
    }

    fn read_sheet_column(
        &mut self,
        file: u32,
        block: &Block,
        page: &str,
        forms: &[SheetForm],
    ) -> SheetColumn {
        if !block.labels.is_empty() {
            let span = self.span(file, block);
            self.error(
                span,
                "a `column` has no name, e.g. `column { width = \"wide\" ... }`",
            );
        }
        let mut r = Reader::new(file, &block.body, format!("a column of {page}"))
            .shaped(&shapes::PAGE_COLUMN, None);
        let width = r.attribute("width");
        let groups = r.blocks("group");
        r.finish(&mut self.diags);
        let words = [
            ("narrow", ColumnWidth::Narrow),
            ("medium", ColumnWidth::Medium),
            ("wide", ColumnWidth::Wide),
        ];
        let width = self
            .keyword(file, width, "width", &words)
            .unwrap_or(ColumnWidth::Medium);
        SheetColumn {
            width,
            groups: groups
                .iter()
                .filter_map(|g| self.read_group(file, g, forms))
                .collect(),
        }
    }

    /// A group, with the parts of the sheet's own form it shows first, if it
    /// names one, then its own.
    fn read_group(&mut self, file: u32, block: &Block, forms: &[SheetForm]) -> Option<SheetGroup> {
        let name = self.nested_name(file, block)?;
        let what = format!("group `{name}`");
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::SHEET_GROUP, None);
        let label = r.attribute("label");
        let help = r.attribute("help");
        let layout = r.attribute("layout");
        let when = r.attribute("when");
        let visible = r.attribute("visible");
        let scroll = r.attribute("scroll");
        let compact = r.attribute("compact");
        let form = r.attribute("form");
        let own = self.part_blocks(&mut r);
        r.finish(&mut self.diags);
        let kinds = FormKind::ALL.map(|k| (k.noun(), k));
        let mut parts = Vec::new();
        if let Some(kind) = self.keyword(file, form, "form", &kinds) {
            match forms.iter().find(|f| f.kind == kind) {
                Some(f) => parts.clone_from(&f.parts),
                None => {
                    let noun = kind.noun();
                    let span = form.and_then(|f| self.span(file, &f.value));
                    self.diags.push(
                        Diagnostic::new(
                            span,
                            format!(
                                "group `{name}` shows its sheet's `{noun}`, and the sheet has none"
                            ),
                        )
                        .with_help(format!(
                            "write the sheet a `{noun} {{ ... }}`, or write the group's parts in it"
                        )),
                    );
                }
            }
        }
        parts.extend(self.read_parts(file, &own, 0));
        let words = [
            ("rows", GroupLayout::Rows),
            ("cards", GroupLayout::Cards),
            ("badges", GroupLayout::Badges),
            ("grid", GroupLayout::Grid),
            ("prose", GroupLayout::Prose),
        ];
        let layout = self
            .keyword(file, layout, "layout", &words)
            .unwrap_or(GroupLayout::Rows);
        Some(SheetGroup {
            label: self.expr(file, label),
            help: self.expr(file, help),
            layout,
            when: self.expr(file, when),
            visible: self.expr(file, visible),
            scroll: self.bool(file, scroll),
            compact: self.bool(file, compact),
            parts,
            span: self.span(file, block),
            name,
        })
    }

    /// The part blocks of a body, in the order written.
    fn part_blocks<'a>(&self, r: &mut Reader<'a>) -> Vec<&'a Block> {
        let mut found: Vec<&Block> = PARTS.iter().flat_map(|p| r.blocks(p)).collect();
        found.sort_by_key(|b| hcl_edit::Span::span(*b).map_or(0, |s| s.start));
        found
    }

    fn read_parts(&mut self, file: u32, blocks: &[&Block], depth: usize) -> Vec<SheetPart> {
        blocks
            .iter()
            .filter_map(|b| self.read_part(file, b, depth))
            .collect()
    }

    fn read_part(&mut self, file: u32, block: &Block, depth: usize) -> Option<SheetPart> {
        let ident = block.ident.as_str();
        if ident == "repeat" {
            return self.read_repeat(file, block, depth);
        }
        if block.labels.len() > 1 {
            let span = self.span(file, block);
            self.error(span, format!("a `{ident}` has at most one name"));
            return None;
        }
        let name = block.labels.first().map(|l| label_text(l).to_string());
        let what = match &name {
            Some(n) => format!("{ident} `{n}`"),
            None => format!("a `{ident}`"),
        };
        let mut r = Reader::new(file, &block.body, what.clone());
        if let Some(shape) = part_shape(ident) {
            r = r.shaped(shape, None);
        }
        let label = r.attribute("label");
        let help = r.attribute("help");
        let when = r.attribute("when");
        let visible = r.attribute("visible");
        let kind = self.read_component(file, block, &mut r, &what, depth);
        r.finish(&mut self.diags);
        Some(SheetPart::Component(Box::new(Component {
            label: self.expr(file, label),
            help: self.expr(file, help),
            when: self.expr(file, when),
            visible: self.expr(file, visible),
            kind: kind?,
            span: self.span(file, block),
            name,
        })))
    }

    fn read_repeat(&mut self, file: u32, block: &Block, depth: usize) -> Option<SheetPart> {
        let span = self.span(file, block);
        if !block.labels.is_empty() {
            self.error(
                span,
                "a `repeat` has no name; its entries are named by what it goes over",
            );
        }
        if depth >= MAX_REPEAT_DEPTH {
            self.diags.push(
                Diagnostic::new(span, format!("`repeat` nests more than {MAX_REPEAT_DEPTH} deep"))
                    .with_help("a sheet this deep is hard to read; put what is inside on a page, or in a `list`"),
            );
            return None;
        }
        let mut r = Reader::new(file, &block.body, "a `repeat`").shaped(&shapes::REPEAT, None);
        let for_each = r.attribute("for_each");
        let selects = r.blocks("select");
        let parts = self.part_blocks(&mut r);
        r.finish(&mut self.diags);
        // A list or a table, or a selector, but not both
        let select = match (selects.as_slice(), for_each.is_some()) {
            ([], _) => None,
            ([s], false) => Some(Box::new(self.read_select(file, s))),
            _ => {
                self.error(
                    span,
                    "a `repeat` goes over one thing: give it `for_each` or a `select` block, not both",
                );
                return None;
            }
        };
        let for_each = match select {
            Some(_) => crate::expr::Expr::new(crate::expr::ExprKind::Null, span),
            None => self.required_expr(file, for_each, block, "for_each", "a `repeat`")?,
        };
        Some(SheetPart::Repeat {
            for_each,
            select,
            parts: self.read_parts(file, &parts, depth + 1),
            span,
        })
    }

    /// What one kind of component has of its own.
    fn read_component(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
        depth: usize,
    ) -> Option<ComponentKind> {
        let needs = |this: &mut Self, attr: Option<&Attribute>, key: &str| {
            this.required_expr(file, attr, block, key, what)
        };
        Some(match block.ident.as_str() {
            "card" => {
                let parts = self.part_blocks(r);
                ComponentKind::Card {
                    parts: self.read_parts(file, &parts, depth),
                }
            }
            "stat" => return self.read_stat(file, block, r, what),
            "row" => {
                let value = r.attribute("value");
                let format = r.attribute("format");
                let mark = r.attribute("mark");
                let source = r.attribute("source");
                let opens = r.attribute("opens");
                ComponentKind::Row {
                    value: needs(self, value, "value")?,
                    format: self.format(file, format),
                    mark: self.expr(file, mark),
                    source: self.expr(file, source),
                    opens: self.string(file, opens),
                }
            }
            "track" => return self.read_track(file, block, r, what),
            "chips" => {
                let items = r.attribute("items");
                let source = r.attribute("source");
                let mark = r.attribute("mark");
                let empty = r.attribute("empty");
                ComponentKind::Chips {
                    items: needs(self, items, "items")?,
                    source: self.expr(file, source),
                    mark: self.expr(file, mark),
                    empty: self.expr(file, empty),
                }
            }
            "text" => {
                let value = r.attribute("value");
                if let Some(a) = value {
                    super::reader::note_prose(file, "text", a);
                }
                ComponentKind::Text {
                    value: needs(self, value, "value")?,
                }
            }
            "list" => ComponentKind::List(Box::new(self.read_list(file, block, r, what)?)),
            "abilities" => {
                let of = r.attribute("of");
                let kind = r.attribute("kind");
                let empty = r.attribute("empty");
                ComponentKind::Abilities {
                    of: self.expr(file, of),
                    kind: kind.and_then(|k| self.reference(file, Some(k), &[Kind::EntityType])),
                    empty: self.expr(file, empty),
                }
            }
            "figure" => ComponentKind::Figure(Box::new(self.read_figure(file, block, r, what)?)),
            "actions" => return self.read_actions(file, r),
            "journal" => return self.read_journal(file, block, r, what),
            "seats" => ComponentKind::Seats,
            "preview" => return self.read_preview(file, block, r, what),
            "sheet" => return self.read_embedded_sheet(file, block, r, what),
            _ => return None,
        })
    }

    /// Reads a `stat`.
    fn read_stat(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
    ) -> Option<ComponentKind> {
        let value = r.attribute("value");
        let small = r.attribute("small");
        let format = r.attribute("format");
        let shape = r.attribute("shape");
        let source = r.attribute("source");
        let opens = r.attribute("opens");
        Some(ComponentKind::Stat {
            value: self.required_expr(file, value, block, "value", what)?,
            small: self.expr(file, small),
            format: self.format(file, format),
            shape: self.string(file, shape),
            source: self.expr(file, source),
            opens: self.string(file, opens),
        })
    }

    /// Reads a `track`.
    fn read_track(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
    ) -> Option<ComponentKind> {
        let value = r.attribute("value");
        let max = r.attribute("max");
        let style = r.attribute("style");
        let back = r.attribute("back");
        let bands = r.attribute("bands");
        let words = [
            ("bar", TrackStyle::Bar),
            ("pips", TrackStyle::Pips),
            ("boxes", TrackStyle::Boxes),
            ("dial", TrackStyle::Dial),
        ];
        let style = self
            .keyword(file, style, "style", &words)
            .unwrap_or(TrackStyle::Bar);
        Some(ComponentKind::Track {
            value: self.required_expr(file, value, block, "value", what)?,
            max: self.expr(file, max),
            style,
            back: self.expr(file, back),
            bands: self.bool(file, bands),
        })
    }

    /// Reads an `actions` component.
    fn read_actions(&mut self, file: u32, r: &mut Reader<'_>) -> Option<ComponentKind> {
        // Actions, commands and asks, in the order written.
        let mut buttons: Vec<&Block> = r
            .blocks("action")
            .into_iter()
            .chain(r.blocks("command"))
            .chain(r.blocks("ask"))
            .collect();
        buttons.sort_by_key(|b| hcl_edit::Span::span(*b).map_or(0, |s| s.start));
        Some(ComponentKind::Actions {
            buttons: buttons
                .iter()
                .filter_map(|b| self.read_button(file, b))
                .collect(),
        })
    }

    /// Reads a `journal`.
    fn read_journal(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
    ) -> Option<ComponentKind> {
        let about = r.attribute("about");
        let limit = r.attribute("limit");
        let limit = limit.and_then(|l| {
            self.count(
                file,
                l,
                "`limit` is how many entries, a whole number of 1 or more",
            )
        });
        Some(ComponentKind::Journal {
            about: self.required_expr(file, about, block, "about", what)?,
            limit,
        })
    }

    /// Reads a `preview`.
    fn read_preview(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
    ) -> Option<ComponentKind> {
        let command = r.attribute("command");
        let rows = r.attribute("rows");
        if command.is_none() {
            self.missing(file, block, "command", format!("{what} needs `command`"));
        }
        let rows = match self.expr(file, rows) {
            Some(Expr {
                kind: ExprKind::Array(items),
                ..
            }) => items,
            Some(e) => {
                self.error(
                    e.span,
                    "`rows` is a list of values, e.g. `[subject.LIFE_MAX]`",
                );
                Vec::new()
            }
            None => {
                self.missing(
                    file,
                    block,
                    "rows",
                    format!("{what} needs `rows`, the values to show before and after"),
                );
                Vec::new()
            }
        };
        Some(ComponentKind::Preview {
            command: self.reference(file, command, &[Kind::Command])?,
            rows,
        })
    }

    /// Reads a `sheet` component, one sheet shown inside another.
    fn read_embedded_sheet(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
    ) -> Option<ComponentKind> {
        let sheet = r.attribute("sheet");
        let of = r.attribute("of");
        let page = r.attribute("page");
        let form = r.attribute("form");
        if sheet.is_none() {
            self.missing(
                file,
                block,
                "sheet",
                format!("{what} needs `sheet`, the sheet it shows"),
            );
        }
        let form = self
            .keyword(file, form, "form", &[("line", "line"), ("card", "card")])
            .and_then(FormKind::named);
        let page = self.string(file, page);
        if page.is_some() && form.is_some() {
            let span = self.span(file, block);
            self.diags.push(
                Diagnostic::new(span, format!("{what} gives both `page` and `form`"))
                    .with_help("it shows one page of the sheet, or one form of it, not both"),
            );
        }
        Some(ComponentKind::Sheet(Box::new(EmbedDef {
            sheet: self.reference(file, sheet, &[Kind::Sheet])?,
            of: self.expr(file, of),
            page,
            form,
        })))
    }

    fn read_list(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
    ) -> Option<SheetList> {
        let items = r.attribute("items");
        let group_by = r.attribute("group_by");
        let mark = r.attribute("mark");
        let source = r.attribute("source");
        let action = r.attribute("action");
        let detail = r.attribute("detail");
        let columns = r.blocks("column");
        let filters = r.blocks("filter");
        let items = self.required_expr(file, items, block, "items", what)?;
        let columns = columns
            .iter()
            .filter_map(|c| {
                let name = self.nested_name(file, c)?;
                let what = format!("column `{name}`");
                let mut r =
                    Reader::new(file, &c.body, what.clone()).shaped(&shapes::LIST_COLUMN, None);
                let label = r.attribute("label");
                let value = r.attribute("value");
                let format = r.attribute("format");
                r.finish(&mut self.diags);
                Some(ListColumn {
                    label: self.string(file, label).unwrap_or_else(|| name.clone()),
                    value: self.required_expr(file, value, c, "value", &what)?,
                    format: self.format(file, format),
                    name,
                })
            })
            .collect();
        let filters = filters
            .iter()
            .filter_map(|f| {
                let name = self.nested_name(file, f)?;
                let what = format!("filter `{name}`");
                let mut r =
                    Reader::new(file, &f.body, what.clone()).shaped(&shapes::LIST_FILTER, None);
                let label = r.attribute("label");
                let when = r.attribute("when");
                r.finish(&mut self.diags);
                Some(ListFilter {
                    label: self.string(file, label).unwrap_or_else(|| name.clone()),
                    when: self.required_expr(file, when, f, "when", &what)?,
                    name,
                })
            })
            .collect();
        Some(SheetList {
            items,
            group_by: self.expr(file, group_by),
            columns,
            filters,
            mark: self.expr(file, mark),
            source: self.expr(file, source),
            action: match action {
                Some(a) => Some(self.reference(file, Some(a), &[Kind::Action])?),
                None => None,
            },
            detail: match detail {
                Some(d) => Some(self.reference(file, Some(d), &[Kind::Sheet])?),
                None => None,
            },
        })
    }

    fn read_figure(
        &mut self,
        file: u32,
        block: &Block,
        r: &mut Reader<'_>,
        what: &str,
    ) -> Option<FigureDef> {
        let image = r.attribute("image");
        let slots = r.blocks("slot");
        if image.is_none() {
            self.missing(
                file,
                block,
                "image",
                format!("{what} needs `image`, an SVG file of the sheet's theme"),
            );
        }
        let slots = slots
            .iter()
            .filter_map(|s| {
                let name = self.nested_name(file, s)?;
                let what = format!("slot `{name}` of the figure");
                let mut r =
                    Reader::new(file, &s.body, what.clone()).shaped(&shapes::FIGURE_SLOT, None);
                let label = r.attribute("label");
                let holds = r.attribute("holds");
                let anchor = r.attribute("anchor");
                let side = r.attribute("side");
                let worn = r.attribute("worn");
                r.finish(&mut self.diags);
                if anchor.is_none() {
                    self.missing(
                        file,
                        s,
                        "anchor",
                        format!("{what} needs `anchor`, the id of an element of the picture"),
                    );
                }
                let words = [("left", FigureSide::Left), ("right", FigureSide::Right)];
                let side = self
                    .keyword(file, side, "side", &words)
                    .unwrap_or(FigureSide::Left);
                // What a slot holds is `subject.<slot>` unless it says.
                let holds = self.expr(file, holds).unwrap_or_else(|| Expr {
                    kind: ExprKind::GetAttr(
                        Box::new(Expr {
                            kind: ExprKind::Var("subject".into()),
                            span: None,
                        }),
                        name.clone(),
                    ),
                    span: self.span(file, *s),
                });
                Some(FigureSlot {
                    label: self.expr(file, label),
                    holds,
                    anchor: self.string(file, anchor)?,
                    side,
                    worn: self.string(file, worn),
                    name,
                })
            })
            .collect();
        Some(FigureDef {
            image: self.string(file, image)?,
            slots,
        })
    }

    /// A button: `action "<name>" { action = ... }`, the subject's action,
    /// `command "<command>" { ... }`, the GM's command on the subject, which
    /// is the command its name says unless `command` does, or likewise
    /// `ask "<ask>" { ... }`, the GM's ask of the subject (see Asks in docs/dsl/asks.md).
    fn read_button(&mut self, file: u32, block: &Block) -> Option<SheetButton> {
        let name = self.nested_name(file, block)?;
        let kind: &'static str = match block.ident.as_str() {
            "command" => "command",
            "ask" => "ask",
            _ => "action",
        };
        let is_command = kind != "action";
        let what = format!("{} `{name}`", if is_command { kind } else { "button" });
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(
            match kind {
                "command" => &shapes::BUTTON_COMMAND,
                "ask" => &shapes::BUTTON_ASK,
                _ => &shapes::BUTTON_ACTION,
            },
            None,
        );
        let label = r.attribute("label");
        let action = (!is_command).then(|| r.attribute("action")).flatten();
        let command = is_command.then(|| r.attribute(kind)).flatten();
        let inputs = r.attribute("inputs");
        r.finish(&mut self.diags);
        if !is_command && action.is_none() {
            self.missing(file, block, "action", format!("{what} needs `action`"));
        }
        let inputs = match self.expr(file, inputs) {
            None => Vec::new(),
            Some(Expr {
                kind: ExprKind::Object(fields),
                ..
            }) => fields,
            Some(e) => {
                self.error(
                    e.span,
                    "`inputs` gives each input by name, e.g. `{ item = subject.pack }`",
                );
                Vec::new()
            }
        };
        let does = if is_command {
            let of = if kind == "ask" {
                Kind::Ask
            } else {
                Kind::Command
            };
            let named = match command {
                Some(c) => self.reference(file, Some(c), &[of])?,
                None => {
                    let e = Expr {
                        kind: ExprKind::Var(name.clone()),
                        span: self.span(file, block),
                    };
                    self.resolve_expr(&e, &[of])?
                }
            };
            if kind == "ask" {
                ButtonDoes::Ask(named)
            } else {
                ButtonDoes::Command(named)
            }
        } else {
            ButtonDoes::Action(self.reference(file, action, &[Kind::Action])?)
        };
        Some(SheetButton {
            label: self.expr(file, label),
            does,
            inputs,
            name,
        })
    }

    pub(super) fn format(&mut self, file: u32, attr: Option<&Attribute>) -> ValueFormat {
        let words = [
            ("plain", ValueFormat::Plain),
            ("signed", ValueFormat::Signed),
            ("dice", ValueFormat::Dice),
            ("distance", ValueFormat::Distance),
            ("count", ValueFormat::Count),
        ];
        self.keyword(file, attr, "format", &words)
            .unwrap_or(ValueFormat::Plain)
    }
}
