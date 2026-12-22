//! The Event Log and the Timeline, read back.

use std::collections::BTreeMap;

use super::{Game, GameError, HALTED_FOR_PLAYERS};
use crate::eval::Scope;
use crate::reading::Reading;
use crate::storage::Storage;
use crate::timeline::{Answerer, Entry, EntryKind, Lifecycle, Segment, StatusEnd, TurnEntry};
use crate::view::Viewer;
use crate::words::possessive;
use crate::world::{EntityId, Value};
use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::dice::Term;

impl<S: Storage> Game<S> {
    /// The entity an instance is on, and its status, if `id` is one, from
    /// the Timeline, so it is known after the instance has gone.
    pub(crate) fn instance_of(&self, id: EntityId) -> Option<(EntityId, &str)> {
        self.timeline.instance_of(id)
    }
    /// Who a change happened to, which stays the same as forms come and go:
    /// the entity's own name, with the status's label if its instance held
    /// the value, e.g. `Uugh (Sheep)`.
    pub(crate) fn logged_name(&self, id: EntityId) -> String {
        let eval = self.eval();
        let Some((target, status)) = self.instance_of(id) else {
            return self
                .reading()
                .gone_name(id)
                .unwrap_or_else(|| eval.own_name(id));
        };
        let name = self
            .reading()
            .gone_name(target)
            .unwrap_or_else(|| eval.own_name(target));
        match self.game.status(status) {
            Some(def) => {
                let scope = Scope::of_self(Some(target));
                let label = eval.text(&def.label, &scope);
                format!("{name} ({})", label.unwrap_or_else(|_| def.name.clone()))
            }
            None => name,
        }
    }
    /// The Event Log since the scenario last started, e.g. for the log panel,
    /// so a restarted game does not show the old game's log.
    pub fn event_log_since_restart(&self) -> Vec<String> {
        self.event_log_since_restart_for(Viewer::everything())
    }
    /// `event_log_since_restart`, as `viewer` reads it.
    pub fn event_log_since_restart_for(&self, viewer: Viewer) -> Vec<String> {
        let start = self.timeline.last_restart().unwrap_or(0);
        self.event_log_after_for(start, viewer)
    }
    /// The Event Log: action and event messages, and changes to `logged`
    /// attributes, as text.
    pub fn event_log(&self) -> Vec<String> {
        self.event_log_after_for(0, Viewer::everything())
    }
    /// The Event Log from the entries after entry `after`, e.g. what a client
    /// has not seen yet.
    pub fn event_log_after(&self, after: u64) -> Vec<String> {
        self.event_log_after_for(after, Viewer::everything())
    }
    /// The Event Log after entry `after`, as `viewer` reads it.
    pub fn event_log_after_for(&self, after: u64, viewer: Viewer) -> Vec<String> {
        match self.timeline.after(after, &self.storage) {
            Ok(entries) => self.log_lines(entries.iter(), viewer),
            Err(e) => vec![unread(&e, viewer)],
        }
    }
    /// One page of the Event Log after entry `after`, as `viewer` reads it:
    /// the lines of `limit` entries `viewer` may know of, the first after
    /// `after`, or the last if `newest`. With them, where to read on from
    /// (as an entry's number `viewer` is told, for `entry_seen_as`), if
    /// there are more after the page. `newest` leaves none after it.
    pub fn event_log_page_for(
        &self,
        after: u64,
        viewer: Viewer,
        limit: usize,
        newest: bool,
    ) -> (Vec<String>, Option<u64>) {
        // What is shown to some seats alone is secret, and still theirs to
        // read, as `log_lines` says
        let known = |e: &&Entry| {
            viewer.gm || matches!(e.kind, EntryKind::Shown { .. }) || !self.secret_entry(e.id)
        };
        // Read only as far as the page goes, from the end for the newest,
        // a page of the file at a time once those held run out
        let mut failed = None;
        let mut read = |e: Result<_, crate::storage::StorageError>| match e {
            Ok(e) => Some(e),
            Err(e) => {
                failed = Some(e);
                None
            }
        };
        let (page, more) = if newest {
            let mut page: Vec<_> = self
                .timeline
                .back(&self.storage)
                .map_while(&mut read)
                .take_while(|e| e.id > after)
                .filter(|e| known(&&**e))
                .take(limit)
                .collect();
            page.reverse();
            (page, false)
        } else {
            let mut page: Vec<_> = self
                .timeline
                .on_from(after, &self.storage)
                .map_while(&mut read)
                .filter(|e| known(&&**e))
                .take(limit.saturating_add(1))
                .collect();
            let more = page.len() > limit;
            page.truncate(limit);
            (page, more)
        };
        let next = page
            .last()
            .filter(|_| more)
            .map(|e| self.seen_entry(e.id, viewer));
        let mut lines = self.log_lines(page.iter().map(|e| &**e), viewer);
        if let Some(e) = failed {
            lines.insert(0, unread(&e, viewer));
        }
        (lines, next)
    }
    /// The Timeline entries after entry `after`, in order. `0` gives them
    /// all, read from where the world is stored for those it does not hold.
    pub fn timeline_after(&self, after: u64) -> Result<std::borrow::Cow<'_, [Entry]>, GameError> {
        Ok(self.timeline.after(after, &self.storage)?)
    }
    /// Up to `limit` of the Timeline's entries after entry `after`, in
    /// order, read from where the world is stored for those it does not
    /// hold, and whether there are more after them.
    pub fn timeline_page(&self, after: u64, limit: usize) -> Result<(Vec<Entry>, bool), GameError> {
        let mut page = self
            .timeline
            .on_from(after, &self.storage)
            .take(limit.saturating_add(1))
            .map(|e| e.map(crate::entries::EntryRef::into_owned))
            .collect::<Result<Vec<_>, _>>()?;
        let more = page.len() > limit;
        page.truncate(limit);
        Ok((page, more))
    }
    fn secrets(&self) -> std::cell::Ref<'_, crate::timeline::Secrets> {
        self.reading().secrets()
    }
    /// An entry's number, as `viewer` is told it: those only the GM may know
    /// of are not counted, so nobody else can tell one was recorded.
    pub fn seen_entry(&self, id: u64, viewer: Viewer) -> u64 {
        self.reading().seen_entry(id, viewer)
    }
    /// The entry a number from `seen_entry` stands for, to read on from.
    pub fn entry_seen_as(&self, number: u64, viewer: Viewer) -> u64 {
        self.reading().entry_seen_as(number, viewer)
    }
    /// Whether only the GM may know of the entry `id`: one such as a
    /// trigger firing, or what the GM ran secretly worked out (see Secret rolls in docs/engine/visibility.md).
    pub fn secret_entry(&self, id: u64) -> bool {
        self.reading().secret_entry(id)
    }
    /// A tick's number, as `viewer` is told it.
    pub fn seen_tick(&self, tick: u64, viewer: Viewer) -> u64 {
        if viewer.gm {
            return tick;
        }
        self.secrets().tick(tick)
    }
    /// Whether the entry's subject is on a map, and the viewer's character
    /// on another. The GM, and a viewer whose character is on no map, are
    /// where everything is. An entry says where they were as it was
    /// recorded, and a viewer who was no seat's then is told nothing of a
    /// map; one recorded before that was kept is read by where they are now.
    fn on_another_map(&self, e: &Entry, viewer: Viewer) -> bool {
        if viewer.gm {
            return false;
        }
        if let (Some(apart), Some(c)) = (&e.apart, viewer.character) {
            if apart.contains(&c) {
                return true;
            }
            if e.present.contains(&c) {
                return false;
            }
            // Neither: not yet a seat or in one as it was recorded, so not
            // there to be told. What happened on a map is not theirs to
            // read, wherever they are now (a late joiner moving to that map
            // does not read what it held before they came)
            if e.subject()
                .and_then(|s| self.world.map_of(&self.game, s))
                .is_some()
            {
                return true;
            }
        }
        let map_of = |id: EntityId| self.world.map_of(&self.game, id);
        let mine = viewer.character.and_then(map_of);
        let there = e.subject().and_then(map_of);
        matches!((mine, there), (Some(mine), Some(there)) if mine != there)
    }
    /// What a player asked the GM for, in words, e.g. "Check (Insight)".
    fn request_words_of(&self, ask: &str, values: &BTreeMap<String, Value>) -> String {
        match self.game.ask(ask) {
            Some(def) => super::ask_requests::request_words(&self.eval(), def, values),
            None => ask.to_string(),
        }
    }
    /// A line about an ask of `target`, if `viewer` can see it.
    fn ask_line(
        &self,
        target: Option<EntityId>,
        viewer: Viewer,
        line: impl FnOnce(String) -> String,
    ) -> Option<String> {
        let id = target.filter(|id| self.can_see(*id, viewer))?;
        Some(line(self.render_for(&vec![Segment::Entity(id)], viewer)))
    }
    pub(super) fn log_lines<'e>(
        &self,
        entries: impl IntoIterator<Item = &'e Entry>,
        viewer: Viewer,
    ) -> Vec<String> {
        let mut out = Vec::new();
        // The lines of statuses which ended, to fill once each is gathered
        // with the others of its cause: (cause, how, label), where its line
        // is in `out`, and its holders
        let mut endings: Vec<EndingLine> = Vec::new();
        // The entries the viewer's own character set going: an action of
        // theirs, and whatever it caused, entries coming after their causes
        let mut theirs = std::collections::BTreeSet::new();
        for e in entries {
            let caused_by_them = !viewer.gm
                && (e.cause.is_some_and(|cause| theirs.contains(&cause))
                    || (matches!(e.kind, EntryKind::Action { .. })
                        && e.target.is_some()
                        && e.target == viewer.character));
            if caused_by_them {
                theirs.insert(e.id);
            }
            // Told to those it is shown to alone, so before what is secret.
            // The module shows no pictures.
            #[cfg(not(target_arch = "wasm32"))]
            if let EntryKind::Shown { label, to, .. } = &e.kind {
                if viewer.gm || self.seat_of(viewer).is_some_and(|seat| to.includes(seat)) {
                    out.push(format!("The GM shows a picture: {label}."));
                }
                continue;
            }
            if !viewer.gm && self.secret_entry(e.id) {
                continue;
            }
            // What happens on a map where none of the viewer's characters are
            // is not in their Log: a skeleton's turn in the temple is no news
            // in the yard (see Visibility in docs/engine/visibility.md). Crossing between maps
            // is seen from where it starts, so it is told; and what the
            // viewer's own action caused there is theirs to know, as a mouse
            // on the table top hears the cat below stir at its squeak.
            if !caused_by_them
                && !matches!(
                    e.kind,
                    EntryKind::SiteEntered { .. } | EntryKind::SiteLeft { .. }
                )
                && self.on_another_map(e, viewer)
            {
                continue;
            }
            match &e.kind {
                EntryKind::Message { message } => {
                    let said = self.render_for(message, viewer);
                    // Nothing is left of words for the GM alone, or for the
                    // GM and another player
                    let kept = |s: &Segment| matches!(s, Segment::Gm(_) | Segment::Told(..));
                    if !said.is_empty() || !message.iter().any(kept) {
                        out.push(said);
                    }
                }
                // A roll of a kind the game logs, with its dice (see Rolls in
                // the Event Log in docs/engine/timeline.md)
                EntryKind::Roll { name, record, .. }
                    if record
                        .tags
                        .iter()
                        .any(|t| self.game.system.log_rolls.contains(t)) =>
                {
                    let who = e
                        .target
                        .map(|id| self.render_for(&vec![Segment::Entity(id)], viewer));
                    // The turns' own roll says what it is for, "for
                    // initiative", as nothing else in the line does
                    let for_what = self
                        .game
                        .system
                        .turns
                        .as_ref()
                        .filter(|t| t.roll.name == *name)
                        .and_then(|t| t.roll.label.as_deref());
                    out.push(roll_line(who.as_deref(), for_what, record, &self.game));
                }
                EntryKind::Turn {
                    what: TurnEntry::Started { who },
                } if who.len() == 1 => {
                    // Said as one message, so what is unseen reads as "An
                    // unseen creature's turn", not "Something's turn"
                    let turn = vec![Segment::Entity(who[0]), Segment::Text("'s turn.".into())];
                    out.push(self.render_for(&turn, viewer));
                }
                // Going into a site and coming out, as those seen moving
                // (see Sites in docs/dsl/maps.md)
                EntryKind::SiteEntered {
                    to: place, with, ..
                }
                | EntryKind::SiteLeft {
                    map: place, with, ..
                } => {
                    let Some(first) = e.target else {
                        continue;
                    };
                    let seen: Vec<EntityId> = std::iter::once(first)
                        .chain(with.iter().copied())
                        .filter(|id| self.can_see(*id, viewer))
                        .collect();
                    let Some((who, rest)) = seen.split_first() else {
                        continue;
                    };
                    let name = |id: EntityId| self.render_for(&vec![Segment::Entity(id)], viewer);
                    let rest: Vec<String> = rest.iter().map(|id| name(*id)).collect();
                    let with = if rest.is_empty() {
                        String::new()
                    } else {
                        format!(", with {}", crate::entry_text::and_list(&rest))
                    };
                    let how = if matches!(e.kind, EntryKind::SiteEntered { .. }) {
                        "went into"
                    } else {
                        "came out onto"
                    };
                    out.push(format!("{} {how} {}{with}.", name(*who), self.name(*place)));
                }
                // The GM refused an action asked out of turn, which its player
                // is told (see Accommodating players in docs/engine/gm.md)
                EntryKind::Turn {
                    what: TurnEntry::Refused { who, action },
                } => {
                    let label = self
                        .game
                        .action(action)
                        .map_or_else(|| action.clone(), |a| self.action_label(a, Some(*who)));
                    let name = vec![Segment::Entity(*who)];
                    out.push(format!(
                        "The GM did not allow {} {label}.",
                        possessive(&self.render_for(&name, viewer))
                    ));
                }
                // A fight ending, as the start of it is said (see
                // Encounters in docs/engine/turns.md)
                EntryKind::Turn {
                    what: TurnEntry::Finished,
                } if self
                    .game
                    .system
                    .turns
                    .as_ref()
                    .is_some_and(|t| t.mode == charming_rpg_dsl::model::TurnMode::Encounter) =>
                {
                    out.push("The encounter ends.".into());
                }
                EntryKind::AttributeChanged {
                    attribute,
                    before,
                    after,
                    logged: true,
                    held_from,
                } => {
                    // A value an instance holds is its target's to show.
                    let subject = e
                        .target
                        .map(|id| self.instance_of(id).map_or(id, |(t, _)| t));
                    let shown = subject.is_none_or(|id| {
                        let def = self
                            .world
                            .entity(id)
                            .and_then(|x| self.game.attribute(&x.entity_type, attribute));
                        self.can_see(id, viewer)
                            && self.sees_attribute(def.and_then(|a| a.visible.as_ref()), id, viewer)
                            && self.sees(def.and_then(|a| a.logged_to.as_ref()), id, viewer)
                    });
                    // A value which did not change is not said, though the
                    // Timeline has it
                    if !shown || before == after {
                        continue;
                    }
                    let eval = self.eval();
                    let who = e.target.map(|id| self.logged_name(id));
                    let who = who.unwrap_or_default();
                    // The attribute's label, as on the sheet, e.g. "Life" for LIF.
                    let label = subject
                        .and_then(|id| self.world.entity(id))
                        .and_then(|x| self.game.attribute(&x.entity_type, attribute))
                        .and_then(|a| a.label.clone())
                        .unwrap_or_else(|| attribute.clone());
                    // Said as a sentence, "Brannoc's hit points went from 31
                    // to 20.", the label in lower case unless it is an
                    // acronym, e.g. "HP"
                    let mut chars = label.chars();
                    let label = match (chars.next(), chars.next()) {
                        (Some(first), second) if !second.is_some_and(char::is_uppercase) => {
                            first.to_lowercase().chain(label.chars().skip(1)).collect()
                        }
                        _ => label,
                    };
                    let subject_words = if who.is_empty() {
                        let mut c = label.chars();
                        c.next().map_or(String::new(), |f| {
                            f.to_uppercase().chain(c).collect::<String>()
                        })
                    } else {
                        format!("{} {label}", possessive(&who))
                    };
                    // Said as the GM's, where the GM's edit changed it, to those who
                    // may see the value (see GM edits in docs/engine/gm.md)
                    let (set, went) = if self.made_by_edit(e) {
                        ("The GM set ", "from")
                    } else {
                        ("", "went from")
                    };
                    out.push(format!(
                        "{set}{subject_words} {went} {} to {}{}.",
                        eval.value_text(before),
                        eval.value_text(after),
                        held_text(*held_from, after)
                    ));
                }
                // A clock, to those who see it (see Clocks in MVP36.md)
                EntryKind::ClockChanged {
                    clock,
                    before,
                    after,
                } => {
                    let Some(def) = self.game.clock(clock) else {
                        continue;
                    };
                    let eval = self.eval();
                    let looking = viewer.character.map_or(Value::Null, Value::Entity);
                    let scope = Scope::new().with("viewer", looking);
                    let seen = viewer.gm
                        || def
                            .visible
                            .as_ref()
                            .is_some_and(|v| eval.condition(v, &scope).unwrap_or(false));
                    if !seen {
                        continue;
                    }
                    let label = eval
                        .text(&def.label, &scope)
                        .unwrap_or_else(|_| clock.clone());
                    let segments = eval
                        .eval(&def.segments, &scope)
                        .map(|v| eval.value_text(&v))
                        .unwrap_or_default();
                    out.push(format!("{label} {before} -> {after} of {segments}"));
                }
                EntryKind::Lifecycle {
                    what: Lifecycle::Restarted,
                } => out.push("(The scenario starts again.)".into()),
                EntryKind::Undone { first, last, .. } => {
                    out.extend(self.undo_line(*first, *last, viewer));
                }
                EntryKind::ChapterStarted { chapter, name, .. } => {
                    out.push(format!("(Chapter {chapter}: {name})"))
                }
                // Said to all, as the Event Log is what a table's Discord
                // channel is posted (see Sessions in docs/engine/seats.md)
                EntryKind::SessionStarted { session, .. } => out.push(format!(
                    "(Session {session} of {} has started.)",
                    self.game.scenario.name
                )),
                EntryKind::SessionEnded { session, .. } => out.push(format!(
                    "(Session {session} of {} has ended.)",
                    self.game.scenario.name
                )),
                // The reason may name what a player cannot see, or quote
                // the GM's rules, so only the GM is told it (see Errors
                // while running in docs/engine/ticks.md)
                EntryKind::Halted { reason } if viewer.gm => out.push(format!("Error: {reason}")),
                EntryKind::Halted { .. } => out.push(format!("Error: {HALTED_FOR_PLAYERS}")),
                // Said where the target can be seen (see Immunity in docs/dsl/statuses.md).
                EntryKind::StatusRefused { reason, .. }
                    if e.target.is_none_or(|t| self.can_see(t, viewer)) =>
                {
                    out.push(reason.clone());
                }
                // What the GM asks, to whoever can see who is asked (see
                // Asks in docs/dsl/asks.md)
                EntryKind::AskOpened { question, .. } => {
                    out.extend(self.ask_line(e.target, viewer, |who| {
                        format!("The GM asks {who}: {}", self.render_for(question, viewer))
                    }));
                }
                EntryKind::AskSkipped { reason, .. } => {
                    out.extend(self.ask_line(e.target, viewer, |who| {
                        format!("({who} is not asked: {})", self.render_for(reason, viewer))
                    }));
                }
                EntryKind::AskWithdrawn { .. } => {
                    out.extend(self.ask_line(e.target, viewer, |who| {
                        format!("(The GM no longer asks {who}.)")
                    }));
                }
                // A player asks the GM for a roll, and the GM may not (see
                // Asks a player may ask for in docs/dsl/asks.md)
                EntryKind::AskRequested { ask, values, note } => {
                    let what = self.request_words_of(ask, values);
                    let note = if note.is_empty() {
                        String::new()
                    } else {
                        format!(": {note}")
                    };
                    out.extend(self.ask_line(e.target, viewer, |who| {
                        format!("{who} asks the GM for {what}{note}.")
                    }));
                }
                EntryKind::AskRequestAnswered {
                    ask,
                    approved: false,
                    reason,
                    ..
                } => {
                    let what = super::ask_label(&self.game, ask);
                    let reason = if reason.is_empty() {
                        ".".to_string()
                    } else {
                        format!(": {reason}")
                    };
                    out.extend(self.ask_line(e.target, viewer, |who| {
                        format!("(The GM does not ask {who} for {what}{reason})")
                    }));
                }
                // The GM rolled or entered a player's dice for them (see
                // Real dice in docs/engine/randomness.md).
                EntryKind::Answered {
                    by: Answerer::Gm,
                    faces,
                    generator,
                    ..
                } if !faces.is_empty() || *generator => {
                    let who: Vec<Segment> = e.target.map(Segment::Entity).into_iter().collect();
                    let who = self.render_for(&who, viewer);
                    out.push(if *generator {
                        format!("(The GM rolled for {who}.)")
                    } else {
                        format!("(The GM entered {} dice.)", possessive(&who))
                    });
                }
                // The player sees what the GM decided for them (see Acting
                // for a player in docs/features/visibility.md).
                EntryKind::Answered {
                    reaction,
                    yes,
                    by: Answerer::Gm,
                    ..
                } => {
                    let seen = e.target.is_none_or(|id| self.can_see(id, viewer));
                    // As words, `tactical_mind` as "tactical mind", never as the
                    // game keys it
                    let reaction = if seen {
                        self.reaction_answered(reaction, e.cause, viewer)
                    } else {
                        "a reaction".to_string()
                    };
                    let who: Vec<Segment> = e.target.map(Segment::Entity).into_iter().collect();
                    out.push(format!(
                        "(GM answered {} for {}: {reaction})",
                        if *yes { "yes" } else { "no" },
                        self.render_for(&who, viewer)
                    ))
                }
                // What the GM's edit gave to a character or took from one,
                // or put on or off it: an edit sets nothing off, so no game
                // message says it. Said to those who see both (see GM edits
                // in docs/engine/gm.md).
                EntryKind::Moved {
                    from,
                    from_holder,
                    to,
                    to_holder,
                    to_at,
                    ..
                } if self.made_by_edit(e) => {
                    let Some(item) = e.target else {
                        continue;
                    };
                    // A seat's character the GM set down on a map, which its
                    // player is told, as the map moved it with no word
                    if let (Some(map), None, None, Some(at)) = (to, to_holder, from_holder, to_at) {
                        out.extend(self.placed_line(item, *map, *at, viewer));
                        continue;
                    }
                    let line = match (to, to_holder, from, from_holder) {
                        (Some(to), Some(_), from, _) if Some(*to) != *from => {
                            Some(("gave", *to, item))
                        }
                        (to, _, Some(from), Some(_)) if to.as_ref() != Some(from) => {
                            Some(("took", *from, item))
                        }
                        _ => None,
                    };
                    if let Some((how, owner, item)) = line
                        && self.can_see(owner, viewer)
                        && self.can_see(item, viewer)
                    {
                        let (owner, item) = (
                            self.render_for(&vec![Segment::Entity(owner)], viewer),
                            self.render_for(&vec![Segment::Entity(item)], viewer),
                        );
                        out.push(if how == "gave" {
                            format!("The GM gave {owner} {item}.")
                        } else {
                            format!("The GM took {item} from {owner}.")
                        });
                    }
                }
                EntryKind::StatusStarted { status, .. } if self.made_by_edit(e) => {
                    out.extend(self.status_line("put", "on", status, e.target, viewer));
                }
                EntryKind::StatusEnded {
                    status,
                    how: StatusEnd::Gm,
                    ..
                } if self.made_by_edit(e) => {
                    out.extend(self.status_line("took", "off", status, e.target, viewer));
                }
                // A status which a rule, an action or a trigger ended, as
                // Dispel Magic ends Mage Armor or a broken concentration
                // ends Spirit Guardians, or which ran out, was replaced,
                // had its charges used or left its zone, is said, as no
                // game message does it for every way it can end (a status
                // taken off by hand is the GM's line above). Those it
                // says nothing of: one gone with its entity, library,
                // chapter or house rules, whose own lines say so, or one
                // an item stopped giving. One cause's endings of a status
                // are one line, naming each holder, so a rest which ends
                // the same status on a whole party does not flood the Log
                // (a rule's own ending is a line to each holder).
                EntryKind::StatusEnded { status, how, .. }
                    if !self.made_by_edit(e) && said_ending(*how).is_some() =>
                {
                    let Some((label, on)) = self.status_label_and_target(status, e.target, viewer)
                    else {
                        continue;
                    };
                    // A rule's own ending is a line to each holder, as it
                    // has been said
                    if said_ending(*how) == Some("") {
                        out.push(format!("{label} ends on {on}."));
                        continue;
                    }
                    let key = (e.cause, *how, label);
                    match endings.iter_mut().find(|(k, _, _)| *k == key) {
                        Some((_, _, holders)) => {
                            if !holders.contains(&on) {
                                holders.push(on);
                            }
                        }
                        None => {
                            endings.push((key, out.len(), vec![on]));
                            out.push(String::new());
                        }
                    }
                }
                _ => {}
            }
        }
        for ((_, how, label), at, holders) in endings {
            let why = said_ending(how).unwrap_or_default();
            out[at] = format!("{label} ends on {}: {why}.", list_of(&holders));
        }
        out
    }
    /// "The GM placed Tuck in the sack store." to those who see a character
    /// in a seat which the GM's edit put on a cell of a map, in the region
    /// which covers the cell, as a viewer may see it, else on the map by its
    /// name. Anything else the GM places is on the map for all to see.
    fn placed_line(
        &self,
        who: EntityId,
        map: EntityId,
        at: charming_rpg_dsl::geometry::Point,
        viewer: Viewer,
    ) -> Option<String> {
        if !self.world.seats().contains(&who) || !self.can_see(who, viewer) {
            return None;
        }
        let held = self.world.maps.get(&map)?;
        let measure = charming_rpg_dsl::geometry::Measure {
            grid: held.def.grid,
            diagonals: self.game.diagonals(),
        };
        let region = held
            .def
            .regions
            .iter()
            .filter(|r| viewer.gm || r.visible)
            .find(|r| crate::maps::regions_at(&measure, std::slice::from_ref(r), at).len() == 1)
            .map(|r| r.label.clone().unwrap_or_else(|| r.name.replace('_', " ")));
        let on = self.render_for(&vec![Segment::Entity(who)], viewer);
        Some(match region {
            Some(region) => format!("The GM placed {on} in {region}."),
            None => format!("The GM placed {on} on {}.", self.name(map)),
        })
    }
    /// Whether the entry was caused by the GM's edit, which is for all to
    /// read: one kept from players (an edit of a trigger) is not.
    fn made_by_edit(&self, e: &Entry) -> bool {
        e.cause
            .and_then(|cause| self.timeline.get(cause, &self.storage).ok().flatten())
            .is_some_and(|c| {
                matches!(
                    c.kind,
                    EntryKind::Edited {
                        secret: false,
                        by: None,
                        ..
                    }
                )
            })
    }
    /// "The GM put Hungry on Nettle." to those who see its target, in the
    /// status's label as it reads on it.
    fn status_line(
        &self,
        verb: &str,
        preposition: &str,
        status: &str,
        target: Option<EntityId>,
        viewer: Viewer,
    ) -> Option<String> {
        let (label, on) = self.status_label_and_target(status, target, viewer)?;
        Some(format!("The GM {verb} {label} {preposition} {on}."))
    }

    /// A status's label and its target's name, for a line about it, if the
    /// viewer may see both.
    fn status_label_and_target(
        &self,
        status: &str,
        target: Option<EntityId>,
        viewer: Viewer,
    ) -> Option<(String, String)> {
        let target = target.filter(|t| self.can_see(*t, viewer))?;
        // A status of a kind a viewer may not see is not told them
        let def = self.game.status(status)?;
        if !self.sees_attribute(def.visible.as_ref(), target, viewer) {
            return None;
        }
        let label = self
            .eval()
            .text(&def.label, &Scope::of_self(Some(target)))
            .unwrap_or_else(|_| status.to_string());
        let on = self.render_for(&vec![Segment::Entity(target)], viewer);
        Some((label, on))
    }
}

