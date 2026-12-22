//! Who is in a world and who looks after it: its creator, invitations, operators and its members.

use super::*;

#[tokio::test]
async fn the_creator_of_a_world_with_an_automatic_gm_is_a_player_who_looks_after_it() {
    let stack = stack().await;
    let session = stack.sign_in("ann", "ann@example.org").await;
    // Not the GM's token, which would open every secret kept from them.
    let world = json!({"id": "bonk", "system": "uugh", "scenario": "morning_bonk", "seed": 0});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&session), Some(world))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let tokens = &made["tokens"];
    assert!(tokens["player"].is_string(), "{tokens}");
    assert!(tokens.get("gm").is_none(), "{tokens}");
    let (status, tokens) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(&session), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{tokens}");
    assert!(tokens["player"].is_string(), "{tokens}");
    assert!(tokens.get("gm").is_none(), "{tokens}");
    let (status, summary) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&session), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        (&summary["role"], &summary["keeper"]),
        (&json!("player"), &json!(true))
    );
    // The secrets are the GM's, and there is no GM.
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk/time", Some(&session), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&session), None).await;
    let plain = |me: &Value| -> Value {
        me["worlds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| json!({"id": w["id"], "role": w["role"]}))
            .collect()
    };
    assert_eq!(plain(&me), json!([{"id": "bonk", "role": "player"}]));

    // But they can run the table: invite, and start again.
    let (status, _) = stack.invitation(&session, "bonk", "player").await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = stack.invitation(&session, "bonk", "gm").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds/bonk/restart",
            Some(&session),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
}

