//! The stream of notices of a world.

use super::*;

/// House rules changed in play are news to everyone, as a kind of their own.
#[tokio::test]
async fn changing_a_worlds_layers_is_told_as_layers() {
    let server = server();
    server.create("camp", "morning_bonk", 0).await;
    let gm = server.token("camp", true).unwrap();
    let mut events = server.subscribe("camp", None).await;
    events.next().await;

    let wanted = json!({ "under": ["house_rules"], "over": [] });
    let (status, done) = server
        .send_with(Some(&gm), "PUT", "/api/v1/worlds/camp/layers", Some(wanted))
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    let told = events.next().await;
    assert_eq!(told.data["changes"], json!(["layers"]), "{:?}", told.data);
}

#[tokio::test]
async fn a_subscriber_is_told_of_each_change() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let mut events = server.subscribe("bonk", None).await;
    let first = events.next().await;
    assert_eq!(first.event, "change");
    assert_eq!(first.id, server.last_entry("bonk").await);
    assert_eq!(
        first.data,
        json!({ "tick": 0, "last_entry": first.id, "changes": [] })
    );

    server.take("bonk", "Wake up").await;
    let woke = events.next().await;
    let summary = server.get("/api/v1/worlds/bonk").await;
    assert_eq!(woke.id, summary["last_entry"].as_u64().unwrap());
    assert_eq!(woke.data["tick"], summary["tick"]);
    assert_eq!(
        woke.data["changes"],
        json!(["action", "time_request", "time_answer", "time"])
    );

    // Reading changes nothing, so nobody is told anything.
    server.get("/api/v1/worlds/bonk/views/play").await;
    server.get("/api/v1/worlds/bonk/actions").await;
    events.quiet().await;

    // Refused actions are on the Timeline too.
    server
        .post("/api/v1/worlds/bonk/actions", json!({ "action": "throw" }))
        .await;
    assert_eq!(events.next().await.data["changes"], json!(["rejected"]));

    server.post("/api/v1/worlds/bonk/restart", json!({})).await;
    let restarted = events.next().await;
    assert_eq!(restarted.data["changes"], json!(["restart"]));
    assert_eq!(restarted.data["tick"], 0);
}

#[tokio::test]
async fn prompts_and_answers_are_told() {
    let server = server();
    server.create("bunny", "bunny_trouble", 1).await;
    for label in ["Wake up", "Pick up Tree branch", "Go to Outside"] {
        server.take("bunny", label).await;
    }
    let mut events = server.subscribe("bunny", None).await;
    events.next().await;
    server.take("bunny", "Hit Vorpal Bunny").await;
    let asked = events.next().await;
    // The Bunny bites in the round the action takes, which stops at Duck.
    assert_eq!(
        asked.data["changes"],
        json!(["action", "time_request", "time_answer", "prompt"])
    );
    let id = server.get("/api/v1/worlds/bunny/prompt").await["prompt"]["id"].clone();
    server
        .post(
            "/api/v1/worlds/bunny/prompt",
            json!({ "prompt": id, "yes": true }),
        )
        .await;
    let answered = events.next().await;
    assert_eq!(answered.data["changes"][0], "answer");
    assert!(answered.id > asked.id);
}

#[tokio::test]
async fn a_subscriber_which_reconnects_is_told_what_it_missed() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let seen = server.subscribe("bonk", None).await.next().await.id;
    server.take("bonk", "Wake up").await;
    server.take("bonk", "Pick up Tree branch").await;
    let now = server.last_entry("bonk").await;

    let mut events = server.subscribe("bonk", Some(seen)).await;
    let missed = events.next().await;
    assert_eq!(missed.id, now);
    // `behind`, as what is not on the Timeline is not in it
    assert_eq!(
        missed.data["changes"],
        json!(["action", "time_request", "time_answer", "time", "behind"])
    );
    events.quiet().await;

    // Missing nothing, it is told nothing until something changes.
    let mut events = server.subscribe("bonk", Some(now)).await;
    events.quiet().await;
    server.take("bonk", "Go to Outside").await;
    assert_eq!(events.next().await.id, server.last_entry("bonk").await);

    // `?after=` does the same, for clients which cannot set headers.
    let player = server.token("bonk", false).unwrap();
    let request = Request::builder()
        .uri(format!("/api/v1/worlds/bonk/events?after={seen}"))
        .header("authorization", format!("Bearer {player}"))
        .body(Body::empty())
        .unwrap();
    let response = server.router.clone().oneshot(request).await.unwrap();
    let mut events = Events {
        body: response.into_body(),
        buffer: String::new(),
    };
    assert_eq!(events.next().await.id, server.last_entry("bonk").await);
}

