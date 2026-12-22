//! `charming-rpg remote`: playing a world on a server through its HTTP API
//! (see docs/API.md), with the same commands and the same text as the TTY,
//! plus the GM's commands for time. It reads view models, as any client of
//! the API does; it never opens a world file.
//!
//! It listens for the world's notices too, so a change someone else makes
//! (e.g. the GM letting time pass) is shown when it happens. What the player
//! types and the notices both arrive on one channel, and are handled one at
//! a time, so output never interleaves.

use charming_rpg_dsl::wire::Wire;
use std::cell::Cell;
use std::io::{BufRead, Write};
use std::sync::mpsc::{self, Sender};
use std::thread;

use serde::Deserialize;
use serde_json::{Value, json};

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::explain::Explanation;
use charming_rpg_engine::sheet::SheetModel;
use charming_rpg_engine::world::{EntityId, Inputs};
use charming_rpg_engine::{
    ActionOption, At, Choosing, MapListing, NextInput, OpenAskModel, Outcome, ReachModel, Summary,
    ViewModel,
};
use charming_rpg_server::VersionInfo;

use crate::client::{Client, ClientError, Heard, Notice, listen};
use crate::commands::{
    Choice, Reader, Table, Taking, common_help, going_to, matching_action, path_action,
    prompt_choice, wants_choices, write_explanation, write_waiting,
};
use crate::render;
use crate::tty::{prompt, read_line};

const HELP: &str = concat!(
    common_help!(),
    "  asks           show what you are asked, e.g. for a roll
  answer <n> <choices>  answer ask n, choosing by number, e.g. answer 1 2
  answer <n> own <choices>  the same, rolling your own dice
  faces <faces>  give the faces you rolled, e.g. faces 14 3
  roll           have the computer roll the dice you were to roll
  own dice on    roll your own dice for every roll of your character
  own dice off   have the computer roll them again
  timeline       show the whole Timeline, for debugging (GM)
  restart        start the scenario again (GM)
  gm approve     let the time requested pass; more than 100 units, add sure (GM)
  gm hold        refuse the time requested (GM)
  gm advance <n> let n units of time pass, e.g. gm advance 3; over 100, gm advance 500 sure (GM)
  gm cancel      answer no to the question the game is waiting on (GM)
  gm accept on   accept each throw a player enters, yes or no (GM)
  gm accept off  take throws as they are entered (GM)
  gm table       list the random tables to roll on (GM)
  gm table <name>  roll on one, e.g. gm table trinkets; add secret for the GM alone (GM)
  version        show the versions of this client and the server
  help           show this help
  quit           stop playing (the game is saved on the server)"
);

/// An entity the player could look at.
#[derive(Deserialize)]
pub(crate) struct Nearby {
    pub id: EntityId,
    pub name: String,
    pub whereabouts: String,
}

/// One world, played through a client.
pub(crate) struct Session<'a> {
    pub client: &'a Client,
    /// e.g. `/worlds/bonk`
    world: String,
    pub name: String,
    /// The last Timeline entry the player has been shown the world after.
    /// A notice up to it is of the player's own doing, already shown.
    pub shown: Cell<u64>,
    /// Whether the token is the GM's, which the world's summary says once.
    gm: Cell<Option<bool>>,
}

impl<'a> Session<'a> {
    pub fn new(client: &'a Client, world: &str) -> Self {
        Session {
            client,
            world: format!("/worlds/{world}"),
            name: world.to_string(),
            shown: Cell::new(0),
            gm: Cell::new(None),
        }
    }

    /// Whether the token is the GM's, as the page asks for the role.
    fn is_gm(&self) -> bool {
        #[derive(serde::Deserialize)]
        struct Role {
            role: String,
        }
        if self.gm.get().is_none()
            && let Ok(Role { role }) = self.client.get::<Role>(&self.world)
        {
            self.gm.set(Some(role == "gm"));
        }
        self.gm.get().unwrap_or(false)
    }

    pub fn path(&self, rest: &str) -> String {
        format!("{}{rest}", self.world)
    }

    pub fn summary(&self) -> Result<Summary, String> {
        self.client.get(&self.world)
    }

    pub fn seen(&self, entry: u64) {
        self.shown.set(self.shown.get().max(entry));
    }

    pub fn actions(&self) -> Result<Vec<ActionOption>, String> {
        #[derive(Deserialize)]
        struct Actions {
            actions: Vec<ActionOption>,
        }
        Ok(self.client.get::<Actions>(&self.path("/actions"))?.actions)
    }
}

/// Writes an error as the TTY does, after a failed request.
/// Asks for a name as typed, and then as it is named, only if the server
/// knows nothing of the first: any other answer, such as a value which cannot
/// be worked out, or a lost connection, is the answer.
fn typed_or_named<T>(
    typed: &str,
    named: &str,
    ask: impl Fn(&str) -> Result<T, ClientError>,
) -> Result<T, ClientError> {
    match ask(typed) {
        Err(ClientError::NotFound(_)) if named != typed => ask(named),
        other => other,
    }
}

