//! The GM's own asks: a die, a roll on a random table or a card drawn from
//! a deck, which the GM chooses as they ask, of one player or several, and each answers as any
//! ask is answered. They are every game's, and no game declares them (see
//! The GM's own asks in docs/engine/gm.md).
//!
//! An asking of one is kept and recorded as any asking is, under a name no
//! game can give an ask, `engine.roll`, `engine.table` or `engine.draw`,
//! with what the GM chose in its values: `dice`, `table`, or `deck` and
//! `container`, then `reason`, and `seen`.

use crate::actor::Actor;
use crate::words::possessive;
use std::collections::BTreeMap;

use charming_rpg_dsl::dice::Dice;
use charming_rpg_dsl::expr::{Expr, ExprKind};
use charming_rpg_dsl::model::{GameDefinition, RollDef};
use serde::{Deserialize, Serialize};

use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::eval::{Eval, Scope};
use crate::storage::Storage;
use crate::timeline::{Answerer, EntryKind, Message, RollRecord, Segment};
use crate::view::Viewer;
use crate::world::{Asking, EntityId, OpenAsk, TickStart, Value, World};

/// The GM's ask of a die, e.g. a fate die, `1d12`.
pub const ROLL_ASK: &str = "engine.roll";
/// The GM's ask of a roll on a random table.
pub const TABLE_ASK: &str = "engine.table";
/// The GM's ask of a card drawn from a deck, onto the discard it declares.
pub const DRAW_ASK: &str = "engine.draw";

/// The longest reason the GM may give, in characters.
pub const MAX_REASON: usize = 300;

/// What the GM asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum AskFor {
    /// Dice, in the game's notation, its declared dice too, e.g. `1d12` or
    /// `4d[fate]`.
    Dice { dice: String },
    /// A roll on one of the random tables the GM may roll on.
    Table { table: String },
    /// A card drawn from the top of a deck, an ordered container of
    /// `deck`, onto the discard it declares (see Decks in docs/dsl/containers.md).
    Card { deck: EntityId, container: String },
}

/// Who sees what came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeenBy {
    /// Everyone who can see who was asked.
    #[default]
    Everyone,
    /// The player asked and the GM.
    Player,
    /// The GM alone: asked secretly, so nobody is asked, and each is
    /// answered at once (see Secret rolls in docs/engine/visibility.md).
    Gm,
}

impl SeenBy {
    fn word(self) -> &'static str {
        match self {
            SeenBy::Everyone => "everyone",
            SeenBy::Player => "player",
            SeenBy::Gm => "gm",
        }
    }
}

/// The GM's own ask of an asking, read back from its name and values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GmAsk {
    pub what: AskFor,
    pub reason: String,
    pub seen: SeenBy,
}

/// Whether `ask` names one of the GM's own asks.
pub(crate) fn is_gm_ask(ask: &str) -> bool {
    ask == ROLL_ASK || ask == TABLE_ASK || ask == DRAW_ASK
}

/// The GM's own ask an asking named `ask` with `values` is, if it is one.
pub(crate) fn gm_ask(ask: &str, values: &BTreeMap<String, Value>) -> Option<GmAsk> {
    let text = |key: &str| match values.get(key) {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    };
    let what = match ask {
        ROLL_ASK => AskFor::Dice {
            dice: text("dice")?,
        },
        TABLE_ASK => AskFor::Table {
            table: text("table")?,
        },
        DRAW_ASK => AskFor::Card {
            deck: match values.get("deck") {
                Some(Value::Entity(id)) => *id,
                _ => return None,
            },
            container: text("container")?,
        },
        _ => return None,
    };
    let seen = match text("seen").as_deref() {
        Some("player") => SeenBy::Player,
        Some("gm") => SeenBy::Gm,
        _ => SeenBy::Everyone,
    };
    Some(GmAsk {
        what,
        reason: text("reason").unwrap_or_default(),
        seen,
    })
}

/// An ask's label, as Explain and undo name it: the game's, or for the
/// GM's own, what it is.
pub(crate) fn ask_label(game: &GameDefinition, ask: &str) -> String {
    match ask {
        ROLL_ASK => "The GM's roll".into(),
        TABLE_ASK => "The GM's roll on a table".into(),
        DRAW_ASK => "The GM's card".into(),
        _ => game
            .ask(ask)
            .map_or_else(|| ask.to_string(), |a| a.label.clone()),
    }
}

