//! Writing view models as plain text, for the TTY and for the client of the
//! API server (see Rendering in docs/server/terminal.md), so both look the same.

use std::io::Write;

use charming_rpg_engine::sheet::{Cell, Key, PartModel, SheetModel};
use charming_rpg_engine::{ActionOption, At, NamedList, PanelModel, ViewModel};

/// What a terminal is shown for a character which would act on it: the
/// control characters of C0 (but for the line end and the tab), DEL and C1,
/// which a name or a message from a world or another player could use to
/// rewrite the screen, set its title or write to the clipboard. The ones
/// which would act are shown as their pictures, so the text can be read.
pub fn plain(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' | '\t' => shown.push(c),
            // The Control Pictures block, `\u{2400}` for NUL, `\u{241B}` for ESC
            '\u{0}'..='\u{1f}' => {
                shown.push(char::from_u32(0x2400 + u32::from(c)).unwrap_or('\u{fffd}'))
            }
            '\u{7f}' => shown.push('\u{2421}'),
            '\u{80}'..='\u{9f}' => shown.push_str(&format!("\\x{:02x}", u32::from(c))),
            _ => shown.push(c),
        }
    }
    shown
}

/// A writer which shows only what is safe on a terminal (see `plain`), so
/// everything the CLI prints, from content, a world or a server, is held to
/// it in one place.
pub struct Plain<W> {
    inner: W,
    /// The start of a character not yet whole
    carry: Vec<u8>,
}

impl<W: Write> Plain<W> {
    pub fn new(inner: W) -> Self {
        Plain {
            inner,
            carry: Vec::new(),
        }
    }
}

