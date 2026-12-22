//! Decks: shuffling and drawing (see Decks and making entities in docs/engine/decks.md). A deck is an ordered
//! container, so all that is here is choosing what moves, and the moves
//! themselves are ordinary ones.

use crate::actor::Actor;
use charming_rpg_dsl::expr::Expr;

use super::effects::{MovedBy, whole_amount};
use super::tick::{Halt, TickRun};
use crate::eval::{DECKS, Eval, EvalError, Ref, Scope};
use crate::rng;
use crate::timeline::EntryKind;
use crate::world::{EntityId, Value};

/// How many a `draw` wants.
pub(super) enum DrawAmount {
    Count(u64),
    /// Until the destination holds this many.
    Until(u64),
}

/// A `draw` whose arguments have been evaluated. What it finds is left until
/// it runs, so it sees what the effects before it did.
pub(super) struct PlannedDraw {
    from: Ref,
    to: Ref,
    amount: DrawAmount,
    refill: Option<Ref>,
}

pub(super) fn plan_draw(
    eval: &Eval,
    from: &Expr,
    to: &Expr,
    count: Option<&Expr>,
    until: Option<&Expr>,
    refill: Option<&Expr>,
    scope: &Scope,
) -> Result<PlannedDraw, Halt> {
    let amount = match (count, until) {
        (_, Some(u)) => {
            let n = whole_amount(&eval.eval(u, scope)?, u.span, "`until`", 0)?;
            DrawAmount::Until(n)
        }
        (Some(c), None) => {
            let n = whole_amount(&eval.eval(c, scope)?, c.span, "`count`", 0)?;
            DrawAmount::Count(n)
        }
        (None, None) => DrawAmount::Count(1),
    };
    Ok(PlannedDraw {
        from: eval.reference(from, scope)?,
        to: eval.reference(to, scope)?,
        amount,
        refill: refill.map(|r| eval.reference(r, scope)).transpose()?,
    })
}

/// The entity and slot or container a reference names.
fn holder_of(r: Ref, what: &str) -> Result<(EntityId, String), EvalError> {
    match r {
        Ref::Holder(parent, holder) => Ok((parent, holder)),
        _ => Err(format!("`{what}` must name a slot or container").into()),
    }
}

