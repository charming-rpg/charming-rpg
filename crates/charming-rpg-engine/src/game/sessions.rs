//! Sessions: the GM starts one and ends it, counting it for each character
//! who played, and between two only downtime is taken (see Sessions in docs/engine/seats.md).

use crate::actor::Actor;
use std::collections::BTreeMap;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::{SESSION_ENDED, SESSION_STARTED};
use serde::Serialize;

use super::tick::{Halt, TickRun};
use super::{Game, GameError, Outcome};
use crate::storage::Storage;
use crate::timeline::EntryKind;
use crate::world::{Attendance, Attending, EntityId, Here, Session, TickStart, Value};

/// A character in a seat, as the GM is asked whether it played the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionPlayer {
    pub character: EntityId,
    pub name: String,
    /// Whether its player acted in the session: an action, a reaction, or
    /// an answer to an ask. The GM is offered it ticked.
    pub acted: bool,
    /// The sessions counted for it so far.
    pub sessions: u32,
}

/// A question the GM is asked as the next session starts, with the answers
/// which run a command for the party (see Session questions in docs/dsl/session-questions.md).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionQuestion {
    /// Its name in the game.
    pub question: String,
    /// What the GM is asked.
    pub text: String,
    pub answers: Vec<SessionAnswer>,
}

/// One answer to a session question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionAnswer {
    pub answer: String,
    pub label: String,
    /// The command it runs, by name, on those ticked: `POST .../commands`.
    pub command: String,
    /// What the GM calls the command, as the Party tab says it.
    pub command_label: String,
}

impl<S: Storage> Game<S> {
    /// What the GM is asked as the next session starts, in the order the
    /// game gives them: those which ask from a session no later than it.
    /// Nothing while a session is being played, as none is starting. Nothing
    /// is run unasked: the GM answers each, or none.
    pub fn session_questions(&self) -> Vec<SessionQuestion> {
        let next = match self.world.session {
            Some(s) if s.open => return Vec::new(),
            Some(s) => s.number + 1,
            None => 1,
        };
        self.game
            .session_questions
            .iter()
            .filter(|q| q.from_session <= next)
            .map(|q| SessionQuestion {
                question: q.name.clone(),
                text: q.question.clone(),
                answers: q
                    .answers
                    .iter()
                    .map(|a| SessionAnswer {
                        answer: a.name.clone(),
                        label: a.label.clone(),
                        command_label: self
                            .game
                            .command(&a.command)
                            .map_or_else(|| a.command.clone(), |c| c.label.clone()),
                        command: a.command.clone(),
                    })
                    .collect(),
            })
            .collect()
    }

    /// The session being played, or the last one ended; none until the
    /// first is started.
    pub fn session(&self) -> Option<Session> {
        self.world.session
    }

    /// The name of the scenario being played, e.g. for telling the table
    /// that a session of it has started.
    pub fn scenario_name(&self) -> &str {
        &self.game.scenario.name
    }

    /// The GM starts the next session, with nobody's attendance said.
    pub fn start_session(&mut self) -> Result<Outcome, GameError> {
        self.start_session_with(Vec::new())
    }

    /// The GM starts the next session, with who is here, each member once,
    /// each seat named an entity of the world (see Attendance in
    /// docs/engine/seats.md).
    pub fn start_session_with(&mut self, attendance: Vec<Attending>) -> Result<Outcome, GameError> {
        self.start_session_run_by(attendance, Vec::new())
    }