fn error(out: &mut impl Write, e: &str) -> std::io::Result<()> {
    writeln!(out, "Error: {e}\n")
}

/// What the main loop handles, one at a time.
enum Event {
    /// A line the player typed.
    Line(String),
    /// The player's input has ended.
    End,
    Notice(Notice),
    /// The notices connected, or dropped; nothing to do.
    Connection,
    /// The server will send no more notices, in its words.
    Refused(String),
}

/// Plays world `world` on the server until the player quits or input ends.
pub fn play(
    client: &Client,
    world: &str,
    input: impl BufRead + Send + 'static,
    out: &mut impl Write,
) -> std::io::Result<()> {
    // Everything printed is from a world or a server: shown plain (see render::plain)
    let mut out = render::Plain::new(out);
    let out = &mut out;
    let mut session = Session::new(client, world);
    show_play(&session, out)?;
    prompt(out)?;
    let (events, received) = mpsc::channel();
    read_input(input, events.clone());
    listen(
        client.clone(),
        session.path("/events"),
        session.shown.get(),
        move |heard| {
            let event = match heard {
                Heard::Notice(notice) => Event::Notice(notice),
                Heard::Connected | Heard::Lost => Event::Connection,
                Heard::Refused(said) => Event::Refused(said),
            };
            events.send(event).is_ok()
        },
    );
    let mut reader = Reader::default();
    for event in received {
        let line = match event {
            Event::Line(line) => line,
            Event::End => break,
            Event::Notice(notice) => {
                meanwhile(&session, &notice, out)?;
                continue;
            }
            Event::Connection => continue,
            Event::Refused(said) => {
                writeln!(out)?;
                writeln!(
                    out,
                    "The server stopped telling this client what others change: {said}\n"
                )?;
                prompt(out)?;
                continue;
            }
        };
        if reader.line(&mut session, &line, out)? {
            return Ok(());
        }
        prompt(out)?;
    }
    writeln!(out)?;
    Ok(())
}

