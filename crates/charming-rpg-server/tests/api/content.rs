//! What content there is: listed, checked, graphed, and layers chosen over it.

use super::*;

#[tokio::test]
async fn pictures_come_only_from_an_art_folder() {
    let server = server();
    let good = server.status_of("/art/kinetic_campus/leap.webp").await;
    assert_eq!(good, StatusCode::OK);
    for bad in [
        "/art/kinetic_campus/..%2Fsystem.charmrpg",
        "/art/kinetic_campus/system.charmrpg",
        "/art/kinetic_campus/nothing.webp",
        "/art/uugh/leap.webp",
        "/art/nowhere/leap.webp",
    ] {
        assert_ne!(server.status_of(bad).await, StatusCode::OK, "{bad}");
    }
}

/// `content/systems/Kinetic Campus` has a space in its name on purpose, to
/// show paths with them work. It is known by the id its game system gives.
#[tokio::test]
async fn a_system_in_a_directory_with_a_space_can_be_checked_and_played() {
    let server = server();
    let check = server
        .post(
            "/api/v1/content/check",
            json!({ "system": "kinetic_campus", "scenario": "campus_dash" }),
        )
        .await;
    assert_eq!(check["ok"], json!(true), "{check}");
    let body = json!({ "id": "dash", "system": "kinetic_campus", "scenario": "campus_dash" });
    let (status, world) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{world}");
    assert_eq!(
        world["summary"]["system"],
        json!("kinetic_campus"),
        "{world}"
    );
}

