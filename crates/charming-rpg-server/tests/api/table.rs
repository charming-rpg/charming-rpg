//! Dice, chances, random tables, sessions, endings and prepared encounters.

use super::*;

/// The GM sees the chances of any pool of the world's dice, and of each
/// roll made, counted by the server (see The dice pool builder in MVP44.md).
#[tokio::test]
async fn the_gm_sees_the_chances_of_dice_and_of_each_roll_made() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let dice = server.get("/api/v1/worlds/bonk/dice").await;
    assert_eq!(dice["system"], "uugh", "{dice}");

    // Rolling under with advantage: the lower of two d100s. Its average is
    // the sum of the squares of 1 to 100 over 10000, 33.835.
    let c = server
        .get("/api/v1/worlds/bonk/chances?dice=2d100kl1")
        .await;
    assert_eq!(
        (c["least"].as_str(), c["most"].as_str()),
        (Some("1"), Some("100")),
        "{c}"
    );
    assert_eq!(c["average"]["shown"], "33.84");
    assert_eq!(c["bars"].as_array().unwrap().len(), 100);
    assert_eq!(c["bars"][39]["at_most"]["shown"], "64.00%");

    for (uri, status, error) in [
        (
            "/api/v1/worlds/bonk/chances?dice=1d8%2B3",
            StatusCode::BAD_REQUEST,
            "`1d8+3` adds a number",
        ),
        (
            "/api/v1/worlds/bonk/chances?dice=6d10kh3!",
            StatusCode::UNPROCESSABLE_ENTITY,
            "`6d10kh3!` keeps",
        ),
        (
            "/api/v1/worlds/bonk/chances?dice=1d[luck]",
            StatusCode::UNPROCESSABLE_ENTITY,
            "there is no die called `luck`",
        ),
        (
            "/api/v1/worlds/bonk/chances?dice=1d6&less=a",
            StatusCode::BAD_REQUEST,
            "`less` is two symbols",
        ),
        (
            "/api/v1/worlds/bonk/chances?dice=1d6&less=a,b",
            StatusCode::BAD_REQUEST,
            "the game has no symbol `a`; it has none",
        ),
    ] {
        let (s, value) = server.send("GET", uri, None).await;
        assert_eq!(s, status, "{uri}: {value}");
        assert!(
            value["error"].as_str().unwrap().starts_with(error),
            "{uri}: {value}"
        );
    }
    // A player is told no.
    let player = server.token("bonk", false).unwrap();
    for uri in [
        "/api/v1/worlds/bonk/dice",
        "/api/v1/worlds/bonk/chances?dice=1d6",
        "/api/v1/worlds/bonk/timeline/1/chances",
    ] {
        let (s, _) = server.send_with(Some(&player), "GET", uri, None).await;
        assert_eq!(s, StatusCode::FORBIDDEN, "{uri}");
    }

    // Uugh throws a stone, and the GM sees the chances of that roll.
    for label in [
        "Wake up",
        "Pick up Tree branch",
        "Go to Outside",
        "Pick up Stone",
        "Hold Stone",
        "Throw Stone at Rabbit",
    ] {
        server.take("bonk", label).await;
    }
    let timeline = server.timeline("bonk").await;
    let roll = timeline
        .iter()
        .find(|e| e["chances"] == true)
        .expect("a roll with dice");
    let id = roll["id"].as_u64().unwrap();
    let c = server
        .get(&format!("/api/v1/worlds/bonk/timeline/{id}/chances"))
        .await;
    let total = roll["record"]["total"].as_str().unwrap();
    assert_eq!(c["thrown"]["total"], total, "{c}");
    assert!(
        c["thrown"]["at_least"]["shown"]
            .as_str()
            .unwrap()
            .ends_with('%'),
        "{c}"
    );
    assert_eq!(c["notation"], roll["record"]["notation"], "{c}");
    assert!(!c["bars"].as_array().unwrap().is_empty());

    // An entry which is not a roll is not found.
    let other = timeline.iter().find(|e| e["kind"] != "roll").unwrap();
    let (s, _) = server
        .send(
            "GET",
            &format!("/api/v1/worlds/bonk/timeline/{}/chances", other["id"]),
            None,
        )
        .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