impl<'a> Reading<'a> {
    fn secrets(&self) -> std::cell::Ref<'a, crate::timeline::Secrets> {
        let secrets: &'a std::cell::RefCell<crate::timeline::Secrets> = self.secrets;
        secrets.borrow_mut().catch_up(self.timeline.held());
        secrets.borrow()
    }

    /// An entry's number, as `viewer` is told it: those only the GM may know
    /// of are not counted, so nobody else can tell one was recorded.
    pub fn seen_entry(&self, id: u64, viewer: Viewer) -> u64 {
        if viewer.gm {
            return id;
        }
        self.secrets().entry(id)
    }

    /// Whether only the GM may know of the entry `id`.
    pub fn secret_entry(&self, id: u64) -> bool {
        self.secrets().secret(id)
    }

    /// The entry a number from `seen_entry` stands for, to read on from.
    pub fn entry_seen_as(&self, number: u64, viewer: Viewer) -> u64 {
        if viewer.gm {
            return number;
        }
        self.secrets().real_entry(number)
    }
}

/// A line of the Event Log saying the entries before it could not be read
/// from where the world is stored: why, to the GM, as it may name a file.
/// A line of statuses which ended: (cause, how, label), where its line is in
/// the Log, and its holders.
type EndingLine = ((Option<u64>, StatusEnd, String), usize, Vec<String>);

