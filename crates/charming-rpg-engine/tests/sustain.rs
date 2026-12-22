//! Sustaining: effort a source keeps up, with a limit, which ends what
//! depends on it together (see Sustaining in docs/dsl/statuses.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind, StatusEnd, SustainEnd};
use charming_rpg_engine::world::{Edit, Value};
use charming_rpg_engine::{Game, Outcome};

mod support;
use support::{act, id, world};

const GAME: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "place" {}
entity_type "being" {
  attribute "DEFENCE" {
    type    = number
    default = 12
  }
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  attribute "UNCONSCIOUS" {
    type    = bool
    default = false
  }
  attribute "KEPT" {
    type    = number
    default = 0
  }
}
sustain "concentration" {
  applies_to = being
  label      = "Concentrating"
  limit      = self.LEVEL
  when_full  = "end_oldest"
  while      = !self.UNCONSCIOUS
}
status "blessed" {
  applies_to = being
  label      = "Blessed"
  bonus {
    DEFENCE = 1
  }
  on_end {
    effect "change" {
      values {
        KEPT = -1
      }
    }
  }
}
status "hasted" {
  applies_to = being
  label      = "Hasted"
}
action "bless" {
  label = "Bless"
  actor = being
  effect "status" {
    status  = blessed
    targets = [self, entity.ally]
    sustain = concentration
  }
}
action "haste" {
  label = "Haste"
  actor = being
  effect "status" {
    status  = hasted
    target  = self
    sustain = concentration
  }
}
action "ally_hastes" {
  label = "The ally hastes"
  actor = being
  effect "status" {
    status  = hasted
    target  = entity.ally
    source  = entity.ally
    sustain = concentration
  }
}
action "faint" {
  label = "Faint"
  actor = being
  effect "set" {
    attribute = self.UNCONSCIOUS
    value     = true
  }
}
action "learn" {
  label = "Learn"
  actor = being
  effect "set" {
    attribute = self.LEVEL
    value     = 2
  }
}
action "forget" {
  label = "Forget"
  actor = being
  effect "set" {
    attribute = self.LEVEL
    value     = 1
  }
}
action "stop" {
  label = "Stop"
  actor = being
  effect "end_sustain" {
    sustain = concentration
  }
}
action "stop_first" {
  label = "Stop the first"
  actor = being
  effect "end_sustain" {
    use = sustaining(self)[0]
  }
}
# One act whose statuses start in a rule for each target, as a spell each
# target saves against
event "bless_each" {}
action "bless_by_rule" {
  label = "Bless, a rule for each"
  actor = being
  effect "emit" {
    event   = bless_each
    targets = [self, entity.ally]
  }
}
rule "bless_each" {
  applies_to = being
  on         = bless_each
  effect "status" {
    status  = blessed
    target  = self
    source  = entity.hero
    sustain = concentration
  }
}
action "count" {
  label = "Count"
  actor = being
  effect "set" {
    attribute = self.KEPT
    value     = length(sustaining(self, sustain.concentration))
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
entity "ally" {
  type     = being
  name     = "Ally"
  location = home
}
"#;

fn game_with(from: &str, to: &str) -> Game<MemoryStorage> {
    assert!(GAME.contains(from), "test setup: {from:?}");
    world(&GAME.replace(from, to), 0)
}

fn statuses(game: &Game<MemoryStorage>) -> Vec<(String, String)> {
    let name = |id| {
        game.world()
            .entity(id)
            .and_then(|e| e.key.clone())
            .unwrap_or_default()
    };
    game.world()
        .instances
        .iter()
        .map(|i| (i.status.clone(), name(i.target)))
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

fn ended(game: &Game<MemoryStorage>) -> Vec<SustainEnd> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::SustainEnded { how, .. } => Some(*how),
            _ => None,
        })
        .collect()
}

fn read(game: &Game<MemoryStorage>, key: &str, attr: &str) -> Value {
    game.attribute(id(game, key), attr).unwrap()
}

