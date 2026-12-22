//! Abilities: an entity type's `ability` block, `recovery` blocks, and the
//! effects which give, ready and recover them (see Abilities in docs/dsl/abilities.md).

use hcl_edit::structure::{Attribute, Block};

use super::effects::Effect;
use super::reader::{Reader, label_text};
use super::{Kind, Loader};
use crate::expr::{Expr, ExprKind};
use crate::model::{AbilityDef, AbilityReadyDef, EffectKind, RecoveryDef};
use crate::shapes;

impl Loader {
    /// An entity type's `ability` block.
    pub(super) fn read_ability(
        &mut self,
        file: u32,
        block: &Block,
        type_name: &str,
    ) -> Option<AbilityDef> {
        let what = format!("the `ability` block of `{type_name}`");
        let mut r = Reader::new(file, &block.body, what.clone())
            .shaped(&shapes::ABILITY, Some("entity_type"));
        let holder = r.attribute("holder");
        let label = r.attribute("label");
        let uses = r.attribute("uses");
        let recovers = r.attribute("recovers");
        let announces = r.attribute("announces");
        let ready = r.blocks("ready");
        r.finish(&mut self.diags);
        if holder.is_none() {
            self.missing(
                file,
                block,
                "holder",
                format!("{what} needs `holder`, the entity type which can have them"),
            );
        }
        let holder = self.reference(file, holder, &[Kind::EntityType]);
        let label = self.required_expr(file, label, block, "label", &what);
        if ready.len() > 1 {
            let span = self.span(file, ready[1]);
            self.error(span, "an `ability` block has at most one `ready` block");
        }
        let ready = ready.first().and_then(|b| {
            let what = format!("the `ready` block of `{type_name}`");
            let mut r = Reader::new(file, &b.body, what.clone())
                .shaped(&shapes::ABILITY_READY, Some("ability"));
            let label = r.attribute("label");
            let limit = r.attribute("limit");
            r.finish(&mut self.diags);
            Some(AbilityReadyDef {
                label: self.required_expr(file, label, b, "label", &what)?,
                limit: self.expr(file, limit),
                span: self.span(file, *b),
            })
        });
        Some(AbilityDef {
            holder: holder?,
            label: label?,
            uses: self.expr(file, uses),
            recovers: self.names_of(file, recovers, Kind::Recovery),
            announces: self.bool(file, announces),
            ready,
            span: self.span(file, block),
        })
    }

    pub(super) fn read_recovery(&mut self, file: u32, block: &Block) -> Option<RecoveryDef> {
        let name = label_text(&block.labels[0]).to_string();
        let what = format!("recovery `{name}`");
        let mut r = Reader::new(file, &block.body, what.clone()).shaped(&shapes::RECOVERY, None);
        let label = r.attribute("label");
        let applies_to = r.attribute("applies_to");
        let refill = r.blocks("refill");
        r.finish(&mut self.diags);
        let label = self.required_expr(file, label, block, "label", &what);
        if applies_to.is_none() {
            self.missing(
                file,
                block,
                "applies_to",
                format!("{what} needs `applies_to`, the entity type which recovers"),
            );
        }
        let applies_to = self.reference(file, applies_to, &[Kind::EntityType]);
        if refill.len() > 1 {
            let span = self.span(file, refill[1]);
            self.error(span, "a recovery has at most one `refill` block");
        }
        let refill = self.read_lets(file, &refill, "a refill block");
        Some(RecoveryDef {
            label: label?,
            applies_to: applies_to?,
            refill,
            span: self.span(file, block),
            name,
        })
    }

    /// A list of names of one kind of block, e.g. `[long_rest]`.
    pub(super) fn names_of(
        &mut self,
        file: u32,
        attr: Option<&Attribute>,
        kind: Kind,
    ) -> Vec<String> {
        let items = self.name_items(file, attr);
        items
            .iter()
            .filter_map(|item| self.resolve_expr(item, &[kind]))
            .collect()
    }

    /// `learn`, `forget`, `prepare` and `recover`.
    pub(super) fn read_ability_effect(
        &mut self,
        file: u32,
        b: &Block,
        mut r: Reader<'_>,
        effect: Effect,
        what: &str,
    ) -> Option<EffectKind> {
        match effect {
            Effect::Learn => {
                let ability = r.attribute("ability");
                let target = r.attribute("target");
                let source = r.attribute("source");
                r.finish(&mut self.diags);
                Some(EffectKind::Learn {
                    ability: self.required_expr(file, ability, b, "ability", what)?,
                    target: self.expr(file, target),
                    source: self.expr(file, source),
                })
            }
            Effect::Forget => {
                let ability = r.attribute("ability");
                r.finish(&mut self.diags);
                Some(EffectKind::Forget {
                    ability: self.required_expr(file, ability, b, "ability", what)?,
                })
            }
            Effect::Use => {
                let ability = r.attribute("ability");
                r.finish(&mut self.diags);
                Some(EffectKind::Use {
                    ability: self.required_expr(file, ability, b, "ability", what)?,
                })
            }
            Effect::Prepare => {
                let ability = r.attribute("ability");
                let ready = r.attribute("ready");
                r.finish(&mut self.diags);
                let ability = self.required_expr(file, ability, b, "ability", what);
                let ready = self
                    .expr(file, ready)
                    .unwrap_or_else(|| Expr::new(ExprKind::Bool(true), None));
                Some(EffectKind::Prepare {
                    ability: ability?,
                    ready,
                })
            }
            _ => {
                let recovery = r.attribute("recovery");
                let targets = r.attribute("targets");
                let ability = r.attribute("ability");
                r.finish(&mut self.diags);
                // With `ability`, one use of it back; otherwise a recovery
                if let Some(ability) = ability {
                    if recovery.is_some() || targets.is_some() {
                        let span = self.span(file, b);
                        self.error(
                            span,
                            format!("{what} takes `ability`, for one use of it back, or `recovery` and `targets`, not both"),
                        );
                    }
                    let ability = self.expr(file, Some(ability))?;
                    return Some(EffectKind::RecoverUse { ability });
                }
                if recovery.is_none() {
                    self.missing(
                        file,
                        b,
                        "recovery",
                        format!("{what} needs `recovery`, e.g. `recovery = long_rest`, or `ability` for one use of it back"),
                    );
                }
                let recovery = match recovery {
                    Some(a) => self.declared(file, a, Kind::Recovery),
                    None => None,
                };
                let targets = self.expr(file, targets).unwrap_or_else(self_list);
                Some(EffectKind::Recover {
                    recovery: recovery?,
                    targets,
                })
            }
        }
    }
}

/// `[self]`, the one taking the action or whose rule it is.
fn self_list() -> Expr {
    Expr::new(
        ExprKind::Array(vec![Expr::new(ExprKind::Var("self".into()), None)]),
        None,
    )
}
