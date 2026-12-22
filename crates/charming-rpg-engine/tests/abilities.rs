//! Abilities: Vigil's rites, kept ready one at a time, with uses which dawn
//! gives back, and a lantern which gives one while it is held (see
//! Abilities in docs/dsl/abilities.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::{FixedClock, MemoryStorage};
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{Edit, EntityId, Input, Value};
use charming_rpg_engine::{ActionOption, Game, Outcome, Viewer};

mod support;
use support::{accepted, id, night};

fn options(game: &Game<MemoryStorage>, who: EntityId, action: &str) -> Vec<ActionOption> {
    game.actions_for(who)
        .into_iter()
        .filter(|o| o.action == action)
        .collect()
}

/// The GM takes an action for a character, with the first of its options
/// whose label starts so.
fn take(game: &mut Game<MemoryStorage>, who: EntityId, action: &str, label: &str) -> Outcome {
    let option = options(game, who, action)
        .into_iter()
        .find(|o| o.label.starts_with(label))
        .unwrap_or_else(|| panic!("no {action} {label}: {:?}", game.actions_for(who)));
    game.submit_as(Some(who), action, &option.inputs, Answerer::Gm)
        .unwrap()
}

/// Each ability of a character: its name, whether it is ready, and the uses
/// it has left.
fn abilities(game: &Game<MemoryStorage>, who: EntityId) -> Vec<(String, bool, Option<u64>)> {
    game.abilities_of(who, Viewer::gm(None))
        .into_iter()
        .map(|a| (a.name, a.ready, a.uses_left))
        .collect()
}

fn ability(game: &Game<MemoryStorage>, who: EntityId, name: &str) -> EntityId {
    game.abilities_of(who, Viewer::gm(None))
        .into_iter()
        .find(|a| a.name == name)
        .unwrap()
        .id
}

#[test]
fn a_character_starts_with_its_abilities_and_keeps_one_ready() {
    let game = night();
    let (ash, bryn) = (id(&game, "ash"), id(&game, "bryn"));
    assert_eq!(
        abilities(&game, bryn),
        [
            ("Ward".to_string(), true, Some(2)),
            ("Mend".to_string(), false, Some(1)),
        ]
    );
    // The lantern in Ash's hand gives Flare, always ready.
    assert_eq!(
        abilities(&game, ash),
        [("Flare".to_string(), true, Some(1))]
    );
    let view = &game.abilities_of(bryn, Viewer::gm(None))[0];
    assert_eq!(view.kind_label, "Rites");
    assert_eq!(view.ready_label.as_deref(), Some("Kept"));
    // An ability is no thing in the world.
    assert!(game.world().things().all(|e| e.id != view.id));
}

#[test]
fn an_action_is_offered_for_each_ready_ability_with_it_as_source() {
    let game = night();
    let bryn = id(&game, "bryn");
    let ward = ability(&game, bryn, "Ward");
    let wards = options(&game, bryn, "ward");
    assert_eq!(wards.len(), 2, "{wards:?}");
    assert!(
        wards
            .iter()
            .all(|o| o.inputs.get("source") == Some(&Input::Entity(ward)))
    );
    // Mend is not kept ready, so nothing is offered for it.
    assert!(options(&game, bryn, "mend").is_empty());
}

#[test]
fn uses_are_spent_and_dawn_gives_them_back() {
    let mut game = night();
    let (ash, bryn) = (id(&game, "ash"), id(&game, "bryn"));
    accepted(take(&mut game, bryn, "ward", "Ward Ash"));
    assert!(
        game.world()
            .instances
            .iter()
            .any(|i| i.target == ash && i.status == "shielded")
    );
    accepted(take(&mut game, bryn, "ward", "Ward Bryn"));
    assert_eq!(
        abilities(&game, bryn)[0],
        ("Ward".to_string(), true, Some(0))
    );
    let spent = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::AbilityUsed { .. }))
        .count();
    assert_eq!(spent, 2);
    let ward = &options(&game, bryn, "ward")[0];
    assert_eq!(ward.unavailable.as_deref(), Some("Ward has no uses left"));
    let refused = game
        .submit_as(Some(bryn), "ward", &ward.inputs.clone(), Answerer::Gm)
        .unwrap();
    assert!(matches!(refused, Outcome::Rejected { .. }), "{refused:?}");

    accepted(game.run_command("dawn", &[bryn], BTreeMap::new()).unwrap());
    assert_eq!(
        abilities(&game, bryn)[0],
        ("Ward".to_string(), true, Some(2))
    );
    let recovered =
        game.timeline().unwrap().iter().any(
            |e| matches!(&e.kind, EntryKind::Event { event, .. } if event == "engine.recovered"),
        );
    assert!(recovered);
}

