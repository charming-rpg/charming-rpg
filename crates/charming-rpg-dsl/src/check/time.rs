//! Time and turns: where a game system with no `time` block may use it, and the `time` and `turns` blocks.

use super::Checker;
use super::shapes::{Kind, Scope, Shape, scope_with_self};
use crate::diag::{Diagnostic, Span, closest};
use crate::model::{AttrType, PartyDef, WorthDef};

impl<'g> Checker<'g> {
    /// Reports a use of time in a game system without a `time` block.
    pub(super) fn needs_time(&mut self, span: Option<Span>, what: &str) {
        if self.game.system.time.is_none() {
            self.diags.push(
                Diagnostic::new(
                    span,
                    format!("{what} needs Game Time, but this game system has no `time` block"),
                )
                .with_help("add a `time` block to the system block, e.g. `time { unit = \"round\"  event = <event> }` (see Time in docs/engine/time.md)"),
            );
        }
    }

    /// `time.<name>`: only `time.now`, the Game Time, which a function cannot
    /// read, as it uses only its parameters.
    pub(super) fn time_reference(
        &mut self,
        span: Option<Span>,
        name: &str,
        scope: &Scope,
    ) -> Shape {
        if scope.len() == 1 && scope.contains_key("param") {
            self.diags.push(
                Diagnostic::new(span, "a function cannot read `time.now`").with_help(
                    "a function can only use its parameters; pass `time.now` in as an argument",
                ),
            );
        } else if name != "now" {
            self.diags.push(
                Diagnostic::new(span, format!("unknown `time.{name}`"))
                    .with_help("the Game Time is `time.now`"),
            );
        } else {
            self.needs_time(span, "`time.now`");
        }
        Shape::Value(Kind::Number)
    }

    /// The system's `time` block: its event is emitted by the engine, with
    /// no target, so it can have no parameters.
    pub(super) fn check_turns(&mut self) {
        let Some(turns) = &self.game.system.turns else {
            return;
        };
        let scope = scope_with_self(Shape::Entity(turns.from.clone()));
        for e in turns
            .fills
            .iter()
            .chain(&turns.acts)
            .chain(&turns.joins)
            .chain(&turns.group)
        {
            self.expr(e, &scope);
        }
        if let Some(name) = &turns.difficulty {
            match self.game.function(name) {
                Some(f) if f.params.len() == 1 => {}
                Some(f) => self.error(
                    f.span,
                    format!("function `{name}` is the turns' `difficulty`, so it takes one parameter, the participants, but it takes {}", f.params.len()),
                ),
                None => {
                    let mut d = Diagnostic::new(turns.span, format!("`difficulty` names function `{name}`, which there is not"));
                    if let Some(c) = closest(name, self.game.functions.iter().map(|f| f.name.as_str())) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                }
            }
        }
        if let Some(party) = &turns.party {
            self.check_party(party, &turns.from);
        }
        if let Some(worth) = &turns.worth {
            self.check_worth(worth, &turns.from);
        }
        // The Initiative roll is a roll as any other, so its dice read
        // `this.flags`, and advantage on Initiative counts (see Reactions for creatures nobody plays in docs/engine/turns.md)
        let roll_shape = self.roll(&turns.roll, &scope);
        // Those whom the roll's `when` leaves out take part without rolling,
        // and nothing but `rank` can say where they go
        if let Some(when) = &turns.roll.when
            && turns.rank.is_none()
        {
            self.error(
                when.span,
                format!(
                    "the turns' roll `{}` has a `when`, so some take part without rolling, but the `turns` block has no `rank` to say where they go; add one, e.g. `rank = [this.made, this.total]`, which puts those who rolled first",
                    turns.roll.name
                ),
            );
        }
        // The order is worked out from the roll, which is `this`
        let mut ranked = scope.clone();
        ranked.insert("this".into(), roll_shape);
        for e in turns.rank.iter().chain(&turns.rank_says) {
            self.expr(e, &ranked);
        }
        if let Some(name) = &turns.event
            && let Some(ev) = self.game.event(name)
            && let Some(p) = ev.params.first()
        {
            self.diags.push(Diagnostic::new(
                p.span,
                format!("event `{name}` is the turn event, so it cannot have parameters"),
            ));
        }
    }

