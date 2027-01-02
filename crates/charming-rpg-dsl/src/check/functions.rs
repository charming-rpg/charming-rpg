//! Calls to functions in an expression: the language's own, by what they are
//! about, and those a game writes.

use std::collections::BTreeMap;

use super::Checker;
use super::exprs::{row_shape, table_name};
use super::shapes::{Kind, Scope, Shape, fits, fits_parameter, narrowed, type_shape};
use crate::builtins::Builtin;
use crate::diag::{Diagnostic, Span, closest};
use crate::expr::{Expr, ExprKind};
use crate::load::FUNCTIONS;
use crate::model::{BlockKind, FunctionDef, ParamType};

impl Checker<'_> {
    pub(super) fn call(
        &mut self,
        span: Option<Span>,
        name: &str,
        args: &[Expr],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        if let Some(f) = self.game.function(name) {
            return self.user_call(span, f, args, scope, derived);
        }
        let Some(builtin) = Builtin::named(name) else {
            let mut d = Diagnostic::new(span, format!("unknown function `{name}`"));
            let mut known: Vec<&str> = FUNCTIONS.to_vec();
            known.extend(self.game.functions.iter().map(|f| f.name.as_str()));
            if let Some(c) = closest(name, known.iter().copied()) {
                d = d.with_help(format!("did you mean `{c}`?"));
            }
            self.diags.push(d);
            return Shape::Unknown;
        };
        if let Some(why) = builtin.wrong_count(args.len()) {
            self.error(span, why);
        }
        match builtin {
            Builtin::SortBy | Builtin::MinBy | Builtin::MaxBy if args.len() == 2 => {
                return self.ordered_by(builtin, args, scope, derived);
            }
            Builtin::Any | Builtin::All | Builtin::Count | Builtin::Filter if args.len() == 2 => {
                return self.each_condition(builtin, args, scope, derived);
            }
            Builtin::Flatten if args.len() == 1 => return self.flatten(args, scope, derived),
            Builtin::Switch if args.len() >= 2 => return self.switch(span, args, scope, derived),
            Builtin::Threshold if args.len() >= 3 => {
                return self.threshold(args, scope, derived);
            }
            _ => {}
        }
        let shapes: Vec<Shape> = args
            .iter()
            .map(|a| self.expr_for(a, scope, derived))
            .collect();
        // With no condition, the items are it, and these are never true or
        // false
        if matches!(builtin, Builtin::Any | Builtin::All | Builtin::Count)
            && let [list] = shapes.as_slice()
            && matches!(
                list,
                Shape::Entities(_) | Shape::Definitions(_) | Shape::Instances | Shape::Records(_)
            )
        {
            self.diags.push(
                Diagnostic::new(
                    args[0].span,
                    format!(
                        "`{name}` of one list needs a list of true and false, but this is {}",
                        list.describe()
                    ),
                )
                .with_help(format!(
                    "give it the condition too, e.g. `{name}(list, each.READY)`, or ask how many there are, `length(list) > 0`"
                )),
            );
        }
        self.status_call(builtin, args, &shapes, scope)
            .or_else(|| self.ability_call(builtin, args, &shapes))
            .or_else(|| self.place_call(builtin, args, &shapes, scope))
            .or_else(|| self.value_call(span, builtin, args, &shapes, scope))
            .unwrap_or(Shape::Unknown)
    }

    /// The shape of a call about statuses, `None` for any other function.
    fn status_call(
        &mut self,
        builtin: Builtin,
        args: &[Expr],
        shapes: &[Shape],
        scope: &Scope,
    ) -> Option<Shape> {
        let name = builtin.name();
        Some(match builtin {
            // The status is any expression which gives one, which is
            // checked where it can be seen (see Statuses as values in
            // DSL.md)
            Builtin::HasStatus | Builtin::ImmuneTo => {
                if let (Some(o), Some(shape)) = (args.get(1), shapes.get(1))
                    && !matches!(
                        shape,
                        Shape::Block(crate::model::BlockKind::Status) | Shape::Unknown
                    )
                {
                    self.error(
                        o.span,
                        format!(
                            "the second argument of `{name}` must be a status, e.g. `status.sheep`, but this is {}",
                            shape.describe()
                        ),
                    );
                }
                Shape::Value(Kind::Bool)
            }
            // The instances on an entity, in the order they started (see
            // Expressions in docs/dsl/expressions.md).
            Builtin::Statuses => {
                if let (Some(s), Some(shape)) = (args.get(1), shapes.get(1))
                    && !matches!(
                        shape,
                        Shape::Block(crate::model::BlockKind::Status) | Shape::Unknown
                    )
                {
                    self.error(
                        s.span,
                        format!(
                            "the second argument of `statuses` must be a status, e.g. `status.poisoned`, but this is {}",
                            shape.describe()
                        ),
                    );
                }
                Shape::Instances
            }
            Builtin::StatusesFrom => Shape::Instances,
            Builtin::HasAnyStatus => {
                if let Some(list) = args.get(1)
                    && let ExprKind::Array(items) = &list.kind
                {
                    for item in items {
                        let (diags, warnings) = (self.diags.len(), self.warnings.len());
                        let shape = self.expr(item, scope);
                        self.diags.truncate(diags);
                        self.warnings.truncate(warnings);
                        if !matches!(
                            shape,
                            Shape::Block(crate::model::BlockKind::Status) | Shape::Unknown
                        ) {
                            self.error(
                                item.span,
                                format!("`has_any_status` takes statuses, e.g. `status.stunned`, but this is {}", shape.describe()),
                            );
                        }
                    }
                }
                Shape::Value(Kind::Bool)
            }
            _ => return None,
        })
    }

    /// `used`, `capacity_of` and `over`: the second argument is the name of
    /// a container of the first argument's type, in quotes.
    fn check_container_named(&mut self, builtin: Builtin, args: &[Expr], shapes: &[Shape]) {
        let name = builtin.name();
        let (Some(named), Some(shape)) = (args.get(1), shapes.first()) else {
            return;
        };
        let ExprKind::String(holder) = &named.kind else {
            self.error(
                named.span,
                format!("the second argument of `{name}` is the name of a container in quotes, e.g. `{name}(self, \"pack\")`"),
            );
            return;
        };
        let game = self.game;
        if let Shape::Entity(ty) = shape
            && game.container_of(ty, holder).is_none()
        {
            let containers: Vec<String> = game
                .type_chain(ty)
                .iter()
                .flat_map(|t| t.containers.iter().map(|c| format!("`{}`", c.name)))
                .collect();
            let help = if containers.is_empty() {
                format!("a {ty} has no containers")
            } else {
                format!("the containers of a {ty} are {}", containers.join(", "))
            };
            self.diags.push(
                Diagnostic::new(
                    named.span,
                    format!("`{name}` names `{holder}`, but a {ty} has no container of that name"),
                )
                .with_help(help),
            );
        }
    }

    /// The shape of a call about abilities, uses and encounters, `None` for any other function.
    fn ability_call(&mut self, builtin: Builtin, args: &[Expr], shapes: &[Shape]) -> Option<Shape> {
        let name = builtin.name();
        Some(match builtin {
            Builtin::HasAbility | Builtin::IsReady => {
                if let (Some(d), Some(shape)) = (args.get(1), shapes.get(1))
                    && !matches!(
                        shape,
                        Shape::Definition(_) | Shape::Listed(_) | Shape::Unknown | Shape::AnyOf(_)
                    )
                {
                    self.error(
                        d.span,
                        format!(
                            "the second argument of `{name}` is an ability's definition, e.g. `definition.second_wind`, but this is {}",
                            shape.describe()
                        ),
                    );
                }
                Shape::Value(Kind::Bool)
            }
            // The game's definitions of a type, in order of key (see
            // Expressions in docs/dsl/expressions.md)
            Builtin::Definitions => {
                let game = self.game;
                match args.first().map(|a| (a, a.path())) {
                    Some((_, Some(("entity_type", rest))))
                        if rest.len() == 1 && game.entity_type(rest[0]).is_some() =>
                    {
                        Shape::Definitions(Some(rest[0].to_string()))
                    }
                    Some((a, _)) => {
                        self.error(
                            a.span,
                            format!("the argument of `{name}` must be an entity type of the game, e.g. `entity_type.cantrip`"),
                        );
                        Shape::Definitions(None)
                    }
                    None => Shape::Definitions(None),
                }
            }
            // The abilities an entity has, in the order gained (see
            // Abilities in docs/dsl/abilities.md).
            Builtin::Abilities | Builtin::ReadyAbilities => {
                let game = self.game;
                let named = |a: &Expr| match a.path() {
                    Some(("entity_type", rest)) if rest.len() == 1 => game
                        .entity_type(rest[0])
                        .filter(|t| game.ability_of(&t.name).is_some())
                        .map(|t| t.name.as_str()),
                    _ => None,
                };
                let kind = match args.get(1) {
                    None => None,
                    Some(a) if named(a).is_some() => named(a),
                    Some(a) => {
                        self.error(
                            a.span,
                            format!("the second argument of `{name}` must be an Ability Kind, e.g. `entity_type.spell`"),
                        );
                        None
                    }
                };
                super::abilities::abilities_shape(kind)
            }
            Builtin::UsesLeft => Shape::Value(Kind::Number),
            // Whether an entity has a slot in an Encounter which is running
            // (see Expressions in docs/dsl/expressions.md).
            Builtin::InEncounter | Builtin::HasTurn => Shape::Value(Kind::Bool),
            Builtin::Holder | Builtin::AbilitySource => Shape::Unknown,
            // The uses an entity sustains, in the order they started (see
            // Sustaining in docs/dsl/statuses.md).
            Builtin::Sustaining => {
                if let Some(o) = args.get(1)
                    && !matches!(o.path(), Some(("sustain", rest)) if rest.len() == 1)
                {
                    self.error(
                        o.span,
                        "the second argument of `sustaining` must be a sustain, e.g. `sustain.concentration`",
                    );
                }
                Shape::Value(Kind::List)
            }
            Builtin::Contents => Shape::Unknown,
            // What a container holds, by size, and how much it may (see
            // Sizes in docs/dsl/containers.md)
            Builtin::Used | Builtin::CapacityOf | Builtin::Over => {
                self.check_container_named(builtin, args, shapes);
                Shape::Value(if builtin == Builtin::Over {
                    Kind::Bool
                } else {
                    Kind::Number
                })
            }
            Builtin::Commanding => Shape::Value(Kind::List),
            _ => return None,
        })
    }

    /// The shape of a call about places and areas on a map, `None` for any other function.
    fn place_call(
        &mut self,
        builtin: Builtin,
        args: &[Expr],
        shapes: &[Shape],
        scope: &Scope,
    ) -> Option<Shape> {
        let name = builtin.name();
        Some(match builtin {
            Builtin::Point => {
                for (a, shape) in args.iter().zip(shapes) {
                    self.check_number(a, shape, "`point`");
                }
                Shape::Value(Kind::Point)
            }
            Builtin::Circle | Builtin::Ring | Builtin::Square | Builtin::Line | Builtin::Cone => {
                // Each starts at a place. `line` and `cone` go on to another,
                // and a `square` may say last where it starts.
                let places: &[usize] = match builtin {
                    Builtin::Circle | Builtin::Ring => &[0],
                    Builtin::Square => &[0, 2],
                    _ => &[0, 1],
                };
                for (i, (a, shape)) in args.iter().zip(shapes).enumerate() {
                    if places.contains(&i) {
                        self.check_place(a, shape, name);
                    } else {
                        self.check_number(a, shape, &format!("`{name}`"));
                    }
                }
                Shape::Value(Kind::Area)
            }
            Builtin::Perceives => {
                if let Some(sense) = args.get(2) {
                    self.can_see_sense(sense, shapes.get(2));
                }
                Shape::Value(Kind::Bool)
            }
            Builtin::LightAt => {
                for (a, shape) in args.iter().zip(shapes) {
                    self.check_place(a, shape, name);
                }
                Shape::Value(Kind::Number)
            }
            Builtin::Distance
            | Builtin::Adjacent
            | Builtin::Direction
            | Builtin::LineClear
            | Builtin::CanSee => {
                for (a, shape) in args.iter().zip(shapes).take(2) {
                    self.check_place(a, shape, name);
                }
                if let Some(sense) = args.get(2) {
                    self.can_see_sense(sense, shapes.get(2));
                }
                match builtin {
                    Builtin::Distance | Builtin::Direction => Shape::Value(Kind::Number),
                    _ => Shape::Value(Kind::Bool),
                }
            }
            // `distance` held to a limit, false off one map (see Maps in docs/dsl/maps.md)
            Builtin::InRange => {
                for (a, shape) in args.iter().zip(shapes).take(2) {
                    self.check_place(a, shape, name);
                }
                if let (Some(limit), Some(shape)) = (args.get(2), shapes.get(2)) {
                    self.check_number(limit, shape, "the most `in_range` allows");
                    self.warn_if_empty(limit, scope, "a comparison");
                }
                Shape::Value(Kind::Bool)
            }
            Builtin::TerrainAt | Builtin::RegionsAt => {
                for (a, shape) in args.iter().zip(shapes) {
                    self.check_place(a, shape, name);
                }
                Shape::Value(Kind::List)
            }
            // The areas beside a barrier's line (see Zones in docs/dsl/maps.md).
            Builtin::Along => {
                if let (Some(a), Some(shape)) = (args.first(), shapes.first())
                    && !matches!(shape, Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown)
                {
                    self.error(
                        a.span,
                        format!("`along` needs a barrier, but this is {}", shape.describe()),
                    );
                }
                if let (Some(a), Some(shape)) = (args.get(1), shapes.get(1)) {
                    self.check_number(a, shape, "`along`");
                }
                Shape::Value(Kind::List)
            }
            // The corners of a wall round a circle (see Walls in docs/dsl/maps.md).
            Builtin::RingLine => {
                if let (Some(a), Some(shape)) = (args.first(), shapes.first()) {
                    self.check_place(a, shape, name);
                }
                if let (Some(a), Some(shape)) = (args.get(1), shapes.get(1)) {
                    self.check_number(a, shape, "`ring_line`");
                }
                Shape::Value(Kind::List)
            }
            Builtin::Route | Builtin::AwayFrom | Builtin::Towards | Builtin::RouteAway => {
                Shape::Value(Kind::List)
            }
            _ => return None,
        })
    }

    /// The shape of a call on numbers, text and lists, `None` for any other function.
    fn value_call(
        &mut self,
        span: Option<Span>,
        builtin: Builtin,
        args: &[Expr],
        shapes: &[Shape],
        scope: &Scope,
    ) -> Option<Shape> {
        let name = builtin.name();
        Some(match builtin {
            Builtin::Base if args.first().is_some_and(|a| a.path().is_none()) => {
                self.error(
                    span,
                    "`base` needs an attribute, e.g. `base(self.<ATTRIBUTE>)`",
                );
                Shape::Unknown
            }
            Builtin::IsA => {
                if let Some(t) = args.get(1)
                    && !matches!(t.path(), Some(("entity_type" | "definition", rest)) if rest.len() == 1)
                {
                    self.error(t.span, "the second argument of `is_a` must be an entity type, e.g. `entity_type.creature`, or a definition, e.g. `definition.medic`");
                }
                Shape::Value(Kind::Bool)
            }
            // The shorter forms of MVP 36 (see Smaller functions there)
            Builtin::Clamp => {
                for (a, s) in args.iter().zip(shapes) {
                    self.check_number(a, s, "`clamp`");
                }
                Shape::Value(Kind::Number)
            }
            Builtin::First => match shapes.first() {
                Some(Shape::Entities(t)) => Shape::Entity(t.clone()),
                Some(Shape::Instances) => Shape::Instance(None),
                Some(Shape::Records(fields)) => Shape::Fields(fields.clone()),
                _ => Shape::Unknown,
            },
            Builtin::Dice => {
                for (a, s) in args.iter().zip(shapes) {
                    self.check_number(a, s, "`dice`");
                }
                // Written out, they must be dice notation allows
                if let [count, sides] = args
                    && let (ExprKind::Number(c), ExprKind::Number(s)) = (&count.kind, &sides.kind)
                    && let Err(why) = crate::dice::Addition::parse(&format!("{c}d{s}"))
                {
                    self.error(span, format!("`dice({c}, {s})` is not dice: {why}"));
                }
                Shape::Value(Kind::Text)
            }
            // The row of a table whose range holds a number (see Tables in docs/dsl/tables.md).
            Builtin::Lookup => {
                let Some(table) = args.first().and_then(|a| table_name(a, scope)) else {
                    self.error(
                        args.first().and_then(|a| a.span).or(span),
                        "the first argument of `lookup` is a table, e.g. `lookup(table.damage, self.STR)`",
                    );
                    return Some(Shape::Unknown);
                };
                if let Some(n) = shapes.get(1) {
                    self.check_number(&args[1], n, "the second argument of `lookup`");
                }
                let game = self.game;
                let Some(t) = game.table(table) else {
                    self.table(args[0].span, table);
                    return Some(Shape::Unknown);
                };
                if !t.ranged {
                    self.diags.push(
                        Diagnostic::new(span, format!("table `{table}` is not keyed by ranges, so it is looked up by its key"))
                            .with_help(format!("write `table.{table}[<key>]`")),
                    );
                }
                row_shape(t)
            }
            Builtin::Underlying => shapes.first().cloned().unwrap_or(Shape::Unknown),
            Builtin::Length
            | Builtin::Count
            | Builtin::Min
            | Builtin::Max
            | Builtin::Sum
            | Builtin::SessionsPlayed => Shape::Value(Kind::Number),
            // The key of the ending the last chapter reached, or `null`
            // (see Endings in docs/dsl/scenarios.md)
            Builtin::PreviousEnding | Builtin::TimeText => Shape::Value(Kind::Text),
            // The label and the worth of the Encounter which ended last, as
            // prepared encounters began it, or `null` (see Commands in
            // DSL.md)
            Builtin::LastEncounterLabel => Shape::Value(Kind::Text),
            Builtin::LastEncounterWorth => {
                if self
                    .game
                    .system
                    .turns
                    .as_ref()
                    .is_none_or(|t| t.worth.is_none())
                {
                    self.error(
                        span,
                        "`last_encounter_worth` is what the fight which ended was worth, but the game system's `turns` has no `worth` to say what a creature is worth, so it is always `null`; add a `worth` block there (see What a creature is worth in DSL.md), or read `last_encounter_label()` instead".to_string(),
                    );
                }
                Shape::Value(Kind::Number)
            }
            // The whole numbers from the first up to, not including, the
            // second (see Abilities in docs/dsl/abilities.md)
            Builtin::Range => {
                for (a, shape) in args.iter().zip(shapes) {
                    self.check_number(a, shape, "`range`");
                }
                Shape::Value(Kind::List)
            }
            Builtin::Floor | Builtin::Ceil | Builtin::Round => {
                if let Some(shape) = shapes.first() {
                    self.check_number(&args[0], shape, &format!("`{name}`"));
                }
                Shape::Value(Kind::Number)
            }
            Builtin::Contains => Shape::Value(Kind::Bool),
            // A list, then the text between its items (see Expressions in
            // DSL.md): written the other way round, it fails only in play
            Builtin::Join => {
                if let (Some(a), Some(shape)) = (args.first(), shapes.first())
                    && !matches!(
                        shape,
                        Shape::Value(Kind::List)
                            | Shape::Entities(_)
                            | Shape::Records(_)
                            | Shape::Instances
                            | Shape::Unknown
                    )
                {
                    self.diags.push(
                        Diagnostic::new(
                            a.span,
                            format!(
                                "the first argument of `join` is a list, but this is {}",
                                shape.describe()
                            ),
                        )
                        .with_help("the list comes first, then what goes between, e.g. `join(self.TRAITS, \", \")`"),
                    );
                }
                if let (Some(a), Some(shape)) = (args.get(1), shapes.get(1)) {
                    self.text(a, shape, "the separator of `join`");
                }
                Shape::Value(Kind::Text)
            }
            // Only directly in a template (see `parts`), where a message reads it
            Builtin::ForGm => {
                self.diags.push(
                    Diagnostic::new(
                        span,
                        "`for_gm` is written directly in a message, so only the GM reads it",
                    )
                    .with_help("write it alone between `${` and `}`, e.g. `message = \"It opens. ${for_gm(\"The GM decides what is inside.\")}\"`"),
                );
                Shape::Value(Kind::Text)
            }
            Builtin::Lower | Builtin::Upper => {
                if let Some(shape) = shapes.first() {
                    self.text(&args[0], shape, &format!("`{name}`"));
                }
                Shape::Value(Kind::Text)
            }
            // A number written as text, or nothing (see Functions in docs/dsl/procedures.md)
            Builtin::ToNumber => {
                if let Some(shape) = shapes.first() {
                    self.text(&args[0], shape, "`to_number`");
                }
                Shape::Value(Kind::Number)
            }
            // A declared roll tag from its name as text, e.g. a damage type
            // in a table (see A roll's parts in docs/dsl/rolls.md). Text written in the call is checked
            // here; text worked out in play, as it is read.
            Builtin::RollTagNamed => {
                if let Some(shape) = shapes.first() {
                    self.text(&args[0], shape, "`roll_tag_named`");
                }
                if let Some(Expr {
                    kind: ExprKind::String(text),
                    span,
                }) = args.first()
                    && !self.game.roll_tags.iter().any(|t| &t.name == text)
                {
                    self.error(*span, format!("there is no roll tag called `{text}`"));
                }
                Shape::Block(BlockKind::RollTag)
            }
            Builtin::Default | Builtin::Try => match (shapes.first(), shapes.get(1)) {
                (Some(a), Some(b)) if a == b => a.clone(),
                (Some(a @ Shape::Entity(_)), _) => a.clone(),
                _ => Shape::Unknown,
            },
            Builtin::Inside => {
                if let Some(by) = args.get(2) {
                    self.inside_blocked_by(by, shapes.get(2));
                }
                Shape::Value(Kind::Bool)
            }
            Builtin::Any | Builtin::All => Shape::Value(Kind::Bool),
            Builtin::Compact
            | Builtin::Concat
            | Builtin::Slice
            | Builtin::Insert
            | Builtin::Union
            | Builtin::Without => match shapes.first() {
                Some(Shape::Entities(t)) => Shape::Entities(t.clone()),
                Some(Shape::Instances) => Shape::Instances,
                _ => Shape::Unknown,
            },
            _ => return None,
        })
    }

    /// A call to a function written in the DSL. Its shape comes from its
    /// `value`, checked with the shapes of the arguments, so a call in a
    /// Derived Attribute depends on what the function reads.
    pub(super) fn user_call(
        &mut self,
        span: Option<Span>,
        f: &FunctionDef,
        args: &[Expr],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        let required = f.params.iter().filter(|p| p.default.is_none()).count();
        if args.len() < required || args.len() > f.params.len() {
            let names: Vec<&str> = f.params.iter().map(|p| p.name.as_str()).collect();
            let count = if required == f.params.len() {
                format!("{required}")
            } else {
                format!("{required} to {}", f.params.len())
            };
            self.diags.push(
                Diagnostic::new(
                    span,
                    format!(
                        "`{}` takes {count} argument{}",
                        f.name,
                        if f.params.len() == 1 { "" } else { "s" }
                    ),
                )
                .with_help(format!(
                    "its parameters are, in order: {}",
                    names.join(", ")
                )),
            );
        }
        let mut params = BTreeMap::new();
        for (i, p) in f.params.iter().enumerate() {
            let declared = match &p.ty {
                Some(ParamType::Value(ty) | ParamType::Attribute(ty)) => Some(ty),
                None => None,
            };
            let shape = match args.get(i) {
                Some(a) => {
                    let shape = self.expr_for(a, scope, derived);
                    match declared {
                        // Said once, here; the body has what it declared.
                        Some(ty) if !fits_parameter(self.game, &shape, ty) => {
                            self.error(
                                a.span,
                                format!(
                                    "parameter `{}` of `{}` is {}, but this is {}",
                                    p.name,
                                    f.name,
                                    ty.describe(),
                                    shape.describe()
                                ),
                            );
                            type_shape(ty)
                        }
                        _ => shape,
                    }
                }
                None => declared.map_or(Shape::Unknown, type_shape),
            };
            params.insert(p.name.clone(), shape);
        }
        for a in args.iter().skip(f.params.len()) {
            self.expr_for(a, scope, derived);
        }
        if self.recursive.contains(&f.name) || self.expanding.contains(&f.name) {
            return Shape::Unknown;
        }
        // The same body, with the same arguments' shapes, gives the same
        // shape and the same diagnostics, which were kept when it was first
        // checked, so a chain of functions each calling the one before twice
        // is not checked at every call. Where a roll's results are being
        // told apart, what the body is checked for differs, so it is.
        let cacheable =
            self.after_rolls.is_empty() && self.results_after.is_empty() && !self.settled;
        let key = (
            f.name.clone(),
            Shape::Fields(params.clone()),
            derived.cloned(),
        );
        if cacheable && let Some((_, shape, found)) = self.expanded.iter().find(|(k, ..)| k == &key)
        {
            // Said again where this may be a check whose diagnostics are
            // dropped, and kept only if new
            let (shape, found) = (shape.clone(), found.clone());
            let mark = self.diags.len();
            self.diags.extend(found);
            self.keep_new_diagnostics(mark);
            return shape;
        }
        let mut inner = Scope::new();
        inner.insert("param".into(), Shape::Fields(params));
        self.expanding.push(f.name.clone());
        let mark = self.diags.len();
        // What is known where it is called is of other names
        let known = std::mem::take(&mut self.not_null);
        let shape = self.expr_for(&f.value, &inner, derived);
        self.not_null = known;
        let found = if cacheable {
            self.diags[mark..].to_vec()
        } else {
            Vec::new()
        };
        self.keep_new_diagnostics(mark);
        self.expanding.pop();
        if cacheable {
            self.expanded.push((key, shape.clone(), found));
        }
        shape
    }

    /// `switch(value, { case = result, ... }, fallback)`: its cases are
    /// written, each a name or text; with no fallback, `value` must be an
    /// enum with a case for each of its values. It gives what its results
    /// share (see `switch` and `threshold` in MVP36.md).
    fn switch(
        &mut self,
        span: Option<Span>,
        args: &[Expr],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        self.expr_for(&args[0], scope, derived);
        let values = self.enum_values(&args[0], scope);
        let ExprKind::Object(cases) = &args[1].kind else {
            self.diags.push(
                Diagnostic::new(
                    args[1].span,
                    "`switch`'s cases are written as an object, each case a name or text",
                )
                .with_help(
                    "e.g. `switch(param.ability, { STR = self.STR_MOD, DEX = self.DEX_MOD }, 0)`",
                ),
            );
            return Shape::Unknown;
        };
        let mut results = Vec::new();
        for (i, (case, result)) in cases.iter().enumerate() {
            if cases[..i].iter().any(|(c, _)| c == case) {
                self.error(result.span, format!("`switch` has two cases for `{case}`"));
            }
            if let Some(values) = &values
                && !values.contains(case)
            {
                self.diags.push(
                    Diagnostic::new(
                        result.span,
                        format!("`{case}` is not one of the values `switch` is given"),
                    )
                    .with_help(format!("it is one of {}", values.join(", "))),
                );
            }
            results.push(self.expr_for(result, scope, derived));
        }
        match (args.get(2), &values) {
            (Some(fallback), _) => results.push(self.expr_for(fallback, scope, derived)),
            (None, Some(values)) => {
                let missing: Vec<&str> = values
                    .iter()
                    .filter(|v| !cases.iter().any(|(c, _)| c == *v))
                    .map(String::as_str)
                    .collect();
                if !missing.is_empty() {
                    self.diags.push(
                        Diagnostic::new(
                            span,
                            format!("`switch` has no case for {}", missing.join(", ")),
                        )
                        .with_help("give a case for each, or a third argument for any other"),
                    );
                }
            }
            (None, None) => {
                self.diags.push(
                    Diagnostic::new(span, "`switch` needs a third argument, for a value no case is for")
                        .with_help("only a value of an enum, with a case for each of its values, can leave it out"),
                );
            }
        }
        shared(results)
    }

    /// `sort_by`, `min_by` and `max_by`: a list, and a key read for each
    /// item as `each`, a number or text, as a selector's `order_by`.
    fn ordered_by(
        &mut self,
        builtin: Builtin,
        args: &[Expr],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        let list = self.expr_for(&args[0], scope, derived);
        let item = item_of(&list);
        let mut inner = scope.clone();
        inner.insert("each".into(), item.clone());
        let key = self.expr_for(&args[1], &inner, derived);
        if !matches!(
            key,
            Shape::Value(Kind::Number | Kind::Text) | Shape::Unknown | Shape::AnyOf(_)
        ) {
            self.error(
                args[1].span,
                format!(
                    "`{}` orders by a number or text, and this is {}",
                    builtin.name(),
                    key.describe()
                ),
            );
        }
        if builtin == Builtin::SortBy {
            list
        } else {
            item
        }
    }

    /// `any`, `all`, `count` and `filter` with a condition: a list, and a
    /// condition read for each item as `each`.
    fn each_condition(
        &mut self,
        builtin: Builtin,
        args: &[Expr],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        let list = self.expr_for(&args[0], scope, derived);
        let item = match &list {
            Shape::Definitions(Some(t)) => Shape::Listed(t.clone()),
            _ => item_of(&list),
        };
        let mut inner = scope.clone();
        inner.insert("each".into(), item);
        let cond = self.expr_for(&args[1], &inner, derived);
        self.check_bool(
            &args[1],
            &cond,
            &format!("what `{}` reads for each item", builtin.name()),
        );
        match builtin {
            // What the condition proves of each item is proved of those it
            // keeps, as `[for i in list : i if is_a(i, entity_type.x)]` does
            Builtin::Filter => match narrowed(&inner, Some(&args[1])).get("each") {
                Some(Shape::Entity(t)) => Shape::Entities(t.clone()),
                Some(Shape::Instance(_)) => Shape::Instances,
                _ if matches!(list, Shape::Value(Kind::List) | Shape::Definitions(_)) => list,
                _ => Shape::Unknown,
            },
            Builtin::Count => Shape::Value(Kind::Number),
            _ => Shape::Value(Kind::Bool),
        }
    }

    /// `flatten`: a list of lists. An item the checker can see is not a list
    /// is refused here, where the list is written out; one it cannot see is
    /// refused in play.
    fn flatten(
        &mut self,
        args: &[Expr],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        let list = self.expr_for(&args[0], scope, derived);
        match &list {
            Shape::Value(Kind::List)
            | Shape::Entities(_)
            | Shape::Instances
            | Shape::Records(_) => {}
            Shape::Unknown | Shape::AnyOf(_) => {}
            other => self.error(
                args[0].span,
                format!(
                    "`flatten` takes a list of lists, but this is {}",
                    other.describe()
                ),
            ),
        }
        if let ExprKind::Array(items) = &args[0].kind {
            for item in items {
                // Read again for its shape alone: its mistakes are reported
                let (diags, warnings) = (self.diags.len(), self.warnings.len());
                let shape = self.expr_for(item, scope, derived);
                self.diags.truncate(diags);
                self.warnings.truncate(warnings);
                if matches!(
                    shape,
                    Shape::Value(Kind::Number | Kind::Text | Kind::Bool | Kind::Point)
                        | Shape::Entity(_)
                        | Shape::Instance(_)
                ) {
                    self.error(
                        item.span,
                        format!(
                            "`flatten` takes a list of lists, and this item is {}",
                            shape.describe()
                        ),
                    );
                }
            }
        }
        Shape::Unknown
    }

    /// `threshold(value, below, [from, result], ...)`: a number, and steps
    /// written in order, each starting at a number.
    fn threshold(
        &mut self,
        args: &[Expr],
        scope: &Scope,
        derived: Option<&(String, String)>,
    ) -> Shape {
        let value = self.expr_for(&args[0], scope, derived);
        self.check_number(&args[0], &value, "the first argument of `threshold`");
        let mut results = vec![self.expr_for(&args[1], scope, derived)];
        let mut last: Option<crate::decimal::Decimal> = None;
        for step in &args[2..] {
            let ExprKind::Array(pair) = &step.kind else {
                self.error(
                    step.span,
                    "each step of `threshold` is `[from, result]`, e.g. `[5, 2]`",
                );
                continue;
            };
            let [from, result] = pair.as_slice() else {
                self.error(
                    step.span,
                    "each step of `threshold` is `[from, result]`, e.g. `[5, 2]`",
                );
                continue;
            };
            let shape = self.expr_for(from, scope, derived);
            self.check_number(from, &shape, "a step of `threshold`");
            if let ExprKind::Number(n) = &from.kind {
                if last.is_some_and(|l| *n <= l) {
                    self.diags.push(
                        Diagnostic::new(
                            from.span,
                            "the steps of `threshold` go up, each starting above the one before",
                        )
                        .with_help("write them in order, lowest first"),
                    );
                }
                last = Some(*n);
            }
            results.push(self.expr_for(result, scope, derived));
        }
        shared(results)
    }

    /// The values of an enum attribute `e` reads, if it reads one.
    fn enum_values(&mut self, e: &Expr, scope: &Scope) -> Option<Vec<String>> {
        let ExprKind::GetAttr(inner, attr) = &e.kind else {
            return None;
        };
        let (diags, warnings) = (self.diags.len(), self.warnings.len());
        let owner = self.expr(inner, scope);
        self.diags.truncate(diags);
        self.warnings.truncate(warnings);
        let Shape::Entity(t) = owner else {
            return None;
        };
        match &self.game.attribute(&t, attr)?.ty {
            crate::model::AttrType::Enum(values) => Some(values.clone()),
            _ => None,
        }
    }

    /// A point, or an entity standing for where it is.
    fn check_place(&mut self, e: &Expr, shape: &Shape, function: &str) {
        let right = matches!(
            shape,
            Shape::Value(Kind::Point) | Shape::Entity(_) | Shape::AnyOf(_) | Shape::Unknown
        );
        if !right {
            self.error(
                e.span,
                format!(
                    "`{function}` needs a point or an entity, but this is {}",
                    shape.describe()
                ),
            );
        }
    }

    /// What `inside` is told may cut a place off, as an area's `blocked_by`.
    fn inside_blocked_by(&mut self, by: &Expr, shape: Option<&Shape>) {
        let asks = "what blocks an area, the third of `inside`,";
        match &by.kind {
            ExprKind::String(name) => self.stopper(by.span, name, asks),
            ExprKind::Array(items) => {
                for item in items {
                    if let ExprKind::String(name) = &item.kind {
                        self.stopper(item.span, name, asks);
                    }
                }
            }
            _ if shape.is_some_and(|s| {
                !matches!(s, Shape::Value(Kind::List))
                    && !fits(self.game, s, &crate::model::AttrType::String)
            }) =>
            {
                self.error(
                    by.span,
                    "this needs \"move\" or a sense, as text, or a list of them",
                );
            }
            _ => {}
        }
    }

    /// The sense `can_see` is asked about, if it says, which is text.
    fn can_see_sense(&mut self, sense: &Expr, shape: Option<&Shape>) {
        if let ExprKind::String(name) = &sense.kind {
            self.check_sense(sense.span, name);
        } else if shape.is_some_and(|s| !fits(self.game, s, &crate::model::AttrType::String)) {
            self.error(sense.span, "this needs the name of a sense, as text");
        }
    }
}

/// The shape several results share, or `Unknown` if they differ.
fn shared(results: Vec<Shape>) -> Shape {
    let mut it = results.into_iter();
    let Some(first) = it.next() else {
        return Shape::Unknown;
    };
    if it.all(|s| s == first) {
        first
    } else {
        Shape::Unknown
    }
}

/// What each item of a list is, where the list says.
fn item_of(list: &Shape) -> Shape {
    match list {
        Shape::Entities(t) => Shape::Entity(t.clone()),
        Shape::Instances => Shape::Instance(None),
        Shape::Records(fields) => Shape::Fields(fields.clone()),
        _ => Shape::Unknown,
    }
}
