//! Recipes, and checking each by answering it (see Recipes in docs/dsl/recipes.md).
//!
//! A recipe's `make` blocks are blocks only once answered, so `charming
//! check` answers each recipe with a stand-in of each ask's type, and loads
//! what it makes with the rest of the game, as a scenario's blocks are
//! loaded: a `make` is held to the shape of its kind, and its expressions to
//! their types, as any block is. The stand-ins are blocks of a file of their
//! own, which are left out of the game once it is checked.

use std::collections::BTreeMap;
use std::ops::Range;

use hcl_edit::Span as _;
use hcl_edit::expr::Expression;
use hcl_edit::structure::{Block, Body, Structure};

use super::layers::Place;
use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::diag::{Diagnostic, Span};
use crate::expr::{Expr, ExprKind, UnaryOp};
use crate::model::{
    AskKind, AskRoll, AttrType, GameDefinition, RecipeAsk, RecipeDef, RecipeMake, RecipeValue,
};
use crate::recipe::{Answer, AskPart, Taken, ask_uses, make as make_blocks, make_uses, stand_ins};
use crate::shapes;

/// What a recipe may make: blocks of a scenario, and a map's `trigger` and
/// `region`.
const MAKES: &[&str] = &["entity", "map", "encounter", "ending", "trigger", "region"];
/// Those written inside a map, whose `in` says which.
const IN_A_MAP: &[&str] = &["trigger", "region"];

/// Where a block of the stand-ins' file came from, so what is wrong with it
/// is said of the recipe.
pub(super) struct StandIns {
    pub file: u32,
    from: Vec<(Range<usize>, Option<Span>, String)>,
}

/// The text of the stand-ins so far, with what each part is for.
#[derive(Default)]
struct StandInText {
    text: String,
    from: Vec<(Range<usize>, Option<Span>, String)>,
}

impl StandInText {
    /// A block written for a recipe, on a line of its own.
    fn note(&mut self, recipe: &str, written: &str, span: Option<Span>) {
        let start = self.text.len();
        self.text.push_str(written);
        self.text.push('\n');
        self.from
            .push((start..self.text.len(), span, recipe.to_string()));
    }
}

impl StandIns {
    /// An error in the stand-ins' file, said of the `make` it came from.
    pub(super) fn explain(&self, d: Diagnostic) -> Diagnostic {
        let at = d.span.map_or(0, |s| s.start as usize);
        let (span, recipe) = self
            .from
            .iter()
            .find(|(range, _, _)| range.contains(&at))
            .map(|(_, span, recipe)| (*span, recipe.as_str()))
            .unwrap_or((None, "?"));
        let mut out = Diagnostic::new(
            span,
            format!(
                "what recipe `{recipe}` makes, answered with stand-ins to check it, does not load: {}",
                d.message
            ),
        );
        out.help = d.help;
        out
    }
}

impl Loader {
    /// The recipes among the top-level blocks.
    pub(super) fn read_recipes(&mut self, bodies: &[(u32, Body)]) -> Vec<RecipeDef> {
        let mut recipes: Vec<RecipeDef> = Vec::new();
        for (file, body) in bodies {
            for s in body {
                let Structure::Block(b) = s else { continue };
                if b.ident.as_str() != "recipe" || b.labels.len() != 1 {
                    continue;
                }
                // What a game offers a GM to make is the game's, not the
                // scenario's (see Recipes in docs/dsl/recipes.md)
                if self.place_of(*file) == Place::Scenario {
                    let span = self.span(*file, &b.labels[0]);
                    let name = label_text(&b.labels[0]).to_string();
                    self.diags.push(
                        Diagnostic::new(
                            span,
                            format!("recipe `{name}` is in a scenario, and only a game system declares one"),
                        )
                        .with_help(
                            "a recipe is what the game offers any GM to make in one step: move it to a file of the game system, or write the blocks it would make in the scenario",
                        ),
                    );
                    continue;
                }
                let Some(recipe) = self.read_recipe(*file, b) else {
                    continue;
                };
                if let Some(first) = recipes.iter().find(|r| r.name == recipe.name) {
                    let span = self.span(*file, &b.labels[0]);
                    self.defined_twice("recipe", &recipe.name, span, first.span);
                } else {
                    recipes.push(recipe);
                }
            }
        }
        recipes
    }