#[tokio::test]
async fn content_is_listed_and_checked() {
    let server = server();
    let mut content = server.get("/api/v1/content").await;
    // Each says what it is (new in 1.48.0), in its own words
    let systems = content["systems"].as_array_mut().unwrap();
    for system in systems.iter_mut() {
        let about = system.as_object_mut().unwrap().remove("description");
        assert!(
            about.is_some_and(|d| d.as_str().is_some_and(|d| d.len() > 20)),
            "{system}"
        );
    }
    assert_eq!(
        content["systems"],
        json!([
            { "id": "dicey", "name": "Dicey", "version": "0.1.0", "kind": "example", "creation": "Make a character" },
            { "id": "kinetic_campus", "name": "Kinetic Campus", "version": "0.1.0", "kind": "example", "creation": "Enrol" },
            { "id": "lanterns", "name": "Lanterns", "version": "0.1.0", "kind": "example", "creation": "Join the crew" },
            { "id": "pipsqueak", "name": "Pipsqueak", "version": "0.1.0", "kind": "game", "creation": "Make a mouse" },
            { "id": "uugh", "name": "Uugh!", "version": "0.1.0", "kind": "example" },
            { "id": "vigil", "name": "Vigil", "version": "0.1.0", "kind": "example" },
            { "id": "whiskers", "name": "Whiskers", "version": "0.1.0", "kind": "example" }
        ])
    );
    assert_eq!(
        content["scenarios"],
        json!([
            { "id": "bonk_field", "name": "Bonk Field", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "bunny_trouble", "name": "Bunny Trouble", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "campus_crowd", "name": "Campus Crowd", "version": "0.1.0", "system": "kinetic_campus", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "campus_dash", "name": "Campus Dash", "version": "0.1.0", "system": "kinetic_campus", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "campus_enrol", "name": "Campus Enrol", "version": "0.1.0", "system": "kinetic_campus", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "campus_rivals", "name": "Campus Rivals", "version": "0.1.0", "system": "kinetic_campus", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "cheese_run", "name": "The Cheese Run", "version": "0.1.0", "system": "whiskers", "gm": "auto" },
            { "id": "dicey_start", "name": "Dicey Start", "version": "0.1.0", "system": "dicey", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "gm_bonk", "name": "Two Bonk with a GM", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "manual" },
            { "id": "lanterns_quay", "name": "Lanterns Quay", "version": "0.1.0", "system": "lanterns", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "morning_bonk", "name": "Morning Bonk", "version": "0.1.0", "description": "Uugh wakes in a cave, with a rabbit outside to bonk before breakfast.", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "next_morning", "name": "Next Morning", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "pipsqueak_bell", "name": "The Dinner Bell", "version": "0.1.0", "description": "Three mice leave a hamlet for a stolen brass bell: a journey over a meadow, a toolshed's cellar of six rooms with rats, a spider and a trap, a magic sword, and home for XP and a level. The three mice begin with 700 XP from earlier jobs, so the bell takes each to Level 2.", "system": "pipsqueak", "min_system_version": "0.1.0", "gm": "manual", "content_notes": ["spiders", "rats", "being wrapped in a web", "dark rooms"] },
            { "id": "pipsqueak_burrow", "name": "The Burrow", "version": "0.1.0", "description": "Two mice in a burrow with a rat, to try saves with advantage and disadvantage, what a failed save costs, and Conditions.", "system": "pipsqueak", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "pipsqueak_cat", "name": "The Marmalade Tax", "version": "0.1.0", "description": "A warband of twenty-four mice and a captain and her herald face a ginger cat who wants a tithe: pledge fealty and bribe him, or fight at the warband's scale.", "system": "pipsqueak", "min_system_version": "0.1.0", "gm": "manual", "content_notes": ["a cat", "a mouse eaten", "a tithe"] },
            { "id": "pipsqueak_site", "name": "The Sunken Cellar", "version": "0.1.0", "description": "Three mice at the mouth of a sunken cellar, with spell tablets and a magic sword, to try casting, creatures with their own critical damage, hirelings, a hoard, a journey and the GM's generators.", "system": "pipsqueak", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "swap_bonk", "name": "Swap Bonk", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "two_bonk", "name": "Two Bonk", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "vigil_night", "name": "Vigil Night", "version": "0.1.0", "system": "vigil", "min_system_version": "0.1.0", "gm": "auto" },
            { "id": "woolly_morning", "name": "Woolly Morning", "version": "0.1.0", "system": "uugh", "min_system_version": "0.1.0", "gm": "auto" }
        ])
    );
    // Content Layers, each loaded with what it is over (new in 1.137.0)
    assert_eq!(
        content["layers"],
        json!([
            { "id": "fierce_rabbit", "name": "Fierce Rabbit", "version": "0.1.0", "description": "The rabbit outside the cave is stronger, and bites.", "system": "uugh", "scenario": "morning_bonk" },
            { "id": "generous_dicey", "name": "Generous Dicey", "version": "0.1.0", "description": "Sixteen attribute points for a new character, where the game gives fourteen.", "system": "dicey" },
            { "id": "house_rules", "name": "House Rules", "version": "0.1.0", "description": "Stones hit harder, and a big bone to bonk with.", "system": "uugh" }
        ])
    );
    let check = server
        .post(
            "/api/v1/content/check",
            json!({ "system": "uugh", "scenario": "morning_bonk" }),
        )
        .await;
    assert_eq!(check, json!({ "ok": true, "errors": [], "report": "" }));
}

