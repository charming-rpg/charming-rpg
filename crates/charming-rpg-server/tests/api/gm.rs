//! What the GM does to a world: edits, statuses, turns, commands and undo.

use super::*;

/// What something holds says what holds it, its slot or container by its
/// name in words, and an ability its kind's label, so the GM's world list
/// can group them (see The GM's table on the page in docs/page/gm-screen.md).
#[tokio::test]
async fn the_gm_list_says_what_holds_each_thing_and_its_kind_of_ability() {
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("vig", true).unwrap();
    // A rite the GM gives Ash, held by her in no slot or container
    let give =
        json!({ "kind": "create", "name": "Spare ward", "definition": "ward", "location": "ash" });
    let (status, made) = server
        .send_with(Some(&gm), "POST", "/api/v1/worlds/vig/edits", Some(give))
        .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    let (status, all) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/vig/entities", None)
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let rows = all["entities"].as_array().unwrap();
    let row = |key: &str| rows.iter().find(|e| e["key"] == key).unwrap().clone();
    let lantern = row("lantern");
    assert_eq!(lantern["holder"]["name"], "hand", "{lantern}");
    assert_eq!(lantern["holder"]["label"], "Hand", "{lantern}");
    assert!(lantern["holder"]["order"].is_u64(), "{lantern}");
    assert!(lantern.get("ability").is_none(), "{lantern}");
    let rite = rows
        .iter()
        .find(|e| e["name"] == "Spare ward")
        .unwrap_or_else(|| panic!("{all}"));
    assert_eq!(rite["ability"], "Rites", "{rite}");
    assert!(rite.get("holder").is_none(), "{rite}");
    // A place holds things in no slot or container, and is no ability
    let ash = row("ash");
    assert!(
        ash.get("holder").is_none() && ash.get("ability").is_none(),
        "{ash}"
    );
}

#[tokio::test]
async fn the_gm_can_see_the_whole_world_and_act_for_anything_in_it() {
    let server = server();
    server.create("gm", "gm_bonk", 0).await;
    let gm = server.token("gm", true).unwrap();
    let player = server.token("gm", false).unwrap();
    let path = "/api/v1/worlds/gm/entities";

    let (status, _) = server.send_with(Some(&player), "GET", path, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, all) = server.send_with(Some(&gm), "GET", path, None).await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let row = |key: &str| {
        let rows = all["entities"].as_array().unwrap();
        rows.iter().find(|e| e["key"] == key).unwrap().clone()
    };
    assert_eq!(row("uugh")["seat"], true);
    assert_eq!(row("rabbit")["seat"], false);
    assert_eq!(row("rabbit")["whereabouts"], "Outside");
    assert!(
        all["types"]
            .as_array()
            .unwrap()
            .contains(&json!("creature"))
    );
    assert!(
        all["definitions"]
            .as_array()
            .unwrap()
            .contains(&json!("stone"))
    );
    assert_eq!(all["turns"], false);
    // What Add a map... offers: the kinds of place with a map, and whether
    // the game's creatures see, so a new map may hide what they cannot
    assert_eq!(all["place_types"], json!(["place"]));
    assert_eq!(all["sees"], false);
    assert!(all["units"].is_string(), "{all}");

    let act = |seat: String| {
        Request::builder()
            .uri("/api/v1/worlds/gm/actions")
            .header("authorization", format!("Bearer {gm}"))
            .header("charming-character", seat)
            .body(Body::empty())
            .unwrap()
    };
    let by_key = server.router.clone().oneshot(act("rabbit".into()));
    assert_eq!(by_key.await.unwrap().status(), StatusCode::OK);
    let by_id = act(row("rabbit")["id"].to_string());
    let by_id = server.router.clone().oneshot(by_id);
    assert_eq!(by_id.await.unwrap().status(), StatusCode::OK);
    let nobody = server.router.clone().oneshot(act("nobody".into()));
    assert_eq!(nobody.await.unwrap().status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn views_can_be_listed_and_the_gms_are_kept_from_players() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), SECRETS).unwrap();
    std::fs::write(root.join("scenarios/sc/scenario.charmrpg"), SECRET_SCENARIO).unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let names = |list: Value| -> Vec<String> {
        let list = list.as_array().unwrap().iter();
        list.map(|v| v["name"].as_str().unwrap().to_string())
            .collect()
    };
    let path = "/api/v1/worlds/w/views";
    let (_, shown) = server
        .send_with(made["tokens"]["player"].as_str(), "GET", path, None)
        .await;
    assert_eq!(names(shown), ["play", "vault"]);
    let (_, shown) = server
        .send_with(made["tokens"]["gm"].as_str(), "GET", path, None)
        .await;
    assert_eq!(names(shown.clone()), ["play", "plans", "vault"]);
    assert_eq!(shown[2]["subject_type"], "vault");
    // A view says its label, or its name spoken
    assert_eq!(shown[1]["label"], "GM's plans", "{shown}");
    assert_eq!(shown[2]["label"], "Vault", "{shown}");

    // With a subject, only those which can show it.
    let gm = made["tokens"]["gm"].as_str();
    let (_, hero) = server
        .send_with(gm, "GET", "/api/v1/worlds/w/entities/hero", None)
        .await;
    let (_, shown) = server
        .send_with(gm, "GET", &format!("{path}?subject={}", hero["id"]), None)
        .await;
    assert_eq!(names(shown), ["play", "plans"]);
}

