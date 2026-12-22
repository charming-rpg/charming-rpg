//! Asks a player may ask the GM for: the player chooses what the ask lets
//! them, the request waits for the GM, who approves it with values of their
//! own or refuses it, each on the Timeline with its cause; an automatic GM
//! approves at once (see Asks a player may ask for in docs/dsl/asks.md).

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;

use charming_rpg_engine::storage::MemoryStorage;
use charming_rpg_engine::timeline::{Answerer, EntryKind};
use charming_rpg_engine::world::{EntityId, Value};
use charming_rpg_engine::{Game, Outcome, Viewer};

mod support;
use support::{accepted, id, number, rejected, world};

fn text(s: &str) -> Value {
    Value::String(s.into())
}

fn content(gm: &str) -> String {
    format!(
        r#"
system "s" {{
  name    = "S"
  version = "1"
}}
entity_type "place" {{}}
entity_type "being" {{
  attribute "TRIED" {{
    type    = string
    default = ""
  }}
}}

ask "check" {{
  label           = "Check"
  for             = being
  players_may_ask = ["skill"]
  question        = "${{param.skill}} check${{param.tell ? ", DC ${{param.dc}}" : ""}}"

  param "skill" {{
    type    = string
    label   = "Skill"
    options = ["none", "Insight", "Stealth"]
    default = "none"
  }}
  param "dc" {{
    type    = number
    label   = "DC"
    default = 12
  }}
  param "tell" {{
    type    = bool
    label   = "Tell the player the DC"
    default = true
  }}

  require {{
    condition = param.skill != "none"
    reason    = "Choose a skill for the check."
  }}

  roll "check" {{
    dice     = "1d20"
    succeeds = this.total >= param.dc
  }}

  message = "${{self.name}} tries ${{param.skill}}: ${{roll.check.total}} against ${{param.dc}}."

  effect "set" {{
    attribute = self.TRIED
    value     = "${{param.skill}} at ${{param.dc}}"
  }}
}}

ask "plain" {{
  label    = "Plain"
  for      = being
  question = "Roll"
  roll "r" {{
    dice = "1d20"
  }}
}}

scenario "t" {{
  name    = "T"
  system  = s
  players = [ann, bob]
  gm      = "{gm}"
}}
entity "deck" {{
  type = place
}}
entity "ann" {{
  type     = being
  name     = "Ann"
  location = deck
}}
entity "bob" {{
  type     = being
  name     = "Bob"
  location = deck
}}
"#
    )
}

fn game(gm: &str) -> Game<MemoryStorage> {
    world(&content(gm), 1)
}

fn skill(name: &str) -> BTreeMap<String, Value> {
    BTreeMap::from([("skill".to_string(), text(name))])
}

fn ask_for(game: &mut Game<MemoryStorage>, who: EntityId, name: &str) -> Outcome {
    game.request_ask("check", who, skill(name), "to read Hssik", Answerer::Player)
        .unwrap()
}

#[test]
fn the_game_offers_what_a_player_may_ask_for_and_what_they_choose() {
    let game = game("manual");
    let offers = game.ask_request_offers(None);
    assert_eq!(offers.len(), 1, "only the ask which says so is offered");
    assert_eq!(offers[0].ask, "check");
    assert_eq!(offers[0].on, "being");
    let names: Vec<&str> = offers[0].params.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["skill"], "the DC and the tell are the GM's");
}

#[test]
fn a_request_waits_for_the_manual_gm_who_sees_it_and_so_does_its_player() {
    let mut game = game("manual");
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(ask_for(&mut game, ann, "Insight"));

    // Nobody is asked yet
    assert!(game.open_asks(Viewer::gm(None)).is_empty());
    let gm = game.ask_requests(Viewer::gm(None));
    assert_eq!(gm.len(), 1);
    assert_eq!(gm[0].entity, ann);
    assert_eq!(gm[0].text, "Check (Insight)");
    assert_eq!(gm[0].note, "to read Hssik");
    assert_eq!(gm[0].values, skill("Insight"));
    assert!(!gm[0].yours);
    assert_eq!(game.summary_for(Some(ann)).ask_requests, 1);

    // Its player reads their own, and no one else's
    let anns = game.ask_requests(Viewer::player(Some(ann)));
    assert_eq!(anns.len(), 1);
    assert!(anns[0].yours);
    assert!(game.ask_requests(Viewer::player(Some(bob))).is_empty());

    // On the Timeline, and in the Log of those who see Ann
    let timeline = game.timeline().unwrap();
    let requested = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::AskRequested { .. }))
        .unwrap();
    assert_eq!(requested.target, Some(ann));
    assert_eq!(requested.actor, "ann");
    let log = game.event_log_after_for(0, Viewer::player(Some(bob)));
    assert!(
        log.iter()
            .any(|l| l == "Ann asks the GM for Check (Insight): to read Hssik."),
        "{log:?}"
    );
}

