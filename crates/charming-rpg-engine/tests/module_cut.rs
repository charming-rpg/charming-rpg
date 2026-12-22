//! The game the browser's module is sent is cut down to what a draft can
//! reach (see What the module is sent in docs/page/module.md), and makes the
//! same characters as the whole game: a robot makes characters in both, step
//! by step, and everything either says about them must be the same.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

mod support;

use std::fmt::Debug;
use std::path::PathBuf;

use charming_rpg_dsl::decimal::Decimal;
use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Draft, Request, StepView, StepViewKind};

/// The game as the server writes it for the module and the module reads it:
/// no source spans, in the API's form.
fn sent(game: &GameDefinition) -> GameDefinition {
    let json =
        charming_rpg_dsl::wire::module(|| serde_json::to_string(&draft::for_module(game))).unwrap();
    assert!(!json.contains("\"span\""), "a span was sent");
    charming_rpg_dsl::wire::wire(|| charming_rpg_dsl::from_json::<GameDefinition>(&json)).unwrap()
}

fn same<T: Debug, U: Debug>(whole: &T, cut: &U, what: &str) {
    let (a, b) = (format!("{whole:#?}"), format!("{cut:#?}"));
    assert!(
        a == b,
        "{what}: the cut game says something else\n whole: {}\n cut:   {}",
        a.chars().take(600).collect::<String>(),
        b.chars().take(600).collect::<String>()
    );
}

/// A draft made in the whole game and in the cut game together.
struct Pair<'g> {
    whole: &'g GameDefinition,
    cut: &'g GameDefinition,
    a: Draft,
    b: Draft,
}

impl<'g> Pair<'g> {
    fn new(whole: &'g GameDefinition, cut: &'g GameDefinition, seed: u64) -> Self {
        let a = draft::new_draft(whole, seed).unwrap();
        let b = draft::new_draft(cut, seed).unwrap();
        Pair { whole, cut, a, b }
    }

    /// Its view, which is most of what a step shows.
    fn light(&self, what: &str) -> draft::DraftView {
        let view = draft::view(self.whole, &self.a);
        same(
            &view,
            &draft::view(self.cut, &self.b),
            &format!("{what}: view"),
        );
        view.unwrap()
    }

    /// What either says of the draft, by every route the module has.
    fn compare(&self, what: &str) -> draft::DraftView {
        let (whole, cut) = (self.whole, self.cut);
        let view = draft::view(whole, &self.a);
        same(&view, &draft::view(cut, &self.b), &format!("{what}: view"));
        same(
            &draft::finish(whole, &self.a),
            &draft::finish(cut, &self.b),
            &format!("{what}: finish"),
        );
        for page in [None, Some("spells"), Some("features")] {
            same(
                &draft::sheet(whole, &self.a, page, false),
                &draft::sheet(cut, &self.b, page, false),
                &format!("{what}: sheet {page:?}"),
            );
        }
        view.unwrap()
    }

    fn options(&self, step: &str, what: &str) -> Vec<draft::OptionView> {
        let mut all = Vec::new();
        for page in 1.. {
            let a = draft::options(self.whole, &self.a, step, None, None, page);
            let b = draft::options(self.cut, &self.b, step, None, None, page);
            same(&a, &b, &format!("{what}: options of {step}, page {page}"));
            let Ok(a) = a else { break };
            all.extend(a.options);
            if page >= a.pages {
                break;
            }
        }
        all
    }

    /// A choice made in both, which must go the same way.
    fn choose(&mut self, step: &str, request: &Request, what: &str) -> bool {
        let a = draft::choose(self.whole, &mut self.a, step, request).map(|_| ());
        let b = draft::choose(self.cut, &mut self.b, step, request).map(|_| ());
        same(&a, &b, &format!("{what}: choosing in {step}"));
        same(&self.a, &self.b, &format!("{what}: the draft after {step}"));
        a.is_ok()
    }

    /// What each choice of a step would make, and each page of the sheet.
    fn previews(&self, step: &str, options: &[draft::OptionView], what: &str) {
        let requests: Vec<Request> = options
            .iter()
            .take(6)
            .map(|o| Request::Picked {
                chosen: vec![o.id.clone()],
            })
            .collect();
        same(
            &draft::previews(self.whole, &self.a, step, &requests),
            &draft::previews(self.cut, &self.b, step, &requests),
            &format!("{what}: previews of {step}"),
        );
        if let Some(request) = requests.first() {
            let pages = [None, Some("spells")];
            same(
                &draft::preview_sheets(self.whole, &self.a, step, request, &pages),
                &draft::preview_sheets(self.cut, &self.b, step, request, &pages),
                &format!("{what}: sheet previews of {step}"),
            );
        }
    }
}

/// Makes the draft in both games until it can finish, choosing among each
/// step's options from `turn` on, and the class, species and background it is
/// told to. Says whether it could finish.
fn make(pair: &mut Pair<'_>, wanted: &[(&str, &str)], turn: usize, what: &str) -> bool {
    for round in 0..150 {
        let said = format!("{what}, round {round}");
        let view = if round % 6 == 0 {
            pair.compare(&said)
        } else {
            pair.light(&said)
        };
        if view.can_finish {
            pair.compare(&said);
            return true;
        }
        let Some(step) = view
            .steps
            .iter()
            .find(|s| !s.unfinished.is_empty() && s.kind != StepViewKind::Review)
        else {
            eprintln!("{what}: nothing to fill, problems {:?}", view.problems);
            return false;
        };
        if std::env::var("ROBOT_TRACE").is_ok() {
            eprintln!("{what}, round {round}: {} {:?}", step.id, step.unfinished);
        }
        if !fill(pair, step, wanted, turn + round, what) {
            eprintln!(
                "{what}: could not fill {} ({:?}): {:?}",
                step.id, step.kind, step.unfinished
            );
            return false;
        }
    }
    false
}

