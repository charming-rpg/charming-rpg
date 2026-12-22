//! What the lists say of worlds and their parties: open seats, who is here, and who came.

use super::*;

/// A design's character written by hand has the line its game's sheet says,
/// as one made with the character maker has: worked out from its values,
/// not from choices it has not got.
#[tokio::test]
async fn a_hand_written_character_has_its_sheets_summary_in_the_party() {
    let sheet = "sheet \"fighter\" {\n  subject_type = character\n  summary      = \"Strength ${subject.STR} · ${subject.name}\"\n  page \"main\" {\n    label = \"Main\"\n    group \"g\" {\n      row \"str\" {\n        value = subject.STR\n      }\n    }\n  }\n}\n";
    let (stack, gm, _kept) = designing_on(sheet).await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Lodge", "system": "uugh"})),
        )
        .await;
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let fixed = scenario.replace("system = uugh", "system = uugh\n  player = grok");
    stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": fixed, "revision": 1})),
        )
        .await;
    let lodge = "map \"lodge\" {\n  type    = place\n  name    = \"The lodge\"\n  grid    = \"square\"\n  columns = 4\n  rows    = 4\n  scale   = 1\n}\n\nentity \"grok\" {\n  type     = character\n  name     = \"Grok\"\n  location = lodge\n  at       = point(1, 1)\n  STR      = 3\n  INT      = 1\n  BNK      = 2\n  LIF      = 5\n}\n";
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/lodge.charmrpg"),
            Some(&gm),
            Some(json!({"text": lodge, "revision": 2})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (status, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{party}");
    assert_eq!(party["party"][0]["entity"], "grok", "{party}");
    assert_eq!(party["party"][0]["made"], false, "{party}");
    assert_eq!(party["party"][0]["summary"], "Strength 3 · Grok", "{party}");
}

/// An open seat (see An open seat in For a design in docs/page/making-a-character.md): a character for
/// a player to make at the table, written as a plain character of the type
/// the game's character maker makes, in the party, marked, and listed as one
/// not made; and what is refused.
#[tokio::test]
async fn an_open_seat_is_made_in_the_party_for_a_player_to_make() {
    let (stack, gm) = designing().await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "dicey", "from": "dicey_start"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let (_, before) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let players = before["party"].as_array().unwrap().len();

    let (status, said) = stack
        .send(
            "POST",
            &at("/seats"),
            Some(&gm),
            Some(json!({"name": "  "})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, seat) = stack
        .send(
            "POST",
            &at("/seats"),
            Some(&gm),
            Some(json!({"name": "Novice \"Nib\""})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{seat}");
    assert_eq!(seat["entity"], "novice_nib", "{seat}");
    assert_eq!(seat["check"]["ok"], true, "{seat}");

    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let party_file = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(
        party_file.contains(
            "# An open seat: a player makes this character at the table\nentity \"novice_nib\" {\n  type = hero\n  name = \"Novice \\\"Nib\\\"\"\n"
        ),
        "{party_file}"
    );
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let list = party["party"].as_array().unwrap();
    assert_eq!(list.len(), players + 1, "{party}");
    let seat = &list[players];
    assert_eq!(seat["entity"], "novice_nib", "{party}");
    assert_eq!(seat["name"], "Novice \"Nib\"", "{party}");
    assert_eq!(seat["made"], false, "{party}");
    assert_eq!(seat["open"], true, "{party}");
    // The ones written by hand are not open seats
    assert!(
        list[..players].iter().all(|m| m.get("open").is_none()),
        "{party}"
    );

    // A second of the same name has a key of its own
    let (status, again) = stack
        .send(
            "POST",
            &at("/seats"),
            Some(&gm),
            Some(json!({"name": "Novice \"Nib\""})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{again}");
    assert_eq!(again["entity"], "novice_nib_2", "{again}");
}

/// Who has a world open is told to its GMs alone, as a stream opens and as
/// the last closes, and read in the members, with when they were last here.
#[tokio::test]
async fn the_gms_are_told_who_has_the_world_open() {
    let stack = stack().await;
    let (gina, bob, cy) = stack.manual_table().await;
    let members = |who: String| {
        let stack = &stack;
        async move {
            let (status, list) = stack
                .send("GET", "/api/v1/worlds/table/members", Some(&who), None)
                .await;
            assert_eq!(status, StatusCode::OK, "{list}");
            list
        }
    };
    let find = |list: &Value, name: &str| -> Value {
        list.as_array()
            .unwrap()
            .iter()
            .find(|m| m["email"].as_str().is_some_and(|e| e.starts_with(name)))
            .unwrap()
            .clone()
    };

    // The GM is here, and the others are not
    let mut ginas = stack.stream("table", &gina).await;
    // A GM's own coming is no news to the GMs
    let list = members(gina.clone()).await;
    assert_eq!(find(&list, "gina")["online"], true, "{list}");
    assert_eq!(find(&list, "bob")["online"], false, "{list}");
    assert!(find(&list, "bob").get("last_here").is_none(), "{list}");

    // Bob opens it, in two tabs' worth of streams: the GM is told once
    let mut cys = stack.stream("table", &cy).await;
    let bobs = stack.stream("table", &bob).await;
    let told = next_text(&mut ginas).await;
    assert!(told.contains(r#""changes":["presence"]"#), "{told}");
    let told = next_text(&mut ginas).await;
    assert!(told.contains(r#""changes":["presence"]"#), "cy: {told}");
    let again = stack.stream("table", &bob).await;
    let read = tokio::time::timeout(std::time::Duration::from_millis(300), ginas.frame());
    assert!(read.await.is_err(), "told of a second stream");
    let list = members(gina.clone()).await;
    assert_eq!(find(&list, "bob")["online"], true, "{list}");

    // A player is told nothing of it
    let read = tokio::time::timeout(std::time::Duration::from_millis(300), cys.frame());
    assert!(read.await.is_err(), "a player was told who is here");

    // One closing leaves them here; the last closing, and a moment, tells the GM
    drop(bobs);
    let read = tokio::time::timeout(std::time::Duration::from_millis(300), ginas.frame());
    assert!(read.await.is_err(), "told as one of two streams closed");
    assert_eq!(find(&members(gina.clone()).await, "bob")["online"], true);
    drop(again);
    let told = next_text(&mut ginas).await;
    assert!(told.contains(r#""changes":["presence"]"#), "{told}");
    let list = members(gina.clone()).await;
    let bob_now = find(&list, "bob");
    assert_eq!(bob_now["online"], false, "{list}");
    assert!(bob_now["last_here"].as_u64().unwrap() > 0, "{list}");

    // Only a GM reads who is here
    let (status, _) = stack
        .send("GET", "/api/v1/worlds/table/members", Some(&bob), None)
        .await;
    assert_ne!(status, StatusCode::OK);
}

/// Who came to a session is said as it starts, changed by the GM later, and
/// read back as a record across sessions, everyone's for the GM and a
/// player's own for them (see Attendance in docs/engine/seats.md).
#[tokio::test]
async fn who_came_to_each_session_is_kept_and_read_back() {
    let stack = stack().await;
    let (gina, bob, cy, _) = stack.table().await;
    stack.claim(&bob, "table", "ugga").await;
    let uri = "/api/v1/worlds/table/session";
    let (status, read) = stack.send("GET", uri, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    let members = read["members"].as_array().unwrap();
    assert_eq!(members.len(), 3, "the players, and no GM: {read}");
    let id_of = |who: &str| {
        members
            .iter()
            .find(|m| m["name"].as_str().unwrap().contains(who))
            .unwrap()["member"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (bob_id, cy_id) = (id_of("bob"), id_of("cy"));
    let held = members
        .iter()
        .find(|m| m["member"] == bob_id.as_str())
        .unwrap();
    assert_eq!(held["seat"], "ugga", "{read}");
    assert_eq!(read["free"][0]["seat"], "uugh", "{read}");

    let start = json!({"kind": "start", "attendance": [
        {"member": bob_id, "here": "present"},
        {"member": cy_id, "here": "away", "covered": {"kind": "member", "member": bob_id}},
    ]});
    let (status, outcome) = stack.send("POST", uri, Some(&gina), Some(start)).await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, read) = stack.send("GET", uri, Some(&gina), None).await;
    let said = &read["attendance"];
    assert_eq!(said["session"], 1, "{read}");
    assert_eq!(said["people"][0]["seat"], "ugga", "{read}");
    assert_eq!(said["people"][0]["character"], "Ugga", "{read}");
    assert_eq!(said["people"][1]["here"], "away", "{read}");
    // Cy holds no seat, so no one plays it for them
    assert_eq!(said["people"][1].get("covered"), None, "{read}");
    stack.claim(&cy, "table", "uugh").await;
    let cover = json!({"kind": "attendance", "session": 1, "attendance": [
        {"member": bob_id, "here": "present"},
        {"member": cy_id, "here": "away", "covered": {"kind": "member", "member": bob_id}},
    ]});
    let (_, outcome) = stack.send("POST", uri, Some(&gina), Some(cover)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, read) = stack.send("GET", uri, Some(&gina), None).await;
    let covered = &read["attendance"]["people"][1]["covered"];
    assert_eq!(
        covered,
        &json!({"kind": "member", "member": bob_id}),
        "{read}"
    );

    let record = "/api/v1/worlds/table/attendance";
    let (status, rows) = stack.send("GET", record, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    assert_eq!(rows[0]["characters"], json!(["Ugga"]), "{rows}");
    assert_eq!(rows[0]["came"], 1, "{rows}");
    assert_eq!(rows[1]["came"], 0, "{rows}");
    assert_eq!(rows[1]["missed_in_a_row"], 1, "{rows}");
    let (_, mine) = stack.send("GET", record, Some(&bob), None).await;
    assert_eq!(mine.as_array().unwrap().len(), 1, "{mine}");
    assert_eq!(mine[0]["member"], bob_id.as_str(), "{mine}");

    // The GM says Cy came late, after all; a player cannot
    let late = json!({"kind": "attendance", "session": 1, "attendance": [
        {"member": bob_id, "here": "present"},
        {"member": cy_id, "here": "late"},
    ]});
    assert_eq!(
        stack
            .send("POST", uri, Some(&cy), Some(late.clone()))
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (_, outcome) = stack.send("POST", uri, Some(&gina), Some(late)).await;
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, rows) = stack.send("GET", record, Some(&gina), None).await;
    assert_eq!(rows[1]["came"], 1, "{rows}");
    assert_eq!(rows[1]["missed_in_a_row"], 0, "{rows}");
    let stranger = json!({"kind": "attendance", "session": 1, "attendance": [
        {"member": "nobody", "here": "present"},
    ]});
    let (status, _) = stack.send("POST", uri, Some(&gina), Some(stranger)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}