/// The creator can choose to run a world whose scenario has an automatic
/// GM, and the content says which scenarios have one, so the page can ask
/// (the session at the table, finding 3).
#[tokio::test]
async fn the_creator_of_a_world_with_an_automatic_gm_can_choose_to_be_its_gm() {
    let stack = stack().await;
    let session = stack.sign_in("ann", "ann@example.org").await;
    let (_, content) = stack
        .send("GET", "/api/v1/content", Some(&session), None)
        .await;
    let gm_of = |id: &str| {
        content["scenarios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .map(|s| s["gm"].clone())
    };
    assert_eq!(gm_of("morning_bonk"), Some(json!("auto")));
    assert_eq!(gm_of("gm_bonk"), Some(json!("manual")));

    let create = |id: &str, role: &str| json!({"id": id, "system": "uugh", "scenario": "morning_bonk", "seed": 0, "role": role});
    for (id, role) in [("run", "gm"), ("play", "player")] {
        let (status, made) = stack
            .send(
                "POST",
                "/api/v1/worlds",
                Some(&session),
                Some(create(id, role)),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let (_, summary) = stack
            .send("GET", &format!("/api/v1/worlds/{id}"), Some(&session), None)
            .await;
        assert_eq!(
            (&summary["role"], &summary["keeper"], &summary["gm"]),
            (&json!(role), &json!(true), &json!("auto"))
        );
    }
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds",
            Some(&session),
            Some(create("nobody", "spectator")),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    // A world with a human GM cannot be made with no GM, as only a GM can
    // invite one
    let manual = json!({"id": "stuck", "system": "uugh", "scenario": "gm_bonk", "role": "player"});
    let (status, said) = stack
        .send("POST", "/api/v1/worlds", Some(&session), Some(manual))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("only a GM can invite another"),
        "{said}"
    );
}

/// A creator who is a player looks after the world, but is told no more
/// than a player: a chapter's report says nothing of the world's entities,
/// and a restart answers their own summary (the second pass over the API).
#[tokio::test]
async fn a_creator_who_is_a_player_is_told_no_secrets_by_chapters_or_a_restart() {
    let stack = stack().await;
    let session = stack.sign_in("ann", "ann@example.org").await;
    let next = || Some(json!({ "scenario": "next_morning" }));
    for (id, role, withheld) in [("played", "player", true), ("run", "gm", false)] {
        let made = json!({"id": id, "system": "uugh", "scenario": "morning_bonk", "seed": 0, "role": role});
        let (status, said) = stack
            .send("POST", "/api/v1/worlds", Some(&session), Some(made))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{said}");
        let check = format!("/api/v1/worlds/{id}/chapters/check");
        let (status, report) = stack.send("POST", &check, Some(&session), next()).await;
        assert_eq!(status, StatusCode::OK, "{report}");
        assert_eq!(
            report["withheld"].as_bool().unwrap_or(false),
            withheld,
            "{report}"
        );
        assert_eq!(report["scenario"], json!("next_morning"));
        let carried = report["carried"].as_array().map_or(0, Vec::len);
        assert_eq!(carried == 0, withheld, "{report}");
    }

    let (status, restarted) = stack
        .send(
            "POST",
            "/api/v1/worlds/played/restart",
            Some(&session),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{restarted}");
    let (_, seen) = stack
        .send("GET", "/api/v1/worlds/played", Some(&session), None)
        .await;
    assert_eq!(restarted["last_entry"], seen["last_entry"]);
    assert_eq!(restarted["player"], seen["player"]);
}

#[tokio::test]
async fn a_signed_in_user_is_listed_only_their_own_worlds() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.create(&ann, "anns").await;
    stack.create(&bob, "bobs").await;
    let listed = |token| {
        let stack = &stack;
        async move {
            let (status, said) = stack.send("GET", "/api/v1/worlds", Some(token), None).await;
            assert_eq!(status, StatusCode::OK, "{said}");
            said["worlds"].clone()
        }
    };
    assert_eq!(listed(&ann).await, json!(["anns"]));
    assert_eq!(listed(&bob).await, json!(["bobs"]));
    // The server's token, and its operators, are told of every world
    assert_eq!(
        listed("the server token, long enough to keep").await,
        json!(["anns", "bobs"])
    );
    let admin = stack.sign_in("admin", "admin@example.org").await;
    assert_eq!(listed(&admin).await, json!(["anns", "bobs"]));
}

/// A player's list of worlds says each by its scenario's name, the character
/// they play there and when it was last played, and one which will not open
/// says so (see Who you are in docs/API.md).
#[tokio::test]
async fn me_names_each_worlds_scenario_character_and_last_play_and_one_which_will_not_open() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let made = stack.create_for_two(&ann, "table", 1).await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "table", &made, "player").await;
    // Before a seat, a world is its scenario's name and when it was played
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    let world = &me["worlds"][0];
    assert_eq!(world["scenario"], "Two Bonk", "{me}");
    assert_eq!(world["system"], "uugh", "{me}");
    assert_eq!(world["system_name"], "Uugh!", "{me}");
    assert!(world["last_played"].as_u64().is_some(), "{me}");
    assert!(world["character"].is_null(), "{me}");
    assert!(
        world["opens"].is_null(),
        "opens is said only when false: {me}"
    );
    assert_eq!(stack.claim(&bob, "table", "uugh").await, StatusCode::OK);
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    let world = &me["worlds"][0];
    assert_eq!(world["seat"], "uugh", "{me}");
    assert_eq!(world["character"], "Uugh", "{me}");
    // The GM holds no seat
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&ann), None).await;
    assert!(me["worlds"][0]["character"].is_null(), "{me}");

    // A world of a layout this version cannot read is marked, in both lists
    stack.worlds.close_all();
    let file = stack.dir.path().join("worlds/table.db");
    let worker = stack.worlds.get("table").unwrap();
    for _ in 0..500 {
        if !worker.is_running() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    rusqlite::Connection::open(&file)
        .unwrap()
        .pragma_update(None, "user_version", 1)
        .unwrap();
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert_eq!(me["worlds"][0]["opens"], false, "{me}");
    let (_, listed) = stack.send("GET", "/api/v1/worlds", Some(&bob), None).await;
    assert_eq!(
        listed,
        json!({"worlds": ["table"], "unopened": ["table"], "names": {"table": "Two Bonk"}})
    );
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/table", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

/// A world is named by its GM, shown where its id was: in the summary, in
/// the player's list of worlds and in `GET /me` (see A world's name in
/// SERVER.md). It is the scenario's title where none is given, kept within
/// its limits, changed by the GM alone, and off the Timeline.
#[tokio::test]
async fn a_world_has_a_name_its_gm_chose_which_a_player_is_told() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    // None given: the scenario's title
    let made = stack.create_for_two(&ann, "plain", 1).await;
    stack.invited(&bob, "plain", &made, "player").await;
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert_eq!(me["worlds"][0]["name"], "Two Bonk", "{me}");
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/plain", Some(&bob), None)
        .await;
    assert_eq!(summary["name"], "Two Bonk", "{summary}");

    // One given, with the spaces at its ends taken off
    let body = json!({"id": "friday", "name": "  Friday at the Field ", "system": "uugh", "scenario": "two_bonk", "role": "gm"});
    let (status, created) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    assert_eq!(created["name"], "Friday at the Field", "{created}");
    let tokens = stack.operator_tokens("friday").await;
    stack.invited(&bob, "friday", &tokens, "player").await;
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    let names: Vec<&Value> = me["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| &w["name"])
        .collect();
    assert!(names.contains(&&json!("Friday at the Field")), "{me}");

    // Names which cannot be kept say why, and make no world
    for (name, said) in [
        ("   ", "cannot be empty"),
        (
            "x".repeat(61).as_str(),
            "up to 60 characters, and this one is 61",
        ),
        ("two\nlines", "has a line break"),
    ] {
        let body = json!({"id": "bad", "name": name, "system": "uugh", "scenario": "two_bonk"});
        let (status, answer) = stack
            .send("POST", "/api/v1/worlds", Some(&ann), Some(body))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert!(answer["error"].as_str().unwrap().contains(said), "{answer}");
    }
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bad", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "no world was made");

    // Its GM changes it, and nothing is on the Timeline for it
    let entries = |who: &str| {
        let path = "/api/v1/worlds/friday/timeline?limit=1000".to_string();
        let (stack, who) = (&stack, who.to_string());
        async move {
            let (_, page) = stack.send("GET", &path, Some(&who), None).await;
            page["entries"]
                .as_array()
                .unwrap_or_else(|| panic!("{page}"))
                .len()
        }
    };
    let before = entries(&ann).await;
    let rename = |who: &str, name: &str| {
        let body = json!({ "name": name });
        let (stack, who) = (&stack, who.to_string());
        async move {
            stack
                .send("PUT", "/api/v1/worlds/friday", Some(&who), Some(body))
                .await
        }
    };
    let (status, kept) = rename(&ann, " Saturday at the Field ").await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!(
        kept,
        json!({"id": "friday", "name": "Saturday at the Field"})
    );
    assert_eq!(entries(&ann).await, before);
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    let names: Vec<&Value> = me["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| &w["name"])
        .collect();
    assert!(names.contains(&&json!("Saturday at the Field")), "{me}");
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/friday", Some(&bob), None)
        .await;
    assert_eq!(summary["name"], "Saturday at the Field");
    // A player may not, and a bad name is refused with what is wrong
    let (status, refused) = rename(&bob, "Mine now").await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
    let (status, refused) = rename(&ann, &"y".repeat(61)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    assert!(
        refused["error"].as_str().unwrap().contains("shorten it"),
        "{refused}"
    );
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/friday", Some(&bob), None)
        .await;
    assert_eq!(summary["name"], "Saturday at the Field", "left as it was");
}

/// The GM keeps a link to where the group says when it next meets, which
/// each member is given beside the world, in their list and in its summary,
/// and changes and takes it off; only an https link is kept, and only the
/// GM keeps one (see When the group next meets in docs/server/api-server.md).
#[tokio::test]
async fn the_gm_keeps_a_link_to_the_next_session_for_everyone() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let body = json!({"id": "table", "system": "uugh", "scenario": "two_bonk", "role": "gm"});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let made = stack.operator_tokens("table").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "table", &made, "player").await;
    let path = "/api/v1/worlds/table/next-session";
    let next_of = |who: &str| {
        let (stack, who) = (&stack, who.to_string());
        async move {
            let (_, me) = stack.send("GET", "/api/v1/me", Some(&who), None).await;
            let listed = me["worlds"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["id"] == "table")
                .unwrap()["next_session"]
                .clone();
            let (_, summary) = stack
                .send("GET", "/api/v1/worlds/table", Some(&who), None)
                .await;
            (listed, summary["next_session"].clone())
        }
    };
    assert_eq!(next_of(&bob).await, (Value::Null, Value::Null));
    let link = "https://calendar.example.org/our-group/next";
    let (status, kept) = stack
        .send(
            "PUT",
            path,
            Some(&ann),
            Some(json!({ "link": format!(" {link} ") })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!(kept, json!({ "next_session": link }));
    assert_eq!(next_of(&bob).await, (json!(link), json!(link)));
    assert_eq!(next_of(&ann).await, (json!(link), json!(link)));

    // Only https, with a site, no name or password, and not too long; a
    // player keeps none
    for (bad, said) in [
        ("http://calendar.example.org/next", "only an https: link"),
        ("javascript:alert(1)", "only an https: link"),
        (
            "https://ann:secret@calendar.example.org/",
            "name or password",
        ),
        ("calendar next week", "no spaces"),
        ("", "give a link"),
    ] {
        let (status, refused) = stack
            .send("PUT", path, Some(&ann), Some(json!({ "link": bad })))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {refused}");
        assert!(
            refused["error"].as_str().unwrap().contains(said),
            "{bad}: {refused}"
        );
    }
    let long = format!("https://example.org/{}", "a".repeat(2000));
    let (status, _) = stack
        .send("PUT", path, Some(&ann), Some(json!({ "link": long })))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = stack
        .send(
            "PUT",
            path,
            Some(&bob),
            Some(json!({ "link": "https://elsewhere.example.org/" })),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        next_of(&bob).await,
        (json!(link), json!(link)),
        "left as it was"
    );

    // Taken off
    let (status, gone) = stack.send("DELETE", path, Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK, "{gone}");
    assert_eq!(next_of(&bob).await, (Value::Null, Value::Null));
}

/// A world which fails to open because its file is damaged, or another
/// program holds it, is marked in the player's list as soon as the request
/// which found it so has failed (see Who you are in docs/API.md).
#[tokio::test]
async fn a_world_which_fails_to_open_is_marked_in_the_list_from_then_on() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let made = stack.create_for_two(&ann, "table", 1).await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "table", &made, "player").await;
    // Enough in the file for a page to scribble on
    stack
        .worlds
        .call("table", |g| {
            let uugh = g.by_key("uugh").unwrap();
            for n in 0..30 {
                let edit = charming_rpg_engine::world::Edit::Set {
                    entity: uugh,
                    attribute: "LIF".into(),
                    value: charming_rpg_engine::world::Value::whole(n),
                };
                g.edit(edit, None).unwrap();
            }
        })
        .unwrap();
    stack.worlds.close_all();
    let file = stack.dir.path().join("worlds/table.db");
    let worker = stack.worlds.get("table").unwrap();
    for _ in 0..500 {
        if !worker.is_running() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let mut bytes = std::fs::read(&file).unwrap();
    bytes[4096 * 2..4096 * 3].fill(0xA5);
    std::fs::write(&file, bytes).unwrap();
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert!(me["worlds"][0]["opens"].is_null(), "not yet known: {me}");
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/table", Some(&bob), None)
        .await;
    assert_ne!(status, StatusCode::OK);
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert_eq!(me["worlds"][0]["opens"], false, "{me}");
    let (_, listed) = stack.send("GET", "/api/v1/worlds", Some(&bob), None).await;
    assert_eq!(
        listed,
        json!({"worlds": ["table"], "unopened": ["table"], "names": {"table": "Two Bonk"}})
    );
}

/// A browser sent to sign in while the identity provider is down comes back
/// to the page, which says so, where a client which asks for JSON is given
/// the error (see Signing in in docs/server/signing-in.md).
#[tokio::test]
async fn a_browser_signing_in_while_the_provider_is_down_is_sent_back_with_why() {
    let stack = stack().await;
    stack.script.lock().unwrap().says_issuer = Some("https://evil.test".into());
    let query = form_query(&[
        ("redirect_uri", CALLBACK),
        ("state", "the state"),
        ("code_challenge", CHALLENGE),
    ]);
    let ask = |accept: Option<&'static str>| {
        let mut request = Request::builder()
            .uri(format!("/api/v1/auth/login?{query}"))
            .header(header::HOST, HOST);
        if let Some(accept) = accept {
            request = request.header(header::ACCEPT, accept);
        }
        let router = stack.router.clone();
        let request = request.body(Body::empty()).unwrap();
        async move { router.oneshot(request).await.unwrap() }
    };
    let response = ask(Some("text/html,application/xhtml+xml,*/*;q=0.8")).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let back = response.headers()[header::LOCATION].to_str().unwrap();
    assert!(back.starts_with(&format!("{CALLBACK}?")), "{back}");
    for part in [
        "error=temporarily_unavailable",
        "error_description=Signing+in+is+not+working+now.+Try+again+in+a+moment.",
        "state=the+state",
    ] {
        assert!(back.contains(part), "{part} in {back}");
    }
    assert!(!back.contains("evil.test"), "{back}");
    let response = ask(Some("application/json")).await;
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
    let response = ask(None).await;
    assert_eq!(response.status(), StatusCode::BAD_GATEWAY);
}

#[tokio::test]
async fn a_user_can_be_the_gm_of_one_world_and_a_player_in_another() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let first = stack.create_for_two(&ann, "first", 1).await;
    let second = stack.create_for_two(&ann, "second", 1).await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "first", &first, "gm").await;
    stack.invited(&bob, "second", &second, "player").await;

    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    let ids: Vec<(&str, &str)> = me["worlds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| (w["id"].as_str().unwrap(), w["role"].as_str().unwrap()))
        .collect();
    assert_eq!(ids, [("first", "gm"), ("second", "player")]);
    assert_eq!(
        stack.claim(&bob, "first", "uugh").await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(stack.claim(&bob, "second", "uugh").await, StatusCode::OK);
}

/// An invitation names the seat it is for: whoever holds the code is told
/// whom they play before joining, takes the seat as they join, and People
/// lists the invitation with it (see Invitations in docs/server/roles.md).
#[tokio::test]
async fn an_invitation_can_name_the_seat_it_is_for() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create_for_two(&ann, "table", 1).await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let cy = stack.sign_in("cy", "cy@example.org").await;
    let invite = |body: Value| {
        stack.send(
            "POST",
            "/api/v1/worlds/table/invites",
            Some(&ann),
            Some(body),
        )
    };

    // Only a seat the world has, free, and not for a GM
    assert_eq!(
        invite(json!({"seat": "nobody"})).await.0,
        StatusCode::NOT_FOUND
    );
    let gm_with_seat = json!({"role": "gm", "seat": "ugga"});
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds/table/invites",
            Some(&text(&tokens, "gm")),
            Some(gm_with_seat),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, made) = invite(json!({"seat": "ugga"})).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["invite"]["seat"], "ugga");
    let code = made["code"].as_str().unwrap().to_string();
    let (_, listed) = stack
        .send("GET", "/api/v1/worlds/table/invites", Some(&ann), None)
        .await;
    assert_eq!(listed[0]["seat"], "ugga");

    // Whoever holds the code is told which character it is for
    let (status, told) = stack
        .send(
            "POST",
            "/api/v1/join/check",
            Some(&bob),
            Some(json!({ "code": code })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(told["seat"], "ugga");
    assert!(
        told["seat_name"].as_str().is_some_and(|n| !n.is_empty()),
        "{told}"
    );

    // Joining takes the seat
    let (status, joined) = stack.join(&bob, "table", &code).await;
    assert_eq!(status, StatusCode::OK, "{joined}");
    assert_eq!(joined["seat"], "ugga");
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/table/seats", Some(&ann), None)
        .await;
    let ugga = seats
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["character"] == "ugga")
        .unwrap();
    assert_eq!(ugga["taken"], true);

    // A seat which is held cannot be named, and one invited for and taken
    // meanwhile still lets its invitee in, with no seat
    assert_eq!(
        invite(json!({"seat": "ugga"})).await.0,
        StatusCode::CONFLICT
    );
    let (_, made) = invite(json!({"seat": "uugh"})).await;
    let code = made["code"].as_str().unwrap().to_string();
    assert_eq!(stack.claim(&bob, "table", "uugh").await, StatusCode::OK);
    let (status, joined) = stack.join(&cy, "table", &code).await;
    assert_eq!(status, StatusCode::OK, "{joined}");
    assert!(joined.get("seat").is_none(), "{joined}");
}