/// Things of one name in one place are given their number as data beside
/// the name, and the summary says which seat is the asker's, so the page
/// neither numbers them nor reads every seat (the review of the API).
#[tokio::test]
async fn things_of_one_name_are_numbered_as_data_and_the_summary_names_the_seat() {
    let server = server_with_token(content(), tempfile::tempdir().unwrap(), None);
    server.create("bonk", "morning_bonk", 0).await;
    let gm = server.token("bonk", true).unwrap();
    let player = server.token("bonk", false).unwrap();
    let path = "/api/v1/worlds/bonk/edits";
    for key in ["gnarl", "gnarl_again"] {
        let make = json!({
            "kind": "create", "key": key, "name": "Old Gnarl", "entity_type": "creature",
            "location": "cave", "values": {"STR": {"kind": "number", "value": "1"}, "INT": {"kind": "number", "value": "1"}, "BNK": {"kind": "number", "value": "1"}, "LIF": {"kind": "number", "value": "1"}, "DISTANCE": {"kind": "string", "value": "near"}},
        });
        let (_, outcome) = server.send_with(Some(&gm), "POST", path, Some(make)).await;
        assert_eq!(outcome["kind"], "accepted", "{outcome}");
    }
    let (_, listed) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk/entities", None)
        .await;
    let rows = listed["entities"].as_array().unwrap();
    let gnarls: Vec<&Value> = rows.iter().filter(|r| r["name"] == "Old Gnarl").collect();
    let numbers: Vec<&Value> = gnarls.iter().map(|r| &r["number"]).collect();
    assert_eq!(numbers, [&json!(1), &json!(2)], "{listed}");
    // The name stays as the world keeps it, and a thing of its own name has no number
    assert!(
        rows.iter()
            .filter(|r| r["name"] != "Old Gnarl")
            .all(|r| r.get("number").is_none())
    );

    // The seat the asker plays from, by the key the seats are listed by
    let (_, summary) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/bonk", None)
        .await;
    let (_, seats) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/bonk/seats", None)
        .await;
    let key = seats[0]["character"].as_str().unwrap();
    assert_eq!(summary["seat"], key, "{summary}");
    // As `player` is, it is the seat the request plays from, so a world with
    // one seat gives it to its GM too; the page asks players alone
    let (_, summary) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/bonk", None)
        .await;
    assert_eq!(summary["seat"], key, "{summary}");
}

#[tokio::test]
async fn the_gm_edits_the_world_and_a_new_entity_outlasts_a_restart_of_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let keep = dir.path().to_path_buf();
    let server = server_with_token(content(), dir, None);
    server.create("bonk", "morning_bonk", 0).await;
    let gm = server.token("bonk", true).unwrap();
    let player = server.token("bonk", false).unwrap();
    let path = "/api/v1/worlds/bonk/edits";
    let life = json!({
        "kind": "set", "entity": "rabbit", "attribute": "LIF",
        "value": {"kind": "number", "value": "1"}, "reason": "Limping",
    });

    let (status, _) = server
        .send_with(Some(&player), "POST", path, Some(life.clone()))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, outcome) = server.send_with(Some(&gm), "POST", path, Some(life)).await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted");

    let rabbit = "/api/v1/worlds/bonk/entities/rabbit";
    let (_, entity) = server.send_with(Some(&gm), "GET", rabbit, None).await;
    assert_eq!(
        entity["attributes"]["LIF"],
        json!({"kind": "number", "value": "1"})
    );

    let gnarl = json!({
        "kind": "create", "key": "gnarl", "name": "Old Gnarl", "entity_type": "creature",
        "description": "Gnarled, and older than the cave.", "location": "cave", "values": {"STR": {"kind": "number", "value": "1"}, "INT": {"kind": "number", "value": "1"}, "BNK": {"kind": "number", "value": "1"}, "LIF": {"kind": "number", "value": "1"}, "DISTANCE": {"kind": "string", "value": "near"}},
    });
    let (_, outcome) = server.send_with(Some(&gm), "POST", path, Some(gnarl)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    // An entity made from a definition says which, and one made from its
    // type alone says none
    let pebble = json!({"kind": "create", "key": "pebble", "name": "Pebble", "definition": "stone", "location": "cave"});
    let (_, outcome) = server
        .send_with(Some(&gm), "POST", path, Some(pebble))
        .await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let get = |key: &str| format!("/api/v1/worlds/bonk/entities/{key}");
    let (_, made) = server
        .send_with(Some(&gm), "GET", &get("pebble"), None)
        .await;
    assert_eq!(made["definition"], "stone", "{made}");
    let (_, made) = server
        .send_with(Some(&gm), "GET", &get("gnarl"), None)
        .await;
    assert!(made.get("definition").is_none(), "{made}");
    let remove = json!({"kind": "remove", "entity": "shell"});
    let (_, outcome) = server
        .send_with(Some(&gm), "POST", path, Some(remove))
        .await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");

    let no_one = json!({"kind": "remove", "entity": "nobody"});
    let (status, _) = server
        .send_with(Some(&gm), "POST", path, Some(no_one))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let bad = json!({"kind": "set", "entity": "rabbit", "attribute": "LIF", "value": {"kind": "string", "value": "x"}});
    let (status, outcome) = server.send_with(Some(&gm), "POST", path, Some(bad)).await;
    assert_eq!(
        (status, outcome["kind"].as_str()),
        (StatusCode::OK, Some("halted"))
    );

    // Read back from the world file, as a new server would, once this one
    // has stopped and let it go.
    let Server { router, dir, .. } = server;
    drop(router);
    let file = keep.join("worlds/bonk.db");
    let storage = charming_rpg_storage::SqliteStorage::open_file(&file).unwrap();
    let game = charming_rpg_engine::Game::resume(
        storage,
        Box::new(charming_rpg_engine::storage::FixedClock(0)),
    )
    .unwrap();
    let id = game.by_key("gnarl").unwrap();
    assert_eq!(game.name(id), "Old Gnarl");
    // What is seen there, as the `create` gave it, kept with the world
    let seen = game.world().entity(id).unwrap().description.clone();
    assert!(
        matches!(seen, Some(d) if matches!(&d.kind, charming_rpg_dsl::expr::ExprKind::String(t) if t == "Gnarled, and older than the cave.")),
    );
    assert!(game.by_key("shell").is_none());
    assert!(game.world().time.next_entity > id.0);
    drop(dir);
}

