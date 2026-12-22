//! Abilities chosen as a character is made, kept by a library and learnt in
//! a seat (see Abilities chosen as a character is made in docs/engine/characters.md), in a small game written here.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_dsl::model::GameDefinition;
use charming_rpg_engine::draft::{self, Choice, Draft, DraftError, HeldItem, Request};
use charming_rpg_engine::edit;
use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::Answerer;
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

const SYSTEM: &str = r#"
system "hedge" {
  name    = "Hedge"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  attribute "WITS" {
    type    = number
    default = 1
  }
  slot "path" {
    holds = path
  }
  container "keepsakes" {
    holds = keepsake
  }
}
entity_type "keepsake" {
  attribute "COLOUR" {
    type    = string
    default = "Grey"
  }
}
definition "acorn" {
  type        = keepsake
  name        = "Acorn"
  description = "A small one."
}
definition "feather" {
  type        = keepsake
  name        = "${self.COLOUR} feather"
  description = "Light."
}
entity_type "path" {
  attribute "KEY" {
    type    = string
    default = ""
  }
}
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
entity_type "charm" {
  ability {
    holder = hero
    label  = "Charms"
    uses   = 2
    ready {
      label = "Ready"
      limit = holder.WITS
    }
  }
  attribute "PATH" {
    type    = string
    default = "witch"
  }
}
definition "witch" {
  type        = path
  name        = "Witch"
  description = "Charms."
  KEY         = "witch"
  grants      = [broom]
}
definition "tinker" {
  type        = path
  name        = "Tinker"
  description = "Gadgets."
  KEY         = "tinker"
}
definition "broom" {
  type        = knack
  name        = "Broom"
  description = "Ride it."
}
definition "whistle" {
  type        = knack
  name        = "Whistle"
  description = "Call a bird."
}
definition "knot" {
  type        = knack
  name        = "Knot"
  description = "Tie anything."
}
definition "hum" {
  type        = knack
  name        = "Hum"
  description = "Calm a beast."
}
definition "warding" {
  type        = charm
  name        = "Warding"
  description = "Keep harm off."
}
definition "finding" {
  type        = charm
  name        = "Finding"
  description = "Find what is lost."
}
definition "mending" {
  type        = charm
  name        = "Mending"
  description = "Mend a break."
}
definition "spark" {
  type        = charm
  name        = "Spark"
  description = "Light a fire."
  PATH        = "tinker"
}
definition "gearing" {
  type        = charm
  name        = "Gearing"
  description = "Make it turn."
  PATH        = "tinker"
}
action "cast" {
  label   = "Cast ${source.name}"
  actor   = hero
  ability = charm
  message = "${self.name} casts ${source.name}."
}
sheet "hero_sheet" {
  subject_type = hero
  page "main" {
    label = "Main"
    group "knacks" {
      label = "Knacks"
      abilities "knacks" {
        kind = knack
      }
      abilities "charms" {
        kind = charm
      }
    }
  }
}
view "hero_view" {
  subject = viewer
  sheet   = hero_sheet
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero_view
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "path" {
    kind  = "choose"
    label = "Path"
    short = "Choose one."
    from  = path
    to    = self.path
    min   = 1
  }
  step "knacks" {
    kind   = "choose"
    label  = "Knacks"
    short  = "Choose two."
    from   = knack
    source = self.path
    min    = 2
    max    = 2
  }
  step "gift" {
    kind  = "choose"
    label = "A gift"
    short = "Choose one, from nobody in particular."
    from  = knack
  }
  step "keepsakes" {
    kind  = "choose"
    label = "Keepsakes"
    short = "Choose up to two."
    from  = keepsake
    to    = self.keepsakes
    max   = 2
  }
  step "keepsake_knack" {
    kind   = "choose"
    label  = "A keepsake's knack"
    short  = "Choose one, from your second keepsake."
    when   = length(self.keepsakes) > 1
    from   = knack
    source = self.keepsakes[1]
  }
  step "extra" {
    kind   = "choose"
    label  = "Another knack"
    short  = "Choose one more, or none."
    from   = knack
    source = self.path
  }
  step "charms" {
    kind   = "choose"
    label  = "Charms"
    short  = "Choose two."
    from   = charm
    source = self.path
    min    = 2
    max    = 2
    require {
      condition = this.option.PATH == self.path.KEY
      reason    = "Not for a ${self.path.name}."
    }
  }
  step "first_charm" {
    kind  = "choose"
    label = "Ready charm"
    short = "Choose the charm you start with ready."
    from  = charm
    ready = true
  }
}
"#;

