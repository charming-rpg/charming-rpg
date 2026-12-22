//! Explain: attribute provenance (see Explain in docs/engine/explain.md). How a value was worked out,
//! and how a stored value came to be, as each viewer may see it.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use charming_rpg_engine::Game;
use charming_rpg_engine::Viewer;
use charming_rpg_engine::eval::Eval;
use charming_rpg_engine::explain::{Explained, NotExplained, UNSEEN};
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::world::{Edit, Value};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "charm" {
  attribute "WARD" {
    type    = number
    default = 0
    label   = "Ward"
  }
}
entity_type "being" {
  attribute "LUCK" {
    type    = number
    default = 2
    label   = "Luck"
  }
  attribute "CURSE" {
    type    = number
    default = 1
    label   = "Curse"
    visible = false
  }
  attribute "LIFE" {
    type    = number
    default = 10
    label   = "Life"
  }
  slot "charm" {
    holds = charm
  }
  container "pack" {
    holds = charm
  }
  derived "GUARD" {
    label = "Guard"
    value = 10 + self.LUCK + default(self.charm.WARD, 0)
    short = "How hard you are to hit."
  }
  derived "DOOM" {
    label = "Doom"
    value = self.LUCK + self.CURSE
  }
  derived "WARDS" {
    label = "Wards"
    value = sum([for c in self.pack : c.WARD])
  }
  derived "SHELTER" {
    label = "Shelter"
    value = self.LUCK + (self.charm == null ? 0 : 2 + self.charm.WARD) - self.CURSE
  }
  derived "SAFE" {
    label = "Safe"
    value = self.GUARD + 1
  }
}

stacking "cover" {
  combine = "highest"
}
status "braced" {
  applies_to = being
  label      = "Braced"
  bonus {
    stacking = cover
    GUARD    = 2
  }
}
status "ducking" {
  applies_to = being
  label      = "Ducking"
  bonus {
    stacking = cover
    GUARD    = 1
  }
}
status "hexed" {
  applies_to = being
  label      = "Hexed"
  visible    = false
  bonus {
    LUCK = -1
  }
}

action "bonk" {
  label = "Bonk"
  actor = being
  effect "change" {
    attribute = self.LIFE
    by        = -3
  }
}