    fn read_recipe(&mut self, file: u32, block: &Block) -> Option<RecipeDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("recipe `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::RECIPE, None);
        let label = r.attribute("label");
        let help = r.attribute("help");
        let asks = r.blocks("ask");
        let makes = r.blocks("make");
        r.finish(&mut self.diags);
        let label = self
            .required_expr(file, label, block, "label", &what)
            .and_then(|_| self.string(file, label));
        let help = self.string(file, help);
        let mut recipe = RecipeDef {
            label: label.unwrap_or_else(|| name.clone()),
            name,
            help,
            asks: Vec::new(),
            makes: Vec::new(),
            span: self.span(file, block),
        };
        for b in asks {
            if let Some(ask) = self.read_recipe_ask(file, b, &recipe) {
                recipe.asks.push(ask);
            }
        }
        for b in &makes {
            if let Some(make) = self.read_make(file, b, &recipe) {
                recipe.makes.push(make);
            }
        }
        self.check_make_uses(file, &recipe, &makes);
        if recipe.makes.is_empty()
            && !block
                .body
                .iter()
                .any(|s| matches!(s, Structure::Block(b) if b.ident.as_str() == "make"))
        {
            let span = self.span(file, block);
            self.error(
                span,
                format!("{what} makes nothing: give it a `make` block"),
            );
        }
        Some(recipe)
    }