#[tokio::test]
async fn the_gm_runs_turns_over_the_api() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), IN_TURNS).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        IN_TURNS_SCENARIO,
    )
    .unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = "/api/v1/worlds/w";
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_eq!(summary["turns"], Value::Null);

    let encounter = format!("{path}/encounters/current");
    let start = Some(json!({"start": true}));
    let (status, _) = server
        .send_with(Some(player), "POST", &encounter, start.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, started) = server.send_with(Some(gm), "POST", &encounter, start).await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_eq!(summary["turns"]["order"].as_array().unwrap().len(), 2);

    let turn = format!("{path}/turn");
    let end = Some(json!({"kind": "end"}));
    let rules = Some(json!({"kind": "rules"}));
    let (status, _) = server.send_with(Some(player), "POST", &turn, rules).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "the rules are the GM's");

    // Whoever is first, the GM moves it on, and it comes round.
    let first = summary["turns"]["who"].clone();
    let (status, _) = server.send_with(Some(gm), "POST", &turn, end.clone()).await;
    assert_eq!(status, StatusCode::OK);
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_ne!(summary["turns"]["who"], first);

    // The GM can act for a creature, which is no seat of anyone's.
    let request = Request::builder()
        .method("POST")
        .uri(format!("{path}/actions"))
        .header("authorization", format!("Bearer {gm}"))
        .header("content-type", "application/json")
        .header("charming-character", "rat")
        .body(Body::from(json!({"action": "poke"}).to_string()))
        .unwrap();
    let answer = server.router.clone().oneshot(request).await.unwrap();
    assert_eq!(answer.status(), StatusCode::OK);
    let (_, page) = server
        .send_with(
            Some(gm),
            "GET",
            &format!("{path}/timeline?limit=1000"),
            None,
        )
        .await;
    let rat = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "action")
        .unwrap();
    assert_eq!(rat["actor"], "GM");

    let (status, _) = server
        .send_with(Some(gm), "POST", &encounter, Some(json!({"start": false})))
        .await;
    assert_eq!(status, StatusCode::OK);
}

const WITH_FORMS: &str = r#"
system "s" {
  name    = "S"
  version = "1"

  turns {
    mode    = "encounter"
    from    = being
    actions = 0
    roll "initiative" {
      dice = "1d20"
    }
  }
}
entity_type "place" {}
entity_type "being" {
  attribute "HP" {
    type    = number
    default = 5
  }
}
entity_type "lurker" {
  extends = being
  visible = false
}
action "poke" {
  label = "Poke"
  actor = being
}
sheet "being" {
  subject_type = being
  line {
    track {
      value   = subject.HP
      max     = 10
      visible = false
    }
    row "slot" {
      label = "Slot"
      value = place.slot
      when  = place.name == "turns"
    }
  }
  card {
    row "actor" {
      label = "Seen by"
      value = place.actor.name
    }
  }
  page "main" {
    label = "Main"
    group "g" {
      row {
        value = subject.HP
      }
    }
  }
}
"#;

const WITH_FORMS_SCENARIO: &str = r#"
scenario "sc" {
  name   = "Sc"
  system = s
  gm     = "manual"
  player = hero
}
entity "room" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = room
}
entity "rat" {
  type     = being
  name     = "Rat"
  location = room
}
entity "spy" {
  type     = lurker
  name     = "Spy"
  location = room
}
"#;

#[tokio::test]
async fn forms_are_given_for_each_place() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), WITH_FORMS).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        WITH_FORMS_SCENARIO,
    )
    .unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = "/api/v1/worlds/w";
    let kinds = |form: &Value| -> Vec<String> {
        form["parts"]
            .as_array()
            .map(|p| {
                p.iter()
                    .map(|p| p["kind"].as_str().unwrap().to_string())
                    .collect()
            })
            .unwrap_or_default()
    };

    // A list: the GM sees the hit points, the player not; the spy is the
    // GM's alone.
    let list = format!("{path}/forms/list?entities=hero,rat,spy");
    let (status, gms) = server.send_with(Some(gm), "GET", &list, None).await;
    assert_eq!(status, StatusCode::OK, "{gms}");
    let forms = gms["forms"].as_array().unwrap();
    assert_eq!(forms.len(), 3);
    assert_eq!(forms[0]["place"], json!({"name": "list"}));
    assert_eq!(
        (forms[0]["form"].as_str(), forms[0]["drawn"].as_str()),
        (Some("line"), Some("line"))
    );
    assert_eq!(kinds(&forms[0]), ["track"]);
    let (_, theirs) = server.send_with(Some(player), "GET", &list, None).await;
    let forms = theirs["forms"].as_array().unwrap();
    let titles: Vec<&str> = forms.iter().map(|f| f["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Hero", "Rat"]);
    assert!(kinds(&forms[0]).is_empty());
    // The GM, seeing as the player's character, as a table display does,
    // is given what the player is; a player cannot ask so.
    let as_hero = format!("{list}&as=hero");
    let (status, seen) = server.send_with(Some(gm), "GET", &as_hero, None).await;
    assert_eq!(status, StatusCode::OK, "{seen}");
    let forms = seen["forms"].as_array().unwrap();
    let titles: Vec<&str> = forms.iter().map(|f| f["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Hero", "Rat"]);
    assert!(kinds(&forms[0]).is_empty());
    let (status, _) = server.send_with(Some(player), "GET", &as_hero, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The turn order: a line for each slot, which knows its slot.
    let turns = format!("{path}/forms/turns");
    let (_, none) = server.send_with(Some(gm), "GET", &turns, None).await;
    assert_eq!(none["forms"], json!([]));
    let encounter = format!("{path}/encounters/current");
    let (status, _) = server
        .send_with(Some(gm), "POST", &encounter, Some(json!({"start": true})))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, gms) = server.send_with(Some(gm), "GET", &turns, None).await;
    let forms = gms["forms"].as_array().unwrap();
    assert_eq!(forms.len(), 3);
    assert_eq!(forms[0]["place"]["up"], true);
    assert_eq!(forms[1]["place"]["next"], true);
    assert!(
        forms[2]["place"]["initiative"].is_string(),
        "exact, as text"
    );
    assert_eq!(forms[2]["parts"][1]["value"]["text"], "2");
    let (_, theirs) = server.send_with(Some(player), "GET", &turns, None).await;
    assert_eq!(theirs["forms"].as_array().unwrap().len(), 2);

    // Pointing at a token: the player acts as their character.
    let hover = format!("{path}/forms/hover?entities=rat");
    let (_, theirs) = server.send_with(Some(player), "GET", &hover, None).await;
    let card = &theirs["forms"][0];
    assert_eq!(card["form"], "card");
    assert_eq!(card["parts"][0]["value"]["text"], "Hero");
    let explain = format!(
        "{path}/entities/rat/sheet/being/explain/card/actor?place=target&actor=rat&action=poke"
    );
    let (status, e) = server.send_with(Some(player), "GET", &explain, None).await;
    assert_eq!(status, StatusCode::OK, "{e}");
    assert_eq!(e["value"], "Rat");

    // What is not there is said so.
    for (uri, want) in [
        (
            format!("{path}/forms/nowhere?entities=rat"),
            StatusCode::NOT_FOUND,
        ),
        // The maker's place is of definitions, which a world does not draw
        (
            format!("{path}/forms/option?entities=rat"),
            StatusCode::NOT_FOUND,
        ),
        (
            format!("{path}/forms/turns?entities=rat"),
            StatusCode::BAD_REQUEST,
        ),
        (
            format!("{path}/forms/target?entities=rat&action=fly"),
            StatusCode::BAD_REQUEST,
        ),
        (
            format!("{path}/forms/hover?entities=rat&actor=spy"),
            StatusCode::BAD_REQUEST,
        ),
        (
            format!("{path}/forms/list?entities={}", vec!["rat"; 201].join(",")),
            StatusCode::BAD_REQUEST,
        ),
    ] {
        let (status, answer) = server.send_with(Some(player), "GET", &uri, None).await;
        assert_eq!(status, want, "{uri}: {answer}");
    }
}