fn fill(
    pair: &mut Pair<'_>,
    step: &StepView,
    wanted: &[(&str, &str)],
    turn: usize,
    what: &str,
) -> bool {
    let id = step.id.as_str();
    match step.kind {
        StepViewKind::Text => pair.choose(
            id,
            &Request::Text {
                text: "Moth".into(),
            },
            what,
        ),
        StepViewKind::Roll => {
            let a = draft::roll(pair.whole, &mut pair.a, id, false);
            let b = draft::roll(pair.cut, &mut pair.b, id, false);
            same(&a, &b, &format!("{what}: rolling {id}"));
            if let Err(e) = &a {
                eprintln!("{what}: rolling {id}: {e}");
            }
            a.is_ok()
        }
        StepViewKind::Assign => {
            let options = pair.options(id, what);
            let handed: Vec<Decimal> = step
                .values
                .iter()
                .flatten()
                .filter_map(|v| Decimal::parse(v).ok())
                .collect();
            let _ = &step.suggested;
            let mut done = false;
            for (n, o) in options.iter().enumerate() {
                let whole = |t: &Option<String>| t.as_deref().and_then(|t| t.parse::<i64>().ok());
                let (least, most) = (whole(&o.min).unwrap_or(0), whole(&o.max).unwrap_or(0));
                // A value handed out, else as much as the budget allows
                let tries: Vec<Decimal> = match handed.get(n) {
                    Some(v) => vec![*v],
                    None => (least..=most)
                        .rev()
                        .map(|v| Decimal::from_int(v).unwrap())
                        .collect(),
                };
                for value in tries {
                    let request = Request::Value {
                        id: o.id.clone(),
                        value,
                    };
                    if pair.choose(id, &request, what) {
                        done = true;
                        break;
                    }
                }
            }
            done
        }
        StepViewKind::Choose => {
            let options = pair.options(id, what);
            let free: Vec<&draft::OptionView> = options
                .iter()
                .filter(|o| o.unavailable.is_none() && o.blocked_by.is_empty())
                .collect();
            pair.previews(id, &options, what);
            if free.is_empty() {
                return false;
            }
            let min = usize::try_from(step.min.unwrap_or(1)).unwrap().max(1);
            // The class, species or background asked for, else a turn round
            let wanted_here = wanted
                .iter()
                .find(|w| w.0 == id)
                .and_then(|w| free.iter().position(|o| o.id == w.1));
            for attempt in 0..free.len().min(8) {
                let start = wanted_here.unwrap_or(0)
                    + if wanted_here.is_some() {
                        0
                    } else {
                        turn + attempt
                    };
                let chosen: Vec<String> = (0..min.min(free.len()))
                    .map(|k| free[(start + k) % free.len()].id.clone())
                    .collect();
                if pair.choose(id, &Request::Picked { chosen }, what) {
                    return true;
                }
            }
            false
        }
        StepViewKind::Picture | StepViewKind::Review => false,
    }
}

fn pipsqueak() -> GameDefinition {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content/systems/pipsqueak");
    support::load_system_cached(&dir)
}

fn tryout() -> GameDefinition {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content/systems");
    support::load_system_cached(&dir.join("tryout"))
}

fn duel() -> GameDefinition {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content/systems");
    support::load_system_cached(&dir.join("duel"))
}

#[test]
fn pipsqueak_makes_the_same_characters_cut_as_whole() {
    let whole = pipsqueak();
    let cut = sent(&whole);
    for turn in 0..6 {
        let mut pair = Pair::new(&whole, &cut, 3 + turn as u64);
        assert!(make(&mut pair, &[], turn, "pipsqueak"), "made, turn {turn}");
    }
}

#[test]
fn the_test_games_make_the_same_characters_cut_as_whole() {
    for (name, whole) in [("tryout", tryout()), ("duel", duel())] {
        let cut = sent(&whole);
        for turn in 0..4 {
            let mut pair = Pair::new(&whole, &cut, 5 + turn as u64);
            make(&mut pair, &[], turn, name);
        }
    }
}

/// What is sent is held to a size, so it cannot grow back unseen: a game
/// which lists every definition (`definitions` of a type worked out at run
/// time), or a root which names a big table, would send all of it. The
/// limits are the measured size and a tenth over.
#[test]
fn what_the_module_is_sent_stays_under_its_size() {
    let sized = |game: &GameDefinition| {
        charming_rpg_dsl::wire::module(|| serde_json::to_vec(&draft::for_module(game)))
            .unwrap()
            .len()
    };
    let bytes = sized(&pipsqueak());
    assert!(bytes <= 275_000, "Pipsqueak is sent {bytes} bytes of JSON");
    let bytes = sized(&tryout());
    assert!(bytes <= 20_000, "Tryout is sent {bytes} bytes of JSON");
    let bytes = sized(&duel());
    assert!(bytes <= 30_000, "Duel is sent {bytes} bytes of JSON");
}