impl Table for Session<'_> {
    fn help(&self) -> &'static str {
        HELP
    }

    fn goodbye(&self) -> String {
        format!(
            "Goodbye. The game is saved on the server; carry on with: charming-rpg remote play {}",
            self.name
        )
    }

    fn show_play(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        show_play(self, out)
    }

    fn look(&mut self, id: EntityId, out: &mut impl Write) -> std::io::Result<()> {
        look(self, id, out)
    }

    fn take(&mut self, n: usize, out: &mut impl Write) -> std::io::Result<Option<Taking>> {
        take(self, n, out)
    }

    fn take_by_name(
        &mut self,
        command: &str,
        out: &mut impl Write,
    ) -> std::io::Result<Option<Taking>> {
        take_by_name(self, command, out)
    }

    fn choosing(
        &mut self,
        action: &str,
        inputs: &Inputs,
        actor: Option<EntityId>,
    ) -> Result<Choosing, String> {
        self.client.post(
            &self.path("/actions/choices"),
            taking_body(action, inputs, actor),
        )
    }

    fn submit(
        &mut self,
        action: &str,
        inputs: &Inputs,
        actor: Option<EntityId>,
        out: &mut impl Write,
    ) -> std::io::Result<()> {
        let answer = self
            .client
            .post(&self.path("/actions"), taking_body(action, inputs, actor));
        outcome(self, answer, out)
    }

    fn answer(
        &mut self,
        yes: bool,
        picks: &[usize],
        out: &mut impl Write,
    ) -> std::io::Result<bool> {
        let Some(prompt) = self.summary().ok().and_then(|s| s.prompt) else {
            return Ok(false);
        };
        let chosen = match prompt_choice(&prompt.inputs, picks) {
            Ok(chosen) => chosen,
            Err(reason) => {
                writeln!(out, "Error: {reason}\n")?;
                return Ok(true);
            }
        };
        let answer = self.client.post(
            &self.path("/prompt"),
            json!({ "prompt": prompt.id, "yes": yes, "inputs": Wire(&chosen) }),
        );
        outcome(self, answer, out)?;
        Ok(true)
    }

    fn why(
        &mut self,
        of: Option<EntityId>,
        attribute: &str,
        out: &mut impl Write,
    ) -> std::io::Result<()> {
        // A value of the sheet, by its path (see Sheets in the terminal in docs/server/terminal.md).
        if of.is_none() && attribute.contains('/') {
            let view = self
                .client
                .get::<ViewModel>(&self.path("/views/character_sheet"));
            let Ok(ViewModel {
                sheet: Some(sheet), ..
            }) = view
            else {
                return writeln!(out, "Error: Your character has no sheet with paths.\n");
            };
            let at = format!(
                "/entities/{}/sheet/{}/explain/{}",
                sheet.subject.0,
                sheet.sheet,
                attribute.trim()
            );
            return match self.client.get::<Explanation>(&self.path(&at)) {
                Ok(e) => write_explanation(&e, out),
                Err(e) => error(out, &e),
            };
        }
        let id = match of {
            Some(id) => id,
            None => match self.summary().map(|s| s.player) {
                Ok(Some(id)) => id,
                Ok(None) => return writeln!(out, "Error: You have no character to ask about.\n"),
                Err(e) => return error(out, &e),
            },
        };
        // The server knows attributes by name, which games write in
        // capitals with underscores, e.g. HIT_BONK; the name as typed is
        // tried first.
        let ask = |name: &str| {
            let path = self.path(&format!("/entities/{}/explain/{name}", id.0));
            self.client.send::<Explanation>("GET", &path, &[], None)
        };
        let named = attribute.trim().to_uppercase().replace(' ', "_");
        match typed_or_named(attribute, &named, ask) {
            Ok(e) => write_explanation(&e, out),
            Err(e) => error(out, &e.to_string()),
        }
    }

    fn sheet(&mut self, page: &str, out: &mut impl Write) -> std::io::Result<()> {
        let view = match self
            .client
            .get::<ViewModel>(&self.path("/views/character_sheet"))
        {
            Ok(view) => view,
            Err(e) => return error(out, &e),
        };
        let Some(sheet) = view.sheet.as_ref().filter(|_| !page.is_empty()) else {
            return render::write_view(&view, out);
        };
        let at = format!("/entities/{}/sheet/{}/{page}", sheet.subject.0, sheet.sheet);
        match self.client.get::<SheetModel>(&self.path(&at)) {
            Ok(model) => render::write_sheet(&model, out),
            Err(e) => error(out, &e),
        }
    }

    fn nearby(&mut self, name: &str) -> Result<Vec<Choice>, String> {
        #[derive(Deserialize)]
        struct Found {
            entities: Vec<Nearby>,
        }
        let found =
            self.client
                .call::<Found>("GET", &self.path("/nearby"), &[("name", name)], None)?;
        Ok(found
            .entities
            .into_iter()
            .map(|e| Choice {
                id: e.id,
                name: e.name,
                whereabouts: e.whereabouts,
            })
            .collect())
    }

    fn log(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        #[derive(Deserialize)]
        struct Log {
            lines: Vec<String>,
        }
        match self.client.get::<Log>(&self.path("/log")) {
            Ok(log) => {
                writeln!(out, "Log:")?;
                for line in log.lines {
                    writeln!(out, "  {line}")?;
                }
                writeln!(out)
            }
            Err(e) => error(out, &e),
        }
    }

    fn timeline(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        match timeline(self) {
            Ok(lines) => {
                for line in lines {
                    writeln!(out, "{line}")?;
                }
                writeln!(out)
            }
            Err(e) => error(out, &e),
        }
    }

    fn ended(&mut self) -> bool {
        ended(self)
    }

    fn restart(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        match self.client.post::<Value>(&self.path("/restart"), json!({})) {
            Ok(_) => show_play(self, out),
            Err(e) => error(out, &e),
        }
    }

    fn other(&mut self, word: &str, rest: &str, out: &mut impl Write) -> std::io::Result<bool> {
        match word {
            "version" => match self.client.get::<VersionInfo>("/version") {
                Ok(server) => writeln!(
                    out,
                    "This client: {}\nThe server: {}\n",
                    VersionInfo::this().text(),
                    server.text()
                )?,
                Err(e) => error(out, &e)?,
            },
            // Under `gm`, so they never hide a game's own actions, e.g.
            // "Hold Stone" in "Uugh!".
            "gm" => gm(self, rest, out)?,
            // Only while something is asked or thrown, so they never hide a
            // game's own actions either (see Asks in docs/dsl/asks.md).
            "asks" if rest.is_empty() && asked(self) => write_asks(self, out)?,
            "answer" if asked(self) => answer_ask(self, rest, out)?,
            "faces" if throwing(self).is_some() => give_faces(self, rest, out)?,
            // Only as it is written, so it never hides a game's own action.
            "own" if matches!(rest, "dice on" | "dice off") => {
                own_dice(self, rest == "dice on", out)?;
            }
            "roll" if rest.is_empty() && throwing(self).is_some() => {
                let Some(id) = throwing(self) else {
                    return Ok(true);
                };
                let answer = self.client.post(
                    &self.path("/prompt"),
                    json!({ "prompt": id, "generator": true }),
                );
                outcome(self, answer, out)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// Reads what the player types, a line at a time, on its own thread.
fn read_input(mut input: impl BufRead + Send + 'static, events: Sender<Event>) {
    thread::spawn(move || {
        while let Ok(Some(line)) = read_line(&mut input) {
            if events.send(Event::Line(line)).is_err() {
                return;
            }
        }
        let _ = events.send(Event::End);
    });
}

/// A kind of change, in words, if it is one the player would want shown;
/// a refused action or an error changes nothing.
pub(crate) fn change_words(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "action" => "an action",
        "prompt" => "a question",
        "answer" => "an answer to a question",
        "time_request" => "a request for time",
        "time_answer" => "an answer to a request for time",
        "time" => "time passed",
        "restart" => "a restart",
        "ended" => "the scenario ended",
        "halted" => "a halted tick",
        "ask" => "something asked or answered",
        _ => return None,
    })
}

/// Shows a change someone else made, e.g. the GM letting time pass: what
/// kind of change, then the world as it is now.
fn meanwhile(session: &Session<'_>, notice: &Notice, out: &mut impl Write) -> std::io::Result<()> {
    if notice.last_entry <= session.shown.get() {
        return Ok(());
    }
    let words: Vec<&str> = notice
        .changes
        .iter()
        .filter_map(|c| change_words(c))
        .collect();
    if words.is_empty() {
        return Ok(());
    }
    // The player may be part way through typing after the prompt.
    writeln!(out)?;
    writeln!(out, "Meanwhile: {}.\n", words.join(", "))?;
    show_play(session, out)?;
    prompt(out)
}

/// The GM's commands: `approve`, `hold`, `advance <n>`, `cancel`, `accept`
/// and `table`.
fn gm(session: &Session<'_>, command: &str, out: &mut impl Write) -> std::io::Result<()> {
    let (word, rest) = command.split_once(' ').unwrap_or((command, ""));
    // More than 100 units of time passes only when the GM says "sure"
    let (rest, sure) = match rest.trim_end().strip_suffix("sure") {
        Some(rest) => (rest.trim_end(), true),
        None => (rest, false),
    };
    let answer = match (word.to_lowercase().as_str(), rest.parse::<u64>()) {
        ("approve", _) if rest.is_empty() => session.client.post(
            &session.path("/time"),
            json!({ "kind": "approve", "confirm": sure }),
        ),
        ("hold", _) if rest.is_empty() && !sure => session
            .client
            .post(&session.path("/time"), json!({ "kind": "hold" })),
        ("advance", Ok(amount)) => session.client.post(
            &session.path("/time"),
            json!({ "kind": "advance", "amount": amount, "confirm": sure }),
        ),
        ("advance", Err(_)) => {
            return writeln!(
                out,
                "Error: gm advance needs a whole number of units, e.g. gm advance 3.\n"
            );
        }
        ("accept", _) if matches!(rest, "on" | "off") => session.client.post(
            &session.path("/edits"),
            json!({ "kind": "accept_dice", "on": rest == "on" }),
        ),
        ("table", _) if rest.is_empty() && !sure => return list_tables(session, out),
        ("table", _) if !sure => {
            let (name, secret) = match rest.strip_suffix(" secret") {
                Some(name) => (name.trim(), true),
                None => (rest.trim(), false),
            };
            if !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return writeln!(
                    out,
                    "Error: gm table needs a table's name, as gm table lists them, e.g. gm table trinkets.\n"
                );
            }
            session.client.post(
                &session.path(&format!("/tables/{name}/roll")),
                json!({ "secret": secret }),
            )
        }
        ("cancel", _) if rest.is_empty() => match waiting(session) {
            Some(id) => session.client.call(
                "DELETE",
                &session.path("/prompt"),
                &[("prompt", &id.to_string())],
                None,
            ),
            None => return writeln!(out, "Error: Nothing is waiting for an answer.\n"),
        },
        _ => {
            return writeln!(
                out,
                "Error: Unknown GM command \"gm {command}\". The GM's commands are gm approve, gm hold, gm advance <n>, gm cancel, gm accept on or off, and gm table.\n"
            );
        }
    };
    outcome(session, answer, out)
}

