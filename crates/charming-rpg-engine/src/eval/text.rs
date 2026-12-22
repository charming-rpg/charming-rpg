//! Names, values and templates as text.

use charming_rpg_dsl::expr::{Expr, ExprKind, TemplatePart};
use charming_rpg_dsl::model::BlockKind;

use crate::timeline::{Message, Segment};
use crate::world::{EntityId, Value};

use super::{ERROR_TEXT, Eval, EvalError, Result, Scope, gone, merge_text};

impl<'a> Eval<'a> {
    /// The entity's name, from its template.
    pub fn name(&self, id: EntityId) -> Result<String> {
        if self.asking_after(id) {
            return Ok("Something".to_string());
        }
        let entity = self
            .world
            .entity(id)
            .ok_or_else(|| EvalError::new(None, gone(id, "name")))?;
        if let Some(v) = self.status_value(None, id, "name")? {
            return Ok(self.value_text(&v));
        }
        let name = match &entity.name {
            Some(e) => self.deeper(e.span, || self.text(e, &Scope::of_self(Some(id))))?,
            None => entity.key.clone().unwrap_or_else(|| format!("#{}", id.0)),
        };
        // Told apart from those of its name made before it (see Names told
        // apart in docs/engine/worlds.md)
        Ok(match entity.number {
            Some(n) => format!("{name} {n}"),
            None => name,
        })
    }

    pub fn description(&self, id: EntityId) -> Result<String> {
        let entity = self
            .world
            .entity(id)
            .ok_or_else(|| EvalError::new(None, gone(id, "description")))?;
        if let Some(v) = self.status_value(None, id, "description")? {
            return Ok(self.value_text(&v));
        }
        match &entity.description {
            Some(e) => self.prose(e, &Scope::of_self(Some(id))),
            None => Ok(String::new()),
        }
    }

    /// An attribute beneath every status.
    pub(crate) fn underlying_value(&self, id: EntityId, attr: &str) -> Result<Value> {
        self.with_ceiling(id, 0, || self.attribute(None, id, attr))
    }

    /// The name beneath every status, or `ERROR`.
    pub(crate) fn own_name(&self, id: EntityId) -> String {
        self.with_ceiling(id, 0, || self.name_or_error(id))
    }

    /// The name, or `ERROR` if it cannot be worked out.
    pub fn name_or_error(&self, id: EntityId) -> String {
        self.name(id).unwrap_or_else(|_| ERROR_TEXT.into())
    }

    /// Evaluates text, such as a label or reason, to a string.
    pub fn text(&self, e: &Expr, scope: &Scope) -> Result<String> {
        let v = self.eval(e, scope)?;
        Ok(self.value_text(&v))
    }

    /// Evaluates prose, such as a `description` or `help`. A template is worked
    /// out first, and each value it writes is text, its marks escaped, so a
    /// name with a `*` in it is no emphasis in `"**${self.name}.** ..."` (see
    /// Prose in docs/dsl/text-templates.md). What is not a template is as written.
    pub fn prose(&self, e: &Expr, scope: &Scope) -> Result<String> {
        let ExprKind::Template(parts) = &e.kind else {
            return self.text(e, scope);
        };
        let before = self.escaping.replace(true);
        let out = self.deeper(e.span, || self.template_text(parts, scope));
        self.escaping.set(before);
        out
    }

    /// Text a scenario writes to be read as it is shown, an ending's or an
    /// encounter's words, as prose or as plain text, with what went wrong in
    /// it. A part which cannot be worked out reads `ERROR` and the rest is
    /// written as it is, so the words are never blank, and what went wrong is
    /// for the GM to be told (see Where templates are allowed in DSL.md).
    pub fn shown(&self, e: &Expr, scope: &Scope, prose: bool) -> (String, Vec<EvalError>) {
        let ExprKind::Template(parts) = &e.kind else {
            return match self.text(e, scope) {
                Ok(text) => (text, Vec::new()),
                Err(error) => (ERROR_TEXT.into(), vec![error]),
            };
        };
        let before = self.escaping.replace(prose);
        let segments = self.deeper(e.span, || self.template(parts, scope, true));
        self.escaping.set(before);
        let mut out = String::new();
        for segment in segments.unwrap_or_else(|e| self.shown_as_error(e)) {
            match segment {
                Segment::Text(t) => out.push_str(&t),
                Segment::Entity(id) => out.push_str(&self.name_or_error(id)),
                Segment::Named(_, name) => out.push_str(&name),
                Segment::Gm(_) | Segment::Told(..) => {}
            }
        }
        (out, self.take_message_errors())
    }