/// The GM lists the scenario's endings, and ends it with one, its rewards
/// given; the table is told which, and never the GM's notes (see Endings
/// in docs/dsl/scenarios.md).
#[tokio::test]
async fn the_gm_ends_the_scenario_with_an_ending() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "night", "system": "duel", "scenario": "duel_night", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("night", true).unwrap();
    let player = server.token("night", false).unwrap();
    let (status, listed) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/endings", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let red = &listed["endings"][0];
    assert_eq!(red["name"], "red_wins");
    assert_eq!(red["label"], "Red wins");
    assert_eq!(red["notes"], "Blue's backers will want a rematch.");
    assert_eq!(red["likely"], false);
    assert_eq!(listed["ended"], Value::Null);
    // Only the GM sees them, or ends it
    let (status, _) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/night/endings", None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server
        .send_with(
            Some(&player),
            "POST",
            "/api/v1/worlds/night/end",
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/end",
            Some(json!({"ending": "dragons"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // The game's commands are offered while it runs
    let (_, offered) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/commands", None)
        .await;
    assert!(
        !offered["commands"].as_array().unwrap().is_empty(),
        "{offered}"
    );

    let (status, outcome) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/end",
            Some(json!({"ending": "red_wins"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    // Once it has ended a command is refused, so none is offered
    let (_, offered) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/commands", None)
        .await;
    assert_eq!(offered["commands"], json!([]), "{offered}");
    assert_eq!(offered["asks"], json!([]), "{offered}");
    let (_, summary) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/night", None)
        .await;
    assert_eq!(
        summary["ended"], "The scenario ends: Red wins.",
        "{summary}"
    );
    assert_eq!(summary["ending"]["label"], "Red wins");
    assert_eq!(summary["ending"]["read_aloud"], "The crowd roars for Red.");
    assert_eq!(summary["ending"].get("notes"), None);
    let (_, listed) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/endings", None)
        .await;
    assert_eq!(listed["ended"], "red_wins");
}

/// The next chapter follows from the ending reached, which its check
/// says, with the endings the GM may choose instead; the GM chooses
/// another, and the chapter starts as that one says (see Endings in
/// DSL.md).
#[tokio::test]
async fn the_next_chapter_follows_the_ending_the_gm_chooses() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "night", "system": "duel", "scenario": "duel_night", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("night", true).unwrap();
    let (status, _) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/end",
            Some(json!({"ending": "red_wins"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let next = json!({ "scenario": "duel_rematch" });
    let (status, report) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/chapters/check",
            Some(next),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(
        report["reached"],
        json!({"name": "red_wins", "label": "Red wins"})
    );
    assert_eq!(report["follows"], "red_wins");
    assert_eq!(
        report["endings"],
        json!([{"name": "red_wins", "label": "Red wins"}, {"name": "a_draw", "label": "A draw"}])
    );
    // One neither scenario has is refused, and nothing changes
    let wrong = json!({ "scenario": "duel_rematch", "follows": {"ending": "dragons"} });
    let (status, error) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/chapters",
            Some(wrong),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{error}");
    assert!(error.to_string().contains("no ending `dragons`"), "{error}");
    let chosen = json!({ "scenario": "duel_rematch", "follows": {"ending": "a_draw"} });
    let (status, report) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/chapters",
            Some(chosen),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["follows"], "a_draw");
    let (_, log) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/log", None)
        .await;
    let lines = log["lines"].as_array().unwrap();
    assert!(
        lines.contains(&json!("The crowd wants a winner tonight.")),
        "{log}"
    );
    assert!(
        !lines.contains(&json!("The crowd chants Red's name.")),
        "{log}"
    );
    // The new chapter has not ended, though the last did
    let (_, summary) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night", None)
        .await;
    assert_eq!(summary["ending"], Value::Null, "{summary}");
    assert_eq!(summary["ended"], Value::Null, "{summary}");
}

/// A table whose roll does something (`rolled_by`) names the command which
/// runs for it, and where: every fighter, where none is in a seat (see Random
/// tables in docs/dsl/tables.md).
#[tokio::test]
async fn a_random_table_names_the_command_its_roll_runs() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "omens", "system": "duel", "scenario": "duel_omens", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("omens", true).unwrap();
    let (status, read) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/omens/tables", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    let omens = read["tables"][0].clone();
    assert_eq!(omens["name"], "omens", "{read}");
    assert_eq!(omens["command"]["name"], "read_omen", "{read}");
    assert_eq!(omens["command"]["label"], "Read the omen", "{read}");
    assert_eq!(
        omens["command"]["on"].as_array().map(Vec::len),
        Some(2),
        "{read}"
    );
}

/// The GM starts a session and ends it, saying who played, ticked where
/// the player acted; between sessions the player has only downtime, and
/// the count is read back (see Sessions in docs/API.md).
#[tokio::test]
async fn the_gm_rolls_on_a_random_table() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "night", "system": "duel", "scenario": "duel_night", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("night", true).unwrap();
    let player = server.token("night", false).unwrap();

    // The GM's alone, each with its name, label and dice
    let uri = "/api/v1/worlds/night/tables";
    let (status, _) = server.send_with(Some(&player), "GET", uri, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, read) = server.send_with(Some(&gm), "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(
        read["tables"],
        json!([
            {"name": "prowlers", "label": "What prowls the night", "dice": "1d2"},
            {"name": "crowd", "label": "What the crowd shouts", "dice": "1d6"},
        ]),
        "{read}"
    );

    // Rolled, it answers with the total and the row chosen
    let roll = "/api/v1/worlds/night/tables/crowd/roll";
    let (status, _) = server
        .send_with(Some(&player), "POST", roll, Some(json!({"secret": false})))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, outcome) = server
        .send_with(Some(&gm), "POST", roll, Some(json!({"secret": false})))
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let total: i64 = outcome["rolled"]["total"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let shout = match total {
        1..=2 => "Boo!",
        3..=5 => "Again!",
        _ => "Encore!",
    };
    assert_eq!(outcome["rolled"]["said"], shout, "{outcome}");
    assert_eq!(
        outcome["rolled"]["row"]["value"]["SHOUT"],
        json!({"kind": "string", "value": shout}),
        "{outcome}"
    );
    // A row which names no encounter offers none
    assert_eq!(outcome["rolled"]["encounters"], json!([]), "{outcome}");
    // A row which rolls no other table went on to choose no other row
    assert_eq!(outcome["rolled"]["then"], json!([]), "{outcome}");

    // A row of wandering creatures names the encounter which comes, for the
    // GM to start, and the roll alone starts nothing
    let (_, outcome) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/tables/prowlers/roll",
            Some(json!({"secret": false})),
        )
        .await;
    let comes = match outcome["rolled"]["total"].as_str() {
        Some("1") => json!([{"name": "goblin_pair", "label": "Goblin pair"}]),
        _ => json!([{"name": "goblin_band", "label": "Goblin band"}]),
    };
    assert_eq!(outcome["rolled"]["encounters"], comes, "{outcome}");
    let (_, listed) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/encounters", None)
        .await;
    let started: Vec<&serde_json::Value> = listed["encounters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["started"])
        .collect();
    assert!(started.iter().all(|s| **s == json!(false)), "{listed}");

    // A table which is none of the GM's is refused
    let (status, outcome) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/tables/nothing/roll",
            Some(json!({"secret": true})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "rejected", "{outcome}");
}

/// What the scenario asks the GM as a session starts is read with the
/// session, and the answer is the command it names, which the GM runs for
/// those ticked: the server runs nothing itself.
#[tokio::test]
async fn the_gm_is_asked_what_the_scenario_declares_as_a_session_starts() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "rest", "system": "duel", "scenario": "duel_rest", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("rest", true).unwrap();
    let uri = "/api/v1/worlds/rest/session";

    let (status, read) = server.send_with(Some(&gm), "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(
        read["questions"],
        json!([{
            "question": "glory",
            "text": "Did the party earn fame since last time?",
            "answers": [{
                "answer": "a_little",
                "label": "A little fame",
                "command": "award_fame",
                "command_label": "Award fame"
            }]
        }]),
        "{read}"
    );
    // The party to tick is the seated characters, as ending a session says
    assert_eq!(read["players"][0]["name"], "Red", "{read}");
    assert_eq!(read["players"][1]["name"], "Blue", "{read}");

    // Starting it runs nothing, and none is asked while it is played
    let (status, started) = server
        .send_with(Some(&gm), "POST", uri, Some(json!({"kind": "start"})))
        .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let (_, read) = server.send_with(Some(&gm), "GET", uri, None).await;
    assert_eq!(read["questions"], json!([]), "{read}");
    let (_, timeline) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/rest/timeline", None)
        .await;
    assert!(!timeline.to_string().contains("award_fame"), "{timeline}");

    // The answer is the GM's command, run for Red alone
    let (_, entities) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/rest/entities", None)
        .await;
    let red = entities["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Red")
        .unwrap()["id"]
        .clone();
    let run = json!({"command": "award_fame", "on": [red], "values": {}});
    let (status, ran) = server
        .send_with(Some(&gm), "POST", "/api/v1/worlds/rest/commands", Some(run))
        .await;
    assert_eq!(status, StatusCode::OK, "{ran}");
    assert_eq!(ran["kind"], "accepted", "{ran}");
}

#[tokio::test]
async fn the_gm_starts_and_ends_a_session() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "night", "system": "duel", "scenario": "duel_night", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("night", true).unwrap();
    let player = server.token("night", false).unwrap();
    let uri = "/api/v1/worlds/night/session";

    // In none until the GM starts one, and only the GM may
    let (status, read) = server.send_with(Some(&gm), "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["session"], Value::Null, "{read}");
    let (status, _) = server
        .send_with(Some(&player), "POST", uri, Some(json!({"kind": "start"})))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, outcome) = server
        .send_with(Some(&gm), "POST", uri, Some(json!({"kind": "start"})))
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");

    // Red's player acts, and is offered ticked
    server.take("night", "Brag").await;
    let (_, read) = server.send_with(Some(&gm), "GET", uri, None).await;
    assert_eq!(
        read["session"],
        json!({"number": 1, "open": true}),
        "{read}"
    );
    assert_eq!(read["players"][0]["name"], "Red", "{read}");
    assert_eq!(read["players"][0]["acted"], true, "{read}");
    assert_eq!(read["players"][1]["acted"], false, "{read}");
    assert_eq!(read["players"][0]["sessions"], 0, "{read}");

    let (status, _) = server
        .send_with(
            Some(&gm),
            "POST",
            uri,
            Some(json!({"kind": "end", "played": ["dragon"]})),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, outcome) = server
        .send_with(
            Some(&gm),
            "POST",
            uri,
            Some(json!({"kind": "end", "played": ["red"]})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, read) = server.send_with(Some(&gm), "GET", uri, None).await;
    assert_eq!(read["players"][0]["sessions"], 1, "{read}");
    assert_eq!(read["players"][1]["sessions"], 0, "{read}");

    // Between sessions the player sees so, and has only downtime
    let (_, summary) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/night", None)
        .await;
    assert_eq!(
        summary["session"],
        json!({"number": 1, "open": false}),
        "{summary}"
    );
    let (_, actions) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/night/actions", None)
        .await;
    let offered: Vec<&str> = actions["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["action"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["brag"], "{actions}");
}

/// The dice tray is offered Duel's declared dice, but the one only the
/// rules throw (see Dice in docs/dsl/dice.md).
#[tokio::test]
async fn the_dice_tray_leaves_out_a_die_only_the_rules_throw() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "night", "system": "duel", "scenario": "duel_night", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("night", true).unwrap();
    let (status, dice) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/dice", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{dice}");
    let names: Vec<&str> = dice["dice"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["nerve", "doubt"], "{dice}");
}

/// The GM lists the scenario's prepared encounters, sees how hard one is,
/// and starts it, leaving a creature out (see The `encounter` block in
/// MVP44.md).
#[tokio::test]
async fn the_gm_starts_a_prepared_encounter() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "night", "system": "duel", "scenario": "duel_night", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("night", true).unwrap();
    let get = |uri: &'static str| {
        let gm = gm.clone();
        let server = &server;
        async move { server.send_with(Some(&gm), "GET", uri, None).await }
    };
    let (status, listed) = get("/api/v1/worlds/night/encounters").await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    let rush = &listed["encounters"][0];
    assert_eq!(rush["name"], "goblin_rush");
    assert_eq!(rush["label"], "Goblin rush");
    assert_eq!(rush["notes"], "They come over the wall, the troll last.");
    assert_eq!(
        rush["read_aloud"],
        "A horn sounds. Shapes drop from the top of the wall."
    );
    assert_eq!(rush["treasure"], "A goblin's purse: 12 silver.");
    assert_eq!(rush["creatures"][0]["label"], "Goblin");
    assert_eq!(rush["creatures"][1]["label"], "Troll");
    assert_eq!(rush["started"], false);

    // How hard, with its creatures, which are not made to say so
    let (_, both) = get("/api/v1/worlds/night/encounters/current?prepared=goblin_rush").await;
    let (_, one) =
        get("/api/v1/worlds/night/encounters/current?prepared=goblin_rush&leave_out=troll").await;
    assert_ne!(both["difficulty"], one["difficulty"], "{both} {one}");
    // and what they are worth, a goblin 10 and the troll 50, against the
    // budget of those beside them (see What a creature is worth in MVP44.md)
    assert_eq!(both["worth"]["total"], "60", "{both}");
    assert_eq!(one["worth"]["total"], "10", "{one}");
    assert_eq!(both["worth"]["budget"][1]["label"], "Hard", "{both}");
    // Without a prepared encounter, nothing is worth anything
    let (_, plain) = get("/api/v1/worlds/night/encounters/current").await;
    assert_eq!(plain.get("worth"), None, "{plain}");
    let (status, _) = get("/api/v1/worlds/night/encounters/current?prepared=dragons").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // A creature whose number is rolled lists its dice, and is weighed at
    // their mean, 2.5, three goblins, or at the GM's number
    let band = &listed["encounters"][2];
    assert_eq!(band["creatures"][0]["dice"], "1d4", "{band}");
    let (_, mean) = get("/api/v1/worlds/night/encounters/current?prepared=goblin_band").await;
    assert_eq!(mean["worth"]["total"], "30", "{mean}");
    let (_, two) =
        get("/api/v1/worlds/night/encounters/current?prepared=goblin_band&counts=goblins:2").await;
    assert_eq!(two["worth"]["total"], "20", "{two}");
    let (status, _) =
        get("/api/v1/worlds/night/encounters/current?prepared=goblin_band&counts=goblins").await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // The preview refuses a number starting would refuse, in the same
    // words: too many, and a creature with no number to set
    let (status, many) = get(
        "/api/v1/worlds/night/encounters/current?prepared=goblin_band&counts=goblins:4000000000",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{many}");
    assert_eq!(
        many["error"],
        "4000000000 is too many of `goblins`: a creature of an encounter makes from 0 to 100.",
        "{many}"
    );
    let (status, none) =
        get("/api/v1/worlds/night/encounters/current?prepared=goblin_band&counts=dragons:2").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{none}");
    assert!(
        none["error"]
            .as_str()
            .unwrap()
            .contains("no creature `dragons`"),
        "{none}"
    );

    let (status, outcome) = server
        .send_with(
            Some(&gm),
            "POST",
            "/api/v1/worlds/night/encounters/current",
            Some(json!({"start": true, "prepared": "goblin_rush", "leave_out": ["troll"]})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, everything) = get("/api/v1/worlds/night/entities").await;
    let names: Vec<&str> = everything["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"Goblin"), "{names:?}");
    assert!(!names.contains(&"Troll"), "{names:?}");
    let (_, listed) = get("/api/v1/worlds/night/encounters").await;
    assert_eq!(listed["encounters"][0]["started"], true);

    // What does not fit is refused, and a player is told no
    for body in [
        json!({"start": false, "prepared": "goblin_rush"}),
        json!({"start": true, "leave_out": ["troll"]}),
        json!({"start": true, "counts": {"goblins": 2}}),
    ] {
        let (status, _) = server
            .send_with(
                Some(&gm),
                "POST",
                "/api/v1/worlds/night/encounters/current",
                Some(body),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
    let player = server.token("night", false).unwrap();
    let (status, _) = server
        .send_with(
            Some(&player),
            "GET",
            "/api/v1/worlds/night/encounters",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}
