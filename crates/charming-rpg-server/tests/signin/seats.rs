//! Library characters offered into seats, played there and taken back.

use super::*;

#[tokio::test]
async fn the_gm_accepts_a_library_character_into_a_seat() {
    let stack = stack().await;
    let (gina, bob, _) = stack.manual_table().await;
    let grok = stack.strong(&bob, "Grok").await;

    let (status, offered) = stack.bring(&bob, "uugh", &grok).await;
    assert_eq!(status, StatusCode::OK, "{offered}");
    assert_eq!(offered["offered"], true);
    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Uugh", "not yet");
    // The player's library says which seat it waits for, to say so and withdraw it
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    let waiting = &library["systems"][0]["characters"][0];
    assert_eq!(
        (waiting["offered"].clone(), waiting["seat"].clone()),
        (json!(true), json!("uugh"))
    );

    // Only the GM can read it, and it can be told from what fits.
    let offers = "/api/v1/worlds/table/offers";
    let (status, _) = stack.send("GET", offers, Some(&bob), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, list) = stack.send("GET", offers, Some(&gina), None).await;
    let one = format!("{offers}/{grok}");
    let (status, said) = stack.send("GET", &one, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said, list[0]);
    let (status, _) = stack.send("GET", &one, Some(&bob), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _) = stack
        .send("GET", &format!("{offers}/nobody"), Some(&gina), None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(list[0]["name"], "Grok");
    assert_eq!(list[0]["from"], "bob@example.org");
    assert_eq!(
        list[0]["used"],
        json!({"THROW": {"kind": "number", "value": "90"}})
    );
    assert_eq!(
        list[0]["left_out"],
        json!(["TITLE is not part of this seat"])
    );

    // It cannot change while it is offered.
    let path = format!("/api/v1/characters/{grok}");
    let body = json!({"name": "Grok", "attributes": {"THROW": {"kind": "number", "value": "100"}}});
    let (status, _) = stack.send("PUT", &path, Some(&bob), Some(body)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, _) = stack.send("DELETE", &path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let accept = format!("{offers}/{grok}/accept");
    let (status, _) = stack
        .send("POST", &accept, Some(&bob), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    let seat = stack.seat(&gina, "uugh").await;
    assert_eq!(seat["name"], "Grok");
    assert_eq!(seat["taken"], true);
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/table", Some(&bob), None)
        .await;
    assert_eq!(summary["player"], seat["id"]);
    let (_, list) = stack.send("GET", offers, Some(&gina), None).await;
    assert_eq!(list, json!([]));
    // The GM who accepted it did it
    assert_eq!(stack.seating_actors(&gina).await, ["GM"]);
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(library["systems"][0]["characters"][0]["world"], "table");
    assert_eq!(library["systems"][0]["characters"][0]["offered"], false);
}

#[tokio::test]
async fn a_refused_offer_leaves_the_character_free() {
    let stack = stack().await;
    let (gina, bob, cy) = stack.manual_table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;

    let path = format!("/api/v1/worlds/table/offers/{grok}");
    let (status, _) = stack.send("DELETE", &path, Some(&cy), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "not theirs to refuse");
    let (status, _) = stack.send("DELETE", &path, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK);

    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Uugh");
    let (status, _) = stack.bring(&bob, "uugh", &grok).await;
    assert_eq!(status, StatusCode::OK, "it can be offered again");
    let (status, _) = stack.send("DELETE", &path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "and its owner can withdraw it");
}

#[tokio::test]
async fn a_seated_character_is_not_withdrawn_as_an_offer() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    let (status, said) = stack.bring(&bob, "uugh", &grok).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    // The Timeline says its player brought it, not the GM
    assert_eq!(stack.seating_actors(&gina).await, ["uugh"]);

    // Someone outside the world is told nothing of what is in it.
    let dan = stack.sign_in("dan", "dan@example.org").await;
    let path = format!("/api/v1/worlds/table/offers/{grok}");
    let (status, _) = stack.send("DELETE", &path, Some(&dan), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // Seated at once, so it is taken back, not withdrawn.
    let (status, _) = stack.send("DELETE", &path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack.send("DELETE", &path, Some(&gina), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(library["systems"][0]["characters"][0]["world"], "table");
    let take_back = "/api/v1/worlds/table/seats/uugh/take-back";
    let (status, _) = stack
        .send("POST", take_back, Some(&bob), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_world_failing_to_seat_an_offer_frees_the_seat_it_claimed() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_with(users.clone()).await;
    let (gina, bob, _) = stack.manual_table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    // The world's file loses its Timeline, so seating fails, as a broken
    // file would.
    rusqlite::Connection::open(stack.dir.path().join("worlds/table.db"))
        .unwrap()
        .execute_batch("DROP TABLE timeline")
        .unwrap();
    let accept = format!("/api/v1/worlds/table/offers/{grok}/accept");
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{said}");
    let members = users.members("table").unwrap();
    let held: Vec<_> = members.iter().filter_map(|m| m.character.clone()).collect();
    assert_eq!(held, Vec::<String>::new(), "nobody holds a seat");
}

#[tokio::test]
async fn an_automatic_gm_accepts_at_once() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    let (status, said) = stack.bring(&bob, "uugh", &grok).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["offered"], false);
    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Grok");
}

#[tokio::test]
async fn a_library_character_is_in_one_world_at_a_time() {
    let stack = stack().await;
    let (_, bob, cy, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;

    // Into another seat of the same world, or a second one of the owner's.
    let (status, said) = stack.bring(&bob, "ugga", &grok).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let ook = stack.strong(&bob, "Ook").await;
    let (status, said) = stack.bring(&bob, "ugga", &ook).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(
        stack.claim(&bob, "table", "ugga").await,
        StatusCode::CONFLICT
    );

    // Someone else cannot bring what is not theirs, or take the seat.
    let (status, _) = stack.bring(&cy, "ugga", &grok).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let aag = stack.strong(&cy, "Aag").await;
    let (status, _) = stack.bring(&cy, "uugh", &aag).await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
async fn a_character_of_another_game_system_cannot_be_brought() {
    let users = Arc::new(MemoryUsers::new());
    let stack = stack_with(Arc::clone(&users) as Arc<dyn UserStore>).await;
    let (_, bob, _, _) = stack.table().await;
    let foreign = Character {
        id: "foreign".into(),
        system: "other".into(),
        system_version: "1.0.0".into(),
        name: "Grok".into(),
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
    users.add_character("bob", &foreign).unwrap();
    let (status, said) = stack.bring(&bob, "uugh", "foreign").await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(said.to_string().contains("this world plays uugh"), "{said}");
}

impl Stack {
    /// Grok, Bob's, in seat `uugh` of the table, thrown further by the GM.
    async fn grok_gains(&self, gm: &str, bob: &str) -> String {
        let grok = self.strong(bob, "Grok").await;
        let (status, said) = self.bring(bob, "uugh", &grok).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let edit = json!({
            "kind": "set", "entity": "uugh", "attribute": "THROW", "value": {"kind": "number", "value": "91.5"},
        });
        let (status, said) = self
            .send("POST", "/api/v1/worlds/table/edits", Some(gm), Some(edit))
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        grok
    }

    /// That Grok went back with what it gained, and is free to go elsewhere.
    async fn back_with_gains(&self, gm: &str, bob: &str, grok: &str) {
        let library = format!("/api/v1/characters/{grok}");
        let (_, read) = self.send("GET", &library, Some(bob), None).await;
        assert_eq!(
            read["attributes"]["THROW"],
            json!({"kind": "number", "value": "91.5"})
        );
        assert_eq!(read["world"], Value::Null, "{read}");
        let timeline = "/api/v1/worlds/table/timeline?limit=1000";
        let (_, page) = self.send("GET", timeline, Some(gm), None).await;
        let said = page["entries"].to_string();
        assert!(said.contains("Grok goes back to its library"), "{said}");
    }
}

#[tokio::test]
async fn freeing_a_seat_takes_the_character_back_with_what_it_gained() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.grok_gains(&gina, &bob).await;
    let seat = "/api/v1/worlds/table/seats/uugh";
    let (status, said) = stack.send("DELETE", seat, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    stack.back_with_gains(&gina, &bob, &grok).await;
    let (status, _) = stack.bring(&bob, "ugga", &grok).await;
    assert_eq!(status, StatusCode::OK, "it is free to go elsewhere");
}

#[tokio::test]
async fn a_member_taken_out_takes_their_character_with_what_it_gained() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.grok_gains(&gina, &bob).await;
    let path = "/api/v1/worlds/table/members/bob";
    let (status, said) = stack.send("DELETE", path, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    stack.back_with_gains(&gina, &bob, &grok).await;
}

#[tokio::test]
async fn replacing_the_tokens_takes_everyones_characters_with_what_they_gained() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.grok_gains(&gina, &bob).await;
    let path = "/api/v1/worlds/table/tokens";
    // Its creator replaces them, as another GM may not
    let (status, _) = stack.send("POST", path, Some(&gina), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let (status, said) = stack.send("POST", path, Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let library = format!("/api/v1/characters/{grok}");
    let (_, read) = stack.send("GET", &library, Some(&bob), None).await;
    assert_eq!(
        read["attributes"]["THROW"],
        json!({"kind": "number", "value": "91.5"})
    );
    assert_eq!(read["world"], Value::Null, "{read}");
}

#[tokio::test]
async fn someone_made_gm_by_an_invitation_takes_their_character_back_with_what_it_gained() {
    for by_code in [false, true] {
        let stack = stack().await;
        let (gina, bob, _, _) = stack.table().await;
        let grok = stack.grok_gains(&gina, &bob).await;
        let (status, made) = stack.invitation(&gina, "table", "gm").await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        let code = text(&made, "code");
        let (status, joined) = if by_code {
            let body = json!({ "code": code });
            stack
                .send("POST", "/api/v1/join", Some(&bob), Some(body))
                .await
        } else {
            stack.join(&bob, "table", &code).await
        };
        assert_eq!(status, StatusCode::OK, "{joined}");
        assert_eq!(joined["role"], "gm");
        stack.back_with_gains(&gina, &bob, &grok).await;
        let (_, seats) = stack
            .send("GET", "/api/v1/worlds/table/seats", Some(&gina), None)
            .await;
        let uugh = seats
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["character"] == "uugh");
        assert_eq!(uugh.unwrap()["taken"], false, "{seats}");
    }
}

#[tokio::test]
async fn a_take_back_the_library_cannot_store_ends_no_status() {
    let users = Arc::new(Flaky::default());
    let stack = stack_with(users.clone()).await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let body = json!({"id": "table", "system": "uugh", "scenario": "woolly_morning", "seed": 1});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let gm = stack.operator_tokens("table").await["gm"]
        .as_str()
        .unwrap()
        .to_string();
    let grok = stack.strong(&ann, "Grok").await;
    let (status, said) = stack.bring(&ann, "uugh", &grok).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let start = json!({ "kind": "start_status", "entity": "uugh", "status": "sheep", "lasts": 4 });
    let (status, said) = stack
        .send("POST", "/api/v1/worlds/table/edits", Some(&gm), Some(start))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    users.taking_back_fails.store(true, Ordering::SeqCst);
    let path = "/api/v1/worlds/table/seats/uugh/take-back";
    let (status, said) = stack.send("POST", path, Some(&ann), Some(json!({}))).await;
    assert_ne!(status, StatusCode::OK, "{said}");
    let uugh = "/api/v1/worlds/table/entities/uugh";
    let (_, state) = stack.send("GET", uugh, Some(&gm), None).await;
    assert_eq!(
        state["effects"][0]["status"], "sheep",
        "still on it: {state}"
    );

    let (_, asked) = stack.send("GET", path, Some(&ann), None).await;
    assert_eq!(asked["ending"], json!(["Sheep"]), "{asked}");

    users.taking_back_fails.store(false, Ordering::SeqCst);
    let (status, back) = stack.send("POST", path, Some(&ann), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{back}");
}

#[tokio::test]
async fn a_restart_keeps_a_library_character_in_its_seat() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    let restart = "/api/v1/worlds/table/restart";
    let (status, said) = stack
        .send("POST", restart, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Grok");
}

#[tokio::test]
async fn a_character_goes_back_with_what_it_gained() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    let edit = json!({
        "kind": "set", "entity": "uugh", "attribute": "THROW", "value": {"kind": "number", "value": "91.5"},
    });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/table/edits",
            Some(&gina),
            Some(edit),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let path = "/api/v1/worlds/table/seats/uugh/take-back";

    // Only its holder can, and asking first changes nothing.
    let (status, _) = stack.send("GET", path, Some(&gina), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, back) = stack.send("GET", path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert_eq!(
        back["attributes"]["THROW"],
        json!({"kind": "number", "value": "91.5"})
    );
    let library = format!("/api/v1/characters/{grok}");
    let (_, read) = stack.send("GET", &library, Some(&bob), None).await;
    assert_eq!(
        read["attributes"]["THROW"],
        json!({"kind": "number", "value": "90"})
    );

    let (status, _) = stack.send("POST", path, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);

    let (_, read) = stack.send("GET", &library, Some(&bob), None).await;
    assert_eq!(
        read["attributes"]["THROW"],
        json!({"kind": "number", "value": "91.5"})
    );
    assert_eq!(
        read["attributes"]["TITLE"],
        json!({"kind": "string", "value": "the Big"}),
        "kept"
    );
    assert_eq!(read["name"], "Grok");
    let seat = stack.seat(&gina, "uugh").await;
    assert_eq!(
        (seat["taken"].clone(), seat["name"].clone()),
        (json!(false), json!("Grok"))
    );
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(library["systems"][0]["characters"][0]["world"], Value::Null);
    let (status, _) = stack.send("POST", path, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "it is back already");
    let (status, _) = stack.bring(&bob, "ugga", &grok).await;
    assert_eq!(status, StatusCode::OK, "and free to go elsewhere");
}

/// The GM undoes the newest tick they can.
async fn undo_last(stack: &Stack, gm: &str) {
    let path = "/api/v1/worlds/table/undo";
    let (_, list) = stack.send("GET", path, Some(gm), None).await;
    let tick = list["undo"][0]["tick"].clone();
    let (status, undone) = stack
        .send("POST", path, Some(gm), Some(json!({ "to": tick })))
        .await;
    assert_eq!(status, StatusCode::OK, "{undone}");
    assert_eq!(undone["kind"], "accepted", "{undone}");
}

#[tokio::test]
async fn an_undo_past_a_seating_seats_the_character_again() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    undo_last(&stack, &gina).await;

    // The library says it is in the seat, so the world has it there again,
    // and taking it back gives the library Grok, not the seat's Uugh.
    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Grok");
    let path = "/api/v1/worlds/table/seats/uugh/take-back";
    let (status, back) = stack.send("POST", path, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{back}");
    let library = format!("/api/v1/characters/{grok}");
    let (_, read) = stack.send("GET", &library, Some(&bob), None).await;
    assert_eq!(read["name"], "Grok");
    assert_eq!(
        read["attributes"]["THROW"],
        json!({"kind": "number", "value": "90"})
    );
}

/// Seating the characters again reads them with their places, not one at a
/// time, and a user's drafts are counted, not read (the review of the
/// stores: before, one read of a character for each, and every draft read).
#[tokio::test]
async fn placements_and_drafts_are_read_in_one_query_each() {
    let users = Arc::new(Flaky::default());
    let stack = stack_with(users.clone()).await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    undo_last(&stack, &gina).await;
    users.characters_read.store(0, Ordering::SeqCst);
    // Settling the world seats the character again
    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Grok");
    assert_eq!(users.characters_read.load(Ordering::SeqCst), 0);
}

/// What removing a user would take counts their drafts, and reads none.
#[tokio::test]
async fn a_users_drafts_are_counted_not_read() {
    let users = Arc::new(Flaky::default());
    let stack = stack_naming(
        users.clone() as Arc<dyn UserStore>,
        &[],
        &[],
        content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    stack.draft(&ann, "dicey").await;
    users.drafts_read.store(0, Ordering::SeqCst);
    let (status, what) = stack
        .send("GET", "/api/v1/users/ann/removal", Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{what}");
    assert_eq!(what["drafts"], 1, "{what}");
    assert_eq!(users.drafts_read.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn an_undo_past_a_take_back_leaves_the_character_in_its_library() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    let path = "/api/v1/worlds/table/seats/uugh/take-back";
    let (status, _) = stack.send("POST", path, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    undo_last(&stack, &gina).await;

    // The world has Grok in the seat again, but its library has it back, so
    // the seat keeps it as the world's own, and the library may send it on.
    let timeline = "/api/v1/worlds/table/timeline?limit=1000";
    let (_, page) = stack.send("GET", timeline, Some(&gina), None).await;
    let said = page["entries"].to_string();
    assert!(
        said.contains("Grok stays, as the world's own: its library has it back"),
        "{said}"
    );
    let (status, _) = stack.send("POST", path, Some(&bob), Some(json!({}))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "nothing of Bob's is there");
    let (status, said) = stack.bring(&bob, "ugga", &grok).await;
    assert_eq!(status, StatusCode::OK, "{said}");
}

#[tokio::test]
async fn a_seating_cut_short_is_mended() {
    let users = Arc::new(Flaky::default());
    let stack = stack_with(users.clone()).await;
    let (gina, bob, _) = stack.manual_table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    users.seating_fails.store(true, Ordering::SeqCst);
    let accept = format!("/api/v1/worlds/table/offers/{grok}/accept");
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_ne!(status, StatusCode::OK, "{said}");
    assert_eq!(stack.seat(&gina, "uugh").await["name"], "Grok");
    users.seating_fails.store(false, Ordering::SeqCst);

    // The world has it, so the library is told so, and it is no offer.
    let offers = "/api/v1/worlds/table/offers";
    let (_, list) = stack.send("GET", offers, Some(&gina), None).await;
    assert_eq!(list, json!([]));
    let path = format!("{offers}/{grok}");
    let (status, _) = stack.send("DELETE", &path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "it cannot be withdrawn");
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    let held = &library["systems"][0]["characters"][0];
    assert_eq!(
        (held["world"].clone(), held["offered"].clone()),
        (json!("table"), json!(false))
    );
    let take_back = "/api/v1/worlds/table/seats/uugh/take-back";
    let (status, _) = stack
        .send("POST", take_back, Some(&bob), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_player_with_no_seat_cannot_move_the_turns_on() {
    let content = tempfile::tempdir().unwrap();
    let root = content.path();
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(
        root.join("systems/s/system.charmrpg"),
        r#"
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
entity_type "being" {}
action "poke" {
  label = "Poke"
  actor = being
}
"#,
    )
    .unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        r#"
scenario "sc" {
  name    = "Sc"
  system  = s
  gm      = "manual"
  players = [hero, rat]
}
entity "room" {
  type = place
}
entity "hero" {
  type     = being
  location = room
}
entity "rat" {
  type     = being
  location = room
}
"#,
    )
    .unwrap();
    let stack = stack_of(Arc::new(MemoryUsers::new()), &[], &[], root.to_path_buf()).await;
    let gina = stack.sign_in("gina", "gina@example.org").await;
    let body = json!({"id": "w", "system": "s", "scenario": "sc", "seed": 0});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "w", &made["tokens"], "player").await;
    let (_, started) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/encounters/current",
            Some(&gina),
            Some(json!({"start": true})),
        )
        .await;
    assert_eq!(started["kind"], "accepted", "{started}");
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/w", Some(&gina), None)
        .await;
    let first = summary["turns"]["who"].clone();

    // Bob has claimed no seat, so he is nobody in the order, and not the GM.
    for asked in [
        json!({"kind": "end"}),
        json!({"kind": "delay", "after": "rat"}),
        json!({"kind": "ready", "action": "poke", "ready": "rat_moves"}),
    ] {
        let (status, said) = stack
            .send("POST", "/api/v1/worlds/w/turn", Some(&bob), Some(asked))
            .await;
        assert_eq!(status, StatusCode::CONFLICT, "{said}");
    }
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/w", Some(&gina), None)
        .await;
    assert_eq!(
        summary["turns"]["who"], first,
        "the turn stays where it was"
    );

    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/turn",
            Some(&gina),
            Some(json!({"kind": "end"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/w", Some(&gina), None)
        .await;
    assert_ne!(summary["turns"]["who"], first, "the GM can");
}

#[tokio::test]
async fn each_player_claims_a_character_and_plays_it_alone() {
    let stack = stack().await;
    let (ann, bob, cy, _) = stack.table().await;

    // With no character, a player sees the world and its seats, and no more.
    let (status, summary) = stack
        .send("GET", "/api/v1/worlds/table", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["player"], Value::Null);
    let (status, said) = stack
        .send("GET", "/api/v1/worlds/table/actions", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/table/seats", Some(&bob), None)
        .await;
    assert_eq!(seats[1]["character"], "ugga");
    assert_eq!(seats[1]["name"], "Ugga");
    assert_eq!(seats[1]["taken"], false);

    assert_eq!(stack.claim(&bob, "table", "ugga").await, StatusCode::OK);
    assert_eq!(
        stack.claim(&cy, "table", "ugga").await,
        StatusCode::CONFLICT
    );
    assert_eq!(
        stack.claim(&cy, "table", "nobody").await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(stack.claim(&cy, "table", "uugh").await, StatusCode::OK);

    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/table/seats", Some(&bob), None)
        .await;
    assert_eq!(seats[1]["yours"], true);
    assert_eq!(seats[0]["yours"], false);
    assert_eq!(seats[0]["taken"], true);
    assert_eq!(seats[0]["held_by"], Value::Null, "for the GM alone");
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/table/seats", Some(&ann), None)
        .await;
    assert_eq!(seats[0]["held_by"], "cy@example.org");

    let (status, outcome) = stack.act(&bob, "table", json!({"action": "wake_up"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(outcome["kind"], "accepted");
    let (_, mine) = stack
        .send(
            "GET",
            "/api/v1/worlds/table/views/character_sheet",
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(mine["panels"][0]["title"], "Ugga");
    let (_, theirs) = stack
        .send(
            "GET",
            "/api/v1/worlds/table/views/character_sheet",
            Some(&cy),
            None,
        )
        .await;
    assert_eq!(theirs["panels"][0]["title"], "Uugh");
    let (_, summary) = stack
        .send("GET", "/api/v1/worlds/table", Some(&bob), None)
        .await;
    let (_, others) = stack
        .send("GET", "/api/v1/worlds/table", Some(&cy), None)
        .await;
    assert_ne!(summary["player"], others["player"]);
    stack.act(&cy, "table", json!({"action": "wake_up"})).await;
    assert_eq!(stack.acted("table", &ann).await, ["ugga", "uugh"]);
}

#[tokio::test]
async fn a_player_cannot_play_someone_elses_character() {
    let stack = stack().await;
    let (ann, bob, cy, tokens) = stack.table().await;
    stack.claim(&bob, "table", "ugga").await;

    let request = |token: &str, seat: &str| {
        Request::builder()
            .method("POST")
            .uri("/api/v1/worlds/table/actions")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header("charming-character", seat)
            .body(Body::from(json!({"action": "wake_up"}).to_string()))
            .unwrap()
    };
    let status = |r: Request<Body>| {
        let router = stack.router.clone();
        async move { router.oneshot(r).await.unwrap().status() }
    };
    assert_eq!(status(request(&cy, "ugga")).await, StatusCode::FORBIDDEN);
    assert_eq!(status(request(&cy, "uugh")).await, StatusCode::FORBIDDEN);
    assert_eq!(status(request(&bob, "nobody")).await, StatusCode::NOT_FOUND);

    // A world's player token plays only what nobody has claimed.
    let player = text(&tokens, "player");
    assert_eq!(
        status(request(&player, "ugga")).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(status(request(&player, "uugh")).await, StatusCode::OK);
    assert_eq!(stack.acted("table", &ann).await, ["uugh"]);

    // The GM can act for anyone, and it shows.
    assert_eq!(status(request(&ann, "ugga")).await, StatusCode::OK);
    assert_eq!(stack.acted("table", &ann).await, ["uugh", "GM"]);
}

#[tokio::test]
async fn a_seat_the_next_chapter_does_not_have_is_freed() {
    let stack = stack().await;
    let (ann, bob, cy, _) = stack.table().await;
    stack.claim(&bob, "table", "uugh").await;
    stack.claim(&cy, "table", "ugga").await;

    let (status, report) = stack
        .send(
            "POST",
            "/api/v1/worlds/table/chapters",
            Some(&ann),
            Some(json!({"scenario": "next_morning"})),
        )
        .await;

    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["seats_gone"], json!(["ugga"]));
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/table/seats", Some(&ann), None)
        .await;
    let seats = seats.to_string();
    assert!(!seats.contains("ugga"), "{seats}");
    assert!(seats.contains("uugh"), "{seats}");
    let (_, holds) = stack
        .send("GET", "/api/v1/worlds/table/members", Some(&ann), None)
        .await;
    let cy_holds = holds
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["email"] == "cy@example.org");
    assert_eq!(cy_holds.unwrap()["character"], Value::Null, "{holds}");
}

#[tokio::test]
async fn seats_are_freed_and_go_with_the_member() {
    let stack = stack().await;
    let (ann, bob, cy, _) = stack.table().await;
    let seat = "/api/v1/worlds/table/seats/ugga";
    stack.claim(&bob, "table", "ugga").await;

    assert_eq!(
        stack.send("DELETE", seat, Some(&cy), None).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        stack.send("DELETE", seat, Some(&ann), None).await.0,
        StatusCode::OK
    );
    assert_eq!(
        stack.send("DELETE", seat, Some(&ann), None).await.0,
        StatusCode::NOT_FOUND
    );

    assert_eq!(stack.claim(&bob, "table", "ugga").await, StatusCode::OK);
    assert_eq!(
        stack.send("DELETE", seat, Some(&bob), None).await.0,
        StatusCode::OK,
        "its holder can give it up"
    );

    assert_eq!(stack.claim(&bob, "table", "ugga").await, StatusCode::OK);
    stack
        .send(
            "DELETE",
            "/api/v1/worlds/table/members/bob",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(stack.claim(&cy, "table", "ugga").await, StatusCode::OK);
}

#[tokio::test]
async fn claiming_or_freeing_a_seat_is_told_to_the_worlds_streams() {
    let stack = stack().await;
    let (ann, bob, _, _) = stack.table().await;
    let mut watcher = stack.stream("table", &ann).await;

    stack.claim(&bob, "table", "ugga").await;
    let told = next_text(&mut watcher).await;
    assert!(told.contains(r#""changes":["seat"]"#), "claimed: {told}");

    let seat = "/api/v1/worlds/table/seats/ugga";
    assert_eq!(
        stack.send("DELETE", seat, Some(&bob), None).await.0,
        StatusCode::OK
    );
    let told = next_text(&mut watcher).await;
    assert!(told.contains(r#""changes":["seat"]"#), "freed: {told}");
}

#[tokio::test]
async fn seating_or_taking_back_a_library_character_is_told_to_the_worlds_streams() {
    let stack = stack().await;
    let (gina, bob, _) = stack.manual_table().await;
    let grok = stack.strong(&bob, "Grok").await;
    stack.bring(&bob, "uugh", &grok).await;
    let mut watcher = stack.stream("table", &gina).await;

    let accept = format!("/api/v1/worlds/table/offers/{grok}/accept");
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let mut told = String::new();
    while !told.contains(r#""seat""#) {
        told = next_text(&mut watcher).await;
    }

    let take_back = "/api/v1/worlds/table/seats/uugh/take-back";
    let (status, _) = stack
        .send("POST", take_back, Some(&bob), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK);
    let mut told = String::new();
    while !told.contains(r#""seat""#) {
        told = next_text(&mut watcher).await;
    }
}

#[tokio::test]
async fn sound_on_names_a_player_by_their_character_and_never_lists_the_gm() {
    let stack = stack().await;
    let (gina, bob, _, _) = stack.table().await;
    stack.claim(&bob, "table", "ugga").await;
    let listening = "/api/v1/worlds/table/sound/listening";
    for (who, on) in [(&gina, true), (&bob, true)] {
        let (status, said) = stack
            .send("POST", listening, Some(who), Some(json!({"on": on})))
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
    }
    let (_, heard) = stack
        .send("GET", "/api/v1/worlds/table/sound", Some(&gina), None)
        .await;
    let name = stack.seat_name(&gina, "ugga").await;
    assert_eq!(heard["listening"], json!([{"who": name, "on": true}]));
}

#[tokio::test]
async fn a_shared_character_has_no_seat_to_claim() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let tokens = stack.create(&ann, "bonk").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "bonk", &tokens, "player").await;

    assert_eq!(
        stack.claim(&bob, "bonk", "uugh").await,
        StatusCode::CONFLICT
    );
    let (status, _) = stack.act(&bob, "bonk", json!({"action": "wake_up"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(stack.acted("bonk", &text(&tokens, "gm")).await, ["uugh"]);
}

#[tokio::test]
async fn only_a_characters_player_or_the_gm_answers_for_it() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let cy = stack.sign_in("cy", "cy@example.org").await;
    for seed in 0..40 {
        let world = format!("bite-{seed}");
        let tokens = stack.create_for_two(&ann, &world, seed).await;
        stack.invited(&bob, &world, &tokens, "player").await;
        stack.invited(&cy, &world, &tokens, "player").await;
        stack.claim(&bob, &world, "ugga").await;
        stack.claim(&cy, &world, "uugh").await;
        for action in [json!({"action": "wake_up"})] {
            stack.act(&bob, &world, action).await;
        }
        let actions = format!("/api/v1/worlds/{world}/actions");
        for label in ["Pick up Tree branch", "Go to Outside", "Hit Vorpal Bunny"] {
            let (_, list) = stack.send("GET", &actions, Some(&bob), None).await;
            let Some(option) = list["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["label"].as_str().unwrap().starts_with(label))
            else {
                break;
            };
            let body = json!({"action": option["action"], "inputs": option["inputs"]});
            stack.act(&bob, &world, body).await;
        }
        let path = format!("/api/v1/worlds/{world}");
        let (_, summary) = stack.send("GET", &path, Some(&bob), None).await;
        if summary["prompt"].is_null() {
            continue;
        }
        let id = summary["prompt"]["id"].clone();
        let answer = json!({"prompt": id, "yes": true});
        let prompt = format!("{path}/prompt");
        let (status, said) = stack
            .send("POST", &prompt, Some(&cy), Some(answer.clone()))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(said["error"], "this is Ugga's decision");
        let (status, _) = stack.send("POST", &prompt, Some(&bob), Some(answer)).await;
        assert_eq!(status, StatusCode::OK);
        return;
    }
    panic!("no bite in 40 seeds");
}

#[tokio::test]
async fn a_library_character_the_game_refuses_is_an_outcome_and_leaves_the_seat_free() {
    // The game will not seat one while a Prompt waits: its refusal is
    // answered 200, as every refusal by the game is, and what was done
    // before it, the offer and the seat claimed, is undone (see How
    // answers look in docs/API.md)
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let cy = stack.sign_in("cy", "cy@example.org").await;
    let grok = stack.strong(&cy, "Grok").await;
    for seed in 0..40 {
        let world = format!("bite-{seed}");
        let tokens = stack.create_for_two(&ann, &world, seed).await;
        stack.invited(&bob, &world, &tokens, "player").await;
        stack.invited(&cy, &world, &tokens, "player").await;
        stack.claim(&bob, &world, "ugga").await;
        stack.act(&bob, &world, json!({"action": "wake_up"})).await;
        let actions = format!("/api/v1/worlds/{world}/actions");
        for label in ["Pick up Tree branch", "Go to Outside", "Hit Vorpal Bunny"] {
            let (_, list) = stack.send("GET", &actions, Some(&bob), None).await;
            let Some(option) = list["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|o| o["label"].as_str().unwrap().starts_with(label))
            else {
                break;
            };
            let body = json!({"action": option["action"], "inputs": option["inputs"]});
            stack.act(&bob, &world, body).await;
        }
        let path = format!("/api/v1/worlds/{world}");
        let (_, summary) = stack.send("GET", &path, Some(&bob), None).await;
        if summary["prompt"].is_null() {
            continue;
        }
        let seat = format!("{path}/seats/uugh");
        let (status, said) = stack
            .send("POST", &seat, Some(&cy), Some(json!({"library": grok})))
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        assert_eq!(said["kind"], "rejected");
        let reason = said["reason"].as_str().unwrap();
        assert!(
            reason.contains("'s question waits") && reason.contains("Answer it first"),
            "{reason}"
        );
        let (_, seats) = stack
            .send("GET", &format!("{path}/seats"), Some(&cy), None)
            .await;
        let uugh = seats
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["character"] == "uugh")
            .unwrap();
        assert_eq!(uugh["taken"], false, "{seats}");
        let (_, library) = stack
            .send("GET", "/api/v1/characters", Some(&cy), None)
            .await;
        let kept = &library["systems"][0]["characters"][0];
        assert!(kept["world"].is_null(), "{library}");
        return;
    }
    panic!("no bite in 40 seeds");
}

#[tokio::test]
async fn the_log_is_read_as_the_viewer_sees_it() {
    let stack = stack().await;
    let (ann, bob, _, _) = stack.table().await;
    assert_eq!(stack.claim(&bob, "table", "ugga").await, StatusCode::OK);
    stack.act(&bob, "table", json!({"action": "wake_up"})).await;
    for session in [&ann, &bob] {
        let (status, log) = stack
            .send("GET", "/api/v1/worlds/table/log", Some(session), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{log}");
    }
}

/// A scenario's own character is renamed by the player of its seat, a
/// `renamed` entry by them, and by the GM still; nobody else renames it,
/// and a name is plain text on one line (see Rename an entity in ENGINE.md).
#[tokio::test]
async fn a_player_renames_the_character_their_seat_plays() {
    let stack = stack().await;
    let (gina, bob, cy, _) = stack.table().await;
    assert_eq!(stack.claim(&bob, "table", "uugh").await, StatusCode::OK);
    assert_eq!(stack.claim(&cy, "table", "ugga").await, StatusCode::OK);
    let name = "/api/v1/worlds/table/entities/uugh/name";
    let named = |n: &str| Some(json!({ "name": n }));
    let (status, said) = stack
        .send("PUT", name, Some(&bob), named("  Grok the Bold "))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["kind"], "accepted", "{said}");
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/table/seats", Some(&gina), None)
        .await;
    let uugh = seats
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["character"] == "uugh");
    assert_eq!(uugh.unwrap()["name"], "Grok the Bold", "{seats}");
    let timeline = "/api/v1/worlds/table/timeline?limit=1000";
    let (_, page) = stack.send("GET", timeline, Some(&gina), None).await;
    let renamed = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["kind"] == "renamed")
        .cloned()
        .unwrap_or_else(|| panic!("no renamed entry: {page}"));
    assert_eq!(renamed["actor"], "Uugh", "by its player: {renamed}");
    assert_eq!(renamed["after"], "Grok the Bold", "{renamed}");
    assert_eq!(
        renamed["words"],
        "Grok the Bold: Renamed: Uugh is now Grok the Bold"
    );

    // Not another player's, nor a name which is no name
    let (_, said) = stack.send("PUT", name, Some(&cy), named("Mine")).await;
    assert_eq!(said["kind"], "rejected", "{said}");
    assert_eq!(said["reason"], "Only its player and the GM can rename it.");
    for (bad, why) in [
        ("   ", "A name cannot be empty."),
        ("Grok\nthe Bold", "A name is one line, with no tabs."),
        ("<b>Grok</b>", "A name is plain text"),
        (&"g".repeat(101), "A name can be at most 100 characters"),
        ("Grok the Bold", "It is already called Grok the Bold."),
    ] {
        let (_, said) = stack.send("PUT", name, Some(&bob), named(bad)).await;
        assert_eq!(said["kind"], "rejected", "{said}");
        assert!(text(&said, "reason").starts_with(why), "{said}");
    }
    // The GM renames it still, and may rename it so too
    let (_, said) = stack.send("PUT", name, Some(&gina), named("Uugh")).await;
    assert_eq!(said["kind"], "accepted", "{said}");
    let (_, page) = stack.send("GET", timeline, Some(&gina), None).await;
    let last = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|e| e["kind"] == "renamed")
        .cloned()
        .unwrap();
    assert_eq!(last["actor"], "GM", "{last}");
}