#[test]
fn keeping_another_lets_the_first_go_and_costs_are_paid() {
    let mut game = night();
    let bryn = id(&game, "bryn");
    accepted(take(&mut game, bryn, "keep", "Keep Mend ready"));
    assert_eq!(
        abilities(&game, bryn),
        [
            ("Ward".to_string(), false, Some(2)),
            ("Mend".to_string(), true, Some(1)),
        ]
    );
    let resolve =
        |g: &Game<MemoryStorage>| g.world().entity(bryn).unwrap().stored["RESOLVE"].clone();
    let mend = |game: &Game<MemoryStorage>, n: i64| {
        let mut inputs = options(game, bryn, "mend")[1].inputs.clone();
        inputs.insert(
            "resolve".into(),
            Input::Value {
                value: Value::whole(n),
            },
        );
        inputs
    };
    // The cost reads how much Resolve was chosen (see Several inputs in docs/dsl/actions.md).
    let two = mend(&game, 2);
    accepted(
        game.submit_as(Some(bryn), "mend", &two, Answerer::Gm)
            .unwrap(),
    );
    assert_eq!(resolve(&game), Value::whole(1));

    // Dawn gives Mend back, and the GM takes Resolve away: it cannot be paid.
    accepted(game.run_command("dawn", &[bryn], BTreeMap::new()).unwrap());
    assert_eq!(resolve(&game), Value::whole(3));
    let set = Edit::Set {
        entity: bryn,
        attribute: "RESOLVE".into(),
        value: Value::whole(0),
    };
    game.edit(set, None).unwrap();
    let one = mend(&game, 1);
    let refused = game
        .submit_as(Some(bryn), "mend", &one, Answerer::Gm)
        .unwrap();
    assert_eq!(
        refused,
        Outcome::Rejected {
            reason: "Resolve: needs 1, has 0".into()
        }
    );
}

#[test]
fn a_lantern_gives_flare_only_while_it_is_held() {
    let mut game = night();
    let (ash, gate, lantern) = (id(&game, "ash"), id(&game, "gate"), id(&game, "lantern"));
    assert_eq!(options(&game, ash, "flare").len(), 1);
    let put_down = Edit::Move {
        entity: lantern,
        to: gate,
        holder: None,
    };
    accepted(game.edit(put_down, None).unwrap());
    assert!(abilities(&game, ash).is_empty());
    assert!(options(&game, ash, "flare").is_empty());
    let lost =
        game.timeline().unwrap().iter().any(
            |e| matches!(&e.kind, EntryKind::AbilityLost { ability, .. } if ability == "flare"),
        );
    assert!(lost);

    let pick_up = Edit::Move {
        entity: lantern,
        to: ash,
        holder: Some("hand".into()),
    };
    accepted(game.edit(pick_up, None).unwrap());
    assert_eq!(
        abilities(&game, ash),
        [("Flare".to_string(), true, Some(1))]
    );
}

#[test]
fn undo_gives_back_a_use() {
    let mut game = night();
    let bryn = id(&game, "bryn");
    let tick = game.world().tick + 1;
    accepted(take(&mut game, bryn, "ward", "Ward Ash"));
    assert_eq!(abilities(&game, bryn)[0].2, Some(1));
    accepted(game.undo(tick).unwrap());
    assert_eq!(abilities(&game, bryn)[0].2, Some(2));
}