impl GmAsk {
    /// The ask's name and values, as an asking keeps them.
    fn values(&self) -> (&'static str, BTreeMap<String, Value>) {
        let text = |s: &str| Value::String(s.to_string());
        let (ask, mut values) = match &self.what {
            AskFor::Dice { dice } => (ROLL_ASK, BTreeMap::from([("dice".into(), text(dice))])),
            AskFor::Table { table } => (TABLE_ASK, BTreeMap::from([("table".into(), text(table))])),
            AskFor::Card { deck, container } => (
                DRAW_ASK,
                BTreeMap::from([
                    ("deck".into(), Value::Entity(*deck)),
                    ("container".into(), text(container)),
                ]),
            ),
        };
        if !self.reason.is_empty() {
            values.insert("reason".into(), text(&self.reason));
        }
        values.insert("seen".into(), text(self.seen.word()));
        (ask, values)
    }

    /// What is asked for, as the player reads it: "Roll 1d12", "Roll on
    /// Fate", "Draw a card from Madame Zora's fortune deck".
    pub(crate) fn what_text(&self, game: &GameDefinition, world: &World) -> String {
        match &self.what {
            AskFor::Dice { dice } => format!("Roll {dice}"),
            AskFor::Table { table } => {
                format!("Roll on {}", crate::entry_text::table_name(game, table))
            }
            AskFor::Card { deck, container } => {
                format!(
                    "Draw a card from {}",
                    deck_name(game, world, *deck, container)
                )
            }
        }
    }

    /// What the player is asked: the GM's reason, or else what is asked for.
    fn question(&self, game: &GameDefinition, world: &World) -> Message {
        let said = if self.reason.is_empty() {
            self.what_text(game, world)
        } else {
            self.reason.clone()
        };
        vec![Segment::Text(said)]
    }
}

/// A deck as the GM's ask names it: its holder's, "Madame Zora's fortune
/// deck".
fn deck_name(game: &GameDefinition, world: &World, deck: EntityId, container: &str) -> String {
    let Some(e) = world.entity(deck) else {
        return container.replace('_', " ");
    };
    let name = Eval::new(game, world).name_or_error(deck);
    format!(
        "{} {}",
        possessive(&name),
        game.holder_phrase(&e.entity_type, container)
    )
}

/// A deck the GM may ask a player to draw from: an ordered container which
/// declares its `discard` (see Decks in docs/dsl/containers.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckOffer {
    pub entity: EntityId,
    pub container: String,
    /// What it is called, "Madame Zora's fortune deck".
    pub label: String,
    /// How many cards are in it, and on its discard.
    pub cards: usize,
    pub discarded: usize,
}

/// A card drawn, as whoever may see what the GM's ask came to is shown it:
/// its name, its words and its picture, whoever may see the card itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardShown {
    pub id: EntityId,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// A picture in the game system's `art` folder, its definition's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
}

/// One answer to the GM's own ask, for the GM's list of who rolled lately.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AskedLately {
    /// The answer's Timeline entry.
    pub entry: u64,
    pub entity: EntityId,
    /// Its name, as the viewer may read it.
    pub who: String,
    pub what: AskFor,
    /// The dice, or the table's name as the game says it.
    pub asked: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    pub seen: SeenBy,
    /// Who answered: the player, the GM for them, or the rules.
    pub by: Answerer,
    /// The roll's total.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total: Option<charming_rpg_dsl::decimal::Decimal>,
    /// How the row the total chose is said, on a table.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// The card drawn, of a card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<CardShown>,
    /// The line the Event Log has for it.
    pub line: String,
    /// When it was answered: the tick, and the real time, in milliseconds
    /// since the Unix epoch.
    pub tick: u64,
    pub time: u64,
}

/// How many answers the GM's list of who rolled lately has at most.
pub const MAX_LATELY: usize = 20;