#[tokio::test]
async fn the_gm_says_who_takes_part_and_moves_the_order() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), IN_TURNS).unwrap();
    let scenario = format!(
        "{IN_TURNS_SCENARIO}entity \"den\" {{\n  type = place\n}}\nentity \"wolf\" {{\n  type     = being\n  location = den\n}}\n"
    );
    std::fs::write(root.join("scenarios/sc/scenario.charmrpg"), scenario).unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = "/api/v1/worlds/w";
    let encounter = format!("{path}/encounters/current");
    let id = |summary: &Value, key: &str| {
        summary["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["key"] == key)
            .unwrap()["id"]
            .clone()
    };
    let (_, all) = server
        .send_with(Some(gm), "GET", &format!("{path}/entities"), None)
        .await;
    let (hero, rat, wolf) = (id(&all, "hero"), id(&all, "rat"), id(&all, "wolf"));

    let (status, part) = server.send_with(Some(gm), "GET", &encounter, None).await;
    assert_eq!(status, StatusCode::OK, "{part}");
    assert_eq!(part["could"], json!([hero, rat, wolf]));
    assert_eq!(part["ticked"], json!([hero, rat]));
    let (status, _) = server
        .send_with(Some(player), "GET", &encounter, None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let start = Some(json!({"start": true, "with": ["hero", "wolf"]}));
    let (_, started) = server.send_with(Some(gm), "POST", &encounter, start).await;
    assert_eq!(started["kind"], "accepted", "{started}");
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_eq!(summary["turns"]["participants"], json!([hero, wolf]));

    let join = Some(json!({"join": "rat"}));
    let (_, joined) = server.send_with(Some(gm), "POST", &encounter, join).await;
    assert_eq!(joined["kind"], "accepted", "{joined}");
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_eq!(summary["turns"]["participants"], json!([hero, rat, wolf]));
    let slots = summary["turns"]["slots"].as_array().unwrap().clone();
    assert_eq!(slots.len(), 3);

    let turn = format!("{path}/turn");
    let last = slots[2].clone();
    let first = slots[0].clone();
    let moving = Some(json!({"kind": "move", "slot": last, "before": first}));
    let (status, _) = server
        .send_with(Some(player), "POST", &turn, moving.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, moved) = server.send_with(Some(gm), "POST", &turn, moving).await;
    assert_eq!(moved["kind"], "accepted", "{moved}");
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_eq!(summary["turns"]["slots"][0], last);

    // The GM brings the second slot up now, and only the GM can
    let second = summary["turns"]["slots"][1].clone();
    let now = Some(json!({"kind": "now", "slot": second}));
    let (status, _) = server
        .send_with(Some(player), "POST", &turn, now.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, brought) = server.send_with(Some(gm), "POST", &turn, now).await;
    assert_eq!(brought["kind"], "accepted", "{brought}");
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    let current = summary["turns"]["current"].as_u64().unwrap() as usize;
    assert_eq!(summary["turns"]["slots"][current], second, "{summary}");

    let leave = Some(json!({"leave": "wolf"}));
    let (_, left) = server.send_with(Some(gm), "POST", &encounter, leave).await;
    assert_eq!(left["kind"], "accepted", "{left}");
    let both = Some(json!({"join": "wolf", "leave": "rat"}));
    let (status, _) = server.send_with(Some(gm), "POST", &encounter, both).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn the_gm_undoes_what_happened_over_the_api() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), IN_TURNS).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        IN_TURNS_SCENARIO,
    )
    .unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = "/api/v1/worlds/w";
    let undo = format!("{path}/undo");
    let (_, list) = server.send_with(Some(gm), "GET", &undo, None).await;
    assert_eq!(list["undo"], json!([]));

    let encounter = format!("{path}/encounters/current");
    let start = Some(json!({"start": true}));
    let (_, started) = server.send_with(Some(gm), "POST", &encounter, start).await;
    assert_eq!(started["kind"], "accepted", "{started}");
    let (_, list) = server.send_with(Some(gm), "GET", &undo, None).await;
    assert_eq!(list["undo"][0]["what"], "starting an Encounter", "{list}");
    let tick = list["undo"][0]["tick"].clone();

    let (status, _) = server.send_with(Some(player), "GET", &undo, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let back = Some(json!({"to": tick}));
    let (status, _) = server
        .send_with(Some(player), "POST", &undo, back.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, undone) = server
        .send_with(Some(gm), "POST", &undo, back.clone())
        .await;
    assert_eq!(undone["kind"], "accepted", "{undone}");
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_eq!(summary["turns"], Value::Null);
    let (_, again) = server.send_with(Some(gm), "POST", &undo, back).await;
    assert_eq!(again["kind"], "rejected", "{again}");
}