/// A client missing nothing is still sent something at once, a comment, so
/// its response begins and it knows it is listening, not 15 seconds later
/// at the first keep-alive (the page said "offline" until then).
#[tokio::test]
async fn a_subscriber_missing_nothing_is_sent_a_comment_at_once() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let now = server.last_entry("bonk").await;
    let mut events = server.subscribe("bonk", Some(now)).await;
    let frame = tokio::time::timeout(Duration::from_secs(2), events.body.frame())
        .await
        .expect("nothing was sent within 2 seconds")
        .expect("the stream ended")
        .unwrap();
    let bytes = frame.into_data().unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    assert!(text.starts_with(':'), "a comment first: {text:?}");
    assert!(!text.contains("data:"), "no event yet: {text:?}");
}

#[tokio::test]
async fn a_subscriber_which_falls_behind_is_caught_up_at_once() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    server.take("bonk", "Wake up").await;
    let mut events = server.subscribe("bonk", None).await;
    events.next().await;
    for _ in 0..NOTICE_BUFFER + 10 {
        server.take("bonk", "Wait").await;
    }
    let caught_up = events.next().await;
    assert_eq!(caught_up.id, server.last_entry("bonk").await);
    assert_eq!(
        caught_up.data["changes"],
        json!(["action", "time_request", "time_answer", "time", "behind"])
    );
    // What it fell behind with is not sent again.
    events.quiet().await;
}

/// A Timeline read after the last entry that could ever be is empty: no
/// panic in a debug build, and not read from the start in a release one, in a
/// world which holds only its newest entries.
#[test]
fn the_timeline_after_the_last_entry_there_could_be_is_empty() {
    let mut game = direct("morning_bonk", 1);
    take_direct(&mut game, "Wake up", true);
    let game = Game::resume_holding(game.storage().clone(), Box::new(FixedClock(0)), 1).unwrap();
    let (page, more) = game.timeline_page(u64::MAX, 10).unwrap();
    assert!(page.is_empty() && !more, "{page:?}");
    let (page, _) = game.timeline_page(0, 100).unwrap();
    assert!(page.len() > 1, "the whole is still read");
}

/// A stream catching up on a Timeline it cannot read is not told what the
/// world holds as if it were whole: the notice says it is `behind`, so the
/// client reads everything again.
#[test]
fn a_catch_up_which_cannot_read_the_timeline_says_it_is_behind() {
    let mut game = direct("morning_bonk", 1);
    take_direct(&mut game, "Wake up", true);
    let failing = std::rc::Rc::new(std::cell::Cell::new(false));
    let stored = Flaky(game.storage().clone(), std::rc::Rc::clone(&failing));
    let game = Game::resume_holding(stored, Box::new(FixedClock(0)), 1).unwrap();
    let read = charming_rpg_server::notice_since(&game, "bonk", 0);
    assert!(!read.changes.contains(&"behind"), "{read:?}");
    failing.set(true);
    let unread = charming_rpg_server::notice_since(&game, "bonk", 0);
    assert!(unread.changes.contains(&"behind"), "{unread:?}");
    assert!(unread.seen_changes.contains(&"behind"), "{unread:?}");
}

#[test]
fn players_hear_of_a_secret_command_only_by_what_it_changed() {
    let mut game = direct("morning_bonk", 1);
    let uugh = game.by_key("uugh").unwrap();
    let after = game.timeline().unwrap().last().unwrap().id;
    let values = BTreeMap::from([(
        "amount".to_string(),
        charming_rpg_engine::world::Value::whole(1),
    )]);
    let outcome = game.run_command_secretly("bonk", &[uugh], values).unwrap();
    assert!(matches!(outcome, Outcome::Accepted { .. }), "{outcome:?}");
    let notice = charming_rpg_server::notice_since(&game, "bonk", after);
    assert!(notice.changes.contains(&"command"), "{notice:?}");
    assert!(!notice.secret, "it changed something: {notice:?}");
    let told = notice.for_players();
    // Told that the GM changed something, so they read their views again.
    assert_eq!(told.changes, ["edit"], "{told:?}");
}

#[tokio::test]
async fn notices_need_a_token() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let (status, _) = server
        .send_with(None, "GET", "/api/v1/worlds/bonk/events", None)
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let player = server.token("bonk", false).unwrap();
    let request = Request::builder()
        .uri("/api/v1/worlds/bonk/events")
        .header("authorization", format!("Bearer {player}"))
        .header("last-event-id", "yesterday")
        .body(Body::empty())
        .unwrap();
    let response = server.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}