impl<S: Storage> Game<S> {
    /// The GM asks each of `on` for `what`, with `reason`, which the player
    /// reads, as one tick. `seen` says who sees what came of it; for the GM
    /// alone it is asked secretly, so nobody is asked and each is answered
    /// at once (see The GM's own asks in docs/engine/gm.md).
    pub fn ask_for(
        &mut self,
        what: &AskFor,
        reason: &str,
        seen: SeenBy,
        on: &[EntityId],
    ) -> Result<Outcome, GameError> {
        let rejected = |reason: String| Ok(Outcome::Rejected { reason });
        if let Some(why) = self.tick_refusal() {
            return rejected(why);
        }
        let reason = reason.trim();
        if reason.chars().count() > MAX_REASON {
            return rejected(format!(
                "A reason is at most {MAX_REASON} characters, and this is {}.",
                reason.chars().count()
            ));
        }
        let what = match what {
            AskFor::Dice { dice } => {
                let dice = dice.trim();
                if dice.is_empty() {
                    return rejected("Say which dice, e.g. 1d12.".into());
                }
                let game = &self.game;
                if let Err(why) = Dice::parse(dice).and_then(|d| d.check(|n| game.die_faces(n))) {
                    return rejected(format!("`{dice}` cannot be rolled: {why}"));
                }
                AskFor::Dice {
                    dice: dice.to_string(),
                }
            }
            AskFor::Table { table } => {
                if !self.random_tables().iter().any(|t| &t.name == table) {
                    return rejected(format!(
                        "There is no random table `{table}` for the GM to roll on."
                    ));
                }
                what.clone()
            }
            AskFor::Card { deck, container } => {
                if !self
                    .decks()
                    .iter()
                    .any(|d| d.entity == *deck && &d.container == container)
                {
                    return rejected(format!(
                        "There is no deck `{container}` of {} with a discard for a player to draw from.",
                        self.eval().name_or_error(*deck)
                    ));
                }
                what.clone()
            }
        };
        let order = |id: &EntityId| self.world.entities.iter().position(|e| e.id == *id);
        let mut targets: Vec<EntityId> = on
            .iter()
            .copied()
            .filter(|id| self.world.entity(*id).is_some_and(|e| !e.is_instance()))
            .collect();
        targets.sort_by_key(order);
        targets.dedup();
        if targets.is_empty() {
            return rejected("Choose who is asked.".into());
        }
        let asked = GmAsk {
            what,
            reason: reason.to_string(),
            seen,
        };
        let (ask, values) = asked.values();
        let start = TickStart::Ask {
            ask: ask.to_string(),
            on: targets,
            values,
            secret: seen == SeenBy::Gm,
            inputs: BTreeMap::new(),
        };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The decks the GM may ask a player to draw from, in entity order: every
    /// ordered container which declares its `discard`.
    pub fn decks(&self) -> Vec<DeckOffer> {
        let mut out = Vec::new();
        for e in self.world.things() {
            for t in self.game.type_chain(&e.entity_type) {
                for c in t
                    .containers
                    .iter()
                    .filter(|c| c.ordered && c.discard.is_some())
                {
                    let discarded = self
                        .discard_pile(e.id, &c.name)
                        .map_or(0, |(p, h)| self.world.held(p, &h).count());
                    out.push(DeckOffer {
                        entity: e.id,
                        container: c.name.clone(),
                        label: deck_name(&self.game, &self.world, e.id, &c.name),
                        cards: self.world.held(e.id, &c.name).count(),
                        discarded,
                    });
                }
            }
        }
        out
    }

    /// The discard a deck declares, as it is now, if it names one.
    fn discard_pile(&self, parent: EntityId, holder: &str) -> Option<(EntityId, String)> {
        let e = self.world.entity(parent)?;
        let discard = self
            .game
            .container_of(&e.entity_type, holder)?
            .discard
            .as_ref()?;
        let scope = Scope::new().with("self", Value::Entity(parent));
        match self.eval().reference(discard, &scope).ok()? {
            crate::eval::Ref::Holder(p, h) => Some((p, h)),
            _ => None,
        }
    }

    /// The answers to the GM's own asks, newest first, at most `limit` and
    /// no more than `MAX_LATELY`, leaving out what was undone: every one,
    /// for the GM; for a player, those whose outcome they may see.
    pub fn asked_lately(
        &self,
        viewer: Viewer,
        limit: usize,
    ) -> Result<Vec<AskedLately>, GameError> {
        let undone = self.timeline.undone();
        let mut out = Vec::new();
        for id in self.timeline.gm_answers().iter().rev() {
            if out.len() >= limit.min(MAX_LATELY) {
                break;
            }
            if undone
                .iter()
                .any(|(first, last)| (first..=last).contains(&id))
            {
                continue;
            }
            if let Some(answer) = self.lately(*id, viewer)? {
                out.push(answer);
            }
        }
        Ok(out)
    }

    /// One answer to the GM's own ask, if `viewer` may see what came of it.
    fn lately(&self, id: u64, viewer: Viewer) -> Result<Option<AskedLately>, GameError> {
        let Some(answer) = self.timeline.get(id, &self.storage)? else {
            return Ok(None);
        };
        let (EntryKind::AskAnswered { asked, by, .. }, Some(entity)) =
            (&answer.kind, answer.target)
        else {
            return Ok(None);
        };
        let Some(asking) = self.timeline.get(*asked, &self.storage)? else {
            return Ok(None);
        };
        let EntryKind::Asked {
            ask,
            values,
            secret,
            ..
        } = &asking.kind
        else {
            return Ok(None);
        };
        let Some(gm) = gm_ask(ask, values) else {
            return Ok(None);
        };
        let seen = if *secret { SeenBy::Gm } else { gm.seen };
        let may = viewer.gm
            || match seen {
                SeenBy::Everyone => self.can_see(entity, viewer),
                SeenBy::Player => self.may_answer(viewer, entity),
                SeenBy::Gm => false,
            };
        if !may {
            return Ok(None);
        }
        // What the answer came to: its roll, and its line, in its tick
        let mut roll: Option<RollRecord> = None;
        let mut card: Option<EntityId> = None;
        let mut line = String::new();
        for e in self.timeline.on_from(id, &self.storage) {
            let e = e?;
            if e.tick != answer.tick {
                break;
            }
            if e.cause != Some(id) {
                continue;
            }
            match &e.kind {
                EntryKind::Roll { record, .. } if roll.is_none() => {
                    roll = Some((**record).clone());
                }
                // The last card moved is the one drawn: any before it were
                // gathered back into the deck
                EntryKind::Moved { .. } => card = e.target,
                EntryKind::Message { message } if line.is_empty() => {
                    line = self.render_for(message, viewer);
                }
                _ => {}
            }
        }
        let asked_text = match &gm.what {
            AskFor::Dice { dice } => dice.clone(),
            AskFor::Table { table } => crate::entry_text::table_name(&self.game, table),
            AskFor::Card { deck, container } => {
                deck_name(&self.game, &self.world, *deck, container)
            }
        };
        let card = card.map(|id| self.card_shown(id));
        Ok(Some(AskedLately {
            entry: self.seen_entry(id, viewer),
            entity,
            who: self.render_for(&vec![Segment::Entity(entity)], viewer),
            asked: asked_text,
            reason: gm.reason,
            seen,
            by: *by,
            total: roll.as_ref().map(|r| r.total),
            said: roll.and_then(|r| r.table).map(|t| {
                let said: Vec<&str> = t.chain().into_iter().map(|t| t.said.as_str()).collect();
                said.join(", then ")
            }),
            card,
            what: gm.what,
            line,
            tick: answer.tick,
            time: answer.time,
        }))
    }
}

impl<S: Storage> Game<S> {
    /// A card as the GM's ask shows it, by its name as the GM reads it.
    fn card_shown(&self, id: EntityId) -> CardShown {
        let eval = self.eval();
        let image = self
            .world
            .entity(id)
            .and_then(|e| e.definition.as_deref())
            .and_then(|d| self.game.definition(d))
            .and_then(|d| d.image.clone());
        CardShown {
            id,
            name: match self.timeline.removed_name(id) {
                Some(name) if self.world.entity(id).is_none() => name.to_string(),
                _ => eval.name_or_error(id),
            },
            description: eval.description(id).unwrap_or_default(),
            image,
        }
    }
}

impl TickRun<'_> {
    /// The GM's own ask of each of `on`: asked secretly, each is answered
    /// at once by the GM; one nobody plays is answered by the rules at
    /// once; the rest wait for their players, as for any ask.
    pub(super) fn run_gm_asking(
        &mut self,
        name: &str,
        on: &[EntityId],
        values: &BTreeMap<String, Value>,
        secret: bool,
        entry: u64,
    ) -> Result<(), Halt> {
        let game = self.game;
        let Some(gm) = gm_ask(name, values) else {
            return Ok(());
        };
        let actor = Actor::Ask(name.to_string());
        let mut asking = Asking {
            entry,
            ask: name.to_string(),
            values: values.clone(),
            open: Vec::new(),
            answers: Vec::new(),
        };
        for id in on {
            if secret {
                self.answer_gm(&gm, &asking, *id, Answerer::Gm, &Actor::Gm)?;
                continue;
            }
            if !super::asks::answered_by_rules(game, &self.world, *id) {
                let question = gm.question(game, &self.world);
                let opened = EntryKind::AskOpened {
                    ask: name.to_string(),
                    question: question.clone(),
                };
                let at = self.push(&actor, Some(entry), Some(*id), opened);
                asking.open.push(OpenAsk {
                    entity: *id,
                    question,
                    opened: at,
                });
                continue;
            }
            self.answer_gm(&gm, &asking, *id, Answerer::Rules, &Actor::Rules)?;
        }
        if !asking.open.is_empty() {
            self.world.asks.push(asking);
        }
        Ok(())
    }