#[test]
fn the_gm_approves_with_a_dc_of_their_own_and_the_player_is_asked() {
    let mut game = game("manual");
    let ann = id(&game, "ann");
    accepted(ask_for(&mut game, ann, "Insight"));
    let request = game.ask_requests(Viewer::gm(None))[0].id;

    // The GM changes what the player never chose: the DC, and keeps it back
    let values = BTreeMap::from([
        ("dc".to_string(), Value::Number(number(15))),
        ("tell".to_string(), Value::Bool(false)),
    ]);
    accepted(game.approve_ask_request(request, values).unwrap());
    assert!(game.ask_requests(Viewer::gm(None)).is_empty());

    // Ann now waits to answer it, as for any ask the GM puts, with the
    // question as the GM's `tell` makes it
    let open = game.open_asks(Viewer::player(Some(ann)));
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].question, "Insight check");
    let answered = game.open_asks(Viewer::gm(None))[0].clone();
    accepted(
        game.answer_ask(answered.asked, ann, &BTreeMap::new(), Answerer::Player)
            .unwrap(),
    );
    assert_eq!(
        game.attribute(ann, "TRIED").unwrap(),
        text("Insight at 15"),
        "the roll is against the GM's DC"
    );

    // The request, the approval and the ask are linked, each the cause of
    // the next
    let timeline = game.timeline().unwrap();
    let find = |f: fn(&EntryKind) -> bool| timeline.iter().find(|e| f(&e.kind)).unwrap();
    let requested = find(|k| matches!(k, EntryKind::AskRequested { .. }));
    let approved = find(|k| matches!(k, EntryKind::AskRequestAnswered { approved: true, .. }));
    let asked = find(|k| matches!(k, EntryKind::Asked { .. }));
    assert_eq!(approved.cause, Some(requested.id));
    assert_eq!(asked.cause, Some(approved.id));
    assert_eq!(approved.actor, "GM");
    assert!(matches!(
        &approved.kind,
        EntryKind::AskRequestAnswered { values, .. } if values.get("dc") == Some(&Value::Number(number(15)))
    ));
}

#[test]
fn the_gm_may_change_what_the_player_chose_too() {
    let mut game = game("manual");
    let ann = id(&game, "ann");
    accepted(ask_for(&mut game, ann, "Insight"));
    let request = game.ask_requests(Viewer::gm(None))[0].id;
    accepted(game.approve_ask_request(request, skill("Stealth")).unwrap());
    let open = game.open_asks(Viewer::gm(None));
    assert_eq!(open[0].question, "Stealth check, DC 12");
}

#[test]
fn the_gm_may_refuse_and_the_player_is_told() {
    let mut game = game("manual");
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    accepted(ask_for(&mut game, ann, "Insight"));
    let request = game.ask_requests(Viewer::gm(None))[0].id;
    accepted(game.refuse_ask_request(request, "Not now.").unwrap());

    assert!(game.ask_requests(Viewer::gm(None)).is_empty());
    assert!(game.open_asks(Viewer::gm(None)).is_empty());
    let timeline = game.timeline().unwrap();
    let refused = timeline
        .iter()
        .find(|e| {
            matches!(
                e.kind,
                EntryKind::AskRequestAnswered {
                    approved: false,
                    ..
                }
            )
        })
        .unwrap();
    let requested = timeline
        .iter()
        .find(|e| matches!(e.kind, EntryKind::AskRequested { .. }))
        .unwrap();
    assert_eq!(refused.cause, Some(requested.id));
    assert!(
        !timeline
            .iter()
            .any(|e| matches!(e.kind, EntryKind::Asked { .. })),
        "nothing was asked"
    );
    let log = game.event_log_after_for(0, Viewer::player(Some(bob)));
    assert!(
        log.iter()
            .any(|l| l == "(The GM does not ask Ann for Check: Not now.)"),
        "{log:?}"
    );

    // Answered once: neither answers it again
    rejected(game.refuse_ask_request(request, "").unwrap());
    rejected(game.approve_ask_request(request, BTreeMap::new()).unwrap());
}