#[tokio::test]
async fn being_made_gm_gives_up_your_character() {
    let stack = stack().await;
    let (gm, bob, _, tokens) = stack.table().await;
    assert_eq!(stack.claim(&bob, "table", "ugga").await, StatusCode::OK);
    stack.invited(&bob, "table", &tokens, "gm").await;
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/table/seats", Some(&gm), None)
        .await;
    assert_eq!(seats[1]["taken"], false);
}

#[tokio::test]
async fn an_invitation_works_once_for_that_world_and_only_until_it_runs_out() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    stack.create(&ann, "other").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let cy = stack.sign_in("cy", "cy@example.org").await;

    // A world's tokens are not invitations, even the GM's.
    for token in ["player", "gm"] {
        let (status, _) = stack.join(&bob, "bonk", &text(&tokens, token)).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    let (_, made) = stack.invitation(&ann, "bonk", "player").await;
    let code = made["code"].as_str().unwrap();
    assert_eq!(
        stack.join(&bob, "other", code).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(stack.join(&bob, "bonk", code).await.0, StatusCode::OK);
    assert_eq!(stack.join(&cy, "bonk", code).await.0, StatusCode::FORBIDDEN);

    // Only who looks after a world can invite.
    let (status, _) = stack.invitation(&bob, "bonk", "player").await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (_, late) = stack.invitation(&ann, "bonk", "player").await;
    let week = 7 * 24 * 60 * 60;
    stack.pass_time(week);
    let again = |sub: &str| {
        let mut claims = stack.claims(sub, &format!("{sub}@example.org"));
        claims["exp"] = json!(NOW_SECONDS + week + 600);
        stack.sign(&claims)
    };
    let (ann_token, cy_token) = (again("ann"), again("cy"));
    stack.will_answer(Ok(ann_token));
    let ann = stack.exchange().await.1["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    stack.will_answer(Ok(cy_token));
    let cy = stack.exchange().await.1["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let code = late["code"].as_str().unwrap();
    assert_eq!(stack.join(&cy, "bonk", code).await.0, StatusCode::FORBIDDEN);
    let (_, listed) = stack
        .send("GET", "/api/v1/worlds/bonk/invites", Some(&ann), None)
        .await;
    assert_eq!(listed, json!([]));
}

#[tokio::test]
async fn an_invitation_can_be_taken_back() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let (status, made) = stack.invitation(&ann, "bonk", "player").await;
    assert_eq!(status, StatusCode::CREATED);
    let (_, listed) = stack
        .send("GET", "/api/v1/worlds/bonk/invites", Some(&ann), None)
        .await;
    assert_eq!(listed[0]["id"], made["invite"]["id"]);
    assert!(!listed.to_string().contains(made["code"].as_str().unwrap()));

    let path = format!(
        "/api/v1/worlds/bonk/invites/{}",
        text(&made["invite"], "id")
    );
    assert_eq!(
        stack.send("DELETE", &path, Some(&bob), None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        stack.send("DELETE", &path, Some(&ann), None).await.0,
        StatusCode::OK
    );
    assert_eq!(
        stack.send("DELETE", &path, Some(&ann), None).await.0,
        StatusCode::NOT_FOUND
    );
    let code = made["code"].as_str().unwrap();
    assert_eq!(
        stack.join(&bob, "bonk", code).await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn an_invitation_gives_a_user_its_role() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;

    let (status, said) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert!(said["error"].as_str().unwrap().contains("join"));

    let (status, _) = stack.join(&bob, "bonk", "not a code").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, joined) = stack.invited(&bob, "bonk", &tokens, "player").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(joined, json!({"world": "bonk", "role": "player"}));
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, said) = stack
        .send("GET", "/api/v1/worlds/bonk/time", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        said["error"],
        "only the GM can do this; send the GM's token, or sign in as the GM"
    );

    // An invitation can raise a player to GM, and lowers nobody.
    let (_, joined) = stack.invited(&bob, "bonk", &tokens, "gm").await;
    assert_eq!(joined["role"], "gm");
    let (_, joined) = stack.invited(&bob, "bonk", &tokens, "player").await;
    assert_eq!(joined["role"], "gm");
}

#[tokio::test]
async fn joining_needs_a_session() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let (status, _) = stack
        .join(&text(&tokens, "player"), "bonk", &text(&tokens, "player"))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, said) = stack.join(&ann, "nowhere", "a token").await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
}