    fn read_recipe_ask(
        &mut self,
        file: u32,
        block: &Block,
        recipe: &RecipeDef,
    ) -> Option<RecipeAsk> {
        let name = self.nested_name(file, block)?;
        let what = format!("ask `{name}` of recipe `{}`", recipe.name);
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::RECIPE_ASK, None);
        let ty = r.attribute("type");
        let label = r.attribute("label");
        let options = r.attribute("options");
        let default = r.attribute("default");
        let visible = r.attribute("visible");
        let (dice, table) = (r.attribute("dice"), r.attribute("table"));
        let (column, add) = (r.attribute("column"), r.attribute("add"));
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        if !is_identifier(&name) {
            self.error(
                span,
                format!("`{name}` cannot name a question: use letters, digits and `_`, starting with a letter"),
            );
        }
        if recipe.asks.iter().any(|a| a.name == name) {
            self.error(
                span,
                format!("recipe `{}` asks `{name}` twice", recipe.name),
            );
        }
        let ty = self.required_expr(file, ty, block, "type", &what)?;
        let kind = self.ask_kind(&ty)?;
        let label = self.string(file, label).unwrap_or_else(|| name.clone());
        let takes_values = matches!(
            kind,
            AskKind::Value(AttrType::Number | AttrType::String | AttrType::Bool)
        );
        let options_expr = self.expr(file, options);
        let default_expr = self.expr(file, default);
        let mut options = Vec::new();
        if let Some(e) = options_expr {
            match (&e.kind, takes_values) {
                (ExprKind::Array(items), true) => {
                    for item in items {
                        match recipe_value(item) {
                            Some(v) if value_fits(&kind, &v) => options.push(v),
                            _ => self.error(
                                item.span,
                                format!("each option must be written out, as {}", kind_hint(&kind)),
                            ),
                        }
                    }
                }
                (_, true) => self.error(
                    e.span,
                    "`options` must be a list written out, e.g. `[\"STR\", \"DEX\"]`",
                ),
                (_, false) => self.error(
                    e.span,
                    "only a number, text or true or false is chosen from options",
                ),
            }
        }
        let default = match default_expr {
            Some(e) if takes_values => match recipe_value(&e) {
                Some(v) if value_fits(&kind, &v) => {
                    if !options.is_empty() && !options.contains(&v) {
                        self.error(e.span, "its `default` is not one of its `options`");
                    }
                    Some(v)
                }
                _ => {
                    self.error(
                        e.span,
                        format!("`default` must be written out, as {}", kind_hint(&kind)),
                    );
                    None
                }
            },
            Some(e) => {
                self.error(e.span, "only a number, text or true or false has a default");
                None
            }
            None => None,
        };
        let visible = match self.expr(file, visible) {
            Some(Expr {
                kind: ExprKind::Bool(b),
                ..
            }) if kind == AskKind::Area => b,
            Some(e) => {
                let why = if kind == AskKind::Area {
                    "`visible` must be `true` or `false`"
                } else {
                    "only an `area` has `visible`"
                };
                self.error(e.span, why);
                false
            }
            None => false,
        };
        let rolled = self.ask_roll(file, &what, &kind, (dice, table, column, add), span);
        Some(RecipeAsk {
            name,
            kind,
            label,
            options,
            default,
            visible,
            rolled,
            span,
        })
    }

    /// What answers an ask by dice: `dice`, or a roll on a random `table`,
    /// with `column` of its row and what to `add` (see Recipes in docs/dsl/recipes.md).
    fn ask_roll(
        &mut self,
        file: u32,
        what: &str,
        kind: &AskKind,
        (dice, table, column, add): (
            Option<&hcl_edit::structure::Attribute>,
            Option<&hcl_edit::structure::Attribute>,
            Option<&hcl_edit::structure::Attribute>,
            Option<&hcl_edit::structure::Attribute>,
        ),
        span: Option<Span>,
    ) -> Option<AskRoll> {
        if dice.is_none() && table.is_none() {
            for (name, a) in [("column", column), ("add", add)] {
                if let Some(a) = a {
                    let at = self.span(file, a);
                    self.error(
                        at,
                        format!(
                            "{what} has `{name}` and nothing to roll: give it `dice`, or a `table`"
                        ),
                    );
                }
            }
            return None;
        }
        let number = matches!(kind, AskKind::Value(AttrType::Number));
        let text = matches!(kind, AskKind::Value(AttrType::String));
        if !number && !text {
            self.error(
                span,
                format!("{what} is rolled, so is a `number` or `string`, as the dice answer it"),
            );
            return None;
        }
        if let (Some(d), Some(_)) = (dice, table) {
            let at = self.span(file, d);
            self.error(
                at,
                format!("{what} rolls dice or a table, not both: a table throws its own dice"),
            );
            return None;
        }
        let dice_text = dice.and_then(|d| {
            let at = self.span(file, d);
            let text = self.string(file, Some(d))?;
            if let Err(message) = crate::dice::Dice::parse(&text) {
                self.error(at, message);
            }
            Some(text)
        });
        let table_name = table.and_then(|t| self.random_table(file, t));
        if table.is_some() && table_name.is_none() {
            return None;
        }
        let column_name = self.string(file, column);
        if let (Some(c), Some(t)) = (&column_name, &table_name) {
            let at = column.and_then(|a| self.span(file, a));
            let found = self
                .tables
                .iter()
                .find(|x| &x.name == t)
                .and_then(|x| x.columns.iter().find(|x| &x.name == c))
                .map(|x| x.ty.clone());
            match found {
                None => self.error(at, format!("table `{t}` has no column `{c}`")),
                Some(AttrType::Number) if !number => self.error(
                    at,
                    format!("`{c}` is a number, so {what} must be a `number`"),
                ),
                Some(AttrType::String) if !text => {
                    self.error(at, format!("`{c}` is text, so {what} must be a `string`"))
                }
                Some(AttrType::Number | AttrType::String) => {}
                Some(_) => self.error(
                    at,
                    format!("`{c}` is neither a number nor text, so cannot answer {what}"),
                ),
            }
        } else if table_name.is_some() && column_name.is_none() && !text {
            self.error(span, format!("{what} rolls on a table with no `column`, so is answered by how its row is said: make it a `string`, or name the `column`"));
        }
        if column_name.is_some() && table_name.is_none() {
            let at = column.and_then(|a| self.span(file, a));
            self.error(at, format!("{what} has `column` and no `table`"));
        }
        let add = self.expr(file, add);
        Some(AskRoll {
            dice: dice_text,
            table: table_name,
            column: column_name,
            add,
            span,
        })
    }

    /// What an ask's `type` says: `number`, `string`, `bool`, `point`,
    /// `place`, `line`, `area`, `definition(<type>)`, or an entity type.
    /// Whether a type is one there is is checked once types are known (see
    /// `check_recipe_types`).
    fn ask_kind(&mut self, e: &Expr) -> Option<AskKind> {
        match &e.kind {
            ExprKind::Var(name) => Some(match name.as_str() {
                "number" => AskKind::Value(AttrType::Number),
                "string" => AskKind::Value(AttrType::String),
                "bool" => AskKind::Value(AttrType::Bool),
                "point" => AskKind::Value(AttrType::Point),
                "place" => AskKind::Place,
                "line" => AskKind::Line,
                "area" => AskKind::Area,
                other => AskKind::Value(AttrType::Entity(other.to_string())),
            }),
            ExprKind::Call(f, args) if f == "definition" && args.len() == 1 => {
                match args[0].path() {
                    Some((name, rest)) if rest.is_empty() => {
                        Some(AskKind::Value(AttrType::Definition(Some(name.to_string()))))
                    }
                    _ => {
                        self.error(
                            args[0].span,
                            "write the type of the definition, e.g. `definition(monster)`",
                        );
                        None
                    }
                }
            }
            ExprKind::GetAttr(..) => match e.path() {
                Some(("entity_type", rest)) if rest.len() == 1 => {
                    Some(AskKind::Value(AttrType::Entity(rest[0].to_string())))
                }
                _ => {
                    self.error(e.span, ASK_TYPES);
                    None
                }
            },
            _ => {
                self.error(e.span, ASK_TYPES);
                None
            }
        }
    }

    fn read_make(&mut self, file: u32, block: &Block, recipe: &RecipeDef) -> Option<RecipeMake> {
        if block.labels.is_empty() || block.labels.len() > 2 {
            let span = self.span(file, block);
            self.error(
                span,
                "`make` needs the kind of block it makes, and may name it, e.g. `make \"trigger\" { ... }` or `make \"entity\" \"key\" { ... }`",
            );
            return None;
        }
        let kind = label_text(&block.labels[0]).to_string();
        let name = block.labels.get(1).map(|l| label_text(l).to_string());
        let what = format!("a `make` of recipe `{}`", recipe.name);
        let mut r = Reader::new(file, &block.body, what).shaped(&shapes::RECIPE_MAKE, None);
        let into = r.attribute("in");
        // What it holds is its kind's own, read when it is answered
        r.remaining_attributes();
        r.remaining_blocks();
        r.finish(&mut self.diags);
        let span = self.span(file, block);
        if !MAKES.contains(&kind.as_str()) {
            let mut d = Diagnostic::new(
                self.span(file, &block.labels[0]),
                format!(
                    "a recipe cannot make a `{kind}`; it makes {}",
                    MAKES.join(", ")
                ),
            );
            if let Some(c) = crate::diag::closest(&kind, MAKES.iter().copied()) {
                d = d.with_help(format!("did you mean `{c}`?"));
            }
            self.diags.push(d);
            return None;
        }
        if let Some(n) = &name {
            let at = self.span(file, &block.labels[1]);
            if !n
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                || !n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                self.error(
                    at,
                    format!("`{n}` cannot name a `make`: a name is letters, digits and `_`"),
                );
                return None;
            }
            if crate::recipe::named_as(&kind).is_none() {
                self.error(
                    at,
                    format!("a `{kind}` cannot be named, as nothing refers to one: only an `entity`, a `map` or a `region` is named"),
                );
                return None;
            }
            if recipe.makes.iter().any(|m| m.name.as_deref() == Some(n)) {
                self.error(
                    at,
                    format!("recipe `{}` names two of its `make`s `{n}`", recipe.name),
                );
                return None;
            }
        }
        let mut ask_of_in = None;
        match (self.expr(file, into), IN_A_MAP.contains(&kind.as_str())) {
            (Some(e), true) => match ask_in(&e) {
                Some(name) => match recipe.ask(&name) {
                    Some(a) if matches!(a.kind, AskKind::Value(AttrType::Point) | AskKind::Line | AskKind::Area) => {
                        ask_of_in = Some(name);
                    }
                    Some(_) => self.error(e.span, format!("`ask.{name}` is not on a map: use the name of a `point`, `line` or `area` question")),
                    None => self.error(e.span, format!("recipe `{}` has no question `{name}`", recipe.name)),
                },
                None => self.error(e.span, "`in` must be `ask.<name>.map`, the map of a question"),
            },
            (None, true) => self.error(
                span,
                format!("a `{kind}` is a map's, so its `make` needs `in = ask.<name>.map`, the map it is written inside"),
            ),
            (Some(e), false) => self.error(e.span, format!("only a map's `trigger` or `region` has `in`; a `{kind}` is written at the top")),
            (None, false) => {}
        }
        // Each answer it uses is a question the recipe asks
        for u in ask_uses(&block.body) {
            if let Some(bad) = &u.bad {
                self.error(Some(Span::new(file, u.range.clone())), bad.clone());
                continue;
            }
            match recipe.ask(&u.name) {
                None => {
                    let mut d = Diagnostic::new(
                        Some(Span::new(file, u.range.clone())),
                        format!("recipe `{}` has no question `{}`", recipe.name, u.name),
                    );
                    if let Some(c) =
                        crate::diag::closest(&u.name, recipe.asks.iter().map(|a| a.name.as_str()))
                    {
                        d = d.with_help(format!("did you mean `ask.{c}`?"));
                    }
                    self.diags.push(d);
                }
                Some(a) if u.part == AskPart::At && !matches!(a.kind, AskKind::Area) => {
                    self.error(
                        Some(Span::new(file, u.range.clone())),
                        format!(
                            "`ask.{}.at` is a cell of an area: only an `area` question has one",
                            u.name
                        ),
                    );
                }
                Some(a)
                    if u.part == AskPart::Map
                        && !matches!(
                            a.kind,
                            AskKind::Value(AttrType::Point) | AskKind::Line | AskKind::Area
                        ) =>
                {
                    self.error(
                        Some(Span::new(file, u.range.clone())),
                        format!(
                            "`ask.{}.map` is not on a map: only a `point`, `line` or `area` is",
                            u.name
                        ),
                    );
                }
                Some(_) => {}
            }
        }
        let text = self
            .sources
            .file(file)
            .zip(block.span())
            .and_then(|(f, r)| f.text.get(r))?
            .to_string();
        Some(RecipeMake {
            kind,
            name,
            into: ask_of_in,
            text,
            span,
        })
    }

    /// Each `make.<name>` in a `make` names another `make` of the recipe,
    /// as `ask.<name>` names a question.
    fn check_make_uses(&mut self, file: u32, recipe: &RecipeDef, makes: &[&Block]) {
        for block in makes {
            let own = block.labels.get(1).map(label_text);
            for u in make_uses(&block.body) {
                let at = Some(Span::new(file, u.range.clone()));
                if let Some(bad) = &u.bad {
                    self.error(at, bad.clone());
                    continue;
                }
                if own == Some(u.name.as_str()) {
                    self.error(
                        at,
                        format!(
                            "a `make` cannot name itself: `make.{}` is the block it makes",
                            u.name
                        ),
                    );
                    continue;
                }
                if !recipe
                    .makes
                    .iter()
                    .any(|m| m.name.as_deref() == Some(u.name.as_str()))
                {
                    let mut d = Diagnostic::new(
                        at,
                        format!(
                            "recipe `{}` makes nothing named `{}`: name a `make` with a second label, e.g. `make \"entity\" \"{}\"`",
                            recipe.name, u.name, u.name
                        ),
                    );
                    if let Some(c) = crate::diag::closest(
                        &u.name,
                        recipe.makes.iter().filter_map(|m| m.name.as_deref()),
                    ) {
                        d = d.with_help(format!("did you mean `make.{c}`?"));
                    }
                    self.diags.push(d);
                }
            }
        }
    }

    /// Holds each recipe's asks to the types there are: an entity type, and
    /// the type of a definition.
    pub(super) fn check_recipe_types(&mut self, recipes: &[RecipeDef]) {
        for recipe in recipes {
            for ask in &recipe.asks {
                let name = match &ask.kind {
                    AskKind::Value(AttrType::Entity(t) | AttrType::Definition(Some(t))) => t,
                    _ => continue,
                };
                if !self
                    .names
                    .get(&Kind::EntityType)
                    .is_some_and(|t| t.contains_key(name))
                {
                    self.unknown(name, ask.span, &[Kind::EntityType]);
                }
            }
        }
    }

    /// The stand-ins of the recipes, as a file added to the game, with what
    /// each is for; `None` if there are no recipes, or the stand-ins cannot
    /// be made. They are read with the rest, so a `make` which could never
    /// load is an error in the game system.
    pub(super) fn stand_in_file(
        &mut self,
        bodies: &mut Vec<(u32, Body)>,
        recipes: &[RecipeDef],
    ) -> Option<StandIns> {
        if recipes.is_empty() {
            return None;
        }
        let map_type = self.map_type(bodies);
        let mut out = StandInText::default();
        for recipe in recipes {
            self.stand_in_recipe(bodies, recipe, map_type.as_deref(), &mut out);
        }
        let StandInText { text, from } = out;
        if text.is_empty() {
            return None;
        }
        let file = self
            .sources
            .add("recipes, answered with stand-ins".to_string(), text.clone());
        match hcl_edit::parser::parse_body(&text) {
            Ok(body) => bodies.push((file, body)),
            Err(e) => {
                self.error(
                    None,
                    format!("a recipe's stand-ins could not be written: {}", e.message()),
                );
                self.sources.files.pop();
                return None;
            }
        }
        Some(StandIns { file, from })
    }

    /// One recipe's stand-ins, added to `out`: the entities it asks for, the
    /// blocks it makes, and a map to hold them if it asks for a place.
    fn stand_in_recipe(
        &mut self,
        bodies: &[(u32, Body)],
        recipe: &RecipeDef,
        map_type: Option<&str>,
        out: &mut StandInText,
    ) {
        let map = format!("check_{}_map", recipe.name);
        let found = stand_ins(recipe, |ask, n| {
            self.stand_in_answer(bodies, recipe, &map, ask, n)
        });
        let answers = match found {
            Ok(a) => a,
            Err((ask, why)) => {
                self.error(
                    recipe.span,
                    format!("recipe `{}` cannot be checked: {ask}: {why}", recipe.name),
                );
                return;
            }
        };
        let needs_map = recipe.asks.iter().any(|a| {
            matches!(
                a.kind,
                AskKind::Place | AskKind::Line | AskKind::Area | AskKind::Value(AttrType::Point)
            )
        });
        if needs_map && map_type.is_none() {
            self.error(
                recipe.span,
                format!("recipe `{}` asks for a place on a map, but the game has no entity type with `is_map` to check it with", recipe.name),
            );
            return;
        }
        self.stand_in_entities(
            bodies,
            recipe,
            &answers,
            needs_map.then_some(map.as_str()),
            out,
        );
        let mut inside = String::new();
        let made = match make_blocks(recipe, &answers, &Taken::default(), None) {
            Ok(m) => m,
            Err(e) => {
                self.error(
                    recipe.span,
                    format!("recipe `{}` cannot be checked: {}", recipe.name, e.message),
                );
                return;
            }
        };
        // What it makes: a region for each `area` it asks, then each `make`
        let regions = recipe
            .asks
            .iter()
            .filter(|a| a.kind == AskKind::Area)
            .count();
        let mut spans = Vec::new();
        let mut inside_at = Vec::new();
        for (i, block) in made.iter().enumerate() {
            let span = if i < regions {
                recipe
                    .asks
                    .iter()
                    .filter(|a| a.kind == AskKind::Area)
                    .nth(i)
                    .and_then(|a| a.span)
            } else {
                recipe.makes.get(i - regions).and_then(|m| m.span)
            };
            if block.into.is_some() {
                let start = inside.len();
                inside.push_str(&block.text);
                inside.push('\n');
                inside_at.push((start..inside.len(), span));
            } else {
                spans.push((block.text.clone(), span));
            }
        }
        for (written, span) in spans {
            out.note(&recipe.name, &written, span);
        }
        if let Some(map_type) = map_type
            && needs_map
        {
            let head = format!(
                "map \"{map}\" {{\n  type = {map_type}\n  name = \"Check {}\"\n  grid = \"square\"\n  columns = 20\n  rows = 20\n  scale = 5\n",
                recipe.name
            );
            let start = out.text.len() + head.len();
            for (range, span) in inside_at {
                out.from.push((
                    start + range.start..start + range.end,
                    span,
                    recipe.name.clone(),
                ));
            }
            out.text.push_str(&head);
            out.text.push_str(&inside);
            out.text.push_str("}\n");
        }
    }

    /// The entities a recipe asks for, of their types, written for the
    /// stand-ins, on the stand-in map where there is one.
    fn stand_in_entities(
        &mut self,
        bodies: &[(u32, Body)],
        recipe: &RecipeDef,
        answers: &BTreeMap<String, Answer>,
        map: Option<&str>,
        out: &mut StandInText,
    ) {
        for ask in &recipe.asks {
            if let AskKind::Value(AttrType::Entity(t)) = &ask.kind
                && let Some(Answer::Entity(key)) = answers.get(&ask.name)
            {
                // An abstract type has no entity of its own, so one of
                // its definitions stands in, e.g. a monster for a creature
                let what = match self.is_abstract(bodies, t) {
                    true => match self.definition_of(bodies, t) {
                        Some(d) => format!("definition = {d}"),
                        None => {
                            self.error(
                                recipe.span,
                                format!("recipe `{}` cannot be checked: {}: the game has no definition of type `{t}` to check it with, as `{t}` is abstract", recipe.name, ask.name),
                            );
                            continue;
                        }
                    },
                    false => format!("type = {t}"),
                };
                // On the stand-in map, where there is one
                let at = if let Some(map) = map {
                    format!("  location = {map}\n")
                } else {
                    String::new()
                };
                let written = format!("entity \"{key}\" {{\n  {what}\n{at}}}");
                out.note(&recipe.name, &written, ask.span);
            }
        }
    }

    /// What stands in for what a recipe asks, `map` being the stand-in map.
    fn stand_in_answer(
        &self,
        bodies: &[(u32, Body)],
        recipe: &RecipeDef,
        map: &str,
        ask: &RecipeAsk,
        n: usize,
    ) -> Result<Answer, String> {
        match &ask.kind {
            AskKind::Value(AttrType::Definition(Some(t))) => self
                .definition_of(bodies, t)
                .map(Answer::Definition)
                .ok_or_else(|| {
                    format!("the game has no definition of type `{t}` to check it with")
                }),
            AskKind::Value(AttrType::Entity(_)) => Ok(Answer::Entity(format!(
                "check_{}_{}",
                recipe.name, ask.name
            ))),
            AskKind::Place => Ok(Answer::Place(map.to_string())),
            AskKind::Value(AttrType::Point) => Ok(Answer::Point {
                map: map.to_string(),
                x: 1,
                y: 1,
            }),
            AskKind::Line => Ok(Answer::Line {
                map: map.to_string(),
                points: vec![[1, 17], [3, 17]],
                edges: Vec::new(),
            }),
            AskKind::Area => {
                let row = i64::try_from(n).unwrap_or(1);
                Ok(Answer::Area {
                    map: map.to_string(),
                    cells: vec![[1, row + 2], [2, row + 2]],
                })
            }
            _ => Err("it cannot be checked".to_string()),
        }
    }

    /// The first entity type declared with `is_map = true`.
    fn map_type(&self, bodies: &[(u32, Body)]) -> Option<String> {
        bodies
            .iter()
            .flat_map(|(_, body)| body.blocks())
            .find_map(|b| {
                if b.ident.as_str() != "entity_type" {
                    return None;
                }
                let is_map = b.body.get_attribute("is_map")?;
                matches!(&is_map.value, Expression::Bool(v) if *v.value())
                    .then(|| b.labels.first().map(|l| label_text(l).to_string()))?
            })
    }

    /// Whether an entity type is declared with `abstract = true`.
    fn is_abstract(&self, bodies: &[(u32, Body)], of: &str) -> bool {
        bodies.iter().flat_map(|(_, body)| body.blocks()).any(|b| {
            b.ident.as_str() == "entity_type"
                && b.labels.first().is_some_and(|l| label_text(l) == of)
                && b.body
                    .get_attribute("abstract")
                    .is_some_and(|a| matches!(&a.value, Expression::Bool(v) if *v.value()))
        })
    }

    /// The key of the first definition of an entity type, or of one
    /// extending it.
    fn definition_of(&self, bodies: &[(u32, Body)], of: &str) -> Option<String> {
        let extends = |name: &str| -> Option<String> {
            bodies
                .iter()
                .flat_map(|(_, body)| body.blocks())
                .find_map(|b| {
                    (b.ident.as_str() == "entity_type"
                        && b.labels.first().is_some_and(|l| label_text(l) == name))
                    .then(|| {
                        b.body
                            .get_attribute("extends")
                            .and_then(|a| name_of(&a.value))
                    })?
                })
        };
        let is_a = |ty: &str| {
            let mut at = Some(ty.to_string());
            let mut steps = 0;
            while let Some(t) = at {
                if t == of {
                    return true;
                }
                steps += 1;
                if steps > 32 {
                    return false;
                }
                at = extends(&t);
            }
            false
        };
        bodies
            .iter()
            .flat_map(|(_, body)| body.blocks())
            .find_map(|b| {
                if b.ident.as_str() != "definition" {
                    return None;
                }
                let ty = b
                    .body
                    .get_attribute("type")
                    .and_then(|a| name_of(&a.value))?;
                is_a(&ty).then(|| b.labels.first().map(|l| label_text(l).to_string()))?
            })
    }

    /// What is left of the stand-ins once the game is checked: they are
    /// taken out of it, so nothing but its checks has seen them.
    pub(super) fn forget_stand_ins(&mut self, game: &mut GameDefinition, stand: &StandIns) {
        let ours = |span: Option<Span>| span.is_some_and(|s| s.file == stand.file);
        game.entities.retain(|e| !ours(e.span));
        game.encounters.retain(|e| !ours(e.span));
        game.endings.retain(|e| !ours(e.span));
        game.warnings.retain(|w| !ours(w.span));
        game.forget_names();
    }
}