/// The GM decides the latest roll over the API: its tick is undone, the
/// decision recorded, and the action taken again with it (see Deciding a roll
/// in docs/engine/gm.md).
#[tokio::test]
async fn the_gm_decides_the_latest_roll_over_the_api() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    for label in [
        "Wake up",
        "Go to Outside",
        "Pick up Stone",
        "Throw Stone at Rabbit",
    ] {
        server.take("bonk", label).await;
    }
    let gm = server.token("bonk", true).unwrap();
    let player = server.token("bonk", false).unwrap();
    let roll = server
        .timeline("bonk")
        .await
        .into_iter()
        .find(|e| e["kind"] == "roll")
        .unwrap();
    let was = roll["record"]["succeeded"].as_bool();
    assert!(was.is_some(), "{roll}");
    let path = format!("/api/v1/worlds/bonk/rolls/{}/decide", roll["id"]);
    let (status, _) = server.send_with(Some(&player), "GET", &path, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, offer) = server.send_with(Some(&gm), "GET", &path, None).await;
    assert_eq!(offer["can"], true, "{offer}");
    // A graded roll takes a grade, the first of the other outcome
    let grade = offer["grades"]
        .as_array()
        .and_then(|g| {
            g.iter()
                .find(|g| Some(g["succeeds"].as_bool().unwrap()) != was)
        })
        .map(|g| g["grade"].clone());
    let wanted = Some(match grade {
        Some(grade) => json!({ "grade": grade }),
        None => json!({ "succeeded": was != Some(true) }),
    });
    let (_, done) = server.send_with(Some(&gm), "POST", &path, wanted).await;
    assert_eq!(done["kind"], "accepted", "{done}");
    let timeline = server.timeline("bonk").await;
    let kinds: Vec<&str> = timeline
        .iter()
        .filter_map(|e| e["kind"].as_str())
        .filter(|k| ["undone", "roll_decided", "roll"].contains(k))
        .collect();
    assert_eq!(kinds, ["roll", "undone", "roll_decided", "roll"]);
    // The first roll is no longer the latest, and says why
    let (_, offer) = server.send_with(Some(&gm), "GET", &path, None).await;
    assert_eq!(offer["can"], false, "{offer}");
}

/// An undo which says what the last entry was is refused once the world has
/// moved, and undoes nothing.
#[tokio::test]
async fn an_undo_which_expects_the_world_as_it_was_is_refused_once_it_moved() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), IN_TURNS).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        IN_TURNS_SCENARIO,
    )
    .unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = "/api/v1/worlds/w";
    let undo = format!("{path}/undo");
    let (_, before) = server.send_with(Some(gm), "GET", &undo, None).await;
    let seen = before["last_entry"].clone();
    assert!(seen.is_u64(), "{before}");

    let encounter = format!("{path}/encounters/current");
    let start = Some(json!({"start": true}));
    let (_, started) = server.send_with(Some(gm), "POST", &encounter, start).await;
    assert_eq!(started["kind"], "accepted", "{started}");
    let (_, list) = server.send_with(Some(gm), "GET", &undo, None).await;
    let tick = list["undo"][0]["tick"].clone();
    assert_ne!(list["last_entry"], seen, "{list}");

    let stale = Some(json!({"to": tick, "expect": seen}));
    let (status, refused) = server.send_with(Some(gm), "POST", &undo, stale).await;
    assert_eq!(status, StatusCode::CONFLICT, "{refused}");
    assert!(
        refused["error"].as_str().unwrap().contains("moved on"),
        "{refused}"
    );
    let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
    assert_ne!(summary["turns"], Value::Null, "nothing was undone");

    let fresh = Some(json!({"to": tick, "expect": list["last_entry"]}));
    let (status, undone) = server.send_with(Some(gm), "POST", &undo, fresh).await;
    assert_eq!(status, StatusCode::OK, "{undone}");
    assert_eq!(undone["kind"], "accepted", "{undone}");
}

#[tokio::test]
async fn each_member_keeps_a_layout_of_windows_outside_the_game() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), IN_TURNS).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        IN_TURNS_SCENARIO,
    )
    .unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let layout = "/api/v1/worlds/w/layout";
    let (status, kept) = server.send_with(Some(gm), "GET", layout, None).await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!(kept, json!({}));

    let windows = json!({"windows": [
        {"columns": [["world"], ["chosen"], ["party", "time", "log"]]},
        {"columns": [["map"]], "map": 3},
        {"columns": [["turns", "log"]]}
    ]});
    let (status, kept) = server
        .send_with(Some(gm), "PUT", layout, Some(windows.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    let (_, kept) = server.send_with(Some(gm), "GET", layout, None).await;
    assert_eq!(kept["layout"], windows);
    // Each member's own: the player has none.
    let (_, theirs) = server.send_with(Some(player), "GET", layout, None).await;
    assert_eq!(theirs, json!({}));

    // Off the Timeline, and kept through a restart.
    let (_, summary) = server
        .send_with(Some(gm), "GET", "/api/v1/worlds/w", None)
        .await;
    assert_eq!(summary["tick"], 0, "{summary}");
    let (_, restarted) = server
        .send_with(Some(gm), "POST", "/api/v1/worlds/w/restart", None)
        .await;
    assert_eq!(restarted["chapter"], 1, "{restarted}");
    let (_, kept) = server.send_with(Some(gm), "GET", layout, None).await;
    assert_eq!(kept["layout"], windows);

    // A panel the page does not have, an empty column, or too much, is
    // refused, and says why.
    let wrong = json!({"windows": [{"columns": [["cards"]]}]});
    let (status, said) = server.send_with(Some(gm), "PUT", layout, Some(wrong)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"].as_str().unwrap().contains("no panel `cards`"),
        "{said}"
    );
    let empty = json!({"windows": [{"columns": [[]]}]});
    let (status, _) = server.send_with(Some(gm), "PUT", layout, Some(empty)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let many: Vec<Value> = (0..200)
        .map(|_| json!({"columns": [["map"]], "map": 1}))
        .collect();
    let (status, said) = server
        .send_with(Some(gm), "PUT", layout, Some(json!({"windows": many})))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"].as_str().unwrap().contains("4096 bytes"),
        "{said}"
    );
    let (_, kept) = server.send_with(Some(gm), "GET", layout, None).await;
    assert_eq!(kept["layout"], windows);
}

#[tokio::test]
async fn the_gm_runs_a_command_on_a_selection() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    let system = IN_TURNS.replace(
        "entity_type \"being\" {}",
        "entity_type \"being\" {\n  attribute \"HITS\" {\n    type    = number\n    default = 0\n  }\n}\ncommand \"knock\" {\n  label = \"Knock\"\n  for   = being\n  param \"times\" {\n    type  = number\n    label = \"How often\"\n  }\n  effect \"change\" {\n    attribute = self.HITS\n    by        = param.times\n  }\n}",
    );
    std::fs::write(root.join("systems/s/system.charmrpg"), system).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        IN_TURNS_SCENARIO,
    )
    .unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = "/api/v1/worlds/w";

    let list = format!("{path}/commands");
    let (status, _) = server.send_with(Some(player), "GET", &list, None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, offered) = server.send_with(Some(gm), "GET", &list, None).await;
    assert_eq!(offered["commands"][0]["command"], "knock", "{offered}");
    assert_eq!(offered["commands"][0]["params"][0]["label"], "How often");
    assert_eq!(offered["commands"][0]["params"][0]["kind"], "number");

    let run = format!("{path}/commands");
    let knock = json!({"command": "knock", "on": ["hero", "rat", "room"], "values": {"times": {"kind": "number", "value": "2"}}});
    let (status, _) = server
        .send_with(Some(player), "POST", &run, Some(knock.clone()))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, ran) = server.send_with(Some(gm), "POST", &run, Some(knock)).await;
    assert_eq!(status, StatusCode::OK, "{ran}");
    assert_eq!(ran["kind"], "accepted", "{ran}");
    assert_eq!(ran["left_out"].as_array().unwrap().len(), 1, "the room");
    let (_, hero) = server
        .send_with(Some(gm), "GET", &format!("{path}/entities/hero"), None)
        .await;
    assert!(hero.to_string().contains("\"HITS\""), "{hero}");
    let none = json!({"command": "knock", "on": ["hero"]});
    let (_, refused) = server.send_with(Some(gm), "POST", &run, Some(none)).await;
    assert_eq!(refused["kind"], "rejected", "{refused}");
    assert_eq!(refused["reason"], "How often needs a value.");
}

