//! Statuses: what MVP 14 added, in a small game system,
//! so each part is shown on its own (see Statuses in docs/dsl/statuses.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::EntryKind;
use charming_rpg_engine::world::Value;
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
  attribute "SPEED" {
    type    = number
    default = 6
  }
  attribute "LEVEL" {
    type    = number
    default = 2
  }
  attribute "LUCK" {
    type    = number
    default = 0
  }
  derived "BASE_DEFENCE" {
    value = base(self.DEFENCE)
  }
  derived "BASE_GUARD" {
    value = base(self.GUARD)
  }
  derived "GUARD" {
    value = self.DEFENCE + 1
  }
}

stacking "morale" {
  combine = "highest"
}
stacking "dodge" {
  combine = "sum"
}
stacking "circumstance" {
  combine = "sum"
  cap     = self.LEVEL
}
stacking "luck" {
  combine = "first"
}

status "blessed" {
  applies_to = being
  label      = "Blessed"
  bonus {
    stacking = morale
    DEFENCE  = 1
  }
}
status "heroism" {
  applies_to = being
  label      = "Heroism"
  bonus {
    stacking = morale
    DEFENCE  = 2
  }
}
status "cursed" {
  applies_to = being
  label      = "Cursed"
  bonus {
    stacking = morale
    DEFENCE  = -1
  }
}
status "shield" {
  applies_to = being
  label      = "Shield"
  bonus {
    DEFENCE = 2
  }
}
status "dodging" {
  applies_to = being
  label      = "Dodging"
  bonus {
    stacking = dodge
    DEFENCE  = 1
  }
}
status "parrying" {
  applies_to = being
  label      = "Parrying"
  bonus {
    stacking = dodge
    DEFENCE  = 1
  }
}
status "cover" {
  applies_to = being
  label      = "Cover"
  bonus {
    stacking = circumstance
    DEFENCE  = 2
  }
}
status "hiding" {
  applies_to = being
  label      = "Hiding"
  bonus {
    stacking = circumstance
    DEFENCE  = 2
  }
}
status "charm" {
  applies_to = being
  label      = "Charm"
  bonus {
    stacking = luck
    LUCK     = 3
  }
}
status "clover" {
  applies_to = being
  label      = "Clover"
  bonus {
    stacking = luck
    LUCK     = 1
  }
}
status "hasted" {
  applies_to = being
  label      = "Hasted"
  bonus {
    SPEED = 10
  }
}
status "grappled" {
  applies_to = being
  label      = "Grappled"
  final {
    SPEED = min(under.SPEED, 0)
  }
}
status "keen" {
  applies_to = being
  label      = "Keen"
  bonus {
    LEVEL = self.LUCK
  }
}
status "growing" {
  applies_to = being
  label      = "Growing"
  bonus {
    live  = true
    SPEED = self.LEVEL
  }
}

action "train" {
  label = "Train"
  actor = being
  effect "change" {
    attribute = self.LEVEL
    by        = 3
  }
}
action "practise" {
  label = "Practise"
  actor = being
  effect "change" {
    attribute = self.DEFENCE
    by        = 1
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
"#;

const STATUSES: &[&str] = &[
    "blessed", "heroism", "cursed", "shield", "dodging", "parrying", "cover", "hiding", "charm",
    "clover", "hasted", "grappled", "keen", "growing",
];

/// The game, with an action to start each status on oneself.
fn game() -> Game<MemoryStorage> {
    world(&with_wearing(GAME), 0)
}

fn with_wearing(text: &str) -> String {
    let mut text = text.to_string();
    for s in STATUSES {
        text.push_str(&format!(
            "action \"wear_{s}\" {{\n  label = \"Wear {s}\"\n  actor = being\n  effect \"status\" {{\n    status = {s}\n    target = self\n  }}\n}}\n"
        ));
    }
    text
}

fn wear(game: &mut Game<MemoryStorage>, what: &str) {
    let outcome = act(game, &format!("wear_{what}"));
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
}

fn read(game: &Game<MemoryStorage>, attr: &str) -> Value {
    game.attribute(id(game, "hero"), attr).unwrap()
}

#[test]
fn numbers_add_unless_a_stacking_says_otherwise() {
    // The example in Stacking in docs/dsl/statuses.md: with DEFENCE 12, the best morale
    // bonus and the worst morale penalty count, Shield always adds, and the
    // two dodge bonuses add up.
    let mut game = game();
    for what in [
        "blessed", "heroism", "cursed", "shield", "dodging", "parrying",
    ] {
        wear(&mut game, what);
    }
    assert_eq!(read(&game, "DEFENCE"), Value::whole(17));
    // A derived attribute reads the number with its bonuses.
    assert_eq!(read(&game, "GUARD"), Value::whole(18));
    // What is stored is what is underneath.
    let hero = id(&game, "hero");
    assert_eq!(
        game.world().entity(hero).unwrap().stored["DEFENCE"],
        Value::whole(12)
    );
}

#[test]
fn base_reads_beneath_every_status() {
    // `base` gives what is stored or derived, as `underlying` does, so a
    // derived attribute is worked out from what is beneath too.
    let mut game = game();
    wear(&mut game, "shield");
    wear(&mut game, "hasted");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(14));
    assert_eq!(read(&game, "BASE_DEFENCE"), Value::whole(12));
    assert_eq!(read(&game, "BASE_GUARD"), Value::whole(13));
}

#[test]
fn a_live_bonus_may_read_its_own_number_through_base() {
    // `base` reads beneath every bonus, so it cannot read itself.
    let text = GAME.replace(
        "  bonus {\n    live  = true\n    SPEED = self.LEVEL\n  }",
        "  bonus {\n    live  = true\n    SPEED = base(self.SPEED) + self.LEVEL\n  }",
    );
    assert_ne!(text, GAME, "test setup");
    let mut game = world(&with_wearing(&text), 0);
    wear(&mut game, "growing");
    wear(&mut game, "hasted");
    // 6, and growing adds 6 beneath and LEVEL 2, and hasted 10.
    assert_eq!(read(&game, "SPEED"), Value::whole(24));
}

#[test]
fn a_change_lands_underneath_and_the_bonus_stays_on_top() {
    let mut game = game();
    wear(&mut game, "shield");
    act(&mut game, "practise");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(15));
    let hero = id(&game, "hero");
    assert_eq!(
        game.world().entity(hero).unwrap().stored["DEFENCE"],
        Value::whole(13)
    );
}

#[test]
fn a_cap_keeps_a_sum_within_it() {
    let mut game = game();
    wear(&mut game, "cover");
    wear(&mut game, "hiding");
    // LEVEL 2 caps the circumstance bonuses at 2.
    assert_eq!(read(&game, "DEFENCE"), Value::whole(14));
    act(&mut game, "train");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(16));
}