const SCENARIO: &str = r#"
scenario "hedge_end" {
  name    = "Hedge End"
  version = "1"
  system  = hedge
  players = [first, second]
}
entity "lane" {
  type = place
  name = "The lane"
}
entity "first" {
  type     = hero
  name     = "First"
  location = lane
}
entity "second" {
  type     = hero
  name     = "Second"
  location = lane
}
"#;

fn game() -> GameDefinition {
    charming_rpg_dsl::load_sources(&[("system.charmrpg", SYSTEM)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()))
}

fn world() -> Game<MemoryStorage> {
    let defs = charming_rpg_dsl::load_sources(
        &[("system.charmrpg", SYSTEM), ("scenario.charmrpg", SCENARIO)],
        true,
    )
    .unwrap_or_else(|f| panic!("{}", f.render()));
    Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap()
}

fn pick(
    game: &GameDefinition,
    d: &mut Draft,
    step: &str,
    chosen: &[&str],
) -> Result<(), DraftError> {
    let chosen = chosen.iter().map(|c| c.to_string()).collect();
    draft::choose(game, d, step, &Request::Picked { chosen }).map(|_| ())
}

/// Wren, a witch with Whistle and Knot, Hum as a gift, and Warding and
/// Finding.
fn wren(game: &GameDefinition) -> Draft {
    let mut d = draft::new_draft(game, 1).unwrap();
    let name = Request::Text {
        text: "Wren".into(),
    };
    draft::choose(game, &mut d, "name", &name).unwrap();
    pick(game, &mut d, "path", &["witch"]).unwrap();
    pick(game, &mut d, "knacks", &["whistle", "knot"]).unwrap();
    pick(game, &mut d, "gift", &["hum"]).unwrap();
    pick(game, &mut d, "charms", &["warding", "finding"]).unwrap();
    d
}

fn held(definition: &str, holder: &str, from: Option<&str>) -> HeldItem {
    HeldItem {
        definition: definition.into(),
        holder: holder.into(),
        from: from.map(str::to_string),
        ..HeldItem::default()
    }
}

/// Each ability: its name, whether it is ready, and what it came from.
fn abilities(
    game: &Game<MemoryStorage>,
    who: charming_rpg_engine::world::EntityId,
) -> Vec<(String, bool, Option<String>)> {
    game.abilities_of(who, Viewer::gm(None))
        .into_iter()
        .map(|a| (a.name, a.ready, a.source))
        .collect()
}

#[test]
fn a_step_learns_what_is_chosen_from_its_source() {
    let game = game();
    let mut d = wren(&game);
    assert!(draft::view(&game, &d).unwrap().problems.is_empty());
    // The step's own rules, as for any choice
    let refused = pick(&game, &mut d.clone(), "charms", &["warding", "spark"]);
    assert!(matches!(refused, Err(DraftError::Refused(r)) if r == "Not for a Witch."));
    pick(&game, &mut d, "knacks", &["whistle"]).unwrap();
    let problems: Vec<String> = draft::view(&game, &d)
        .unwrap()
        .problems
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert_eq!(problems, ["Choose 1 more"]);
    pick(&game, &mut d, "knacks", &["whistle", "knot"]).unwrap();

    // The sheet lists them, with where they came from
    let sheet = serde_json::to_string(&draft::sheet(&game, &d, None, false).unwrap()).unwrap();
    for name in ["Whistle", "Knot", "Hum", "\"source\":\"Witch\""] {
        assert!(sheet.contains(name), "{name} in {sheet}");
    }

    // A finished character lists them with its items, held by their kind
    let done = draft::finish(&game, &d).unwrap();
    assert_eq!(
        done.items,
        [
            held("witch", "path", None),
            held("whistle", "knack", Some("path")),
            held("knot", "knack", Some("path")),
            held("hum", "knack", None),
            held("warding", "charm", Some("path")),
            held("finding", "charm", Some("path")),
        ]
    );
    let sheet = draft::finished_sheet(&game, &done, None).unwrap();
    assert!(serde_json::to_string(&sheet).unwrap().contains("Whistle"));
}