#[tokio::test]
async fn world_tokens_still_open_their_world() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let (status, _) = stack
        .send(
            "GET",
            "/api/v1/worlds/bonk",
            Some(&text(&tokens, "player")),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn being_an_operator_gives_no_way_into_a_world() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.create(&ann, "bonk").await;
    let admin = stack.sign_in("root", "admin@example.ORG").await;
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

/// The server's users are for its operators alone (see The server's users
/// in docs/server/signing-in.md), checked on the server.
#[tokio::test]
async fn operators_list_the_servers_users_and_nobody_else_can() {
    let (stack, _) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.sign_in("gail", "gm@example.org").await;
    let (status, said) = stack.send("GET", "/api/v1/users", Some(&ann), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    let (status, _) = stack.send("GET", "/api/v1/users", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = stack
        .send(
            "GET",
            "/api/v1/users",
            Some("the server token, long enough to keep"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["lists_gms"], true);
    let root = listed(&list, "root");
    assert_eq!(
        (&root["operator"], &root["gm"]),
        (&json!(true), &json!(true))
    );
    let gail = listed(&list, "gail");
    assert_eq!(
        (&gail["named_gm"], &gail["gm"]),
        (&json!(true), &json!(true))
    );
    let a = listed(&list, "ann");
    assert_eq!(a["email"], "ann@example.org");
    assert_eq!((&a["gm"], &a["blocked"]), (&json!(false), &json!(false)));
    assert_eq!(a["first_seen"], NOW_SECONDS * 1000);
    let ids: Vec<&str> = list["users"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| u["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["ann", "gail", "root"]);
}

/// A GM made by an operator may make worlds at once, without signing in
/// again, and stops at once when it is taken away; the server's own list
/// cannot be changed from the page, nor an operator change themselves.
#[tokio::test]
async fn an_operator_makes_a_gm_and_takes_it_away() {
    let (stack, _) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.sign_in("gail", "gm@example.org").await;
    let make =
        |id: &str| json!({"id": id, "system": "uugh", "scenario": "morning_bonk", "seed": 0});
    let (status, _) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(make("first")))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let gm = |on: bool| Some(json!({ "gm": on }));
    let (status, ann_now) = stack
        .send("PUT", "/api/v1/users/ann/gm", Some(&admin), gm(true))
        .await;
    assert_eq!(status, StatusCode::OK, "{ann_now}");
    assert_eq!(
        (&ann_now["made_gm"], &ann_now["gm"]),
        (&json!(true), &json!(true))
    );
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(make("second")))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&ann), None).await;
    assert_eq!(me["user"]["gm"], true);

    let (status, _) = stack
        .send("PUT", "/api/v1/users/ann/gm", Some(&admin), gm(false))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(make("third")))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Not ann's to ask, nor the server's settings to change, nor oneself
    let (status, _) = stack
        .send("PUT", "/api/v1/users/ann/gm", Some(&ann), gm(true))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, said) = stack
        .send("PUT", "/api/v1/users/gail/gm", Some(&admin), gm(false))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("--oidc-gms"),
        "{said}"
    );
    let (status, _) = stack
        .send("PUT", "/api/v1/users/root/gm", Some(&admin), gm(false))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = stack
        .send("PUT", "/api/v1/users/nobody/gm", Some(&admin), gm(true))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Each change is recorded, newest first, with who made it
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    let acts = list["acts"].as_array().unwrap();
    assert_eq!(acts[0]["said"], "Took GM from ann@example.org");
    assert_eq!(acts[1]["said"], "Made ann@example.org a GM");
    assert_eq!(acts[0]["operator_name"], "admin@example.org");
    assert_eq!(acts[0]["act"], "unmade_gm");
    assert_eq!(acts[0]["subject"], "ann");
}