#[test]
fn first_counts_only_the_first() {
    let mut game = game();
    wear(&mut game, "clover");
    wear(&mut game, "charm");
    assert_eq!(read(&game, "LUCK"), Value::whole(1));
}

#[test]
fn final_comes_after_every_bonus() {
    let mut game = game();
    wear(&mut game, "hasted");
    assert_eq!(read(&game, "SPEED"), Value::whole(16));
    wear(&mut game, "grappled");
    assert_eq!(read(&game, "SPEED"), Value::whole(0));
}

#[test]
fn a_bonus_is_worked_out_as_it_starts_unless_it_is_live() {
    let mut game = game();
    wear(&mut game, "charm");
    wear(&mut game, "keen");
    // keen added LUCK, 3, as it started.
    assert_eq!(read(&game, "LEVEL"), Value::whole(5));
    wear(&mut game, "growing");
    // growing adds LEVEL as it is read.
    assert_eq!(read(&game, "SPEED"), Value::whole(11));
    act(&mut game, "train");
    assert_eq!(read(&game, "LEVEL"), Value::whole(8));
    assert_eq!(read(&game, "SPEED"), Value::whole(14));
}

#[test]
fn the_checker_holds_bonuses_to_numbers_and_stackings_to_their_names() {
    let errors = |from: &str, to: &str| {
        assert!(GAME.contains(from), "test setup: {from:?}");
        let text = with_wearing(&GAME.replace(from, to));
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let out = errors(
        "    stacking = dodge\n    DEFENCE  = 1\n  }\n}\nstatus \"parrying\"",
        "    stacking = dodg\n    DEFENCE  = 1\n  }\n}\nstatus \"parrying\"",
    );
    assert!(out.contains("unknown stacking `dodg`"), "{out}");
    let out = errors(
        "  bonus {\n    DEFENCE = 2\n  }",
        "  bonus {\n    DEFENSE = 2\n  }",
    );
    assert!(out.contains("unknown attribute `DEFENSE`"), "{out}");
    // A live bonus reading its own number on its source may read itself, as
    // the source can be the target.
    let out = errors(
        "  bonus {\n    live  = true\n    SPEED = self.LEVEL\n  }",
        "  bonus {\n    live  = true\n    SPEED = source.SPEED\n  }",
    );
    assert!(
        out.contains("this `live` bonus to `SPEED` could read itself"),
        "{out}"
    );
    // `under` in `final` holds only the number it sets.
    let out = errors("SPEED = min(under.SPEED, 0)", "SPEED = min(under.LEVEL, 0)");
    assert!(out.contains("LEVEL"), "{out}");
    let out = errors("  combine = \"first\"", "  combine = \"most\"");
    assert!(out.contains("needs `combine`"), "{out}");
    // A live bonus to SPEED reading GUARD, which reads DEFENCE, is no cycle,
    // and one reading SPEED through a derived attribute is.
    let out = errors(
        "  bonus {\n    live  = true\n    SPEED = self.LEVEL\n  }",
        "  bonus {\n    live  = true\n    SPEED = self.GUARD\n  }",
    );
    assert_eq!(out, "");
    let out = errors("    value = self.DEFENCE + 1", "    value = self.SPEED + 1");
    assert_eq!(out, "", "a derived attribute alone is no cycle");
    let text = GAME
        .replace("    value = self.DEFENCE + 1", "    value = self.SPEED + 1")
        .replace(
            "  bonus {\n    live  = true\n    SPEED = self.LEVEL\n  }",
            "  bonus {\n    live  = true\n    SPEED = self.GUARD\n  }",
        );
    let out = match charming_rpg_dsl::load_sources(&[("game.charmrpg", &with_wearing(&text))], true)
    {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(
        out.contains("this `live` bonus to `SPEED` could read itself"),
        "{out}"
    );
}

#[test]
fn the_checker_holds_an_instance_to_what_it_has() {
    let errors = |value: &str| {
        let text = with_wearing(&GAME.replace(
            "    value = self.DEFENCE + 1",
            &format!(
                "    value = self.DEFENCE + 1\n  }}\n  derived \"PEEK\" {{\n    value = {value}"
            ),
        ));
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    // A fifth edition game's Escape the grapple read `s.status` before an instance had one,
    // and loaded, halting the first time anyone escaped.
    let out = errors("[for s in statuses(self) : s.statue]");
    assert!(out.contains("a status has no `statue`"), "{out}");
    assert!(out.contains("did you mean `status`?"), "{out}");
    for fine in [
        "[for s in statuses(self) : s.source if s.status == status.grappled]",
        "length([for s in statuses(self) : s.left if s.condition])",
        "[for s in statuses(self) : s.target.LEVEL + s.stacks]",
    ] {
        assert_eq!(errors(fine), "", "{fine}");
    }
    // A status's own instance has only what that status stores.
    let text = with_wearing(&GAME.replace(
        "  label      = \"Grappled\"\n",
        "  label      = \"Grappled\"\n  until      = instance.SPEED > 0\n",
    ));
    let out = match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(out.contains("a `grappled` status has no `SPEED`"), "{out}");
}

#[test]
fn roll_modifiers_combine_by_their_stacking() {
    // `stacking` replaces `group` on a roll modifier (see A status's own roll modifiers and charges in
    // DSL.md). The total less the dice is what counted.
    let rolls = r#"
roll_tag "swing" {}
roll_modifier "a_little" {
  applies_to = being
  rolls      = [swing]
  stacking   = morale
  add        = 2
}
roll_modifier "a_lot" {
  applies_to = being
  rolls      = [swing]
  stacking   = morale
  add        = 5
}
roll_modifier "lucky" {
  applies_to = being
  rolls      = [swing]
  stacking   = luck
  add        = 10
}
roll_modifier "luckier" {
  applies_to = being
  rolls      = [swing]
  stacking   = luck
  add        = 20
}
action "swing" {
  label = "Swing"
  actor = being
  roll "r" {
    dice = "1d2"
    tags = [swing]
  }
  effect "set" {
    attribute = self.LUCK
    value     = roll.r.total - roll.r.natural
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{rolls}")), 0);
    act(&mut game, "swing");
    // The highest morale bonus, 5, and the first luck bonus, 10.
    assert_eq!(read(&game, "LUCK"), Value::whole(15));
}

/// Two beings, so a status can come from one and be on both.
const PAIR: &str = r#"
status "marked" {
  applies_to = being
  label      = "Marked"
}
entity "ally" {
  type     = being
  name     = "Ally"
  location = home
}
action "mark_both" {
  label = "Mark both"
  actor = being
  effect "status" {
    status  = marked
    targets = [self, entity.ally]
  }
}
action "mark_for_ally" {
  label = "Mark for the ally"
  actor = being
  effect "status" {
    status = marked
    target = self
    source = entity.ally
  }
}
action "note" {
  label = "Note"
  actor = being
  effect "set" {
    values {
      LUCK  = length(statuses(self))
      SPEED = has_status(self, status.marked, self) ? 1 : 0
      LEVEL = has_status(self, status.marked, entity.ally) ? 1 : 0
    }
  }
}
"#;

#[test]
fn a_status_on_several_targets_is_one_use_from_one_source() {
    let mut game = world(&with_wearing(&format!("{GAME}{PAIR}")), 0);
    let (hero, ally) = (id(&game, "hero"), id(&game, "ally"));
    act(&mut game, "mark_both");
    let instances = &game.world().instances;
    assert_eq!(instances.len(), 2);
    assert_eq!(
        instances.iter().map(|i| i.target).collect::<Vec<_>>(),
        [hero, ally]
    );
    // The one taking the action is the source if it does not say.
    assert!(instances.iter().all(|i| i.source == Some(hero)));
    assert_eq!(instances[0].use_id, instances[1].use_id);
    act(&mut game, "note");
    assert_eq!(read(&game, "LUCK"), Value::whole(1));
    assert_eq!(read(&game, "SPEED"), Value::whole(1));
    assert_eq!(read(&game, "LEVEL"), Value::whole(0));
    // An instance says what it is on and where it came from.
    let instance = game.world().instances[1].id;
    assert_eq!(
        game.attribute(instance, "target").unwrap(),
        Value::Entity(ally)
    );
    assert_eq!(
        game.attribute(instance, "source").unwrap(),
        Value::Entity(hero)
    );
}

/// The uses which have ended, by id, each with the entry which ended it.
fn uses_ended(game: &Game<MemoryStorage>) -> Vec<(u64, Option<u64>)> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::UseEnded { use_id, .. } => Some((*use_id, e.cause)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_use_ends_when_its_last_instance_does_and_the_timeline_says_so() {
    let extra = r#"
action "unmark" {
  label = "Unmark"
  actor = being
  effect "end_status" {
    status = marked
    target = self
  }
}
action "unmark_ally" {
  label = "Unmark the ally"
  actor = being
  effect "end_status" {
    status = marked
    target = entity.ally
  }
}
action "mark_twice" {
  label = "Mark twice"
  actor = being
  effect "status" {
    status  = marked
    targets = [self, self]
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{PAIR}{extra}")), 0);
    let hero = id(&game, "hero");
    act(&mut game, "mark_both");
    let first = game.world().instances[0].use_id;
    // One target's instance ending leaves the use going.
    act(&mut game, "unmark");
    assert_eq!(uses_ended(&game), []);
    act(&mut game, "unmark_ally");
    let ended = uses_ended(&game);
    assert_eq!(ended.len(), 1);
    assert_eq!(ended[0].0, first);
    // It is caused by its last instance's end, and says where it came from.
    let timeline = game.timeline().unwrap();
    let cause = timeline.iter().find(|e| Some(e.id) == ended[0].1);
    assert!(
        matches!(cause.map(|e| &e.kind), Some(EntryKind::StatusEnded { .. })),
        "{cause:?}"
    );
    let timeline = game.timeline().unwrap();
    let entry = timeline.last().unwrap();
    assert!(
        matches!(&entry.kind, EntryKind::UseEnded { status, source, sustain: None, .. }
            if status == "marked" && *source == Some(hero)),
        "{entry:?}"
    );
    assert_eq!(entry.kind.name(), "use ended");
    // Restarting on every target ends the old use.
    act(&mut game, "mark_both");
    let second = game.world().instances[0].use_id;
    act(&mut game, "mark_both");
    assert_eq!(uses_ended(&game).last().map(|u| u.0), Some(second));
    // A target named twice restarts its own use's instance, which has not
    // ended, as the next one is part of it.
    act(&mut game, "unmark");
    act(&mut game, "unmark_ally");
    let before = uses_ended(&game).len();
    act(&mut game, "mark_twice");
    let third = game.world().instances[0].use_id;
    assert_eq!(game.world().instances.len(), 1);
    assert_eq!(uses_ended(&game).len(), before);
    act(&mut game, "unmark");
    assert_eq!(uses_ended(&game).last().map(|u| u.0), Some(third));
}

#[test]
fn a_status_can_say_where_it_came_from() {
    let mut game = world(&with_wearing(&format!("{GAME}{PAIR}")), 0);
    act(&mut game, "mark_for_ally");
    act(&mut game, "note");
    assert_eq!(read(&game, "SPEED"), Value::whole(0));
    assert_eq!(read(&game, "LEVEL"), Value::whole(1));
}

/// Statuses which land again, in a game with Game Time.
const REPEATS: &str = r#"
system "s" {
  name    = "S"
  version = "1"
  time {
    unit  = "round"
    event = round_passes
  }
}
event "round_passes" {}
entity_type "place" {}
entity_type "being" {
  attribute "SPEED" {
    type    = number
    default = 10
  }
}
status "immune" {
  applies_to = being
  label      = "Immune"
  repeat     = "keep"
}
status "warded" {
  applies_to = being
  label      = "Warded"
  repeat     = "longest"
}
status "slowed" {
  applies_to = being
  label      = "Slowed"
  repeat     = "stack"
  max        = 3
  bonus {
    SPEED = -2 * instance.stacks
  }
}
status "poisoned" {
  applies_to = being
  label      = "Poisoned"
  repeat     = "separate"
  max        = 2
}
status "hexed" {
  applies_to = being
  label      = "Hexed"
  repeat     = "separate"
  max        = 5
  per_source = 1
}
action "immune" {
  label = "Immune"
  actor = being
  effect "status" {
    status = immune
    target = self
    lasts  = 2
  }
}
action "ward_long" {
  label = "Ward long"
  actor = being
  effect "status" {
    status = warded
    target = self
    lasts  = 5
  }
}
action "ward_short" {
  label = "Ward short"
  actor = being
  effect "status" {
    status = warded
    target = self
    lasts  = 1
  }
}
action "slow" {
  label = "Slow"
  actor = being
  effect "status" {
    status = slowed
    target = self
  }
}
action "recover" {
  label = "Recover"
  actor = being
  effect "end_status" {
    status = slowed
    target = self
    stacks = 2
  }
}
action "poison" {
  label = "Poison"
  actor = being
  effect "status" {
    status = poisoned
    target = self
  }
}
action "hex" {
  label = "Hex"
  actor = being
  effect "status" {
    status = hexed
    target = self
  }
}
action "hex_from_bo" {
  label = "Hex from Bo"
  actor = being
  effect "status" {
    status = hexed
    target = self
    source = entity.bo
  }
}
scenario "sc" {
  name   = "Sc"
  system = s
  player = al
}
entity "home" {
  type = place
}
entity "al" {
  type     = being
  location = home
}
entity "bo" {
  type     = being
  location = home
}
"#;

fn on(game: &Game<MemoryStorage>, status: &str) -> Vec<charming_rpg_engine::world::Instance> {
    game.world()
        .instances
        .iter()
        .filter(|i| i.status == status)
        .cloned()
        .collect()
}

#[test]
fn keep_leaves_the_first_alone() {
    let mut game = world(REPEATS, 0);
    act(&mut game, "immune");
    let first = on(&game, "immune");
    act(&mut game, "immune");
    assert_eq!(on(&game, "immune"), first);
}

#[test]
fn longest_keeps_one_with_the_later_end() {
    let mut game = world(REPEATS, 0);
    act(&mut game, "ward_long");
    let first = on(&game, "warded");
    act(&mut game, "ward_short");
    let now = on(&game, "warded");
    assert_eq!(now.len(), 1);
    assert_eq!(now[0].id, first[0].id);
    assert_eq!(now[0].due, first[0].due);
    assert!(longer(&game).is_empty());
}

fn longer(game: &Game<MemoryStorage>) -> Vec<(Option<u64>, Option<u64>)> {
    game.timeline()
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntryKind::StatusLonger { before, due, .. } => Some((*before, *due)),
            _ => None,
        })
        .collect()
}

#[test]
fn longest_says_on_the_timeline_when_it_lasts_longer() {
    let mut game = world(REPEATS, 0);
    act(&mut game, "ward_short");
    let short = on(&game, "warded")[0].due;
    act(&mut game, "ward_long");
    let long = on(&game, "warded")[0].due;
    assert!(long > short);
    assert_eq!(longer(&game), [(short, long)]);
}

#[test]
fn stack_at_max_records_no_change() {
    let mut game = world(REPEATS, 0);
    for _ in 0..3 {
        act(&mut game, "slow");
    }
    let before = game.timeline().unwrap().len();
    act(&mut game, "slow");
    let timeline = game.timeline().unwrap();
    let changed = timeline[before..]
        .iter()
        .filter(|e| matches!(e.kind, EntryKind::AttributeChanged { .. }));
    assert_eq!(changed.count(), 0);
}

#[test]
fn stack_adds_up_to_max_and_bonuses_follow() {
    let mut game = world(REPEATS, 0);
    let al = id(&game, "al");
    for _ in 0..4 {
        act(&mut game, "slow");
    }
    assert_eq!(on(&game, "slowed").len(), 1);
    let instance = on(&game, "slowed")[0].id;
    assert_eq!(game.attribute(instance, "stacks").unwrap(), Value::whole(3));
    assert_eq!(game.attribute(al, "SPEED").unwrap(), Value::whole(4));
    act(&mut game, "recover");
    assert_eq!(game.attribute(instance, "stacks").unwrap(), Value::whole(1));
    assert_eq!(game.attribute(al, "SPEED").unwrap(), Value::whole(8));
    // It ends at none.
    act(&mut game, "recover");
    assert!(on(&game, "slowed").is_empty());
}

#[test]
fn separate_makes_one_each_time_up_to_max() {
    let mut game = world(REPEATS, 0);
    for _ in 0..3 {
        act(&mut game, "poison");
    }
    let now = on(&game, "poisoned");
    assert_eq!(now.len(), 2);
    // The oldest went.
    assert!(now[0].id < now[1].id);
    let timeline = game.timeline().unwrap();
    let ended = timeline.iter().filter(|e| {
        matches!(&e.kind, charming_rpg_engine::timeline::EntryKind::StatusEnded { status, .. } if status == "poisoned")
    });
    assert_eq!(ended.count(), 1);
}

#[test]
fn per_source_lets_each_source_have_its_own() {
    let mut game = world(REPEATS, 0);
    act(&mut game, "hex");
    act(&mut game, "hex_from_bo");
    act(&mut game, "hex");
    let now = on(&game, "hexed");
    assert_eq!(now.len(), 2);
    let al = id(&game, "al");
    let bo = id(&game, "bo");
    let mut sources: Vec<_> = now.iter().map(|i| i.source).collect();
    sources.sort();
    assert_eq!(sources, [Some(al), Some(bo)]);
}

#[test]
fn separate_needs_max() {
    let text = REPEATS.replace(
        "  repeat     = \"separate\"\n  max        = 2\n",
        "  repeat     = \"separate\"\n",
    );
    let out = match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(
        out.contains("has `repeat = \"separate\"`, so it needs `max`"),
        "{out}"
    );
}

/// A status with its own roll modifier, for rolls against its target by
/// whoever gave it, used once.
const VEX: &str = r#"
roll_tag "swing" {}
status "vexed" {
  applies_to = being
  label      = "Vexed"
  charges    = 1

  roll_modifier {
    holder   = "rolled_against"
    rolls    = [swing]
    rolls_by = source
    add      = 5
  }
}
entity "ally" {
  type     = being
  name     = "Ally"
  location = home
}
action "vex" {
  label = "Vex"
  actor = being
  effect "status" {
    status = vexed
    target = entity.ally
  }
}
action "swing" {
  label = "Swing"
  actor = being
  roll "r" {
    dice    = "1d2"
    tags    = [swing]
    against = entity.ally
  }
  effect "set" {
    attribute = self.LUCK
    value     = roll.r.total - roll.r.natural
  }
}
action "ally_swings" {
  label = "Ally swings"
  actor = being
  roll "r" {
    dice    = "1d2"
    tags    = [swing]
    against = entity.ally
  }
  effect "set" {
    attribute = self.LUCK
    value     = roll.r.total - roll.r.natural
  }
}
"#;

#[test]
fn a_status_modifier_is_checked_as_any_roll_modifier_is() {
    let errors = |from: &str, to: &str| {
        assert!(VEX.contains(from), "test setup: {from:?}");
        let text = with_wearing(&format!("{GAME}{}", VEX.replace(from, to)));
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true) {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        }
    };
    let out = errors("    add      = 5", "    add      = 5 + self.NOTHING");
    assert!(out.contains("NOTHING"), "{out}");
    let out = errors(
        "    add      = 5",
        "    add      = \"1d4\"\n    stacking = morale",
    );
    assert!(
        out.contains("a roll modifier of status `vexed` adds dice"),
        "{out}"
    );
}

#[test]
fn a_bonus_follows_charges_as_they_are_spent() {
    // A bonus reading what its instance holds is worked out again when that
    // changes, as for stacks (see Bonuses and final values in docs/dsl/statuses.md).
    let steady = r#"
roll_tag "brace" {}
status "steady" {
  applies_to = being
  label      = "Steady"
  charges    = 3
  bonus {
    DEFENCE = instance.charges
  }
  roll_modifier {
    rolls = [brace]
    add   = 1
  }
}
action "steady" {
  label = "Steady"
  actor = being
  effect "status" {
    status = steady
    target = self
  }
}
action "brace" {
  label = "Brace"
  actor = being
  roll "r" {
    dice = "1d2"
    tags = [brace]
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{steady}")), 0);
    act(&mut game, "steady");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(15));
    act(&mut game, "brace");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(14));
    act(&mut game, "brace");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(13));
}

#[test]
fn what_a_status_counts_for_itself_is_not_its_targets() {
    // A wand has charges of its own; a status with charges on it counts
    // its own beside them, and reading or setting the wand's is the wand's.
    let text = GAME.replace(
        "entity_type \"being\" {\n",
        "entity_type \"being\" {\n  attribute \"charges\" {\n    type    = number\n    default = 7\n  }\n  attribute \"stacks\" {\n    type    = number\n    default = 5\n  }\n",
    );
    assert_ne!(text, GAME, "test setup");
    let more = r#"
status "charged" {
  applies_to = being
  label      = "Charged"
  charges    = 2
  repeat     = "stack"
}
action "charge" {
  label = "Charge"
  actor = being
  effect "status" {
    status = charged
    target = self
  }
}
action "spend" {
  label = "Spend"
  actor = being
  effect "set" {
    attribute = self.charges
    value     = self.charges - 1
  }
}
"#;
    let mut game = world(&format!("{text}{more}"), 0);
    act(&mut game, "charge");
    let instance = on(&game, "charged")[0].id;
    assert_eq!(read(&game, "charges"), Value::whole(7));
    assert_eq!(read(&game, "stacks"), Value::whole(5));
    act(&mut game, "spend");
    assert_eq!(read(&game, "charges"), Value::whole(6));
    assert_eq!(
        game.attribute(instance, "charges").unwrap(),
        Value::whole(2),
        "the status's own are untouched"
    );
}

#[test]
fn a_status_value_which_fails_shows_an_error_not_what_is_beneath() {
    let muddled = r#"
status "muddled" {
  applies_to = being
  label      = "Muddled"
  values {
    SPEED = 1 / under.LUCK
  }
}
action "muddle" {
  label = "Muddle"
  actor = being
  effect "status" {
    status = muddled
    target = self
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{muddled}")), 0);
    let hero = id(&game, "hero");
    let outcome = act(&mut game, "muddle");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let rows = game.attribute_rows_for(hero, charming_rpg_engine::Viewer::player(Some(hero)));
    let speed = rows.iter().find(|r| r.attribute == "SPEED").unwrap();
    assert_eq!(speed.value, "ERROR", "{speed:?}");
}

#[test]
fn a_value_of_instance_which_fails_says_why_and_one_unread_does_no_harm() {
    let muddled = r#"
status "muddled" {
  applies_to = being
  label      = "Muddled"
  values {
    SPEED = 1 / under.LUCK
  }
  on_start {
    effect "set" {
      attribute = self.LEVEL
      value     = READ
    }
  }
}
action "muddle" {
  label = "Muddle"
  actor = being
  effect "status" {
    status = muddled
    target = self
  }
}
"#;
    let start = |read: &str| {
        let text = format!("{GAME}{}", muddled.replace("READ", read));
        let mut game = world(&with_wearing(&text), 0);
        let outcome = act(&mut game, "muddle");
        (game, outcome)
    };
    // What it reads, and cannot be worked out, says why.
    let (_, outcome) = start("instance.SPEED");
    let Outcome::Halted { reason } = outcome else {
        panic!("{outcome:?}");
    };
    assert!(reason.contains("divides by 0"), "{reason}");
    assert!(reason.contains("game.charmrpg:"), "{reason}");
    // What it does not read is not worked out for it.
    let (game, outcome) = start("instance.LUCK + 3");
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    assert_eq!(read(&game, "LEVEL"), Value::whole(3));
}

#[test]
fn charges_read_null_on_a_status_without_them() {
    let text = GAME.replace(
        "status \"blessed\" {\n  applies_to = being\n",
        "status \"blessed\" {\n  applies_to = being\n  until      = instance.charges != null\n",
    );
    assert_ne!(text, GAME, "test setup");
    let mut game = world(&with_wearing(&text), 0);
    wear(&mut game, "blessed");
    act(&mut game, "practise");
    assert_eq!(on(&game, "blessed").len(), 1);
}

#[test]
fn a_status_modifier_counts_for_its_source_and_uses_a_charge() {
    let mut game = world(&with_wearing(&format!("{GAME}{VEX}")), 0);
    act(&mut game, "vex");
    let instance = on(&game, "vexed")[0].id;
    assert_eq!(
        game.attribute(instance, "charges").unwrap(),
        Value::whole(1)
    );
    act(&mut game, "swing");
    assert_eq!(read(&game, "LUCK"), Value::whole(5));
    // Its one charge is used, so it has ended.
    assert!(on(&game, "vexed").is_empty());
    let used = game.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, charming_rpg_engine::timeline::EntryKind::StatusEnded { how, .. }
            if *how == charming_rpg_engine::timeline::StatusEnd::Used)
    });
    assert!(used);
    assert!(
        game.event_log()
            .iter()
            .any(|l| l == "Vexed ends on Ally: its charges are used up."),
        "{:?}",
        game.event_log()
    );
    act(&mut game, "swing");
    assert_eq!(read(&game, "LUCK"), Value::whole(0));
}

#[test]
fn a_status_modifier_from_one_source_does_not_count_for_another() {
    let vex_for_ally = "action \"vex_for_ally\" {\n  label = \"Vex for ally\"\n  actor = being\n  effect \"status\" {\n    status = vexed\n    target = entity.ally\n    source = entity.ally\n  }\n}\n";
    let mut game = world(&with_wearing(&format!("{GAME}{VEX}{vex_for_ally}")), 0);
    act(&mut game, "vex_for_ally");
    act(&mut game, "swing");
    // The hero's roll is not the ally's, so it gains nothing and spends nothing.
    assert_eq!(read(&game, "LUCK"), Value::whole(0));
    assert_eq!(on(&game, "vexed").len(), 1);
}

#[test]
fn until_ends_a_status_when_it_comes_true_with_no_game_time() {
    // `until` is checked where a `becomes` is, at the end of each Pass, so
    // it works in a game with no Game Time (see How one ends in docs/dsl/statuses.md).
    let extra = r#"
status "nervous" {
  applies_to  = being
  label       = "Nervous"
  description = "Until lucky"
  until       = self.LUCK > 0
  bonus {
    DEFENCE = -1
  }
}
action "fret" {
  label = "Fret"
  actor = being
  effect "status" {
    status = nervous
    target = self
  }
}
action "find_clover" {
  label = "Find clover"
  actor = being
  effect "set" {
    attribute = self.LUCK
    value     = 1
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{extra}")), 0);
    act(&mut game, "fret");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(11));
    act(&mut game, "find_clover");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(12));
    let until = game.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, charming_rpg_engine::timeline::EntryKind::StatusEnded { how, .. }
            if *how == charming_rpg_engine::timeline::StatusEnd::Until)
    });
    assert!(until);
}