#[test]
fn the_same_ability_from_two_sources_is_two() {
    let game = game();
    let mut d = wren(&game);
    pick(&game, &mut d, "gift", &["whistle"]).unwrap();
    let done = draft::finish(&game, &d).unwrap();
    let mut world = world();
    let seat = world.by_key("first").unwrap();
    let out = world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");
    let whistles: Vec<_> = abilities(&world, seat)
        .into_iter()
        .filter(|a| a.0 == "Whistle")
        .map(|a| a.2)
        .collect();
    assert_eq!(whistles, [Some("Witch".to_string()), None]);
}

#[test]
fn a_seat_learns_them_ready_to_their_limit_and_gives_them_back() {
    let game = game();
    let d = wren(&game);
    let done = draft::finish(&game, &d).unwrap();
    let mut world = world();
    let seat = world.by_key("first").unwrap();
    assert!(
        world
            .fit_character(seat, &done.attributes, &done.items)
            .left_out
            .is_empty()
    );
    let before = world.timeline().unwrap().len();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let witch = Some("Witch".to_string());
    assert_eq!(
        abilities(&world, seat),
        [
            ("Whistle".to_string(), true, witch.clone()),
            ("Knot".to_string(), true, witch.clone()),
            ("Hum".to_string(), true, None),
            // Wits 1: one charm ready, the first chosen
            ("Warding".to_string(), true, witch.clone()),
            ("Finding".to_string(), false, witch.clone()),
            // Granted by the path, once it is held
            ("Broom".to_string(), true, witch),
        ]
    );
    // On the Timeline, caused by the seat being taken
    let entries = &world.timeline().unwrap()[before..];
    let gained = entries
        .iter()
        .filter(|e| format!("{:?}", e.kind).starts_with("AbilityGained"))
        .count();
    // The five learnt, and Broom, granted
    assert_eq!(gained, 6);

    // Back to the library with what it learnt, as it was made
    let back = world.returned_character(seat);
    let learnt: Vec<_> = back
        .items
        .iter()
        .filter(|i| i.holder == "knack" || i.holder == "charm")
        .cloned()
        .collect();
    assert_eq!(learnt, done.items[1..]);
}

#[test]
fn an_edit_in_a_world_forgets_and_learns() {
    let game = game();
    let d = wren(&game);
    let done = draft::finish(&game, &d).unwrap();
    let mut world = world();
    let seat = world.by_key("first").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let mut e = edit::start(&game, &d, "first", "Wren", Some("hedge"));
    pick(&game, &mut e, "charms", &["warding", "mending"]).unwrap();
    let c = edit::change(&game, &e, &world.current_character(seat)).unwrap();
    assert_eq!(c.summary(), "Charms, Finding taken away, Mending added");
    let applied = edit::AppliedEdit {
        at: 0,
        world: Some("hedge".into()),
        change: c,
    };
    let out = world
        .apply_character_edit(seat, "edited".into(), applied, edit::made_from(&e), &[])
        .unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");
    let charms: Vec<_> = abilities(&world, seat)
        .into_iter()
        .filter(|a| !["Whistle", "Knot", "Hum", "Broom"].contains(&a.0.as_str()))
        .map(|a| (a.0, a.1))
        .collect();
    // Warding stays ready; Mending is learnt, and Wits 1 is used
    assert_eq!(
        charms,
        [
            ("Warding".to_string(), true),
            ("Mending".to_string(), false)
        ]
    );
}

