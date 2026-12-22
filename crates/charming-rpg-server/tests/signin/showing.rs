//! What users see of each other's: an invitation's world, characters shown to GMs, and who may act on a world.

use super::*;

/// One signed in with an invitation's code is told the world's name, and
/// the role it gives, before using it, which uses nothing up; a code which
/// would not join tells nothing (see Invitations in docs/server/roles.md).
#[tokio::test]
async fn an_invitation_says_its_world_by_name_before_it_is_used() {
    let stack = stack().await;
    let (gina, _, _, _) = stack.table().await;
    let (status, renamed) = stack
        .send(
            "PUT",
            "/api/v1/worlds/table",
            Some(&gina),
            Some(json!({ "name": "Friday at the Field" })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{renamed}");
    let (status, made) = stack.invitation(&gina, "table", "player").await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let code = text(&made, "code");
    let dee = stack.sign_in("dee", "dee@example.org").await;
    let check = |who: Option<String>, code: String| {
        let stack = &stack;
        async move {
            let body = json!({ "code": code });
            stack
                .send("POST", "/api/v1/join/check", who.as_deref(), Some(body))
                .await
        }
    };
    for _ in 0..2 {
        let (status, said) = check(Some(dee.clone()), code.clone()).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        assert_eq!(
            said,
            json!({"world": "table", "name": "Friday at the Field", "role": "player"})
        );
    }
    // Nobody signed in, and a code which is not one, are told nothing
    let (status, said) = check(None, code.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    let (status, said) = check(Some(dee.clone()), "not-a-code".into()).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(!said.to_string().contains("Friday"), "{said}");
    // Still good to join with, once; then it says nothing
    let body = json!({ "code": code });
    let (status, joined) = stack
        .send("POST", "/api/v1/join", Some(&dee), Some(body))
        .await;
    assert_eq!(status, StatusCode::OK, "{joined}");
    let (status, _) = check(Some(dee.clone()), code.clone()).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The GM's lists name the world, as its id stays for opening it
    let players = players_of(&stack, &gina).await;
    let dees = players
        .iter()
        .find(|p| p["email"] == "dee@example.org")
        .unwrap();
    assert_eq!(
        dees["worlds"],
        json!([{"world": "table", "name": "Friday at the Field"}])
    );
}

/// What `GET /api/v1/players` gives `session`.
async fn players_of(stack: &Stack, session: &str) -> Vec<Value> {
    let (status, got) = stack
        .send("GET", "/api/v1/players", Some(session), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{got}");
    got["players"].as_array().unwrap().clone()
}

/// A player shows the GMs of their worlds the library characters they
/// choose, in a world or never in one; nobody else sees them, and a GM
/// reads them and never changes them (see Who can reach a character in
/// docs/server/users.md).
#[tokio::test]
async fn a_player_shows_their_characters_to_the_gms_of_their_worlds() {
    let stack = stack().await;
    let (gina, bob, cy) = stack.manual_table().await;
    let grok = stack.strong(&bob, "Grok").await;
    let aag = stack.strong(&bob, "Aag").await;
    let shown = |id: &str| format!("/api/v1/characters/{id}/shown");

    // Nothing is shown until its owner says so
    let players = players_of(&stack, &gina).await;
    let emails: Vec<&str> = players
        .iter()
        .map(|p| p["email"].as_str().unwrap())
        .collect();
    assert_eq!(emails, ["bob@example.org", "cy@example.org"]);
    assert_eq!(
        players[0]["worlds"],
        json!([{"world": "table", "name": "Two Bonk with a GM"}])
    );
    assert_eq!(players[0]["characters"], json!([]));

    // Only its owner shows it
    let (status, _) = stack
        .send(
            "PUT",
            &shown(&grok),
            Some(&cy),
            Some(json!({"shown": true})),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, made) = stack
        .send(
            "PUT",
            &shown(&grok),
            Some(&bob),
            Some(json!({"shown": true})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{made}");
    assert_eq!(made["shown_to_gms"], true);
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    let flags: Vec<(&str, bool)> = library["systems"][0]["characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["name"].as_str().unwrap(),
                c["shown_to_gms"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(flags, [("Aag", false), ("Grok", true)]);

    // Never in a world, it is shown as its library's card says it
    let players = players_of(&stack, &gina).await;
    let card = &players[0]["characters"][0];
    assert_eq!(
        players[0]["characters"].as_array().unwrap().len(),
        1,
        "not Aag"
    );
    assert_eq!(card["id"], grok.as_str());
    assert_eq!(card["name"], "Grok");
    assert_eq!(
        (card["system"].as_str(), card["system_name"].as_str()),
        (Some("uugh"), Some("Uugh!"))
    );
    assert_eq!(
        (card["offered"].as_bool(), card["elsewhere"].as_bool()),
        (Some(false), Some(false))
    );
    assert!(card.get("world").is_none(), "{card}");
    assert!(
        card.get("attributes").is_none(),
        "the sheet says what a GM may read"
    );

    // A player sees no one's, and nobody but the GM of a world they play in
    assert!(players_of(&stack, &cy).await.is_empty());
    let hal = stack.sign_in("hal", "hal@example.org").await;
    assert!(players_of(&stack, &hal).await.is_empty());

    // The GM reads its sheet as its owner does, and no other of theirs
    let sheet =
        |player: &str, id: &str| format!("/api/v1/players/{player}/characters/{id}/sheet/-");
    let owners = stack
        .send(
            "GET",
            &format!("/api/v1/characters/{grok}/sheet/-"),
            Some(&bob),
            None,
        )
        .await;
    let gms = stack
        .send("GET", &sheet("bob", &grok), Some(&gina), None)
        .await;
    assert_eq!(gms, owners);
    for (who, player, id) in [
        (&gina, "bob", &aag),
        (&hal, "bob", &grok),
        (&cy, "bob", &grok),
        (&gina, "cy", &grok),
    ] {
        let (status, _) = stack.send("GET", &sheet(player, id), Some(who), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{player} {id}");
    }

    // Offered, then seated, in one of the GM's worlds: where it is, and
    // the seat its player holds, by the name the world has for it
    let (status, offered) = stack.bring(&bob, "uugh", &grok).await;
    assert_eq!(status, StatusCode::OK, "{offered}");
    let card = players_of(&stack, &gina).await[0]["characters"][0].clone();
    assert_eq!(
        (card["world"].as_str(), card["offered"].as_bool()),
        (Some("table"), Some(true))
    );
    assert_eq!(card["world_name"], "Two Bonk with a GM", "by its name");
    let accept = format!("/api/v1/worlds/table/offers/{grok}/accept");
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let players = players_of(&stack, &gina).await;
    assert_eq!(
        players[0]["worlds"],
        json!([{"world": "table", "name": "Two Bonk with a GM", "seat": "uugh", "playing": "Grok"}])
    );
    assert_eq!(players[0]["characters"][0]["offered"], false);
    // Shown or not changes nothing of it, in a world too
    let (status, _) = stack
        .send(
            "PUT",
            &shown(&grok),
            Some(&bob),
            Some(json!({"shown": false})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(players_of(&stack, &gina).await[0]["characters"], json!([]));
    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Grok");

    // In a world another GM runs, it is somewhere else, which is not named
    let body = json!({"id": "other", "system": "uugh", "scenario": "gm_bonk", "seed": 1});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&hal), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    stack
        .invited(&bob, "other", &made["tokens"], "player")
        .await;
    stack
        .send(
            "PUT",
            &shown(&aag),
            Some(&bob),
            Some(json!({"shown": true})),
        )
        .await;
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds/other/seats/ugga",
            Some(&bob),
            Some(json!({"library": aag})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let card = players_of(&stack, &gina).await[0]["characters"][0].clone();
    assert_eq!(card["name"], "Aag");
    assert_eq!(
        (card["elsewhere"].as_bool(), card.get("world")),
        (Some(true), None)
    );
    // Hal sees Bob in his world, and not the table, which is Gina's
    let theirs = players_of(&stack, &hal).await;
    assert_eq!(
        theirs[0]["worlds"],
        json!([{"world": "other", "name": "Two Bonk with a GM"}])
    );
    assert_eq!(theirs[0]["characters"][0]["world"], "other");

    // Taken out of the GM's world, a player is no longer theirs
    stack
        .send(
            "DELETE",
            "/api/v1/worlds/table/members/bob",
            Some(&gina),
            None,
        )
        .await;
    let emails: Vec<String> = players_of(&stack, &gina)
        .await
        .iter()
        .map(|p| p["email"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(emails, ["cy@example.org"]);
    let (status, _) = stack
        .send("GET", &sheet("bob", &aag), Some(&gina), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

/// The GM's page lists what a GM has made across their designs: each
/// design, a scenario or house rules, with its own of each of the game's
/// kinds, its prepared encounters and its test worlds (see The GM's page in
/// PAGE.md).
#[tokio::test]
async fn a_gm_sees_what_they_made_across_their_designs() {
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
    let id = made["id"].as_str().unwrap().to_string();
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
    let (_, saved) = put(
        "items.csv",
        "id,name,description,TAGS,BONK,THROW_MOD\nbig_bone,Big bone,Heavy. Bonk ${self.BONK}.,weapon,3,\n",
        2,
    )
    .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let body = json!({"name": "Hard Stones", "system": "uugh", "kind": "layer"});
    let (status, layer) = stack
        .send("POST", "/api/v1/designs", Some(&gm), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{layer}");
    let (status, tested) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({"seed": "1"})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{tested}");

    let (status, got) = stack.send("GET", "/api/v1/things", Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{got}");
    let designs = got["designs"].as_array().unwrap();
    let names: Vec<&str> = designs
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Bonk again", "Hard Stones"]);
    let bonk = &designs[0];
    assert_eq!(
        (bonk["kind"].as_str(), bonk["loads"].as_bool()),
        (Some("scenario"), Some(true))
    );
    assert_eq!(bonk["system_name"], "Uugh!");
    let items = bonk["things"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["kind"] == "items")
        .unwrap();
    assert_eq!(
        (items["label"].as_str(), items["type_label"].as_str()),
        (Some("Item"), Some("Item"))
    );
    assert_eq!(
        items["entries"],
        json!([{"key": "big_bone", "name": "Big bone", "file": "items.csv", "line": 2}]),
        "the design's own alone, not the game's stone"
    );
    assert_eq!(bonk["worlds"][0]["world"], tested["id"]);
    // Named by its id, as a test world is made
    assert_eq!(bonk["worlds"][0]["world_name"], tested["id"]);
    assert_eq!(designs[1]["kind"], "layer");
    assert_eq!(designs[1]["encounters"], json!([]));

    // A design with errors is listed, with none of its things
    put("items.csv", "id,name\n\"open", 3).await;
    let (_, got) = stack.send("GET", "/api/v1/things", Some(&gm), None).await;
    assert_eq!(
        (
            got["designs"][0]["loads"].as_bool(),
            &got["designs"][0]["things"]
        ),
        (Some(false), &json!([]))
    );

    // For the server's GMs alone, each their own
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let (status, _) = stack.send("GET", "/api/v1/things", Some(&ann), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_gm_alone_is_told_who_added_a_line_and_nobody_who_added_one_anonymously() {
    // See Safety tools in docs/server/api-server.md
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let gina = stack.sign_in("gina", "gina@example.org").await;
    stack.invited(&gina, "bonk", &tokens, "gm").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "player").await;
    let items = "/api/v1/worlds/bonk/safety/items";
    let add = |kind: &str, text: &str, anonymous: bool| json!({ "kind": kind, "text": text, "anonymous": anonymous });
    let (status, told) = stack
        .send(
            "POST",
            items,
            Some(&ann),
            Some(add("line", "spiders", false)),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    let (status, told) = stack
        .send(
            "POST",
            items,
            Some(&bob),
            Some(add("veil", "torture", true)),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    let read = |who: &str| {
        let who = who.to_string();
        let stack = &stack;
        async move {
            let (status, told) = stack
                .send("GET", "/api/v1/worlds/bonk/safety", Some(&who), None)
                .await;
            assert_eq!(status, StatusCode::OK, "{told}");
            told
        }
    };

    // Each player sees what is out and what is veiled, and which is theirs,
    // never who asked
    let to_ann = read(&ann).await;
    assert_eq!(to_ann["items"][0]["yours"], true);
    assert!(to_ann["items"][1].get("yours").is_none());
    let to_bob = read(&bob).await;
    assert!(!to_bob.to_string().contains("ann"), "{to_bob}");
    assert!(
        to_bob["items"][1].get("yours").is_none(),
        "anonymous, so not even its own player's"
    );
    // The GM is told who, unless it was anonymous
    let to_gina = read(&gina).await;
    assert_eq!(to_gina["items"][0]["by"], "ann");
    assert!(to_gina["items"][1].get("by").is_none(), "{to_gina}");
    let kept = std::fs::read_to_string(stack.dir.path().join("worlds/bonk.safety.json")).unwrap();
    assert!(!kept.contains("bob"), "{kept}");

    // Only its own player, or the GM, takes one away
    let spiders = to_ann["items"][0]["id"].as_u64().unwrap();
    let torture = to_ann["items"][1]["id"].as_u64().unwrap();
    let path = |id: u64| format!("{items}/{id}");
    let (status, _) = stack.send("DELETE", &path(spiders), Some(&bob), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack.send("DELETE", &path(torture), Some(&bob), None).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "anonymous, so the GM's to take away"
    );
    let (status, _) = stack.send("DELETE", &path(spiders), Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, told) = stack
        .send("DELETE", &path(torture), Some(&gina), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(told["items"], json!([]));
}

const ONLY_THE_CREATOR: &str = "Only the GM who made this world, or the server's operator, can";

#[tokio::test]
async fn only_the_creator_and_operators_remove_a_world_replace_its_tokens_or_remove_a_gm() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let cy = stack.sign_in("cy", "cy@example.org").await;
    let dee = stack.sign_in("dee", "dee@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "gm").await;
    stack.invited(&cy, "bonk", &tokens, "gm").await;
    stack.invited(&dee, "bonk", &tokens, "player").await;

    // Another GM may not replace the tokens, remove another GM, or remove the world
    let (status, said) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .starts_with(ONLY_THE_CREATOR)
    );
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .ends_with("replace its tokens")
    );
    let (status, said) = stack
        .send("DELETE", "/api/v1/worlds/bonk/members/cy", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(
        said["error"]
            .as_str()
            .unwrap()
            .ends_with("remove another GM")
    );
    let (status, said) = stack
        .send("DELETE", "/api/v1/worlds/bonk", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(said["error"].as_str().unwrap().ends_with("remove it"));
    // A GM's token, with no one signed in, is no creator either
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk",
            Some(&text(&tokens, "gm")),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Nothing was done
    let (_, members) = stack
        .send("GET", "/api/v1/worlds/bonk/members", Some(&ann), None)
        .await;
    assert_eq!(members.as_array().unwrap().len(), 4);

    // Other GMs keep everything else: turning out a player, and leaving
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/dee",
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack
        .send(
            "DELETE",
            "/api/v1/worlds/bonk/members/bob",
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    // The creator may remove a GM, and replace the tokens, and the world
    let (status, _) = stack
        .send("DELETE", "/api/v1/worlds/bonk/members/cy", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack
        .send("POST", "/api/v1/worlds/bonk/tokens", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);

    // /me tells each who created what, for the page
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&ann), None).await;
    assert_eq!(me["worlds"][0]["creator"], true);
    stack
        .invited(&bob, "bonk", &stack.operator_tokens("bonk").await, "gm")
        .await;
    let (_, me) = stack.send("GET", "/api/v1/me", Some(&bob), None).await;
    assert_eq!(me["worlds"][0]["creator"], false);

    // An operator may too, being the one who is left when a creator has gone
    let admin = stack.sign_in("root", "admin@example.org").await;
    let (status, _) = stack
        .send("DELETE", "/api/v1/worlds/bonk", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    stack.create(&ann, "bonk").await;
    let (status, _) = stack
        .send("DELETE", "/api/v1/worlds/bonk", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_server_started_without_world_tokens_refuses_them_with_why() {
    let on = stack().await;
    let off = on.restarted(|oidc| oidc.world_tokens = false);
    let (_, info) = off.send("GET", "/api/v1/auth", None, None).await;
    assert_eq!(info["world_tokens"], false);

    let ann = off.sign_in("ann", "ann@example.org").await;
    let tokens = off.create(&ann, "bonk").await;
    for role in ["player", "gm"] {
        let (status, said) = off
            .send(
                "GET",
                "/api/v1/worlds/bonk",
                Some(&text(&tokens, role)),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
        assert!(
            said["error"]
                .as_str()
                .unwrap()
                .contains("does not take world tokens"),
            "{said}"
        );
    }
    // With a body, too, where the guard in front reads no further
    let (status, said) = off
        .send(
            "POST",
            "/api/v1/worlds/bonk/invites",
            Some(&text(&tokens, "gm")),
            Some(json!({"role": "player"})),
        )
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    // A session, and the server's token, are as they were
    let (status, _) = off
        .send("GET", "/api/v1/worlds/bonk", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = off
        .send(
            "POST",
            "/api/v1/worlds/bonk/tokens",
            Some("the server token, long enough to keep"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);

    // And a server with them on takes them
    let ann = on.sign_in("ann", "ann@example.org").await;
    let tokens = on.create(&ann, "bonk").await;
    let (status, _) = on
        .send(
            "GET",
            "/api/v1/worlds/bonk",
            Some(&text(&tokens, "player")),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
}

/// The GM page waited ten seconds on a large game system, as every design
/// was loaded with it again on each read: the kept ones were four, and a GM
/// with more loaded each of them every time. What a design holds is read
/// once for each revision, and a change to it reads it again.
#[tokio::test]
async fn the_gms_things_read_each_design_once_for_each_revision() {
    let (stack, gm) = designing().await;
    let mut ids = Vec::new();
    for i in 0..6 {
        let body = json!({"name": format!("Pip {i}"), "system": "pipsqueak"});
        let (status, made) = stack
            .send("POST", "/api/v1/designs", Some(&gm), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        ids.push(made["id"].as_str().unwrap().to_string());
    }
    let started = std::time::Instant::now();
    let (status, first) = stack.send("GET", "/api/v1/things", Some(&gm), None).await;
    eprintln!("things of 6 designs, cold: {:?}", started.elapsed());
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["designs"].as_array().unwrap().len(), 6);
    let loaded = stack.worlds.design_loads();
    assert!(loaded >= 6, "each design was loaded: {loaded}");

    let started = std::time::Instant::now();
    let (_, again) = stack.send("GET", "/api/v1/things", Some(&gm), None).await;
    eprintln!("things of 6 designs, again: {:?}", started.elapsed());
    assert_eq!(again, first);
    assert_eq!(
        stack.worlds.design_loads(),
        loaded,
        "asking again loads no design"
    );

    // A design changed is read again, and the others are not
    let uri = format!("/api/v1/designs/{}/files/notes.charmrpg", ids[0]);
    let body = json!({"text": "# a note\n", "revision": 1});
    let (status, saved) = stack.send("PUT", &uri, Some(&gm), Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let before = stack.worlds.design_loads();
    let (_, after) = stack.send("GET", "/api/v1/things", Some(&gm), None).await;
    assert_eq!(after["designs"].as_array().unwrap().len(), 6);
    assert!(
        stack.worlds.design_loads() <= before + 2,
        "only the changed design is read again"
    );
}