#[test]
fn a_gms_edit_ends_a_status_whose_until_it_makes_true_at_once() {
    // Not at the next Pass: the edit itself ends it, with the edit as its cause
    // (see How one ends in docs/dsl/statuses.md)
    let extra = r#"
status "nervous" {
  applies_to  = being
  label       = "Nervous"
  description = "Until lucky"
  until       = self.LUCK > 0
  bonus {
    DEFENCE = -1
  }
}
action "fret" {
  label = "Fret"
  actor = being
  effect "status" {
    status = nervous
    target = self
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{extra}")), 0);
    act(&mut game, "fret");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(11));
    let set = charming_rpg_engine::world::Edit::Set {
        entity: id(&game, "hero"),
        attribute: "LUCK".into(),
        value: Value::whole(1),
    };
    game.edit(set, None).unwrap();
    assert_eq!(read(&game, "DEFENCE"), Value::whole(12));
    use charming_rpg_engine::timeline::{EntryKind, StatusEnd};
    let entries = game.timeline().unwrap();
    let ended = entries
        .iter()
        .find(|e| matches!(&e.kind, EntryKind::StatusEnded { how, .. } if *how == StatusEnd::Until))
        .expect("the status ended");
    // Its cause leads back to the GM's edit
    let mut at = ended.cause;
    let mut by_edit = false;
    while let Some(id) = at {
        let e = entries.iter().find(|e| e.id == id).unwrap();
        by_edit |= matches!(e.kind, EntryKind::Edited { .. });
        at = e.cause;
    }
    assert!(by_edit, "the edit is the status's end's cause");
}

#[test]
fn ends_on_an_event_sent_to_its_target() {
    let extra = r#"
event "woken" {}
status "asleep" {
  applies_to = being
  label      = "Asleep"
  ends_on {
    event = woken
    of    = target
  }
  bonus {
    DEFENCE = -2
  }
}
action "sleep" {
  label = "Sleep"
  actor = being
  effect "status" {
    status = asleep
    target = self
  }
}
action "wake" {
  label = "Wake"
  actor = being
  effect "emit" {
    event  = woken
    target = self
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{extra}")), 0);
    act(&mut game, "sleep");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(10));
    act(&mut game, "wake");
    assert_eq!(read(&game, "DEFENCE"), Value::whole(12));
}

#[test]
fn ends_on_a_turn_needs_turns() {
    let extra = r#"
status "braced" {
  applies_to = being
  label      = "Braced"
  ends_on {
    turn_end = source
  }
}
"#;
    let out =
        match charming_rpg_dsl::load_sources(&[("game.charmrpg", &format!("{GAME}{extra}"))], true)
        {
            Ok(_) => String::new(),
            Err(f) => f.render(),
        };
    assert!(out.contains("has no turns, so this never ends it"), "{out}");
}

/// A status with rules of its own: one hearing its target's events, and
/// one its source's (see Rules of a status in docs/dsl/statuses.md).
const WATCHED: &str = r#"
event "shout" {}
status "watched" {
  applies_to = being
  label      = "Watched"
  repeat     = "stack"
  max        = 3

  rule "flinch" {
    on = shout
    effect "change" {
      values {
        DEFENCE = -instance.stacks
      }
    }
  }

  rule "noticed" {
    on = shout
    of = source
    effect "change" {
      values {
        SPEED = 1
      }
    }
  }
}
entity "ally" {
  type     = being
  name     = "Ally"
  location = home
}
action "watch_ally" {
  label = "Watch the ally"
  actor = being
  effect "status" {
    status = watched
    target = entity.ally
  }
}
action "shout" {
  label = "Shout"
  actor = being
  effect "emit" {
    event  = shout
    target = self
  }
}
action "ally_shouts" {
  label = "The ally shouts"
  actor = being
  effect "emit" {
    event  = shout
    target = entity.ally
  }
}
"#;

#[test]
fn a_status_rule_runs_for_each_instance_with_its_target_as_self() {
    let mut game = world(&with_wearing(&format!("{GAME}{WATCHED}")), 0);
    let ally = id(&game, "ally");
    let ally_reads = |game: &Game<MemoryStorage>, attr: &str| game.attribute(ally, attr).unwrap();
    // Nothing is watched: nothing runs.
    act(&mut game, "ally_shouts");
    assert_eq!(ally_reads(&game, "DEFENCE"), Value::whole(12));

    act(&mut game, "watch_ally");
    act(&mut game, "watch_ally");
    // The ally hears its own shout, as the target: two stacks.
    act(&mut game, "ally_shouts");
    assert_eq!(ally_reads(&game, "DEFENCE"), Value::whole(10));
    assert_eq!(ally_reads(&game, "SPEED"), Value::whole(6));
    // The hero's shout is heard as the source's, and changes the target.
    act(&mut game, "shout");
    assert_eq!(ally_reads(&game, "SPEED"), Value::whole(7));
    assert_eq!(read(&game, "SPEED"), Value::whole(6));
    let named = game.timeline().unwrap().iter().any(|e| {
        matches!(&e.kind, charming_rpg_engine::timeline::EntryKind::RuleRun { rule, .. } if rule == "watched.noticed")
    });
    assert!(named);
}

#[test]
fn a_status_rule_changes_only_its_target_and_the_instance() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let out = load(&format!("{GAME}{WATCHED}"));
    assert_eq!(out, "");

    let wrong = WATCHED
        .replace("        DEFENCE = -instance.stacks\n      }\n    }", "        DEFENCE = -instance.stacks\n      }\n    }\n    effect \"change\" {\n      attribute = source.SPEED\n      by        = 1\n    }\n    effect \"remove\" {\n      entity = self\n    }")
        .replace("    of = source\n", "    of = source\n    applies_to = being\n");
    let out = load(&format!("{GAME}{wrong}"));
    assert!(out.contains("rule `watched.flinch` of a status changes something other than its target or the instance"), "{out}");
    assert!(
        out.contains(
            "rule `watched.flinch` of a status changes more than its target and the instance"
        ),
        "{out}"
    );
    assert!(out.contains("has no `applies_to`"), "{out}");
}

/// A status's rule may call a procedure, as a game's own `damage` goes
/// through one, held to what the rule may change with its arguments put in
/// (see Rules of a status in docs/dsl/statuses.md).
#[test]
fn a_status_rule_calls_a_procedure_which_changes_only_its_target() {
    let load = |text: &str| match charming_rpg_dsl::load_sources(&[("game.charmrpg", text)], true) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    let procedure = r#"
procedure "weaken" {
  param "who" {}
  param "by" {
    type = number
  }
  effect "change" {
    attribute = param.who.DEFENCE
    by        = -param.by
  }
}
"#;
    let calling = WATCHED.replace(
        "    effect \"change\" {\n      values {\n        DEFENCE = -instance.stacks\n      }\n    }",
        "    effect \"weaken\" {\n      who = self\n      by  = instance.stacks\n    }",
    );
    assert_ne!(calling, WATCHED);
    let text = with_wearing(&format!("{GAME}{calling}{procedure}"));
    assert_eq!(load(&text), "");
    let mut game = world(&text, 0);
    let ally = id(&game, "ally");
    act(&mut game, "watch_ally");
    act(&mut game, "watch_ally");
    act(&mut game, "ally_shouts");
    assert_eq!(game.attribute(ally, "DEFENCE").unwrap(), Value::whole(10));

    // The same procedure given the source changes more than the target.
    let wrong = calling.replace("who = self", "who = source");
    let out = load(&format!("{GAME}{wrong}{procedure}"));
    assert!(
        out.contains("rule `watched.flinch` of a status calls `weaken`, which changes something other than its target or the instance"),
        "{out}"
    );
}

#[test]
fn instance_use_reads_the_use_as_a_record() {
    // The same record `sustaining` gives, for a use which is not sustained
    // too (see Uses in docs/engine/statuses.md).
    let extra = r#"
action "read_use" {
  label = "Read the use"
  actor = being
  effect "set" {
    values {
      LUCK  = length(statuses(entity.ally)[0].use.instances)
      SPEED = statuses(entity.ally)[0].use.source == self ? 1 : 0
      LEVEL = statuses(entity.ally)[0].use.sustain == null ? 1 : 0
    }
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{PAIR}{extra}")), 0);
    act(&mut game, "mark_both");
    act(&mut game, "read_use");
    assert_eq!(read(&game, "LUCK"), Value::whole(2));
    assert_eq!(read(&game, "SPEED"), Value::whole(1));
    assert_eq!(read(&game, "LEVEL"), Value::whole(1));
}

#[test]
fn end_status_with_a_use_ends_it_on_every_target() {
    let extra = r#"
action "dispel" {
  label = "Dispel"
  actor = being
  effect "end_status" {
    use = statuses(entity.ally)[0].use
  }
}
"#;
    let pair = PAIR.replace(
        "  label      = \"Marked\"\n",
        "  label      = \"Marked\"\n  repeat     = \"separate\"\n  max        = 2\n  on_end {\n    effect \"change\" {\n      values {\n        LUCK = 1\n      }\n    }\n  }\n",
    );
    let mut game = world(&with_wearing(&format!("{GAME}{pair}{extra}")), 0);
    let (hero, ally) = (id(&game, "hero"), id(&game, "ally"));
    act(&mut game, "mark_for_ally");
    act(&mut game, "mark_both");
    assert_eq!(game.world().instances.len(), 3);
    act(&mut game, "dispel");
    // The use on both ends, each with its `on_end`; the other use stays.
    let left: Vec<_> = game
        .world()
        .instances
        .iter()
        .map(|i| (i.target, i.source))
        .collect();
    assert_eq!(left, [(hero, Some(ally))]);
    assert_eq!(game.attribute(ally, "LUCK").unwrap(), Value::whole(1));
    assert_eq!(read(&game, "LUCK"), Value::whole(1));

    let both = extra.replace("    use = ", "    status = marked\n    use = ");
    let out = match charming_rpg_dsl::load_sources(
        &[("game.charmrpg", &format!("{GAME}{PAIR}{both}"))],
        true,
    ) {
        Ok(_) => String::new(),
        Err(f) => f.render(),
    };
    assert!(out.contains("takes `use` alone"), "{out}");
}

#[test]
fn a_status_ended_by_an_effect_is_said_in_the_log() {
    // Dispel Magic ending Mage Armor, or a broken concentration ending a
    // sustained spell, had no line: the game's message names the cast, not
    // what it ended (a fifth edition scenario's table of 2026-12-20)
    let extra = r#"
action "dispel" {
  label = "Dispel"
  actor = being
  effect "end_status" {
    use = statuses(entity.ally)[0].use
  }
}
"#;
    let pair = PAIR.replace(
        "  label      = \"Marked\"\n",
        "  label      = \"Marked\"\n  repeat     = \"separate\"\n  max        = 2\n",
    );
    let mut game = world(&with_wearing(&format!("{GAME}{pair}{extra}")), 0);
    act(&mut game, "mark_for_ally");
    act(&mut game, "mark_both");
    let before = game.summary().last_entry;
    act(&mut game, "dispel");
    let ally = id(&game, "ally");
    let lines = game.event_log_after_for(before, charming_rpg_engine::Viewer::gm(Some(ally)));
    assert!(
        lines.iter().any(|l| l == "Marked ends on Ally."),
        "{lines:?}"
    );
}

#[test]
fn the_timeline_says_which_bonuses_counted_in_a_check() {
    let check = r#"
action "check" {
  label = "Check"
  actor = being
  let {
    guard = self.DEFENCE
    pace  = self.SPEED
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{check}")), 0);
    for what in [
        "blessed", "heroism", "cursed", "shield", "hasted", "grappled",
    ] {
        wear(&mut game, what);
    }
    act(&mut game, "check");
    let reads = |wanted: &str| {
        game.timeline()
            .unwrap()
            .iter()
            .find_map(|e| match &e.kind {
                charming_rpg_engine::timeline::EntryKind::Value { name, reads, .. }
                    if name == wanted =>
                {
                    Some(reads.clone())
                }
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(
        reads("guard"),
        ["DEFENCE of Hero = 15 (12 + 1 Blessed (not counted) + 2 Heroism - 1 Cursed + 2 Shield)"]
    );
    assert_eq!(
        reads("pace"),
        ["SPEED of Hero = 0 (6 + 10 Hasted, then 0 by Grappled)"]
    );
}

#[test]
fn a_negative_cap_is_refused() {
    // A `cap` holds a sum within it both ways, to `cap` and `-cap`, so a
    // negative one would turn every penalty into a bonus.
    let text = with_wearing(&GAME.replace("cap     = self.LEVEL", "cap     = 0 - self.LEVEL"));
    let mut game = world(&text, 0);
    wear(&mut game, "cover");
    let err = game
        .attribute(id(&game, "hero"), "DEFENCE")
        .expect_err("a negative cap is refused");
    assert!(err.message.contains("a `cap` is 0 or more"), "{err:?}");
}

/// A `source` which reads an empty slot, which `charming-rpg check` cannot tell
/// from one holding something (see Uses in docs/engine/statuses.md).
const WRONG_SOURCE: &str = r#"
action "bless_from_an_empty_grip" {
  label = "Bless from an empty grip"
  actor = being
  effect "status" {
    status = blessed
    target = self
    source = self.grip
  }
}
"#;

#[test]
fn a_source_which_is_not_an_entity_is_refused() {
    // `charming-rpg check` refuses a `source` whose type it knows, e.g. a number.
    // An empty slot reads as nothing only in play, where taking it as "no
    // source" would quietly leave the instance with nothing to end it by.
    let with_slot = GAME.replace(
        "  derived \"GUARD\" {\n    value = self.DEFENCE + 1\n  }\n}",
        "  derived \"GUARD\" {\n    value = self.DEFENCE + 1\n  }\n  slot \"grip\" {\n    holds = being\n  }\n}",
    );
    let mut game = world(&with_wearing(&format!("{with_slot}{WRONG_SOURCE}")), 0);
    let out = act(&mut game, "bless_from_an_empty_grip");
    let said = format!("{out:?}");
    assert!(said.contains("`source` must be an entity"), "{said}");
}

/// A status's own rules take their place among the rest, in the order of the
/// file (see Ordering in docs/dsl/language-rules.md).
const ORDERED: &str = r#"
event "shout" {}
status "braced" {
  applies_to = being
  label      = "Braced"

  rule "sets_one" {
    on = shout
    effect "set" {
      attribute = self.SPEED
      value     = 1
    }
  }
}
rule "then_ten_times" {
  applies_to = being
  on         = shout
  effect "set" {
    attribute = self.SPEED
    value     = self.SPEED * 10
  }
}
action "brace" {
  label = "Brace"
  actor = being
  effect "status" {
    status = braced
    target = self
  }
}
action "shout_at_self" {
  label = "Shout"
  actor = being
  effect "emit" {
    event  = shout
    target = self
  }
}
"#;

#[test]
fn a_statuss_rule_runs_in_the_order_of_the_file() {
    let mut game = world(&with_wearing(&format!("{GAME}{ORDERED}")), 0);
    act(&mut game, "brace");
    act(&mut game, "shout_at_self");
    // The status's rule is written first, so SPEED is set to 1 and then
    // multiplied, not multiplied and then set.
    assert_eq!(read(&game, "SPEED"), Value::whole(10));
}

/// A status given as a value (see Statuses as values in docs/dsl/statuses.md): one
/// procedure starts and ends whichever it is given.
const GIVEN: &str = r#"
status "dazed" {
  applies_to = being
  label      = "Dazed"
}
procedure "afflict" {
  param "condition" {}
  effect "status" {
    status = param.condition
    target = self
  }
}
procedure "relieve" {
  param "condition" {}
  effect "end_status" {
    status = param.condition
    target = self
  }
}
action "daze" {
  label = "Daze"
  actor = being
  effect "afflict" {
    condition = status.dazed
  }
}
action "mark" {
  label = "Mark"
  actor = being
  effect "afflict" {
    condition = self.LUCK > 100 ? status.dazed : status.marked
  }
}
action "undaze" {
  label = "Undaze"
  actor = being
  effect "relieve" {
    condition = status.dazed
  }
}
action "muddle" {
  label = "Muddle"
  actor = being
  effect "afflict" {
    condition = self.LUCK >= 0 ? "dazed" : status.dazed
  }
}
"#;

#[test]
fn a_status_given_as_a_value_is_started_and_ended() {
    let mut game = world(&with_wearing(&format!("{GAME}{PAIR}{GIVEN}")), 0);
    let hero = id(&game, "hero");
    let names = |game: &Game<MemoryStorage>| -> Vec<String> {
        game.world()
            .instances
            .iter()
            .filter(|i| i.target == hero)
            .map(|i| i.status.clone())
            .collect()
    };
    act(&mut game, "daze");
    act(&mut game, "mark");
    assert_eq!(names(&game), ["dazed", "marked"]);
    act(&mut game, "undaze");
    assert_eq!(names(&game), ["marked"]);
    // Text is not a status: the tick halts, saying what it was given
    let outcome = game.submit("muddle", &Default::default()).unwrap();
    assert!(
        matches!(&outcome, Outcome::Halted { reason } if reason.contains("`status` must give a status") && reason.contains("text")),
        "{outcome:?}"
    );
}

#[test]
fn a_status_given_as_a_value_is_checked_where_it_can_be_seen() {
    let errors = |from: &str, to: &str| {
        let whole = with_wearing(&format!("{GAME}{PAIR}{GIVEN}"));
        let text = whole.replace(from, to);
        assert_ne!(text, whole, "test setup");
        charming_rpg_dsl::load_sources(&[("game.charmrpg", &text)], true)
            .err()
            .map(|f| f.render())
            .unwrap_or_default()
    };
    let e = errors(
        "    status  = marked\n    targets = [self, entity.ally]",
        "    status  = 3\n    targets = [self, entity.ally]",
    );
    assert!(
        e.contains("`status` must give a status, e.g. `status.poisoned`, but this is a number"),
        "{e}"
    );
    // `has_status` takes a status as a value too, but not text
    let e = errors(
        "      LEVEL = has_status(self, status.marked, entity.ally) ? 1 : 0",
        "      LEVEL = has_status(self, \"marked\") ? 1 : 0",
    );
    assert!(
        e.contains("the second argument of `has_status` must be a status, e.g. `status.sheep`, but this is text"),
        "{e}"
    );
    // Followed into a procedure, from what is given it
    let e = errors(
        "condition = self.LUCK >= 0 ? \"dazed\" : status.dazed",
        "condition = \"dazed\"",
    );
    assert!(e.contains("`status` must give a status"), "{e}");
}

/// A status's own roll modifier with `when`, read at each roll, and an `add`
/// reading its instance's stacks (see A status's own roll modifiers and charges in docs/dsl/statuses.md).
#[test]
fn a_status_modifier_reads_its_stacks_and_counts_only_when_it_says() {
    let rolls = r#"
roll_tag "swing" {}
status "weary" {
  applies_to = being
  label      = "Weary"
  repeat     = "stack"
  max        = 6
  roll_modifier {
    rolls = [swing]
    add   = -instance.stacks
  }
  roll_modifier {
    rolls = [swing]
    add   = 100
    when  = self.SPEED > 5 && instance.status == status.weary
  }
}
action "tire" {
  label = "Tire"
  actor = being
  effect "status" {
    status = weary
    target = self
  }
}
action "swing" {
  label = "Swing"
  actor = being
  roll "r" {
    dice = "1d2"
    tags = [swing]
  }
  effect "set" {
    attribute = self.LUCK
    value     = roll.r.total - roll.r.natural
  }
}
"#;
    let mut game = world(&with_wearing(&format!("{GAME}{rolls}")), 0);
    for _ in 0..3 {
        act(&mut game, "tire");
    }
    act(&mut game, "swing");
    let speed = read(&game, "SPEED");
    let fast = matches!(&speed, Value::Number(n) if n.to_string().parse::<i64>().unwrap() > 5);
    // Three stacks take 3; the second counts only while speed is over 5
    assert_eq!(
        read(&game, "LUCK"),
        Value::whole(if fast { 97 } else { -3 })
    );
    let set = charming_rpg_engine::world::Edit::Set {
        entity: id(&game, "hero"),
        attribute: "SPEED".into(),
        value: Value::whole(if fast { 0 } else { 10 }),
    };
    game.edit(set, None).unwrap();
    act(&mut game, "swing");
    assert_eq!(
        read(&game, "LUCK"),
        Value::whole(if fast { -3 } else { 97 })
    );
}