    /// An answer to the GM's own ask, for `id`: the roll, which its player
    /// throws with their own dice where they chose to, and its line, seen
    /// as the ask says.
    pub(super) fn answer_gm(
        &mut self,
        gm: &GmAsk,
        asking: &Asking,
        id: EntityId,
        by: Answerer,
        acted: &Actor,
    ) -> Result<(), Halt> {
        let game = self.game;
        let answered = EntryKind::AskAnswered {
            ask: asking.ask.clone(),
            asked: asking.entry,
            by,
            inputs: crate::world::Inputs::new(),
        };
        let cause = self.push(acted, Some(asking.entry), Some(id), answered);
        let actor = Actor::Ask(asking.ask.to_string());
        let _source = crate::budget::source(&actor);
        self.step()?;
        let said = match &gm.what {
            AskFor::Dice { dice } => {
                let r = gm_roll(dice, None, &gm.reason);
                let record = self.roll(&r, &Scope::of_self(Some(id)), &actor, cause, Some(id))?;
                format!(" rolls {dice}: {}.", faces_and_total(&record))
            }
            AskFor::Table { table } => {
                let Some(def) = game.table(table) else {
                    return Err(Halt::from(crate::eval::EvalError::new(
                        None,
                        format!("there is no table `{table}`"),
                    )));
                };
                let dice = def.dice.clone().unwrap_or_default();
                let r = gm_roll(&dice, Some(table), &gm.reason);
                let record = self.roll(&r, &Scope::of_self(Some(id)), &actor, cause, Some(id))?;
                let row = record
                    .table
                    .as_ref()
                    .map_or(String::new(), |t| t.said.clone());
                let stop = if row.is_empty() || row.ends_with(['.', '!', '?']) {
                    ""
                } else {
                    "."
                };
                format!(
                    " rolls on {}: {}. {row}{stop}",
                    crate::entry_text::table_name(game, table),
                    record.total
                )
            }
            AskFor::Card { deck, container } => {
                let name = deck_name(game, &self.world, *deck, container);
                match self.draw_onto_discard(*deck, container, &actor, cause)? {
                    Some(card) => format!(" draws {} from {name}.", self.name_of(card)),
                    None => format!(" finds {name} empty."),
                }
            }
        };
        let line = vec![
            Segment::Entity(id),
            Segment::Text(said.trim_end().to_string()),
        ];
        let message = match gm.seen {
            SeenBy::Player => vec![Segment::Told(id, line)],
            SeenBy::Everyone | SeenBy::Gm => line,
        };
        self.push(
            &actor,
            Some(cause),
            Some(id),
            EntryKind::Message { message },
        );
        self.process()
    }
}