impl<W: Write> Write for Plain<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.carry.extend_from_slice(buf);
        let mut taken = 0;
        let mut shown = String::new();
        loop {
            match std::str::from_utf8(&self.carry[taken..]) {
                Ok(text) => {
                    shown.push_str(&plain(text));
                    taken = self.carry.len();
                    break;
                }
                Err(e) => {
                    let good = taken + e.valid_up_to();
                    if let Ok(text) = std::str::from_utf8(&self.carry[taken..good]) {
                        shown.push_str(&plain(text));
                    }
                    match e.error_len() {
                        // Not whole yet, so it waits for the rest
                        None => {
                            taken = good;
                            break;
                        }
                        Some(n) => {
                            shown.push('\u{fffd}');
                            taken = good + n;
                        }
                    }
                }
            }
        }
        self.carry.drain(..taken);
        self.inner.write_all(shown.as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

/// Writes a view, one panel after another, then any errors in it.
pub fn write_view(view: &ViewModel, out: &mut impl Write) -> std::io::Result<()> {
    if let Some(sheet) = &view.sheet {
        write_sheet(sheet, out)?;
    }
    write_panels(view, out)?;
    for error in &view.errors {
        writeln!(out, "Error: {error}")?;
    }
    if !view.errors.is_empty() {
        writeln!(out)?;
    }
    Ok(())
}

pub fn write_panels(view: &ViewModel, out: &mut impl Write) -> std::io::Result<()> {
    for panel in &view.panels {
        match panel {
            PanelModel::Attributes {
                title,
                description,
                effects,
                sustaining,
                rows,
                ..
            } => {
                writeln!(out, "== {title} ==")?;
                if !description.is_empty() {
                    writeln!(out, "{}", charming_rpg_dsl::prose::plain(description))?;
                }
                for effect in effects {
                    let stacks = effect.stacks.map_or(String::new(), |n| format!(" {n}"));
                    // The game's words for it, as its larger units say it.
                    let left = match (&effect.left_text, effect.left, &effect.unit) {
                        (Some(text), ..) => format!(", {text} left"),
                        (None, Some(1), Some(unit)) => format!(", 1 {unit} left"),
                        (None, Some(n), Some(unit)) => format!(", {n} {unit}s left"),
                        _ => String::new(),
                    };
                    writeln!(out, "Status: {}{stacks}{left}", effect.label)?;
                }
                for kept in sustaining {
                    writeln!(out, "Keeping up: {}", kept.text)?;
                }
                for row in rows {
                    let beneath = row
                        .underlying
                        .as_ref()
                        .map_or(String::new(), |u| format!(" (underneath {u})"));
                    let suffix = if row.derived { " (derived)" } else { "" };
                    writeln!(out, "{}: {}{beneath}{suffix}", row.label, row.value)?;
                }
            }
            PanelModel::Summary {
                title, text, lists, ..
            } => {
                writeln!(out, "== {title} ==")?;
                if !text.is_empty() {
                    writeln!(out, "{text}")?;
                }
                write_lists(lists, out)?;
            }
            PanelModel::EntityList { title, lists } => {
                writeln!(out, "== {title} ==")?;
                write_lists(lists, out)?;
            }
            PanelModel::Actions { actions } => {
                writeln!(out, "Actions:")?;
                if actions.is_empty() {
                    writeln!(out, "  none")?;
                }
                for (i, a) in actions.iter().enumerate() {
                    writeln!(out, "  {}. {}", i + 1, action_text(a))?;
                }
            }
            PanelModel::Log { lines } => {
                writeln!(out, "Log:")?;
                for line in lines {
                    writeln!(out, "  {line}")?;
                }
            }
            // Positions as text, as a terminal has no picture of a map.
            PanelModel::Map { name, tokens, .. } => {
                writeln!(out, "== {name} ==")?;
                for token in tokens {
                    let At(at) = token.at;
                    writeln!(out, "{} at ({}, {})", token.name, at.x, at.y)?;
                }
            }
            // A kind from a newer server, which is left out.
            PanelModel::Unknown => continue,
        }
        writeln!(out)?;
    }
    Ok(())
}

fn write_lists(lists: &[NamedList], out: &mut impl Write) -> std::io::Result<()> {
    for list in lists {
        let names = if list.names.is_empty() {
            "none".to_string()
        } else {
            list.names.join(", ")
        };
        writeln!(out, "{}: {names}", list.label)?;
    }
    Ok(())
}

pub fn action_text(a: &ActionOption) -> String {
    let label = noted(&a.label, a.note.as_deref());
    match &a.unavailable {
        Some(reason) => format!("{label} (unavailable: {reason})"),
        None => label,
    }
}

/// An option's label, with its note after it in brackets, e.g. `Villager
/// [Neutral]` (see Several inputs in docs/dsl/actions.md).
pub fn noted(label: &str, note: Option<&str>) -> String {
    match note {
        Some(note) => format!("{label} [{note}]"),
        None => label.to_string(),
    }
}

/// Writes a page of a sheet, each component in its plain form (see Sheets in the terminal
/// in docs/server/terminal.md): a stat or a row `Label: value`, a track `7 of 10`, chips a
/// list, a list a table, a figure its slots.
pub fn write_sheet(sheet: &SheetModel, out: &mut impl Write) -> std::io::Result<()> {
    writeln!(out, "== {} ==", sheet.title)?;
    if sheet.pages.len() > 1 {
        let tabs: Vec<String> = sheet
            .pages
            .iter()
            .map(|p| {
                if p.name == sheet.page {
                    format!("[{}]", p.label)
                } else {
                    format!("{} (sheet {})", p.label, p.name)
                }
            })
            .collect();
        writeln!(out, "Pages: {}", tabs.join(", "))?;
    }
    for group in sheet.columns.iter().flat_map(|c| &c.groups) {
        writeln!(out, "-- {} --", group.label)?;
        write_parts(&group.parts, &sheet.key, "", out)?;
    }
    for error in &sheet.errors {
        writeln!(out, "Error: {error}")?;
    }
    writeln!(out)
}

fn write_parts(
    parts: &[PartModel],
    key: &Key,
    indent: &str,
    out: &mut impl Write,
) -> std::io::Result<()> {
    let mark = |m: &Option<String>| match m {
        Some(name) => {
            let label = key
                .marks
                .iter()
                .find(|k| k.name == *name)
                .map_or(name.as_str(), |k| k.label.as_str());
            format!(" [{label}]")
        }
        None => String::new(),
    };
    let from = |s: &Option<charming_rpg_engine::sheet::SourceRef>| match s {
        Some(s) => format!(" (from {})", s.name),
        None => String::new(),
    };
    for part in parts {
        match part {
            PartModel::Card { label, parts, .. } => {
                if let Some(label) = label {
                    writeln!(out, "{indent}{label}:")?;
                }
                write_parts(parts, key, &format!("{indent}  "), out)?;
            }
            PartModel::Stat {
                label,
                value,
                small,
                source,
                ..
            } => {
                let small = small
                    .as_ref()
                    .map_or(String::new(), |s| format!(" ({})", cell_text(s)));
                // A stat with no label, e.g. a modifier on its ability's card,
                // is its value alone.
                let named = if label.is_empty() {
                    String::new()
                } else {
                    format!("{label}: ")
                };
                writeln!(
                    out,
                    "{indent}{named}{}{small}{}",
                    cell_text(value),
                    from(source)
                )?;
            }
            PartModel::Row {
                label,
                value,
                mark: m,
                source,
                ..
            } => writeln!(
                out,
                "{indent}{label}: {}{}{}",
                cell_text(value),
                mark(m),
                from(source)
            )?,
            PartModel::Track {
                label,
                value,
                max,
                back,
                ..
            } => {
                let back = back.as_ref().map_or(String::new(), |b| format!(" ({b})"));
                writeln!(
                    out,
                    "{indent}{label}: {} of {}{back}",
                    cell_text(value),
                    cell_text(max)
                )?;
            }
            PartModel::Chips {
                label,
                chips,
                empty,
                error,
                ..
            } => {
                let text = if error.is_some() {
                    "—".to_string()
                } else if chips.is_empty() {
                    empty.clone().unwrap_or_else(|| "none".into())
                } else {
                    let shown: Vec<String> = chips
                        .iter()
                        .map(|c| format!("{}{}{}", c.text, mark(&c.mark), from(&c.source)))
                        .collect();
                    shown.join(", ")
                };
                writeln!(out, "{indent}{label}: {text}")?;
            }
            PartModel::Text { label, value, .. } => {
                writeln!(out, "{indent}{label}: {}", cell_text(value))?;
            }
            PartModel::List {
                label,
                columns,
                entries,
                ..
            } => {
                writeln!(out, "{indent}{label}:")?;
                if entries.is_empty() {
                    writeln!(out, "{indent}  none")?;
                }
                let mut heading = None;
                for e in entries {
                    if e.group.is_some() && e.group != heading {
                        heading = e.group.clone();
                        writeln!(out, "{indent}  {}:", heading.as_deref().unwrap_or_default())?;
                    }
                    let cells: Vec<String> = columns
                        .iter()
                        .zip(&e.cells)
                        .map(|(c, v)| format!("{}: {}", c.label, cell_text(v)))
                        .collect();
                    let cells = if cells.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", cells.join(", "))
                    };
                    let can = e
                        .actions
                        .first()
                        .map_or(String::new(), |a| format!(" [{}]", action_text(a)));
                    writeln!(
                        out,
                        "{indent}  {}{}{cells}{}{can}",
                        e.name,
                        mark(&e.mark),
                        from(&e.source)
                    )?;
                }
            }
            PartModel::Abilities {
                label,
                abilities,
                empty,
                ..
            } => {
                let names: Vec<String> = abilities
                    .iter()
                    .map(|a| match (&a.ready_label, a.ready) {
                        (Some(r), true) => format!("{} ({})", a.name, r.to_lowercase()),
                        _ => a.name.clone(),
                    })
                    .collect();
                let names = if names.is_empty() {
                    empty.clone().unwrap_or_else(|| "none".into())
                } else {
                    names.join(", ")
                };
                writeln!(out, "{indent}{label}: {names}")?;
            }
            PartModel::Figure { slots, .. } => {
                for s in slots {
                    writeln!(out, "{indent}{}: {}", s.label, cell_text(&s.holds))?;
                }
            }
            PartModel::Actions { label, buttons, .. } => {
                let names: Vec<String> = buttons
                    .iter()
                    .map(|b| match (&b.option, &b.unavailable) {
                        (Some(o), _) => action_text(o),
                        (None, Some(why)) => format!("{} (unavailable: {why})", b.label),
                        (None, None) => b.label.clone(),
                    })
                    .collect();
                writeln!(out, "{indent}{label}: {}", names.join(", "))?;
            }
            PartModel::Journal { label, lines, .. } => {
                writeln!(out, "{indent}{label}:")?;
                for line in lines {
                    writeln!(out, "{indent}  {line}")?;
                }
            }
            PartModel::Seats { label, seats, .. } => {
                writeln!(out, "{indent}{label}:")?;
                for s in seats {
                    let player = s
                        .player
                        .as_ref()
                        .map_or(String::new(), |p| format!(", played by {p}"));
                    writeln!(out, "{indent}  {}: {}{player}", s.seat_name, s.name)?;
                }
            }
            PartModel::Preview {
                label, rows, error, ..
            } => {
                writeln!(out, "{indent}{label}:")?;
                if let Some(e) = error {
                    writeln!(out, "{indent}  ({e})")?;
                }
                for r in rows {
                    writeln!(out, "{indent}  {}: {} -> {}", r.label, r.before, r.after)?;
                }
            }
            // Another sheet inside this one: its name, then its pages'
            // groups, or its form's parts, indented.
            PartModel::Sheet {
                label,
                title,
                pages,
                form,
                ..
            } => {
                writeln!(out, "{indent}{}:", label.as_deref().unwrap_or(title))?;
                let inner = format!("{indent}  ");
                for g in pages
                    .iter()
                    .flat_map(|p| &p.columns)
                    .flat_map(|c| &c.groups)
                {
                    writeln!(out, "{inner}{}:", g.label)?;
                    write_parts(&g.parts, key, &format!("{inner}  "), out)?;
                }
                if let Some(f) = form {
                    write_parts(&f.parts, key, &inner, out)?;
                }
            }
            PartModel::Unknown => {}
        }
    }
    Ok(())
}