#[tokio::test]
async fn the_gm_gives_and_allows_actions_out_of_turn() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), IN_TURNS).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        IN_TURNS_SCENARIO,
    )
    .unwrap();
    let server = server_with_token(root, dir, None);
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (_, made) = server
        .send_with(None, "POST", "/api/v1/worlds", Some(body))
        .await;
    let player = made["tokens"]["player"].as_str().unwrap();
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let path = "/api/v1/worlds/w";
    let start = Some(json!({"start": true}));
    server
        .send_with(
            Some(gm),
            "POST",
            &format!("{path}/encounters/current"),
            start,
        )
        .await;
    let turn = format!("{path}/turn");
    let (_, summary) = server.send_with(Some(player), "GET", path, None).await;
    let hero = summary["player"].clone();
    // Until it is the rat's turn.
    for _ in 0..3 {
        let (_, summary) = server.send_with(Some(gm), "GET", path, None).await;
        if !summary["turns"]["who"].as_array().unwrap().contains(&hero) {
            break;
        }
        server
            .send_with(Some(gm), "POST", &turn, Some(json!({"kind": "end"})))
            .await;
    }
    let poke = Some(json!({"action": "poke"}));
    let actions = format!("{path}/actions");
    let (_, refused) = server
        .send_with(Some(player), "POST", &actions, poke.clone())
        .await;
    assert_eq!(refused["kind"], "rejected", "{refused}");

    // A player is told nothing of what the GM can give or allow.
    let (status, theirs) = server.send_with(Some(player), "GET", &turn, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(theirs["refused"], json!([]), "{theirs}");
    let (_, help) = server.send_with(Some(gm), "GET", &turn, None).await;
    assert_eq!(help["refused"][0]["what"], "Poke, by hero", "{help}");
    let entry = help["refused"][0]["entry"].clone();
    let allow = Some(json!({"kind": "allow", "entry": entry}));
    let (status, _) = server
        .send_with(Some(player), "POST", &turn, allow.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, allowed) = server.send_with(Some(gm), "POST", &turn, allow).await;
    assert_eq!(allowed["kind"], "accepted", "{allowed}");

    let give = Some(json!({"kind": "give", "to": "hero"}));
    let (_, given) = server.send_with(Some(gm), "POST", &turn, give).await;
    assert_eq!(given["kind"], "accepted", "{given}");
    let (_, help) = server.send_with(Some(gm), "GET", &turn, None).await;
    assert_eq!(help["given"], json!([hero]));
    let (_, took) = server.send_with(Some(player), "POST", &actions, poke).await;
    assert_eq!(took["kind"], "accepted", "{took}");
}

#[tokio::test]
async fn a_player_follows_what_their_seat_plays_and_can_only_watch_with_nothing() {
    let server = server();
    server.create("haunt", "morning_bonk", 0).await;
    let gm = server.token("haunt", true).unwrap();
    let player = server.token("haunt", false).unwrap();
    let edit = "/api/v1/worlds/haunt/edits";
    let summary = "/api/v1/worlds/haunt";
    let seats = "/api/v1/worlds/haunt/seats";
    let (_, before) = server.send_with(Some(&player), "GET", summary, None).await;
    assert_eq!(before["watching"], false);
    let own = before["player"].clone();

    let play = json!({ "kind": "play", "seat": "uugh", "entity": "rabbit" });
    let (_, outcome) = server.send_with(Some(&gm), "POST", edit, Some(play)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, now) = server.send_with(Some(&player), "GET", summary, None).await;
    assert_ne!(now["player"], own);
    let (_, list) = server.send_with(Some(&player), "GET", seats, None).await;
    assert_eq!(list[0]["character"], "uugh");
    assert_eq!(list[0]["playing"], "Rabbit");

    let end = json!({ "kind": "end_play", "seat": "uugh" });
    server
        .send_with(Some(&gm), "POST", edit, Some(end.clone()))
        .await;
    let nothing = json!({ "kind": "play", "seat": "uugh" });
    server
        .send_with(Some(&gm), "POST", edit, Some(nothing))
        .await;
    let (_, now) = server.send_with(Some(&player), "GET", summary, None).await;
    assert_eq!(now["watching"], true);
    assert_eq!(now["player"], own);
    let actions = "/api/v1/worlds/haunt/actions";
    let (_, offered) = server.send_with(Some(&player), "GET", actions, None).await;
    assert_eq!(offered["actions"], json!([]));
    let wait = json!({ "action": "wait", "inputs": {} });
    let (status, said) = server
        .send_with(Some(&player), "POST", actions, Some(wait))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");

    server.send_with(Some(&gm), "POST", edit, Some(end)).await;
    let (_, back) = server.send_with(Some(&player), "GET", summary, None).await;
    assert_eq!(back["watching"], false);
    assert_eq!(back["player"], own);
}