/// The random tables the GM may roll on, by label, with their names to
/// roll them by (see Random tables in docs/dsl/tables.md).
fn list_tables(session: &Session<'_>, out: &mut impl Write) -> std::io::Result<()> {
    #[derive(Deserialize)]
    struct Table {
        name: String,
        label: String,
        dice: String,
    }
    #[derive(Deserialize)]
    struct Tables {
        tables: Vec<Table>,
    }
    match session.client.get::<Tables>(&session.path("/tables")) {
        Ok(Tables { tables }) if tables.is_empty() => {
            writeln!(out, "There are no random tables for the GM to roll on.\n")
        }
        Ok(Tables { tables }) => {
            writeln!(
                out,
                "Random tables, rolled with gm table <name>, or gm table <name> secret:"
            )?;
            for t in tables {
                writeln!(out, "  {} ({}, {})", t.name, t.label, t.dice)?;
            }
            writeln!(out)
        }
        Err(e) => error(out, &e),
    }
}

/// The id of the Prompt the world waits on, if any.
pub(crate) fn waiting(session: &Session<'_>) -> Option<u64> {
    session.summary().ok()?.prompt.map(|p| p.id)
}

pub(crate) fn ended(session: &Session<'_>) -> bool {
    session.summary().is_ok_and(|s| s.ended.is_some())
}

