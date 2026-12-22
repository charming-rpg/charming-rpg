//! Panels, views, scenarios and the entities they start with.

use hcl_edit::structure::{Attribute, Block};

use super::maps::map_args;
use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::decimal::Decimal;
use crate::diag::Diagnostic;
use crate::expr::{Expr, ExprKind};
use crate::model::{
    ChoicesDef, EntityDef, FollowsDef, GmMode, PanelDef, PanelKind, PanelListDef, ScenarioDef,
    StepChoice, StepChoiceDef, ViewDef,
};
use crate::shapes;

/// The most characters a content note may have (see Content notes in docs/dsl/scenarios.md).
pub const MAX_CONTENT_NOTE: usize = 60;

/// The least ages a scenario may say it suits.
pub const MIN_AGES: std::ops::RangeInclusive<u8> = 1..=99;

impl Loader {
    pub(super) fn read_panel(&mut self, file: u32, block: &Block) -> Option<PanelDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("panel `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::PANEL, None);
        let kind = r.attribute("kind");
        let title = r.attribute("title");
        let text = r.attribute("text");
        let actor = r.attribute("actor");
        let limit = r.attribute("limit");
        let map = r.attribute("map");
        let visible = r.attribute("visible");
        let above_map = r.attribute("above_map");
        let lists = r.blocks("list");
        r.finish(&mut self.diags);

        if kind.is_none() {
            self.missing(file, block, "kind", format!("{what} needs `kind`"));
        }
        let words = [
            ("attributes", PanelKind::Attributes),
            ("summary", PanelKind::Summary),
            ("entity_list", PanelKind::EntityList),
            ("actions", PanelKind::Actions),
            ("log", PanelKind::Log),
            ("map", PanelKind::Map),
        ];
        let kind = self.keyword(file, kind, "kind", &words)?;
        let mut panel_lists = Vec::new();
        for b in lists {
            let Some(label) = self.nested_name(file, b) else {
                continue;
            };
            if let Some(source) =
                self.read_source(file, b, "items", &format!("list \"{label}\" of {what}"))
            {
                panel_lists.push(PanelListDef { label, source });
            }
        }
        Some(PanelDef {
            visible: self.expr(file, visible),
            kind,
            title: self.expr(file, title),
            text: self.expr(file, text),
            lists: panel_lists,
            actor: self.expr(file, actor),
            limit: self.number(file, limit),
            map: self.expr(file, map),
            above_map: self.bool(file, above_map),
            span: self.span(file, block),
            name,
        })
    }

    pub(super) fn read_view(&mut self, file: u32, block: &Block) -> ViewDef {
        let name = label_text(&block.labels[0]).to_string();
        let mut r =
            Reader::new(file, &block.body, format!("view `{name}`")).shaped(&shapes::VIEW, None);
        let label = r.attribute("label");
        let subject = r.attribute("subject");
        let subject_type = r.attribute("subject_type");
        let panels = r.attribute("panels");
        let sheet = r.attribute("sheet");
        let visible = r.attribute("visible");
        r.finish(&mut self.diags);
        let sheet = sheet.and_then(|s| self.reference(file, Some(s), &[Kind::Sheet]));
        let visible = self.expr(file, visible);
        let subject_type = match subject_type {
            Some(a) => self.reference(file, Some(a), &[Kind::EntityType]),
            None => None,
        };
        let mut panel_names = Vec::new();
        match self.expr(file, panels) {
            Some(Expr {
                kind: ExprKind::Array(items),
                ..
            }) => {
                for item in items {
                    if let Some(c) = self.resolve_expr(&item, &[Kind::Panel]) {
                        panel_names.push(c);
                    }
                }
            }
            Some(e) => self.error(e.span, "`panels` must be a list of panels"),
            None if sheet.is_some() => {}
            None => self.missing(
                file,
                block,
                "panels",
                format!("view `{name}` needs `panels`, or a `sheet`"),
            ),
        }
        if sheet.is_some() && !panel_names.is_empty() {
            let span = self.span(file, block);
            self.error(
                span,
                format!("view `{name}` has both `panels` and a `sheet`; it shows one or the other"),
            );
        }
        ViewDef {
            label: self.string(file, label),
            visible,
            subject: self.expr(file, subject),
            subject_type,
            panels: panel_names,
            sheet,
            span: self.span(file, block),
            name,
        }
    }

