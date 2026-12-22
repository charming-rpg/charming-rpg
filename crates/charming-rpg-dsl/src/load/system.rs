//! A game system's own blocks: its turns, time, types and events.

use hcl_edit::structure::{Attribute, Block};

use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::diag::Diagnostic;
use crate::expr::{Expr, ExprKind};
use crate::model::{
    AttrType, AttributeDef, DefinitionDef, DerivedDef, EntityTypeDef, EventDef, HolderDef, ORIGIN,
    ParamType, PartyDef, ProgressionDef, Rolled, SystemDef, SystemKind, TimeDef, TimeUnitDef,
    TurnMode, TurnsDef, WorthDef, is_art_file,
};
use crate::model::{Given, GrantDef, RechargeDef};
use crate::shapes;

impl Loader {
    /// A definition's picture, which a game system's own file holds to a
    /// file of its `art` folder, where the files are read from disk.
    fn check_art_picture(&mut self, file: u32, span: Option<crate::diag::Span>, picture: &str) {
        let Some(art) = self.art_folder(file) else {
            return;
        };
        // A warning, not an error: a picture missing must not stop a game
        // system loading on a server, where its options are drawn without
        // it (see Definitions in docs/dsl/definitions.md)
        if !art.join(picture).is_file() {
            self.picture_warnings.push(
                Diagnostic::new(
                    span,
                    format!("there is no picture `{picture}` in {}", art.display()),
                )
                .with_help("the option is drawn without a picture until the file is there"),
            );
        }
    }

    /// The `art` folder of the game system a file is in, where the files are
    /// read from disk.
    pub(super) fn art_folder(&self, file: u32) -> Option<std::path::PathBuf> {
        if !self.from_disk {
            return None;
        }
        let source = self.sources.files.get(file as usize)?;
        let here = std::path::Path::new(&source.path);
        let system = here
            .ancestors()
            .skip(1)
            .find(|dir| dir.join("system.charmrpg").is_file())?;
        Some(system.join("art"))
    }

    pub(super) fn read_system(&mut self, blocks: &[(u32, &Block)]) -> Option<SystemDef> {
        if blocks.len() > 1 {
            let span = self.span(blocks[1].0, blocks[1].1);
            self.error(span, "more than one `system` block found");
        }
        let (file, block) = *blocks.first()?;
        let mut r = Reader::new(file, &block.body, "a system block").shaped(&shapes::SYSTEM, None);
        let name = r.attribute("name");
        let version = r.attribute("version");
        let description = r.attribute("description");
        let kind = r.attribute("kind");
        let log_rolls = r.attribute("log_rolls");
        let times = r.blocks("time");
        let turns = r.blocks("turns");
        let spaces = r.blocks("space");
        r.finish(&mut self.diags);
        if spaces.len() > 1 {
            let span = self.span(file, spaces[1]);
            self.error(span, "a system has at most one `space` block");
        }
        let space = spaces.first().map(|b| self.read_space(file, b));
        if times.len() > 1 {
            let span = self.span(file, times[1]);
            self.error(span, "a system has at most one `time` block");
        }
        let time = times.first().and_then(|b| self.read_time(file, b));
        if turns.len() > 1 {
            let span = self.span(file, turns[1]);
            self.error(span, "a system has at most one `turns` block");
        }
        let turns = turns.first().and_then(|b| self.read_turns(file, b));
        // Roll tags, written `roll_tag.check` or bare; each is checked to be
        // one with the rest
        let log_rolls_span = log_rolls.and_then(|a| self.span(file, a));
        let log_rolls = match self.expr(file, log_rolls) {
            None => Vec::new(),
            Some(e) => match &e.kind {
                crate::expr::ExprKind::Array(items) => items
                    .iter()
                    .filter_map(|i| match i.path() {
                        Some(("roll_tag", rest)) if rest.len() == 1 => Some(rest[0].to_string()),
                        Some((name, rest)) if rest.is_empty() => Some(name.to_string()),
                        _ => {
                            self.error(
                                i.span,
                                "`log_rolls` is a list of roll tags, e.g. `[roll_tag.check]`",
                            );
                            None
                        }
                    })
                    .collect(),
                _ => {
                    self.error(
                        e.span,
                        "`log_rolls` is a list of roll tags, e.g. `[roll_tag.check]`",
                    );
                    Vec::new()
                }
            },
        };
        let words = [
            ("game", SystemKind::Game),
            ("example", SystemKind::Example),
            ("test", SystemKind::Test),
        ];
        let kind = self.keyword(file, kind, "kind", &words).unwrap_or_default();
        Some(SystemDef {
            id: label_text(&block.labels[0]).to_string(),
            name: self.string(file, name).unwrap_or_default(),
            version: self.string(file, version).unwrap_or_default(),
            kind,
            description: self.string(file, description),
            time,
            turns,
            space,
            log_rolls,
            log_rolls_span,
        })
    }

