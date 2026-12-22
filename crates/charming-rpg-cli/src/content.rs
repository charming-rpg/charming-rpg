//! What is said of game content: `charming-rpg check`, `graph`, `design`, `dice`
//! and `fmt`.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Checks the game in `dirs`, with its layers. With `warnings_as_errors`, a
/// warning fails it as an error does, as GCC's `-Werror` does.
pub(super) fn check(
    dirs: &[PathBuf],
    layers: &charming_rpg_dsl::Layers,
    warnings_as_errors: bool,
) -> ExitCode {
    match charming_rpg_engine::draft::check_dirs_with(dirs, layers) {
        Ok(warnings) => {
            for warning in &warnings {
                eprintln!("{warning}");
            }
            let n = warnings.len();
            if warnings_as_errors && n > 0 {
                println!(
                    "No errors found, but {n} warning{}, which --warnings-as-errors makes errors.",
                    if n == 1 { "" } else { "s" }
                );
                return ExitCode::FAILURE;
            }
            println!("No errors found.");
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprint!("{}", failure.render());
            ExitCode::FAILURE
        }
    }
}

/// What the graph finds wrong, as warnings (see What the graph answers in
/// MVP44.md). Finding something is not a failure, as each may be meant.
pub(super) fn graph_findings(dirs: &[PathBuf]) -> ExitCode {
    let game = match charming_rpg_dsl::load_dirs(dirs) {
        Ok(game) => game,
        Err(failure) => {
            eprint!("{}", failure.render());
            return ExitCode::FAILURE;
        }
    };
    let found = charming_rpg_dsl::graph::findings(&game);
    for f in &found {
        println!("{}", game.sources.render_warning(&f.diagnostic()));
    }
    let n = found.len();
    println!("{n} finding{}", if n == 1 { "" } else { "s" });
    ExitCode::SUCCESS
}

/// What a scenario may add, and each kind's form (see Forms derived from
/// the game system in MVP44.md).
/// A sheet made from a kind's sections, for a type with none (see The
/// editor in MVP44.md), written out as HCL.
pub(super) fn draft_sheet(dirs: &[PathBuf], wanted: &str, name: Option<&str>) -> ExitCode {
    let game = match charming_rpg_dsl::load_dirs(dirs) {
        Ok(game) => game,
        Err(failure) => {
            eprint!("{}", failure.render());
            return ExitCode::FAILURE;
        }
    };
    let graph = charming_rpg_dsl::graph::Graph::of(&game);
    let kinds = charming_rpg_dsl::design::kinds(&game, &graph);
    let Some(kind) = kinds
        .iter()
        .find(|k| k.entity_type == wanted)
        .or_else(|| kinds.iter().find(|k| k.id == wanted))
    else {
        let all: Vec<&str> = kinds.iter().map(|k| k.entity_type.as_str()).collect();
        eprintln!(
            "Error: `{wanted}` is no type this game's definitions are made of; they are {}",
            all.join(", ")
        );
        return ExitCode::FAILURE;
    };
    if let Some(sheet) = &kind.sheet {
        eprintln!(
            "Note: `{}` has a sheet with a card already, `{sheet}`; this one is made from its sections",
            kind.entity_type
        );
    }
    print!(
        "{}",
        charming_rpg_dsl::design::draft_sheet(&game, kind, name.unwrap_or(&kind.entity_type))
    );
    ExitCode::SUCCESS
}

/// What `charming-rpg dice` is asked beyond the chance of each total.
pub(super) struct Asked {
    pub(super) at_least: Option<i64>,
    pub(super) at_most: Option<i64>,
    pub(super) less: Option<Vec<String>>,
}

