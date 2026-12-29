//! Designs in the workshop: made, saved, checked, sent out and read.

use super::*;

/// A version kept for its name, after the save before it has gone, has
/// nothing to say its changes against: it is not compared with another.
#[tokio::test]
async fn a_version_whose_save_before_has_gone_is_not_compared() {
    let stack = stack_with(Arc::new(MemoryUsers::new())).await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Long", "system": "uugh"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let kept = charming_rpg_storage::DESIGN_VERSIONS_KEPT;
    // Revision 2 is named, then saves go on until revision 1 is not kept
    for revision in 1..=kept {
        let text = format!("entity \"cave\" {{\n  name = \"Cave {revision}\"\n}}\n");
        let (status, saved) = stack
            .send(
                "PUT",
                &at("/files/places.charmrpg"),
                Some(&gm),
                Some(json!({"text": text, "revision": revision})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{saved}");
        if revision == 1 {
            let (status, _) = stack
                .send(
                    "PUT",
                    &at("/versions/2/name"),
                    Some(&gm),
                    Some(json!({"name": "First cave"})),
                )
                .await;
            assert_eq!(status, StatusCode::OK);
        }
    }
    let (_, listed) = stack.send("GET", &at("/versions"), Some(&gm), None).await;
    let listed = listed["versions"].as_array().unwrap();
    let last = listed.last().unwrap();
    assert_eq!(last["revision"], 2);
    assert!(last.get("changes").is_none(), "{last}");
    // The oldest but the named one has lost its save before too
    let oldest = &listed[listed.len() - 2];
    assert_eq!(oldest["revision"], 3, "{oldest}");
    assert_eq!(oldest["changes"][0]["name"], "Cave 2");
    assert_eq!(listed[0]["changes"][0]["name"], format!("Cave {kept}"));
}

/// The graph shows a scenario's secrets, so with a list of GMs, it is for
/// them, and refused to anyone else (see The graph in MVP44.md).
#[tokio::test]
async fn only_the_servers_gms_see_the_graph() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content(),
        &["gm@example.org"],
    )
    .await;
    let uri = "/api/v1/content/graph?system=uugh&scenario=morning_bonk&focus=LIF";
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, _) = stack.send("GET", uri, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK);
    let player = stack.sign_in("pat", "pat@example.org").await;
    for uri in [
        uri,
        "/api/v1/content/findings?system=uugh&scenario=morning_bonk",
        "/api/v1/content/states?system=uugh&scenario=morning_bonk",
        "/api/v1/content/graph/block?system=uugh&scenario=morning_bonk&node=procedure:bonk",
    ] {
        let (status, said) = stack.send("GET", uri, Some(&player), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
        assert!(
            said["error"]
                .as_str()
                .unwrap()
                .contains("for this server's GMs")
        );
    }
}

/// With a list of GMs, only they and the server's operators may make
/// worlds; anyone else is refused, and told why, and the server's token
/// still may (see Operators and GMs in docs/server/signing-in.md)
#[tokio::test]
async fn only_the_servers_gms_make_worlds_when_it_names_them() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content(),
        &["GM@Example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    stack.create(&gm, "made").await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    stack.create(&admin, "by_operator").await;
    let player = stack.sign_in("pat", "pat@example.org").await;
    let body = json!({"id": "nope", "system": "uugh", "scenario": "morning_bonk", "seed": 0});
    let (status, said) = stack
        .send("POST", "/api/v1/worlds", Some(&player), Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("making worlds is for this server's GMs"),
        "{said}"
    );
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds",
            Some("the server token, long enough to keep"),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED);
}