const BOOK: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {
  attribute "STR" {
    type    = number
    default = 1
  }
}
entity_type "spell" {
  ability {
    holder = being
    label  = "Spells"
    ready {
      label = "Prepared"
      limit = holder.STR
    }
  }
}
definition "zap" {
  type = spell
  name = "Zap"
}
definition "pop" {
  type = spell
  name = "Pop"
}
definition "boom" {
  type = spell
  name = "Boom"
}
definition "imp" {
  type      = being
  name      = "Imp"
  abilities = [zap, pop]
}
action "prepare" {
  label = "Prepare ${input.spell.name}"
  actor = being
  input "spell" {
    options = [for s in abilities(self, entity_type.spell) : s if !contains(ready_abilities(self), s)]
  }
  effect "prepare" {
    ability = input.spell
  }
}
action "study" {
  label = "Study"
  actor = being
  effect "learn" {
    ability = definition.boom
  }
}
action "forget" {
  label = "Forget ${input.spell.name}"
  actor = being
  input "spell" {
    options = abilities(self)
  }
  effect "forget" {
    ability = input.spell
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type      = being
  name      = "Hero"
  abilities = [zap, pop]
}
"#;

/// `has_ability` and `is_ready` say whether an entity has an ability made
/// from a definition, and whether it is ready, which every game with
/// abilities wrote by hand (see Smaller functions in MVP36.md).
#[test]
fn has_ability_and_is_ready_ask_after_one_by_its_definition() {
    let book = BOOK.replace(
        "entity_type \"being\" {",
        "entity_type \"being\" {\n  derived \"HAS_POP\" {\n    value = has_ability(self, definition.pop)\n  }\n  derived \"POP_READY\" {\n    value = is_ready(self, definition.pop)\n  }\n  derived \"HAS_BOOM\" {\n    value = has_ability(self, definition.boom)\n  }",
    );
    let mut game = support::world(&book, 1);
    let hero = id(&game, "hero");
    let read = |game: &Game<MemoryStorage>, a: &str| game.attribute(hero, a).unwrap();
    assert_eq!(read(&game, "HAS_POP"), Value::Bool(true));
    assert_eq!(read(&game, "POP_READY"), Value::Bool(false));
    assert_eq!(read(&game, "HAS_BOOM"), Value::Bool(false));
    accepted(support::act(&mut game, "study"));
    assert_eq!(read(&game, "HAS_BOOM"), Value::Bool(true));
    let set = Edit::Set {
        entity: hero,
        attribute: "STR".into(),
        value: Value::whole(2),
    };
    game.edit(set, None).unwrap();
    accepted(support::act_on(&mut game, "prepare", "Prepare Pop"));
    assert_eq!(read(&game, "POP_READY"), Value::Bool(true));
}

fn halted(outcome: Outcome) -> String {
    match outcome {
        Outcome::Halted { reason, .. } => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn readying_over_the_limit_halts_and_says_what_it_is() {
    let mut game = support::world(BOOK, 1);
    let hero = id(&game, "hero");
    assert_eq!(
        abilities(&game, hero),
        [
            ("Zap".to_string(), true, None),
            ("Pop".to_string(), false, None)
        ]
    );
    let reason = halted(support::act_on(&mut game, "prepare", "Prepare Pop"));
    assert!(
        reason.contains("Hero has 1 of 1 Spells prepared already"),
        "{reason}"
    );
    // A larger limit leaves room.
    let set = Edit::Set {
        entity: hero,
        attribute: "STR".into(),
        value: Value::whole(2),
    };
    game.edit(set, None).unwrap();
    accepted(support::act_on(&mut game, "prepare", "Prepare Pop"));
    assert_eq!(abilities(&game, hero)[1], ("Pop".to_string(), true, None));
}

/// Something made in play from a definition with abilities has them,
/// ready as far as their kind's limit allows, as one the world starts with.
#[test]
fn an_entity_made_in_play_has_its_definitions_abilities() {
    let mut game = support::world(BOOK, 1);
    let made = Edit::Create {
        description: None,
        key: Some("imp".into()),
        name: "Imp".into(),
        entity_type: None,
        definition: Some("imp".into()),
        location: None,
        holder: None,
        values: BTreeMap::new(),
    };
    game.edit(made, None).unwrap();
    let imp = id(&game, "imp");
    assert_eq!(
        abilities(&game, imp),
        [
            ("Zap".to_string(), true, None),
            ("Pop".to_string(), false, None)
        ]
    );
    let gained = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::AbilityGained { .. }) && e.target == Some(imp))
        .count();
    assert_eq!(gained, 2);
}

#[test]
fn a_negative_limit_is_an_error_not_a_limit_of_none() {
    let mut game = support::world(BOOK, 1);
    let hero = id(&game, "hero");
    let set = Edit::Set {
        entity: hero,
        attribute: "STR".into(),
        value: Value::whole(-1),
    };
    game.edit(set, None).unwrap();
    let reason = halted(support::act_on(&mut game, "prepare", "Prepare Pop"));
    assert!(
        reason.contains("`limit` must be a whole number"),
        "{reason}"
    );
}

#[test]
fn an_ability_is_learnt_once_and_can_be_forgotten() {
    let mut game = support::world(BOOK, 1);
    let hero = id(&game, "hero");
    accepted(support::act_on(&mut game, "study", "Study"));
    // Learnt, not ready: readying is the game's own choice.
    assert_eq!(abilities(&game, hero)[2], ("Boom".to_string(), false, None));
    let reason = halted(support::act_on(&mut game, "study", "Study"));
    assert!(reason.contains("Hero already has Boom"), "{reason}");
    accepted(support::act_on(&mut game, "forget", "Forget Zap"));
    let names: Vec<String> = abilities(&game, hero).into_iter().map(|a| a.0).collect();
    assert_eq!(names, ["Pop", "Boom"]);
}

/// An entity may know abilities it has not made ready, as `learn` leaves one,
/// where the limit has room for them: it readies each by preparing it.
#[test]
fn an_ability_known_and_not_ready_stays_so_until_it_is_prepared() {
    let text = BOOK
        .replace(
            "entity \"hero\" {\n  type      = being\n  name      = \"Hero\"\n  abilities = [zap, pop]\n}",
            "entity \"hero\" {\n  type      = being\n  name      = \"Hero\"\n  STR       = 3\n  abilities = [zap]\n  abilities_learnt = [pop, boom]\n}",
        );
    assert_ne!(text, BOOK);
    let mut game = support::world(&text, 1);
    let hero = id(&game, "hero");
    // Three may be ready, and only the one which was taught as ready is
    assert_eq!(
        abilities(&game, hero),
        [
            ("Zap".to_string(), true, None),
            ("Pop".to_string(), false, None),
            ("Boom".to_string(), false, None),
        ]
    );
    accepted(support::act_on(&mut game, "prepare", "Prepare Pop"));
    assert_eq!(abilities(&game, hero)[1], ("Pop".to_string(), true, None));
    assert_eq!(abilities(&game, hero)[2], ("Boom".to_string(), false, None));
}

/// A roll modifier belongs to an ability while its holder has it ready, as
/// one on an item does while it is carried (see Before the roll: roll modifiers in docs/dsl/rolls.md).
const KNACKS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {}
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
    ready {
      label = "Ready"
      limit = 1
    }
  }
}
definition "steady" {
  type        = knack
  name        = "Steady"
  description = "Three more."
}
definition "lucky" {
  type        = charm
  name        = "Lucky"
  description = "Ten more, while ready."
}
roll_tag "try" {}
roll_modifier "steady" {
  applies_to = knack
  rolls      = [try]
  when       = self.definition == definition.steady
  add        = 3
}
roll_modifier "lucky" {
  applies_to = charm
  rolls      = [try]
  add        = 10
}
action "try" {
  label = "Try"
  actor = hero
  roll "go" {
    dice = "1d6"
    tags = [try]
  }
}
action "unready_lucky" {
  label = "Put Lucky away"
  actor = hero
  effect "prepare" {
    ability = abilities(self, entity_type.charm)[0]
    ready   = false
  }
}
entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type      = hero
  name      = "Hero"
  location  = field
  abilities = [steady, lucky]
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