#[test]
fn a_use_on_two_targets_ends_together_to_make_room() {
    let mut game = world(GAME, 0);
    act(&mut game, "bless");
    assert_eq!(
        statuses(&game),
        pairs(&[("blessed", "hero"), ("blessed", "ally")])
    );
    act(&mut game, "count");
    assert_eq!(read(&game, "hero", "KEPT"), Value::whole(1));
    // The limit is 1: Haste ends the whole of Bless, each with its `on_end`.
    act(&mut game, "haste");
    assert_eq!(statuses(&game), pairs(&[("hasted", "hero")]));
    assert_eq!(ended(&game), [SustainEnd::Full]);
    assert_eq!(read(&game, "hero", "KEPT"), Value::whole(0));
    assert_eq!(read(&game, "ally", "KEPT"), Value::whole(-1));
    let timeline = game.timeline().unwrap();
    let sustained = timeline.iter().filter(
        |e| matches!(&e.kind, EntryKind::StatusEnded { how, .. } if *how == StatusEnd::Sustain),
    );
    assert_eq!(sustained.count(), 2);
    // The Log says it once, naming both who held it.
    let lines: Vec<String> = game
        .event_log()
        .into_iter()
        .filter(|l| l.contains(" ends on "))
        .collect();
    assert_eq!(
        lines,
        ["Blessed ends on Hero and Ally: it is no longer kept up."]
    );
    // The use itself ends with its last instance, after the sustain's end
    // and caused by that instance's.
    let at =
        |f: &dyn Fn(&EntryKind) -> bool| game.timeline().unwrap().iter().position(|e| f(&e.kind));
    let stopped = at(&|k| matches!(k, EntryKind::SustainEnded { .. })).unwrap();
    let gone = at(&|k| {
        matches!(k, EntryKind::UseEnded { status, sustain: Some(s), .. }
            if status == "blessed" && s == "concentration")
    })
    .unwrap();
    assert!(stopped < gone);
    let cause = game.timeline().unwrap()[gone].cause;
    let last = game.timeline().unwrap()[..gone]
        .iter()
        .rev()
        .find(|e| matches!(e.kind, EntryKind::StatusEnded { .. }))
        .map(|e| e.id);
    assert_eq!(cause, last);
}

#[test]
fn while_false_ends_every_use_of_the_kind() {
    let mut game = world(GAME, 0);
    act(&mut game, "learn");
    act(&mut game, "bless");
    act(&mut game, "haste");
    assert_eq!(game.world().instances.len(), 3);
    act(&mut game, "faint");
    assert!(game.world().instances.is_empty());
    assert_eq!(ended(&game), [SustainEnd::While, SustainEnd::While]);
}

#[test]
fn a_limit_which_falls_ends_the_oldest() {
    let mut game = world(GAME, 0);
    act(&mut game, "learn");
    act(&mut game, "bless");
    act(&mut game, "haste");
    act(&mut game, "forget");
    assert_eq!(statuses(&game), pairs(&[("hasted", "hero")]));
    assert_eq!(ended(&game), [SustainEnd::Limit]);
}

#[test]
fn end_sustain_ends_a_kind_or_one_use() {
    let mut game = world(GAME, 0);
    act(&mut game, "learn");
    act(&mut game, "bless");
    act(&mut game, "haste");
    act(&mut game, "stop_first");
    assert_eq!(statuses(&game), pairs(&[("hasted", "hero")]));
    act(&mut game, "stop");
    assert!(game.world().instances.is_empty());
    assert_eq!(ended(&game), [SustainEnd::Effect, SustainEnd::Effect]);
}

#[test]
fn each_source_has_its_own_limit() {
    let mut game = world(GAME, 0);
    act(&mut game, "bless");
    act(&mut game, "ally_hastes");
    assert_eq!(game.world().instances.len(), 3);
    assert!(ended(&game).is_empty());
}