/// Waits while a long stretch of time passes, as the server passes it in
/// parts after answering (see Time passing in docs/engine/time.md), so what is shown
/// next is the world once it has passed, not as it began. Shown at once, it
/// was the world before, and the next command was refused as time was still
/// passing, on a busy machine. A summary which cannot be read stops the wait.
fn until_passed(session: &Session<'_>) {
    while session.summary().is_ok_and(|s| s.passing.is_some()) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

/// Shows the result of an action or answer, as the TTY does.
fn outcome(
    session: &Session<'_>,
    answer: Result<Outcome, String>,
    out: &mut impl Write,
) -> std::io::Result<()> {
    match answer {
        Ok(Outcome::Accepted { .. } | Outcome::Waiting { .. }) => show_play(session, out),
        // The server passes a long stretch in parts, and says so
        Ok(Outcome::Passing { text, .. }) => {
            writeln!(out, "Time is passing: {text}.\n")?;
            out.flush()?;
            until_passed(session);
            show_play(session, out)
        }
        Ok(Outcome::Rejected { reason } | Outcome::Halted { reason }) => {
            // A halted tick is on the Timeline, but changed nothing to show.
            if let Ok(summary) = session.summary() {
                session.seen(summary.last_entry);
            }
            writeln!(out, "Error: {reason}\n")
        }
        Err(e) => error(out, &e),
    }
}

/// The whole Timeline, in words, page by page.
pub(crate) fn timeline(session: &Session<'_>) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Entry {
        text: String,
    }
    #[derive(Deserialize)]
    struct Page {
        entries: Vec<Entry>,
        next: Option<u64>,
    }
    let mut lines = Vec::new();
    let mut after = 0;
    loop {
        let page: Page = session.client.call(
            "GET",
            &session.path("/timeline"),
            &[("after", &after.to_string()), ("limit", "1000")],
            None,
        )?;
        lines.extend(page.entries.into_iter().map(|e| e.text));
        match page.next {
            Some(next) => after = next,
            None => return Ok(lines),
        }
    }
}

fn take_by_name(
    session: &Session<'_>,
    command: &str,
    out: &mut impl Write,
) -> std::io::Result<Option<Taking>> {
    let actions = match session.actions() {
        Ok(actions) => actions,
        Err(e) => return error(out, &e).map(|()| None),
    };
    if let Some((words, to)) = going_to(command)
        && let Some((option, input)) = path_action(&actions, &words)
    {
        return go(session, option, input, to, out).map(|()| None);
    }
    match matching_action(&actions, command, out)? {
        Some(n) => take(session, n, out),
        None => Ok(None),
    }
}

/// Takes an action asking for a route, to a point, by a route the server
/// finds: where the character is, and from there, every way it can go.
fn go(
    session: &Session<'_>,
    option: &ActionOption,
    input: &str,
    to: Point,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let route = route_to(session, option, to);
    let path = match route {
        Ok(Some(path)) if !path.is_empty() => path,
        Ok(_) => {
            return writeln!(
                out,
                "Error: {} cannot get to ({}, {}).\n",
                option.label, to.x, to.y
            );
        }
        Err(e) => return error(out, &e),
    };
    let path: Vec<At> = path.into_iter().map(At).collect();
    let mut body =
        json!({ "action": option.action, "inputs": { input: { "kind": "path", "points": path } } });
    if let Some(actor) = option.actor {
        body["actor"] = json!(actor.0);
    }
    let answer = session.client.post(&session.path("/actions"), body);
    outcome(session, answer, out)
}

/// What is sent to take an action, or to choose its next input: with
/// `actor` for what the seat commands (see Commanded entities in docs/dsl/maps.md).
fn taking_body(action: &str, inputs: &Inputs, actor: Option<EntityId>) -> serde_json::Value {
    let mut body = json!({ "action": action, "inputs": Wire(inputs) });
    if let Some(actor) = actor {
        body["actor"] = json!(actor.0);
    }
    body
}