/// The checker, on the system with `replace` made.
fn errors(replace: &str, with: &str) -> String {
    let text = SYSTEM.replace(replace, with);
    match charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    }
}

#[test]
fn a_step_which_learns_is_checked() {
    // No `to`, choosing what is not an ability
    let e = errors(
        "    from  = path\n    to    = self.path\n",
        "    from  = path\n",
    );
    assert!(e.contains("step `path` needs `to`"), "{e}");
    // An ability chosen into a slot
    let e = errors(
        "    from  = knack\n  }",
        "    from  = knack\n    to    = self.path\n  }",
    );
    assert!(e.contains("`path` holds path entities, not knack"), "{e}");
    // `source` on a step which does not learn
    let e = errors(
        "    to    = self.path\n    min   = 1\n",
        "    to    = self.path\n    min   = 1\n    source = self.path\n",
    );
    assert!(e.contains("only a step which learns has"), "{e}");
    // Abilities the character made cannot have
    let e = errors(
        "    holder = hero\n    label  = \"Knacks\"",
        "    holder = place\n    label  = \"Knacks\"",
    );
    assert!(
        e.contains("learns knack abilities, which only a place can have"),
        "{e}"
    );
    // Readying a kind with no `ready`
    let e = errors(
        "    from  = charm\n    ready = true\n",
        "    from  = knack\n    ready = true\n",
    );
    assert!(
        e.contains("`knack` is not an Ability Kind with `ready`"),
        "{e}"
    );
    // Readying into a holder
    let e = errors(
        "    from  = charm\n    ready = true\n",
        "    from  = charm\n    ready = true\n    to    = self.keepsakes\n",
    );
    assert!(e.contains("it has no `to`"), "{e}");
}

/// The abilities on a draft's sheet: name, ready, and what it came from.
fn on_sheet(game: &GameDefinition, d: &Draft) -> Vec<(String, bool, Option<String>)> {
    let sheet = serde_json::to_value(draft::sheet(game, d, None, false).unwrap()).unwrap();
    let mut out = Vec::new();
    let mut walk = vec![&sheet];
    while let Some(v) = walk.pop() {
        match v {
            serde_json::Value::Object(o) => {
                if let Some(serde_json::Value::Array(list)) = o.get("abilities") {
                    for a in list {
                        out.push((
                            a["name"].as_str().unwrap().to_string(),
                            a["ready"].as_bool().unwrap(),
                            a["source"].as_str().map(str::to_string),
                        ));
                    }
                } else {
                    walk.extend(o.values().rev());
                }
            }
            serde_json::Value::Array(a) => walk.extend(a.iter().rev()),
            _ => {}
        }
    }
    out
}

#[test]
fn a_draft_has_what_its_items_grant() {
    let game = game();
    let d = wren(&game);
    let witch = Some("Witch".to_string());
    let sheet = on_sheet(&game, &d);
    assert!(
        sheet.contains(&("Broom".to_string(), true, witch)),
        "{sheet:?}"
    );
    // Granted, so it comes with the path, and is not listed as learnt
    let done = draft::finish(&game, &d).unwrap();
    assert!(done.items.iter().all(|i| i.definition != "broom"));
}

#[test]
fn a_draft_readies_as_a_seat_will() {
    let game = game();
    let d = wren(&game);
    let charms: Vec<_> = on_sheet(&game, &d)
        .into_iter()
        .filter(|a| a.0 == "Warding" || a.0 == "Finding")
        .map(|a| (a.0, a.1))
        .collect();
    // Wits 1: the first chosen, as the seat readies it
    assert_eq!(
        charms,
        [
            ("Warding".to_string(), true),
            ("Finding".to_string(), false)
        ]
    );
    let done = draft::finish(&game, &d).unwrap();
    let sheet = serde_json::to_string(&draft::finished_sheet(&game, &done, None).unwrap()).unwrap();
    assert!(sheet.contains("\"name\":\"Finding\""), "{sheet}");
    assert!(
        !sheet
            .contains("\"name\":\"Finding\",\"description\":\"Find what is lost.\",\"ready\":true")
    );

    // The limit is read on the character as finishing leaves it
    let text = SYSTEM.replace(
        "  step \"name\" {",
        "  finish {\n    WITS = 2\n  }\n  step \"name\" {",
    );
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let d = wren(&game);
    let ready: Vec<_> = on_sheet(&game, &d)
        .into_iter()
        .filter(|a| a.0 == "Warding" || a.0 == "Finding")
        .map(|a| a.1)
        .collect();
    assert_eq!(ready, [true, true]);
}