#[test]
fn an_abilitys_roll_modifiers_count_while_it_is_ready() {
    let mut game = support::world(KNACKS, 1);
    let hero = id(&game, "hero");
    let added = |game: &mut Game<MemoryStorage>| {
        accepted(
            game.submit_as(Some(hero), "try", &Default::default(), Answerer::Player)
                .unwrap(),
        );
        let record = game
            .timeline()
            .unwrap()
            .iter()
            .rev()
            .find_map(|e| match &e.kind {
                EntryKind::Roll { record, .. } => Some(record.clone()),
                _ => None,
            })
            .unwrap();
        record
            .total
            .checked_sub(record.natural)
            .unwrap()
            .to_string()
    };
    // Steady is always ready, and Lucky starts so
    assert_eq!(added(&mut game), "13");
    accepted(
        game.submit_as(
            Some(hero),
            "unready_lucky",
            &Default::default(),
            Answerer::Player,
        )
        .unwrap(),
    );
    assert_eq!(added(&mut game), "3");
}

/// What something held grants goes to the nearest holder who can have it
/// (see Abilities in docs/dsl/abilities.md): a subclass in its class's slot grants
/// to the hero who holds the class.
const CALLINGS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  slot "calling" {
    holds = calling
  }
}
entity_type "calling" {
  slot "path" {
    holds = path
  }
}
entity_type "path" {}
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
definition "steady" {
  type        = knack
  name        = "Steady"
  description = "From the calling."
}
definition "keen" {
  type        = knack
  name        = "Keen"
  description = "From the path."
}
definition "warden" {
  type        = calling
  name        = "Warden"
  description = "A calling."
  grants      = [steady]
}
definition "ranger_path" {
  type        = path
  name        = "Ranger's path"
  description = "A path of the calling."
  grants      = [keen]
}
entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type     = hero
  name     = "Hero"
  location = field
}
entity "hero_calling" {
  definition = warden
  location   = hero
  holder     = "calling"
}
entity "hero_path" {
  definition = ranger_path
  location   = hero_calling
  holder     = "path"
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

#[test]
fn a_grant_passes_up_to_the_nearest_holder_who_can_have_it() {
    let mut game = support::world(CALLINGS, 1);
    let hero = id(&game, "hero");
    let path = id(&game, "hero_path");
    let had = |game: &Game<MemoryStorage>| {
        let mut names: Vec<(String, Option<String>)> = game
            .abilities_of(hero, Viewer::gm(None))
            .into_iter()
            .map(|a| (a.name, a.source))
            .collect();
        names.sort();
        names
    };
    assert_eq!(
        had(&game),
        [
            ("Keen".to_string(), Some("Ranger's path".to_string())),
            ("Steady".to_string(), Some("Warden".to_string())),
        ]
    );
    // Taking the path away takes its grant
    game.edit(Edit::Remove { entity: path }, None).unwrap();
    assert_eq!(
        had(&game),
        [("Steady".to_string(), Some("Warden".to_string()))]
    );
}

/// A progression grants each row up to the level of what holds it, so a
/// GM's edit of the level gives and takes features (see Abilities in
/// DSL.md).
const LEVELS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "hero" {
  slot "calling" {
    holds = calling
  }
}
entity_type "calling" {
  attribute "LEVEL" {
    type    = number
    default = 1
  }
}
entity_type "knack" {
  ability {
    holder = hero
    label  = "Knacks"
  }
}
definition "steady" {
  type        = knack
  name        = "Steady"
  description = "At 1st."
}
definition "keen" {
  type        = knack
  name        = "Keen"
  description = "At 2nd."
}
definition "bold" {
  type        = knack
  name        = "Bold"
  description = "At 3rd."
}
table "warden" {
  key  = "LEVEL"
  rows = [
    { LEVEL = 1, KNACKS = [steady] },
    { LEVEL = 2, KNACKS = [keen] },
    { LEVEL = 3, KNACKS = [bold] },
  ]

  column "LEVEL" {
    type = number
  }
  column "KNACKS" {
    type = list(definition)
  }
}
definition "warden" {
  type        = calling
  name        = "Warden"
  description = "A calling."

  progression {
    table  = table.warden
    level  = self.LEVEL
    grants = row.KNACKS
  }
}
entity "field" {
  type = place
  name = "Field"
}
entity "hero" {
  type     = hero
  name     = "Hero"
  location = field
}
entity "hero_calling" {
  definition = warden
  location   = hero
  holder     = "calling"
}
scenario "s" {
  name   = "S"
  system = s
  player = hero
}
"#;

#[test]
fn a_progression_grants_by_level() {
    let mut game = support::world(LEVELS, 1);
    let hero = id(&game, "hero");
    let calling = id(&game, "hero_calling");
    let had = |game: &Game<MemoryStorage>| {
        game.abilities_of(hero, Viewer::gm(None))
            .into_iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(had(&game), ["Steady"]);
    let level = |game: &mut Game<MemoryStorage>, n: i64| {
        let set = Edit::Set {
            entity: calling,
            attribute: "LEVEL".into(),
            value: Value::whole(n),
        };
        game.edit(set, None).unwrap();
    };
    level(&mut game, 3);
    assert_eq!(had(&game), ["Steady", "Keen", "Bold"]);
    level(&mut game, 2);
    assert_eq!(had(&game), ["Steady", "Keen"]);
}

/// A container which says it grants: two callings in it both grant, each by
/// its own level, and one in another container gives nothing (see Several classes in docs/engine/characters.md).
#[test]
fn a_granting_container_holds_several_callings() {
    let text = LEVELS
        .replace(
            r#"  slot "calling" {
    holds = calling
  }"#,
            r#"  container "callings" {
    holds  = calling
    grants = true
  }
  container "pack" {
    holds = calling
  }"#,
        )
        .replace(
            r#"entity "hero_calling" {
  definition = warden
  location   = hero
  holder     = "calling"
}"#,
            r#"entity "hero_calling" {
  definition = warden
  location   = hero
  holder     = "callings"
  LEVEL      = 2
}
entity "hero_seer" {
  definition = seer
  location   = hero
  holder     = "callings"
}
entity "hero_spare" {
  definition = seer
  location   = hero
  holder     = "pack"
}
definition "seer" {
  type        = calling
  name        = "Seer"
  description = "Another calling."
  grants      = [bold]
}"#,
        );
    let game = support::world(&text, 1);
    let hero = id(&game, "hero");
    let mut had: Vec<(String, Option<String>)> = game
        .abilities_of(hero, Viewer::gm(None))
        .into_iter()
        .map(|a| (a.name, a.source))
        .collect();
    had.sort();
    assert_eq!(
        had,
        [
            ("Bold".to_string(), Some("Seer".to_string())),
            ("Keen".to_string(), Some("Warden".to_string())),
            ("Steady".to_string(), Some("Warden".to_string())),
        ]
    );
}