fn route_to(
    session: &Session<'_>,
    option: &ActionOption,
    to: Point,
) -> Result<Option<Vec<Point>>, String> {
    #[derive(Deserialize)]
    struct Maps {
        maps: Vec<MapListing>,
    }
    let Some(player) = session.summary()?.player else {
        return Ok(None);
    };
    let player = option.actor.unwrap_or(player);
    let maps: Maps = session.client.get(&session.path("/maps"))?;
    let Some(here) = maps.maps.iter().find(|m| m.here) else {
        return Ok(None);
    };
    let reach: ReachModel = session.client.call(
        "GET",
        &session.path(&format!("/maps/{}/reach", here.id.0)),
        &[
            ("entity", &player.0.to_string()),
            ("action", &option.action),
        ],
        None,
    )?;
    // A measured map has no search: it is a straight line, for the server to
    // judge.
    Ok(match reach.step {
        Some(_) => Some(vec![to]),
        None => reach.route_to(to),
    })
}

fn take(session: &Session<'_>, n: usize, out: &mut impl Write) -> std::io::Result<Option<Taking>> {
    if ended(session) {
        writeln!(
            out,
            "Error: The scenario has ended. Type restart to play again, or quit.\n"
        )?;
        return Ok(None);
    }
    let actions = match session.actions() {
        Ok(actions) => actions,
        Err(e) => return error(out, &e).map(|()| None),
    };
    let Some(option) = n.checked_sub(1).and_then(|i| actions.get(i)) else {
        writeln!(out, "Error: There is no action {n}.\n")?;
        return Ok(None);
    };
    if let Some(taking) = wants_choices(option) {
        return Ok(Some(taking));
    }
    let answer = session.client.post(
        &session.path("/actions"),
        taking_body(&option.action, &option.inputs, option.actor),
    );
    outcome(session, answer, out).map(|()| None)
}

fn show_play(session: &Session<'_>, out: &mut impl Write) -> std::io::Result<()> {
    match session
        .client
        .get::<ViewModel>(&session.path("/views/play"))
    {
        Ok(view) => render::write_view(&view, out)?,
        Err(e) => error(out, &e)?,
    }
    let summary = match session.summary() {
        Ok(summary) => summary,
        Err(e) => return error(out, &e),
    };
    session.seen(summary.last_entry);
    write_waiting(&summary, session.is_gm(), out)?;
    if summary.asks > 0 {
        write_asks(session, out)?;
    }
    Ok(())
}

/// The open asks this seat may answer: every one, for the GM.
fn open_asks(session: &Session<'_>) -> Result<Vec<OpenAskModel>, String> {
    #[derive(Deserialize)]
    struct Open {
        open: Vec<OpenAskModel>,
    }
    Ok(session.client.get::<Open>(&session.path("/asks"))?.open)
}

/// Whether anything is asked of this seat.
fn asked(session: &Session<'_>) -> bool {
    session.summary().is_ok_and(|s| s.asks > 0)
}

/// The Prompt the world waits on, if it is a throw wanting faces.
fn throwing(session: &Session<'_>) -> Option<u64> {
    let prompt = session.summary().ok()?.prompt?;
    (!prompt.dice.is_empty()).then_some(prompt.id)
}

/// What is asked, by number, each with its first input's options.
fn write_asks(session: &Session<'_>, out: &mut impl Write) -> std::io::Result<()> {
    let asks = match open_asks(session) {
        Ok(asks) => asks,
        Err(e) => return error(out, &e),
    };
    if asks.is_empty() {
        return writeln!(out, "Nothing is asked of you.\n");
    }
    writeln!(out, "Asked:")?;
    for (n, ask) in asks.iter().enumerate() {
        writeln!(out, "  {}. {}", n + 1, ask.question)?;
        if let Some(next) = &ask.next {
            write_options(next, out)?;
        }
    }
    writeln!(
        out,
        "Type answer, its number and your choices, e.g. answer 1 2, and own to roll your own dice, e.g. answer 1 own 2.\n"
    )
}

fn write_options(next: &NextInput, out: &mut impl Write) -> std::io::Result<()> {
    writeln!(out, "     {}", next.label)?;
    for (i, option) in next.options.iter().enumerate() {
        let label = crate::render::noted(&option.label, option.note.as_deref());
        writeln!(out, "       {}. {label}", i + 1)?;
    }
    Ok(())
}

