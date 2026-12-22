//! The plain TTY interface (see The terminal and Rendering in docs/server/terminal.md): line
//! oriented text on standard input and output, so a game can also be played
//! from a script and compared with an expected transcript.

use std::collections::BTreeMap;
use std::io::{BufRead, Write};

use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::explain::NotExplained;
use charming_rpg_engine::storage::Storage;
use charming_rpg_engine::timeline::{Answerer, Entry};
use charming_rpg_engine::world::{EntityId, Input, Inputs};
use charming_rpg_engine::{ActionOption, Choosing, Game, Outcome, ViewModel, Viewer};

use crate::commands::{
    Choice, Reader, Table, Taking, common_help, going_to, matching_action, path_action,
    prompt_choice, wants_choices, write_explanation, write_waiting,
};
use crate::render;

pub struct Options {
    /// Show real time on Timeline entries.
    pub times: bool,
}

const HELP: &str = concat!(
    common_help!(),
    "  timeline       show the whole Timeline, for debugging
  restart        start the scenario again
  help           show this help
  quit           stop playing (the game is saved)"
);

/// Reads one line, without its line ending. Bytes which are not valid UTF-8
/// are replaced rather than ending the session.
pub fn read_line(input: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let mut bytes = Vec::new();
    if input.read_until(b'\n', &mut bytes)? == 0 {
        return Ok(None);
    }
    let line = String::from_utf8_lossy(&bytes);
    Ok(Some(line.trim_end_matches(['\n', '\r']).to_string()))
}

pub fn prompt(out: &mut impl Write) -> std::io::Result<()> {
    write!(out, "> ")?;
    out.flush()
}

pub fn play<S: Storage>(
    game: &mut Game<S>,
    mut input: impl BufRead,
    out: &mut impl Write,
    options: &Options,
) -> std::io::Result<()> {
    // Everything printed is from content or a world: shown plain (see render::plain)
    let mut out = render::Plain::new(out);
    let out = &mut out;
    show_play(game, out)?;
    prompt(out)?;
    let mut table = Local { game, options };
    let mut reader = Reader::default();
    while let Some(line) = read_line(&mut input)? {
        if reader.line(&mut table, &line, out)? {
            return Ok(());
        }
        prompt(out)?;
    }
    writeln!(out)?;
    Ok(())
}

/// A game on this computer.
struct Local<'a, S: Storage> {
    game: &'a mut Game<S>,
    options: &'a Options,
}