/// A step which must choose what is ready, and has not yet, leaves the
/// rest unready: the draft does not guess the player's choice by the order
/// they were learnt, as a cleric's four spells looked prepared before the
/// player had prepared any (A seventh play, 1, in
/// the play-test reviews of a fifth edition game).
#[test]
fn a_draft_does_not_guess_what_a_step_will_ready() {
    let text = SYSTEM.replace(
        "    from  = charm\n    ready = true\n",
        "    from  = charm\n    ready = true\n    min   = 1\n    max   = 1\n",
    );
    assert_ne!(text, SYSTEM, "test setup");
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut d = wren(&game);
    let charms = |d: &Draft| -> Vec<(String, bool)> {
        on_sheet(&game, d)
            .into_iter()
            .filter(|a| a.0 == "Warding" || a.0 == "Finding")
            .map(|a| (a.0, a.1))
            .collect()
    };
    assert_eq!(
        charms(&d),
        [
            ("Warding".to_string(), false),
            ("Finding".to_string(), false)
        ]
    );
    pick(&game, &mut d, "first_charm", &["finding"]).unwrap();
    assert_eq!(
        charms(&d),
        [
            ("Warding".to_string(), false),
            ("Finding".to_string(), true)
        ]
    );
}

#[test]
fn the_same_ability_from_the_same_source_is_refused() {
    let game = game();
    let mut d = wren(&game);
    let refused = pick(&game, &mut d, "extra", &["whistle"]);
    assert!(
        matches!(&refused, Err(DraftError::Refused(r)) if r == "You have Whistle already, from Witch."),
        "{refused:?}"
    );
    pick(&game, &mut d, "extra", &["hum"]).unwrap();
    // From nobody, the gift's Hum is another
    assert!(draft::view(&game, &d).unwrap().problems.is_empty());
    // Chosen in both, as a new version of the game might leave it
    d.choices
        .insert("extra".into(), Choice::Picked(vec!["knot".into()]));
    let problems: Vec<String> = draft::view(&game, &d)
        .unwrap()
        .problems
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert_eq!(problems, ["Knot: You have Knot already, from Witch."]);
    draft::finish(&game, &d).unwrap_err();
}

#[test]
fn a_reason_is_a_refusal_whatever_its_words() {
    // Only a step with all it can take lets one pick replace another; a
    // game's own reason which happens to read the same is still a refusal.
    let text = SYSTEM.replace(
        "reason    = \"Not for a ${self.path.name}.\"",
        "reason    = \"Not for a ${self.path.name}. Take one off first\"",
    );
    assert_ne!(text, SYSTEM, "test setup");
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut d = wren(&game);
    let refused = pick(&game, &mut d, "charms", &["warding", "spark"]);
    assert!(
        matches!(&refused, Err(DraftError::Refused(r)) if r.starts_with("Not for a Witch.")),
        "{refused:?}"
    );
}