    /// The same, said to be run by these GMs, by the server's id for each
    /// (see Attendance in docs/engine/seats.md).
    pub fn start_session_run_by(
        &mut self,
        attendance: Vec<Attending>,
        ran: Vec<String>,
    ) -> Result<Outcome, GameError> {
        if let Some(reason) = self.attendance_refusal(&attendance) {
            return Ok(Outcome::Rejected { reason });
        }
        if self.world.session.is_some_and(|s| s.open) {
            let number = self.world.session.map_or(0, |s| s.number);
            return Ok(Outcome::Rejected {
                reason: format!("Session {number} is being played: end it first."),
            });
        }
        if let Some(reason) = self.prompt_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        let start = TickStart::SessionStart { attendance, ran };
        let outcome = self.run_tick(&start, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// The GM ends the session, counting it for each of `played`, which
    /// must each be an entity of the world.
    pub fn end_session(&mut self, played: &[EntityId]) -> Result<Outcome, GameError> {
        let Some(session) = self.world.session.filter(|s| s.open) else {
            return Ok(Outcome::Rejected {
                reason: "No session is being played.".into(),
            });
        };
        if let Some(missing) = played.iter().find(|id| self.world.entity(**id).is_none()) {
            return Ok(Outcome::Rejected {
                reason: format!(
                    "Session {} cannot be counted for entity {}, which is not in the world.",
                    session.number, missing.0
                ),
            });
        }
        if let Some(reason) = self.prompt_refusal() {
            return Ok(Outcome::Rejected { reason });
        }
        let mut played = played.to_vec();
        played.sort_unstable();
        played.dedup();
        let outcome = self.run_tick(&TickStart::SessionEnd { played }, Vec::new(), "", 0)?;
        self.after_tick(outcome)
    }

    /// Why this cannot be a session's attendance, if it cannot: a member
    /// twice, a seat which is not an entity of the world, or one played by
    /// a member said to be away.
    pub(super) fn attendance_refusal(&self, people: &[Attending]) -> Option<String> {
        for (i, p) in people.iter().enumerate() {
            if people[..i].iter().any(|o| o.member == p.member) {
                return Some(format!("{} is named twice.", p.member));
            }
            if let Some(seat) = p.seat.filter(|s| self.world.entity(*s).is_none()) {
                return Some(format!("There is no entity {} to be a seat.", seat.0));
            }
            if let Some(crate::world::Cover::Member { member: by }) = &p.covered {
                let other = people.iter().find(|o| o.member == *by);
                if other.is_none_or(|o| o.here == Here::Away) {
                    return Some(format!("{by}, who plays another's seat, is not here."));
                }
            }
        }
        None
    }

    /// Who came to each session, oldest first, as the GM said (see
    /// Attendance in docs/engine/seats.md).
    pub fn attendance(&self) -> &[Attendance] {
        &self.world.attendance
    }

    /// Each character in a seat, for the GM to say who played the session
    /// being played, in seat order, ticked where its player acted in it.
    pub fn session_players(&self) -> Vec<SessionPlayer> {
        let started = self.timeline.last_session().unwrap_or(0);
        let open = self.world.session.is_some_and(|s| s.open);
        self.world
            .seats()
            .into_iter()
            .filter_map(|seat| self.world.playing(seat))
            .map(|character| {
                let acted = open && self.timeline.acted_after(character, started);
                SessionPlayer {
                    character,
                    name: self.name(character),
                    acted,
                    sessions: self.world.entity(character).map_or(0, |e| e.sessions),
                }
            })
            .collect()
    }
}

impl TickRun<'_> {
    /// Starts the next session, and sends `engine.session_started` to each
    /// character in a seat, in seat order.
    pub(super) fn run_session_start(
        &mut self,
        attendance: &[Attending],
        ran: &[String],
    ) -> Result<(), Halt> {
        let number = self.world.session.map_or(1, |s| s.number + 1);
        self.world.session = Some(Session { number, open: true });
        // Kept for each session, with when it started, for its date
        self.world.attendance.push(Attendance {
            session: number,
            started: self.time,
            people: attendance.to_vec(),
            ran: ran.to_vec(),
        });
        let entry = self.push(
            &Actor::Gm,
            None,
            None,
            EntryKind::SessionStarted {
                session: number,
                attendance: attendance.to_vec(),
                ran: ran.to_vec(),
            },
        );
        let seated: Vec<EntityId> = self
            .world
            .seats()
            .into_iter()
            .filter_map(|seat| self.world.playing(seat))
            .collect();
        self.session_events(SESSION_STARTED, &seated, number, entry)?;
        self.settle_encounter(entry)
    }

    /// Ends the session, counting it for each of `played`, and sends each
    /// `engine.session_ended`, after its count is added to.
    pub(super) fn run_session_end(&mut self, played: &[EntityId]) -> Result<(), Halt> {
        let number = self.world.session.map_or(1, |s| s.number);
        self.world.session = Some(Session {
            number,
            open: false,
        });
        let what = EntryKind::SessionEnded {
            session: number,
            played: played.to_vec(),
        };
        let entry = self.push(&Actor::Gm, None, None, what);
        for id in played {
            if let Some(e) = self.world.entity_mut(*id) {
                e.sessions = e.sessions.saturating_add(1);
            }
            self.last_change.insert(*id, entry);
        }
        self.session_events(SESSION_ENDED, played, number, entry)?;
        self.settle_encounter(entry)
    }

    /// Sends `event` to each of `to`, with `trigger.session`, then runs
    /// Passes until the world settles.
    fn session_events(
        &mut self,
        event: &str,
        to: &[EntityId],
        number: u64,
        entry: u64,
    ) -> Result<(), Halt> {
        let session =
            Decimal::from_int(i64::try_from(number).unwrap_or(i64::MAX)).unwrap_or(Decimal::ZERO);
        for id in to {
            let args = BTreeMap::from([("session".to_string(), Value::Number(session))]);
            self.apply_emit(event.into(), Some(*id), args, &Actor::Engine, entry)?;
        }
        self.process()
    }
}