/// A design may be a Content Layer of house rules: checked as one over its
/// game system, and played under a scenario of the server's (see Content
/// Layers in docs/dsl/content-layers.md).
#[tokio::test]
async fn a_gm_makes_house_rules_in_the_workshop() {
    let (stack, gm) = designing().await;
    let body = json!({"name": "Hard Stones", "system": "uugh", "kind": "layer"});
    let (status, made) = stack
        .send("POST", "/api/v1/designs", Some(&gm), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let layer = made["files"]["layer.charmrpg"].as_str().unwrap();
    assert!(layer.contains("layer \"hard_stones_"), "{layer}");
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let (status, check) = stack.send("POST", &at("/check"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{check}");
    assert_eq!(check["ok"], true, "{check}");

    // The game's own blocks, for its forms
    let (status, listed) = stack
        .send("GET", &at("/game/entity_type"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert!(
        listed["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["name"] == "creature"),
        "{listed}"
    );
    let (status, creature) = stack
        .send("GET", &at("/game/entity_type/creature"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{creature}");
    assert!(
        creature["text"]
            .as_str()
            .unwrap()
            .starts_with("entity_type \"creature\" {"),
        "{creature}"
    );
    let (status, _) = stack
        .send("GET", &at("/game/entity_type/dragon"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A patch, checked against the game system
    let patched = format!(
        "{layer}\npatch \"harder_stones\" {{\n  target = table.items[\"stone\"]\n\n  set {{\n    BONK = 3\n  }}\n}}\n"
    );
    let (status, saved) = stack
        .send(
            "PUT",
            &at("/files/layer.charmrpg"),
            Some(&gm),
            Some(json!({"text": patched, "revision": 1})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (_, check) = stack.send("POST", &at("/check"), Some(&gm), None).await;
    assert_eq!(check["ok"], true, "{check}");

    // Played, it needs a scenario, and plays the house rule
    let (status, said) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, played) = stack
        .send(
            "POST",
            &at("/play"),
            Some(&gm),
            Some(json!({"scenario": "morning_bonk"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{played}");
    let world = played["id"].as_str().unwrap();
    let gm_token = played["tokens"]["gm"].as_str().unwrap();
    let (status, why) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{world}/entities/stone/explain/BONK"),
            Some(gm_token),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{why}");
    assert_eq!(why["value"], "3");
    assert_eq!(why["set_by"]["patch"], "harder_stones");
}

/// A GM's own house rules, made in the workshop, are kept as they are
/// used, so a world made with them, its next chapter, and the characters
/// made for it, by its GM or its players, load them by their id, as they
/// load the server's (see Content Layers in docs/dsl/content-layers.md).
#[tokio::test]
async fn a_gms_own_house_rules_make_worlds_characters_and_chapters() {
    let (stack, gm) = designing().await;
    let body = json!({"name": "Kind Dice", "system": "dicey", "kind": "layer"});
    let (status, made) = stack
        .send("POST", "/api/v1/designs", Some(&gm), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap();
    let generous = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../content/layers/generous_dicey/layer.charmrpg"),
    )
    .unwrap()
    .replace("layer \"generous_dicey\"", "layer \"kind_dice\"")
    .replace("\"Generous Dicey\"", "\"Kind Dice\"");
    let (status, saved) = stack
        .send(
            "PUT",
            &format!("/api/v1/designs/{id}/files/layer.charmrpg"),
            Some(&gm),
            Some(json!({"text": generous, "revision": 1})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");

    // Offered beside the server's, to its GM alone
    let (_, content) = stack.send("GET", "/api/v1/content", Some(&gm), None).await;
    let kind = content["layers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == "kind_dice")
        .unwrap_or_else(|| panic!("{content}"));
    assert_eq!(kind["name"], "Kind Dice");
    assert_eq!(kind["design"], id);
    let pat = stack.sign_in("pat", "pat@example.org").await;
    let (_, theirs) = stack.send("GET", "/api/v1/content", Some(&pat), None).await;
    assert!(
        !theirs["layers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["id"] == "kind_dice"),
        "{theirs}"
    );
    // Nobody else's own can be named before it is used
    let body = json!({ "system": "dicey", "layers": ["kind_dice"] });
    let (status, said) = stack
        .send("POST", "/api/v1/drafts", Some(&pat), Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    assert_eq!(
        said["error"],
        "there are no house rules `kind_dice` on this server, nor among your designs"
    );

    // A world made with them, under its scenario
    let world = json!({
        "id": "kind-start",
        "system": "dicey",
        "scenario": "dicey_start",
        "under": ["kind_dice"],
        "role": "gm",
    });
    let (status, created) = stack
        .send("POST", "/api/v1/worlds", Some(&gm), Some(world))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    let (status, layers) = stack
        .send("GET", "/api/v1/worlds/kind-start/layers", Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{layers}");
    assert_eq!(layers["layers"][0]["id"], "kind_dice");
    assert!(
        layers["available"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["id"] == "kind_dice"),
        "{layers}"
    );

    // Its next chapter keeps them
    let (status, next) = stack
        .send(
            "POST",
            "/api/v1/worlds/kind-start/chapters/check",
            Some(&gm),
            Some(json!({"scenario": "dicey_start"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{next}");

    // A character made with them, by its GM, and, now they are kept, by a
    // player of the world, as a seat's character is
    for who in [&gm, &pat] {
        let (status, draft) = stack
            .send("POST", "/api/v1/drafts", Some(who), Some(body.clone()))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{draft}");
        assert_eq!(draft["budgets"][0]["left"], "16");
    }
    let (status, rules) = stack
        .send(
            "GET",
            "/api/v1/systems/dicey/creation?layers=kind_dice",
            Some(&pat),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{rules}");
}

/// A new design is its scenario, on its game system, with no characters,
/// and every save is a version, checked (see Designs in MVP44.md).
#[tokio::test]
async fn a_gm_makes_a_design_saves_it_and_goes_back() {
    let (stack, gm) = designing().await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The \"Old\" Mill", "system": "uugh"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["revision"], 1);
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    assert!(
        scenario.contains("scenario \"the_old_mill\" {"),
        "{scenario}"
    );
    assert!(
        scenario.contains(r#"name   = "The \"Old\" Mill""#),
        "{scenario}"
    );
    assert!(scenario.contains("system = uugh"), "{scenario}");
    // A designer runs it: a GM of its own, not the automatic one
    assert!(scenario.contains(r#"gm     = "manual""#), "{scenario}");
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    // With no characters, it is kept, and the check says what it needs
    let (status, check) = stack.send("POST", &at("/check"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{check}");
    assert_eq!(check["ok"], false);
    assert!(
        check["report"].as_str().unwrap().contains("player"),
        "{check}"
    );

    // A file with the characters, and it passes
    let people = "entity \"cave\" {\n  type = place\n}\n\nentity \"grok\" {\n  type     = character\n  location = cave\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    let (status, saved) = stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["revision"], 2);
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/people/folk.charmrpg"),
            Some(&gm),
            Some(json!({"text": people, "revision": 2})),
        )
        .await;
    assert_eq!(saved["revision"], 3);
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    // A change to a revision which is not the last is refused
    let (status, said) = stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": "", "revision": 2})),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert!(
        said["error"].as_str().unwrap().contains("revision 3"),
        "{said}"
    );

    // A mistake is saved, with where it is
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/people/folk.charmrpg"),
            Some(&gm),
            Some(json!({"text": people.replace("character", "charactor"), "revision": 3})),
        )
        .await;
    assert_eq!(saved["revision"], 4);
    assert_eq!(saved["check"]["ok"], false);
    assert_eq!(
        saved["check"]["errors"][0]["file"], "people/folk.charmrpg",
        "{saved}"
    );

    // Each save a version, newest first, with what changed
    let (_, versions) = stack.send("GET", &at("/versions"), Some(&gm), None).await;
    let versions = versions["versions"].as_array().unwrap();
    let revisions: Vec<u64> = versions
        .iter()
        .map(|v| v["revision"].as_u64().unwrap())
        .collect();
    assert_eq!(revisions, [4, 3, 2, 1]);
    assert_eq!(versions[0]["changed"], json!(["people/folk.charmrpg"]));
    // With how many lines each changed: one changed is one out, one in
    assert_eq!(
        versions[0]["lines"]["people/folk.charmrpg"],
        json!({"added": 1, "removed": 1}),
        "{versions:?}"
    );
    // And what changed in them, by name, against the save before
    assert_eq!(
        versions[0]["changes"],
        json!([{"change": "changed", "file": "people/folk.charmrpg", "kind": "entity", "name": "grok"}]),
        "{versions:?}"
    );
    let said: Vec<(&str, &str)> = versions[1]["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (c["change"].as_str().unwrap(), c["name"].as_str().unwrap()))
        .collect();
    assert_eq!(said, [("added", "cave"), ("added", "grok")]);
    // The first has nothing before it
    assert!(versions[3].get("changes").is_none(), "{versions:?}");

    // A version is named, which is kept, and the name taken off
    let (status, named) = stack
        .send(
            "PUT",
            &at("/versions/3/name"),
            Some(&gm),
            Some(json!({"name": "  Folk who load  "})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{named}");
    assert_eq!(named["name"], "Folk who load");
    assert!(named.get("files").is_none());
    let (_, listed) = stack.send("GET", &at("/versions"), Some(&gm), None).await;
    assert_eq!(listed["versions"][1]["name"], "Folk who load");
    let (status, refused) = stack
        .send(
            "PUT",
            &at("/versions/3/name"),
            Some(&gm),
            Some(json!({"name": "x".repeat(101)})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    let (status, _) = stack
        .send(
            "PUT",
            &at("/versions/99/name"),
            Some(&gm),
            Some(json!({"name": "Nothing"})),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, unnamed) = stack
        .send(
            "PUT",
            &at("/versions/2/name"),
            Some(&gm),
            Some(json!({"name": "   "})),
        )
        .await;
    assert!(unnamed.get("name").is_none(), "{unnamed}");

    // Going back is itself a version
    let (status, back) = stack
        .send(
            "POST",
            &at("/versions/3/restore"),
            Some(&gm),
            Some(json!({"revision": 4})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert_eq!(back["revision"], 5);
    assert_eq!(back["check"]["ok"], true);
    let (_, now) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert_eq!(now["files"]["people/folk.charmrpg"], people);

    // A file removed, and then the design
    let (_, removed) = stack
        .send(
            "DELETE",
            &at("/files/people/folk.charmrpg?revision=5"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(removed["revision"], 6);
    let (_, list) = stack.send("GET", "/api/v1/designs", Some(&gm), None).await;
    assert_eq!(list["designs"][0]["files"], 1);
    let (status, _) = stack.send("DELETE", &at(""), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_design_starts_from_a_scenario_on_its_game_system() {
    let (stack, gm) = designing().await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Bonk again", "system": "uugh", "from": "morning_bonk"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let copied = made["files"]["scenario.charmrpg"].as_str().unwrap();
    // With an id of its own, from its name, so it can be published beside
    // the original
    assert!(copied.contains("scenario \"bonk_again\""), "{made}");
    let id = made["id"].as_str().unwrap();
    let (_, check) = stack
        .send(
            "POST",
            &format!("/api/v1/designs/{id}/check"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(check["ok"], true, "{check}");

    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Wrong", "system": "dicey", "from": "morning_bonk"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"].as_str().unwrap().contains("not played with"),
        "{said}"
    );
}

/// Checks of designs run a few at a time, as one can take all of its time
/// and its thread is not given back with the answer: the rest are told the
/// server is busy (see Limits in docs/server/api-server.md).
#[tokio::test]
async fn design_checks_past_the_limit_are_told_the_server_is_busy() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Busy", "system": "uugh"})),
        )
        .await;
    let check = format!("/api/v1/designs/{}/check", made["id"].as_str().unwrap());
    let (status, _) = stack.send("POST", &check, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK);
    let held: Vec<_> = (0..charming_rpg_server::DESIGN_CHECKS_AT_ONCE)
        .map(|_| stack.worlds.try_design_check().unwrap())
        .collect();
    let (status, said) = stack.send("POST", &check, Some(&gm), None).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{said}");
    assert!(said["error"].as_str().unwrap().contains("busy"), "{said}");
    drop(held);
    let (status, _) = stack.send("POST", &check, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn content_checks_share_the_design_checks_places() {
    let (stack, gm) = designing().await;
    let body = json!({"system": "uugh", "scenario": "morning_bonk"});
    let check = "/api/v1/content/check";
    let (status, said) = stack
        .send("POST", check, Some(&gm), Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let held: Vec<_> = (0..charming_rpg_server::DESIGN_CHECKS_AT_ONCE)
        .map(|_| stack.worlds.try_design_check().unwrap())
        .collect();
    let (status, said) = stack
        .send("POST", check, Some(&gm), Some(body.clone()))
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{said}");
    drop(held);
    let (status, _) = stack.send("POST", check, Some(&gm), Some(body)).await;
    assert_eq!(status, StatusCode::OK);
}

/// Only its owner reaches a design, and only a GM designs.
#[tokio::test]
async fn a_design_is_its_owners_alone_and_for_gms() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Mine", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let other = stack.sign_in("gm2", "gm@example.org").await;
    let (_, list) = stack
        .send("GET", "/api/v1/designs", Some(&other), None)
        .await;
    assert_eq!(list, json!({"designs": []}));
    for (method, rest, body) in [
        ("GET", "", None),
        ("DELETE", "", None),
        ("POST", "/check", None),
        ("GET", "/versions", None),
        ("GET", "/versions/1", None),
        ("PUT", "/versions/1/name", Some(json!({"name": "Mine"}))),
        (
            "PUT",
            "/files/a.charmrpg",
            Some(json!({"text": "", "revision": 1})),
        ),
    ] {
        let (status, _) = stack
            .send(
                method,
                &format!("/api/v1/designs/{id}{rest}"),
                Some(&other),
                body,
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {rest}");
    }

    let player = stack.sign_in("pat", "pat@example.org").await;
    let (status, said) = stack
        .send("GET", "/api/v1/designs", Some(&player), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(said["error"].as_str().unwrap().contains("GMs"));
    let (status, _) = stack.send("GET", "/api/v1/designs", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_design_refuses_what_it_cannot_keep() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Limits", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let (stack, gm) = (&stack, &gm);
    let put = |path: &str, text: String| {
        let uri = format!("/api/v1/designs/{id}/files/{path}");
        async move {
            stack
                .send(
                    "PUT",
                    &uri,
                    Some(gm),
                    Some(json!({"text": text, "revision": 1})),
                )
                .await
        }
    };
    for (path, why) in [
        ("art/face.png", "text"),
        ("..%2Fescape.charmrpg", "not a file in a design"),
        ("systems/uugh/x.charmrpg", "game system"),
    ] {
        let (status, said) = put(path, String::new()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        assert!(
            said["error"].as_str().unwrap().contains(why),
            "{path}: {said}"
        );
    }
    let (status, said) = put("big.csv", "x".repeat(256 * 1024 + 1)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(said["error"].as_str().unwrap().contains("256 KB"), "{said}");
    let (status, said) = put("nul.txt", "a\0b".into()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(said["error"].as_str().unwrap().contains("NUL"), "{said}");
    for (name, system) in [("", "uugh"), ("Fine", "nowhere")] {
        let (status, _) = stack
            .send(
                "POST",
                "/api/v1/designs",
                Some(gm),
                Some(json!({"name": name, "system": system})),
            )
            .await;
        assert!(status.is_client_error(), "{name} {system}");
    }
    // Nothing refused was kept
    let (_, design) = stack
        .send("GET", &format!("/api/v1/designs/{id}"), Some(gm), None)
        .await;
    assert_eq!(design["revision"], 1);
}

/// A design downloaded when content files were `.hcl` is refused, saying
/// how to rename its files, rather than kept with files nothing reads.
#[tokio::test]
async fn a_design_of_hcl_files_is_refused_saying_how_to_rename_them() {
    let (stack, gm) = designing().await;
    let zipped = std::fs::read(fixture("design_hcl.zip")).unwrap();
    let (status, _, body) = stack
        .send_bytes(
            "POST",
            "/api/v1/designs/upload?name=The%20Old%20Mill&system=uugh",
            &gm,
            zipped,
        )
        .await;
    let said: Value = serde_json::from_slice(&body).unwrap();
    assert!(status.is_client_error(), "{said}");
    let error = said["error"].as_str().unwrap();
    assert!(
        error.contains("rename it `people/folk.charmrpg`")
            || error.contains("rename it `scenario.charmrpg`"),
        "{said}"
    );
}

/// A design goes out as a zip of its folder, and a folder zipped by
/// another tool comes back as a design, or as its next version.
#[tokio::test]
async fn a_design_is_downloaded_and_uploaded_as_a_zip() {
    let (stack, gm) = designing().await;
    let zipped = std::fs::read(fixture("design.zip")).unwrap();
    let (status, _, body) = stack
        .send_bytes(
            "POST",
            "/api/v1/designs/upload?name=The%20Old%20Mill&system=uugh",
            &gm,
            zipped.clone(),
        )
        .await;
    let made: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{made}");
    // Without its folder, and what the other computer added
    let paths: Vec<&String> = made["files"].as_object().unwrap().keys().collect();
    assert_eq!(paths, ["people/folk.charmrpg", "scenario.charmrpg"]);
    let id = made["id"].as_str().unwrap();
    let (_, check) = stack
        .send(
            "POST",
            &format!("/api/v1/designs/{id}/check"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(check["ok"], true, "{check}");

    // Out again, in its folder, and back as a version of itself
    let (status, kind, out) = stack
        .send_bytes(
            "GET",
            &format!("/api/v1/designs/{id}/download"),
            &gm,
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind, "application/zip");
    assert_eq!(&out[..4], b"PK\x03\x04");
    // An archive, with its manifest, its files in `scenario/`
    for name in ["charming-archive.json", "scenario/scenario.charmrpg"] {
        assert!(
            out.windows(name.len()).any(|w| w == name.as_bytes()),
            "{name}"
        );
    }
    let (status, _, body) = stack
        .send_bytes(
            "PUT",
            &format!("/api/v1/designs/{id}/upload?revision=1"),
            &gm,
            out,
        )
        .await;
    let saved: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["revision"], 2);
    let (_, versions) = stack
        .send(
            "GET",
            &format!("/api/v1/designs/{id}/versions"),
            Some(&gm),
            None,
        )
        .await;
    // Nothing changed, as it went out and came back the same
    assert_eq!(versions["versions"][0]["changed"], json!([]));

    // What is not a zip, and a stale revision, are refused
    let (status, _, body) = stack
        .send_bytes(
            "PUT",
            &format!("/api/v1/designs/{id}/upload?revision=2"),
            &gm,
            b"hello".to_vec(),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(String::from_utf8(body).unwrap().contains("not a zip"));
    let (status, _, _) = stack
        .send_bytes(
            "PUT",
            &format!("/api/v1/designs/{id}/upload?revision=1"),
            &gm,
            zipped,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Only the owner's
    let other = stack.sign_in("gm2", "gm@example.org").await;
    let (status, _, _) = stack
        .send_bytes(
            "GET",
            &format!("/api/v1/designs/{id}/download"),
            &other,
            Vec::new(),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// Archives in (see Archives in docs/server/api-server.md): looked at, saying what one is
/// and needs, then taken as a new design, as the next version of the one
/// of its lineage, or published; one changed on the way, or for a game
/// system the server has not, refused.
#[tokio::test]
async fn a_scenario_goes_out_as_an_archive_and_comes_back_in() {
    let (stack, gm) = designing().await;
    let at = playable(&stack, &gm).await;
    let download = format!("{at}/download?licence=CC-BY-4.0&author=Ann%20Example");
    let (status, _, archive) = stack.send_bytes("GET", &download, &gm, Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    // The same every time, its lineage made once and kept
    let (_, _, again) = stack.send_bytes("GET", &download, &gm, Vec::new()).await;
    assert_eq!(archive, again);

    let look = |bytes: Vec<u8>| stack.send_bytes("POST", "/api/v1/archives/look", &gm, bytes);
    let (status, _, body) = look(archive.clone()).await;
    let seen: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(seen["manifest"]["kind"], "scenario");
    assert_eq!(seen["manifest"]["id"], "the_old_mill");
    assert_eq!(
        seen["words"][0], "The Old Mill, a scenario by Ann Example, CC-BY-4.0",
        "{seen}"
    );
    assert_eq!(seen["needs"][0]["found"], true, "{seen}");
    assert_eq!(seen["takes"], true);
    // Its lineage is the design's, so it can be its next version
    assert_eq!(seen["becomes"]["next"]["name"], "The Old Mill", "{seen}");
    assert_eq!(seen["becomes"]["publish"], true);

    // The next version of the design it came from
    let (status, _, body) = stack
        .send_bytes("POST", "/api/v1/archives?as=next", &gm, archive.clone())
        .await;
    let taken: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{taken}");
    let (_, read) = stack.send("GET", &at, Some(&gm), None).await;
    assert_eq!(taken["design"]["id"], read["id"]);
    assert_eq!(read["revision"], 4, "{read}");

    // Another GM's server, as another GM: a new design, then published
    let other = {
        let stack = &stack;
        stack.sign_in("gm2", "gm@example.org").await
    };
    let (status, _, body) = stack
        .send_bytes("POST", "/api/v1/archives/look", &other, archive.clone())
        .await;
    let seen: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert!(seen["becomes"].get("next").is_none(), "{seen}");
    let (status, _, body) = stack
        .send_bytes("POST", "/api/v1/archives?as=next", &other, archive.clone())
        .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "{}",
        String::from_utf8_lossy(&body)
    );
    let (status, _, body) = stack
        .send_bytes("POST", "/api/v1/archives?as=new", &other, archive.clone())
        .await;
    let taken: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{taken}");
    assert_eq!(taken["design"]["name"], "The Old Mill");
    let theirs = taken["design"]["id"].as_str().unwrap().to_string();
    // Taken again, it is the next version of the copy it made
    let (_, _, body) = stack
        .send_bytes("POST", "/api/v1/archives/look", &other, archive.clone())
        .await;
    let seen: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(seen["becomes"]["next"]["design"], theirs.as_str(), "{seen}");
    let (status, _, body) = stack
        .send_bytes("POST", "/api/v1/archives?as=publish", &gm, archive.clone())
        .await;
    let published: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{published}");
    assert_eq!(
        published["published"]["scenario"], "the_old_mill",
        "{published}"
    );

    // Changed on the way, it is refused, saying so
    let mut changed = archive.clone();
    let name = b"scenario/folk.charmrpg";
    let data = changed.windows(name.len()).position(|w| w == name).unwrap() + name.len();
    changed[data + 2] ^= 0xff;
    let (status, _, body) = look(changed).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let said = String::from_utf8(body).unwrap();
    assert!(
        said.contains("broken") || said.contains("changed on the way"),
        "{said}"
    );

    // For a game system this server has not, it says so, and is not taken
    let mut elsewhere =
        charming_rpg_storage::archive::read(&archive, &charming_rpg_storage::archive::ANY).unwrap();
    elsewhere.manifest.needs.system = Some(charming_rpg_storage::archive::Need {
        id: "starfarer".into(),
        version: Some("2.0.0".into()),
    });
    let rewritten = charming_rpg_storage::archive::write(
        elsewhere.manifest,
        &elsewhere.files,
        &BTreeMap::new(),
    )
    .unwrap();
    let (_, _, body) = look(rewritten.clone()).await;
    let seen: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(seen["takes"], false, "{seen}");
    assert_eq!(
        seen["needs"][0]["said"],
        "Plays with starfarer 2.0.0, which this server does not have: ask its operator for it"
    );
    let (status, _, _) = stack
        .send_bytes("POST", "/api/v1/archives?as=new", &gm, rewritten)
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // What it needs of the scenario and house rules is said by their names,
    // not their ids, where this server has them
    let mut named =
        charming_rpg_storage::archive::read(&archive, &charming_rpg_storage::archive::ANY).unwrap();
    named.manifest.needs.scenario = Some(charming_rpg_storage::archive::Need {
        id: "morning_bonk".into(),
        version: None,
    });
    named.manifest.needs.layers = vec![charming_rpg_storage::archive::LayerNeed {
        id: "generous_dicey".into(),
        version: None,
        carried: false,
    }];
    let rewritten =
        charming_rpg_storage::archive::write(named.manifest, &named.files, &BTreeMap::new())
            .unwrap();
    let (_, _, body) = look(rewritten).await;
    let seen: Value = serde_json::from_slice(&body).unwrap();
    let said: Vec<&str> = seen["needs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["said"].as_str())
        .collect();
    assert!(
        said.iter()
            .any(|s| s.starts_with("For the scenario Morning Bonk")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .all(|s| !s.contains("morning_bonk") && !s.contains("generous_dicey")),
        "{said:?}"
    );

    // A plain zip is not an archive, for Import
    let (status, _, body) = look(std::fs::read(fixture("design.zip")).unwrap()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        String::from_utf8(body)
            .unwrap()
            .contains("not an archive of Charming's")
    );
}

/// A library character goes out as an archive for its owner alone, the same
/// every time, and comes in as a new character of whoever takes it, made
/// again by the game's rules: one with a value edited by hand is taken, and
/// marked not checked, with why; one for a game system this server lacks is
/// refused.
#[tokio::test]
async fn a_library_character_goes_out_as_an_archive_and_comes_back_in_checked() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let made = stack.made_character(&ann).await;
    let id = made["id"].as_str().unwrap();
    let download = format!("/api/v1/characters/{id}/download");

    // Its owner's alone
    let (status, _, _) = stack.send_bytes("GET", &download, &bob, Vec::new()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _, archive) = stack.send_bytes("GET", &download, &ann, Vec::new()).await;
    assert_eq!(status, StatusCode::OK);
    // The same every time, its lineage made once and kept
    let (_, _, again) = stack.send_bytes("GET", &download, &ann, Vec::new()).await;
    assert_eq!(archive, again);

    // What it holds has nothing of this server's
    let held =
        charming_rpg_storage::archive::read(&archive, &charming_rpg_storage::archive::ANY).unwrap();
    assert_eq!(
        held.manifest.kind,
        charming_rpg_storage::archive::Kind::Character
    );
    assert_eq!(held.manifest.id, "sable");
    assert_eq!(held.manifest.name, "Sable");
    assert_eq!(held.manifest.needs.system.as_ref().unwrap().id, "dicey");
    assert_eq!(held.manifest.made.at, made["updated"].as_u64().unwrap());
    let text = String::from_utf8(held.files["character/character.json"].clone()).unwrap();
    let inside: Value = serde_json::from_str(&text).unwrap();
    for local in [
        "id",
        "owner",
        "created",
        "updated",
        "checked",
        "shown_to_gms",
        "world",
    ] {
        assert!(inside.get(local).is_none(), "{local} in {text}");
    }
    assert_eq!(inside["name"], "Sable");
    assert!(inside["made_from"].is_object(), "{text}");

    // Looked at, by someone who is no GM
    let look = |bytes: Vec<u8>| stack.send_bytes("POST", "/api/v1/archives/look", &bob, bytes);
    let (status, _, body) = look(archive.clone()).await;
    let seen: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(seen["manifest"]["kind"], "character");
    assert_eq!(seen["takes"], true, "{seen}");
    assert_eq!(
        seen["becomes"],
        json!({"character": "a character in your library"})
    );

    // Taken as a new character of the one who takes it, checked again
    let take = "/api/v1/archives?as=character";
    let (status, _, body) = stack.send_bytes("POST", take, &bob, archive.clone()).await;
    let taken: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{taken}");
    assert_eq!(taken["checked"], true, "{taken}");
    assert!(taken.get("not_checked").is_none(), "{taken}");
    assert_ne!(taken["character"]["id"], made["id"]);
    assert_eq!(taken["character"]["checked"], "0.1.0");
    assert_eq!(taken["character"]["attributes"], made["attributes"]);
    assert_eq!(taken["character"]["items"], made["items"]);
    let (_, list) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(
        list["systems"][0]["characters"][0]["name"], "Sable",
        "{list}"
    );
    // The first is still its owner's alone
    let (_, theirs) = stack
        .send("GET", "/api/v1/characters", Some(&ann), None)
        .await;
    assert_eq!(
        theirs["systems"][0]["characters"].as_array().unwrap().len(),
        1
    );
    // A character is taken as one or not at all
    let (status, _, _) = stack
        .send_bytes("POST", "/api/v1/archives?as=new", &bob, archive.clone())
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // A value edited by hand in its JSON is found: taken, marked not checked
    let rewrite = |change: &dyn Fn(&mut Value, &mut charming_rpg_storage::archive::Manifest)| {
        let mut held =
            charming_rpg_storage::archive::read(&archive, &charming_rpg_storage::archive::ANY)
                .unwrap();
        let mut inside: Value =
            serde_json::from_slice(&held.files["character/character.json"]).unwrap();
        change(&mut inside, &mut held.manifest);
        held.files.insert(
            "character/character.json".into(),
            serde_json::to_vec_pretty(&inside).unwrap(),
        );
        charming_rpg_storage::archive::write(held.manifest, &held.files, &BTreeMap::new()).unwrap()
    };
    let edited = rewrite(&|inside, _| {
        inside["attributes"]["BRAWN"] = json!({"Number": "9"});
    });
    let (status, _, body) = stack.send_bytes("POST", take, &bob, edited).await;
    let taken: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{taken}");
    assert_eq!(taken["checked"], false, "{taken}");
    let why = taken["not_checked"].as_str().unwrap();
    assert!(
        why.starts_with("the game's rules do not make it as it is: "),
        "{taken}"
    );
    // By what the game calls it, and both values, not by its key
    assert!(why.contains(" is 9, where its choices make "), "{why}");
    assert!(!why.contains('`'), "{why}");
    assert!(taken["character"].get("checked").is_none(), "{taken}");
    // One made before its game gained an attribute is no less checked: it
    // lacks it, and nothing it has differs (a play-test, 2026-11-30)
    let older = rewrite(&|inside, _| {
        inside["attributes"]
            .as_object_mut()
            .unwrap()
            .remove("BRAWN");
    });
    let (status, _, body) = stack.send_bytes("POST", take, &bob, older).await;
    let taken: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(status, StatusCode::CREATED, "{taken}");
    assert!(taken.get("not_checked").is_none(), "{taken}");
    // Its GM sees it unchecked as it is offered, as any hand-made one is
    let (_, list) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    let unchecked = list["systems"][0]["characters"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c.get("checked").is_none())
        .count();
    assert_eq!(unchecked, 1, "{list}");

    // An entity is refused, as a library refuses one
    let entity = rewrite(&|inside, _| {
        inside["attributes"]["BRAWN"] = json!({"Entity": 3});
    });
    let (status, _, _) = stack.send_bytes("POST", take, &bob, entity).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // The manifest and the file must agree on the game system
    let split = rewrite(&|inside, _| inside["system"] = json!("uugh"));
    let (status, _, _) = stack.send_bytes("POST", take, &bob, split).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // For a game system this server has not, it says so, and is not taken
    let elsewhere = rewrite(&|inside, manifest| {
        inside["system"] = json!("starfarer");
        manifest.needs.system = Some(charming_rpg_storage::archive::Need {
            id: "starfarer".into(),
            version: Some("2.0.0".into()),
        });
    });
    let (_, _, body) = look(elsewhere.clone()).await;
    let seen: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(seen["takes"], false, "{seen}");
    let (status, _, _) = stack.send_bytes("POST", take, &bob, elsewhere).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // The first taken, the one edited, and the older one; not this
    let (_, list) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(
        list["systems"][0]["characters"].as_array().unwrap().len(),
        3
    );
}

/// What the workshop's blocks are drawn from: the language's shapes, the
/// events a rule can hear, and what each of the design's own rules touches,
/// from the design's graph, at the line which wrote it (see the block
/// editor study, docs/STUDY_BLOCK_EDITOR.md).
#[tokio::test]
async fn a_design_gives_its_blocks_shapes_and_what_its_rules_touch() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Bonk rules", "system": "uugh", "from": "morning_bonk"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let rule = "rule \"sore\" {\n  applies_to = being\n  on         = event.bonked\n\n  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/rules.charmrpg"),
            Some(&gm),
            Some(json!({"text": rule, "revision": 1})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    let (status, blocks) = stack.send("GET", &at("/blocks"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{blocks}");
    assert_eq!(blocks["loads"], true);
    assert_eq!(blocks["shapes"][0]["ident"], "rule");
    let events = blocks["events"].as_array().unwrap();
    assert!(events.contains(&json!("engine.turn_started")), "{blocks}");
    assert!(events.contains(&json!("event.bonked")), "{blocks}");
    assert!(
        blocks["attributes"]
            .as_array()
            .unwrap()
            .contains(&json!("being.LIF")),
        "{blocks}"
    );
    assert!(
        blocks["definitions"]
            .as_array()
            .unwrap()
            .contains(&json!("definition.stone")),
        "{blocks}"
    );
    // Each entity type's labels, by name, and its colour: Uugh has no
    // sheets, so a character apart, as the players' type, and the rest by
    // their root, a beast with creatures
    let types = &blocks["types"];
    assert_eq!(types["character"]["labels"]["LIF"], "Life", "{blocks}");
    assert_eq!(types["character"]["looks_like"], "character");
    assert_eq!(types["beast"]["looks_like"], "being");
    assert_eq!(types["beast"]["colour"], types["creature"]["colour"]);
    assert_ne!(types["character"]["colour"], types["creature"]["colour"]);
    assert_ne!(types["item"]["colour"], types["creature"]["colour"]);
    assert_eq!(blocks["definition_types"]["stone"], "item", "{blocks}");
    // Only the design's own blocks, by their nodes, not the game system's
    let touches = blocks["touches"].as_object().unwrap();
    assert!(touches.contains_key("rule:rabbit_bonked"), "{blocks}");
    assert!(
        touches.keys().all(|k| !k.starts_with("action:")),
        "{blocks}"
    );
    let touches = touches["rule:sore"].as_array().unwrap();
    let hears = touches.iter().find(|t| t["wire"] == "hears").unwrap();
    assert_eq!(hears["out"], false);
    assert_eq!(hears["name"], "bonked");
    let changes = touches.iter().find(|t| t["wire"] == "changes").unwrap();
    assert_eq!(changes["out"], true);
    assert_eq!(changes["name"], "being.LIF");
    // At the effect which changes it
    assert_eq!(changes["lines"], json!([5]), "{blocks}");

    // What an event takes, for an `emit`'s `args` to have a slot each: its
    // labels, and a default or options written out
    let trap = "event \"trap_sprung\" {\n  label = \"A trap\"\n\n  param \"name\" {\n    type  = string\n    label = \"What it is\"\n  }\n  param \"harm\" {\n    type    = number\n    label   = \"Harm\"\n    options = [1, 2, 3]\n    default = 1\n  }\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/traps.charmrpg"),
            Some(&gm),
            Some(json!({"text": trap, "revision": saved["revision"]})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, blocks) = stack.send("GET", &at("/blocks"), Some(&gm), None).await;
    let params = &blocks["event_params"]["trap_sprung"];
    assert_eq!(params["label"], "A trap", "{blocks}");
    assert_eq!(params["params"][0]["name"], "name");
    assert_eq!(params["params"][0]["label"], "What it is");
    assert_eq!(params["params"][0]["default"], json!(null));
    assert_eq!(params["params"][1]["default"], "1");
    assert_eq!(params["params"][1]["options"], json!(["1", "2", "3"]));
}

/// A design's graph is the installed scenarios' graph of its own files and
/// its game system's, with the design's own marked, its findings only its
/// own, and its blocks as written; and it is its owner's (see The graph in
/// MVP44.md).
#[tokio::test]
async fn a_design_has_a_graph_of_its_own() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Bonk rules", "system": "uugh", "from": "morning_bonk"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let rule = "event \"echo\" {}\n\nrule \"sore\" {\n  applies_to = being\n  on         = event.bonked\n\n  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }\n  effect \"emit\" {\n    event  = echo\n    target = self\n  }\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/rules.charmrpg"),
            Some(&gm),
            Some(json!({"text": rule, "revision": 1})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    let (status, graph) = stack
        .send("GET", &at("/graph?focus=rule:sore"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{graph}");
    assert_eq!(graph["loads"], true);
    let node = |id: &str| {
        graph["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("no {id} in {graph}"))
    };
    let sore = node("rule:sore");
    assert_eq!(sore["own"], true);
    assert_eq!(sore["at"], "rules.charmrpg:3", "{graph}");
    // The game system's, which the rule changes, is not the design's
    let life = node("attribute:being.LIF");
    assert_eq!(life["own"], false);
    assert!(
        life["at"].as_str().unwrap().starts_with("systems/uugh/"),
        "{graph}"
    );
    assert!(graph["layout"]["nodes"].as_array().unwrap().len() >= 2);

    // Only what is wrong in the design's own files: its echo, heard by
    // nothing, and none of the game system's
    let (status, found) = stack.send("GET", &at("/findings"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{found}");
    let found = found["findings"].as_array().unwrap();
    assert!(
        found
            .iter()
            .any(|f| f["node"] == "event:echo" && f["file"] == "rules.charmrpg"),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .all(|f| !f["file"].as_str().unwrap_or("").starts_with("systems/")),
        "{found:?}"
    );

    let (status, block) = stack
        .send("GET", &at("/graph/block?node=rule:sore"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{block}");
    assert_eq!(block["file"], "rules.charmrpg");
    assert!(
        block["text"].as_str().unwrap().starts_with("rule \"sore\""),
        "{block}"
    );
    let (status, _) = stack
        .send("GET", &at("/states?focus=being.LIF"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    // A question names no game system: the design is the content
    let (status, said) = stack
        .send(
            "GET",
            &at("/graph?system=uugh&scenario=morning_bonk"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("leave out `system`"),
        "{said}"
    );
    // And the installed scenarios' graph still needs them
    let (status, said) = stack
        .send("GET", "/api/v1/content/graph?focus=LIF", Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    // Another GM has no such design
    let other = stack.sign_in("gm2", "gm@example.org").await;
    for rest in [
        "/graph",
        "/findings",
        "/states",
        "/graph/block?node=rule:sore",
    ] {
        let (status, _) = stack.send("GET", &at(rest), Some(&other), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{rest}");
    }
}

/// A design's graph answers a question of its own blocks, `own=true`: each
/// of them, with the wires between, and the game system's only one step out
/// from them, so a game too large to draw whole opens on what the GM wrote.
#[tokio::test]
async fn a_design_graph_answers_its_own_blocks_and_one_step_out() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Own rules", "system": "uugh", "from": "morning_bonk"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let rule = "event \"echo\" {}\n\nrule \"sore\" {\n  applies_to = being\n  on         = event.bonked\n\n  effect \"change\" {\n    attribute = self.LIF\n    by        = -1\n  }\n  effect \"emit\" {\n    event  = echo\n    target = self\n  }\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/rules.charmrpg"),
            Some(&gm),
            Some(json!({"text": rule, "revision": 1})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    let (_, whole) = stack.send("GET", &at("/graph"), Some(&gm), None).await;
    let (status, own) = stack
        .send("GET", &at("/graph?own=true"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{own}");
    let ids = |graph: &serde_json::Value, wanted: Option<bool>| -> Vec<String> {
        graph["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|n| wanted.is_none_or(|w| n["own"] == w))
            .map(|n| n["id"].as_str().unwrap().to_string())
            .collect()
    };
    // Every one of the design's own blocks is there, and fewer than the whole
    let mine = ids(&whole, Some(true));
    assert!(mine.contains(&"rule:sore".to_string()), "{mine:?}");
    let drawn = ids(&own, None);
    for id in &mine {
        assert!(drawn.contains(id), "{id} missing from {drawn:?}");
    }
    assert!(drawn.len() < ids(&whole, None).len(), "{drawn:?}");
    // The game system's, which the rule touches, is there, and nothing two
    // steps out: each is wired to one of the design's own
    assert!(
        drawn.contains(&"attribute:being.LIF".to_string()),
        "{drawn:?}"
    );
    let wired = |id: &str| {
        whole["wires"].as_array().unwrap().iter().any(|w| {
            (w["from"] == id && mine.contains(&w["to"].as_str().unwrap().to_string()))
                || (w["to"] == id && mine.contains(&w["from"].as_str().unwrap().to_string()))
        })
    };
    for id in ids(&own, Some(false)) {
        assert!(wired(&id), "{id} is two steps out");
    }
    // The wires between them are drawn
    assert!(
        own["wires"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["from"] == "rule:sore" && w["to"] == "attribute:being.LIF"),
        "{own}"
    );
    // Two steps reach further, and own is asked alone, and of a design
    let (_, two) = stack
        .send("GET", &at("/graph?own=true&steps=2"), Some(&gm), None)
        .await;
    assert!(ids(&two, None).len() > drawn.len());
    let (status, _) = stack
        .send("GET", &at("/graph?own=true&focus=LIF"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = stack
        .send(
            "GET",
            "/api/v1/content/graph?system=uugh&scenario=morning_bonk&own=true",
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// The editor's catalogue: each kind the game system offers, with the
/// game's own and the design's, and one as it is written (see The editor in
/// MVP44.md).
#[tokio::test]
async fn a_design_offers_each_kind_with_the_games_own_and_its_own() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Bonk again", "system": "uugh", "from": "morning_bonk"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let put = |path: &str, text: &str, revision: u64| {
        let uri = at(&format!("/files/{path}"));
        let body = json!({"text": text, "revision": revision});
        let (stack, gm) = (&stack, &gm);
        async move { stack.send("PUT", &uri, Some(gm), Some(body)).await }
    };
    let (_, saved) = put(
        "added.charmrpg",
        "table \"my_items\" {\n  adds_to = table.items\n  source  = \"items.csv\"\n}\n",
        1,
    )
    .await;
    assert_eq!(saved["revision"], 2);
    let (_, saved) = put(
        "items.csv",
        "id,name,description,TAGS,BONK,THROW_MOD\nbig_bone,Big bone,Heavy. Bonk ${self.BONK}.,weapon,3,\n",
        2,
    )
    .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    let (status, kinds) = stack.send("GET", &at("/kinds"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{kinds}");
    assert_eq!(kinds["loads"], true);
    let items = kinds["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["kind"]["id"] == "items")
        .unwrap();
    assert_eq!(items["own"], 1);
    assert_eq!(items["kind"]["label"], "Item");
    // The design's own, each with its kind, for the Editor's Yours
    let bone = kinds["yours"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["key"] == "big_bone")
        .unwrap();
    assert_eq!(
        bone,
        &json!({"key": "big_bone", "name": "Big bone", "kind": "items", "file": "items.csv", "line": 2})
    );

    let (_, listed) = stack
        .send("GET", &at("/kinds/items"), Some(&gm), None)
        .await;
    let entries = listed["entries"].as_array().unwrap();
    let bone = entries.iter().find(|e| e["key"] == "big_bone").unwrap();
    assert_eq!(bone["own"], true);
    assert_eq!(bone["file"], "items.csv");
    let stone = entries.iter().find(|e| e["key"] == "stone").unwrap();
    assert_eq!(stone["own"], false);
    assert_eq!(stone["file"], "systems/uugh/items.csv");

    // One as it is written, to copy
    let (status, written) = stack
        .send("GET", &at("/kinds/items/entries/stone"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{written}");
    assert!(
        written["fields"]
            .as_array()
            .unwrap()
            .contains(&json!(["BONK", "1"])),
        "{written}"
    );

    // A design with errors still offers the game's own, and says so
    let (_, saved) = put("items.csv", "id,name\n\"open", 3).await;
    assert_eq!(saved["check"]["ok"], false);
    let (_, listed) = stack
        .send("GET", &at("/kinds/items"), Some(&gm), None)
        .await;
    assert_eq!(listed["loads"], false);
    assert!(
        listed["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["own"] == false)
    );
    let (status, _) = stack
        .send("GET", &at("/kinds/nothing"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// A design which does not load still lists its own rows, as they are
/// written, and says what it could not read (see The Editor in
/// docs/page/editor.md).
#[tokio::test]
async fn a_design_with_errors_lists_its_own_rows_as_written() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Bonk broken", "system": "uugh", "from": "morning_bonk"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let put = |path: &str, text: &str, revision: u64| {
        let uri = at(&format!("/files/{path}"));
        let body = json!({"text": text, "revision": revision});
        let (stack, gm) = (&stack, &gm);
        async move { stack.send("PUT", &uri, Some(gm), Some(body)).await }
    };
    put(
        "added.charmrpg",
        "table \"my_items\" {\n  adds_to = table.items\n  source  = \"items.csv\"\n}\n",
        1,
    )
    .await;
    // A row with a mistake in a value, after one which is right
    let (_, saved) = put(
        "items.csv",
        "id,name,description,TAGS,BONK,THROW_MOD\nbig_bone,Big bone,Heavy.,weapon,3,\nbad_bone,Bad bone,Heavy.,weapon,lots,\n",
        2,
    )
    .await;
    assert_eq!(saved["check"]["ok"], false, "{saved}");
    let (_, listed) = stack
        .send("GET", &at("/kinds/items"), Some(&gm), None)
        .await;
    assert_eq!(listed["loads"], false);
    assert_eq!(listed["unread"], json!([]));
    let entries = listed["entries"].as_array().unwrap();
    let bad = entries.iter().find(|e| e["key"] == "bad_bone").unwrap();
    assert_eq!(bad["own"], true, "{listed}");
    assert_eq!(bad["name"], "Bad bone");
    assert_eq!(bad["file"], "items.csv");
    assert_eq!(bad["line"], 3);
    // The game's own are listed as before, and the keys are in order
    assert!(
        entries
            .iter()
            .any(|e| e["key"] == "stone" && e["own"] == false)
    );
    let keys: Vec<_> = entries.iter().map(|e| e["key"].as_str().unwrap()).collect();
    assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{keys:?}");
    // Counted, and in Yours, with where each is written
    let (_, kinds) = stack.send("GET", &at("/kinds"), Some(&gm), None).await;
    let items = kinds["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .find(|k| k["kind"]["id"] == "items")
        .unwrap();
    assert_eq!(items["own"], 2);
    let yours = kinds["yours"].as_array().unwrap();
    let bad = yours.iter().find(|o| o["key"] == "bad_bone").unwrap();
    assert_eq!(bad["file"], "items.csv");
    assert_eq!(bad["line"], 3);

    // A CSV which cannot be read says so, and lists none of its rows
    put("items.csv", "id,name\n\"open", 3).await;
    let (_, listed) = stack
        .send("GET", &at("/kinds/items"), Some(&gm), None)
        .await;
    assert!(
        listed["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["own"] == false)
    );
    let unread = listed["unread"].as_array().unwrap();
    assert_eq!(unread.len(), 1, "{listed}");
    assert_eq!(unread[0]["file"], "items.csv");
    assert!(
        unread[0]["message"]
            .as_str()
            .unwrap()
            .contains("cannot be read as CSV"),
        "{listed}"
    );

    // A table block with no source says so
    put(
        "added.charmrpg",
        "table \"my_items\" {\n  adds_to = table.items\n}\n",
        4,
    )
    .await;
    let (_, listed) = stack
        .send("GET", &at("/kinds/items"), Some(&gm), None)
        .await;
    let unread = listed["unread"].as_array().unwrap();
    assert_eq!(unread.len(), 1, "{listed}");
    assert_eq!(unread[0]["file"], "added.charmrpg");
    assert!(
        unread[0]["message"]
            .as_str()
            .unwrap()
            .contains("no `source`")
    );
}

/// A design is checked with its game system's themes too, whose files the
/// loader reads: Kinetic Campus's own names a stylesheet, and Dicey names a
/// shared theme.
#[tokio::test]
async fn a_design_on_a_game_system_with_a_theme_is_checked() {
    let (stack, gm) = designing().await;
    for (system, from) in [("kinetic_campus", "campus_dash"), ("dicey", "dicey_start")] {
        let (status, made) = stack
            .send(
                "POST",
                "/api/v1/designs",
                Some(&gm),
                Some(json!({"name": "Themed", "system": system, "from": from})),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let id = made["id"].as_str().unwrap();
        let (_, check) = stack
            .send(
                "POST",
                &format!("/api/v1/designs/{id}/check"),
                Some(&gm),
                None,
            )
            .await;
        assert_eq!(check["ok"], true, "{system}: {check}");
    }
}

/// The editor's preview: one of a kind as its sheet's card shows it, with
/// Explain on its values, by a sheet made from its sections where its type
/// has none (see The editor in MVP44.md).
#[tokio::test]
async fn one_of_a_kind_is_previewed_as_its_card_and_explained() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Cheese", "system": "whiskers", "from": "cheese_run"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/definitions.charmrpg"),
            Some(&gm),
            Some(json!({"text": "definition \"seed\" {\n  type = food\n  name = \"Seed\"\n  BULK = 1\n}\n", "revision": 1})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    for (key, title, bulk) in [("cheese", "Cheese", "2"), ("seed", "Seed", "1")] {
        let (status, card) = stack
            .send(
                "GET",
                &at(&format!("/kinds/food/entries/{key}/card")),
                Some(&gm),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{card}");
        assert_eq!(card["made"], true);
        assert_eq!(card["card"]["title"], title);
        let text = card["card"].to_string();
        assert!(
            text.contains("Bulk") && text.contains(&format!("\"{bulk}\"")),
            "{text}"
        );
    }
    let (status, explained) = stack
        .send(
            "GET",
            &at("/kinds/food/entries/seed/explain/BULK"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{explained}");
    let (status, _) = stack
        .send(
            "GET",
            &at("/kinds/food/entries/nothing/card"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The whole sheet, as a stat block: its first page, then one asked for
    let (status, sheet) = stack
        .send(
            "GET",
            &at("/kinds/food/entries/seed/sheet"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{sheet}");
    assert_eq!(sheet["title"], "Seed");
    let page = sheet["pages"][0]["name"].as_str().unwrap().to_string();
    assert_eq!(sheet["page"], page.as_str());
    assert!(sheet["columns"].to_string().contains("Bulk"), "{sheet}");
    let (status, again) = stack
        .send(
            "GET",
            &at(&format!("/kinds/food/entries/seed/sheet/{page}")),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{again}");
    let (status, _) = stack
        .send(
            "GET",
            &at("/kinds/food/entries/seed/sheet/nothing"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// A GM saves pools of dice in their library, by game system, and nobody
/// else sees them (see The dice pool builder in MVP44.md).
#[tokio::test]
async fn a_gm_saves_pools_of_dice_in_their_library() {
    let (stack, gm) = designing().await;
    let other = stack.sign_in("other", "other@example.org").await;
    let save = |name: &str, dice: &str, system: &str| json!({"name": name, "dice": dice, "system": system});
    let (status, saved) = stack
        .send(
            "POST",
            "/api/v1/pools",
            Some(&gm),
            Some(save("Ambush", "2D100KL1", "uugh")),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{saved}");
    // Kept as the engine writes it.
    assert_eq!(saved["dice"], "2d100kl1");
    let id = saved["id"].as_str().unwrap().to_string();
    stack
        .send(
            "POST",
            "/api/v1/pools",
            Some(&gm),
            Some(save("Omens", "3d[omen]", "dicey")),
        )
        .await;

    // Refused: a die the game system has not, a name of nothing, and
    // notation which is not dice.
    for (body, error) in [
        (
            save("Luck", "1d[luck]", "uugh"),
            "there is no die called `luck`",
        ),
        (save(" ", "1d6", "uugh"), "a pool's name must be"),
        (save("Sum", "1d6 + 2", "uugh"), "`1d6 + 2` adds a number"),
    ] {
        let (status, refused) = stack
            .send("POST", "/api/v1/pools", Some(&gm), Some(body))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
        assert!(
            refused["error"].as_str().unwrap().contains(error),
            "{refused}"
        );
    }

    let (_, listed) = stack
        .send("GET", "/api/v1/pools?system=uugh", Some(&gm), None)
        .await;
    let names: Vec<&str> = listed["pools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Ambush"]);
    let (_, all) = stack.send("GET", "/api/v1/pools", Some(&gm), None).await;
    assert_eq!(all["pools"].as_array().unwrap().len(), 2);

    // Another user sees none of them, and cannot change them.
    let (_, theirs) = stack.send("GET", "/api/v1/pools", Some(&other), None).await;
    assert_eq!(theirs["pools"], json!([]));
    let at = format!("/api/v1/pools/{id}");
    let (status, _) = stack.send("DELETE", &at, Some(&other), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, _) = stack
        .send(
            "POST",
            &at,
            Some(&gm),
            Some(json!({"name": "Goblin arrows"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, listed) = stack
        .send("GET", "/api/v1/pools?system=uugh", Some(&gm), None)
        .await;
    assert_eq!(listed["pools"][0]["name"], "Goblin arrows");
    let (status, _) = stack.send("DELETE", &at, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK);
    let (_, listed) = stack
        .send("GET", "/api/v1/pools?system=uugh", Some(&gm), None)
        .await;
    assert_eq!(listed["pools"], json!([]));
    // Without signing in, there is no library.
    let (status, _) = stack.send("GET", "/api/v1/pools", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