/// A status the GM starts may end with a turn of its target, in a game with
/// turns, and it is said why not in one without.
#[tokio::test]
async fn the_gm_starts_a_status_which_ends_with_a_turn() {
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let gm = server.token("vig", true).unwrap();
    let path = "/api/v1/worlds/vig/edits";
    let start = json!({ "kind": "start_status", "entity": "ash", "status": "sapped", "until": "next_turn_end" });
    let (status, outcome) = server.send_with(Some(&gm), "POST", path, Some(start)).await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, ash) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/vig/entities/ash", None)
        .await;
    assert_eq!(ash["effects"][0]["status"], "sapped");
    // From whoever the GM says, by key or id, who must be in the world
    let from = |who: &str| json!({ "kind": "start_status", "entity": "bryn", "status": "sapped", "source": who });
    let (_, outcome) = server
        .send_with(Some(&gm), "POST", path, Some(from("ash")))
        .await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (status, _) = server
        .send_with(Some(&gm), "POST", path, Some(from("nobody_here")))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Anything but a turn's start or end is refused
    let odd =
        json!({ "kind": "start_status", "entity": "bryn", "status": "sapped", "until": "dawn" });
    let (status, _) = server.send_with(Some(&gm), "POST", path, Some(odd)).await;
    assert_ne!(status, StatusCode::OK);

    server.create("wool", "woolly_morning", 0).await;
    let gm = server.token("wool", true).unwrap();
    let start =
        json!({ "kind": "start_status", "entity": "uugh", "status": "sheep", "until": "turn_end" });
    let (_, outcome) = server
        .send_with(Some(&gm), "POST", "/api/v1/worlds/wool/edits", Some(start))
        .await;
    assert_eq!(outcome["kind"], "halted", "{outcome}");
    assert!(
        outcome["reason"]
            .as_str()
            .unwrap()
            .contains("this game has no turns"),
        "{outcome}"
    );
}

#[tokio::test]
async fn the_gm_sees_what_is_sustained_and_can_end_it() {
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let gm = server.token("vig", true).unwrap();
    // The GM steps in for Ash, at any time.
    let request = Request::builder()
        .method("POST")
        .uri("/api/v1/worlds/vig/actions")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {gm}"))
        .header("charming-character", "ash")
        .body(Body::from(json!({ "action": "bless" }).to_string()))
        .unwrap();
    let response = server.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let (_, ash) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/vig/entities/ash", None)
        .await;
    assert_eq!(
        ash["sustaining"][0]["text"], "Concentrating: Blessed (2 targets)",
        "{ash}"
    );
    let (_, bryn) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/vig/entities/bryn", None)
        .await;
    assert_eq!(bryn["effects"][0]["status"], "blessed", "{bryn}");
    assert_eq!(
        bryn["effects"][0]["description"],
        "+2 to attacks, while Ash concentrates."
    );

    let end = json!({ "kind": "end_sustain", "instance": ash["sustaining"][0]["instance"] });
    let (status, outcome) = server
        .send_with(Some(&gm), "POST", "/api/v1/worlds/vig/edits", Some(end))
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, bryn) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/vig/entities/bryn", None)
        .await;
    assert_eq!(bryn["effects"], json!([]));
}

#[tokio::test]
async fn a_note_is_kept_as_plain_text_and_markup_is_refused_saying_why() {
    // What a player writes is held to plain text however it is sent, as
    // another client may not show it as text (see Notes in docs/engine/sheets.md)
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let player = server.token("vig", false).unwrap();
    let write = |value: &str| {
        Request::builder()
            .method("PUT")
            .uri("/api/v1/worlds/vig/entities/ash/attributes/NOTES")
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {player}"))
            .header("charming-character", "ash")
            .body(Body::from(json!({ "value": value }).to_string()))
            .unwrap()
    };
    let sent = |value: &str| {
        let request = write(value);
        let router = server.router.clone();
        async move {
            let response = router.oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (status, support::answer(&bytes))
        }
    };

    let (status, said) = sent("Bryn owes me <b>ten</b> gold").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert_eq!(
        said["error"],
        "Notes is plain text, and `<b` would read as markup, which is not kept. Put a space after the `<`, or leave it out."
    );
    let (status, said) = sent(&"x".repeat(20_001)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert_eq!(
        said["error"],
        "Notes can be at most 20000 characters, and this is 20001."
    );

    let (status, said) = sent("Watch the door.\r\nHP < 5").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["kind"], "accepted", "{said}");
    // The same again, as it is kept, changes nothing (see Reading changes
    // nothing in docs/API.md)
    let before = server.timeline("vig").await;
    let (status, said) = sent("Watch the door.\r\nHP < 5").await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["kind"], "accepted", "{said}");
    assert_eq!(server.timeline("vig").await, before);

    // Another's notes the game refuses, which is an outcome, not an HTTP
    // error (see How answers look in docs/API.md)
    let request = Request::builder()
        .method("PUT")
        .uri("/api/v1/worlds/vig/entities/bryn/attributes/NOTES")
        .header("content-type", "application/json")
        .header("authorization", format!("Bearer {player}"))
        .header("charming-character", "ash")
        .body(Body::from(json!({ "value": "Mine now" }).to_string()))
        .unwrap();
    let response = server.router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let said = support::answer(&bytes);
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(
        said,
        json!({"kind": "rejected", "reason": "Only its player and the GM can write that."})
    );
    let gm = server.token("vig", true).unwrap();
    let (_, ash) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/vig/entities/ash", None)
        .await;
    assert_eq!(
        ash["attributes"]["NOTES"]["value"], "Watch the door.\nHP < 5",
        "{ash}"
    );
}