/// The chances of dice, counted exactly (see Counting dice in MVP44.md).
pub(super) fn dice(notation: &str, system: Option<&Path>, asked: &Asked, format: &str) -> ExitCode {
    use charming_rpg_engine::chances::Chances;

    let game = match system {
        Some(dir) => match charming_rpg_dsl::load_system(dir) {
            Ok(game) => Some(game),
            Err(failure) => {
                eprint!("{}", failure.render());
                return ExitCode::FAILURE;
            }
        },
        None => None,
    };
    let c = match Chances::of(notation, game.as_ref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Error: {e}");
            if system.is_none() && notation.contains('[') {
                eprintln!("A declared die needs its game system: --system <SYSTEM DIR>");
            }
            return ExitCode::FAILURE;
        }
    };
    if asked.less.as_ref().is_some_and(|l| l.len() != 2) {
        eprintln!(
            "Error: --less takes two symbols, one less the other, e.g. --less success,failure"
        );
        return ExitCode::FAILURE;
    }
    if let Some([one, other]) = asked.less.as_deref() {
        for s in [one, other] {
            if !c.symbols.contains(s) {
                eprintln!(
                    "Error: no die of `{}` shows `{s}`; {}",
                    c.notation,
                    if c.symbols.is_empty() {
                        "they show no symbols".to_string()
                    } else {
                        format!("they show {}", c.symbols.join(", "))
                    }
                );
                return ExitCode::FAILURE;
            }
        }
    }
    let less = asked.less.as_deref().and_then(|l| match l {
        [one, other] => Some((one.as_str(), other.as_str(), c.less(one, other))),
        _ => None,
    });
    if format == "json" {
        use charming_rpg_engine::chances::{Report, Shown};
        let less = asked.less.as_deref().and_then(|l| match l {
            [one, other] => Some((one.as_str(), other.as_str())),
            _ => None,
        });
        let fixed = charming_rpg_dsl::decimal::Decimal::ZERO;
        let mut out = match serde_json::to_value(Report::of(&c, fixed, less)) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("Error: {e}");
                return ExitCode::FAILURE;
            }
        };
        // Every total, which a chart of more than its bars would bin.
        out["totals"] = c
            .rows()
            .iter()
            .map(|r| {
                serde_json::json!({
                    "total": r.total,
                    "chance": Shown::from(&r.chance),
                    "at_least": Shown::from(&r.at_least),
                    "at_most": Shown::from(&r.at_most),
                })
            })
            .collect();
        if let Some(n) = asked.at_least {
            out["at_least"] =
                serde_json::json!({ "total": n, "chance": Shown::from(&c.at_least(n)) });
        }
        if let Some(n) = asked.at_most {
            out["at_most"] =
                serde_json::json!({ "total": n, "chance": Shown::from(&c.at_most(n)) });
        }
        return match serde_json::to_string_pretty(&out) {
            Ok(text) => {
                println!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    println!("{}", c.notation);
    if c.goes_beyond() {
        let followed = match c.explosions {
            0 => "Explosions are not followed, as there are too many dice to".to_string(),
            1 => "Each die is followed to 1 explosion".to_string(),
            n => format!("Each die is followed to {n} explosions"),
        };
        println!(
            "{followed}; {} of the ways go further, so a chance they may count in is a range which holds the truth",
            c.beyond_chance().shown(2)
        );
    }
    if c.binned() {
        println!(
            "Too many results to count one total at a time, so totals are counted in bins of {}: each chance of a total is a range which holds the truth",
            c.width
        );
    }
    if c.numbered {
        let most = c
            .most()
            .map_or("no most, as dice explode".into(), |m| format!("most {m}"));
        println!(
            "Least {}, {most}, average {}",
            c.least(),
            c.average_shown(2)
        );
        if let Some(n) = asked.at_least {
            println!("At least {n}: {}", c.at_least(n).shown(2));
        }
        if let Some(n) = asked.at_most {
            println!("At most {n}: {}", c.at_most(n).shown(2));
        }
        println!();
        let rows: Vec<[String; 4]> = c
            .rows()
            .iter()
            .map(|r| {
                let total = if c.binned() {
                    format!("{}-{}", r.total, r.total + c.width - 1)
                } else {
                    r.total.to_string()
                };
                [
                    total,
                    r.chance.short(2),
                    r.at_least.short(2),
                    r.at_most.short(2),
                ]
            })
            .collect();
        table(&["Total", "Chance", "At least", "At most"], &rows);
    }
    for s in &c.symbols {
        let counts = c.symbol(s).unwrap_or_default();
        println!();
        let rows: Vec<[String; 3]> = counts
            .iter()
            .map(|(n, ch)| {
                [
                    n.to_string(),
                    ch.short(2),
                    c.symbol_at_least(s, *n).short(2),
                ]
            })
            .collect();
        table(&[s.as_str(), "Chance", "At least"], &rows);
    }
    if let Some((one, other, by)) = &less {
        println!();
        let rows: Vec<[String; 2]> = by
            .iter()
            .map(|(n, ch)| [n.to_string(), ch.short(2)])
            .collect();
        table(&[&format!("{one} less {other}"), "Chance"], &rows);
    }
    ExitCode::SUCCESS
}

/// Prints rows under a header, each column right-aligned to its widest.
pub(super) fn table<const N: usize>(header: &[&str; N], rows: &[[String; N]]) {
    let mut widths = header.map(str::len);
    for row in rows {
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.len());
        }
    }
    let line = |cells: Vec<&str>| {
        let padded: Vec<String> = cells
            .iter()
            .zip(&widths)
            .map(|(c, w)| format!("{c:>w$}"))
            .collect();
        println!("{}", padded.join("  "));
    };
    line(header.to_vec());
    for row in rows {
        line(row.iter().map(String::as_str).collect());
    }
}