const ASK_TYPES: &str = "expected what is asked: number, string, bool, point, place, line, area, definition(<type>), or an entity type";

fn name_of(e: &Expression) -> Option<String> {
    match e {
        Expression::Variable(v) => Some(v.as_str().to_string()),
        Expression::Traversal(t) => match (&t.expr, t.operators.as_slice()) {
            (Expression::Variable(root), [op]) if root.as_str() == "entity_type" => {
                match op.value() {
                    hcl_edit::expr::TraversalOperator::GetAttr(name) => {
                        Some(name.as_str().to_string())
                    }
                    _ => None,
                }
            }
            _ => None,
        },
        _ => None,
    }
}

fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A value written out: a number, text without templates, or true or false.
fn recipe_value(e: &Expr) -> Option<RecipeValue> {
    match &e.kind {
        ExprKind::Number(n) => Some(RecipeValue::Number(n.to_string())),
        ExprKind::Unary(UnaryOp::Neg, inner) => match &inner.kind {
            ExprKind::Number(n) => Some(RecipeValue::Number(format!("-{n}"))),
            _ => None,
        },
        ExprKind::String(s) => Some(RecipeValue::Text(s.clone())),
        ExprKind::Bool(b) => Some(RecipeValue::Bool(*b)),
        _ => None,
    }
}

fn value_fits(kind: &AskKind, v: &RecipeValue) -> bool {
    matches!(
        (kind, v),
        (AskKind::Value(AttrType::Number), RecipeValue::Number(_))
            | (AskKind::Value(AttrType::String), RecipeValue::Text(_))
            | (AskKind::Value(AttrType::Bool), RecipeValue::Bool(_))
    )
}

fn kind_hint(kind: &AskKind) -> &'static str {
    match kind {
        AskKind::Value(AttrType::Number) => "a number",
        AskKind::Value(AttrType::String) => "text in quotes",
        _ => "`true` or `false`",
    }
}

/// The ask in `ask.<name>.map`.
fn ask_in(e: &Expr) -> Option<String> {
    match e.path() {
        Some(("ask", rest)) if rest.len() == 2 && rest[1] == "map" => Some(rest[0].to_string()),
        _ => None,
    }
}