/// A blocked user's session ends at once, and they cannot sign in or
/// refresh; their places in worlds are kept, and unblocking lets them in.
#[tokio::test]
async fn a_blocked_user_is_signed_out_and_kept_out() {
    let (stack, users) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    users
        .add_member("bonk", "ann", Role::Player, false)
        .unwrap();
    let block = |on: bool| Some(json!({ "blocked": on }));
    let (status, now) = stack
        .send(
            "PUT",
            "/api/v1/users/ann/blocked",
            Some(&admin),
            block(true),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{now}");
    assert_eq!(now["blocked"], true);

    let (status, _) = stack.send("GET", "/api/v1/me", Some(&ann), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    let (status, said) = stack.exchange().await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .contains("stopped this account"),
        "{said}"
    );
    stack.will_answer(Ok(stack.sign(&stack.claims("ann", "ann@example.org"))));
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/auth/refresh",
            None,
            Some(json!({"refresh_token": "a refresh"})),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Nor an operator, a named GM or oneself
    for who in ["root", "nobody"] {
        let (status, _) = stack
            .send(
                "PUT",
                &format!("/api/v1/users/{who}/blocked"),
                Some(&admin),
                block(true),
            )
            .await;
        assert_ne!(status, StatusCode::OK, "{who}");
    }

    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/users/ann/blocked",
            Some(&admin),
            block(false),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // Unblocked, the session from before is still ended
    assert_eq!(stack.status_of_me(&ann).await, StatusCode::UNAUTHORIZED);
    stack.pass_time(1);
    let again = stack.sign_in("ann", "ann@example.org").await;
    let (status, me) = stack.send("GET", "/api/v1/me", Some(&again), None).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["user"]["id"], "ann");
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(listed(&list, "ann")["worlds"][0]["id"], "bonk");
    assert_eq!(list["acts"][0]["said"], "Unblocked ann@example.org");
    assert_eq!(list["acts"][1]["said"], "Blocked ann@example.org");
}