/// `answer <n> [own] <choices>`: answers the nth open ask, choosing each of
/// its inputs in turn by an option's number.
fn answer_ask(session: &Session<'_>, rest: &str, out: &mut impl Write) -> std::io::Result<()> {
    let mut words = rest.split_whitespace();
    let Some(n) = words.next().and_then(|w| w.parse::<usize>().ok()) else {
        return writeln!(
            out,
            "Error: Answer which? Give its number, e.g. answer 1.\n"
        );
    };
    let mut own = false;
    let mut picks = Vec::new();
    for word in words {
        match (word.to_lowercase().as_str(), word.parse::<usize>()) {
            ("own", _) => own = true,
            (_, Ok(pick)) => picks.push(pick),
            _ => return writeln!(out, "Error: Choose by number, e.g. answer 1 2.\n"),
        }
    }
    let asks = match open_asks(session) {
        Ok(asks) => asks,
        Err(e) => return error(out, &e),
    };
    let Some(ask) = n.checked_sub(1).and_then(|i| asks.get(i)) else {
        return writeln!(out, "Error: There is no ask {n}. Type asks to see them.\n");
    };
    // Each pick chooses the next input, which may read those before it.
    #[derive(Deserialize)]
    struct Choosing {
        next: Option<NextInput>,
        refused: Option<String>,
    }
    let mut inputs = Inputs::new();
    let mut picks = picks.into_iter();
    loop {
        let choosing: Result<Choosing, String> = session.client.post(
            &session.path(&format!("/asks/{}/choices", ask.id)),
            json!({ "inputs": Wire(&inputs) }),
        );
        let next = match choosing {
            Ok(Choosing {
                refused: Some(reason),
                ..
            }) => return writeln!(out, "Error: {reason}\n"),
            Ok(Choosing { next: None, .. }) => break,
            Ok(Choosing {
                next: Some(next), ..
            }) => next,
            Err(e) => return error(out, &e),
        };
        let Some(pick) = picks.next() else {
            writeln!(out, "Choose one more, e.g. answer {n} 1:")?;
            write_options(&next, out)?;
            return writeln!(out);
        };
        let Some(option) = pick.checked_sub(1).and_then(|i| next.options.get(i)) else {
            return writeln!(out, "Error: There is no choice {pick}.\n");
        };
        inputs.insert(next.name.clone(), option.input.clone());
    }
    let dice = if own { "own" } else { "generator" };
    let answer = session.client.post(
        &session.path(&format!("/asks/{}/answer", ask.id)),
        json!({ "inputs": Wire(&inputs), "dice": dice }),
    );
    outcome(session, answer, out)
}

/// `own dice on` or `off`: whether the player's seat rolls its own dice
/// (see Own dice in docs/engine/randomness.md). Their seat is the one they hold, or else the
/// one playing their character.
fn own_dice(session: &Session<'_>, on: bool, out: &mut impl Write) -> std::io::Result<()> {
    let seats: Vec<Value> = match session.client.get(&session.path("/seats")) {
        Ok(seats) => seats,
        Err(e) => return error(out, &e),
    };
    let player = session.summary().ok().and_then(|s| s.player);
    let mine = seats.iter().find(|s| s["yours"] == true).or_else(|| {
        let id = player.map(|p| p.0);
        seats.iter().find(|s| s["id"].as_u64() == id)
    });
    let Some(seat) = mine.and_then(|s| s["character"].as_str()) else {
        return writeln!(out, "Error: You have no seat in this world to roll for.\n");
    };
    let path = session.path(&format!("/seats/{seat}/own-dice"));
    let answer = session
        .client
        .call("PUT", &path, &[], Some(json!({ "on": on })));
    outcome(session, answer, out)
}

/// `faces <faces>`: the faces rolled, for the throw waiting.
fn give_faces(session: &Session<'_>, rest: &str, out: &mut impl Write) -> std::io::Result<()> {
    let faces: Option<Vec<u32>> = rest.split_whitespace().map(|f| f.parse().ok()).collect();
    let (Some(faces), Some(id)) = (faces, throwing(session)) else {
        return writeln!(out, "Error: Give each face as a number, e.g. faces 14 3.\n");
    };
    let answer = session.client.post(
        &session.path("/prompt"),
        json!({ "prompt": id, "faces": faces }),
    );
    outcome(session, answer, out)
}