    pub(super) fn check_time(&mut self) {
        let Some(time) = &self.game.system.time else {
            return;
        };
        if let Some(ev) = self.game.event(&time.event)
            && let Some(p) = ev.params.first()
        {
            self.diags.push(
                Diagnostic::new(
                    p.span,
                    format!("event `{}` is the time event, so it cannot have parameters", ev.name),
                )
                .with_help("the engine emits it each time one unit of time passes; rules can read `time.now`"),
            );
        }
        if time.unit.is_empty() {
            self.error(
                time.span,
                "`unit` must name the unit of time, e.g. \"round\"",
            );
        }
    }

    /// The `party` block: made from a definition of the type which takes
    /// part, each of `vary` a stored number attribute of it.
    fn check_party(&mut self, party: &PartyDef, from: &str) {
        let Some(def) = self.game.definition(&party.definition) else {
            return;
        };
        let kind = def.entity_type.clone();
        if !self.game.is_a(&kind, from) {
            self.error(
                party.span,
                format!(
                    "`party` is made from definition `{}`, of type `{kind}`, but it stands in for those who take part in turns, of type `{from}`",
                    party.definition
                ),
            );
            return;
        }
        for name in &party.vary {
            match self.game.attribute(&kind, name) {
                Some(a) if a.ty == AttrType::Number => {}
                Some(a) => self.error(
                    party.span,
                    format!(
                        "`vary` names `{name}`, which is {}, but only a number can vary",
                        a.ty.describe()
                    ),
                ),
                None => self.error(
                    party.span,
                    format!(
                        "`vary` names `{name}`, which is not a stored attribute of type `{kind}`"
                    ),
                ),
            }
        }
    }

    /// The `worth` block: `value` a stored number attribute, and `rating` a
    /// stored attribute, of the type which takes part or of one which
    /// extends it, as a monster's XP is not every creature's; `budget` a
    /// function of one parameter, the party.
    fn check_worth(&mut self, worth: &WorthDef, from: &str) {
        let found = |name: &str| {
            self.game
                .entity_types
                .iter()
                .filter(|t| self.game.is_a(&t.name, from))
                .find_map(|t| self.game.attribute(&t.name, name))
        };
        match found(&worth.value) {
            Some(a) if a.ty == AttrType::Number => {}
            Some(a) => self.error(
                worth.span,
                format!(
                    "`value` names `{}`, which is {}, but what each is worth is a number",
                    worth.value,
                    a.ty.describe()
                ),
            ),
            None => self.error(
                worth.span,
                format!(
                    "`value` names `{}`, which is not a stored attribute of type `{from}`, nor of one which extends it",
                    worth.value
                ),
            ),
        }
        if let Some(rating) = &worth.rating
            && found(rating).is_none()
        {
            self.error(
                worth.span,
                format!(
                    "`rating` names `{rating}`, which is not a stored attribute of type `{from}`, nor of one which extends it"
                ),
            );
        }
        if let Some(name) = &worth.budget {
            match self.game.function(name) {
                Some(f) if f.params.len() == 1 => {}
                Some(f) => self.error(
                    f.span,
                    format!("function `{name}` is the `worth` block's `budget`, so it takes one parameter, the party, but it takes {}", f.params.len()),
                ),
                None => {
                    let mut d = Diagnostic::new(worth.span, format!("`budget` names function `{name}`, which there is not"));
                    if let Some(c) = closest(name, self.game.functions.iter().map(|f| f.name.as_str())) {
                        d = d.with_help(format!("did you mean `{c}`?"));
                    }
                    self.diags.push(d);
                }
            }
        }
    }
}
