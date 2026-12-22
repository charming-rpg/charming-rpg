//! The commands a player types, which the TTY and `charming-rpg remote play`
//! share. A `Table` is where the game is; `Reader` is what the two have in
//! common, so that they stay the same game to play.

use std::io::{self, Write};

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::geometry::Point;
use charming_rpg_engine::explain::{Explained, Explanation, Read, Term, UNSEEN};
use charming_rpg_engine::world::{EntityId, Input, Inputs};
use charming_rpg_engine::{
    ActionOption, Choosing, NextInput, PromptSummary, Summary, TimeRequestSummary, words_match,
};

use crate::render;

/// The start of the help, which every `Table` has.
macro_rules! common_help {
    () => {
        "\
Commands:
  <number>       take that action
  <words>        take the action they match: the start of its words, in any order
  <words> <x> <y>  go there, by the action they match, e.g. walk 3 4
  yes, no        answer the question the game is waiting on
  sheet          show your character sheet
  look <name>    look at something by its name (part of the name is enough)
  why <value>    say how a value on your sheet was worked out, e.g. why guard
  why <value> of <name>  the same, for something else you can see
  log            show the whole Event Log
"
    };
}
pub(crate) use common_help;

/// An action's label without what is in brackets, which says what may
/// happen (e.g. "Throw Stone at Rabbit (60%, miss and Rabbit run)"), so
/// typed words match its name and not its chance or its warnings.
fn named(label: &str) -> String {
    let mut depth = 0usize;
    let mut out = String::new();
    for c in label.chars() {
        match c {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// The number of the one action a command's words name. Otherwise, says what
/// is wrong, and gives nothing.
pub fn matching_action(
    actions: &[ActionOption],
    command: &str,
    out: &mut impl Write,
) -> io::Result<Option<usize>> {
    let words: Vec<String> = command.split_whitespace().map(str::to_lowercase).collect();
    let matching: Vec<usize> = actions
        .iter()
        .enumerate()
        .filter(|(_, a)| words_match(&words, &named(&a.label)))
        .map(|(i, _)| i + 1)
        .collect();
    match matching.as_slice() {
        [] => {
            writeln!(
                out,
                "Error: Unknown command \"{command}\". Type help for the commands, or an action's number.\n"
            )?;
            Ok(None)
        }
        [n] => Ok(Some(*n)),
        many => {
            writeln!(
                out,
                "Error: \"{command}\" could be any of these; type its number:"
            )?;
            for n in many {
                writeln!(out, "  {n}. {}", render::action_text(&actions[n - 1]))?;
            }
            writeln!(out)?;
            Ok(None)
        }
    }
}

/// A request for time as the GM reads it: "Wren asks for 1 round (Steady
/// Aim)", by who asked as the viewer may see, and its reasons; with no one
/// named, "1 round requested", with its reasons only once held.
fn request_said(request: &TimeRequestSummary) -> String {
    let reasons = request.reasons.join("; ");
    let reasons = |shown: bool| match shown && !reasons.is_empty() {
        true => format!(" ({reasons})"),
        false => String::new(),
    };
    match request.asked_by.as_slice() {
        [] => format!("{} requested{}", request.text, reasons(request.held)),
        [one] => format!("{one} asks for {}{}", request.text, reasons(true)),
        [first @ .., last] => format!(
            "{} and {last} ask for {}{}",
            first.join(", "),
            request.text,
            reasons(true)
        ),
    }
}

/// What a waiting Prompt says, as the page says it to whoever reads it (see
/// Who answers in PAGE.md): "Waiting for you: ..." to the one who answers it,
/// the GM reading "Your answer for Ilse: ..." (or "Your roll for Ilse: ..."
/// for dice) of what they answer for, a player "Waiting for the GM, for
/// Ilse: ...", and "Waiting for Wren's player, Ann: ..." for what another
/// holds. What the server did not say who answers is left as written.
pub fn waiting_words(summary: &Summary, prompt: &PromptSummary, gm: bool) -> String {
    let own = !gm
        && prompt
            .actor
            .is_some_and(|a| summary.player == Some(a) || summary.commands.contains(&a));
    let waiting = prompt.waiting.as_str();
    let Some((name, rest)) = waiting
        .strip_prefix("Waiting for ")
        .and_then(|w| w.split_once(": "))
    else {
        return prompt.waiting.clone();
    };
    if prompt.gm {
        return prompt.waiting.clone();
    }
    if own {
        return format!("Waiting for you: {rest}");
    }
    match prompt.answers.as_str() {
        "gm" if gm => {
            let what = if prompt.dice.is_empty() {
                "answer"
            } else {
                "roll"
            };
            format!("Your {what} for {name}: {rest}")
        }
        "gm" => format!("Waiting for the GM, for {name}: {rest}"),
        "player" => match &prompt.by {
            Some(by) => format!("Waiting for {name}'s player, {by}: {rest}"),
            None => format!("Waiting for {name}'s player: {rest}"),
        },
        _ => prompt.waiting.clone(),
    }
}

/// What the game is waiting for, after the view of play. `gm` says the one
/// reading is the GM.
pub fn write_waiting(summary: &Summary, gm: bool, out: &mut impl Write) -> io::Result<()> {
    // A tick stopped at a Prompt waits for the player's answer (see Rolls in docs/engine/rolls.md).
    if let Some(prompt) = &summary.prompt {
        let waiting = waiting_words(summary, prompt, gm);
        if !prompt.dice.is_empty() {
            // A throw of the player's own dice (see Real dice in docs/engine/randomness.md)
            writeln!(out, "{waiting}")?;
            for (i, die) in prompt.dice.iter().enumerate() {
                if !die.faces.is_empty() {
                    let faces: Vec<String> = (1..)
                        .zip(&die.faces)
                        .map(|(n, f)| format!("{n}. {f}"))
                        .collect();
                    writeln!(out, "  Die {}, {}: {}", i + 1, die.die, faces.join(", "))?;
                }
            }
            writeln!(
                out,
                "Type faces and what you rolled, e.g. faces {}, or roll for the computer to roll.\n",
                vec!["1"; prompt.dice.len()].join(" ")
            )?;
        } else if prompt.inputs.is_empty() {
            writeln!(out, "{waiting} Type yes or no.\n")?;
        } else {
            // A yes chooses, by the options' numbers (see A choice in a reaction in docs/engine/rolls.md)
            writeln!(out, "{waiting}")?;
            let mut n = 0;
            for input in &prompt.inputs {
                writeln!(out, "{}", input.label)?;
                for option in &input.options {
                    n += 1;
                    let label = crate::render::noted(&option.label, option.note.as_deref());
                    writeln!(out, "  {n}. {label}")?;
                }
            }
            writeln!(
                out,
                "Type yes and the numbers of your choice, e.g. yes 1, or no.\n"
            )?;
        }
    }
    // With a GM who answers by hand, time waits for them (see Time in docs/engine/time.md).
    if let Some(request) = &summary.time_request {
        let said = request_said(request);
        if request.held {
            writeln!(
                out,
                "Held by the GM: {said}. No time passes until the GM types gm approve, or gm advance <n>.\n"
            )?;
        } else {
            writeln!(out, "Waiting for the GM: {said}.\n")?;
        }
    }
    // The end message itself is already in the log.
    if summary.ended.is_some() {
        writeln!(
            out,
            "The scenario has ended. Type restart to play again, or quit.\n"
        )?;
    }
    Ok(())
}

/// What a line which says to go somewhere says: the words of the action, and
/// the point, e.g. `walk 3 4`.
pub fn going_to(command: &str) -> Option<(Vec<String>, Point)> {
    let mut words: Vec<String> = command.split_whitespace().map(str::to_lowercase).collect();
    let y = Decimal::parse(&words.pop()?).ok()?;
    let x = Decimal::parse(&words.pop()?).ok()?;
    (!words.is_empty()).then_some((words, Point::new(x, y)))
}

/// The one action the words match which asks for a route, with the name of
/// its input.
pub fn path_action<'a>(
    actions: &'a [ActionOption],
    words: &[String],
) -> Option<(&'a ActionOption, &'a str)> {
    let wanted = |a: &'a ActionOption| {
        let input = a.wants.iter().find(|(_, w)| w.kind == "path")?;
        words_match(words, &named(&a.label)).then_some((a, input.0.as_str()))
    };
    let mut found = actions.iter().filter_map(wanted);
    found.next().filter(|_| found.next().is_none())
}

/// An action whose inputs are chosen one after another, and what is chosen
/// so far.
pub struct Taking {
    pub action: String,
    pub inputs: Inputs,
    /// Who takes it, if not the player's own character (see Commanded entities in docs/dsl/maps.md).
    pub actor: Option<EntityId>,
}

/// Whether an option asks for inputs to be chosen from a list as it is
/// taken. One which is unavailable is refused at once, so asks nothing.
pub fn wants_choices(option: &ActionOption) -> Option<Taking> {
    let asks = option.wants.values().any(|w| w.kind == "choose");
    (asks && option.unavailable.is_none()).then(|| Taking {
        action: option.action.clone(),
        inputs: option.inputs.clone(),
        actor: option.actor,
    })
}

/// What a player types for an input: one number, or several, separated by
/// spaces, as many as it asks.
fn chosen(next: &NextInput, command: &str) -> Result<Input, String> {
    let numbers: Result<Vec<usize>, _> = command.split_whitespace().map(str::parse).collect();
    let Ok(numbers) = numbers else {
        return Err("Type the numbers of your choices, or cancel.".into());
    };
    let picked: Option<Vec<Input>> = numbers
        .iter()
        .map(|n| {
            n.checked_sub(1)
                .and_then(|i| next.options.get(i))
                .map(|o| o.input.clone())
        })
        .collect();
    let Some(picked) = picked else {
        return Err("There is no such choice.".into());
    };
    let several = next.count.is_some() || next.min.is_some() || next.max.is_some();
    if !several {
        return match picked.as_slice() {
            [one] => Ok(one.clone()),
            _ => Err("Choose one.".into()),
        };
    }
    let n = picked.len();
    let (min, max) = match next.count {
        Some(c) => (c, c),
        None => (next.min.unwrap_or(1), next.max.unwrap_or(usize::MAX)),
    };
    let mut seen = numbers;
    seen.sort_unstable();
    seen.dedup();
    if n < min || n > max {
        Err(match next.count {
            Some(c) => format!("Choose {c}, not {n}."),
            None if n < min => format!("Choose at least {min}."),
            None => format!("Choose at most {max}."),
        })
    } else if !next.repeat && seen.len() < n {
        Err("Choose each only once.".into())
    } else {
        Ok(Input::List(picked))
    }
}

/// Asks for an input: the question, its options, numbered, and how many.
fn ask(next: &NextInput, label: &str, out: &mut impl Write) -> io::Result<()> {
    writeln!(out, "{label}: {}", next.label)?;
    for (i, o) in next.options.iter().enumerate() {
        let label = crate::render::noted(&o.label, o.note.as_deref());
        writeln!(out, "  {}. {label}", i + 1)?;
    }
    let how = match (next.count, next.min, next.max) {
        (Some(1), ..) | (None, None, None) => "Type a number".to_string(),
        (Some(n), ..) => format!("Type {n} numbers, separated by spaces"),
        (None, min, Some(max)) => format!(
            "Type {} to {max} numbers, separated by spaces",
            min.unwrap_or(1)
        ),
        (None, Some(min), None) => format!("Type {min} numbers or more, separated by spaces"),
    };
    let again = if next.repeat {
        "; a number can be used more than once"
    } else {
        ""
    };
    writeln!(out, "{how}{again}, or cancel.\n")
}

/// Something nearby the player could look at.
pub struct Choice {
    pub id: EntityId,
    pub name: String,
    pub whereabouts: String,
}

/// A game being played. Each of these writes what comes of it, including any
/// error.
pub trait Table {
    fn help(&self) -> &'static str;
    fn goodbye(&self) -> String;
    fn show_play(&mut self, out: &mut impl Write) -> io::Result<()>;
    fn look(&mut self, id: EntityId, out: &mut impl Write) -> io::Result<()>;
    /// Takes an action by its number, or gives it back if its inputs are to
    /// be chosen first.
    fn take(&mut self, n: usize, out: &mut impl Write) -> io::Result<Option<Taking>>;
    fn take_by_name(&mut self, command: &str, out: &mut impl Write) -> io::Result<Option<Taking>>;
    /// The next input of an action, with what is chosen so far (see Several inputs in docs/dsl/actions.md).
    /// `actor` is who takes it, if not the player's own character.
    fn choosing(
        &mut self,
        action: &str,
        inputs: &Inputs,
        actor: Option<EntityId>,
    ) -> Result<Choosing, String>;
    /// Takes an action with every input chosen.
    fn submit(
        &mut self,
        action: &str,
        inputs: &Inputs,
        actor: Option<EntityId>,
        out: &mut impl Write,
    ) -> io::Result<()>;
    /// Answers the question the game is waiting on, a yes with the numbers
    /// of the options chosen (see `prompt_choice`). `false` if it waits on
    /// none, when nothing has been written.
    fn answer(&mut self, yes: bool, picks: &[usize], out: &mut impl Write) -> io::Result<bool>;
    /// The character's sheet: its first page, or the page named (see Sheets in the terminal in docs/server/terminal.md).
    fn sheet(&mut self, page: &str, out: &mut impl Write) -> io::Result<()>;
    /// What is nearby by that name, of what the player could look at.
    fn nearby(&mut self, name: &str) -> Result<Vec<Choice>, String>;
    fn log(&mut self, out: &mut impl Write) -> io::Result<()>;
    fn timeline(&mut self, out: &mut impl Write) -> io::Result<()>;
    /// Explains an attribute of `of`, or of the player's character, given
    /// by its name or its label, as the player may be told (see Explain in docs/engine/explain.md).
    fn why(
        &mut self,
        of: Option<EntityId>,
        attribute: &str,
        out: &mut impl Write,
    ) -> io::Result<()>;
    fn ended(&mut self) -> bool;
    fn restart(&mut self, out: &mut impl Write) -> io::Result<()>;
    /// Runs a command only this table has. `false` if it has no such command.
    fn other(&mut self, word: &str, rest: &str, out: &mut impl Write) -> io::Result<bool>;
}

/// What earlier lines left to be answered.
#[derive(Default)]
pub struct Reader {
    /// Entities offered by `look` when several share a name, until the player
    /// chooses one by number.
    choosing: Option<Vec<EntityId>>,
    /// Set by a first `restart`, which a second one confirms. A game which
    /// has ended has nothing to lose, so it restarts at once.
    restarting: bool,
    /// An action whose next input is being asked for.
    asking: Option<(Taking, NextInput)>,
}

impl Reader {
    /// Runs one line. `true` if the player has quit.
    pub fn line(
        &mut self,
        table: &mut impl Table,
        line: &str,
        out: &mut impl Write,
    ) -> io::Result<bool> {
        let command = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let confirming = std::mem::take(&mut self.restarting);
        if let Some((mut taking, next)) = self.asking.take() {
            if command.eq_ignore_ascii_case("cancel") {
                writeln!(out, "Cancelled.\n")?;
                return Ok(false);
            }
            match chosen(&next, &command) {
                Ok(input) => {
                    taking.inputs.insert(next.name.clone(), input);
                    self.choose(table, taking, out)?;
                }
                Err(e) => {
                    writeln!(out, "Error: {e}\n")?;
                    self.asking = Some((taking, next));
                }
            }
            return Ok(false);
        }
        if let Some(choices) = self.choosing.take()
            && let Ok(n) = command.parse::<usize>()
        {
            match n.checked_sub(1).and_then(|i| choices.get(i)) {
                Some(id) => table.look(*id, out)?,
                None => writeln!(out, "Error: There is no choice {n}.\n")?,
            }
            return Ok(false);
        }
        let (word, rest) = command.split_once(' ').unwrap_or((&command, ""));
        let word = word.to_lowercase();
        match word.as_str() {
            "" => {}
            "quit" | "exit" => {
                writeln!(out, "{}", table.goodbye())?;
                return Ok(true);
            }
            "help" => writeln!(out, "{}\n", table.help())?,
            // With nothing waiting, they are typed actions.
            "yes" | "y" | "no" | "n" => {
                let picks: Option<Vec<usize>> =
                    rest.split_whitespace().map(|n| n.parse().ok()).collect();
                let Some(picks) = picks else {
                    writeln!(out, "Error: Choose by number, e.g. yes 1.\n")?;
                    return Ok(false);
                };
                if !table.answer(matches!(word.as_str(), "yes" | "y"), &picks, out)?
                    && let Some(taking) = table.take_by_name(&command, out)?
                {
                    self.choose(table, taking, out)?;
                }
            }
            "sheet" => table.sheet(rest.trim(), out)?,
            // Looking at nothing in particular shows where you are.
            "look" if rest.is_empty() => table.show_play(out)?,
            "look" => self.look(table, rest, out)?,
            "why" if rest.is_empty() => {
                writeln!(out, "Error: Why what? Name a value, e.g. why guard.\n")?;
            }
            "why" => self.why(table, rest, out)?,
            "log" => table.log(out)?,
            "timeline" => table.timeline(out)?,
            "restart" if !confirming && !table.ended() => {
                self.restarting = true;
                writeln!(
                    out,
                    "Start again from the beginning? This game will be lost. Type restart again to confirm.\n"
                )?;
            }
            "restart" => table.restart(out)?,
            _ => {
                if !table.other(&word, rest, out)? {
                    let taking = match command.parse::<usize>() {
                        Ok(n) => table.take(n, out)?,
                        Err(_) => table.take_by_name(&command, out)?,
                    };
                    if let Some(taking) = taking {
                        self.choose(table, taking, out)?;
                    }
                }
            }
        }
        Ok(false)
    }

    /// Asks for the next input of an action, or takes it once everything
    /// is chosen.
    fn choose(
        &mut self,
        table: &mut impl Table,
        taking: Taking,
        out: &mut impl Write,
    ) -> io::Result<()> {
        let choosing = match table.choosing(&taking.action, &taking.inputs, taking.actor) {
            Ok(choosing) => choosing,
            Err(e) => return writeln!(out, "Error: {e}\n"),
        };
        match choosing.next {
            None => table.submit(&taking.action, &taking.inputs, taking.actor, out),
            Some(_) if choosing.unavailable.is_some() => {
                writeln!(out, "Error: {}\n", choosing.unavailable.unwrap_or_default())
            }
            Some(next) if next.kind != "choose" => writeln!(
                out,
                "Error: {} needs a {} chosen on the map, which the page can do.\n",
                choosing.label, next.kind
            ),
            Some(next) => {
                ask(&next, &choosing.label, out)?;
                self.asking = Some((taking, next));
                Ok(())
            }
        }
    }

    /// `why <value>`, or `why <value> of <name>`, with the name matched as
    /// `look` matches it.
    fn why(&mut self, table: &mut impl Table, rest: &str, out: &mut impl Write) -> io::Result<()> {
        let Some((attribute, name)) = rest.split_once(" of ") else {
            return table.why(None, rest, out);
        };
        match table.nearby(name).as_deref() {
            Err(e) => writeln!(out, "Error: {e}\n"),
            Ok([]) => writeln!(out, "Error: There is nothing called \"{name}\" here.\n"),
            Ok([one]) => table.why(Some(one.id), attribute, out),
            Ok(many) => {
                let names: Vec<&str> = many.iter().map(|c| c.name.as_str()).collect();
                writeln!(
                    out,
                    "Error: \"{name}\" could be {}; give more of the name.\n",
                    names.join(" or ")
                )
            }
        }
    }

    fn look(&mut self, table: &mut impl Table, name: &str, out: &mut impl Write) -> io::Result<()> {
        match table.nearby(name).as_deref() {
            Err(e) => writeln!(out, "Error: {e}\n")?,
            Ok([]) => writeln!(out, "Error: There is nothing called \"{name}\" here.\n")?,
            Ok([one]) => table.look(one.id, out)?,
            Ok(many) => {
                writeln!(out, "Which one? Type its number.")?;
                for (i, e) in many.iter().enumerate() {
                    writeln!(out, "  {}. {} ({})", i + 1, e.name, e.whereabouts)?;
                }
                writeln!(out)?;
                self.choosing = Some(many.iter().map(|e| e.id).collect());
            }
        }
        Ok(())
    }
}

/// What an explanation's value is worked out from: its formula, and the
/// reads or the terms it adds up.
fn write_derived(
    value: &str,
    formula: Option<&str>,
    reads: &[Read],
    terms: &[Term],
    out: &mut impl Write,
) -> io::Result<()> {
    let read = |r: &Read, bare: bool| {
        if r.hidden {
            return UNSEEN.to_string();
        }
        let name = r.name.as_deref().unwrap_or(UNSEEN);
        let label = r.label.as_deref().unwrap_or_default();
        match bare {
            true => format!("{name}'s {label}"),
            false => format!(
                "{name}'s {label} {}",
                r.value.as_deref().unwrap_or("nothing")
            ),
        }
    };
    let adding = if terms.is_empty() { "" } else { ", adding up" };
    match formula {
        Some(f) => writeln!(out, "  {value} from {f}{adding}")?,
        None if terms.is_empty() => writeln!(out, "  {value}, from")?,
        None => writeln!(out, "  {value}{adding}")?,
    }
    if terms.is_empty() {
        for r in reads {
            writeln!(out, "    {}", read(r, false))?;
        }
    }
    // A term to a line: "+ 2 Shield". One read giving the amount
    // says it once.
    for (i, t) in terms.iter().enumerate() {
        let (sign, by) = match t.by.strip_prefix('-') {
            Some(by) => ("- ", by),
            None if i == 0 => ("", t.by.as_str()),
            None => ("+ ", t.by.as_str()),
        };
        let bare = t.reads.len() == 1 && t.reads[0].value.as_deref() == Some(by);
        let reads: Vec<String> = t.reads.iter().map(|r| read(r, bare)).collect();
        let line = format!("    {sign}{by} {}", reads.join(", "));
        writeln!(out, "{}", line.trim_end())?;
    }
    Ok(())
}

/// An explanation, as text (see Explain in docs/engine/explain.md):
///
/// ```text
/// Guard 17: How hard you are to hit.
///   15 from 10 + self.LUCK + default(self.charm.WARD, 0)
///     Hero's Luck 2
///     Amulet's Ward 3
///   + 2 Braced (cover)
///   + 1 Ducking (cover), not counted: only the highest bonus and the worst penalty count
/// ```
pub fn write_explanation(e: &Explanation, out: &mut impl Write) -> io::Result<()> {
    match &e.short {
        Some(short) => writeln!(out, "{} {}: {short}", e.label, e.value)?,
        None => writeln!(out, "{} {}", e.label, e.value)?,
    }
    match &e.start {
        Explained::Stored { value, latest } => match latest {
            Some(c) => writeln!(
                out,
                "  {value}, stored: changed from {} to {}, by {}",
                c.from.as_deref().unwrap_or("nothing"),
                c.to,
                c.cause
            )?,
            None => writeln!(out, "  {value}, stored, as it started")?,
        },
        Explained::Kept { value } => writeln!(out, "  {value}")?,
        Explained::Form { value, label, .. } => writeln!(out, "  {value}, as {label}")?,
        Explained::Derived {
            value,
            formula,
            reads,
            terms,
            ..
        } => write_derived(value, formula.as_deref(), reads, terms, out)?,
    }
    for p in &e.parts {
        let stacking = p
            .stacking
            .as_ref()
            .map(|s| format!(" ({s})"))
            .unwrap_or_default();
        let counted = match (&p.why, p.counted) {
            (Some(why), false) => format!(", not counted: {why}"),
            (None, false) => ", not counted".to_string(),
            (Some(why), true) => format!(": {why}"),
            (None, true) => String::new(),
        };
        if p.fin {
            writeln!(out, "  then {} by {}{counted}", p.by, p.label)?;
            continue;
        }
        let (sign, by) = match p.by.strip_prefix('-') {
            Some(by) => ("-", by),
            None => ("+", p.by.as_str()),
        };
        writeln!(out, "  {sign} {by} {}{stacking}{counted}", p.label)?;
    }
    if let Some(note) = &e.note {
        for n in &note.not_read {
            writeln!(out, "  Note for the GM: named, and not read: {n}")?;
        }
        for n in &note.not_named {
            writeln!(out, "  Note for the GM: read, and not named: {n}")?;
        }
    }
    writeln!(out)
}

/// What a yes chooses, from the numbers typed: the options of a Prompt's
/// inputs are numbered in one run, in order, and each number chooses its
/// option for its input (see A choice in a reaction in docs/engine/rolls.md). The engine judges the rest.
pub fn prompt_choice(inputs: &[NextInput], picks: &[usize]) -> Result<Inputs, String> {
    let total: usize = inputs.iter().map(|i| i.options.len()).sum();
    if let Some(bad) = picks.iter().find(|p| **p == 0 || **p > total) {
        return Err(format!("There is no choice {bad}."));
    }
    let mut chosen = Inputs::new();
    let mut first = 1;
    for input in inputs {
        let mine: Vec<Input> = picks
            .iter()
            .filter(|p| (first..first + input.options.len()).contains(*p))
            .map(|p| input.options[p - first].input.clone())
            .collect();
        first += input.options.len();
        let several = input.count.is_some() || input.min.is_some() || input.max.is_some();
        match (several, mine.len()) {
            (_, 0) => {}
            (true, _) => {
                chosen.insert(input.name.clone(), Input::List(mine));
            }
            (false, 1) => {
                chosen.insert(input.name.clone(), mine[0].clone());
            }
            (false, _) => return Err(format!("Choose one for {}.", input.label)),
        }
    }
    Ok(chosen)
}

#[cfg(test)]
mod tests {
    use super::{matching_action, named, request_said, waiting_words};
    use charming_rpg_engine::{ActionOption, PromptSummary, Summary, TimeRequestSummary};

    /// A summary of a seat, entity 7, whose prompt waits on `actor` and is
    /// answered as `answers` and `by` say.
    fn waiting(
        actor: u64,
        answers: &str,
        by: Option<&str>,
        dice: bool,
    ) -> (Summary, PromptSummary) {
        let summary: Summary = serde_json::from_value(serde_json::json!({
            "tick": 1, "last_entry": 1, "gm": "manual", "name": "w", "plain": "w", "player": 7,
            "free_move": {"on": false, "set_by": "system"}
        }))
        .unwrap();
        let prompt = serde_json::from_value(serde_json::json!({
            "id": 1, "actor": actor, "reaction": "r", "question": "Roll 1d20 for swing",
            "waiting": "Waiting for Ilse: Roll 1d20 for swing", "answers": answers, "by": by,
            "dice": if dice { serde_json::json!([{"die": "1d20", "sides": 20}]) } else { serde_json::json!([]) },
        }))
        .unwrap();
        (summary, prompt)
    }

    /// The terminal says who answers as the page does (see Who answers in
    /// PAGE.md).
    #[test]
    fn a_waiting_prompt_says_who_answers_as_the_page_does() {
        let (summary, own) = waiting(7, "player", Some("Ann"), true);
        assert_eq!(
            waiting_words(&summary, &own, false),
            "Waiting for you: Roll 1d20 for swing"
        );
        let (summary, theirs) = waiting(8, "player", Some("Ann"), true);
        assert_eq!(
            waiting_words(&summary, &theirs, false),
            "Waiting for Ilse's player, Ann: Roll 1d20 for swing"
        );
        assert_eq!(
            waiting_words(&summary, &theirs, true),
            "Waiting for Ilse's player, Ann: Roll 1d20 for swing"
        );
        let (summary, gms) = waiting(8, "gm", None, true);
        assert_eq!(
            waiting_words(&summary, &gms, false),
            "Waiting for the GM, for Ilse: Roll 1d20 for swing"
        );
        assert_eq!(
            waiting_words(&summary, &gms, true),
            "Your roll for Ilse: Roll 1d20 for swing"
        );
        let (summary, asked) = waiting(8, "gm", None, false);
        assert_eq!(
            waiting_words(&summary, &asked, true),
            "Your answer for Ilse: Roll 1d20 for swing"
        );
        // Not told who answers: as written
        let (summary, unknown) = waiting(8, "", None, false);
        assert_eq!(
            waiting_words(&summary, &unknown, false),
            "Waiting for Ilse: Roll 1d20 for swing"
        );
    }

    fn request(asked_by: &[&str], held: bool) -> TimeRequestSummary {
        serde_json::from_value(serde_json::json!({
            "amount": 1, "text": "1 round", "reasons": ["Steady Aim"],
            "asked_by": asked_by, "held": held
        }))
        .unwrap()
    }

    #[test]
    fn a_request_is_named_by_who_asked() {
        assert_eq!(
            request_said(&request(&["Wren"], false)),
            "Wren asks for 1 round (Steady Aim)"
        );
        assert_eq!(
            request_said(&request(&["Wren", "Ada", "Bo"], true)),
            "Wren, Ada and Bo ask for 1 round (Steady Aim)"
        );
        // No one named: as before, reasons only once held
        assert_eq!(request_said(&request(&[], false)), "1 round requested");
        assert_eq!(
            request_said(&request(&[], true)),
            "1 round requested (Steady Aim)"
        );
    }

    fn option(label: &str) -> ActionOption {
        serde_json::from_value(serde_json::json!({
            "action": "x", "inputs": {}, "label": label
        }))
        .unwrap()
    }

    #[test]
    fn typed_words_match_the_name_of_an_action_and_not_its_chance() {
        let actions = [
            option("Throw Stone at Rabbit (60%, miss and Rabbit run)"),
            option("Run away"),
        ];
        let mut said = Vec::new();
        let found = matching_action(&actions, "run", &mut said).unwrap();
        assert_eq!(found, Some(2), "{}", String::from_utf8_lossy(&said));
        let found = matching_action(&actions, "throw", &mut said).unwrap();
        assert_eq!(found, Some(1));
    }

    #[test]
    fn what_is_in_brackets_is_not_the_name_of_an_action() {
        assert_eq!(
            named("Throw Stone at Rabbit (60%, miss and Rabbit run)"),
            "Throw Stone at Rabbit "
        );
        assert_eq!(named("Go (far (really)) home"), "Go  home");
        assert_eq!(named("Wait"), "Wait");
        assert_eq!(named("Odd ) one"), "Odd ) one");
    }
}
