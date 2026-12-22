//! Building the graph: one step for each kind of thing a game declares.

use super::{Builder, NodeKind, WireKind};
use crate::model::{Given, RuleTrigger};

impl Builder<'_> {
    pub(super) fn build(&mut self) {
        self.build_attributes();
        for e in &self.game.events {
            self.event(&e.name);
        }
        self.build_encounters();
        for o in &self.game.outcomes {
            self.node(NodeKind::Outcome, &o.name, o.span);
        }
        self.build_definitions();
        self.build_derived();
        self.build_functions_and_procedures();
        self.build_actions();
        self.build_commands_and_asks();
        self.build_rules();
        self.build_statuses();
        self.build_rule_statuses();
        for m in &self.game.roll_modifiers {
            self.roll_modifier(&m.name, m);
        }
        self.build_roll_changes();
        self.build_watchers();
        self.build_reactions();
    }

    /// Each attribute and derived value of an entity type, found by its name.
    fn build_attributes(&mut self) {
        let game = self.game;
        for t in &game.entity_types {
            for a in &t.attributes {
                let id = self.node(
                    NodeKind::Attribute,
                    &format!("{}.{}", t.name, a.name),
                    a.span,
                );
                self.attributes
                    .entry(a.name.clone())
                    .or_default()
                    .push((t.name.clone(), id));
            }
            for d in &t.derived {
                let id = self.node(NodeKind::Derived, &format!("{}.{}", t.name, d.name), d.span);
                self.attributes
                    .entry(d.name.clone())
                    .or_default()
                    .push((t.name.clone(), id));
            }
        }
    }

    /// A prepared encounter makes what its creatures are made from, and
    /// reads its place, points and facings.
    fn build_encounters(&mut self) {
        let game = self.game;
        for enc in &game.encounters {
            let id = self.node(NodeKind::Encounter, &enc.name, enc.span);
            self.begin(&id, enc.span);
            self.enter(&[], &[]);
            let exprs = std::iter::once(&enc.place).chain(
                enc.creatures
                    .iter()
                    .flat_map(|c| c.entity.iter().chain(&c.at).chain(&c.facing)),
            );
            self.body(&id, &[], &[], &[], exprs, &[]);
            for c in &enc.creatures {
                // Each made by its own creature, so the workshop's blocks
                // say which
                self.at(c.span);
                if let Some(("definition", path)) = c.definition.as_ref().and_then(|d| d.path())
                    && let [name] = path.as_slice()
                {
                    self.wire(&id, &format!("definition:{name}"), WireKind::Makes);
                }
            }
        }
    }

    fn build_definitions(&mut self) {
        let game = self.game;
        for d in &game.definitions {
            let id = self.node(NodeKind::Definition, &d.name, d.span);
            self.begin(&id, d.span);
            self.enter(&[("self", &d.entity_type)], &[]);
            for (_, e) in &d.values {
                self.reads(&id, e);
            }
            for ability in d.abilities.iter().chain(&d.grants) {
                self.wire(&id, &format!("definition:{ability}"), WireKind::Grants);
            }
            for g in &d.gives {
                let to = match &g.gives {
                    Given::Status(s) => format!("status:{s}"),
                    Given::Ability(a) => format!("definition:{a}"),
                };
                self.wire(&id, &to, WireKind::Grants);
                if let Some(when) = &g.when {
                    self.reads(&id, when);
                }
            }
            for (_, held) in &d.holds {
                for h in held {
                    self.wire(&id, &format!("definition:{h}"), WireKind::Holds);
                }
            }
        }
    }

    /// What each derived value reads.
    fn build_derived(&mut self) {
        let game = self.game;
        for t in &game.entity_types {
            for d in &t.derived {
                let id = format!("derived:{}.{}", t.name, d.name);
                self.begin(&id, d.span);
                self.enter(&[("self", &t.name)], &[]);
                self.reads(&id, &d.value);
            }
        }
    }

    fn build_functions_and_procedures(&mut self) {
        let game = self.game;
        for f in &game.functions {
            let id = self.node(NodeKind::Function, &f.name, f.span);
            self.begin(&id, f.span);
            self.enter(&[], &f.params);
            self.reads(&id, &f.value);
        }
        for p in &game.procedures {
            let id = self.node(NodeKind::Procedure, &p.name, p.span);
            self.begin(&id, p.span);
            self.enter(&[], &p.params);
            let results = p.results.iter().map(|(_, e)| e);
            self.body(&id, &p.requires, &p.rolls, &p.lets, results, &p.effects);
        }
    }

    fn build_actions(&mut self) {
        let game = self.game;
        for a in &game.actions {
            let id = self.node(NodeKind::Action, &a.name, a.span);
            self.begin(&id, a.span);
            let source = a.ability.as_deref().and_then(|k| self.ability_type(k));
            let mut roots = vec![("self", a.actor.as_str())];
            if let Some(source) = &source {
                roots.push(("source", source));
            }
            self.enter(&roots, &[]);
            self.input_scope(&a.inputs);
            let other = std::iter::once(&a.label)
                .chain(&a.when)
                .chain(&a.message)
                .chain(&a.takes)
                .chain(a.costs.iter().map(|(_, e)| e))
                .chain(
                    a.instead
                        .iter()
                        .flat_map(|w| w.costs.iter().map(|(_, e)| e)),
                )
                .chain(a.settings.iter().flatten().map(|(_, e)| e));
            self.body(&id, &a.requires, &a.rolls, &a.lets, other, &a.effects);
            self.inputs(&id, &a.inputs);
            if let Some(ability) = &a.ability {
                self.offers(ability, &id);
            }
        }
    }

    fn build_commands_and_asks(&mut self) {
        let game = self.game;
        for c in &game.commands {
            let id = self.node(NodeKind::Command, &c.name, c.span);
            self.begin(&id, c.span);
            self.enter(&[("self", &c.on)], &c.params);
            self.body(
                &id,
                &c.requires,
                &c.rolls,
                &c.lets,
                c.message.iter(),
                &c.effects,
            );
        }
        for a in &game.asks {
            let id = self.node(NodeKind::Ask, &a.name, a.span);
            self.begin(&id, a.span);
            self.enter(&[("self", &a.on)], &a.params);
            self.input_scope(&a.inputs);
            let other = std::iter::once(&a.question)
                .chain(&a.message)
                .chain(a.results.iter().map(|(_, e)| e));
            self.body(&id, &a.requires, &a.rolls, &a.lets, other, &a.effects);
            self.inputs(&id, &a.inputs);
            if let Some(t) = &a.together {
                self.effects(&id, &t.effects);
            }
        }
    }

    fn build_rules(&mut self) {
        let game = self.game;
        for r in &game.rules {
            let id = self.node(NodeKind::Rule, &r.name, r.span);
            self.begin(&id, r.span);
            let on = r.applies_to.clone().or_else(|| {
                r.status
                    .as_ref()
                    .and_then(|o| game.status(&o.status))
                    .map(|o| o.applies_to.clone())
            });
            match &on {
                Some(ty) => self.enter(&[("self", ty)], &[]),
                None => self.enter(&[], &[]),
            }
            match &r.trigger {
                RuleTrigger::On(event) => {
                    let ev = self.event(event);
                    self.wire(&ev, &id, WireKind::Hears);
                }
                RuleTrigger::Becomes(e) => self.reads(&id, e),
            }
            let other = r
                .lets
                .iter()
                .map(|(_, e)| e)
                .chain(&r.when)
                .chain(&r.message);
            self.body(&id, &[], &[], &[], other, &r.effects);
        }
    }

    fn build_statuses(&mut self) {
        let game = self.game;
        for o in &game.statuses {
            let id = self.node(NodeKind::Status, &o.name, o.span);
            self.begin(&id, o.span);
            self.enter(&[("self", &o.applies_to), ("under", &o.applies_to)], &[]);
            let exprs = std::iter::once(&o.label)
                .chain(&o.until)
                .chain(&o.description)
                .chain(&o.visible)
                .chain(o.values.iter().map(|(_, e)| e))
                .chain(o.stores.iter().map(|(_, e)| e))
                .chain(
                    o.bonuses
                        .iter()
                        .flat_map(|b| b.values.iter().map(|(_, e)| e)),
                )
                .chain(o.finals.iter().map(|(_, e)| e))
                .chain(&o.on_start.message)
                .chain(&o.on_end.message);
            self.body(&id, &o.require, &[], &[], exprs, &[]);
            for name in o
                .bonuses
                .iter()
                .flat_map(|b| b.values.iter().map(|(n, _)| n))
                .chain(o.finals.iter().map(|(n, _)| n))
            {
                self.changes_of(&id, Some(&o.applies_to), name);
            }
            self.effects(&id, &o.on_start.effects);
            self.effects(&id, &o.on_end.effects);
            for e in &o.ends_on {
                let ev = self.event(&e.event);
                self.wire(&ev, &id, WireKind::Hears);
            }
            for m in &o.roll_modifiers {
                let own = self.roll_modifier(&format!("{}.{}", o.name, m.name), m);
                self.enter(&[("self", &o.applies_to), ("under", &o.applies_to)], &[]);
                self.wire(&id, &own, WireKind::Has);
            }
        }
    }

    /// A status a rule belongs to has it.
    fn build_rule_statuses(&mut self) {
        let game = self.game;
        for r in &game.rules {
            if let Some(own) = &r.status {
                self.begin(&format!("rule:{}", r.name), r.span);
                self.wire(
                    &format!("status:{}", own.status),
                    &format!("rule:{}", r.name),
                    WireKind::Has,
                );
            }
        }
    }

    fn build_roll_changes(&mut self) {
        let game = self.game;
        for r in &game.rules {
            self.begin(&format!("rule:{}", r.name), r.span);
            self.changes_rolls(&format!("rule:{}", r.name), &r.effects);
        }
        for r in &game.reactions {
            self.begin(&format!("reaction:{}", r.name), r.span);
            self.changes_rolls(&format!("reaction:{}", r.name), &r.effects);
        }
    }

    fn build_watchers(&mut self) {
        let game = self.game;
        for w in &game.watchers {
            let id = self.node(NodeKind::Watcher, &w.name, w.span);
            self.begin(&id, w.span);
            match &w.applies_to {
                Some(ty) => self.enter(&[("self", ty)], &[]),
                None => self.enter(&[], &[]),
            }
            self.reads(&id, &w.becomes);
            self.effects(&id, &w.effects);
        }
    }

    fn build_reactions(&mut self) {
        let game = self.game;
        for r in &game.reactions {
            let id = self.node(NodeKind::Reaction, &r.name, r.span);
            self.begin(&id, r.span);
            self.enter(&[("self", &r.actor)], &[]);
            self.input_scope(&r.inputs);
            let ev = self.event(&r.on);
            self.wire(&ev, &id, WireKind::Hears);
            let other = std::iter::once(&r.label)
                .chain(&r.when)
                .chain(&r.source)
                .chain(&r.message)
                .chain(r.costs.iter().map(|(_, e)| e));
            self.body(&id, &r.requires, &[], &[], other, &r.effects);
            self.inputs(&id, &r.inputs);
        }
    }
}