#[test]
fn refuse_turns_the_new_one_away() {
    let mut game = game_with("when_full  = \"end_oldest\"", "when_full  = \"refuse\"");
    act(&mut game, "bless");
    let outcome = act(&mut game, "haste");
    assert!(!matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(
        statuses(&game),
        pairs(&[("blessed", "hero"), ("blessed", "ally")])
    );
}

#[test]
fn a_limit_of_none_refuses_however_full_is_handled() {
    let mut game = game_with(
        "    default = 1\n  }\n  attribute \"UNCONSCIOUS\"",
        "    default = 0\n  }\n  attribute \"UNCONSCIOUS\"",
    );
    let haste = option(&game, "haste");
    assert_eq!(haste.unavailable.as_deref(), Some("Concentrating is full"));
    let outcome = act(&mut game, "haste");
    assert!(!matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert!(game.world().instances.is_empty());
}

#[test]
fn room_is_made_only_for_a_use_which_starts() {
    // Hasted again on the hero keeps the one there, so no new use is kept
    // up: nothing ends to make room, and nothing is refused.
    for when_full in ["\"end_oldest\"", "\"refuse\""] {
        let text = GAME
            .replace(
                "  label      = \"Hasted\"\n",
                "  label      = \"Hasted\"\n  repeat     = \"keep\"\n",
            )
            .replace(
                "when_full  = \"end_oldest\"",
                &format!("when_full  = {when_full}"),
            );
        let mut game = world(&text, 0);
        act(&mut game, "haste");
        let first = game.world().instances.clone();
        let outcome = act(&mut game, "haste");
        assert!(
            matches!(outcome, Outcome::Accepted { .. }),
            "{when_full}: {outcome:?}"
        );
        assert_eq!(game.world().instances, first, "{when_full}");
        assert!(ended(&game).is_empty(), "{when_full}");
    }
}

#[test]
fn choose_asks_which_to_end() {
    let mut game = game_with("when_full  = \"end_oldest\"", "when_full  = \"choose\"");
    act(&mut game, "bless");
    act(&mut game, "haste");
    let prompt = game.prompt().unwrap();
    let question = game.render(&prompt.question);
    assert_eq!(
        question,
        "Concentrating is full. End Blessed on Hero, Ally?"
    );
    game.answer(true, Answerer::Player).unwrap();
    assert_eq!(statuses(&game), pairs(&[("hasted", "hero")]));
    assert_eq!(ended(&game), [SustainEnd::Chosen]);

    // Saying no to every one leaves them, and the new one is refused.
    act(&mut game, "bless");
    assert!(game.prompt().is_some());
    let outcome = game.answer(false, Answerer::Player).unwrap();
    assert!(!matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(statuses(&game), pairs(&[("hasted", "hero")]));
}

#[test]
fn removing_the_source_ends_what_it_sustains() {
    let mut game = world(GAME, 0);
    act(&mut game, "ally_hastes");
    let ally = id(&game, "ally");
    act(&mut game, "bless");
    let outcome = game.edit(Edit::Remove { entity: ally }, None).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    // The ally's own Haste goes with it, and the hero's Bless stays on the
    // hero.
    assert_eq!(statuses(&game), pairs(&[("blessed", "hero")]));
}

#[test]
fn sustains_are_checked_when_loaded() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let wrong = GAME
        .replace(
            "    sustain = concentration\n  }\n}\naction \"haste\"",
            "    sustain = concentraton\n  }\n}\naction \"haste\"",
        )
        .replace(
            "    use = sustaining(self)[0]\n",
            "    use = sustaining(self)[0]\n    sustain = concentration\n",
        )
        .replace(
            "sustaining(self, sustain.concentration)",
            "sustaining(self, status.blessed)",
        )
        .replace("when_full  = \"end_oldest\"", "when_full  = \"later\"");
    let out = load(&wrong);
    assert!(out.contains("unknown sustain `concentraton`"), "{out}");
    assert!(
        out.contains("takes `sustain`, with `source` if it is not the one acting, or `use` alone"),
        "{out}"
    );
    assert!(
        out.contains("the second argument of `sustaining` must be a sustain"),
        "{out}"
    );
    assert!(out.contains("`when_full` must be"), "{out}");
}

fn option(game: &Game<MemoryStorage>, action: &str) -> charming_rpg_engine::ActionOption {
    game.actions()
        .into_iter()
        .find(|o| o.action == action)
        .unwrap()
}

#[test]
fn an_action_says_what_it_would_end_before_it_is_taken() {
    let mut game = world(GAME, 0);
    assert_eq!(option(&game, "haste").label, "Haste");
    act(&mut game, "bless");
    assert_eq!(option(&game, "haste").label, "Haste (ends Blessed)");
    // The ally's own limit is its own.
    assert_eq!(option(&game, "ally_hastes").label, "The ally hastes");

    let mut game = game_with("when_full  = \"end_oldest\"", "when_full  = \"refuse\"");
    act(&mut game, "bless");
    let haste = option(&game, "haste");
    assert_eq!(haste.label, "Haste");
    assert_eq!(haste.unavailable.as_deref(), Some("Concentrating is full"));
}

#[test]
fn the_engine_offers_the_source_a_way_to_stop_each_use() {
    let mut game = world(GAME, 0);
    act(&mut game, "learn");
    act(&mut game, "bless");
    act(&mut game, "haste");
    let stops: Vec<charming_rpg_engine::ActionOption> = game
        .actions()
        .into_iter()
        .filter(|o| o.action == "end_sustain")
        .collect();
    let labels: Vec<&str> = stops.iter().map(|o| o.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Stop Concentrating: Blessed (2 targets)",
            "Stop Concentrating: Hasted"
        ]
    );
    let outcome = game.submit("end_sustain", &stops[0].inputs).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(statuses(&game), pairs(&[("hasted", "hero")]));
    assert_eq!(ended(&game), [SustainEnd::Effect]);
    // The ally keeps up nothing, so is offered nothing to stop.
    let ally = id(&game, "ally");
    assert!(
        game.actions_for(ally)
            .iter()
            .all(|o| o.action != "end_sustain")
    );

    let out = match charming_rpg_dsl::load_sources(
        &[(
            "game.charmrpg",
            &GAME.replace("action \"stop\" {", "action \"end_sustain\" {"),
        )],
        true,
    ) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(
        out.contains("an action cannot be called `end_sustain`"),
        "{out}"
    );
}

/// What one act starts, with the same sustain from the same source, is one
/// use, though a rule for each target starts it: Bless by a rule for each
/// keeps both with a limit of 1, and ends together.
#[test]
fn what_one_act_starts_in_several_rules_is_one_use() {
    let mut game = world(GAME, 0);
    act(&mut game, "bless_by_rule");
    assert_eq!(
        statuses(&game),
        pairs(&[("blessed", "hero"), ("blessed", "ally")])
    );
    assert!(ended(&game).is_empty());
    let uses: std::collections::BTreeSet<u64> =
        game.world().instances.iter().map(|i| i.use_id).collect();
    assert_eq!(uses.len(), 1);
    act(&mut game, "count");
    assert_eq!(read(&game, "hero", "KEPT"), Value::whole(1));
    // Another act is another use, which makes room by ending the first
    act(&mut game, "bless_by_rule");
    assert_eq!(ended(&game), [SustainEnd::Full]);
    assert_eq!(
        statuses(&game),
        pairs(&[("blessed", "hero"), ("blessed", "ally")])
    );
}

/// Haste kept up only where the source's level is over 1, and lasting only
/// where it is 3 or more, and a wisp made the same way.
fn kept_by_level() -> Game<MemoryStorage> {
    let from = "    status  = hasted\n    target  = self\n    sustain = concentration\n  }\n}\n";
    let to = "    status  = hasted
    target  = self
    lasts   = self.LEVEL >= 3 ? 5 : null
    sustain = self.LEVEL > 1 ? concentration : null
  }
}
definition \"wisp\" {
  type = being
}
event \"round_passed\" {}
action \"conjure\" {
  label = \"Conjure\"
  actor = being
  effect \"create\" {
    definition = definition.wisp
    to         = self.location
    lasts      = self.LEVEL >= 3 ? 5 : null
    sustain    = self.LEVEL > 1 ? sustain.concentration : null
  }
}
";
    world(
        &GAME
            .replace(from, to)
            .replace("limit      = self.LEVEL", "limit      = 1")
            .replace(
                "system \"s\" {",
                "system \"s\" {\n  time {\n    unit  = \"round\"\n    event = round_passed\n  }",
            ),
        0,
    )
}