/// Removing a user says first what it takes, is refused while they are a
/// world's only GM, and then takes their library and places, and ends their
/// session.
#[tokio::test]
async fn removing_a_user_says_what_goes_and_spares_a_world_its_gm() {
    let (stack, users) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.sign_in("bob", "bob@example.org").await;
    users.add_member("crypt", "ann", Role::Gm, true).unwrap();
    let hero = Character {
        id: "hero".into(),
        system: "uugh".into(),
        system_version: "1.0.0".into(),
        name: "Hero".into(),
        attributes: BTreeMap::new(),
        created: 0,
        updated: 0,
        checked: None,
        items: Vec::new(),
        entity_type: None,
        made_from: None,
        edits: Vec::new(),
        edits_played: 0,
        sent_back: None,
        shown_to_gms: false,
        portrait: None,
    };
    users.add_character("ann", &hero).unwrap();

    let (status, what) = stack
        .send("GET", "/api/v1/users/ann/removal", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{what}");
    assert_eq!(what["characters"], 1);
    assert_eq!(
        what["worlds"][0],
        json!({"id": "crypt", "role": "gm", "only_gm": true})
    );
    assert!(
        what["refused"]
            .as_str()
            .unwrap()
            .contains("only GM of crypt"),
        "{what}"
    );
    let (status, _) = stack
        .send("DELETE", "/api/v1/users/ann", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    users.add_member("crypt", "bob", Role::Gm, false).unwrap();
    let (_, what) = stack
        .send("GET", "/api/v1/users/ann/removal", Some(&admin), None)
        .await;
    assert_eq!(what["refused"], Value::Null, "{what}");
    let (status, said) = stack
        .send("DELETE", "/api/v1/users/ann", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(users.characters("ann").unwrap(), []);
    assert_eq!(users.members("crypt").unwrap().len(), 1);
    let (status, _) = stack.send("GET", "/api/v1/me", Some(&ann), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert!(
        list["users"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["id"] != "ann")
    );
    assert_eq!(
        list["acts"][0]["said"],
        "Removed ann@example.org, with 1 character, 0 drafts, 0 designs and 0 pools, from 1 world"
    );
    // An operator cannot remove themselves
    let (status, _) = stack
        .send("DELETE", "/api/v1/users/root", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

/// What an operator does to a world is recorded too.
#[tokio::test]
async fn an_operators_acts_on_worlds_are_recorded() {
    let (stack, _) = operated().await;
    let ann = stack.sign_in("gail", "gm@example.org").await;
    stack.create(&ann, "bonk").await;
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk",
            Some("the server token, long enough to keep"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let admin = stack.sign_in("root", "admin@example.org").await;
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(list["acts"][0]["said"], "Removed the world bonk");
    assert_eq!(list["acts"][0]["operator_name"], "the server's token");
    assert_eq!(list["acts"][1]["said"], "Replaced the tokens of bonk");
}

#[tokio::test]
async fn an_unverified_email_makes_nobody_an_operator() {
    let stack = stack().await;
    let mut claims = stack.claims("mallory", "admin@example.org");
    claims["email_verified"] = json!(false);
    stack.will_answer(Ok(stack.sign(&claims)));
    let (_, signed) = stack.exchange().await;
    assert_eq!(signed["user"]["admin"], false);
    let session = signed["access_token"].as_str().unwrap();
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.create(&ann, "bonk").await;
    let (status, _) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(session), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn replacing_tokens_is_for_the_gm_and_operators_and_turns_out_who_joined() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "player").await;

    let (status, _) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, waiting) = stack.invitation(&ann, "bonk", "player").await;
    let (status, _) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let code = waiting["code"].as_str().unwrap();
    assert_eq!(
        stack.join(&bob, "bonk", code).await.0,
        StatusCode::FORBIDDEN,
        "invitations go with the tokens"
    );
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let admin = stack.sign_in("root", "admin@example.org").await;
    let (status, new) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack.invited(&bob, "bonk", &tokens, "player").await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "the old GM token has gone"
    );
    let (status, _) = stack.invited(&bob, "bonk", &new, "player").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn the_gm_sees_who_belongs_and_turns_out_one_person() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let cy = stack.sign_in("cy", "cy@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "player").await;
    stack.invited(&cy, "bonk", &tokens, "player").await;

    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk/members", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, members) = stack
        .send("GET", "/api/v1/worlds/bonk/members", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        members[1],
        json!({
            "id": "bob", "email": "bob@example.org", "name": "bob",
            "role": "player", "creator": false, "online": false,
        })
    );
    assert_eq!(members[0]["role"], "player");
    assert_eq!(members[0]["creator"], true);

    // Bob cannot do this to Cy, but the GM can do it to Bob, with the
    // token he joined with replaced, so that he stays out and Cy stays in.
    let (status, _) = stack
        .send("DELETE", "/api/v1/worlds/bonk/members/cy", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/bob",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/bob",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds/bonk/tokens?keep_members=true",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack.invited(&bob, "bonk", &tokens, "player").await;
    assert_eq!(
        status,
        StatusCode::UNAUTHORIZED,
        "the old GM token has gone"
    );
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&cy), None)
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_member_can_leave_and_a_creator_stays() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "gm").await;

    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/ann",
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/ann",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/bob",
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert_eq!(me["worlds"], json!([]));
}

/// A session needs the users' database to say what it is in a world, unless
/// its roles and seats were read since a member last changed, and kept.
#[tokio::test]
async fn a_lost_users_database_stops_sessions_and_not_tokens() {
    let users = Arc::new(Flaky::default());
    let stack = stack_with(users.clone()).await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    // Making a world changes its members, so lets go of what bonk's were
    stack.create(&ann, "bonk_two").await;
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk_two", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    users.down.store(true, Ordering::SeqCst);

    let (status, value) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{value}");
    let (status, value) = stack
        .send("GET", "/api/v1/worlds/bonk_two", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK, "kept: {value}");
    let (status, _) = stack
        .send(
            "GET",
            "/api/v1/worlds/bonk",
            Some(&text(&tokens, "player")),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn members_in_a_file_move_to_the_database_once() {
    let (issuer, _script) = start_provider().await;
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(NOW_SECONDS * 1000));
    let users = Arc::new(MemoryUsers::new());
    let with_users = || {
        let mut config = config(&issuer, &dir, &now_ms);
        if let Some(oidc) = &mut config.oidc {
            oidc.users = users.clone();
        }
        Worlds::new(config).unwrap()
    };
    with_users()
        .create("bonk", "uugh", "morning_bonk", Some(0))
        .unwrap();
    let file = dir.path().join("worlds/bonk.members.json");
    let filed = r#"{"ann": {"role": "gm", "email": "ann@example.org", "creator": true},
                    "bob": {"role": "player"}}"#;
    std::fs::write(&file, filed).unwrap();

    with_users();
    assert!(!file.exists());
    assert_eq!(users.member_role("bonk", "ann").unwrap(), Some(Role::Gm));
    assert_eq!(
        users.member_role("bonk", "bob").unwrap(),
        Some(Role::Player)
    );
    let members = users.members("bonk").unwrap();
    assert!(members[0].creator && !members[1].creator);
    assert_eq!(members[0].email.as_deref(), Some("ann@example.org"));
}

#[tokio::test]
async fn removing_a_world_removes_its_members() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.create(&ann, "bonk").await;
    let (status, _) = stack
        .send("DELETE", "/api/v1/worlds/bonk", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.create(&bob, "bonk").await;
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/bonk", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&ann), None).await;
    assert_eq!(me["worlds"], json!([]));
}

#[tokio::test]
async fn the_servers_records_hold_no_session_or_secret() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.create(&ann, "bonk").await;
    for file in std::fs::read_dir(stack.dir.path().join("worlds")).unwrap() {
        // The file store's folder holds pictures and sounds, which are tested
        // in assets.rs
        let path = file.unwrap().path();
        if path.is_dir() {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for private in [ann.as_str(), CLIENT_SECRET, "ann@example.org"] {
            assert!(!text.contains(private));
        }
    }
}

/// A user asks the operators to remove their account (see Asking the operator
/// to remove an account in docs/server/signing-in.md): asking twice is one
/// request, only the user sees or changes their own, only an operator lists
/// requests or turns one down, and removing the user clears it.
#[tokio::test]
async fn a_user_asks_an_operator_to_remove_their_account() {
    let (stack, _users) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let mine = "/api/v1/users/ann/removal-request";

    let (status, said) = stack.send("GET", mine, Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said.get("asked").is_none(), "{said}");

    // Asking twice keeps the one request, as it was first asked
    let (status, first) = stack.send("PUT", mine, Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let at = first["asked"].as_u64().unwrap();
    stack.pass_time(5);
    let (_, second) = stack.send("PUT", mine, Some(&ann), None).await;
    assert_eq!(second["asked"], at, "{second}");

    // Another user cannot see, ask or withdraw it, and nor can an operator
    // through the user's own routes
    for (who, session) in [("bob", &bob), ("root", &admin)] {
        for method in ["GET", "PUT", "DELETE"] {
            let (status, said) = stack.send(method, mine, Some(session), None).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{who} {method}: {said}");
        }
    }
    let (status, _) = stack.send("GET", mine, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, still) = stack.send("GET", mine, Some(&ann), None).await;
    assert_eq!(still["asked"], at, "{still}");

    // Only an operator lists requests or turns one down
    let turn = "/api/v1/users/ann/removal-request/turn-down";
    let (status, _) = stack.send("POST", turn, Some(&bob), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack.send("POST", turn, Some(&ann), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack.send("GET", "/api/v1/users", Some(&bob), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(listed(&list, "ann")["removal_asked"], at, "{list}");
    assert!(
        listed(&list, "bob").get("removal_asked").is_none(),
        "{list}"
    );

    // Turned down: it no longer waits, the user is told, and it is among what
    // operators did
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/users/nobody/removal-request/turn-down",
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/users/bob/removal-request/turn-down",
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "bob asked nothing");
    let (status, down) = stack.send("POST", turn, Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK, "{down}");
    assert!(down.get("asked").is_none(), "{down}");
    assert!(down["turned_down"].as_u64().is_some(), "{down}");
    let (status, _) = stack.send("POST", turn, Some(&admin), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, told) = stack.send("GET", mine, Some(&ann), None).await;
    assert!(told["turned_down"].as_u64().is_some(), "{told}");
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert!(
        listed(&list, "ann").get("removal_asked").is_none(),
        "{list}"
    );
    assert_eq!(
        list["acts"][0]["said"],
        "Turned down ann@example.org's request to remove their account"
    );

    // Asked again, taken back, asked again, and removed: nothing is left
    stack.send("PUT", mine, Some(&ann), None).await;
    let (status, back) = stack.send("DELETE", mine, Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert!(back.get("asked").is_none() && back.get("turned_down").is_none());
    stack.send("PUT", mine, Some(&ann), None).await;
    let (status, _) = stack
        .send("DELETE", "/api/v1/users/ann", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert!(
        list["users"]
            .as_array()
            .unwrap()
            .iter()
            .all(|u| u["id"] != "ann"),
        "{list}"
    );
    // They sign in again as a new user, with no request
    stack.pass_time(1);
    let again = stack.sign_in("ann", "ann@example.org").await;
    let (_, fresh) = stack.send("GET", mine, Some(&again), None).await;
    assert!(
        fresh.get("asked").is_none() && fresh.get("turned_down").is_none(),
        "{fresh}"
    );
}

/// The operator's contact is shown where the first sign-in page says to ask
/// them, and the page says when there is none; only an operator sets it.
#[tokio::test]
async fn the_operators_contact_is_shown_on_the_first_page_and_set_by_operators_alone() {
    let (stack, _users) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let kept = |page: &Value| {
        page["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "kept")
            .unwrap()["text"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (_, page) = stack.send("GET", "/api/v1/welcome", Some(&ann), None).await;
    let before = page["version"].clone();
    assert!(kept(&page).contains("Remove my account"), "{page}");
    assert!(
        kept(&page).contains("The operator has given no contact here"),
        "{page}"
    );

    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&ann),
            Some(json!({"contact": "ann@example.org"})),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, said) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&admin),
            Some(json!({"contact": "ask Sam on the group's Discord"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["contact"], "ask Sam on the group's Discord");
    let (_, page) = stack.send("GET", "/api/v1/welcome", Some(&ann), None).await;
    assert!(
        kept(&page).contains("You can also reach them at ask Sam on the group's Discord."),
        "{page}"
    );
    assert_ne!(
        page["version"], before,
        "a changed contact shows the page again"
    );
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert!(
        list["acts"][0]["said"]
            .as_str()
            .unwrap()
            .contains("how to reach the operator"),
        "{list}"
    );

    // Too long is refused; emptied, it is none again
    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&admin),
            Some(json!({"contact": "x".repeat(301)})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&admin),
            Some(json!({})),
        )
        .await;
    let (_, page) = stack.send("GET", "/api/v1/welcome", Some(&ann), None).await;
    assert!(
        kept(&page).contains("The operator has given no contact here"),
        "{page}"
    );
    assert_eq!(page["version"], before);
}