impl<S: Storage> Table for Local<'_, S> {
    fn help(&self) -> &'static str {
        HELP
    }

    fn goodbye(&self) -> String {
        "Goodbye. The game is saved; carry on with: charming-rpg play <world file>".into()
    }

    fn show_play(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        show_play(self.game, out)
    }

    fn look(&mut self, id: EntityId, out: &mut impl Write) -> std::io::Result<()> {
        look(self.game, id, out)
    }

    fn take(&mut self, n: usize, out: &mut impl Write) -> std::io::Result<Option<Taking>> {
        take(self.game, n, out)
    }

    fn take_by_name(
        &mut self,
        command: &str,
        out: &mut impl Write,
    ) -> std::io::Result<Option<Taking>> {
        take_by_name(self.game, command, out)
    }

    fn choosing(
        &mut self,
        action: &str,
        inputs: &Inputs,
        actor: Option<EntityId>,
    ) -> Result<Choosing, String> {
        let player = self.game.player().ok_or("There is nobody to act for.")?;
        self.game
            .choosing(actor.unwrap_or(player), action, inputs, Answerer::Player)
            .map_err(|e| e.to_string())
    }

    fn submit(
        &mut self,
        action: &str,
        inputs: &Inputs,
        actor: Option<EntityId>,
        out: &mut impl Write,
    ) -> std::io::Result<()> {
        submit(self.game, action, inputs, actor, out)
    }

    fn answer(
        &mut self,
        yes: bool,
        picks: &[usize],
        out: &mut impl Write,
    ) -> std::io::Result<bool> {
        let Some(prompt) = self.game.summary().prompt else {
            return Ok(false);
        };
        let chosen = match prompt_choice(&prompt.inputs, picks) {
            Ok(chosen) => chosen,
            Err(reason) => {
                writeln!(out, "Error: {reason}\n")?;
                return Ok(true);
            }
        };
        match self.game.answer_with(yes, &chosen, Answerer::Player) {
            Ok(Outcome::Rejected { reason } | Outcome::Halted { reason }) => {
                writeln!(out, "Error: {reason}\n")?;
            }
            Ok(_) => show_play(self.game, out)?,
            Err(e) => writeln!(out, "Error: {e}\n")?,
        }
        Ok(true)
    }

    fn why(
        &mut self,
        of: Option<EntityId>,
        attribute: &str,
        out: &mut impl Write,
    ) -> std::io::Result<()> {
        let viewer = Viewer::player(self.game.player());
        // A value of the sheet, by its path, e.g. `why character/abilities/INT`.
        if of.is_none() && attribute.contains('/') {
            let sheet = match self.game.view("character_sheet", None) {
                Ok(ViewModel {
                    sheet: Some(sheet), ..
                }) => sheet,
                _ => return writeln!(out, "Error: Your character has no sheet with paths.\n"),
            };
            return match self.game.explain_sheet(
                &sheet.sheet,
                sheet.subject,
                attribute.trim(),
                viewer,
            ) {
                Ok(e) => write_explanation(&e, out),
                Err(NotExplained::NotFound) => {
                    writeln!(
                        out,
                        "Error: The sheet has no value at \"{attribute}\" you can see.\n"
                    )
                }
                Err(NotExplained::Failed(m)) => writeln!(out, "Error: {m}\n"),
            };
        }
        let Some(id) = of.or(self.game.player()) else {
            return writeln!(out, "Error: You have no character to ask about.\n");
        };
        let Some(attr) = attribute_named(self.game, id, attribute) else {
            return writeln!(
                out,
                "Error: {} has no value called \"{attribute}\" you can see.\n",
                self.game.name(id)
            );
        };
        match self.game.explain(id, &attr, viewer) {
            Ok(e) => write_explanation(&e, out),
            Err(NotExplained::NotFound) => writeln!(
                out,
                "Error: {} has no value called \"{attribute}\" you can see.\n",
                self.game.name(id)
            ),
            Err(NotExplained::Failed(m)) => writeln!(out, "Error: {m}\n"),
        }
    }

    fn sheet(&mut self, page: &str, out: &mut impl Write) -> std::io::Result<()> {
        let view = match self.game.view("character_sheet", None) {
            Ok(view) => view,
            Err(e) => return writeln!(out, "Error: {e}\n"),
        };
        let Some(sheet) = view.sheet.as_ref().filter(|_| !page.is_empty()) else {
            return write_view(self.game, &view, out);
        };
        let viewer = Viewer::player(self.game.player());
        match self
            .game
            .sheet_for(&sheet.sheet, sheet.subject, Some(page), viewer)
        {
            Ok(model) => render::write_sheet(&model, out),
            Err(e) => writeln!(out, "Error: {e}\n"),
        }
    }

    fn nearby(&mut self, name: &str) -> Result<Vec<Choice>, String> {
        Ok(self
            .game
            .find_nearby(name)
            .into_iter()
            .map(|id| Choice {
                id,
                name: self.game.name(id),
                whereabouts: self.game.whereabouts(id),
            })
            .collect())
    }

    fn log(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        writeln!(out, "Log:")?;
        for line in self.game.event_log() {
            writeln!(out, "  {line}")?;
        }
        writeln!(out)
    }

    fn timeline(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        let timeline = self.game.timeline().map_err(std::io::Error::other)?;
        for entry in timeline.iter() {
            writeln!(out, "{}", timeline_line(self.game, entry, self.options))?;
        }
        writeln!(out)
    }

    fn ended(&mut self) -> bool {
        self.game.ended().is_some()
    }

    fn restart(&mut self, out: &mut impl Write) -> std::io::Result<()> {
        match self.game.restart() {
            Ok(()) => show_play(self.game, out),
            Err(e) => writeln!(out, "Error: {e}\n"),
        }
    }

    fn other(&mut self, _: &str, _: &str, _: &mut impl Write) -> std::io::Result<bool> {
        Ok(false)
    }
}

/// Takes the action whose label matches what was typed, e.g. "hit rabbit" or
/// "throw", if exactly one does.
fn take_by_name<S: Storage>(
    game: &mut Game<S>,
    command: &str,
    out: &mut impl Write,
) -> std::io::Result<Option<Taking>> {
    let actions = seat_actions(game);
    if let Some((words, to)) = going_to(command)
        && let Some((option, input)) = path_action(&actions, &words)
    {
        return go(game, option, input, to, out).map(|()| None);
    }
    match matching_action(&actions, command, out)? {
        Some(n) => take(game, n, out),
        None => Ok(None),
    }
}

/// Takes an action asking for a route, to a point, by the route the game finds.
fn go<S: Storage>(
    game: &mut Game<S>,
    option: &ActionOption,
    input: &str,
    to: Point,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let Some(player) = game.player() else {
        return writeln!(out, "Error: There is nobody to move.\n");
    };
    // What the seat commands moves too, by its own actions (see Zones in docs/dsl/maps.md).
    let mover = option.actor.unwrap_or(player);
    let route = game.find_route(mover, &option.action, to, Viewer::player(Some(mover)));
    let path = match route {
        Ok(Some(path)) if !path.is_empty() => path,
        Ok(_) => {
            return writeln!(
                out,
                "Error: {} cannot get to ({}, {}).\n",
                option.label, to.x, to.y
            );
        }
        Err(e) => return writeln!(out, "Error: {}\n", game.error_text(&e)),
    };
    let inputs = BTreeMap::from([(
        input.to_string(),
        Input::Path {
            path,
            version: None,
        },
    )]);
    submit(game, &option.action, &inputs, Some(mover), out)
}