#[test]
fn a_sustain_with_a_condition_is_kept_up_only_where_it_holds() {
    // Not kept up: Bless goes on, and no label says it would end
    let mut game = kept_by_level();
    act(&mut game, "bless");
    assert_eq!(option(&game, "haste").label, "Haste");
    assert_eq!(option(&game, "conjure").label, "Conjure");
    act(&mut game, "haste");
    act(&mut game, "conjure");
    assert_eq!(ended(&game), []);
    let hasted = game.world().instances.last().unwrap();
    assert_eq!((hasted.status.as_str(), &hasted.sustain), ("hasted", &None));
    // `lasts` gave nothing, so each stays until it is ended
    assert_eq!(hasted.due, None);

    // Kept up: it makes room, as a sustain with no condition does
    let mut game = kept_by_level();
    act(&mut game, "bless");
    act(&mut game, "learn");
    assert_eq!(option(&game, "haste").label, "Haste (ends Blessed)");
    assert_eq!(option(&game, "conjure").label, "Conjure (ends Blessed)");
    act(&mut game, "haste");
    assert_eq!(ended(&game), [SustainEnd::Full]);
    act(&mut game, "conjure");
    assert_eq!(statuses(&game), []);
    assert_eq!(
        game.world().made[0].sustain.as_deref(),
        Some("concentration")
    );
}

#[test]
fn a_sustain_is_one_by_its_name_or_nothing() {
    let load = |sustain: &str| {
        let text = GAME.replace(
            "    target  = self\n    sustain = concentration",
            &format!("    target  = self\n    sustain = {sustain}"),
        );
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    assert_eq!(load("self.LEVEL > 1 ? concentration : null"), "");
    for (wrong, said) in [
        (
            "self.LEVEL > 1 ? concentration : concentration",
            "a `sustain` with a condition is one sustain, or nothing",
        ),
        (
            "self.LEVEL > 1 ? null : concentration",
            "a `sustain` with a condition is one sustain, or nothing",
        ),
        (
            "self.LEVEL > 1 ? concentraton : null",
            "unknown sustain `concentraton`",
        ),
        (
            "self.LEVEL ? concentration : null",
            "what `sustain` asks must be true or false",
        ),
    ] {
        let out = load(wrong);
        assert!(out.contains(said), "{wrong}: {out}");
    }
}