pub(super) fn design(dirs: &[PathBuf], kind: Option<&str>, format: &str) -> ExitCode {
    let game = match charming_rpg_dsl::load_dirs(dirs) {
        Ok(game) => game,
        Err(failure) => {
            eprint!("{}", failure.render());
            return ExitCode::FAILURE;
        }
    };
    let graph = charming_rpg_dsl::graph::Graph::of(&game);
    let mut kinds = charming_rpg_dsl::design::kinds(&game, &graph);
    if let Some(wanted) = kind {
        kinds.retain(|k| k.id == wanted);
        if kinds.is_empty() {
            let all: Vec<String> = charming_rpg_dsl::design::kinds(&game, &graph)
                .into_iter()
                .map(|k| k.id)
                .collect();
            eprintln!(
                "Error: `{wanted}` is no kind this game offers; the kinds are {}",
                all.join(", ")
            );
            return ExitCode::FAILURE;
        }
    }
    if format == "json" {
        return match serde_json::to_string_pretty(&kinds) {
            Ok(text) => {
                println!("{text}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("Error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    for k in &kinds {
        let made = match &k.table {
            Some(t) => format!("rows of table {t}"),
            None => "definitions written as blocks".into(),
        };
        let made = if k.count == 1 {
            made.replacen("rows", "row", 1)
                .replacen("definitions", "definition", 1)
        } else {
            made
        };
        println!("{} - {}: {} {made}", k.id, k.label, k.count);
        if kind.is_none() {
            continue;
        }
        if let Some(sheet) = &k.sheet {
            println!("  Preview: the card of sheet {sheet}");
        }
        if !k.filters.is_empty() {
            println!("  Filters: {}", k.filters.join(", "));
        }
        for part in &k.parts {
            println!(
                "  Part: a row of {} ({}), naming it in {}",
                part.table, part.count, part.column
            );
        }
        for section in &k.sections {
            println!("  {}", section.label);
            for name in &section.fields {
                let Some(f) = k.fields.iter().find(|f| f.name == *name) else {
                    continue;
                };
                let mut line = format!("    {} - {} ({}", f.name, f.label, f.ty);
                if !f.values.is_empty() {
                    line.push_str(&format!(": {}", f.values.join(", ")));
                }
                if let Some(d) = &f.default {
                    line.push_str(&format!(", or {d}"));
                }
                if f.key {
                    line.push_str(", the key");
                }
                line.push(')');
                if let Some(h) = &f.help {
                    line.push_str(&format!(": {h}"));
                }
                println!("{line}");
            }
        }
        for finding in &k.findings {
            println!("  Finding: {finding}");
        }
    }
    ExitCode::SUCCESS
}

/// Flags, choices and statuses as states (see The graph in MVP44.md).
pub(super) fn graph_states(dirs: &[PathBuf], focus: Option<&str>, format: &str) -> ExitCode {
    use charming_rpg_dsl::graph;
    let game = match charming_rpg_dsl::load_dirs(dirs) {
        Ok(game) => game,
        Err(failure) => {
            eprint!("{}", failure.render());
            return ExitCode::FAILURE;
        }
    };
    let mut machines = graph::states(&game);
    if let Some(focus) = focus {
        let ids: Vec<String> = match graph::Graph::of(&game).find(focus) {
            Ok(nodes) => nodes.iter().map(|n| n.id.clone()).collect(),
            Err(e) => {
                eprintln!("Error: {e}");
                return ExitCode::FAILURE;
            }
        };
        machines.retain(|m| ids.contains(&m.id));
        if machines.is_empty() {
            eprintln!("Error: `{focus}` is not a flag, a choice or a status the rules move");
            return ExitCode::FAILURE;
        }
    }
    let text = match format {
        "mermaid" => graph::states_to_mermaid(&machines),
        "dot" => graph::states_to_dot(&machines),
        "json" => match serde_json::to_string_pretty(&machines) {
            Ok(text) => text + "\n",
            Err(e) => {
                eprintln!("Error: {e}");
                return ExitCode::FAILURE;
            }
        },
        _ => {
            eprintln!("Error: states are written as json, mermaid or dot");
            return ExitCode::FAILURE;
        }
    };
    print!("{text}");
    ExitCode::SUCCESS
}

pub(super) fn look(up: bool, down: bool) -> charming_rpg_dsl::graph::Look {
    use charming_rpg_dsl::graph::Look;
    match (up, down) {
        (true, _) => Look::Up,
        (_, true) => Look::Down,
        _ => Look::Both,
    }
}

/// Writes a graph of the game files (see The graph in MVP44.md).
pub(super) fn graph(
    dirs: &[PathBuf],
    question: &charming_rpg_dsl::graph::Question,
    hide: &[String],
    format: &str,
) -> ExitCode {
    let game = match charming_rpg_dsl::load_dirs(dirs) {
        Ok(game) => game,
        Err(failure) => {
            eprint!("{}", failure.render());
            return ExitCode::FAILURE;
        }
    };
    let graph = match charming_rpg_dsl::graph::Graph::of(&game).answer_without(question, hide) {
        Ok(graph) => graph,
        Err(e) => {
            eprintln!("Error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let text = match format {
        "dot" => graph.to_dot(),
        "mermaid" => graph.to_mermaid(),
        "svg" => graph.to_svg(),
        _ => match serde_json::to_string_pretty(&serde_json::json!({
            "nodes": graph.nodes,
            "wires": graph.wires,
            "layout": graph.layout(),
        })) {
            Ok(text) => text + "\n",
            Err(e) => {
                eprintln!("Error: {e}");
                return ExitCode::FAILURE;
            }
        },
    };
    print!("{text}");
    ExitCode::SUCCESS
}

/// Checks a scenario as the chapter after another (see Checking first
/// in docs/engine/worlds.md). Both are checked in full first.
pub(super) fn check_after(after: &Path, dirs: &[PathBuf], warnings_as_errors: bool) -> ExitCode {
    let [system, scenario] = dirs else {
        eprintln!("Error: --after needs two directories: the game system and the scenario");
        return ExitCode::FAILURE;
    };
    let games = (
        charming_rpg_dsl::load_game(system, after),
        charming_rpg_dsl::load_game(system, scenario),
    );
    let (before, next) = match games {
        (Ok(before), Ok(next)) => (before, next),
        (first, second) => {
            for failure in [first.err(), second.err()].into_iter().flatten() {
                eprint!("{}", failure.render());
            }
            return ExitCode::FAILURE;
        }
    };
    let found = charming_rpg_dsl::chapters::check_chapter(&before, &next);
    eprint!("{}", found.render(&next));
    let (errors, warnings) = (found.errors.len(), found.warnings.len());
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    println!(
        "{errors} error{}, {warnings} warning{}.",
        plural(errors),
        plural(warnings)
    );
    if errors > 0 || (warnings_as_errors && warnings > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// Formats the `.charmrpg` files in each directory, or with `--check` only reports
/// which are not formatted.
pub(super) fn fmt(dirs: &[PathBuf], check_only: bool) -> ExitCode {
    let mut unformatted = 0;
    let mut failed = 0;
    for dir in dirs {
        // Text kept in files of its own is not HCL, and is kept as written
        let mut paths: Vec<PathBuf> = match charming_rpg_dsl::hcl_files(dir) {
            Ok(paths) => paths
                .into_iter()
                .filter(|p| charming_rpg_dsl::is_content_file(p))
                .collect(),
            Err(e) => {
                eprintln!("Error: cannot read {}: {e}", dir.display());
                return ExitCode::FAILURE;
            }
        };
        paths.sort();
        for path in paths {
            let text = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("Error: cannot read {}: {e}", path.display());
                    return ExitCode::FAILURE;
                }
            };
            // Files with syntax errors are not formatted, as the layout of
            // broken code cannot be trusted.
            let shown = path.display().to_string();
            if let Err(error) = charming_rpg_dsl::check_syntax(&shown, &text) {
                eprint!("{error}");
                eprintln!("{shown} was not formatted, because of the syntax error above\n");
                failed += 1;
                continue;
            }
            // How comments are written, as warnings which fail nothing (see
            // Write comments as terraform-docs reads them in
            // docs/SCENARIO_DESIGN.md)
            if check_only {
                for w in charming_rpg_dsl::fmt::comment_warnings(&text) {
                    eprintln!("{shown}:{}: warning: {}", w.line, w.message);
                }
            }
            let formatted = charming_rpg_dsl::fmt::format(&text);
            if formatted == text {
                continue;
            }
            if let Err(error) = charming_rpg_dsl::check_syntax(&shown, &formatted) {
                eprintln!(
                    "Error: formatting {shown} would break it, so it was left unchanged:\n{error}"
                );
                failed += 1;
                continue;
            }
            unformatted += 1;
            if check_only {
                println!("{} is not formatted", path.display());
            } else if let Err(e) = std::fs::write(&path, formatted) {
                eprintln!("Error: cannot write {}: {e}", path.display());
                return ExitCode::FAILURE;
            } else {
                println!("Formatted {}", path.display());
            }
        }
    }
    if failed > 0 || (check_only && unformatted > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