    /// A system's `turns` block (see Turns and Encounters in docs/engine/turns.md).
    pub(super) fn read_turns(&mut self, file: u32, block: &Block) -> Option<TurnsDef> {
        let what = "the `turns` block";
        if !block.labels.is_empty() {
            let span = self.span(file, block);
            self.error(span, "a `turns` block has no name, e.g. `turns { ... }`");
        }
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::TURNS, Some("system"));
        let mode = r.attribute("mode");
        let from = r.attribute("from");
        let fills = r.attribute("fills");
        let acts = r.attribute("acts");
        let joins = r.attribute("joins");
        let rank = r.attribute("rank");
        let rank_says = r.attribute("rank_says");
        let actions = r.attribute("actions");
        let event = r.attribute("event");
        let rolled = r.attribute("rolled");
        let order = r.attribute("order");
        let group = r.attribute("group");
        let difficulty = r.attribute("difficulty");
        let rolls = r.blocks("roll");
        let parties = r.blocks("party");
        let worths = r.blocks("worth");
        r.finish(&mut self.diags);
        if parties.len() > 1 {
            let span = self.span(file, parties[1]);
            self.error(span, "the `turns` block has at most one `party` block");
        }
        let party = parties.first().and_then(|b| self.read_party(file, b));
        if worths.len() > 1 {
            let span = self.span(file, worths[1]);
            self.error(span, "the `turns` block has at most one `worth` block");
        }
        let worth = worths.first().and_then(|b| self.read_worth(file, b));
        let words = [
            ("always", TurnMode::Always),
            ("encounter", TurnMode::Encounter),
        ];
        let Some(mode_read) = self.keyword(file, mode, "mode", &words) else {
            if mode.is_none() {
                self.missing(
                    file,
                    block,
                    "mode",
                    format!("{what} needs `mode`, \"always\" or \"encounter\""),
                );
            }
            return None;
        };
        let mode = mode_read;
        if from.is_none() {
            self.missing(
                file,
                block,
                "from",
                format!("{what} needs `from`, the entity type which takes part"),
            );
        }
        let words = [("once", Rolled::Once), ("each_round", Rolled::EachRound)];
        let rolled = self
            .keyword(file, rolled, "rolled", &words)
            .unwrap_or(Rolled::Once);
        let from = self.reference(file, from, &[Kind::EntityType]);
        // A function, by name, as an event is named (see Turns and Encounters in docs/engine/turns.md).
        let difficulty = match self.expr(file, difficulty) {
            Some(e) => match e.path() {
                Some((name, rest)) if rest.is_empty() => Some(name.to_string()),
                _ => {
                    self.error(
                        e.span,
                        "`difficulty` names a function of the participants, e.g. `difficulty = danger`",
                    );
                    None
                }
            },
            None => None,
        };
        let mut rolls = self.read_rolls(file, &rolls);
        if rolls.len() != 1 {
            let span = self.span(file, block);
            self.error(span, "the `turns` block needs one `roll` block");
            return None;
        }
        let actions = match actions {
            None => 1,
            Some(a) => self.count(file, a, "`actions` must be 0 or more")?,
        };
        Some(TurnsDef {
            mode,
            from: from?,
            roll: rolls.pop()?,
            fills: self.expr(file, fills),
            acts: self.expr(file, acts),
            joins: self.expr(file, joins),
            rank: self.expr(file, rank),
            rank_says: self.expr(file, rank_says),
            actions,
            event: self.reference(file, event, &[Kind::Event]),
            rolled,
            handed_on: self
                .keyword(
                    file,
                    order,
                    "order",
                    &[("rolled", false), ("handed_on", true)],
                )
                .unwrap_or(false),
            group: self.expr(file, group),
            difficulty,
            party,
            worth,
            span: self.span(file, block),
        })
    }

    /// The `worth` block in `turns`: what each who takes part is worth, and
    /// the party's budget, for the encounter builder (see What a creature
    /// is worth in MVP44.md).
    fn read_worth(&mut self, file: u32, block: &Block) -> Option<WorthDef> {
        let what = "the `worth` block";
        if !block.labels.is_empty() {
            let span = self.span(file, block);
            self.error(span, "a `worth` block has no name, e.g. `worth { ... }`");
        }
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::WORTH, Some("turns"));
        let value = r.attribute("value");
        let rating = r.attribute("rating");
        let budget = r.attribute("budget");
        let tiers = r.attribute("tiers");
        r.finish(&mut self.diags);
        if value.is_none() {
            self.missing(
                file,
                block,
                "value",
                format!(
                    "{what} needs `value`, the attribute each is worth, e.g. `value = \"XP_VALUE\"`"
                ),
            );
        }
        // A function, by name, as `difficulty` is
        let budget = match self.expr(file, budget) {
            Some(e) => match e.path() {
                Some((name, rest)) if rest.is_empty() => Some(name.to_string()),
                _ => {
                    self.error(
                        e.span,
                        "`budget` names a function of the party, e.g. `budget = xp_budget`",
                    );
                    None
                }
            },
            None => None,
        };
        let tiers = match self.expr(file, tiers) {
            Some(e) => {
                let tiers = self.names(&e, "`tiers`")?;
                if budget.is_none() {
                    self.error(e.span, "`tiers` names the budget's, so it needs `budget`");
                }
                tiers
            }
            None => Vec::new(),
        };
        Some(WorthDef {
            value: self.string(file, value)?,
            rating: self.string(file, rating),
            budget,
            tiers,
            span: self.span(file, block),
        })
    }

    /// The `party` block in `turns`: what a party stands in as, for the
    /// encounter builder (see The builder in MVP44.md).
    fn read_party(&mut self, file: u32, block: &Block) -> Option<PartyDef> {
        let what = "the `party` block";
        if !block.labels.is_empty() {
            let span = self.span(file, block);
            self.error(span, "a `party` block has no name, e.g. `party { ... }`");
        }
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::PARTY, Some("turns"));
        let definition = r.attribute("definition");
        let vary = r.attribute("vary");
        r.finish(&mut self.diags);
        if definition.is_none() {
            self.missing(
                file,
                block,
                "definition",
                format!("{what} needs `definition`, what each of the party is made from"),
            );
        }
        let vary = match self.expr(file, vary) {
            Some(e) => self.names(&e, "`vary`")?,
            None => Vec::new(),
        };
        Some(PartyDef {
            definition: self.reference(file, definition, &[Kind::Definition])?,
            vary,
            span: self.span(file, block),
        })
    }

    /// A system's `time` block (see Time in docs/engine/time.md).
    pub(super) fn read_time(&mut self, file: u32, block: &Block) -> Option<TimeDef> {
        let what = "the `time` block";
        if !block.labels.is_empty() {
            let span = self.span(file, block);
            self.error(span, "a `time` block has no name, e.g. `time { ... }`");
        }
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::TIME, Some("system"));
        let unit = r.attribute("unit");
        let event = r.attribute("event");
        let action = r.attribute("action");
        let larger_blocks = r.blocks("larger");
        r.finish(&mut self.diags);
        if unit.is_none() {
            self.missing(
                file,
                block,
                "unit",
                format!("{what} needs `unit`, e.g. `unit = \"round\"`"),
            );
        }
        if event.is_none() {
            self.missing(
                file,
                block,
                "event",
                format!("{what} needs `event`, the event emitted each time one unit passes"),
            );
        }
        let unit = self.string(file, unit);
        let event = self.reference(file, event, &[Kind::Event]);
        let action = match action {
            Some(a) => self.count(file, a, "`action` must be 0 or more")?,
            None => 0,
        };
        let mut larger = Vec::new();
        for b in larger_blocks {
            let Some(name) = self.nested_name(file, b) else {
                continue;
            };
            let mut lr = Reader::new(file, &b.body, format!("larger unit `{name}`"))
                .shaped(&shapes::TIME_LARGER, Some("system"));
            let of = lr.attribute("of");
            lr.finish(&mut self.diags);
            if of.is_none() {
                self.missing(
                    file,
                    b,
                    "of",
                    format!("larger unit `{name}` needs `of`, how many of the unit below make one"),
                );
            }
            let of = match of {
                Some(a) => self.count(file, a, "`of` must be 2 or more").filter(|n| {
                    let big = *n >= 2;
                    if !big {
                        let span = self.span(file, a);
                        self.error(span, "`of` must be 2 or more");
                    }
                    big
                }),
                None => None,
            };
            if let Some(of) = of {
                larger.push(TimeUnitDef { name, of });
            }
        }
        Some(TimeDef {
            unit: unit?,
            event: event?,
            action,
            larger,
            span: self.span(file, block),
        })
    }

    pub(super) fn read_entity_type(&mut self, file: u32, block: &Block) -> EntityTypeDef {
        let name = label_text(&block.labels[0]).to_string();
        let mut r = Reader::new(file, &block.body, format!("entity type `{name}`"))
            .shaped(&shapes::ENTITY_TYPE, None);
        let extends = r.attribute("extends");
        let is_abstract = r.attribute("abstract");
        let label = r.attribute("label");
        let short = r.attribute("short");
        let help = r.attribute("help");
        let is_map = r.attribute("is_map");
        let party_store = r.attribute("party_store");
        let visible = r.attribute("visible");
        let attributes_visible = r.attribute("attributes_visible");
        let commanded_by = r.attribute("commanded_by");
        let companion = r.attribute("companion");
        let immune_to = r.attribute("immune_to");
        let acts = r.attribute("acts");
        let defaults = r.attribute("defaults");
        let attributes = r.blocks("attribute");
        let derived = r.blocks("derived");
        let slots = r.blocks("slot");
        let containers = r.blocks("container");
        let tokens = r.blocks("token");
        let barriers = r.blocks("barrier");
        let zones = r.blocks("zone");
        let abilities = r.blocks("ability");
        r.finish(&mut self.diags);

        if abilities.len() > 1 {
            let span = self.span(file, abilities[1]);
            self.error(span, "an entity type has at most one `ability` block");
        }
        let ability = abilities
            .first()
            .and_then(|b| self.read_ability(file, b, &name));

        if tokens.len() > 1 {
            let span = self.span(file, tokens[1]);
            self.error(span, "an entity type has at most one `token` block");
        }
        let token = tokens.first().and_then(|b| self.read_token(file, b));
        if barriers.len() > 1 {
            let span = self.span(file, barriers[1]);
            self.error(span, "an entity type has at most one `barrier` block");
        }
        let barrier = barriers.first().map(|b| self.read_barrier(file, b));
        if zones.len() > 1 {
            let span = self.span(file, zones[1]);
            self.error(span, "an entity type has at most one `zone` block");
        }
        let zone = zones.first().and_then(|b| self.read_zone(file, b));
        let extends = self.reference(file, extends, &[Kind::EntityType]);
        let is_abstract = self.bool(file, is_abstract);
        let label = self.string(file, label);
        let short = self.string(file, short);
        let help = self.string(file, help);
        let is_map = self.bool(file, is_map);
        let party_store = self.bool(file, party_store);
        let companion = self.bool(file, companion);
        let visible = self.expr(file, visible);
        let attributes_visible = self.expr(file, attributes_visible);
        let defaults = match self.expr(file, defaults) {
            None => Vec::new(),
            Some(Expr {
                kind: ExprKind::Object(fields),
                ..
            }) => fields,
            Some(e) => {
                self.error(
                    e.span,
                    "`defaults` gives an inherited attribute's default by name, e.g. `{ SIDE = \"monsters\" }`",
                );
                Vec::new()
            }
        };
        let attributes = attributes
            .iter()
            .filter_map(|b| self.read_attribute(file, b, &name))
            .collect();
        let derived = derived
            .iter()
            .filter_map(|b| self.read_derived(file, b, &name))
            .collect();
        let slots = slots
            .iter()
            .filter_map(|b| self.read_holder(file, b, "slot"))
            .collect();
        let containers = containers
            .iter()
            .filter_map(|b| self.read_holder(file, b, "container"))
            .collect();
        EntityTypeDef {
            status: false,
            ability,
            name,
            extends,
            is_abstract,
            label,
            short,
            help,
            is_map,
            party_store,
            visible,
            attributes_visible,
            token,
            barrier,
            zone,
            commanded_by: self.expr(file, commanded_by),
            companion,
            immune_to: self.expr(file, immune_to),
            acts: self.expr(file, acts),
            defaults,
            attributes,
            derived,
            slots,
            containers,
            span: self.span(file, block),
        }
    }

    pub(super) fn nested_name(&mut self, file: u32, block: &Block) -> Option<String> {
        if block.labels.len() != 1 {
            let span = self.span(file, block);
            let ident = block.ident.as_str();
            self.error(
                span,
                format!("`{ident}` blocks need one name, e.g. `{ident} \"NAME\" {{ ... }}`"),
            );
            return None;
        }
        Some(label_text(&block.labels[0]).to_string())
    }

    pub(super) fn read_attribute(
        &mut self,
        file: u32,
        block: &Block,
        type_name: &str,
    ) -> Option<AttributeDef> {
        let name = self.nested_name(file, block)?;
        let mut r = Reader::new(
            file,
            &block.body,
            format!("attribute `{name}` of `{type_name}`"),
        )
        .shaped(&shapes::ATTRIBUTE, Some("entity_type"));
        let ty = r.attribute("type");
        let values = r.attribute("values");
        let default = r.attribute("default");
        let label = r.attribute("label");
        let hidden = r.attribute("hidden");
        let visible = r.attribute("visible");
        let logged = r.attribute("logged");
        let short = r.attribute("short");
        let help = r.attribute("help");
        let unpaid = r.attribute("unpaid");
        let seat = r.attribute("seat");
        let written_by = r.attribute("written_by");
        let max = r.attribute("max");
        let min = r.attribute("min");
        let section = r.attribute("section");
        let folded = r.attribute("folded");
        let refills = r.blocks("refill");
        r.finish(&mut self.diags);
        let refill = self.read_refill(file, &refills, &name);
        let written_by_player = match self.expr(file, written_by) {
            None => false,
            Some(Expr {
                kind: ExprKind::String(s),
                ..
            }) if s == "player" => true,
            Some(e) => {
                self.diags.push(
                    Diagnostic::new(e.span, "`written_by` can only be \"player\"")
                        .with_help("the GM can always write an attribute; `written_by = \"player\"` lets its player write it too, e.g. for notes"),
                );
                false
            }
        };

        let ty_expr =
            self.required_expr(file, ty, block, "type", &format!("attribute `{name}`"))?;
        let mut ty = self.type_expr(&ty_expr)?;
        if let Some(slot) = super::values_slot(&mut ty) {
            let is_enum = matches!(slot, AttrType::Enum(_));
            let what = format!("`{name}`");
            match (values, is_enum) {
                (Some(v), _) => {
                    if let Some(list) = self.fixed_values(file, Some(v), &what) {
                        *slot = AttrType::Enum(list);
                    }
                }
                (None, true) => {
                    let span = self.span(file, block);
                    self.error(span, format!("enum attribute `{name}` needs `values`"));
                }
                (None, false) => {}
            }
        } else if let Some(v) = values {
            let span = self.span(file, v);
            self.error(
                span,
                "`values` is only allowed for an enum, or a `set(string)` or `list(string)`",
            );
        }
        let (max, min) = (self.expr(file, max), self.expr(file, min));
        if ty != AttrType::Number
            && let Some(limit) = max.as_ref().or(min.as_ref())
        {
            self.error(
                limit.span,
                format!(
                    "only a number has a `max` or `min`, and `{name}` is {}",
                    ty.describe()
                ),
            );
        }
        // `true` and `false` say it alone; anything else is who is told
        let logged = self.expr(file, logged);
        let (logged_at_all, logged_to) = match logged {
            None => (false, None),
            Some(Expr {
                kind: ExprKind::Bool(b),
                ..
            }) => (b, None),
            Some(e) => (true, Some(e)),
        };
        Some(AttributeDef {
            max,
            min,
            refill,
            default: self.expr(file, default),
            label: self.string(file, label),
            hidden: self.bool(file, hidden),
            visible: self.expr(file, visible),
            logged: logged_at_all,
            logged_to,
            short: self.expr(file, short),
            help: self.expr(file, help),
            unpaid: self.expr(file, unpaid),
            seat: self.bool(file, seat),
            written_by_player,
            section: self.string(file, section),
            folded: self.bool(file, folded),
            span: self.span(file, block),
            name,
            ty,
        })
    }

    /// An attribute's `refill` block: the events it fills again on, and to
    /// what (see Budgets in MVP36.md).
    fn read_refill(
        &mut self,
        file: u32,
        blocks: &[&Block],
        name: &str,
    ) -> Option<crate::model::RefillDef> {
        let b = blocks.first()?;
        if blocks.len() > 1 {
            let span = self.span(file, blocks[1]);
            self.error(
                span,
                format!("attribute `{name}` has at most one `refill` block"),
            );
        }
        let mut r = Reader::new(file, &b.body, format!("`refill` of `{name}`"))
            .shaped(&shapes::REFILL, Some("attribute"));
        let on = r.attribute("on");
        let recovery = r.attribute("recovery");
        let to = r.attribute("to");
        let by = r.attribute("by");
        r.finish(&mut self.diags);
        let span = self.span(file, *b);
        if on.is_none() && recovery.is_none() {
            self.missing(
                file,
                b,
                "on",
                "a `refill` needs `on`, the events it fills again on, or `recovery`, the recoveries".into(),
            );
            return None;
        }
        let list = |e: Expr| match e.kind {
            ExprKind::Array(items) => items,
            _ => vec![e],
        };
        let events = self.expr(file, on).map(list).unwrap_or_default();
        let recoveries = self.expr(file, recovery).map(list).unwrap_or_default();
        Some(crate::model::RefillDef {
            on: events
                .iter()
                .filter_map(|e| self.trigger_event(e))
                .collect(),
            recovery: recoveries
                .into_iter()
                .filter_map(|e| self.declared_expr(&e, Kind::Recovery))
                .collect(),
            to: self.expr(file, to),
            by: self.expr(file, by),
            span,
        })
    }

    pub(super) fn read_derived(
        &mut self,
        file: u32,
        block: &Block,
        type_name: &str,
    ) -> Option<DerivedDef> {
        let name = self.nested_name(file, block)?;
        let mut r = Reader::new(
            file,
            &block.body,
            format!("derived attribute `{name}` of `{type_name}`"),
        )
        .shaped(&shapes::DERIVED, Some("entity_type"));
        let value = r.attribute("value");
        let label = r.attribute("label");
        let hidden = r.attribute("hidden");
        let visible = r.attribute("visible");
        let short = r.attribute("short");
        let help = r.attribute("help");
        r.finish(&mut self.diags);
        Some(DerivedDef {
            short: self.expr(file, short),
            help: self.expr(file, help),
            hidden: self.bool(file, hidden),
            visible: self.expr(file, visible),
            value: self.required_expr(
                file,
                value,
                block,
                "value",
                &format!("derived attribute `{name}`"),
            )?,
            label: self.string(file, label),
            span: self.span(file, block),
            name,
        })
    }

    pub(super) fn read_holder(
        &mut self,
        file: u32,
        block: &Block,
        what: &str,
    ) -> Option<HolderDef> {
        let name = self.nested_name(file, block)?;
        let shape = if what == "container" {
            &shapes::CONTAINER
        } else {
            &shapes::SLOT
        };
        let mut r = Reader::new(file, &block.body, format!("{what} `{name}`"))
            .shaped(shape, Some("entity_type"));
        let holds = r.attribute("holds");
        let label = r.attribute("label");
        let contents_visible = r.attribute("contents_visible");
        let record = r.attribute("record");
        // A slot holds one entity, so it has neither, and always grants.
        let (ordered, capacity, grants, discard, size, overfill) = if what == "container" {
            (
                r.attribute("ordered"),
                r.attribute("capacity"),
                r.attribute("grants"),
                r.attribute("discard"),
                r.attribute("size"),
                r.attribute("overfill"),
            )
        } else {
            (None, None, None, None, None, None)
        };
        // Only a slot fills others.
        let spans = if what == "slot" {
            r.attribute("spans")
        } else {
            None
        };
        r.finish(&mut self.diags);
        if holds.is_none() {
            self.missing(
                file,
                block,
                "holds",
                format!("{what} `{name}` needs `holds`"),
            );
        }
        Some(HolderDef {
            label: self.string(file, label),
            holds: self.reference(file, holds, &[Kind::EntityType])?,
            ordered: self.bool(file, ordered),
            capacity: self.expr(file, capacity),
            contents_visible: self.expr(file, contents_visible),
            grants: self.bool(file, grants),
            record: self.bool(file, record),
            discard: self.expr(file, discard),
            size: self.expr(file, size),
            overfill: self.bool(file, overfill),
            spans: self.expr(file, spans),
            span: self.span(file, block),
            name,
        })
    }

    /// A definition's `image_focus`: a whole number from 0 to 100, for a
    /// definition which has an `image` (see Definitions in docs/dsl/definitions.md).
    fn image_focus(&mut self, file: u32, focus: Option<&Attribute>, pictured: bool) -> Option<u8> {
        let e = self.expr(file, focus)?;
        let n = match &e.kind {
            ExprKind::Number(n) => n.to_int(),
            _ => None,
        };
        match n.and_then(|n| u8::try_from(n).ok()).filter(|n| *n <= 100) {
            Some(n) if pictured => Some(n),
            Some(_) => {
                self.error(
                    e.span,
                    "`image_focus` says where in the `image` its subject is, and there is no `image`",
                );
                None
            }
            None => {
                self.diags.push(
                    Diagnostic::new(e.span, "`image_focus` is a whole number from 0 to 100")
                        .with_help("how far down the picture its subject is, e.g. `image_focus = 20` for a head near the top"),
                );
                None
            }
        }
    }

    pub(super) fn read_definition(&mut self, file: u32, block: &Block) -> Option<DefinitionDef> {
        let name = label_text(&block.labels[0]).to_string();
        let mut r = Reader::new(file, &block.body, format!("definition `{name}`"))
            .shaped(&shapes::DEFINITION, None);
        let ty = r.attribute("type");
        let display = r.attribute("name");
        let description = r.attribute("description");
        let help = r.attribute("help");
        let image = r.attribute("image");
        let image_focus = r.attribute("image_focus");
        let abilities = r.attribute("abilities");
        let grants = r.attribute("grants");
        let progressions = r.blocks("progression");
        let recharges = r.blocks("recharge");
        let holds_blocks = r.blocks("holds");
        let grant_blocks = r.blocks("grant");
        let rest = r.remaining_attributes();
        r.finish(&mut self.diags);
        let gives = grant_blocks
            .iter()
            .filter_map(|b| self.read_grant(file, b, Some(&name)))
            .map(|(_, g)| g)
            .collect::<Vec<_>>();
        for (i, g) in gives.iter().enumerate() {
            if gives[..i].iter().any(|o| o.name == g.name) {
                self.error(
                    g.span,
                    format!("definition `{name}` has two grants named `{}`", g.name),
                );
            }
        }
        if progressions.len() > 1 {
            self.error(
                self.span(file, progressions[1]),
                format!("definition `{name}` has more than one `progression`"),
            );
        }
        let progression = progressions
            .first()
            .and_then(|b| self.read_progression(file, b, &name));
        let recharge = recharges
            .iter()
            .filter_map(|b| self.read_recharge(file, b, &name))
            .collect();
        if holds_blocks.len() > 1 {
            self.error(
                self.span(file, holds_blocks[1]),
                format!("definition `{name}` has more than one `holds`"),
            );
        }
        let holds = match holds_blocks.first() {
            Some(b) => {
                let mut r = Reader::new(file, &b.body, format!("what `{name}` holds"))
                    .shaped(&shapes::HOLDS, Some("definition"));
                let rest = r.remaining_attributes();
                r.finish(&mut self.diags);
                // A slot's one definition is written bare, `main_hand =
                // scimitar`; a container's are a list
                rest.iter()
                    .map(|a| {
                        let one = self
                            .expr(file, Some(*a))
                            .filter(|e| !matches!(e.kind, ExprKind::Array(_)));
                        // An empty cell of a row, `row.WEAPON`, holds nothing
                        let names = match one {
                            Some(e) if matches!(e.kind, ExprKind::Null) => Vec::new(),
                            Some(e) => self
                                .resolve_expr(&e, &[Kind::Definition])
                                .into_iter()
                                .collect(),
                            None => self.names_of(file, Some(*a), Kind::Definition),
                        };
                        (a.key.as_str().to_string(), names)
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        let abilities = self.names_of(file, abilities, Kind::Definition);
        let grants = self.names_of(file, grants, Kind::Definition);
        let image_span = image.and_then(|a| self.span(file, a));
        let image = self.string(file, image);
        let image_focus = self.image_focus(file, image_focus, image.is_some());
        if let Some(bad) = image.as_ref().filter(|i| !is_art_file(i)) {
            self.error(
                image_span,
                format!(
                    "`image` is a file in the `art` folder, e.g. `leap.webp`, and `{bad}` is not"
                ),
            );
        }
        if let Some(picture) = image.as_deref().filter(|i| is_art_file(i)) {
            self.check_art_picture(file, image_span, picture);
        }
        if ty.is_none() {
            self.missing(
                file,
                block,
                "type",
                format!("definition `{name}` needs `type`"),
            );
        }
        let entity_type = self.reference(file, ty, &[Kind::EntityType]);
        let values = rest
            .iter()
            .filter_map(|a| Some((a.key.as_str().to_string(), self.expr(file, Some(a))?)))
            .collect();
        Some(DefinitionDef {
            entity_type: entity_type?,
            display_name: self.expr(file, display),
            description: self.expr(file, description),
            help: self.expr(file, help),
            image,
            image_focus,
            values,
            abilities,
            grants,
            holds,
            recharge,
            progression,
            gives,
            span: self.span(file, block),
            name,
        })
    }

    /// `grant "ward" { status = everbright_ward  when = ... }`: one status or
    /// one ability a definition gives (see What a definition gives in
    /// DSL.md). An empty cell of a row, `status = row.GIVES`, gives nothing,
    /// so a definition made from each row of a table may give or not.
    ///
    /// With no definition it is in, it is a grant written apart, at the top
    /// of a file, which names the definition it is of with `of`, as a row's
    /// exceptions are written beside it (see What a definition gives in
    /// DSL.md). Gives the definition's name, and the grant.
    pub(super) fn read_grant(
        &mut self,
        file: u32,
        block: &Block,
        within: Option<&str>,
    ) -> Option<(String, GrantDef)> {
        let Some(label) = block.labels.first() else {
            self.error(
                self.span(file, block),
                "a grant needs a name, e.g. `grant \"ward\" { ... }`",
            );
            return None;
        };
        let name = label_text(label).to_string();
        let (shape, place) = match within {
            Some(_) => (&shapes::GRANT, Some("definition")),
            None => (&shapes::GRANT_APART, None),
        };
        let mut r = Reader::new(file, &block.body, format!("grant `{name}`")).shaped(shape, place);
        let of_attr = if within.is_none() {
            r.attribute("of")
        } else {
            None
        };
        let status = r.attribute("status");
        let ability = r.attribute("ability");
        let label = r.attribute("label");
        let when = r.attribute("when");
        let hidden = r.attribute("hidden");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        let of = match within {
            Some(of) => of.to_string(),
            None => {
                let Some(a) = of_attr else {
                    self.missing(
                        file,
                        block,
                        "of",
                        format!("grant `{name}` needs `of`, the definition it is of, e.g. `of = definition.fen_charm`"),
                    );
                    return None;
                };
                let e = self.expr(file, Some(a))?;
                self.resolve_expr(&e, &[Kind::Definition])?
            }
        };
        let what = format!("grant `{name}` of `{of}`");
        let gives = match (status, ability) {
            (Some(a), None) => {
                let e = self.expr(file, Some(a))?;
                if matches!(e.kind, ExprKind::Null) {
                    return None;
                }
                Given::Status(self.declared_expr(&e, Kind::Status)?)
            }
            (None, Some(a)) => {
                let e = self.expr(file, Some(a))?;
                if matches!(e.kind, ExprKind::Null) {
                    return None;
                }
                Given::Ability(self.resolve_expr(&e, &[Kind::Definition])?)
            }
            _ => {
                self.diags.push(
                    Diagnostic::new(span, format!("{what} gives one `status` or one `ability`"))
                        .with_help("e.g. `status = everbright_ward`, or `ability = everbright_radiance`, but not both"),
                );
                return None;
            }
        };
        Some((
            of,
            GrantDef {
                gives,
                label: self.expr(file, label),
                when: self.expr(file, when),
                hidden: self.bool(file, hidden),
                span,
                name,
            },
        ))
    }

    /// Puts each grant written apart in the definition it is `of`, after
    /// its own, in the order of their files (see What a definition gives in
    /// DSL.md).
    pub(super) fn give_apart(
        &mut self,
        definitions: &mut [Option<DefinitionDef>],
        apart: Vec<Option<(String, GrantDef)>>,
    ) {
        for (of, g) in apart.into_iter().flatten() {
            let Some(d) = definitions.iter_mut().flatten().find(|d| d.name == of) else {
                continue;
            };
            if d.gives.iter().any(|o| o.name == g.name) {
                self.error(
                    g.span,
                    format!("definition `{of}` has two grants named `{}`", g.name),
                );
                continue;
            }
            d.gives.push(g);
        }
    }

    /// `recharge { recovery = long_rest  gives = "1d6+1" }`, or
    /// `recharge { on = engine.turn_started  roll = "1d6"  needs = 5 }`.
    fn read_recharge(&mut self, file: u32, block: &Block, name: &str) -> Option<RechargeDef> {
        let what = format!("a recharge of `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::RECHARGE, Some("definition"));
        let recovery = r.attribute("recovery");
        let gives = r.attribute("gives");
        let on = r.attribute("on");
        let roll = r.attribute("roll");
        let needs = r.attribute("needs");
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        match (recovery.is_some(), on.is_some()) {
            (true, false) if roll.is_none() && needs.is_none() => {}
            (false, true) if gives.is_none() && roll.is_some() && needs.is_some() => {}
            _ => {
                self.diags.push(
                    Diagnostic::new(span, format!("{what} is by a `recovery`, with `gives`, or by an event `on`, with `roll` and `needs`"))
                        .with_help("e.g. `recovery = long_rest` and `gives = \"1d6+1\"`, or `on = engine.turn_started`, `roll = \"1d6\"` and `needs = 5`"),
                );
                return None;
            }
        }
        let on = match self.expr(file, on) {
            Some(e) => Some(self.trigger_event(&e)?),
            None => None,
        };
        Some(RechargeDef {
            recovery: match recovery {
                Some(a) => Some(self.declared(file, a, Kind::Recovery)?),
                None => None,
            },
            gives: self.expr(file, gives),
            on,
            roll: self.expr(file, roll),
            needs: self.expr(file, needs),
            span,
        })
    }

    /// `progression { table = table.x  level = ...  grants = row.COLUMN }`.
    fn read_progression(&mut self, file: u32, block: &Block, name: &str) -> Option<ProgressionDef> {
        let mut r = Reader::new(file, &block.body, format!("the progression of `{name}`"))
            .shaped(&shapes::PROGRESSION, Some("definition"));
        let table = r.attribute("table");
        let level = r.attribute("level");
        let grants = r.attribute("grants");
        r.finish(&mut self.diags);
        for (key, attr) in [("table", table), ("level", level), ("grants", grants)] {
            if attr.is_none() {
                self.missing(
                    file,
                    block,
                    key,
                    format!("the progression of `{name}` needs `{key}`"),
                );
            }
        }
        let table_expr = self.expr(file, table)?;
        let level = self.expr(file, level)?;
        let grants_expr = self.expr(file, grants)?;
        let named = |e: &Expr, root: &str| match &e.kind {
            ExprKind::GetAttr(inner, field) => match &inner.kind {
                ExprKind::Var(r) if r == root => Some(field.clone()),
                _ => None,
            },
            _ => None,
        };
        let Some(table) = named(&table_expr, "table") else {
            self.error(
                table_expr.span,
                "`table` names a table, e.g. `table.fighter`",
            );
            return None;
        };
        let Some(column) = named(&grants_expr, "row") else {
            self.error(
                grants_expr.span,
                "`grants` names a column of the table, e.g. `row.FEATURES`",
            );
            return None;
        };
        Some(ProgressionDef {
            table,
            level,
            column,
            span: self.span(file, block),
        })
    }

    pub(super) fn read_event(&mut self, file: u32, block: &Block) -> EventDef {
        let name = label_text(&block.labels[0]).to_string();
        let mut r =
            Reader::new(file, &block.body, format!("event `{name}`")).shaped(&shapes::EVENT, None);
        let label = r.attribute("label");
        let params = r.blocks("param");
        let message = r.attribute("message");
        let on = r.attribute("on");
        r.finish(&mut self.diags);
        let on = match self.expr(file, on) {
            Some(e) => match e.kind {
                ExprKind::Array(items) => items,
                _ => vec![e],
            },
            None => Vec::new(),
        };
        let on = on.iter().filter_map(|e| self.trigger_event(e)).collect();
        let params = self.read_params_for(file, &params, Some("event"));
        for p in &params {
            if p.name == "target" {
                self.error(
                    p.span,
                    "`target` is already part of every event, so it cannot be a parameter",
                );
            }
            if p.name == ORIGIN {
                self.error(
                    p.span,
                    "`origin` is already part of every event, where it came from, so it cannot be a parameter",
                );
            }
            if matches!(p.ty, Some(ParamType::Attribute(_))) {
                self.error(p.span, "an event's parameters are values, not attributes");
            }
        }
        EventDef {
            label: self.string(file, label),
            params,
            message: self.expr(file, message),
            on,
            span: self.span(file, block),
            name,
        }
    }

    /// A `kind` of a workshop's group, or a kind within one, `within`
    /// saying so, which narrows its parent's entries by `where`, with the
    /// kinds within it in turn.
    fn read_workshop_kind(
        &mut self,
        file: u32,
        k: &Block,
        of: &str,
        within: bool,
    ) -> Option<crate::model::WorkshopKindDef> {
        let kind = self.nested_name(file, k)?;
        let what = format!("kind `{kind}` of {of}");
        let mut r = Reader::new(file, &k.body, what.clone()).shaped(
            if within {
                &shapes::WORKSHOP_WITHIN
            } else {
                &shapes::WORKSHOP_KIND
            },
            None,
        );
        let label = r.attribute("label");
        let help = r.attribute("help");
        let often = r.attribute("often");
        let narrows = within.then(|| r.attribute("where")).flatten();
        let inner = r.blocks("kind");
        r.finish(&mut self.diags);
        let mut by: Vec<(String, String)> = Vec::new();
        if within {
            match self.expr(file, narrows) {
                Some(Expr {
                    kind: ExprKind::Object(fields),
                    ..
                }) if !fields.is_empty() => {
                    for (field, value) in fields {
                        let text = match &value.kind {
                            ExprKind::String(t) => Some(t.clone()),
                            ExprKind::Number(n) => Some(n.to_string()),
                            ExprKind::Bool(b) => Some(b.to_string()),
                            _ => None,
                        };
                        match text {
                            Some(t) => by.push((field, t)),
                            None => self.error(
                                value.span,
                                format!("`where` of {what} gives `{field}` a value worked out; it takes one written out, e.g. `\"dragon\"`"),
                            ),
                        }
                    }
                }
                Some(e) => self.error(
                    e.span,
                    format!("`where` of {what} is the fields which narrow its parent to it, e.g. `where = {{ KIND = \"dragon\" }}`"),
                ),
                None => self.missing(
                    file,
                    k,
                    "where",
                    format!("{what} is within a kind, so it needs `where`, the fields which narrow its parent to it, e.g. `where = {{ KIND = \"dragon\" }}`"),
                ),
            }
        }
        let mut kinds: Vec<crate::model::WorkshopKindDef> = Vec::new();
        for b in inner {
            if let Some(sub) = self.read_workshop_kind(file, b, &what, true) {
                if kinds.iter().any(|x| x.name == sub.name) {
                    self.error(
                        sub.span,
                        format!("kind `{}` of {what} is there twice: each kind within it has a name of its own", sub.name),
                    );
                    continue;
                }
                kinds.push(sub);
            }
        }
        Some(crate::model::WorkshopKindDef {
            label: self.string(file, label),
            help: self.string(file, help),
            often: self.bool(file, often),
            narrows: by,
            kinds,
            span: self.span(file, &k.labels[0]),
            name: kind,
        })
    }

    /// A `workshop` block: the Editor's groups of kinds, each kind with its
    /// label, its sentence and whether a GM makes it often (see The
    /// workshop block in docs/dsl/workshop.md). Whether each names a kind is checked once
    /// the game is read.
    pub(super) fn read_workshop(
        &mut self,
        file: u32,
        block: &Block,
    ) -> Option<crate::model::WorkshopDef> {
        let name = label_text(block.labels.first()?).to_string();
        let what = format!("workshop `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::WORKSHOP, None);
        let group_blocks = r.blocks("group");
        r.finish(&mut self.diags);
        let mut groups: Vec<crate::model::WorkshopGroupDef> = Vec::new();
        for g in group_blocks {
            let Some(group) = self.nested_name(file, g) else {
                continue;
            };
            let what = format!("group `{group}` of {what}");
            let mut r = Reader::new(file, &g.body, what.clone())
                .shaped(&shapes::WORKSHOP_GROUP, Some("workshop"));
            let label = r.attribute("label");
            let kind_blocks = r.blocks("kind");
            r.finish(&mut self.diags);
            let span = self.span(file, &g.labels[0]);
            if groups.iter().any(|x| x.name == group) {
                self.error(
                    span,
                    format!("{what} is there twice: each group has a name of its own"),
                );
                continue;
            }
            let kinds = kind_blocks
                .iter()
                .filter_map(|k| self.read_workshop_kind(file, k, &what, false))
                .collect();
            groups.push(crate::model::WorkshopGroupDef {
                label: self
                    .string(file, label)
                    .unwrap_or_else(|| crate::design::type_label(&group)),
                kinds,
                span,
                name: group,
            });
        }
        Some(crate::model::WorkshopDef {
            groups,
            span: self.span(file, &block.labels[0]),
            name,
        })
    }
}