fn take<S: Storage>(
    game: &mut Game<S>,
    n: usize,
    out: &mut impl Write,
) -> std::io::Result<Option<Taking>> {
    if game.ended().is_some() {
        writeln!(
            out,
            "Error: The scenario has ended. Type restart to play again, or quit.\n"
        )?;
        return Ok(None);
    }
    let actions = seat_actions(game);
    let Some(option) = n.checked_sub(1).and_then(|i| actions.get(i)) else {
        writeln!(out, "Error: There is no action {n}.\n")?;
        return Ok(None);
    };
    if let Some(taking) = wants_choices(option) {
        return Ok(Some(taking));
    }
    submit(game, &option.action, &option.inputs, option.actor, out).map(|()| None)
}

/// The actions the play view lists: the player's own, then those of what
/// their seat commands (see Commanded entities in docs/dsl/maps.md).
fn seat_actions<S: Storage>(game: &Game<S>) -> Vec<ActionOption> {
    game.player()
        .map_or_else(Vec::new, |player| game.seat_actions(player))
}

fn submit<S: Storage>(
    game: &mut Game<S>,
    action: &str,
    inputs: &Inputs,
    actor: Option<EntityId>,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let actor = actor.or_else(|| game.player());
    match game.submit_as(actor, action, inputs, Answerer::Player) {
        Ok(Outcome::Accepted { .. } | Outcome::Waiting { .. } | Outcome::Passing { .. }) => {
            show_play(game, out)
        }
        Ok(Outcome::Rejected { reason } | Outcome::Halted { reason }) => {
            writeln!(out, "Error: {reason}\n")
        }
        Err(e) => writeln!(out, "Error: {e}\n"),
    }
}

fn show_play<S: Storage>(game: &mut Game<S>, out: &mut impl Write) -> std::io::Result<()> {
    match game.view("play", None) {
        Ok(view) => write_view(game, &view, out)?,
        Err(e) => writeln!(out, "Error: {e}\n")?,
    }
    write_waiting(&game.summary(), false, out)
}

fn look<S: Storage>(game: &mut Game<S>, id: EntityId, out: &mut impl Write) -> std::io::Result<()> {
    match game.look(id) {
        Ok(view) => write_view(game, &view, out),
        Err(e) => writeln!(out, "Error: {e}\n"),
    }
}

/// Writes a view, one panel after another (see Rendering in docs/server/terminal.md), then
/// any errors in it, which are also recorded on the Timeline.
pub fn write_view<S: Storage>(
    game: &mut Game<S>,
    view: &ViewModel,
    out: &mut impl Write,
) -> std::io::Result<()> {
    render::write_view(view, out)?;
    if !view.errors.is_empty()
        && let Err(e) = game.record_errors(&view.errors)
    {
        writeln!(out, "Error: {e}\n")?;
    }
    Ok(())
}

/// One Timeline entry, as the engine words it, with the real time if asked.
fn timeline_line<S: Storage>(game: &Game<S>, e: &Entry, options: &Options) -> String {
    game.entry_text(e, options.times)
}

/// The attribute of an entity a player names: its name, with spaces for
/// underscores, or the start of its label, in any case, e.g. `guard` or
/// `hit bonk`.
fn attribute_named<S: Storage>(game: &Game<S>, id: EntityId, typed: &str) -> Option<String> {
    let ty = &game.world().entity(id)?.entity_type;
    let def = game.definition();
    let all: Vec<(&str, Option<&str>)> = def
        .attributes_of(ty)
        .into_iter()
        .map(|a| (a.name.as_str(), a.label.as_deref()))
        .chain(
            def.derived_of(ty)
                .into_iter()
                .map(|d| (d.name.as_str(), d.label.as_deref())),
        )
        .collect();
    named(&all, typed).map(str::to_string)
}

/// Which of `all`, names and labels, `typed` names: a name first, then a
/// whole label, then the start of one, so "resistances" is Resistances,
/// not "Resistances of its own", whichever is declared first.
fn named<'a>(all: &[(&'a str, Option<&str>)], typed: &str) -> Option<&'a str> {
    let typed = typed.trim().to_lowercase().replace('_', " ");
    let label = |(_, label): &&(&str, Option<&str>)| label.map(str::to_lowercase);
    all.iter()
        .find(|(name, _)| name.to_lowercase().replace('_', " ") == typed)
        .or_else(|| all.iter().find(|a| label(a).is_some_and(|l| l == typed)))
        .or_else(|| {
            all.iter()
                .find(|a| label(a).is_some_and(|l| l.starts_with(&typed)))
        })
        .map(|(name, _)| *name)
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn a_whole_label_is_preferred_to_the_start_of_one() {
        let all = [
            ("RESIST_BASE", Some("Resistances of its own")),
            ("RESIST", Some("Resistances")),
        ];
        assert_eq!(named(&all, "resistances"), Some("RESIST"));
        assert_eq!(named(&all, "Resistances of"), Some("RESIST_BASE"));
        // The start of a label still finds the first which has it
        assert_eq!(named(&all, "res"), Some("RESIST_BASE"));
        // A name comes before any label
        assert_eq!(named(&all, "resist"), Some("RESIST"));
        assert_eq!(named(&all, "resist base"), Some("RESIST_BASE"));
        assert_eq!(named(&all, "nothing"), None);
    }
}