#[test]
fn an_automatic_gm_approves_at_once_with_the_asks_own_values() {
    let mut game = game("auto");
    let ann = id(&game, "ann");
    accepted(ask_for(&mut game, ann, "Insight"));
    assert!(game.ask_requests(Viewer::gm(None)).is_empty());
    let open = game.open_asks(Viewer::player(Some(ann)));
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].question, "Insight check, DC 12");
}

#[test]
fn a_request_the_ask_does_not_allow_is_refused_with_why() {
    let mut game = game("manual");
    let [ann, bob] = ["ann", "bob"].map(|k| id(&game, k));
    // An ask which does not say so
    let why = rejected(
        game.request_ask("plain", ann, BTreeMap::new(), "", Answerer::Player)
            .unwrap(),
    );
    assert!(why.contains("cannot ask the GM"), "{why}");
    // A value which is the GM's
    let mut dc = skill("Insight");
    dc.insert("dc".into(), Value::Number(number(5)));
    let why = rejected(
        game.request_ask("check", ann, dc, "", Answerer::Player)
            .unwrap(),
    );
    assert!(why.contains("only skill"), "{why}");
    // A value which does not fit, and one which fails the ask's `require`
    let why = rejected(ask_for(&mut game, ann, "Juggling"));
    assert!(why.contains("must be one of"), "{why}");
    let why = rejected(ask_for(&mut game, ann, "none"));
    assert_eq!(why, "Choose a skill for the check.");
    // The same request twice
    accepted(ask_for(&mut game, bob, "Insight"));
    let why = rejected(ask_for(&mut game, bob, "Insight"));
    assert!(why.contains("already"), "{why}");
    assert_eq!(game.ask_requests(Viewer::gm(None)).len(), 1);
}

#[test]
fn undo_takes_a_request_back_and_the_answer_returns_it() {
    let mut game = game("manual");
    let ann = id(&game, "ann");
    let Outcome::Accepted { tick: asking } = ask_for(&mut game, ann, "Insight") else {
        panic!("not accepted")
    };
    let request = game.ask_requests(Viewer::gm(None))[0].id;
    let Outcome::Accepted { tick: answering } = game.refuse_ask_request(request, "").unwrap()
    else {
        panic!("not accepted")
    };
    assert!(game.ask_requests(Viewer::gm(None)).is_empty());
    accepted(game.undo(answering).unwrap());
    assert_eq!(
        game.ask_requests(Viewer::gm(None)).len(),
        1,
        "the answer is undone"
    );
    accepted(game.undo(asking).unwrap());
    assert!(
        game.ask_requests(Viewer::gm(None)).is_empty(),
        "so is the request"
    );
}

/// Between sessions only downtime is taken (see Sessions in docs/engine/seats.md), and a request of
/// the GM is none: nothing is offered, and one made is refused.
#[test]
fn between_sessions_nothing_is_offered_and_a_request_is_refused() {
    let mut game = game("manual");
    let ann = id(&game, "ann");
    accepted(game.start_session().unwrap());
    assert_eq!(
        game.ask_request_offers(Some(ann)).len(),
        1,
        "offered in a session"
    );
    accepted(game.end_session(&[]).unwrap());
    assert!(
        game.ask_request_offers(Some(ann)).is_empty(),
        "none between sessions"
    );
    let reason = rejected(ask_for(&mut game, ann, "Insight"));
    assert_eq!(reason, "Between sessions, only downtime.");
    assert!(game.ask_requests(Viewer::gm(None)).is_empty());
}