#[test]
fn a_step_chooses_which_are_ready() {
    let game = game();
    let mut d = wren(&game);
    // Only what was learnt
    let refused = pick(&game, &mut d.clone(), "first_charm", &["mending"]);
    assert!(
        matches!(&refused, Err(DraftError::Refused(r)) if r.contains("not an option")),
        "{refused:?}"
    );
    pick(&game, &mut d, "first_charm", &["finding"]).unwrap();
    let charms: Vec<_> = on_sheet(&game, &d)
        .into_iter()
        .filter(|a| a.0 == "Warding" || a.0 == "Finding")
        .map(|a| (a.0, a.1))
        .collect();
    assert_eq!(
        charms,
        [
            ("Warding".to_string(), false),
            ("Finding".to_string(), true)
        ]
    );
    // Listed first, so the seat readies it first
    let done = draft::finish(&game, &d).unwrap();
    let charms: Vec<&str> = done
        .items
        .iter()
        .filter(|i| i.holder == "charm")
        .map(|i| i.definition.as_str())
        .collect();
    assert_eq!(charms, ["finding", "warding"]);
    let mut world = world();
    let seat = world.by_key("first").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let ready: Vec<_> = abilities(&world, seat)
        .into_iter()
        .filter(|a| a.0 == "Warding" || a.0 == "Finding")
        .map(|a| (a.0, a.1))
        .collect();
    assert_eq!(
        ready,
        [
            ("Finding".to_string(), true),
            ("Warding".to_string(), false)
        ]
    );

    // Readying what is no longer learnt is a problem
    pick(&game, &mut d, "charms", &["warding", "mending"]).unwrap();
    let problems: Vec<String> = draft::view(&game, &d)
        .unwrap()
        .problems
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert_eq!(problems, ["Finding is not one you have"]);
}