impl TickRun<'_> {
    /// Whether this is a container which keeps an order.
    pub(super) fn is_ordered(&self, parent: EntityId, holder: &str) -> bool {
        let entity = self.world.entity(parent);
        entity
            .and_then(|e| self.game.container_of(&e.entity_type, holder))
            .is_some_and(|c| c.ordered)
    }

    /// The ordered container a deck declares as its `discard`, worked out
    /// with `self` as the entity which has the deck, if it declares one
    /// (see Decks in docs/dsl/containers.md).
    pub(super) fn discard_of(
        &self,
        parent: EntityId,
        holder: &str,
    ) -> Result<Option<(EntityId, String)>, EvalError> {
        let game = self.game;
        let Some(discard) = self
            .world
            .entity(parent)
            .and_then(|e| game.container_of(&e.entity_type, holder))
            .and_then(|c| c.discard.as_ref())
        else {
            return Ok(None);
        };
        let eval = Eval::new(game, &self.world);
        let scope = Scope::new().with("self", Value::Entity(parent));
        let r = eval.reference(discard, &scope)?;
        self.pile_of(r, "discard").map(Some)
    }

    /// An ordered container, which can be drawn from or shuffled.
    fn pile_of(&self, r: Ref, what: &str) -> Result<(EntityId, String), EvalError> {
        let (parent, holder) = holder_of(r, what)?;
        if !self.is_ordered(parent, &holder) {
            return Err(format!("`{holder}` is not an ordered container").into());
        }
        self.open_holder(parent, holder)
    }

    fn open_holder(
        &self,
        parent: EntityId,
        holder: String,
    ) -> Result<(EntityId, String), EvalError> {
        if Eval::new(self.game, &self.world).closed(parent, &holder) {
            return Err(format!(
                "`{holder}` of {} is closed by a status",
                self.name_of(parent)
            )
            .into());
        }
        Ok((parent, holder))
    }

    /// Moves everything in `from` to the bottom of `into`.
    fn gather(
        &mut self,
        from: (EntityId, &str),
        into: (EntityId, &str),
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        let (parent, holder) = from;
        let cards: Vec<EntityId> = if self.is_ordered(parent, holder) {
            let pile = self.world.pile(parent, holder);
            pile.iter().map(|e| e.id).collect()
        } else {
            let held = self.world.held(parent, holder);
            held.map(|e| e.id).collect()
        };
        let to = Ref::Holder(into.0, into.1.to_string());
        for card in cards {
            self.apply_move(card, Some(to.clone()), None, MovedBy::Rules, actor, cause)?;
        }
        Ok(())
    }

    /// Puts an ordered container in a random order, on the Timeline.
    fn shuffle_pile(&mut self, parent: EntityId, holder: &str, actor: &Actor, cause: u64) {
        let pile = self.world.pile(parent, holder);
        let mut order: Vec<EntityId> = pile.iter().map(|e| e.id).collect();
        let rng_before = *self.world.rng;
        rng::shuffle(&mut self.world.rng, &mut order);
        let rng_after = *self.world.rng;
        for (place, id) in (1..).zip(&order) {
            self.world.places.insert(*id, place);
        }
        self.push(
            actor,
            Some(cause),
            Some(parent),
            EntryKind::Shuffled {
                holder: holder.to_string(),
                order,
                rng_before,
                rng_after,
            },
        );
    }

    pub(super) fn apply_shuffle(
        &mut self,
        container: Ref,
        gather: Vec<Ref>,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        if !DECKS {
            return Ok(());
        }
        let (parent, holder) = self.pile_of(container, "container")?;
        for g in gather {
            let (from, from_holder) = holder_of(g, "gather")?;
            let (from, from_holder) = self.open_holder(from, from_holder)?;
            if (from, from_holder.as_str()) != (parent, holder.as_str()) {
                self.gather((from, &from_holder), (parent, &holder), actor, cause)?;
            }
        }
        self.shuffle_pile(parent, &holder, actor, cause);
        Ok(())
    }

    pub(super) fn apply_draw(
        &mut self,
        draw: PlannedDraw,
        actor: &Actor,
        cause: u64,
    ) -> Result<(), EvalError> {
        if !DECKS {
            return Ok(());
        }
        let (from, from_holder) = self.pile_of(draw.from, "from")?;
        let (to, to_holder) = holder_of(draw.to, "to")?;
        let refill = match draw.refill {
            Some(r) => Some(self.pile_of(r, "refill")?),
            // With no `refill`, the deck's own discard, unless it is where
            // the cards go (see Decks in docs/dsl/containers.md)
            None => self
                .discard_of(from, &from_holder)?
                .filter(|d| (d.0, d.1.as_str()) != (to, to_holder.as_str())),
        };
        let source = (from, from_holder.as_str());
        let spare = refill.as_ref().map(|(p, h)| (*p, h.as_str()));
        let dest = (to, to_holder.as_str());
        if source == dest || spare == Some(source) || spare == Some(dest) {
            return Err(
                "`from`, `to` and `refill` must all be different, or the draw would never end"
                    .into(),
            );
        }
        let held_now =
            |run: &Self| u64::try_from(run.world.held(to, &to_holder).count()).unwrap_or(u64::MAX);
        let (wanted, asked) = match draw.amount {
            DrawAmount::Count(n) => (n, Some(n)),
            DrawAmount::Until(n) => (n.saturating_sub(held_now(self)), None),
        };
        let into_slot = self
            .world
            .entity(to)
            .is_some_and(|e| self.game.slot_of(&e.entity_type, &to_holder).is_some());
        let mut drawn = 0;
        let mut stopped = None;
        while drawn < wanted {
            if into_slot && held_now(self) >= 1 {
                stopped = Some(format!("`{to_holder}` is full"));
                break;
            }
            let top = self.world.pile(from, &from_holder).first().map(|e| e.id);
            let top = match (top, spare) {
                (Some(top), _) => top,
                (None, Some(spare)) if self.world.held(spare.0, spare.1).next().is_some() => {
                    self.gather(spare, source, actor, cause)?;
                    self.shuffle_pile(from, &from_holder, actor, cause);
                    continue;
                }
                (None, _) => {
                    stopped = Some(format!("`{from_holder}` is empty"));
                    break;
                }
            };
            // A card which does not fit by its size stops the draw
            if self.no_room(top, to, &to_holder)?.is_some() {
                stopped = Some(format!("`{to_holder}` is full"));
                break;
            }
            let destination = Ref::Holder(to, to_holder.clone());
            self.apply_move(top, Some(destination), None, MovedBy::Rules, actor, cause)?;
            drawn += 1;
        }
        self.push(
            actor,
            Some(cause),
            Some(from),
            EntryKind::Drawn {
                holder: from_holder.clone(),
                to,
                to_holder: to_holder.clone(),
                asked,
                drawn,
                stopped,
            },
        );
        Ok(())
    }

    /// Draws the top card of a deck onto the discard it declares, as the
    /// GM's ask of a card does, gathering the discard back in and
    /// shuffling it first if the deck is empty. The card drawn, if any.
    pub(super) fn draw_onto_discard(
        &mut self,
        parent: EntityId,
        holder: &str,
        actor: &Actor,
        cause: u64,
    ) -> Result<Option<EntityId>, EvalError> {
        let (from, from_holder) = self.pile_of(Ref::Holder(parent, holder.to_string()), "deck")?;
        let Some((to, to_holder)) = self.discard_of(from, &from_holder)? else {
            return Err(format!("`{holder}` has no `discard`").into());
        };
        let source = (from, from_holder.as_str());
        let spare = (to, to_holder.as_str());
        if self.world.pile(from, &from_holder).is_empty()
            && self.world.held(to, &to_holder).next().is_some()
        {
            self.gather(spare, source, actor, cause)?;
            self.shuffle_pile(from, &from_holder, actor, cause);
        }
        let top = self.world.pile(from, &from_holder).first().map(|e| e.id);
        if let Some(card) = top {
            let destination = Ref::Holder(to, to_holder.clone());
            self.apply_move(card, Some(destination), None, MovedBy::Rules, actor, cause)?;
        }
        self.push(
            actor,
            Some(cause),
            Some(from),
            EntryKind::Drawn {
                holder: from_holder.clone(),
                to,
                to_holder,
                asked: Some(1),
                drawn: u64::from(top.is_some()),
                stopped: top.is_none().then(|| format!("`{from_holder}` is empty")),
            },
        );
        Ok(top)
    }
}
