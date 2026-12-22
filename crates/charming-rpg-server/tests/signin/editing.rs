//! A character changed after it is made: edits, levels, and what a GM sends back.

use super::*;

#[tokio::test]
async fn a_library_character_is_edited_through_the_api() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let made = stack.made_character(&ann).await;
    let character = made["id"].as_str().unwrap();
    let path = format!("/api/v1/characters/{character}/edit");
    let (status, said) = stack.send("POST", &path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    let (status, edit) = stack.send("POST", &path, Some(&ann), None).await;
    assert_eq!(status, StatusCode::CREATED, "{edit}");
    assert_eq!(edit["editing"]["name"], "Sable");
    assert_eq!(edit["editing"]["place"], "library");
    assert_eq!(edit["editing"]["applies"], true);
    assert_eq!(edit["editing"]["change"]["values"], json!([]));
    // One edit at a time: asking again gives the same one
    let (status, again) = stack.send("POST", &path, Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK, "{again}");
    assert_eq!(again["id"], edit["id"]);
    let (_, list) = stack.send("GET", "/api/v1/drafts", Some(&ann), None).await;
    assert_eq!(list["drafts"][0]["editing"], "Sable");

    // A fixed step cannot change
    let knife = json!({ "picked": { "chosen": ["cudgel"] } });
    let (status, said) = stack.pick(&ann, &edit, "weapon", knife).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert_eq!(
        said["error"],
        "Weapon cannot be changed once the character is made"
    );
    let weapon = &edit["steps"][4];
    assert_eq!(
        (&weapon["id"], &weapon["fixed"]),
        (&json!("weapon"), &json!(true))
    );

    let after = stack.rate(&ann, &edit, "skills", "LORE", "2").await;
    let change = &after["editing"]["change"];
    assert_eq!(change["steps"], json!(["Skills"]));
    assert_eq!(change["values"][0]["label"], "Lore");
    assert_eq!(change["values"][0]["was"], "0");
    assert_eq!(change["values"][0]["will"], "2");
    assert_eq!(change["needs_gm"], true);
    // In the library there is no GM, so it applies at once
    assert_eq!(after["editing"]["applies"], true);

    let id = edit["id"].as_str().unwrap();
    let finish = format!("/api/v1/drafts/{id}/finish");
    let (status, edited) = stack
        .send("POST", &finish, Some(&ann), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{edited}");
    assert_eq!(edited["id"], made["id"]);
    assert_eq!(
        edited["attributes"]["LORE"],
        json!({ "kind": "number", "value": "2" })
    );
    assert_eq!(edited["checked"], made["checked"]);
    assert_eq!(edited["edits"][0]["change"]["steps"], json!(["Skills"]));
    let (status, _) = stack
        .send("GET", &format!("/api/v1/drafts/{id}"), Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "the edit's draft has gone");
}

#[tokio::test]
async fn a_name_changed_since_clashes_until_answered() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let made = stack.made_character(&ann).await;
    let character = made["id"].as_str().unwrap();
    let renamed = json!({ "name": "Scarlet", "attributes": made["attributes"] });
    let (status, said) = stack
        .send(
            "PUT",
            &format!("/api/v1/characters/{character}"),
            Some(&ann),
            Some(renamed),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, edit) = stack
        .send(
            "POST",
            &format!("/api/v1/characters/{character}/edit"),
            Some(&ann),
            None,
        )
        .await;
    let name = json!({ "text": { "text": "Rouge" } });
    let (_, after) = stack.pick(&ann, &edit, "name", name).await;
    let clash = &after["editing"]["change"]["clashes"][0];
    assert_eq!(
        (&clash["made"], &clash["now"], &clash["edit"]),
        (&json!("Sable"), &json!("Scarlet"), &json!("Rouge"))
    );
    let id = edit["id"].as_str().unwrap();
    let finish = format!("/api/v1/drafts/{id}/finish");
    let (status, said) = stack
        .send("POST", &finish, Some(&ann), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(
        said["error"],
        "Name is Scarlet now, and the edit gives Rouge: say which to keep"
    );
    let answer = json!({ "revision": after["revision"], "keep": "edit" });
    let (status, said) = stack
        .send(
            "PUT",
            &format!("/api/v1/drafts/{id}/clashes/name"),
            Some(&ann),
            Some(answer),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, edited) = stack
        .send("POST", &finish, Some(&ann), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{edited}");
    assert_eq!(edited["name"], "Rouge");
}

/// A character made with house rules the world has not is said to differ:
/// to the GM, who decides, in a world they run, and to its player as it is
/// seated, in one the rules run (see Content Layers in docs/dsl/content-layers.md).
#[tokio::test]
async fn a_character_made_with_other_house_rules_is_said_to_differ() {
    let stack = stack().await;
    let (gm, bob, _) = stack.yard().await;
    let sable = stack.made_character_with(&bob, &["generous_dicey"]).await;
    // Its library card says which
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    let card = library["systems"][0]["characters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == sable["id"])
        .unwrap()
        .clone();
    assert_eq!(
        card["house_rules"],
        json!([{ "id": "generous_dicey", "name": "Generous Dicey" }])
    );
    let said = stack.offer_to_yard(&bob, &sable).await;
    assert_eq!(said["offered"], true);
    assert_eq!(
        said["layers_differ"],
        "made with Generous Dicey, which this world does not have"
    );
    let (_, offers) = stack
        .send("GET", "/api/v1/worlds/yard/offers", Some(&gm), None)
        .await;
    assert_eq!(
        offers[0]["layers_differ"],
        "made with Generous Dicey, which this world does not have"
    );

    // Where the rules run the world, it is seated, and its player told
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let body = json!({ "id": "lot", "system": "dicey", "scenario": "dicey_start", "seed": 1 });
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let tokens = stack.operator_tokens("lot").await;
    let cy = stack.sign_in("cy", "cy@example.org").await;
    stack.invited(&cy, "lot", &tokens, "player").await;
    let reed = stack.made_character_with(&cy, &["generous_dicey"]).await;
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/lot/seats/first_hero",
            Some(&cy),
            Some(json!({ "library": reed["id"] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["offered"], false);
    assert_eq!(
        said["layers_differ"],
        "made with Generous Dicey, which this world does not have"
    );
}

/// An edit request applies only while its player holds the seat: once
/// they take their character back and someone else sits there, the GM's
/// Apply is refused, and sending it back says nothing on the seat (the
/// second pass over the API).
#[tokio::test]
async fn an_edit_request_is_not_applied_to_whoever_holds_its_seat_now() {
    let stack = stack().await;
    let (gina, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let id = sable["id"].as_str().unwrap();
    let accept = format!("/api/v1/worlds/yard/offers/{id}/accept");
    let (status, said) = stack.send("POST", &accept, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, edit) = stack
        .send(
            "POST",
            "/api/v1/worlds/yard/seats/first_hero/edit",
            Some(&bob),
            None,
        )
        .await;
    stack.rate(&bob, &edit, "skills", "LORE", "2").await;
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");

    // Bob takes Sable back, and Cy sits in the seat
    let back = "/api/v1/worlds/yard/seats/first_hero/take-back";
    let (status, said) = stack.send("POST", back, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let tokens = json!({ "gm": gina });
    let cy = stack.sign_in("cy", "cy@example.org").await;
    stack.invited(&cy, "yard", &tokens, "player").await;
    assert_eq!(stack.claim(&cy, "yard", "first_hero").await, StatusCode::OK);
    // Bob's edit reads nothing of the seat now, which is Cy's.
    let request = edit["id"].as_str().unwrap();
    let draft = format!("/api/v1/drafts/{request}");
    let (status, seen) = stack.send("GET", &draft, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert!(seen["editing"]["change"].is_null(), "{seen}");
    assert_eq!(
        seen["editing"]["problem"], "Sable is no longer there to edit",
        "{seen}"
    );

    let requests = "/api/v1/worlds/yard/edit-requests";
    // One request reads as its entry of the list does, for the GM alone
    let (_, list) = stack.send("GET", requests, Some(&gina), None).await;
    let one = format!("{requests}/{request}");
    let (status, said) = stack.send("GET", &one, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said, list[0], "{said}");
    let (status, _) = stack.send("GET", &one, Some(&cy), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack
        .send("GET", &format!("{requests}/nobody"), Some(&gina), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, said) = stack
        .send(
            "POST",
            &format!("{requests}/{request}/apply"),
            Some(&gina),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let reason = json!({ "reason": "Too late." });
    let (status, said) = stack
        .send(
            "POST",
            &format!("{requests}/{request}/send-back"),
            Some(&gina),
            Some(reason),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, timeline) = stack
        .send("GET", "/api/v1/worlds/yard/timeline", Some(&gina), None)
        .await;
    let text = timeline.to_string();
    assert!(!text.contains("Lore 0 → 2"), "{text}");
    assert!(
        !text.contains("Too late."),
        "Cy's seat is told nothing: {text}"
    );
}

/// An edit request is of the character it was made on, not of whoever its
/// player has in the seat later: once Bob takes Sable back and brings in
/// another character of his, the GM's Apply is refused.
#[tokio::test]
async fn an_edit_request_is_not_applied_to_a_second_character_of_its_player() {
    let stack = stack().await;
    let (gina, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let accept = format!(
        "/api/v1/worlds/yard/offers/{}/accept",
        sable["id"].as_str().unwrap()
    );
    let (status, said) = stack.send("POST", &accept, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, edit) = stack
        .send(
            "POST",
            "/api/v1/worlds/yard/seats/first_hero/edit",
            Some(&bob),
            None,
        )
        .await;
    stack.rate(&bob, &edit, "skills", "LORE", "2").await;
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");

    // Bob takes Sable back, and brings in another character, which the GM accepts
    let back = "/api/v1/worlds/yard/seats/first_hero/take-back";
    let (status, said) = stack.send("POST", back, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let other = stack.made_character(&bob).await;
    assert_ne!(other["id"], sable["id"]);
    stack.offer_to_yard(&bob, &other).await;
    let accept = format!(
        "/api/v1/worlds/yard/offers/{}/accept",
        other["id"].as_str().unwrap()
    );
    let (status, said) = stack.send("POST", &accept, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");

    let request = edit["id"].as_str().unwrap();
    let apply = format!("/api/v1/worlds/yard/edit-requests/{request}/apply");
    let (status, said) = stack.send("POST", &apply, Some(&gina), None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let (_, timeline) = stack
        .send("GET", "/api/v1/worlds/yard/timeline", Some(&gina), None)
        .await;
    let text = timeline.to_string();
    assert!(!text.contains("Lore 0 → 2"), "{text}");
}

/// An edit of a seat is cleared once its player no longer holds the seat, as
/// it reads nothing of it; one waiting for the GM is not, as the GM sends it
/// back or applies it (see Clearing in docs/server/users.md).
#[tokio::test]
async fn an_edit_of_a_seat_is_cleared_when_its_player_lets_go_of_it() {
    let stack = stack().await;
    let (gm, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let accept = format!(
        "/api/v1/worlds/yard/offers/{}/accept",
        sable["id"].as_str().unwrap()
    );
    let (status, said) = stack.send("POST", &accept, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let edit_seat = "/api/v1/worlds/yard/seats/first_hero/edit";
    async fn drafts(stack: &Stack, session: &str) -> usize {
        let (_, listed) = stack
            .send("GET", "/api/v1/drafts", Some(session), None)
            .await;
        listed["drafts"].as_array().map_or(0, Vec::len)
    }

    // Held, an edit stays; taken back, it goes
    let (status, edit) = stack.send("POST", edit_seat, Some(&bob), None).await;
    assert_eq!(status, StatusCode::CREATED, "{edit}");
    assert_eq!(drafts(&stack, &bob).await, 1);
    let back = "/api/v1/worlds/yard/seats/first_hero/take-back";
    let (status, said) = stack.send("POST", back, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(drafts(&stack, &bob).await, 0, "taken back");

    // One waiting for the GM stays
    stack.offer_to_yard(&bob, &sable).await;
    let (status, said) = stack.send("POST", &accept, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, edit) = stack.send("POST", edit_seat, Some(&bob), None).await;
    stack.rate(&bob, &edit, "skills", "LORE", "2").await;
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");
    let (status, said) = stack.send("POST", back, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(drafts(&stack, &bob).await, 1, "waiting for the GM");
}

/// An edit request is applied once, however its answer is lost, and one
/// the world cannot apply is kept (the review of the stores).
#[tokio::test]
async fn an_edit_request_is_applied_once() {
    let users = Arc::new(Flaky::default());
    let stack = stack_with(users.clone()).await;
    let (gina, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let id = sable["id"].as_str().unwrap();
    let accept = format!("/api/v1/worlds/yard/offers/{id}/accept");
    let (status, said) = stack.send("POST", &accept, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let edit_seat = "/api/v1/worlds/yard/seats/first_hero/edit";
    let (_, edit) = stack.send("POST", edit_seat, Some(&bob), None).await;
    stack.rate(&bob, &edit, "skills", "LORE", "2").await;
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");

    // Nothing after the world applies it can leave it to be applied again.
    users.removing_drafts_fails.store(true, Ordering::SeqCst);
    let request = edit["id"].as_str().unwrap();
    let apply = format!("/api/v1/worlds/yard/edit-requests/{request}/apply");
    let (status, said) = stack.send("POST", &apply, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, said) = stack.send("POST", &apply, Some(&gina), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    let (_, timeline) = stack
        .send("GET", "/api/v1/worlds/yard/timeline", Some(&gina), None)
        .await;
    let edited = timeline["entries"].as_array().unwrap().iter();
    let applied = edited.filter(|e| e["text"].as_str().unwrap().contains("Lore 0 → 2"));
    assert_eq!(applied.count(), 1, "{timeline}");
    users.removing_drafts_fails.store(false, Ordering::SeqCst);

    // One the world cannot apply is kept for the GM to try again.
    let (_, edit) = stack.send("POST", edit_seat, Some(&bob), None).await;
    stack.rate(&bob, &edit, "skills", "LORE", "1").await;
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");
    rusqlite::Connection::open(stack.dir.path().join("worlds/yard.db"))
        .unwrap()
        .execute_batch("DROP TABLE timeline")
        .unwrap();
    let request = edit["id"].as_str().unwrap();
    let apply = format!("/api/v1/worlds/yard/edit-requests/{request}/apply");
    let (status, said) = stack.send("POST", &apply, Some(&gina), None).await;
    assert_ne!(status, StatusCode::OK, "{said}");
    let draft = format!("/api/v1/drafts/{request}");
    let (status, kept) = stack.send("GET", &draft, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "{kept}");
    assert_eq!(kept["editing"]["requested"], true, "{kept}");
}

/// An apply which runs out of the world's time is not put back while the
/// world may still apply it: the edit is applied once, however long the
/// world was held (the security review of the API).
#[tokio::test]
async fn an_apply_which_runs_out_of_time_is_applied_once() {
    let stack = stack().await;
    let (gina, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let id = sable["id"].as_str().unwrap();
    let accept = format!("/api/v1/worlds/yard/offers/{id}/accept");
    let (status, said) = stack.send("POST", &accept, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let edit_seat = "/api/v1/worlds/yard/seats/first_hero/edit";
    let (_, edit) = stack.send("POST", edit_seat, Some(&bob), None).await;
    stack.rate(&bob, &edit, "skills", "LORE", "2").await;
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");

    // The world is held twice: the apply reads the world first, behind the
    // first hold, and its apply of the edit waits behind the second, which
    // is queued before it, for longer than the limit
    stack
        .worlds
        .set_world_time(std::time::Duration::from_secs(10));
    let (hold, held) = std::sync::mpsc::channel::<()>();
    let (hold_again, held_again) = std::sync::mpsc::channel::<()>();
    let _first = stack
        .worlds
        .call_async("yard", move |_| {
            let _ = held.recv();
        })
        .unwrap();
    let request = edit["id"].as_str().unwrap();
    let apply = format!("/api/v1/worlds/yard/edit-requests/{request}/apply");
    let driving = async {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let _second = stack
            .worlds
            .call_async("yard", move |_| {
                let _ = held_again.recv();
            })
            .unwrap();
        stack
            .worlds
            .set_world_time(std::time::Duration::from_millis(300));
        hold.send(()).unwrap();
        // Sent again meanwhile, it is not applied a second time
        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        let (status, said) = stack.send("POST", &apply, Some(&gina), None).await;
        assert_ne!(status, StatusCode::OK, "{said}");
        stack
            .worlds
            .set_world_time(std::time::Duration::from_secs(30));
        hold_again.send(()).unwrap();
    };
    let (sent, ()) = tokio::join!(stack.send("POST", &apply, Some(&gina), None), driving);
    let (status, said) = sent;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{said}");

    // The world answers, and applied it, so nothing puts the draft back
    let mut applied = 0;
    for _ in 0..50 {
        let (_, timeline) = stack
            .send("GET", "/api/v1/worlds/yard/timeline", Some(&gina), None)
            .await;
        let edited = timeline["entries"].as_array().unwrap().iter();
        applied = edited
            .filter(|e| e["text"].as_str().unwrap().contains("Lore 0 → 2"))
            .count();
        if applied > 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let (_, dbg) = stack
        .send(
            "GET",
            "/api/v1/worlds/yard/edit-requests",
            Some(&gina),
            None,
        )
        .await;
    assert_eq!(applied, 1, "applied once {dbg}");
    let (_, waiting) = stack
        .send(
            "GET",
            "/api/v1/worlds/yard/edit-requests",
            Some(&gina),
            None,
        )
        .await;
    assert_eq!(waiting, json!([]), "{waiting}");
    let (status, said) = stack.send("POST", &apply, Some(&gina), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
}

/// An edit the world's rules cannot apply, as the GM applies it, goes back
/// to its player with why, in words, and the GM is told so in the game's
/// terms, not left waiting in People: here the GM put a Medic in the
/// calling the edit fills (the play-test of 2026-12-02, where the GM's
/// Apply said only "Error: `hp_method` is already full", and the player
/// was told nothing).
#[tokio::test]
async fn an_edit_the_world_cannot_apply_goes_back_to_its_player() {
    let stack = stack().await;
    let gina = stack.sign_in("gina", "gina@example.org").await;
    let body =
        json!({ "id": "quay", "system": "lanterns", "scenario": "lanterns_quay", "seed": 1 });
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let tokens = stack.operator_tokens("quay").await;
    let gm = text(&tokens, "gm");
    let edits = "/api/v1/worlds/quay/edits";
    let manual = json!({ "kind": "gm", "mode": "manual" });
    let (status, said) = stack.send("POST", edits, Some(&gm), Some(manual)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "quay", &tokens, "player").await;

    // Mara, a diver
    let draft = stack.draft(&bob, "lanterns").await;
    let picks = [
        ("name", json!({ "text": { "text": "Mara" } })),
        ("calling", json!({ "picked": { "chosen": ["diver"] } })),
        (
            "moves",
            json!({ "picked": { "chosen": ["read_the_swell", "hold_your_breath"] } }),
        ),
    ];
    for (step, choice) in picks {
        let (status, said) = stack.pick(&bob, &draft, step, choice).await;
        assert_eq!(status, StatusCode::OK, "{step}: {said}");
    }
    for (id, value) in [
        ("SALT", "2"),
        ("SENSE", "1"),
        ("HEART", "0"),
        ("SHADOW", "-1"),
    ] {
        stack.rate(&bob, &draft, "stats", id, value).await;
    }
    let (status, mara) = stack.finish_draft(&bob, &draft).await;
    assert_eq!(status, StatusCode::CREATED, "{mara}");
    let body = json!({ "library": mara["id"] });
    let seat = "/api/v1/worlds/quay/seats/first_crew";
    let (status, said) = stack.send("POST", seat, Some(&bob), Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let accept = format!(
        "/api/v1/worlds/quay/offers/{}/accept",
        mara["id"].as_str().unwrap()
    );
    let (status, said) = stack.send("POST", &accept, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");

    // She would be a lamplighter, asking the GM
    let (status, edit) = stack
        .send("POST", &format!("{seat}/edit"), Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::CREATED, "{edit}");
    let lamplighter = json!({ "picked": { "chosen": ["lamplighter"] } });
    let (status, said) = stack.pick(&bob, &edit, "calling", lamplighter).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");

    // The GM makes her a medic meanwhile, by hand
    let (_, things) = stack
        .send("GET", "/api/v1/worlds/quay/entities", Some(&gm), None)
        .await;
    let diver = things["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Diver")
        .unwrap_or_else(|| panic!("{things}"));
    let gone = json!({ "kind": "remove", "entity": diver["id"] });
    let (status, said) = stack.send("POST", edits, Some(&gm), Some(gone)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let medic = json!({ "kind": "create", "name": "Medic", "definition": "medic", "location": "first_crew", "holder": "calling" });
    let (status, said) = stack.send("POST", edits, Some(&gm), Some(medic)).await;
    assert_eq!(status, StatusCode::OK, "{said}");

    // Applied, it cannot be, and goes back, saying why to each
    let request = edit["id"].as_str().unwrap();
    let apply = format!("/api/v1/worlds/quay/edit-requests/{request}/apply");
    let mut watcher = stack.stream("quay", &bob).await;
    let (status, said) = stack.send("POST", &apply, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["kind"], "rejected", "{said}");
    // Its player's stream is told at once that it went back
    let mut told = String::new();
    while !told.contains(r#""seat""#) {
        told = next_text(&mut watcher).await;
    }
    drop(watcher);
    let reason = said["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("Mara's edit was not applied, and goes back to its player: "),
        "{reason}"
    );
    assert!(
        reason.contains("Mara's `calling` already holds Medic"),
        "{reason}"
    );
    let (_, waiting) = stack
        .send("GET", "/api/v1/worlds/quay/edit-requests", Some(&gm), None)
        .await;
    assert_eq!(waiting, json!([]), "no longer waiting for the GM");
    let (status, back) = stack
        .send(
            "GET",
            &format!("/api/v1/drafts/{request}"),
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert_eq!(back["editing"]["requested"], false, "{back}");
    assert_eq!(
        back["editing"]["sent_back"],
        format!(
            "the edit could not be applied: {}",
            charming_rpg_engine::HALTED_FOR_PLAYERS
        ),
        "{back}"
    );
}

#[tokio::test]
async fn an_edit_in_a_world_waits_for_the_gm_who_applies_or_sends_it_back() {
    let stack = stack().await;
    let (gina, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let id = sable["id"].as_str().unwrap();
    let (status, said) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/yard/offers/{id}/accept"),
            Some(&gina),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    let path = "/api/v1/worlds/yard/seats/first_hero/edit";
    let cy = stack.sign_in("cy", "cy@example.org").await;
    let (status, said) = stack.send("POST", path, Some(&cy), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "only its player: {said}");
    let (status, edit) = stack.send("POST", path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::CREATED, "{edit}");
    assert_eq!(edit["editing"]["place"], "world");
    assert_eq!(edit["editing"]["world"], "yard");

    let after = stack.rate(&bob, &edit, "skills", "LORE", "2").await;
    assert_eq!(after["editing"]["applies"], false, "Skills needs the GM");
    let (status, sent) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");
    assert_eq!(sent["applied"], false);
    // Waiting, it cannot change
    let (status, said) = stack
        .pick(
            &bob,
            &edit,
            "skills",
            json!({ "value": { "id": "LORE", "value": "1" } }),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");

    let requests = "/api/v1/worlds/yard/edit-requests";
    let (status, _) = stack.send("GET", requests, Some(&bob), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, waiting) = stack.send("GET", requests, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{waiting}");
    assert_eq!(waiting[0]["name"], "Sable");
    assert_eq!(waiting[0]["steps"], json!(["Skills"]));
    let request = waiting[0]["id"].as_str().unwrap();

    // Sent back, with why, it reopens for its player, and the world's
    // streams are told, as the GM's own notice of it says nothing
    let mut watcher = stack.stream("yard", &bob).await;
    let back = json!({ "reason": "Not mid-dungeon. Ask again at the inn." });
    let (status, said) = stack
        .send(
            "POST",
            &format!("{requests}/{request}/send-back"),
            Some(&gina),
            Some(back),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let told = next_text(&mut watcher).await;
    assert!(told.contains(r#""changes":["seat"]"#), "sent back: {told}");
    drop(watcher);
    let draft = format!("/api/v1/drafts/{request}");
    let (_, reopened) = stack.send("GET", &draft, Some(&bob), None).await;
    assert_eq!(
        reopened["editing"]["sent_back"],
        "Not mid-dungeon. Ask again at the inn."
    );
    assert_eq!(reopened["editing"]["requested"], false);
    let (_, waiting) = stack.send("GET", requests, Some(&gina), None).await;
    assert_eq!(waiting, json!([]));

    // Sent again, and applied
    let (status, _) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (status, applied) = stack
        .send(
            "POST",
            &format!("{requests}/{request}/apply"),
            Some(&gina),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{applied}");
    let (status, _) = stack.send("GET", &draft, Some(&bob), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "the edit's draft has gone");
    let (_, timeline) = stack
        .send("GET", "/api/v1/worlds/yard/timeline", Some(&gina), None)
        .await;
    let text = timeline.to_string();
    assert!(text.contains("Sable edited: Skills, Lore 0 → 2"), "{text}");
    assert!(text.contains("sent back: Not mid-dungeon"), "{text}");

    // A change to a step which needs no GM applies at once
    let (_, edit) = stack.send("POST", path, Some(&bob), None).await;
    let name = json!({ "text": { "text": "Rouge" } });
    let (status, said) = stack.pick(&bob, &edit, "name", name).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, done) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["applied"], true);

    // Taken back, the library has what the world's edits made
    let (status, back) = stack
        .send(
            "POST",
            "/api/v1/worlds/yard/seats/first_hero/take-back",
            Some(&bob),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{back}");
    let (_, stored) = stack
        .send("GET", &format!("/api/v1/characters/{id}"), Some(&bob), None)
        .await;
    assert_eq!(stored["name"], "Rouge");
    assert_eq!(
        stored["attributes"]["LORE"],
        json!({ "kind": "number", "value": "2" })
    );
    assert_eq!(stored["edits"].as_array().unwrap().len(), 2);
    assert_eq!(stored["edits"][0]["world"], "yard");
    assert_eq!(stored["edits_played"], 2, "none since it last played");
    // Edited again in the library, it starts from the world's choices
    let (_, again) = stack
        .send(
            "POST",
            &format!("/api/v1/characters/{id}/edit"),
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(again["steps"][0]["text"], "Rouge");
}

#[tokio::test]
async fn an_offer_shows_its_edits_and_can_be_sent_back() {
    let stack = stack().await;
    let (gina, bob, sable) = stack.yard().await;
    let id = sable["id"].as_str().unwrap();
    let (_, edit) = stack
        .send(
            "POST",
            &format!("/api/v1/characters/{id}/edit"),
            Some(&bob),
            None,
        )
        .await;
    stack.rate(&bob, &edit, "skills", "LORE", "2").await;
    let (status, _) = stack.finish_draft(&bob, &edit).await;
    assert_eq!(status, StatusCode::OK);

    stack.offer_to_yard(&bob, &sable).await;
    let (_, offers) = stack
        .send("GET", "/api/v1/worlds/yard/offers", Some(&gina), None)
        .await;
    assert_eq!(offers[0]["edits"][0]["change"]["steps"], json!(["Skills"]));

    let back = format!("/api/v1/worlds/yard/offers/{id}/send-back");
    let (status, _) = stack
        .send("POST", &back, Some(&bob), Some(json!({ "reason": "No" })))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "only the GM");
    let (status, said) = stack
        .send("POST", &back, Some(&gina), Some(json!({ "reason": "" })))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let reason = json!({ "reason": "Red needs a weapon for this one." });
    // Bob holds no seat in the world, so his own stream is where he hears why
    let mut bobs = stack.my_stream(&bob).await;
    let (status, said) = stack.send("POST", &back, Some(&gina), Some(reason)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let told = next_text(&mut bobs).await;
    assert!(told.starts_with("event: notice\n"), "{told}");
    assert!(told.contains(r#""kind":"offer_sent_back""#), "{told}");
    assert!(told.contains(r#""world":"yard""#), "{told}");
    assert!(told.contains(&format!(r#""character":"{id}""#)), "{told}");
    assert!(
        told.contains("was sent back from") && told.contains("Red needs a weapon for this one."),
        "{told}"
    );
    assert!(!told.contains(r#""session""#), "{told}");
    let (_, offers) = stack
        .send("GET", "/api/v1/worlds/yard/offers", Some(&gina), None)
        .await;
    assert_eq!(offers, json!([]));
    let character = format!("/api/v1/characters/{id}");
    let (_, stored) = stack.send("GET", &character, Some(&bob), None).await;
    assert_eq!(
        stored["sent_back"]["reason"],
        "Red needs a weapon for this one."
    );
    assert_eq!(stored["sent_back"]["seat"], "first_hero");

    // Offered again, what was said is old
    stack.offer_to_yard(&bob, &sable).await;
    let (_, stored) = stack.send("GET", &character, Some(&bob), None).await;
    assert_eq!(stored["sent_back"], Value::Null);
}

/// Levels in the library (see Advancement in docs/engine/characters.md): gained at once, listed by class,
/// revised, and the last taken back.
#[tokio::test]
async fn a_library_character_gains_revises_and_takes_back_a_level() {
    let stack = stack_of(Arc::new(MemoryUsers::new()), &[], &[], web_content()).await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let made = stack.made_fighter(&ann).await;
    let id = made["id"].as_str().unwrap();
    let shelved = stack.shelved(&ann, id).await;
    assert_eq!(shelved["advances"], true);
    assert!(shelved["levels"].is_null(), "{shelved}");

    let (status, done, chosen) = stack
        .gain(&ann, &format!("/api/v1/characters/{id}/advance"))
        .await;
    assert_eq!(chosen["editing"]["applies"], true, "a library needs no GM");
    assert_eq!(status, StatusCode::OK, "{done}");
    let shelved = stack.shelved(&ann, id).await;
    assert_eq!(shelved["levels"], json!(["The Blade"]));
    assert_eq!(
        shelved["attributes"]["LEVEL"],
        json!({ "kind": "number", "value": "2" })
    );

    // Revised, it opens with its choices; there is no second to revise
    let (status, said) = stack
        .send(
            "POST",
            &format!("/api/v1/characters/{id}/levels/2/edit"),
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    let (status, revising) = stack
        .send(
            "POST",
            &format!("/api/v1/characters/{id}/levels/1/edit"),
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{revising}");
    let draft = format!("/api/v1/drafts/{}", revising["id"].as_str().unwrap());
    let (status, _) = stack.send("DELETE", &draft, Some(&ann), None).await;
    assert!(status.is_success());

    // Taken back
    let (status, back) = stack
        .send(
            "POST",
            &format!("/api/v1/characters/{id}/levels/take-back"),
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{back}");
    let (status, done) = stack.finish_draft(&ann, &back).await;
    assert_eq!(status, StatusCode::OK, "{done}");
    let shelved = stack.shelved(&ann, id).await;
    assert!(shelved["levels"].is_null(), "{shelved}");
    assert_eq!(
        shelved["attributes"]["LEVEL"],
        json!({ "kind": "number", "value": "1" })
    );
}

/// Levels in a world: due only as the advancement says, then a request the
/// GM applies.
#[tokio::test]
async fn a_level_in_a_world_is_due_then_waits_for_the_gm() {
    let stack = stack_of(Arc::new(MemoryUsers::new()), &[], &[], web_content()).await;
    let gina = stack.sign_in("gina", "gina@example.org").await;
    let body = json!({ "id": "arena", "system": "duel", "scenario": "duel_dawn", "seed": 1 });
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let gm = text(&made["tokens"], "gm");
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack
        .invited(&ann, "arena", &made["tokens"], "player")
        .await;
    let vale = stack.made_fighter(&ann).await;
    let id = vale["id"].as_str().unwrap();
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/arena/seats/red",
            Some(&ann),
            Some(json!({ "library": id })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, said) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/arena/offers/{id}/accept"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    let seat = || async {
        let (_, seats) = stack
            .send("GET", "/api/v1/worlds/arena/seats", Some(&ann), None)
            .await;
        seats
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["character"] == "red")
            .unwrap()
            .clone()
    };
    let red = seat().await;
    assert_eq!(
        (&red["advances"], &red["level_due"]),
        (&json!(true), &json!(false))
    );
    let start = "/api/v1/worlds/arena/seats/red/advance";
    let (status, said) = stack.send("POST", start, Some(&ann), None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(
        said["error"],
        "Vale has no level due yet. The GM says when one is."
    );

    // The GM raises Vale's fame, and a level is due
    let fame = json!({"kind": "set", "entity": red["id"], "attribute": "FAME", "value": {"kind": "number", "value": "1"}});
    let (status, said) = stack
        .send("POST", "/api/v1/worlds/arena/edits", Some(&gm), Some(fame))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(seat().await["level_due"], true);
    let (status, sent, chosen) = stack.gain(&ann, start).await;
    assert_eq!(chosen["editing"]["applies"], false, "the GM approves");
    assert_eq!(status, StatusCode::ACCEPTED, "{sent}");

    let (_, waiting) = stack
        .send("GET", "/api/v1/worlds/arena/edit-requests", Some(&gm), None)
        .await;
    assert_eq!(waiting[0]["name"], "Vale");
    let request = waiting[0]["id"].as_str().unwrap();
    let (status, applied) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/arena/edit-requests/{request}/apply"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{applied}");
    let red = seat().await;
    assert_eq!(red["levels"], json!(["The Blade"]));
    assert_eq!(red["level_due"], false, "Level 2 needs fame 2");
}

/// A level which cannot start, from a mistake in the game's rules, is told to
/// its player, and to the GM, who sees it on the Timeline and in the
/// summary's errors, with whose level it was.
#[tokio::test]
async fn a_level_which_cannot_start_is_told_to_the_gm_too() {
    let content = tempfile::tempdir().unwrap();
    copy_tree(&web_content(), content.path());
    let file = content.path().join("systems/duel/system.charmrpg");
    let rules = std::fs::read_to_string(&file).unwrap();
    let broken = rules.replace(
        "short = \"Which school do you train in?\"",
        "short = \"Which ${[1][5]}?\"",
    );
    assert_ne!(rules, broken, "the step's words were found");
    std::fs::write(&file, broken).unwrap();
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().to_path_buf(),
    )
    .await;
    let gina = stack.sign_in("gina", "gina@example.org").await;
    let body = json!({ "id": "arena", "system": "duel", "scenario": "duel_dawn", "seed": 1 });
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let gm = text(&made["tokens"], "gm");
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack
        .invited(&ann, "arena", &made["tokens"], "player")
        .await;
    let vale = stack.made_fighter(&ann).await;
    let id = vale["id"].as_str().unwrap();
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/arena/seats/red",
            Some(&ann),
            Some(json!({ "library": id })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, said) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/arena/offers/{id}/accept"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/arena/seats", Some(&ann), None)
        .await;
    let red = seats
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["character"] == "red")
        .unwrap()
        .clone();
    let fame = json!({"kind": "set", "entity": red["id"], "attribute": "FAME", "value": {"kind": "number", "value": "1"}});
    let (status, said) = stack
        .send("POST", "/api/v1/worlds/arena/edits", Some(&gm), Some(fame))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/arena/seats/red/advance",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    let told = said["error"].as_str().unwrap();
    assert!(told.contains("have a mistake"), "{told}");

    // The GM is told, whose level and why
    let (_, log) = stack
        .send(
            "GET",
            "/api/v1/worlds/arena/timeline?limit=1000",
            Some(&gm),
            None,
        )
        .await;
    let log = log.to_string();
    assert!(
        log.contains("Gain a level for Vale, and it could not start")
            && log.contains("have a mistake"),
        "{log}"
    );
    // The player's own log does not say it
    let (_, own) = stack
        .send(
            "GET",
            "/api/v1/worlds/arena/timeline?limit=1000",
            Some(&ann),
            None,
        )
        .await;
    assert!(!own.to_string().contains("could not start"), "{own}");
}

/// House rules changed in play reach a character already seated: the GM's
/// preview lists it, its player's check of taking it back says what the rules
/// now ask of it, and nothing it chose is taken (see Characters made before
/// the rules changed in docs/engine/characters.md).
#[tokio::test]
async fn house_rules_changed_in_play_are_said_to_each_character_they_reach() {
    let stack = stack().await;
    let (gm, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let id = sable["id"].as_str().unwrap();
    let accept = format!("/api/v1/worlds/yard/offers/{id}/accept");
    let (status, said) = stack.send("POST", &accept, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");

    // Nothing to say before the rules change
    let check = "/api/v1/worlds/yard/seats/first_hero/take-back";
    let (status, back) = stack.send("GET", check, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert!(back.get("house_rules").is_none(), "{back}");

    // The GM reads what Generous Dicey would do: two more attribute points,
    // which Sable, made with fourteen, has not spent
    let rules = json!({ "under": ["generous_dicey"], "over": [] });
    let (status, report) = stack
        .send(
            "POST",
            "/api/v1/worlds/yard/layers/check",
            Some(&gm),
            Some(rules.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    let reached = report["characters"].as_array().unwrap();
    assert_eq!(reached.len(), 1, "{report}");
    assert_eq!(reached[0]["name"], "Sable");
    let said = reached[0]["lines"].to_string();
    assert!(said.contains("2 points still to spend"), "{said}");
    assert!(said.contains("You keep what you chose"), "{said}");

    // Changed, the character keeps what it chose, and its player is told
    let (status, done) = stack
        .send("PUT", "/api/v1/worlds/yard/layers", Some(&gm), Some(rules))
        .await;
    assert_eq!(status, StatusCode::OK, "{done}");
    assert_eq!(done["characters"], report["characters"]);
    let (status, back) = stack.send("GET", check, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "{back}");
    let told = back["house_rules"].to_string();
    assert!(told.contains("2 points still to spend"), "{told}");
    assert_eq!(back["house_rules_steps"], json!(["attributes"]));
}

/// A game system updated since a library character was made is said when it
/// is taken back, by its versions (what changed is not kept), and the
/// character stays takeable.
#[tokio::test]
async fn an_updated_game_system_is_said_in_the_check_of_taking_a_character_back() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    let from = content();
    for sub in ["systems/dicey", "scenarios/dicey_start", "layers", "themes"] {
        copy_tree(&from.join(sub), &root.join(sub));
    }
    let stack = stack_of(Arc::new(MemoryUsers::new()), &[], &[], root.clone()).await;
    let (gm, bob, sable) = stack.yard().await;
    stack.offer_to_yard(&bob, &sable).await;
    let id = sable["id"].as_str().unwrap();
    let accept = format!("/api/v1/worlds/yard/offers/{id}/accept");
    let (status, said) = stack.send("POST", &accept, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let check = "/api/v1/worlds/yard/seats/first_hero/take-back";
    let (_, back) = stack.send("GET", check, Some(&bob), None).await;
    assert!(back.get("house_rules").is_none(), "{back}");

    // The game system is updated on the server
    let file = root.join("systems/dicey/system.charmrpg");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("version     = \"0.1.0\""));
    std::fs::write(
        &file,
        text.replace("version     = \"0.1.0\"", "version     = \"0.2.0\""),
    )
    .unwrap();
    let (status, back) = stack.send("GET", check, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "{back}");
    let said = back["house_rules"].to_string();
    assert!(
        said.contains("The game's rules changed, from version 0.1.0 to 0.2.0."),
        "{said}"
    );
    assert!(back.get("house_rules_steps").is_none(), "{back}");
}