fn look(session: &Session<'_>, id: EntityId, out: &mut impl Write) -> std::io::Result<()> {
    match session
        .client
        .get::<ViewModel>(&session.path(&format!("/look/{}", id.0)))
    {
        Ok(view) => render::write_view(&view, out),
        Err(e) => error(out, &e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::{RECONNECT, refused_for_good};
    use std::time::Duration;

    #[test]
    fn only_a_name_not_found_is_asked_for_again() {
        let asked = std::cell::RefCell::new(Vec::new());
        let ask = |answers: &[(&'static str, ClientError)]| {
            asked.borrow_mut().clear();
            let found = typed_or_named("hp", "HP", |name| {
                asked.borrow_mut().push(name.to_string());
                match answers.iter().find(|(n, _)| *n == name) {
                    Some((_, ClientError::NotFound(m))) => Err(ClientError::NotFound(m.clone())),
                    Some((_, ClientError::Other(m))) => Err(ClientError::Other(m.clone())),
                    None => Ok(name.to_string()),
                }
            });
            (found, asked.borrow().clone())
        };
        let not_found = || ClientError::NotFound("no hp".to_string());
        assert_eq!(
            ask(&[("hp", not_found())]),
            (Ok("HP".to_string()), vec!["hp".into(), "HP".into()])
        );
        let failed = ClientError::Other("hp cannot be worked out".to_string());
        let (found, asked) = ask(&[("hp", failed), ("HP", not_found())]);
        assert_eq!(
            found,
            Err(ClientError::Other("hp cannot be worked out".to_string()))
        );
        assert_eq!(asked, ["hp"]);
    }

    /// A server on a port of its own which answers each request with
    /// `status` and `body`, and says each time it is asked.
    fn answering(status: &str, body: &'static str) -> (String, mpsc::Receiver<()>) {
        use std::io::Read;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (asked, told) = mpsc::channel();
        let status = status.to_string();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut head = [0; 4096];
                let _ = stream.read(&mut head);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                if asked.send(()).is_err() {
                    return;
                }
            }
        });
        (address, told)
    }

    /// A server on a port of its own which answers each request with the
    /// next of `bodies`, and the last again once they are all said, and
    /// says how many it has answered.
    fn answering_in_turn(
        bodies: Vec<String>,
    ) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
        use std::io::Read;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let answered = std::sync::Arc::new(AtomicUsize::new(0));
        let count = answered.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let mut head = [0; 4096];
                let _ = stream.read(&mut head);
                let n = count.load(Ordering::SeqCst);
                let body = &bodies[n.min(bodies.len() - 1)];
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                count.store(n + 1, Ordering::SeqCst);
            }
        });
        (address, answered)
    }

    #[test]
    fn a_long_stretch_is_waited_for_before_the_world_is_shown() {
        // The server answers as the stretch begins, and passes it in parts
        // after: shown at once, the world was as it began, on a busy machine
        let passing = r#"{"tick": 1, "last_entry": 1, "gm": "manual", "free_move": {"on": false, "set_by": "system"}, "name": "bonk", "plain": "bonk", "passing": {"amount": 150, "passed": 10, "text": "10 rounds of 150 rounds"}}"#;
        let passed = r#"{"tick": 151, "last_entry": 151, "gm": "manual", "free_move": {"on": false, "set_by": "system"}, "name": "bonk", "plain": "bonk"}"#;
        let mut bodies = vec![passing.to_string(); 10];
        bodies.push(passed.to_string());
        let (server, answered) = answering_in_turn(bodies);
        let client = Client::new(&server, None);
        let session = Session::new(&client, "bonk");
        let mut out = Vec::new();
        let answer = Ok(Outcome::Passing {
            tick: 1,
            amount: 150,
            text: "150 rounds".to_string(),
        });
        outcome(&session, answer, &mut out).unwrap();
        // Each summary which said it was passing was read before the world
        assert!(
            answered.load(std::sync::atomic::Ordering::SeqCst) > 10,
            "{}",
            String::from_utf8_lossy(&out)
        );
        assert!(String::from_utf8_lossy(&out).starts_with("Time is passing: 150 rounds."));
    }

    #[test]
    fn a_stream_refused_is_not_asked_for_again() {
        // It was asked for every 2 seconds, for ever, with nothing said
        let (server, asked) = answering(
            "401 Unauthorized",
            r#"{"error":"the token does not open this world"}"#,
        );
        let (heard, hears) = mpsc::channel();
        listen(
            Client::new(&server, Some("old".into())),
            "/worlds/w/events".into(),
            0,
            move |h| {
                heard
                    .send(match h {
                        Heard::Refused(said) => said,
                        Heard::Connected => "connected".into(),
                        Heard::Lost => "lost".into(),
                        Heard::Notice(_) => "notice".into(),
                    })
                    .is_ok()
            },
        );
        let wait = Duration::from_secs(10);
        assert_eq!(
            hears.recv_timeout(wait).unwrap(),
            "the token does not open this world"
        );
        asked.recv_timeout(wait).unwrap();
        // Past when it would have asked again
        let again = RECONNECT + Duration::from_secs(1);
        assert!(asked.recv_timeout(again).is_err(), "it asked again");
        assert!(hears.recv_timeout(Duration::ZERO).is_err());
    }

    #[test]
    fn a_stream_is_asked_for_again_while_the_server_cannot_answer() {
        let (server, asked) = answering("503 Service Unavailable", r#"{"error":"stopping"}"#);
        let (heard, hears) = mpsc::channel();
        listen(
            Client::new(&server, None),
            "/worlds/w/events".into(),
            0,
            move |h| heard.send(matches!(h, Heard::Lost)).is_ok(),
        );
        let wait = RECONNECT + Duration::from_secs(5);
        assert!(hears.recv_timeout(wait).unwrap());
        asked.recv_timeout(wait).unwrap();
        asked.recv_timeout(wait).unwrap();
        assert!(refused_for_good(404));
        assert!(!refused_for_good(429));
        assert!(!refused_for_good(408));
        assert!(!refused_for_good(500));
    }
}