/// A progression may read its level from whoever holds it, so the level is
/// a value of the character, kept and carried as any other.
#[test]
fn a_progression_reads_its_level_from_the_holder() {
    let text = LEVELS
        .replace(
            r#"entity_type "hero" {
  slot "calling" {"#,
            r#"entity_type "hero" {
  attribute "WARDEN_LEVEL" {
    type    = number
    default = 1
  }
  slot "calling" {"#,
        )
        .replace("level  = self.LEVEL", "level  = self.location.WARDEN_LEVEL");
    let mut game = support::world(&text, 1);
    let hero = id(&game, "hero");
    let had = |game: &Game<MemoryStorage>| {
        game.abilities_of(hero, Viewer::gm(None))
            .into_iter()
            .map(|a| a.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(had(&game), ["Steady"]);
    let set = Edit::Set {
        entity: hero,
        attribute: "WARDEN_LEVEL".into(),
        value: Value::whole(3),
    };
    game.edit(set, None).unwrap();
    assert_eq!(had(&game), ["Steady", "Keen", "Bold"]);
}

/// Recharging (see Statuses in docs/dsl/statuses.md): a plain power gets every use back by its
/// kind's recovery; a wand gets 2 back by the same recovery, as its own
/// recharge says; a breath rolls on an event, and gets every use back on
/// `needs` or more, and a curse never does.
const CHARGES: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "being" {}
recovery "rest" {
  label      = "Rest"
  applies_to = being
}
event "tick" {}
entity_type "power" {
  ability {
    holder   = being
    label    = "Powers"
    uses     = 5
    recovers = [rest]
  }
}
definition "plain" {
  type = power
  name = "Plain"
}
definition "wand" {
  type = power
  name = "Wand"
  recharge {
    recovery = rest
    gives    = 2
  }
}
definition "breath" {
  type = power
  name = "Breath"
  recharge {
    on    = tick
    roll  = "1d6"
    needs = 1
  }
}
definition "curse" {
  type = power
  name = "Curse"
  recharge {
    on    = tick
    roll  = "1d6"
    needs = 7
  }
}
action "spend" {
  label   = "Spend ${source.name}"
  actor   = being
  ability = power
}
action "rest" {
  label = "Rest"
  actor = being
  effect "recover" {
    recovery = rest
  }
}
action "tick" {
  label = "Tick"
  actor = being
  effect "emit" {
    event  = tick
    target = self
  }
}
scenario "t" {
  name   = "T"
  system = s
  player = hero
}
entity "hero" {
  type      = being
  name      = "Hero"
  abilities = [plain, wand, breath, curse]
}
"#;

#[test]
fn abilities_recharge_as_their_definitions_say() {
    let defs = charming_rpg_dsl::load_sources(&[("game.charmrpg", CHARGES)], true)
        .unwrap_or_else(|f| panic!("{}", f.render()));
    let mut game =
        Game::create_seeded(defs, MemoryStorage::default(), Box::new(FixedClock(0)), 1).unwrap();
    let hero = id(&game, "hero");
    for name in ["Plain", "Wand", "Breath", "Curse"] {
        for _ in 0..4 {
            accepted(take(&mut game, hero, "spend", &format!("Spend {name}")));
        }
    }
    let left = |game: &Game<MemoryStorage>| -> Vec<Option<u64>> {
        abilities(game, hero).into_iter().map(|a| a.2).collect()
    };
    assert_eq!(left(&game), [Some(1), Some(1), Some(1), Some(1)]);
    accepted(take(&mut game, hero, "rest", "Rest"));
    // All back for Plain, 2 for the wand, none for those which recharge on
    // the event
    assert_eq!(left(&game), [Some(5), Some(3), Some(1), Some(1)]);
    accepted(take(&mut game, hero, "tick", "Tick"));
    assert_eq!(left(&game), [Some(5), Some(3), Some(5), Some(1)]);
    // Each recharge roll is on the Timeline
    let rolls = game
        .timeline()
        .unwrap()
        .iter()
        .filter(|e| matches!(&e.kind, EntryKind::Roll { name, .. } if name == "recharge"))
        .count();
    assert_eq!(rolls, 2);
}

#[test]
fn a_recharge_is_checked() {
    let errors = |from: &str, to: &str| {
        let text = CHARGES.replace(from, to);
        assert_ne!(text, CHARGES, "test setup");
        charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
            .err()
            .map(|f| f.render())
            .unwrap_or_default()
    };
    let e = errors("    roll  = \"1d6\"\n    needs = 1\n", "    needs = 1\n");
    assert!(
        e.contains("by a `recovery`, with `gives`, or by an event `on`, with `roll` and `needs`"),
        "{e}"
    );
    let e = errors("    gives    = 2\n", "    gives    = true\n");
    assert!(
        e.contains("`gives` must be dice, e.g. \"1d6+1\", or a number, but this is true or false"),
        "{e}"
    );
    let e = errors("    uses     = 5\n", "");
    assert!(
        e.contains("which only an ability whose kind has `uses` can have"),
        "{e}"
    );
}

/// A kind's `uses` reads its holder as well as the ability, so uses can
/// follow the holder, e.g. as often as a proficiency bonus: Zap has as many
/// uses as its holder's STR, and more when STR goes up.
#[test]
fn a_kinds_uses_read_its_holder() {
    let text = BOOK.replace(
        "    holder = being\n    label  = \"Spells\"\n",
        "    holder = being\n    label  = \"Spells\"\n    uses   = holder.STR + 1\n",
    );
    let mut game = support::world(&text, 1);
    let hero = id(&game, "hero");
    let zap = |game: &Game<MemoryStorage>| {
        game.abilities_of(hero, Viewer::gm(None))
            .into_iter()
            .find(|a| a.name == "Zap")
            .and_then(|a| a.uses)
    };
    assert_eq!(zap(&game), Some(2));
    let set = Edit::Set {
        entity: hero,
        attribute: "STR".into(),
        value: Value::whole(4),
    };
    game.edit(set, None).unwrap();
    assert_eq!(zap(&game), Some(5));
}

/// The `use` effect spends one use of an ability from anything, not only
/// an action for it: here an action which is not for Zap. With none left
/// it halts and says how to skip it, and a `when` asking `uses_left`
/// skips it.
#[test]
fn the_use_effect_spends_a_use_from_anything() {
    let text = BOOK
        .replace(
            "    holder = being\n    label  = \"Spells\"\n",
            "    holder = being\n    label  = \"Spells\"\n    uses   = 1\n",
        )
        .replace(
            "action \"study\" {",
            r#"action "spark" {
  label = "Spark"
  actor = being
  effect "use" {
    ability = [for a in abilities(self) : a if a.name == "Zap"][0]
  }
}
action "fizzle" {
  label = "Fizzle"
  actor = being
  effect "use" {
    when    = uses_left([for a in abilities(self) : a if a.name == "Zap"][0]) > 0
    ability = [for a in abilities(self) : a if a.name == "Zap"][0]
  }
}
action "study" {"#,
        );
    let mut game = support::world(&text, 1);
    let hero = id(&game, "hero");
    let zap_left = |game: &Game<MemoryStorage>| {
        game.abilities_of(hero, Viewer::gm(None))
            .into_iter()
            .find(|a| a.name == "Zap")
            .and_then(|a| a.uses_left)
    };
    assert_eq!(zap_left(&game), Some(1));
    accepted(support::act_on(&mut game, "spark", "Spark"));
    assert_eq!(zap_left(&game), Some(0));
    accepted(support::act_on(&mut game, "fizzle", "Fizzle"));
    let reason = halted(support::act_on(&mut game, "spark", "Spark"));
    assert!(reason.contains("Zap has no uses left"), "{reason}");
    assert!(reason.contains("uses_left"), "{reason}");
}

/// An action's `when` reads `source`, the ability it is offered for, so it can
/// be left out for one of two copies of an ability and offered for the other:
/// A fifth edition game leaves out a copy's slot casts where another copy casts them.
#[test]
fn an_actions_when_can_read_the_ability_it_is_offered_for() {
    let book = BOOK.replace(
        "action \"study\" {",
        "action \"cast\" {\n  label   = \"Cast ${source.name}\"\n  actor   = being\n  ability = spell\n  when    = source.name != \"Pop\"\n}\naction \"study\" {",
    );
    let mut game = support::world(&book, 1);
    let hero = id(&game, "hero");
    // Zap and Pop are both known, only as many ready as STR allows
    let set = Edit::Set {
        entity: hero,
        attribute: "STR".into(),
        value: Value::whole(2),
    };
    game.edit(set, None).unwrap();
    let cast: Vec<String> = options(&game, hero, "cast")
        .into_iter()
        .map(|o| o.label)
        .collect();
    assert_eq!(cast, ["Cast Zap"]);
}