/// A roll of `dice`, or on `table`, with the reason as what the player
/// reads it as when they throw it by hand. It has no tags, so no one's
/// roll modifiers count, and nothing it beats.
fn gm_roll(dice: &str, table: Option<&str>, reason: &str) -> RollDef {
    let span = None;
    RollDef {
        name: "roll".into(),
        label: (!reason.is_empty()).then(|| reason.to_string()),
        dice: Some(Expr::new(ExprKind::String(dice.to_string()), span)),
        terms: Vec::new(),
        table: table.map(str::to_string),
        tags: Vec::new(),
        tags_expr: None,
        opposed_by: None,
        opposed_dice: None,
        against: None,
        when: None,
        succeeds: None,
        margin: None,
        outcome: None,
        grades: Vec::new(),
        extras: Vec::new(),
        span,
    }
}

/// A roll's total, after its faces where it threw more than one die, e.g.
/// "7", or "3 and 5, 8 in all".
fn faces_and_total(record: &RollRecord) -> String {
    let own: Vec<String> = record
        .dice
        .iter()
        .filter(|d| d.source.is_none() && d.kept)
        .map(|d| d.face.to_string())
        .collect();
    if own.len() > 1 {
        format!("{}, {} in all", own.join(" and "), record.total)
    } else {
        record.total.to_string()
    }
}