    /// How a value is written inside text. `null` is written as `nothing` (see
    /// Null in docs/dsl/language-rules.md).
    pub fn value_text(&self, v: &Value) -> String {
        match v {
            Value::Null => "nothing".into(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => n.to_string(),
            Value::String(s) => s.clone(),
            Value::Entity(id) => self.name_or_error(*id),
            Value::List(items) => items
                .iter()
                .map(|i| self.value_text(i))
                .collect::<Vec<_>>()
                .join(", "),
            Value::Object(_) => "(values)".into(),
            Value::Point(p) => format!("({}, {})", p.x, p.y),
            Value::Area(_) => "(area)".into(),
            // A grade as its own name, e.g. `partial` (see Outcomes in docs/dsl/rolls.md).
            Value::Block {
                kind: BlockKind::Grade,
                name,
            } => name
                .split_once('.')
                .map_or(name.as_str(), |(_, g)| g)
                .to_string(),
            // As its name, e.g. `sheep` (see References to blocks in docs/dsl/language-rules.md).
            Value::Block { name, .. } => name.clone(),
        }
    }

    pub(super) fn template_text(&self, parts: &[TemplatePart], scope: &Scope) -> Result<String> {
        let mut out = String::new();
        for segment in self.template(parts, scope, false)? {
            match segment {
                Segment::Text(t) => out.push_str(&t),
                Segment::Entity(id) => out.push_str(&self.name_or_error(id)),
                Segment::Named(_, name) => out.push_str(&name),
                // A label, a reason or prose is read by everyone
                Segment::Gm(_) | Segment::Told(..) => {}
            }
        }
        Ok(out)
    }

    /// Evaluates a message template to segments, keeping entities as
    /// references (see Log messages in docs/dsl/text-templates.md). A part which cannot be worked
    /// out is shown as `ERROR`, so a message never stops a tick, and its
    /// error is kept for `take_message_errors` (see Null in docs/dsl/language-rules.md).
    pub fn message(&self, e: &Expr, scope: &Scope) -> Message {
        let segments = match &e.kind {
            ExprKind::Template(parts) => self.template(parts, scope, true),
            _ => self.eval(e, scope).map(|v| self.value_segments(&v)),
        };
        merge_text(segments.unwrap_or_else(|e| self.shown_as_error(e)))
    }

    /// As `message`, written after `before`, e.g. "Rewards: ".
    pub fn message_after(&self, before: &str, e: &Expr, scope: &Scope) -> Message {
        let mut message = vec![Segment::Text(before.into())];
        message.extend(self.message(e, scope));
        merge_text(message)
    }

    /// The errors in the messages worked out so far, in order.
    pub fn take_message_errors(&self) -> Vec<EvalError> {
        std::mem::take(&mut *self.message_errors.borrow_mut())
    }

    fn shown_as_error(&self, e: EvalError) -> Message {
        self.message_errors.borrow_mut().push(e);
        vec![Segment::Text(ERROR_TEXT.into())]
    }

    fn value_segments(&self, v: &Value) -> Message {
        match v {
            Value::Entity(id) => vec![Segment::Entity(*id)],
            other => vec![Segment::Text(self.value_text(other))],
        }
    }

    /// `x.name` of an entity in a template, as what it is the name of, so a
    /// viewer who cannot see it is not told it.
    pub(super) fn named(&self, e: &Expr, scope: &Scope) -> Result<Option<Segment>> {
        let ExprKind::GetAttr(owner, attribute) = &e.kind else {
            return Ok(None);
        };
        let in_scope = !matches!(&owner.kind, ExprKind::Var(r) if !scope.has(r));
        if attribute != "name" || !in_scope {
            return Ok(None);
        }
        let Value::Entity(id) = self.eval(owner, scope)? else {
            return Ok(None);
        };
        Ok(Some(Segment::Named(
            id,
            self.name(id).map_err(|e| e.or_at(owner.span))?,
        )))
    }

    /// A template's segments. In a message, a part which cannot be worked
    /// out is shown as `ERROR` and the rest goes on.
    pub(super) fn template(
        &self,
        parts: &[TemplatePart],
        scope: &Scope,
        message: bool,
    ) -> Result<Message> {
        let mut out = Vec::new();
        for part in parts {
            let segments = self.template_part(part, scope, message);
            match segments {
                Ok(segments) => out.extend(segments),
                Err(e) if message => out.extend(self.shown_as_error(e)),
                Err(e) => return Err(e),
            }
        }
        for segment in &out {
            if let Segment::Text(t) = segment {
                crate::budget::charge_text(t).map_err(|m| EvalError::new(None, m))?;
            }
        }
        Ok(out)
    }

    fn interpolated(&self, e: &Expr, scope: &Scope, message: bool) -> Result<Message> {
        // `${for_gm("...")}`: words only the GM reads, in a message; anywhere
        // else it says nothing, as what everyone reads is not for the GM
        if let ExprKind::Call(name, args) = &e.kind
            && name == "for_gm"
            && args.len() == 1
        {
            if !message {
                return Ok(Vec::new());
            }
            let said = match &args[0].kind {
                ExprKind::Template(parts) => self.template(parts, scope, true)?,
                _ => self.value_segments(&self.eval(&args[0], scope)?),
            };
            return Ok(vec![Segment::Gm(merge_text(said))]);
        }
        match self.named(e, scope)? {
            Some(named) => Ok(vec![named]),
            None => Ok(self.value_segments(&self.eval(e, scope)?)),
        }
    }

    fn template_part(&self, part: &TemplatePart, scope: &Scope, message: bool) -> Result<Message> {
        match part {
            TemplatePart::Literal(s) => Ok(vec![Segment::Text(s.clone())]),
            TemplatePart::Interp(e) => {
                // What it works out is worked out as text, not as prose
                let escaping = self.escaping.replace(false);
                let segments = self.interpolated(e, scope, message);
                self.escaping.set(escaping);
                let segments = segments?;
                if !escaping {
                    return Ok(segments);
                }
                Ok(segments
                    .into_iter()
                    .map(|s| match s {
                        Segment::Text(t) => Segment::Text(charming_rpg_dsl::prose::escape(&t)),
                        Segment::Entity(id) => {
                            Segment::Text(charming_rpg_dsl::prose::escape(&self.name_or_error(id)))
                        }
                        Segment::Named(_, name) => {
                            Segment::Text(charming_rpg_dsl::prose::escape(&name))
                        }
                        Segment::Gm(_) | Segment::Told(..) => Segment::Text(String::new()),
                    })
                    .collect())
            }
            TemplatePart::If {
                cond,
                then,
                otherwise,
            } => {
                let chosen = if self.condition(cond, scope)? {
                    then
                } else {
                    otherwise
                };
                self.template(chosen, scope, message)
            }
            TemplatePart::For {
                var,
                collection,
                body,
            } => {
                // As `for` outside a template (see Null in docs/dsl/language-rules.md).
                let items = match self.eval(collection, scope)? {
                    Value::List(items) => items,
                    Value::Null => Vec::new(),
                    other => {
                        return Err(EvalError::new(
                            collection.span,
                            format!("`for` needs a list, not {}", other.type_name()),
                        ));
                    }
                };
                let mut out = Vec::new();
                for item in items {
                    out.extend(self.template(body, &scope.clone().with(var, item), message)?);
                }
                Ok(out)
            }
        }
    }
}