/// What the Log says of why a status ended, if it says that it ended: empty
/// for a rule's own ending, as the game's words say why.
fn said_ending(how: StatusEnd) -> Option<&'static str> {
    Some(match how {
        StatusEnd::Effect | StatusEnd::Until | StatusEnd::EndsOn => "",
        StatusEnd::Lasts => "it runs out",
        StatusEnd::Replaced => "it started again",
        StatusEnd::Group => "another in its group replaced it",
        StatusEnd::Used => "its charges are used up",
        StatusEnd::Sustain => "it is no longer kept up",
        StatusEnd::Left => "it left its zone",
        StatusEnd::Gm
        | StatusEnd::Removed
        | StatusEnd::Library
        | StatusEnd::Chapter
        | StatusEnd::Layers
        | StatusEnd::Ungiven => return None,
    })
}

/// "A", "A and B", "A, B and C".
fn list_of(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

fn unread(e: &crate::storage::StorageError, viewer: Viewer) -> String {
    if viewer.gm {
        format!("(The Timeline could not be read: {e}.)")
    } else {
        "(The Event Log could not be read.)".into()
    }
}

/// What a change held to an attribute's `max` or `min` says of it, e.g.
/// " (held at 10)": the Timeline keeps what was asked for (see An attribute's
/// `max` and `min` in MVP36.md).
pub(crate) fn held_text(held_from: Option<Decimal>, after: &Value) -> String {
    match (held_from, after) {
        (Some(_), Value::Number(n)) => format!(" (held at {n})"),
        _ => String::new(),
    }
}

/// A roll as the Event Log says it, in words: who rolled, what with, each
/// die's face, those kept if any were not, and what was added and where from,
/// e.g. "Wren rolls with advantage: 12 and 7, 12 kept." or "Wren rolls 1d6:
/// 3, + 7 (Sneak Attack, 2d6), 10 in all." Dice shorthand such as `kh1`, and
/// the names the program gives a modifier, stay for Explain.
fn roll_line(
    who: Option<&str>,
    for_what: Option<&str>,
    record: &crate::timeline::RollRecord,
    game: &charming_rpg_dsl::model::GameDefinition,
) -> String {
    // The roll's own dice only: what a modifier added is said apart
    let own: Vec<&crate::timeline::DieRecord> =
        record.dice.iter().filter(|d| d.source.is_none()).collect();
    let faces: Vec<String> = own.iter().map(|d| d.face.to_string()).collect();
    let mut said = faces.join(" and ");
    if own.iter().any(|d| !d.kept) {
        let kept: Vec<String> = own
            .iter()
            .filter(|d| d.kept)
            .map(|d| d.face.to_string())
            .collect();
        said.push_str(&format!(", {} kept", kept.join(" and ")));
    }
    // Dice a modifier's `maximise` counted at their highest (see A roll's
    // dice maximised in docs/dsl/rolls.md): what was thrown, as it was
    let thrown: Vec<String> = own
        .iter()
        .filter_map(|d| d.maximised_from)
        .map(|f| f.to_string())
        .collect();
    if !thrown.is_empty() {
        said.push_str(&format!(
            ", counted at the most (rolled {})",
            thrown.join(" and ")
        ));
    }
    let added: Vec<String> = record
        .steps
        .iter()
        .filter(|s| s.kind == crate::timeline::RollStepKind::Added)
        .map(|s| {
            // A modifier is named by what holds it, e.g. the status's name
            let from = if s.source.starts_with("roll modifier ") {
                s.source
                    .rsplit_once(" on ")
                    .map_or(s.source.as_str(), |(_, on)| on)
            } else {
                s.source
                    .rsplit_once(" by ")
                    .map_or(s.source.as_str(), |(_, by)| by)
            };
            let (amount, dice) = added_words(&s.detail);
            // The roll's own named term, a procedure's `bonus` of 5, is no
            // modifier: it is said by its amount and dice, not its name or
            // the program's name for where it was written
            let own_term = !s.source.contains("roll modifier ") && !s.source.contains(" by ");
            let (amount, dice, from) = if own_term {
                let amount = last_word(amount);
                let dice = dice.map(last_word).filter(|d| d.contains('d'));
                (amount, dice, None)
            } else if who == Some(from) {
                // What the roller's own sheet adds, such as Initiative's
                // Dexterity, is not named for the roller: "+ 3", not "+ 3 (Wren)"
                (amount, dice, None)
            } else {
                (amount, dice, Some(from))
            };
            let (sign, amount) = match amount.strip_prefix('-') {
                Some(n) => ("-", n),
                None => ("+", amount),
            };
            match (dice, from) {
                (Some(dice), None) => format!(", {sign} {amount} ({dice})"),
                (None, None) => format!(", {sign} {amount}"),
                (Some(dice), Some(from)) => format!(", {sign} {amount} ({from}, {dice})"),
                (None, Some(from)) => format!(", {sign} {amount} ({from})"),
            }
        })
        .collect();
    // What scaled it, or held it to a floor, after (see A roll scaled in
    // DSL.md)
    let then: Vec<String> = record
        .steps
        .iter()
        .filter(|s| {
            matches!(
                s.kind,
                crate::timeline::RollStepKind::Scaled | crate::timeline::RollStepKind::Floored
            )
        })
        .map(|s| {
            let from = s
                .source
                .rsplit_once(" on ")
                .map_or(s.source.as_str(), |(_, on)| on);
            format!(", then {} by {from}", s.detail)
        })
        .collect();
    let added = [added, then].concat();
    let in_all = if added.is_empty() {
        String::new()
    } else {
        format!(", {} in all", record.total)
    };
    // The row it chose of a random table (see Random tables in docs/dsl/tables.md)
    let row = match &record.table {
        Some(first) => first
            .chain()
            .into_iter()
            .enumerate()
            .map(|(i, t)| {
                format!(
                    "{} on {}: {}",
                    if i == 0 { "" } else { ", then" },
                    crate::entry_text::table_name(game, &t.table),
                    t.said
                )
            })
            .collect(),
        None => String::new(),
    };
    let for_what = for_what.map_or_else(String::new, |what| format!(" for {what}"));
    // What gave the advantage or disadvantage, as what added to the roll is
    // named, so a player can ask why
    let edge: String = ["advantage", "disadvantage"]
        .iter()
        .filter_map(|flag| {
            let mut holders: Vec<&str> = record
                .steps
                .iter()
                .filter(|s| s.kind == crate::timeline::RollStepKind::Flag && s.detail == *flag)
                .map(|s| {
                    s.source
                        .rsplit_once(" on ")
                        .map_or(s.source.as_str(), |(_, on)| on)
                })
                // What the roller's own sheet gives is not named for them,
                // as for what it adds
                .filter(|from| who != Some(*from))
                .collect();
            holders.dedup();
            (!holders.is_empty()).then(|| format!(", {flag} ({})", holders.join(", ")))
        })
        .collect();
    format!(
        "{} rolls {}{row}{for_what}: {said}{edge}{}{in_all}.",
        who.unwrap_or("Someone"),
        dice_words(&record.notation, &record.flags),
        added.concat()
    )
}

/// A roll's dice notation in words: two d20 keeping one are advantage or
/// disadvantage where the roll's flags say which, and "the higher of 2d20"
/// or "the lower" where they do not, as keeping the higher is advantage in
/// a roll-over game and disadvantage in a roll-under one, and the engine
/// knows no game. Other kept dice say which, e.g. "4d6, keeping the highest
/// 3". Plain dice, and what cannot be read, stay as written.
fn dice_words(notation: &str, flags: &std::collections::BTreeMap<String, u32>) -> String {
    use charming_rpg_dsl::dice::{Dice, Keep, Sides};
    let Ok(dice) = Dice::parse(notation) else {
        return notation.to_string();
    };
    if let [t] = dice.terms.as_slice() {
        let d20 = matches!(t.sides, Sides::Numbered(20)) && t.count == 2 && t.explode.is_none();
        let flag = |name: &str| flags.get(name).copied().unwrap_or(0) > 0;
        let edge = match (flag("advantage"), flag("disadvantage")) {
            (true, false) => Some("with advantage"),
            (false, true) => Some("with disadvantage"),
            _ => None,
        };
        match t.keep {
            Keep::Highest(1) | Keep::Lowest(1) if d20 => {
                if let Some(edge) = edge {
                    return edge.into();
                }
                let which = if matches!(t.keep, Keep::Highest(_)) {
                    "higher"
                } else {
                    "lower"
                };
                return format!(
                    "the {which} of {}",
                    Term {
                        keep: Keep::All,
                        ..t.clone()
                    }
                );
            }
            _ => {}
        }
    }
    let said: Vec<String> = dice
        .terms
        .iter()
        .map(|t| {
            let plain = Term {
                keep: Keep::All,
                ..t.clone()
            };
            match t.keep {
                Keep::All => plain.to_string(),
                Keep::Highest(n) => format!("{plain}, keeping the highest {n}"),
                Keep::Lowest(n) => format!("{plain}, keeping the lowest {n}"),
            }
        })
        .collect();
    said.join(" and ")
}

/// A roll's dice as the Timeline says them, as a player does: "2d20, the
/// higher" for `2d20kh1`, "4d6, keeping the highest 3" for `4d6kh3`. Plain
/// dice, and what cannot be read, stay as written.
pub(crate) fn dice_said(notation: &str) -> String {
    use charming_rpg_dsl::dice::{Dice, Keep};
    let Ok(dice) = Dice::parse(notation) else {
        return notation.to_string();
    };
    let said: Vec<String> = dice
        .terms
        .iter()
        .map(|t| {
            let plain = Term {
                keep: Keep::All,
                ..t.clone()
            };
            match t.keep {
                Keep::All => plain.to_string(),
                Keep::Highest(1) if t.count == 2 => format!("{plain}, the higher"),
                Keep::Lowest(1) if t.count == 2 => format!("{plain}, the lower"),
                Keep::Highest(n) => format!("{plain}, keeping the highest {n}"),
                Keep::Lowest(n) => format!("{plain}, keeping the lowest {n}"),
            }
        })
        .collect();
    said.join(" + ")
}

/// A roll step's detail with each word which is dice notation said as a
/// player says it, e.g. "2d20kh1: 14, 9" as "2d20, the higher: 14, 9".
pub(crate) fn dice_said_in(detail: &str) -> String {
    detail
        .split(' ')
        .map(|word| {
            let (bare, tail) = word.split_at(word.find(':').unwrap_or(word.len()));
            if bare.contains('d') && bare.contains('k') {
                format!("{}{tail}", dice_said(bare))
            } else {
                word.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The last word of some text, as a term's number follows its name.
fn last_word(text: &str) -> &str {
    text.rsplit(' ').next().unwrap_or(text)
}

/// What an added step did, `1d4 [fire] = 3` or `2d6: 4+2 = 6`, as its amount
/// and, if it was dice, their notation.
fn added_words(detail: &str) -> (&str, Option<&str>) {
    let before_stop = detail.split(", stopped").next().unwrap_or(detail);
    let (what, amount) = before_stop
        .rsplit_once(" = ")
        .map_or((None, before_stop), |(what, amount)| (Some(what), amount));
    let amount = amount.split(" [").next().unwrap_or(amount);
    let dice = what.map(|w| {
        let w = w.split(": ").next().unwrap_or(w);
        w.split(" [").next().unwrap_or(w)
    });
    (amount, dice)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A limit is said as a person would say it, keeping what was asked.
    #[test]
    fn a_held_value_says_what_was_asked_and_where_it_stands() {
        let ask = |n: i64| Decimal::from_int(n);
        assert_eq!(held_text(ask(-10), &Value::whole(0)), " (held at 0)");
        assert_eq!(held_text(ask(12), &Value::whole(10)), " (held at 10)");
        assert_eq!(held_text(None, &Value::whole(10)), "");
    }
}