#[tokio::test]
async fn the_gm_starts_and_ends_a_status_and_a_view_shows_it() {
    let server = server();
    server.create("wool", "woolly_morning", 0).await;
    let gm = server.token("wool", true).unwrap();
    let path = "/api/v1/worlds/wool/edits";
    let start = json!({ "kind": "start_status", "entity": "uugh", "status": "sheep", "lasts": 4 });
    let (status, outcome) = server.send_with(Some(&gm), "POST", path, Some(start)).await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");

    let uugh = "/api/v1/worlds/wool/entities/uugh";
    let (_, state) = server.send_with(Some(&gm), "GET", uugh, None).await;
    assert_eq!(state["effects"][0]["status"], "sheep");
    assert_eq!(state["effects"][0]["left"], 4);
    assert_eq!(state["effects"][0]["stored"]["LIF"]["value"], "3");
    assert_eq!(state["can_have"][0]["label"], "Sheep");
    assert_eq!(state["attributes"]["LIF"]["value"], "5");

    let view = server
        .get("/api/v1/worlds/wool/views/character_sheet")
        .await;
    let panel = &view["panels"][0];
    assert_eq!(panel["effects"][0]["label"], "Sheep");
    assert_eq!(panel["effects"][0]["unit"], "round");
    let rows = panel["rows"].as_array().unwrap();
    let life = rows.iter().find(|r| r["label"] == "Life").unwrap();
    assert_eq!(life["value"], "3");
    assert_eq!(life["underlying"], "5");

    let end = json!({ "kind": "end_status", "entity": "uugh", "status": "sheep" });
    let (status, _) = server.send_with(Some(&gm), "POST", path, Some(end)).await;
    assert_eq!(status, StatusCode::OK);
    let (_, state) = server.send_with(Some(&gm), "GET", uugh, None).await;
    assert_eq!(state["effects"], json!([]));
}

#[tokio::test]
async fn the_gm_switches_their_mode_and_hands_a_creature_to_the_rules() {
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let gm = server.token("vig", true).unwrap();
    let path = "/api/v1/worlds/vig";
    let edit = format!("{path}/edits");

    let manual = json!({"kind": "gm", "mode": "manual", "reason": "a scene"});
    let (_, switched) = server
        .send_with(Some(&gm), "POST", &edit, Some(manual.clone()))
        .await;
    assert_eq!(switched["kind"], "accepted", "{switched}");
    let (_, summary) = server.send_with(Some(&gm), "GET", path, None).await;
    assert_eq!(summary["gm"], "manual");
    let (_, again) = server
        .send_with(Some(&gm), "POST", &edit, Some(manual))
        .await;
    assert_eq!(again["reason"], "The GM is already manual.", "{again}");

    let hand = json!({"kind": "rules_play", "entity": "ghoul", "on": true});
    let (_, handed) = server.send_with(Some(&gm), "POST", &edit, Some(hand)).await;
    assert_eq!(handed["kind"], "accepted", "{handed}");
    let (_, summary) = server.send_with(Some(&gm), "GET", path, None).await;
    assert_eq!(
        summary["rules_play"].as_array().unwrap().len(),
        1,
        "{summary}"
    );
}

#[tokio::test]
async fn a_seat_says_what_its_character_is_in_the_games_own_words() {
    let server = server();
    let body = json!({ "id": "dashing", "system": "kinetic_campus", "scenario": "campus_dash", "seed": "7" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let seats = server.get("/api/v1/worlds/dashing/seats").await;
    let said: Vec<&str> = seats
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["summary"].as_str())
        .collect();
    assert!(!said.is_empty(), "no seat has a summary: {seats}");
    // A game whose sheet has no summary says nothing, not an empty one
    server.create("plain", "morning_bonk", 0).await;
    let seats = server.get("/api/v1/worlds/plain/seats").await;
    assert!(
        seats
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.get("summary").is_none()),
        "{seats}"
    );
}

/// The GM sets a seat aside and brings it back, and adds one, by edits: a
/// seat set aside stays in the seats, says so, and its player can only
/// watch (see Seats in docs/engine/seats.md).
#[tokio::test]
async fn the_gm_sets_a_seat_aside_and_adds_one() {
    let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web-tests/content");
    let server = server_with(content, tempfile::tempdir().unwrap());
    let body = json!({ "id": "night", "system": "duel", "scenario": "duel_night", "seed": "0" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    server.remember(&made);
    let gm = server.token("night", true).unwrap();
    let player = server.token("night", false).unwrap();
    let edits = "/api/v1/worlds/night/edits";
    let aside = json!({"kind": "seat", "entity": "red", "change": "aside"});
    let (status, outcome) = server
        .send_with(Some(&gm), "POST", edits, Some(aside))
        .await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, seats) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/seats", None)
        .await;
    assert_eq!(seats[0]["character"], "red", "{seats}");
    assert_eq!(seats[0]["aside"], true, "{seats}");
    assert_eq!(seats[1].get("aside"), None, "{seats}");
    let (_, summary) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night", None)
        .await;
    let red = seats[0]["id"].clone();
    assert_eq!(summary["aside"], json!([red]), "{summary}");
    // Red's player keeps the seat, and can only watch: a player's token
    // plays the first free seat, Red's
    let (_, summary) = server
        .send_with(Some(&player), "GET", "/api/v1/worlds/night", None)
        .await;
    assert_eq!(summary["player"], red, "{summary}");
    assert_eq!(summary["watching"], true, "{summary}");

    let back = json!({"kind": "seat", "entity": "red", "change": "back"});
    let (_, outcome) = server.send_with(Some(&gm), "POST", edits, Some(back)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let again = json!({"kind": "seat", "entity": "red", "change": "back"});
    let (_, outcome) = server
        .send_with(Some(&gm), "POST", edits, Some(again))
        .await;
    assert_eq!(outcome["kind"], "halted", "{outcome}");
    assert!(
        outcome["reason"]
            .as_str()
            .unwrap()
            .contains("Red is not set aside"),
        "{outcome}"
    );

    // A new seat, named, of the seats' type, after the others
    let add = json!({"kind": "seat", "change": "add", "name": "Green Knight"});
    let (_, outcome) = server.send_with(Some(&gm), "POST", edits, Some(add)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, seats) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/night/seats", None)
        .await;
    assert_eq!(seats[2]["character"], "green_knight", "{seats}");
    assert_eq!(seats[2]["name"], "Green Knight", "{seats}");
    let nameless = json!({"kind": "seat", "change": "aside", "name": "Nobody"});
    let (status, _) = server
        .send_with(Some(&gm), "POST", edits, Some(nameless))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