    pub(super) fn read_scenario(&mut self, file: u32, block: &Block) -> Option<ScenarioDef> {
        let id = label_text(&block.labels[0]).to_string();
        let what = format!("scenario `{id}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::SCENARIO, None);
        let name = r.attribute("name");
        let version = r.attribute("version");
        let description = r.attribute("description");
        let system = r.attribute("system");
        let min_system_version = r.attribute("min_system_version");
        let content_notes = r.attribute("content_notes");
        let min_age = r.attribute("min_age");
        let starting_level = r.attribute("starting_level");
        let player = r.attribute("player");
        let players = r.attribute("players");
        let gm = r.attribute("gm");
        let free_move = r.attribute("free_move");
        let follows = r.attribute("follows");
        // Followed as its files are gathered (see A scenario built from
        // another in MVP36.md)
        let _extends = r.attribute("extends");
        r.finish(&mut self.diags);
        let free_move = free_move.map(|a| self.bool(file, Some(a)));
        let words = [("auto", GmMode::Auto), ("manual", GmMode::Manual)];
        let help = "\"auto\" approves every request for time; \"manual\" waits for the GM";
        let gm = self
            .keyword_helped(file, gm, "gm", &words, Some(help))
            .unwrap_or(GmMode::Auto);
        let system_expr = self.required_expr(file, system, block, "system", &what)?;
        let system = match &system_expr.kind {
            ExprKind::String(s) => Some(s.clone()),
            _ => self.resolve_expr(&system_expr, &[Kind::System]),
        };
        // A design's party may be still to come: it loads with no seats
        let none_yet = player.is_none() && players.is_none() && self.party_to_come;
        if player.is_none() && players.is_none() && !self.party_to_come {
            // Said in words first, as it is what a design just made has
            // wrong, and a GM new to the language meets it there
            self.missing_with_help(
                file,
                block,
                "player",
                format!("{what} has no characters to play yet: it needs `player` or `players`"),
                "name the characters its seats play, e.g. `players = [hero]`; in the workshop, Make a character in the Party tab does it",
            );
        }
        let both = player.is_some() && players.is_some();
        let single = self.reference(file, player, &[Kind::Entity]);
        let players = self.seats(file, players);
        if both {
            self.diags.push(
                Diagnostic::new(
                    self.span(file, block),
                    format!("{what} gives both `player` and `players`"),
                )
                .with_help("use `players` alone, with the first character first"),
            );
        }
        let player = single
            .or_else(|| players.first().cloned())
            .or_else(|| none_yet.then(String::new));
        Some(ScenarioDef {
            name: self.string(file, name).unwrap_or_else(|| id.clone()),
            version: self.string(file, version).unwrap_or_default(),
            description: self.string(file, description),
            min_system_version: self.min_version(file, min_system_version),
            content_notes: self.content_notes(file, content_notes),
            min_age: self.min_age(file, min_age),
            starting_level: self.starting_level(file, starting_level),
            system: system?,
            player: player?,
            players,
            gm,
            free_move,
            follows: self.follows(file, follows),
            span: self.span(file, block),
            id,
        })
    }

    /// A scenario's `follows`: the scenario it is written to follow, by its
    /// id, and the keys of the endings of it it expects (see Endings in
    /// DSL.md).
    fn follows(&mut self, file: u32, follows: Option<&Attribute>) -> Option<FollowsDef> {
        let e = self.expr(file, follows)?;
        let help =
            "e.g. `follows = { scenario = \"duel_night\", endings = [\"red_wins\", \"a_draw\"] }`";
        let ExprKind::Object(fields) = e.kind else {
            self.diags.push(
                Diagnostic::new(
                    e.span,
                    "`follows` says the scenario this one follows, and its endings",
                )
                .with_help(help),
            );
            return None;
        };
        let mut scenario = None;
        let mut endings = None;
        for (name, value) in fields {
            match name.as_str() {
                "scenario" => match &value.kind {
                    ExprKind::String(s) if !s.trim().is_empty() => scenario = Some(s.clone()),
                    _ => self.diags.push(
                        Diagnostic::new(
                            value.span,
                            "`scenario` of `follows` is the id of the scenario it follows, in quotes",
                        )
                        .with_help(help),
                    ),
                },
                "endings" => endings = Some(self.follows_endings(&value, help)),
                other => self.diags.push(
                    Diagnostic::new(value.span, format!("`follows` has no `{other}`"))
                        .with_help("it has `scenario` and `endings`"),
                ),
            }
        }
        let (Some(scenario), Some(endings)) = (scenario, endings) else {
            self.diags.push(
                Diagnostic::new(e.span, "`follows` needs both `scenario` and `endings`")
                    .with_help(help),
            );
            return None;
        };
        Some(FollowsDef { scenario, endings })
    }

    /// The keys of the endings a scenario follows: text, each said once.
    fn follows_endings(&mut self, value: &Expr, help: &str) -> Vec<String> {
        let ExprKind::Array(items) = &value.kind else {
            self.diags.push(
                Diagnostic::new(
                    value.span,
                    "`endings` of `follows` is a list of the keys of its endings, in quotes",
                )
                .with_help(help),
            );
            return Vec::new();
        };
        let mut keys: Vec<String> = Vec::new();
        for item in items {
            match &item.kind {
                ExprKind::String(key) if keys.contains(key) => self.diags.push(
                    Diagnostic::new(item.span, format!("ending \"{key}\" is said twice"))
                        .with_help("say each once"),
                ),
                ExprKind::String(key) if !key.trim().is_empty() => keys.push(key.clone()),
                _ => self.diags.push(
                    Diagnostic::new(item.span, "each ending it follows is its key, in quotes")
                        .with_help(help),
                ),
            }
        }
        keys
    }

    /// A scenario's `content_notes`: each text in quotes, not empty, and
    /// said once (see Content notes in docs/dsl/scenarios.md).
    pub(super) fn content_notes(&mut self, file: u32, notes: Option<&Attribute>) -> Vec<String> {
        let Some(list) = self.expr(file, notes) else {
            return Vec::new();
        };
        let help = "e.g. `content_notes = [\"horror\", \"spiders\"]`";
        let ExprKind::Array(items) = &list.kind else {
            self.diags.push(
                Diagnostic::new(
                    list.span,
                    "`content_notes` must be a list of text in quotes",
                )
                .with_help(help),
            );
            return Vec::new();
        };
        let mut said: Vec<String> = Vec::new();
        for item in items {
            let ExprKind::String(text) = &item.kind else {
                self.diags.push(
                    Diagnostic::new(item.span, "each content note is text in quotes")
                        .with_help(help),
                );
                continue;
            };
            let text = text.trim();
            if text.is_empty() {
                self.diags.push(
                    Diagnostic::new(item.span, "a content note is empty")
                        .with_help("say what the scenario holds, e.g. \"spiders\", or take it out"),
                );
            } else if text.chars().count() > MAX_CONTENT_NOTE {
                self.diags.push(
                    Diagnostic::new(
                        item.span,
                        format!("a content note is at most {MAX_CONTENT_NOTE} characters"),
                    )
                    .with_help("say it in a few words, e.g. \"harm to children\""),
                );
            } else if said.iter().any(|s| s.eq_ignore_ascii_case(text)) {
                self.diags.push(
                    Diagnostic::new(item.span, format!("content note \"{text}\" is said twice"))
                        .with_help("say each once"),
                );
            } else {
                said.push(text.to_string());
            }
        }
        said
    }

    /// A scenario's `min_age`: a whole number from 1 to 99 (see Content
    /// notes in docs/dsl/scenarios.md).
    pub(super) fn min_age(&mut self, file: u32, age: Option<&Attribute>) -> Option<u8> {
        let e = self.expr(file, age)?;
        let n = match &e.kind {
            ExprKind::Number(n) => n.to_int(),
            _ => None,
        };
        match n.and_then(|n| u8::try_from(n).ok()) {
            Some(n) if MIN_AGES.contains(&n) => Some(n),
            _ => {
                self.diags.push(
                    Diagnostic::new(e.span, "`min_age` is a whole number from 1 to 99")
                        .with_help("the least age the scenario suits, e.g. `min_age = 16`"),
                );
                None
            }
        }
    }

    /// A scenario's `players`, each an entity, and each named once.
    pub(super) fn seats(&mut self, file: u32, players: Option<&Attribute>) -> Vec<String> {
        let Some(list) = self.expr(file, players) else {
            return Vec::new();
        };
        let ExprKind::Array(items) = &list.kind else {
            self.diags.push(
                Diagnostic::new(list.span, "`players` must be a list of entities")
                    .with_help("e.g. `players = [uugh, ugga]`"),
            );
            return Vec::new();
        };
        if items.is_empty() {
            self.diags.push(Diagnostic::new(
                list.span,
                "`players` must name at least one entity",
            ));
        }
        let mut seats: Vec<String> = Vec::new();
        for item in items {
            let Some(key) = self.resolve_expr(item, &[Kind::Entity]) else {
                continue;
            };
            if seats.contains(&key) {
                self.diags.push(Diagnostic::new(
                    item.span,
                    format!("`{key}` is in `players` twice"),
                ));
            } else {
                seats.push(key);
            }
        }
        seats
    }

    pub(super) fn read_entity(&mut self, file: u32, block: &Block) -> Option<EntityDef> {
        let key = label_text(&block.labels[0]).to_string();
        let what = format!("entity `{key}`");
        // A map is an entity with a grid, read by this reader with its own
        // shape (see `shapes::MAP`)
        let shape = if block.ident.as_str() == "map" {
            &shapes::MAP
        } else {
            &shapes::ENTITY
        };
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(shape, None);
        let ty = r.attribute("type");
        let definition = r.attribute("definition");
        let display = r.attribute("name");
        let description = r.attribute("description");
        let location = r.attribute("location");
        let holder = r.attribute("holder");
        let at = r.attribute("at");
        let facing = r.attribute("facing");
        let map_block = block.ident.as_str() == "map";
        let args = map_block.then(|| map_args(&mut r));
        let abilities = r.attribute("abilities");
        let abilities_learnt = r.attribute("abilities_learnt");
        let choices = if map_block {
            Vec::new()
        } else {
            r.blocks("choices")
        };
        let rest = r.remaining_attributes();
        r.finish(&mut self.diags);
        let abilities = self.names_of(file, abilities, Kind::Definition);
        let abilities_learnt = self.names_of(file, abilities_learnt, Kind::Definition);
        let made = !choices.is_empty();
        let choices = self.read_choices(file, &what, &choices);

        let map = args.and_then(|args| self.read_map(file, block, args));
        let (at_point, line) = self.placing(file, at);
        let facing = match facing {
            Some(a) => self.number(file, Some(a)).unwrap_or(0),
            None => 0,
        };
        let definition = match definition {
            Some(a) => Some(self.reference(file, Some(a), &[Kind::Definition])?),
            None => None,
        };
        let entity_type = match (ty, &definition) {
            (Some(a), None) => self.reference(file, Some(a), &[Kind::EntityType]),
            // The definition's type is filled in by the checks, once
            // definitions are known, and so is the type a choice process
            // makes.
            (None, Some(_)) => Some(String::new()),
            (None, None) if made => Some(String::new()),
            _ => {
                let span = self.span(file, block);
                self.error(
                    span,
                    format!("{what} needs one of `type`, `definition` or `choices`"),
                );
                None
            }
        };
        let holder = self.string(file, holder);
        let location = match location {
            Some(a) => Some(self.reference(file, Some(a), &[Kind::Entity])?),
            None => None,
        };
        let values = rest
            .iter()
            .filter_map(|a| Some((a.key.as_str().to_string(), self.expr(file, Some(a))?)))
            .collect();
        Some(EntityDef {
            entity_type: entity_type?,
            definition,
            display_name: self.expr(file, display),
            description: self.expr(file, description),
            location,
            holder,
            at: at_point,
            line,
            facing,
            map_block,
            map,
            values,
            abilities,
            abilities_learnt,
            choices,
            learnt: Vec::new(),
            span: self.span(file, block),
            key,
        })
    }

    /// An entity's `choices` (see Characters made by choices in docs/dsl/scenarios.md): at
    /// most one block, its `version`, its steps, and its levels, each of steps.
    /// Whether each step and option is the game's is checked once the game is
    /// loaded.
    fn read_choices(&mut self, file: u32, what: &str, blocks: &[&Block]) -> Option<ChoicesDef> {
        let (first, more) = blocks.split_first()?;
        for extra in more {
            let span = self.span(file, *extra);
            self.error(span, format!("{what} has more than one `choices` block"));
        }
        let mut r = Reader::new(file, &first.body, format!("the choices of {what}"))
            .shaped(&shapes::CHOICES, Some("entity"));
        let version = r.attribute("version");
        let steps = r.blocks("step");
        let levels = r.blocks("level");
        r.finish(&mut self.diags);
        if version.is_none() {
            self.missing(
                file,
                first,
                "version",
                format!("the choices of {what} need `version`, the game system's version they were made by, e.g. `version = \"0.1.0\"`"),
            );
        }
        let version = self.string(file, version).unwrap_or_default();
        let steps = self.read_step_choices(file, what, &steps);
        let mut made = Vec::new();
        for (i, level) in levels.iter().enumerate() {
            let which = format!("level {} of the choices of {what}", i + 1);
            let mut r = Reader::new(file, &level.body, which.clone())
                .shaped(&shapes::CHOICES_LEVEL, Some("choices"));
            let steps = r.blocks("step");
            r.finish(&mut self.diags);
            made.push(self.read_step_choices(file, &which, &steps));
        }
        Some(ChoicesDef {
            version,
            steps,
            levels: made,
            worked_out: false,
            span: self.span(file, *first),
        })
    }

    /// Each step's choice, by its id, which may be given once.
    fn read_step_choices(
        &mut self,
        file: u32,
        what: &str,
        blocks: &[&Block],
    ) -> Vec<StepChoiceDef> {
        let mut out: Vec<StepChoiceDef> = Vec::new();
        for b in blocks {
            let Some(step) = self.nested_name(file, b) else {
                continue;
            };
            let span = self.span(file, &b.labels[0]);
            if out.iter().any(|s| s.step == step) {
                self.error(span, format!("{what} chooses for step `{step}` twice"));
                continue;
            }
            let swhat = format!("step `{step}` of {what}");
            let mut r =
                Reader::new(file, &b.body, swhat.clone()).shaped(&shapes::CHOICES_STEP, None);
            let text = r.attribute("text");
            let values = r.attribute("values");
            let chosen = r.attribute("chosen");
            let rolled = r.attribute("rolled");
            r.finish(&mut self.diags);
            let given = [text, values, chosen, rolled]
                .iter()
                .filter(|a| a.is_some())
                .count();
            if given != 1 {
                self.error(
                    span,
                    format!("{swhat} needs one of `text`, `values`, `chosen` and `rolled`, as the step takes"),
                );
                continue;
            }
            let choice = if text.is_some() {
                self.string(file, text).map(StepChoice::Text)
            } else if values.is_some() {
                self.given_values(file, &swhat, values)
            } else if chosen.is_some() {
                self.chosen(file, &swhat, chosen)
            } else {
                self.rolled(file, &swhat, rolled)
            };
            if let Some(choice) = choice {
                out.push(StepChoiceDef { step, choice, span });
            }
        }
        out
    }

    /// `values = { STR = 16, DEX = 13 }`: a number to each option's id.
    fn given_values(
        &mut self,
        file: u32,
        what: &str,
        attr: Option<&Attribute>,
    ) -> Option<StepChoice> {
        let e = self.expr(file, attr)?;
        let ExprKind::Object(fields) = e.kind else {
            self.error(e.span, format!("`values` of {what} must be a number to each option, e.g. `{{ STR = 16, DEX = 13 }}`"));
            return None;
        };
        let mut out = Vec::new();
        for (id, v) in fields {
            match literal_number(&v) {
                Some(n) => out.push((id, n)),
                None => self.error(
                    v.span,
                    format!("`{id}` of {what} must be a number, as written, e.g. `16`"),
                ),
            }
        }
        Some(StepChoice::Values(out))
    }

    /// `chosen = [fighter, "Perception"]`: options by name, bare or in
    /// quotes, or a definition in full, `definition.fighter`.
    fn chosen(&mut self, file: u32, what: &str, attr: Option<&Attribute>) -> Option<StepChoice> {
        let e = self.expr(file, attr)?;
        let ExprKind::Array(items) = e.kind else {
            self.error(
                e.span,
                format!("`chosen` of {what} must be a list, e.g. `[fighter]`"),
            );
            return None;
        };
        let mut out = Vec::new();
        for item in items {
            let name = match &item.kind {
                ExprKind::String(s) => Some(s.clone()),
                _ => match item.path() {
                    Some((name, rest)) if rest.is_empty() => Some(name.to_string()),
                    Some(("definition", rest)) if rest.len() == 1 => Some(rest[0].to_string()),
                    _ => None,
                },
            };
            match name {
                Some(n) => out.push(n),
                None => self.error(item.span, format!("each of `chosen` of {what} must be an option's name, e.g. `fighter` or `\"Perception\"`")),
            }
        }
        Some(StepChoice::Chosen(out))
    }

    /// `rolled = [16, 15, 13]`: each total, in the order thrown.
    fn rolled(&mut self, file: u32, what: &str, attr: Option<&Attribute>) -> Option<StepChoice> {
        let e = self.expr(file, attr)?;
        let items = match e.kind {
            ExprKind::Array(items) => items,
            _ => vec![e],
        };
        let mut out = Vec::new();
        for item in items {
            match literal_number(&item) {
                Some(n) => out.push(n),
                None => self.error(
                    item.span,
                    format!("`rolled` of {what} must be totals, as written, e.g. `[16, 15, 13]`"),
                ),
            }
        }
        Some(StepChoice::Rolled(out))
    }
}

/// A number as it is written, negative or not.
fn literal_number(e: &Expr) -> Option<Decimal> {
    match &e.kind {
        ExprKind::Number(n) => Some(*n),
        ExprKind::Unary(crate::expr::UnaryOp::Neg, inner) => match &inner.kind {
            ExprKind::Number(n) => n.checked_neg(),
            _ => None,
        },
        _ => None,
    }
}

impl Loader {
    /// A prepared encounter (see The `encounter` block in MVP44.md): its
    /// place, notes, text to read aloud, treasure and creatures, each made from a definition or an entity
    /// of the scenario. What they name is checked with the rest.
    pub(super) fn read_encounter(
        &mut self,
        file: u32,
        block: &Block,
    ) -> Option<crate::model::EncounterDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("encounter `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::ENCOUNTER, None);
        let label = r.attribute("label");
        let place = r.attribute("place");
        let notes = r.attribute("notes");
        let read_aloud = r.attribute("read_aloud");
        let treasure = r.attribute("treasure");
        let rewards = r.attribute("rewards");
        let creature_blocks = r.blocks("creature");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);
        let effects = self.read_effects(file, &effects);
        let place = self.required_expr(file, place, block, "place", &what);
        let mut creatures: Vec<crate::model::EncounterCreature> = Vec::new();
        for c in creature_blocks {
            let Some(creature) = self.nested_name(file, c) else {
                continue;
            };
            let cwhat = format!("creature `{creature}` of {what}");
            let mut r = Reader::new(file, &c.body, cwhat.clone())
                .shaped(&shapes::CREATURE, Some("encounter"));
            let label = r.attribute("label");
            let definition = r.attribute("definition");
            let entity = r.attribute("entity");
            let at = r.attribute("at");
            let count = r.attribute("count");
            let facing = r.attribute("facing");
            let group = r.attribute("group");
            r.finish(&mut self.diags);
            let span = self.span(file, &c.labels[0]);
            if creatures.iter().any(|x| x.name == creature) {
                self.error(
                    span,
                    format!("{what} already has a creature called `{creature}`"),
                );
                continue;
            }
            if definition.is_some() == entity.is_some() {
                self.error(
                    span,
                    format!(
                        "{cwhat} needs one of `definition`, to make it from, and `entity`, one of the scenario's to move there"
                    ),
                );
                continue;
            }
            if label.is_some() && entity.is_some() {
                self.error(
                    span,
                    format!(
                        "{cwhat} has a `label`, but an entity has a name of its own; rename the entity, or make the creature from a `definition`"
                    ),
                );
                continue;
            }
            creatures.push(crate::model::EncounterCreature {
                label: self.string(file, label),
                definition: self.expr(file, definition),
                entity: self.expr(file, entity),
                at: self.expr(file, at),
                count: self.expr(file, count),
                facing: self.expr(file, facing),
                group: self.bool(file, group),
                span,
                name: creature,
            });
        }
        Some(crate::model::EncounterDef {
            label: self.string(file, label),
            place: place?,
            notes: self.words(file, notes),
            read_aloud: self.words(file, read_aloud),
            treasure: self.words(file, treasure),
            rewards: self.words(file, rewards),
            effects,
            creatures,
            span: self.span(file, block),
            name,
        })
    }
}