scenario "sc" {
  name    = "Sc"
  system  = s
  players = [hero]
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
entity "amulet" {
  type     = charm
  name     = "Amulet"
  location = hero
  WARD     = 3
}
"#;

fn gm() -> Viewer {
    Viewer::gm(None)
}

fn player(game: &Game<MemoryStorage>) -> Viewer {
    Viewer::player(Some(id(game, "hero")))
}

fn edit(game: &mut Game<MemoryStorage>, e: Edit) {
    game.edit(e, None).unwrap();
}

fn start(game: &mut Game<MemoryStorage>, status: &str) {
    let entity = id(game, "hero");
    edit(
        game,
        Edit::StartStatus {
            until: None,
            entity,
            status: status.into(),
            lasts: None,
            anyway: false,
            source: None,
        },
    );
}

fn wear_amulet(game: &mut Game<MemoryStorage>) {
    let (entity, to) = (id(game, "amulet"), id(game, "hero"));
    edit(
        game,
        Edit::Move {
            entity,
            to,
            holder: Some("charm".into()),
        },
    );
}

#[test]
fn a_derived_value_says_what_it_read_and_each_bonus() {
    let mut game = world(GAME, 1);
    wear_amulet(&mut game);
    start(&mut game, "braced");
    start(&mut game, "ducking");
    let hero = id(&game, "hero");
    let e = game.explain(hero, "GUARD", gm()).unwrap();
    assert_eq!(e.label, "Guard");
    assert_eq!(e.value, "17");
    assert_eq!(e.short.as_deref(), Some("How hard you are to hit."));
    let Explained::Derived {
        value,
        formula,
        reads,
        terms,
        ..
    } = &e.start
    else {
        panic!("{e:?}")
    };
    assert_eq!(value, "15");
    assert_eq!(
        formula.as_deref(),
        Some("10 + self.LUCK + default(self.charm.WARD, 0)")
    );
    let shown: Vec<(String, String)> = reads
        .iter()
        .map(|r| {
            (
                format!("{}'s {}", r.name.clone().unwrap(), r.label.clone().unwrap()),
                r.value.clone().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            ("Hero's Luck".to_string(), "2".to_string()),
            ("Hero's Charm".to_string(), "Amulet".to_string()),
            ("Amulet's Ward".to_string(), "3".to_string()),
        ]
    );
    // Luck explains; what a slot holds does not
    assert!(reads[0].explains && !reads[1].explains);
    // It adds up: 10, Luck 2, and the charm's Ward 3
    assert_eq!(
        sums(terms),
        [("10", vec![]), ("2", vec!["Luck"]), ("3", vec!["Ward"])]
    );
    // Braced counts; Ducking, under the same cover, does not, and says why
    assert_eq!(e.parts.len(), 2);
    assert_eq!(
        (e.parts[0].label.as_str(), e.parts[0].counted),
        ("Braced", true)
    );
    assert_eq!(
        (e.parts[1].label.as_str(), e.parts[1].counted),
        ("Ducking", false)
    );
    assert_eq!(
        e.parts[1].why.as_deref(),
        Some("only the highest bonus and the worst penalty count")
    );
    assert_eq!(e.parts[1].stacking.as_deref(), Some("cover"));
    // All of it read what it named
    assert_eq!(e.note, None);
}

/// Each term of a sum, as what it adds and the labels of what it read.
fn sums(terms: &[charming_rpg_engine::explain::Term]) -> Vec<(&str, Vec<&str>)> {
    terms
        .iter()
        .map(|t| {
            let labels = t
                .reads
                .iter()
                .map(|r| r.label.as_deref().unwrap_or(UNSEEN))
                .collect();
            (t.by.as_str(), labels)
        })
        .collect()
}

fn terms_of(game: &Game<MemoryStorage>, attr: &str, viewer: Viewer) -> Vec<(String, Vec<String>)> {
    let hero = id(game, "hero");
    let e = game.explain(hero, attr, viewer).unwrap();
    let Explained::Derived { terms, .. } = &e.start else {
        panic!("{e:?}")
    };
    sums(terms)
        .into_iter()
        .map(|(by, reads)| {
            (
                by.to_string(),
                reads.into_iter().map(String::from).collect(),
            )
        })
        .collect()
}

#[test]
fn a_sum_says_what_each_term_adds_through_the_branch_taken() {
    let owned = |v: &[(&str, &[&str])]| -> Vec<(String, Vec<String>)> {
        v.iter()
            .map(|(by, r)| (by.to_string(), r.iter().map(|s| s.to_string()).collect()))
            .collect()
    };
    let mut game = world(GAME, 1);
    // No charm: the branch taken is 0, which adds nothing, and Curse is
    // taken away
    assert_eq!(
        terms_of(&game, "SHELTER", gm()),
        owned(&[("2", &["Luck"]), ("-1", &["Curse"])])
    );
    // A charm: its 2 reads nothing, so it is told by the charm which chose
    // it, and its Ward is a term of its own
    wear_amulet(&mut game);
    assert_eq!(
        terms_of(&game, "SHELTER", gm()),
        owned(&[
            ("2", &["Luck"]),
            ("2", &["Charm"]),
            ("3", &["Ward"]),
            ("-1", &["Curse"]),
        ])
    );
    // A player may not see Curse, and a term's amount would tell it, so
    // they are not told the terms
    assert_eq!(
        terms_of(&game, "SHELTER", player(&game)),
        Vec::<(String, Vec<String>)>::new()
    );
    assert_eq!(terms_of(&game, "GUARD", player(&game)).len(), 3);
    // One term, or no sum, has no terms
    assert_eq!(
        terms_of(&game, "WARDS", gm()),
        Vec::<(String, Vec<String>)>::new()
    );
    assert_eq!(terms_of(&game, "SAFE", gm()).len(), 2);
}

#[test]
fn the_gm_is_told_what_was_named_and_not_read() {
    let game = world(GAME, 1);
    let e = game.explain(id(&game, "hero"), "GUARD", gm()).unwrap();
    // No charm, so its Ward was never read, and `default` gave 0
    let note = e.note.unwrap();
    assert_eq!(
        note.not_read,
        ["self.charm.WARD (what it is of is nothing)"]
    );
    assert!(note.not_named.is_empty());
    // A player is not told
    assert_eq!(
        game.explain(id(&game, "hero"), "GUARD", player(&game))
            .unwrap()
            .note,
        None
    );
}

#[test]
fn reads_in_a_for_are_found_and_the_gm_told_they_are_not_named() {
    let mut game = world(GAME, 1);
    let (amulet, hero) = (id(&game, "amulet"), id(&game, "hero"));
    edit(
        &mut game,
        Edit::Move {
            entity: amulet,
            to: hero,
            holder: Some("pack".into()),
        },
    );
    let e = game.explain(hero, "WARDS", gm()).unwrap();
    assert_eq!(e.value, "3");
    let Explained::Derived { reads, .. } = &e.start else {
        panic!()
    };
    let read: Vec<String> = reads
        .iter()
        .map(|r| {
            format!(
                "{} {}",
                r.attribute.clone().unwrap(),
                r.value.clone().unwrap()
            )
        })
        .collect();
    assert_eq!(read, ["pack Amulet", "WARD 3"]);
    assert_eq!(e.note.unwrap().not_named, ["WARD of Amulet"]);
}

#[test]
fn a_derived_value_read_is_one_read_which_explains() {
    let game = world(GAME, 1);
    let e = game.explain(id(&game, "hero"), "SAFE", gm()).unwrap();
    let Explained::Derived { reads, .. } = &e.start else {
        panic!()
    };
    // Guard's own reads are not repeated here
    assert_eq!(reads.len(), 1);
    assert_eq!(reads[0].attribute.as_deref(), Some("GUARD"));
    assert_eq!(reads[0].value.as_deref(), Some("12"));
    assert!(reads[0].explains);
}

#[test]
fn a_player_sees_a_hidden_read_as_hidden_and_no_formula() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    let theirs = game.explain(hero, "DOOM", player(&game)).unwrap();
    let all = game.explain(hero, "DOOM", gm()).unwrap();
    assert_eq!(theirs.value, all.value);
    let Explained::Derived { formula, reads, .. } = &theirs.start else {
        panic!()
    };
    assert_eq!(*formula, None);
    assert_eq!(reads.len(), 2);
    assert_eq!(reads[0].label.as_deref(), Some("Luck"));
    assert!(reads[1].hidden);
    assert_eq!(reads[1].value, None);
    assert_eq!(reads[1].label, None);
    let Explained::Derived { formula, reads, .. } = &all.start else {
        panic!()
    };
    assert_eq!(formula.as_deref(), Some("self.LUCK + self.CURSE"));
    assert!(!reads[1].hidden);
}

#[test]
fn a_value_the_player_cannot_see_is_not_there() {
    let game = world(GAME, 1);
    let hero = id(&game, "hero");
    assert_eq!(
        game.explain(hero, "CURSE", player(&game)),
        Err(NotExplained::NotFound)
    );
    assert_eq!(
        game.explain(hero, "NOTHING", gm()),
        Err(NotExplained::NotFound)
    );
    assert!(game.explain(hero, "CURSE", gm()).is_ok());
}

#[test]
fn a_hidden_status_shows_its_amount_and_not_what_it_is() {
    let mut game = world(GAME, 1);
    start(&mut game, "hexed");
    let hero = id(&game, "hero");
    let theirs = game.explain(hero, "LUCK", player(&game)).unwrap();
    assert_eq!(theirs.value, "1");
    assert_eq!(theirs.parts.len(), 1);
    assert_eq!(theirs.parts[0].label, UNSEEN);
    assert_eq!(theirs.parts[0].by, "-1");
    assert_eq!(theirs.parts[0].status, None);
    assert_eq!(theirs.parts[0].instance, None);
    let all = game.explain(hero, "LUCK", gm()).unwrap();
    assert_eq!(all.parts[0].label, "Hexed");
}

#[test]
fn a_stored_value_says_how_it_came_to_be() {
    let mut game = world(GAME, 1);
    let hero = id(&game, "hero");
    let e = game.explain(hero, "LIFE", player(&game)).unwrap();
    let Explained::Stored { value, latest } = &e.start else {
        panic!("{e:?}")
    };
    assert_eq!(value, "10");
    assert_eq!(*latest, None);

    for _ in 0..3 {
        act(&mut game, "bonk");
    }
    edit(
        &mut game,
        Edit::Set {
            entity: hero,
            attribute: "LIFE".into(),
            value: Value::whole(4),
        },
    );
    let e = game.explain(hero, "LIFE", player(&game)).unwrap();
    let Explained::Stored { latest, .. } = &e.start else {
        panic!()
    };
    let latest = latest.clone().unwrap();
    assert_eq!(
        (latest.from.as_deref(), latest.to.as_str()),
        (Some("1"), "4")
    );
    assert_eq!(latest.cause, "the GM");

    // The rest, newest first, a page at a time
    let all = game.history(hero, "LIFE", player(&game), None).unwrap();
    let shown: Vec<String> = all
        .changes
        .iter()
        .map(|c| format!("{} -> {}: {}", c.from.clone().unwrap(), c.to, c.cause))
        .collect();
    assert_eq!(
        shown,
        [
            "1 -> 4: the GM",
            "4 -> 1: Bonk, by Hero",
            "7 -> 4: Bonk, by Hero",
            "10 -> 7: Bonk, by Hero"
        ]
    );
    assert!(!all.more);
    let earlier = game
        .history(hero, "LIFE", player(&game), Some(all.changes[1].entry))
        .unwrap();
    assert_eq!(earlier.changes.len(), 2);
    assert_eq!(earlier.changes[0].to, "4");
    assert_eq!(earlier.changes[0].from.as_deref(), Some("7"));
}

/// Every game system in `content`, by name, with its directory.
fn systems(content: &Path) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    for dir in std::fs::read_dir(content.join("systems")).unwrap() {
        let dir = dir.unwrap().path();
        let text = std::fs::read_to_string(dir.join("system.charmrpg")).unwrap();
        let name = text
            .lines()
            .find_map(|l| l.strip_prefix("system \""))
            .and_then(|l| l.split('"').next())
            .unwrap()
            .to_string();
        out.insert(name, dir);
    }
    out
}