/// A value as the TTY shows it.
fn cell_text(cell: &Cell) -> String {
    if cell.hidden {
        return "?".into();
    }
    cell.text.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_are_shown_not_acted_on() {
        let hostile = "a\u{1b}]52;c;eA==\u{7}b\u{1b}[2Jc\u{9b}d\u{7f}e\rf";
        let shown = plain(hostile);
        assert!(!shown.chars().any(|c| c.is_control()), "{shown:?}");
        assert!(shown.contains("]52;c;eA=="));
        assert_eq!(
            plain("one\n\ttwo, \u{e9}\u{1f600}"),
            "one\n\ttwo, \u{e9}\u{1f600}"
        );
    }

    #[test]
    fn a_description_is_shown_with_its_marks_taken_out() {
        let panel: PanelModel = serde_json::from_str(
            r#"{"kind":"attributes","entity":1,"title":"Star","description":"**Star.** A *bright* one.\n\n- Burns\n- Shines","rows":[]}"#,
        )
        .unwrap();
        let view: ViewModel = serde_json::from_value(serde_json::json!({
            "panels": [panel], "errors": []
        }))
        .unwrap();
        let mut out = Vec::new();
        write_panels(&view, &mut out).unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "== Star ==\nStar. A bright one.\n\n- Burns\n- Shines\n\n"
        );
    }

    #[test]
    fn a_status_says_its_time_left_in_the_games_words() {
        let panel: PanelModel = serde_json::from_value(serde_json::json!({
            "kind": "attributes", "entity": 1, "title": "Sam", "description": "", "rows": [],
            "effects": [
                {"instance": 5, "status": "rested", "label": "Rested", "left": 100, "unit": "round", "left_text": "10 minutes"},
                {"instance": 6, "status": "wet", "label": "Wet", "left": 3, "unit": "round"}
            ]
        }))
        .unwrap();
        let view: ViewModel =
            serde_json::from_value(serde_json::json!({ "panels": [panel], "errors": [] })).unwrap();
        let mut out = Vec::new();
        write_panels(&view, &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        assert!(out.contains("Status: Rested, 10 minutes left\n"), "{out}");
        assert!(out.contains("Status: Wet, 3 rounds left\n"), "{out}");
    }

    #[test]
    fn the_writer_holds_split_characters_and_bad_bytes() {
        let mut out = Vec::new();
        let mut plain_out = Plain::new(&mut out);
        let e = "\u{e9}".as_bytes();
        plain_out.write_all(&[b'x', e[0]]).unwrap();
        plain_out.write_all(&[e[1], 0x1b, 0xff, b'y']).unwrap();
        assert_eq!(String::from_utf8(out).unwrap(), "x\u{e9}\u{241b}\u{fffd}y");
    }
}