impl Loader {
    /// A way the scenario can end (see Endings in docs/dsl/scenarios.md): its label, what
    /// the GM reads out, the GM's notes, its rewards in words, a condition
    /// which marks it as likely, and the effects it runs as the scenario
    /// ends. What they read is checked with the rest.
    pub(super) fn read_ending(
        &mut self,
        file: u32,
        block: &Block,
    ) -> Option<crate::model::EndingDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("ending `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::ENDING, None);
        let label = r.attribute("label");
        let read_aloud = r.attribute("read_aloud");
        let notes = r.attribute("notes");
        let rewards = r.attribute("rewards");
        let likely = r.attribute("likely");
        let effects = r.blocks("effect");
        r.finish(&mut self.diags);
        if label.is_none() {
            self.missing(
                file,
                block,
                "label",
                format!("{what} needs `label`, what the GM and the players call it, e.g. `label = \"The eggs returned\"`"),
            );
        }
        let effects = self.read_effects(file, &effects);
        Some(crate::model::EndingDef {
            label: self.string(file, label),
            read_aloud: self.words(file, read_aloud),
            notes: self.words(file, notes),
            rewards: self.words(file, rewards),
            likely: self.expr(file, likely),
            effects,
            span: self.span(file, block),
            name,
        })
    }

    /// A `session_question`: what the GM is asked as a session starts, with
    /// the answers they may give (see Session questions in docs/dsl/session-questions.md).
    pub(super) fn read_session_question(
        &mut self,
        file: u32,
        block: &Block,
    ) -> Option<crate::model::SessionQuestionDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("session question `{name}`");
        let mut r =
            Reader::new(file, &block.body, what.clone()).shaped(&shapes::SESSION_QUESTION, None);
        let question = r.attribute("question");
        let from_session = r.attribute("from_session");
        let answer_blocks = r.blocks("answer");
        r.finish(&mut self.diags);
        if question.is_none() {
            self.missing(
                file,
                block,
                "question",
                format!("{what} needs `question`, what the GM is asked, e.g. `question = \"Did the party rest since last time?\"`"),
            );
        }
        let from_session = match self.expr(file, from_session) {
            None => 1,
            Some(e) => match &e.kind {
                ExprKind::Number(n) => match n.to_int().and_then(|n| u64::try_from(n).ok()) {
                    Some(n) if n >= 1 => n,
                    _ => {
                        self.error(e.span, "`from_session` is a whole number, 1 or more");
                        1
                    }
                },
                _ => {
                    self.error(e.span, "`from_session` is a whole number, 1 or more");
                    1
                }
            },
        };
        let mut answers: Vec<crate::model::SessionAnswerDef> = Vec::new();
        for a in answer_blocks {
            let Some(answer) = self.nested_name(file, a) else {
                continue;
            };
            let what = format!("answer `{answer}` of {what}");
            let mut r = Reader::new(file, &a.body, what.clone())
                .shaped(&shapes::SESSION_ANSWER, Some("session_question"));
            let label = r.attribute("label");
            let command = r.attribute("command");
            r.finish(&mut self.diags);
            let span = self.span(file, &a.labels[0]);
            if answers.iter().any(|x| x.name == answer) {
                self.error(
                    span,
                    format!("{what} is there twice: each answer has a name of its own"),
                );
                continue;
            }
            if label.is_none() {
                self.missing(
                    file,
                    a,
                    "label",
                    format!(
                        "{what} needs `label`, what the GM reads, e.g. `label = \"Long Rest\"`"
                    ),
                );
            }
            if command.is_none() {
                self.missing(
                    file,
                    a,
                    "command",
                    format!("{what} needs `command`, the command run for the party, e.g. `command = long_rest`"),
                );
            }
            let command = self.reference(file, command, &[Kind::Command]);
            if let (Some(label), Some(command)) = (self.string(file, label), command) {
                answers.push(crate::model::SessionAnswerDef {
                    name: answer,
                    label,
                    command,
                    span,
                });
            }
        }
        if answers.is_empty() {
            let span = self.span(file, block);
            self.error(
                span,
                format!("{what} needs at least one `answer`, e.g. `answer \"long\" {{ label = \"Long Rest\" command = long_rest }}`"),
            );
        }
        Some(crate::model::SessionQuestionDef {
            question: self.string(file, question)?,
            from_session,
            answers,
            span: self.span(file, block),
            name,
        })
    }
}