/// The GM sees a world's layers and what they could be, changes them in
/// play after a preview, and a chapter keeps those under its scenario (see
/// Content Layers in docs/dsl/content-layers.md).
#[tokio::test]
async fn a_worlds_layers_change_in_play_and_go_on_into_the_next_chapter() {
    let server = server();
    let body = json!({ "id": "camp", "system": "uugh", "scenario": "morning_bonk", "seed": "1" });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let gm = made["tokens"]["gm"].as_str().unwrap().to_string();
    let send = |method: &'static str, uri: &'static str, body: Option<Value>| {
        let gm = gm.clone();
        let server = &server;
        async move { server.send_with(Some(&gm), method, uri, body).await }
    };
    let (status, now) = send("GET", "/api/v1/worlds/camp/layers", None).await;
    assert_eq!(status, StatusCode::OK, "{now}");
    assert_eq!(now["layers"], json!([]));
    let offered: Vec<&str> = now["available"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap())
        .collect();
    assert_eq!(offered, ["fierce_rabbit", "house_rules"]);

    let wanted = json!({ "under": ["house_rules"], "over": ["fierce_rabbit"] });
    let (status, preview) = send(
        "POST",
        "/api/v1/worlds/camp/layers/check",
        Some(wanted.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert!(
        preview["changed"]
            .as_array()
            .unwrap()
            .contains(&json!("Stone's BONK goes from 1 to 2")),
        "{preview}"
    );
    let (status, done) = send("PUT", "/api/v1/worlds/camp/layers", Some(wanted)).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    let (_, now) = send("GET", "/api/v1/worlds/camp/layers", None).await;
    let ids: Vec<&str> = now["layers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["house_rules", "fierce_rabbit"]);
    assert!(
        now["patched"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["patch"] == "harder_stones"),
        "{now}"
    );

    // The next chapter keeps the house rules under it, and drops the
    // rabbit's, which was over Morning Bonk alone
    let next = json!({ "scenario": "next_morning" });
    let (status, report) = send("POST", "/api/v1/worlds/camp/chapters/check", Some(next)).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["layers_kept"], json!(["House Rules"]));
    assert_eq!(report["layers_dropped"], json!(["Fierce Rabbit"]));
}

/// A world made with Content Layers plays the house rules, and Explain
/// names the patch which gave a value (see Content Layers in docs/dsl/content-layers.md).
#[tokio::test]
async fn a_world_is_made_with_layers() {
    let server = server();
    let body = json!({
        "id": "house", "system": "uugh", "scenario": "morning_bonk", "seed": "1",
        "under": ["house_rules"], "over": ["fierce_rabbit"],
    });
    let (status, made) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let gm = made["tokens"]["gm"].as_str().unwrap();
    let (status, why) = server
        .send_with(
            Some(gm),
            "GET",
            "/api/v1/worlds/house/entities/stone/explain/BONK",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{why}");
    assert_eq!(why["value"], "2");
    assert_eq!(
        why["set_by"],
        json!({ "layer": "House Rules", "patch": "harder_stones", "was": "1" })
    );

    // A layer which is not there, or goes only over, is said
    let body = json!({
        "id": "nowhere", "system": "uugh", "scenario": "morning_bonk", "under": ["no_such"],
    });
    let (status, refused) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{refused}");
    let body = json!({
        "id": "wrong", "system": "uugh", "scenario": "morning_bonk", "under": ["fierce_rabbit"],
    });
    let (status, refused) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("so it goes over it, not under it"),
        "{refused}"
    );
}

/// The graph of a game system and scenario answers the questions the page's
/// Graph view asks (see The graph in MVP44.md).
#[tokio::test]
async fn the_graph_answers_its_questions() {
    // A server with no token and no sign-in shows it to no one
    let open = server();
    let (status, said) = open
        .send_with(
            None,
            "GET",
            "/api/v1/content/graph?system=uugh&scenario=morning_bonk",
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("shows it to no one"),
        "{said}"
    );

    let server = server_with_token(content(), tempfile::tempdir().unwrap(), Some(SERVER_TOKEN));
    let content = "system=uugh&scenario=morning_bonk";
    let up = ask(
        &server,
        &format!("/api/v1/content/graph?{content}&focus=LIF&look=up"),
    )
    .await;
    let ids: Vec<&str> = up["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["attribute:being.LIF", "procedure:bonk"], "{up}");
    assert_eq!(
        up["wires"],
        json!([{
            "from": "procedure:bonk",
            "to": "attribute:being.LIF",
            "kind": "changes",
            "made_by": [{ "file": "systems/uugh/procedures.charmrpg", "line": 150, "block": "procedure:bonk" }]
        }])
    );
    // Where each node is drawn, for the page
    assert_eq!(up["layout"]["nodes"].as_array().unwrap().len(), 2, "{up}");
    // Where it is written, within the content, not the server's own folders
    assert_eq!(
        up["nodes"][1]["at"],
        json!("systems/uugh/procedures.charmrpg:139")
    );
    assert!(up["layout"]["width"].as_i64().unwrap() > 0);

    // Kinds left out, and one which is no kind
    let hidden = ask(
        &server,
        &format!("/api/v1/content/graph?{content}&focus=LIF&look=up&steps=2&hide=action,command"),
    )
    .await;
    assert!(
        hidden["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["kind"] != "action" && n["kind"] != "command"),
        "{hidden}"
    );
    let (status, said) = server
        .send_with(
            Some(SERVER_TOKEN),
            "GET",
            &format!("/api/v1/content/graph?{content}&hide=blocks"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .starts_with("`blocks` is no kind of card or wire"),
        "{said}"
    );
    let roll = ask(
        &server,
        &format!("/api/v1/content/graph?{content}&roll=action:throw"),
    )
    .await;
    assert!(
        roll["nodes"].to_string().contains("outcome:skill"),
        "{roll}"
    );
    let path = ask(
        &server,
        &format!("/api/v1/content/graph?{content}&from=action:throw&to=LIF"),
    )
    .await;
    assert_eq!(path["nodes"].as_array().unwrap().len(), 3, "{path}");

    let (status, said) = server
        .send_with(
            Some(SERVER_TOKEN),
            "GET",
            &format!("/api/v1/content/graph?{content}&focus=LIFE"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(said["error"], json!("nothing in the game is called `LIFE`"));
    let (status, said) = server
        .send_with(
            Some(SERVER_TOKEN),
            "GET",
            &format!("/api/v1/content/graph?{content}&focus=LIF&look=sideways"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, _) = server
        .send_with(
            Some(SERVER_TOKEN),
            "GET",
            &format!("/api/v1/content/graph?{content}&focus=LIF&roll=throw"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let findings = ask(&server, &format!("/api/v1/content/findings?{content}")).await;
    assert_eq!(findings, json!({ "findings": [] }));
    // A block as it is written, with the comment above it
    let block = ask(
        &server,
        &format!("/api/v1/content/graph/block?{content}&node=procedure:bonk"),
    )
    .await;
    assert_eq!(block["file"], json!("systems/uugh/procedures.charmrpg"));
    let text = block["text"].as_str().unwrap();
    assert!(
        text.starts_with("# Damage, used by Hit and Throw."),
        "{text}"
    );
    assert!(text.contains("procedure \"bonk\" {"), "{text}");
    assert!(text.ends_with('}'), "{text}");
    // A block made from a table's row gives its row, column by column
    let stone = ask(
        &server,
        &format!("/api/v1/content/graph/block?{content}&node=definition:stone"),
    )
    .await;
    assert_eq!(stone["file"], json!("systems/uugh/items.csv"));
    assert_eq!(stone["line"], json!(3));
    assert_eq!(stone["fields"][0], json!(["id", "stone"]));
    assert_eq!(stone["fields"][4], json!(["BONK", "1"]));
    assert_eq!(stone["made_from"], json!("definition:item"));
    let (status, _) = server
        .send_with(
            Some(SERVER_TOKEN),
            "GET",
            &format!("/api/v1/content/graph/block?{content}&node=action:nothing"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let states = ask(
        &server,
        &format!("/api/v1/content/states?{content}&focus=BONKED"),
    )
    .await;
    assert_eq!(states["states"][0]["id"], json!("attribute:being.BONKED"));
    assert_eq!(states["states"][0]["no_way_out"], json!(["true"]));
}

#[tokio::test]
async fn content_errors_say_where_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(
        root.join("systems/s/system.charmrpg"),
        "system \"s\" {\n  name = \"S\"\n  version = \"1\"\n}\nentity_type \"t\" {\n  attribute \"A\" {\n    type = numbr\n  }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        "scenario \"sc\" {\n  name = \"Sc\"\n  system = s\n  player = p\n}\n",
    )
    .unwrap();
    let server = server_with(root, dir);
    let check = server
        .post(
            "/api/v1/content/check",
            json!({ "system": "s", "scenario": "sc" }),
        )
        .await;
    assert_eq!(check["ok"], false);
    let typo = check["errors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["file"] == "systems/s/system.charmrpg")
        .unwrap_or_else(|| panic!("{check}"));
    assert_eq!(typo["line"], 7);
    assert!(
        check["report"].as_str().unwrap().contains("numbr"),
        "{check}"
    );
    let (status, value) = server
        .send(
            "POST",
            "/api/v1/worlds",
            Some(json!({ "id": "w", "system": "s", "scenario": "sc" })),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        value["error"].as_str().unwrap().contains("numbr"),
        "{value}"
    );
}