#[test]
fn explaining_gives_every_value_the_sheet_shows_in_every_scenario() {
    let content = support::content("");
    let systems = systems(&content);
    let mut scenarios: Vec<PathBuf> = std::fs::read_dir(content.join("scenarios"))
        .unwrap()
        .map(|d| d.unwrap().path())
        .collect();
    scenarios.sort();
    let mut checked = 0;
    for scenario in scenarios {
        let text = std::fs::read_to_string(scenario.join("scenario.charmrpg")).unwrap();
        let name = text
            .lines()
            .find_map(|l| l.trim().strip_prefix("system"))
            .and_then(|l| l.split('=').nth(1))
            .map(|l| l.trim().trim_matches('"').to_string())
            .unwrap();
        let defs = charming_rpg_dsl::load_game(&systems[&name], &scenario)
            .unwrap_or_else(|f| panic!("{}", f.render()));
        let game = Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1)
            .unwrap();
        let eval = Eval::new(game.definition(), game.world());
        for entity in &game.world().entities {
            let ty = &entity.entity_type;
            let names: Vec<String> = game
                .definition()
                .attributes_of(ty)
                .into_iter()
                .map(|a| a.name.clone())
                .chain(
                    game.definition()
                        .derived_of(ty)
                        .into_iter()
                        .map(|d| d.name.clone()),
                )
                .collect();
            for attr in names {
                let read = eval.attribute(None, entity.id, &attr);
                let worked = eval.worked_out(entity.id, &attr);
                match (read, worked) {
                    (Ok(v), Ok(w)) => assert_eq!(
                        v,
                        w.value,
                        "{} of {:?} in {}",
                        attr,
                        entity.id,
                        scenario.display()
                    ),
                    (Err(_), Err(_)) => {}
                    (r, w) => panic!("{attr}: {r:?} and {w:?}"),
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 500, "{checked}");
}

#[test]
fn the_sheet_shows_a_stored_value_with_its_bonuses_as_explain_does() {
    let mut game = world(GAME, 1);
    start(&mut game, "hexed");
    let hero = id(&game, "hero");
    let row = |game: &Game<MemoryStorage>, viewer: Viewer| {
        game.attribute_rows_for(hero, viewer)
            .into_iter()
            .find(|r| r.label == "Luck")
            .unwrap()
    };
    let theirs = row(&game, player(&game));
    assert_eq!(theirs.value, "1");
    assert_eq!(
        theirs.value,
        game.explain(hero, "LUCK", player(&game)).unwrap().value
    );
    // What is beneath is for those told of the status: here the GM alone
    assert_eq!(theirs.underlying, None);
    assert_eq!(row(&game, gm()).underlying.as_deref(), Some("2"));
}

/// A game for explaining through functions and choices: Ward is a sum
/// written in a function, and Sight is the largest of three.
const CHOOSING: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
function "ward_of" {
  param "who" {}

  value = 8 + param.who.LUCK + (param.who.LUCK > 5 ? 1 : 0)
}
entity_type "being" {
  attribute "LUCK" {
    type    = number
    default = 2
    label   = "Luck"
  }
  attribute "OWN_SIGHT" {
    type    = number
    default = 0
    label   = "Own sight"
  }
  attribute "KIN_SIGHT" {
    type    = number
    default = 60
    label   = "Kin's sight"
  }
  attribute "LINE_SIGHT" {
    type    = number
    default = 120
    label   = "Line's sight"
  }
  derived "WARD" {
    label = "Ward"
    value = ward_of(self)
  }
  derived "SIGHT" {
    label = "Sight"
    value = max(max(self.OWN_SIGHT, self.KIN_SIGHT), self.LINE_SIGHT)
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type = being
  name = "Hero"
}
"#;

/// A sum written in one of the game's functions is split through it, so a
/// save DC says 8 and the proficiency bonus, not only that a function was
/// called (a play-test of a fifth edition game).
#[test]
fn a_sum_in_a_function_says_each_term() {
    let game = world(CHOOSING, 1);
    assert_eq!(
        terms_of(&game, "WARD", gm()),
        [
            ("8".to_string(), Vec::<String>::new()),
            ("2".to_string(), vec!["Luck".to_string()]),
        ]
    );
}

/// The largest of several says which it took and what the others were, so
/// one value replacing another is plain (A human QA pass, 13).
#[test]
fn the_largest_of_several_says_which_and_what_gave_way() {
    let game = world(CHOOSING, 1);
    let hero = id(&game, "hero");
    let e = game.explain(hero, "SIGHT", gm()).unwrap();
    let Explained::Derived { pick, picks, .. } = &e.start else {
        panic!("{e:?}")
    };
    assert_eq!(pick.as_deref(), Some("largest"));
    let shown: Vec<(&str, &str)> = picks
        .iter()
        .map(|t| (t.by.as_str(), t.reads[0].label.as_deref().unwrap()))
        .collect();
    assert_eq!(
        shown,
        [
            ("0", "Own sight"),
            ("60", "Kin's sight"),
            ("120", "Line's sight")
        ]
    );
}