/// A step which learns with `ready` readies what it learns before
/// anything else: in the draft, first among the finished character's
/// abilities, and so in the seat (see Choice processes in
/// DSL.md).
#[test]
fn a_step_which_learns_with_ready_readies_what_it_learns() {
    let text = SYSTEM.replace(
        "    label = \"Ready charm\"\n    short = \"Choose the charm you start with ready.\"\n    from  = charm\n    ready = true\n",
        "    label  = \"Favoured charm\"\n    short  = \"Choose one more, always ready.\"\n    from   = charm\n    source = self.path\n    ready  = true\n",
    );
    assert_ne!(text, SYSTEM, "test setup");
    let game = charming_rpg_dsl::load_sources(&[("system.charmrpg", &text)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut d = wren(&game);
    // Learnt, not chosen among what was learnt
    pick(&game, &mut d, "first_charm", &["mending"]).unwrap();
    let charms: Vec<_> = on_sheet(&game, &d)
        .into_iter()
        .filter(|a| ["Warding", "Finding", "Mending"].contains(&a.0.as_str()))
        .map(|a| (a.0, a.1, a.2))
        .collect();
    // Wits 1: Mending is the one ready
    assert_eq!(
        charms,
        [
            ("Warding".to_string(), false, Some("Witch".to_string())),
            ("Finding".to_string(), false, Some("Witch".to_string())),
            ("Mending".to_string(), true, Some("Witch".to_string()))
        ]
    );
    let done = draft::finish(&game, &d).unwrap();
    let charms: Vec<&str> = done
        .items
        .iter()
        .filter(|i| i.holder == "charm")
        .map(|i| i.definition.as_str())
        .collect();
    assert_eq!(charms, ["mending", "warding", "finding"]);
    let mut world = world();
    let seat = world.by_key("first").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let ready: Vec<_> = abilities(&world, seat)
        .into_iter()
        .filter(|a| a.1)
        .map(|a| a.0)
        .collect();
    assert!(ready.contains(&"Mending".to_string()), "{ready:?}");
    assert!(!ready.contains(&"Warding".to_string()), "{ready:?}");
}

#[test]
fn an_edit_replacing_a_source_moves_what_came_from_it() {
    let game = game();
    let d = wren(&game);
    let done = draft::finish(&game, &d).unwrap();
    let mut world = world();
    let seat = world.by_key("first").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let mut e = edit::start(&game, &d, "first", "Wren", Some("hedge"));
    pick(&game, &mut e, "path", &["tinker"]).unwrap();
    pick(&game, &mut e, "charms", &["spark", "gearing"]).unwrap();
    let c = edit::change(&game, &e, &world.current_character(seat)).unwrap();
    assert!(c.can_apply(), "{:?}", c.problems);
    let applied = edit::AppliedEdit {
        at: 0,
        world: Some("hedge".into()),
        change: c,
    };
    world
        .apply_character_edit(seat, "edited".into(), applied, edit::made_from(&e), &[])
        .unwrap();
    let knacks: Vec<_> = abilities(&world, seat)
        .into_iter()
        .filter(|a| a.0 == "Whistle" || a.0 == "Knot")
        .collect();
    let tinker = Some("Tinker".to_string());
    assert_eq!(
        knacks,
        [
            ("Whistle".to_string(), true, tinker.clone()),
            ("Knot".to_string(), true, tinker),
        ]
    );
    // And the Broom the witch's path granted has gone with it
    assert!(abilities(&world, seat).iter().all(|a| a.0 != "Broom"));
}

#[test]
fn a_source_in_a_container_or_not_held_comes_back_named() {
    let game = game();
    let mut d = wren(&game);
    pick(&game, &mut d, "keepsakes", &["acorn", "feather"]).unwrap();
    pick(&game, &mut d, "keepsake_knack", &["hum"]).unwrap();
    let done = draft::finish(&game, &d).unwrap();
    let hum = done
        .items
        .iter()
        .find(|i| i.definition == "hum" && i.from.is_some())
        .unwrap();
    assert_eq!(hum.from.as_deref(), Some("keepsakes"));
    assert_eq!(hum.from_item.as_deref(), Some("feather"));

    let mut world = world();
    let seat = world.by_key("first").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let hum_from = |world: &Game<MemoryStorage>, seat| {
        abilities(world, seat)
            .into_iter()
            .filter(|a| a.0 == "Hum")
            .map(|a| a.2)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        hum_from(&world, seat),
        [None, Some("Grey feather".to_string())]
    );

    // Named as it is now
    let feather = world
        .world()
        .held(seat, "keepsakes")
        .find(|e| e.definition.as_deref() == Some("feather"))
        .map(|e| e.id)
        .unwrap();
    world
        .edit(
            Edit::Set {
                entity: feather,
                attribute: "COLOUR".into(),
                value: Value::String("Gold".into()),
            },
            None,
        )
        .unwrap();
    assert_eq!(
        hum_from(&world, seat),
        [None, Some("Gold feather".to_string())]
    );

    // Put down, it is no longer held, so only its name goes back
    let lane = world.by_key("lane").unwrap();
    world
        .edit(
            Edit::Move {
                entity: feather,
                to: lane,
                holder: None,
            },
            None,
        )
        .unwrap();
    let back = world.returned_character(seat);
    let hum = back
        .items
        .iter()
        .find(|i| i.definition == "hum" && i.from_name.is_some())
        .unwrap();
    assert_eq!(hum.from_name.as_deref(), Some("Gold feather"));
    assert_eq!(hum.from, None);

    // And comes to another seat with it
    let other = world.by_key("second").unwrap();
    world
        .seat_character(
            other,
            &back.name,
            &back.attributes,
            &back.items,
            Some(&d),
            &[],
        )
        .unwrap();
    assert_eq!(
        hum_from(&world, other),
        [None, Some("Gold feather".to_string())]
    );
}

#[test]
fn uses_spent_go_back_to_the_library_and_come_to_a_seat() {
    let game = game();
    let d = wren(&game);
    let done = draft::finish(&game, &d).unwrap();
    let mut world = world();
    let seat = world.by_key("first").unwrap();
    world
        .seat_character(
            seat,
            &done.name,
            &done.attributes,
            &done.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let cast = world
        .actions_for(seat)
        .into_iter()
        .find(|o| o.label == "Cast Warding")
        .unwrap();
    let out = world
        .submit_as(Some(seat), "cast", &cast.inputs, Answerer::Gm)
        .unwrap();
    assert!(matches!(out, Outcome::Accepted { .. }), "{out:?}");

    let back = world.returned_character(seat);
    let warding = back
        .items
        .iter()
        .find(|i| i.definition == "warding")
        .unwrap();
    assert_eq!(warding.used, 1);
    // Uses are its state, not which it is, so an edit sees the same item
    assert_eq!(*warding, held("warding", "charm", Some("path")));

    let other = world.by_key("second").unwrap();
    world
        .seat_character(
            other,
            &back.name,
            &back.attributes,
            &back.items,
            Some(&d),
            &[],
        )
        .unwrap();
    let left = world
        .abilities_of(other, Viewer::gm(None))
        .into_iter()
        .find(|a| a.name == "Warding")
        .and_then(|a| a.uses_left);
    assert_eq!(left, Some(1));
}

/// A game where two slots each grant a feature, for what slots grant in a
/// draft.
const GRANTING: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "hero" {
  slot "style" {
    holds = style
  }
  slot "calling" {
    holds = calling
  }
}
entity_type "style" {}
entity_type "calling" {}
entity_type "feature" {
  ability {
    holder = hero
    label  = "Features"
  }
}
definition "guard_feat" {
  type        = feature
  name        = "Guard"
  description = "Guard."
}
definition "wind" {
  type        = feature
  name        = "Wind"
  description = "Wind."
}
definition "guarding" {
  type        = style
  description = "Guarding."
  grants      = [guard_feat]
}
definition "fighter" {
  type        = calling
  description = "Fighter."
  grants      = [wind]
}
sheet "h" {
  subject_type = hero
  page "p" {
    label = "P"
    group "g" {
      abilities "f" {
        kind = feature
      }
    }
  }
}
choice_process "c" {
  label   = "Make"
  creates = hero
  sheet   = h
  step "name" {
    kind      = "text"
    label     = "Name"
    short     = "Who?"
    attribute = self.name
  }
  step "calling" {
    kind  = "choose"
    label = "Calling"
    short = "One."
    from  = calling
    to    = self.calling
    min   = 1
    max   = 1
  }
  step "style" {
    kind  = "choose"
    label = "Style"
    short = "One."
    from  = style
    to    = self.style
    min   = 1
    max   = 1
  }
}
"#;

/// The names of the features on a sheet's first group.
fn features(sheet: &charming_rpg_engine::sheet::SheetModel) -> Vec<String> {
    sheet
        .columns
        .iter()
        .flat_map(|c| &c.groups)
        .flat_map(|g| &g.parts)
        .flat_map(|p| match p {
            charming_rpg_engine::sheet::PartModel::Abilities { abilities, .. } => {
                abilities.iter().map(|a| a.name.clone()).collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

/// Adding an entity granted again what every slot already held granted, so
/// a fighter had Second Wind twice, and a fighting style's feature took
/// the place of others.
#[test]
fn what_slots_grant_in_a_draft_is_granted_once() {
    let game = charming_rpg_dsl::load_sources(&[("s.charmrpg", GRANTING)], false)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut made = draft::new_draft(&game, 1).unwrap();
    let pick = |made: &mut Draft, step: &str, chosen: &[&str]| {
        let chosen = chosen.iter().map(|c| c.to_string()).collect();
        draft::choose(&game, made, step, &Request::Picked { chosen }).unwrap();
    };
    draft::choose(
        &game,
        &mut made,
        "name",
        &Request::Text {
            text: "Wren".into(),
        },
    )
    .unwrap();
    // None yet, and the list is still called by its kind's label
    let sheet = draft::sheet(&game, &made, None, false).unwrap();
    let labels: Vec<&str> = sheet
        .columns
        .iter()
        .flat_map(|c| &c.groups)
        .flat_map(|g| &g.parts)
        .filter_map(|p| match p {
            charming_rpg_engine::sheet::PartModel::Abilities { label, .. } => Some(label.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["Features"]);
    pick(&mut made, "calling", &["fighter"]);
    let sheet = draft::sheet(&game, &made, None, false).unwrap();
    assert_eq!(features(&sheet), ["Wind"]);
    pick(&mut made, "style", &["guarding"]);
    let sheet = draft::sheet(&game, &made, None, false).unwrap();
    assert_eq!(features(&sheet), ["Wind", "Guard"]);
    let finished = draft::finish(&game, &made).unwrap();
    let sheet = draft::finished_sheet(&game, &finished, None).unwrap();
    assert_eq!(features(&sheet), ["Wind", "Guard"]);
}
