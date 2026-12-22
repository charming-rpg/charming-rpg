//! A user's library of characters.

use super::*;

#[tokio::test]
async fn a_library_is_kept_by_game_system_and_belongs_to_no_world() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let (status, shelves) = stack
        .send("GET", "/api/v1/characters", Some(&ann), None)
        .await;
    assert_eq!((status, shelves), (StatusCode::OK, json!({"systems": []})));

    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/characters",
            Some(&ann),
            Some(json!({
                "system": "uugh",
                "name": "Grok",
                "attributes": {"strength": {"kind": "number", "value": "40.125"}, "title": {"kind": "string", "value": "the Big"}},
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert!(!made["system_version"].as_str().unwrap().is_empty());
    assert_eq!(made["created"], NOW_SECONDS * 1000);
    stack.add_character(&ann, "uugh", "Aag").await;

    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&ann), None)
        .await;
    let shelves = library["systems"].as_array().unwrap();
    assert_eq!(shelves.len(), 1);
    assert_eq!(shelves[0]["system"], "uugh");
    assert_eq!(shelves[0]["name"], "Uugh!");
    let names: Vec<&str> = shelves[0]["characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Aag", "Grok"]);
    // Exactly as given, with no number made inexact.
    assert_eq!(
        shelves[0]["characters"][1]["attributes"]["strength"]["value"],
        "40.125"
    );

    // A world coming and going changes nothing.
    stack.create(&ann, "bonk").await;
    stack
        .send("DELETE", "/api/v1/worlds/bonk", Some(&ann), None)
        .await;
    let (_, after) = stack
        .send("GET", "/api/v1/characters", Some(&ann), None)
        .await;
    assert_eq!(after, library);

    let (_, none) = stack
        .send("GET", "/api/v1/characters?system=other", Some(&ann), None)
        .await;
    assert_eq!(none, json!({"systems": []}));
}

#[tokio::test]
async fn a_library_is_its_owners_alone() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let grok = stack.add_character(&ann, "uugh", "Grok").await;
    let path = format!("/api/v1/characters/{}", grok["id"].as_str().unwrap());
    let changed = json!({"name": "Bob's now", "attributes": {}});

    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(library, json!({"systems": []}));
    for (method, body) in [("GET", None), ("PUT", Some(changed)), ("DELETE", None)] {
        let (status, _) = stack.send(method, &path, Some(&bob), body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method}");
    }
    let (status, same) = stack.send("GET", &path, Some(&ann), None).await;
    assert_eq!((status, same), (StatusCode::OK, grok));

    // Neither a world's token nor the server's nor an operator's reaches it.
    let tokens = stack.create(&ann, "bonk").await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    for token in [
        text(&tokens, "gm"),
        "the server token, long enough to keep".to_string(),
    ] {
        let (status, _) = stack.send("GET", &path, Some(&token), None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
    }
    let (status, _) = stack.send("GET", &path, Some(&admin), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack.send("GET", "/api/v1/characters", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_character_is_changed_and_removed() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let grok = stack.add_character(&ann, "uugh", "Grok").await;
    let path = format!("/api/v1/characters/{}", grok["id"].as_str().unwrap());

    stack.pass_time(5);
    let (status, changed) = stack
        .send(
            "PUT",
            &path,
            Some(&ann),
            Some(json!({"name": "Grok Big", "attributes": {"strength": {"kind": "number", "value": "3"}}})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["name"], "Grok Big");
    assert_eq!(changed["created"], NOW_SECONDS * 1000);
    assert_eq!(changed["updated"], (NOW_SECONDS + 5) * 1000);

    // The game system stays.
    let (status, _) = stack
        .send(
            "PUT",
            &path,
            Some(&ann),
            Some(json!({"name": "G", "attributes": {}, "system": "other"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _) = stack.send("DELETE", &path, Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = stack.send("GET", &path, Some(&ann), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_library_refuses_what_it_cannot_keep() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let add = |body: Value| stack.send("POST", "/api/v1/characters", Some(&ann), Some(body));

    let (status, said) = add(json!({"system": "nowhere", "name": "Grok"})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(said["error"].as_str().unwrap().contains("nowhere"));

    let long = "x".repeat(101);
    for name in ["", "   ", "a\nb", long.as_str()] {
        let (status, _) = add(json!({"system": "uugh", "name": name})).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{name:?}");
    }
    let (status, said) = add(json!({
        "system": "uugh",
        "name": "Grok",
        "attributes": {"friend": {"kind": "list", "value": [{"kind": "entity", "value": 7}]}},
    }))
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(said["error"].as_str().unwrap().contains("friend"));
    let (status, _) = add(json!({
        "system": "uugh",
        "name": "Grok",
        "attributes": {"title": {"kind": "string", "value": "a\u{0}b"}},
    }))
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // A floating point number is not a game value.
    let (status, said) = add(json!({
        "system": "uugh",
        "name": "Grok",
        "attributes": {"strength": 1.5},
    }))
    .await;
    assert!(status.is_client_error(), "{status} {said}");
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&ann), None)
        .await;
    assert_eq!(library, json!({"systems": []}));
}

#[tokio::test]
async fn a_server_without_sign_in_has_no_library() {
    let dir = tempfile::tempdir().unwrap();
    let now_ms = Arc::new(AtomicU64::new(0));
    let mut config = config("http://127.0.0.1:1", &dir, &now_ms);
    config.oidc = None;
    let worlds = Arc::new(Worlds::new(config).unwrap());
    let stack = Stack {
        router: router(Arc::clone(&worlds)),
        worlds,
        issuer: String::new(),
        script: start_provider().await.1,
        now_ms,
        dir,
        users: Arc::new(MemoryUsers::new()),
    };
    let (status, said) = stack
        .send(
            "GET",
            "/api/v1/characters",
            Some("the server token, long enough to keep"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(said["error"].as_str().unwrap().contains("no sign-in"));
}

/// A game whose heroes have notes their player writes, made by a choice
/// process, and a scenario with a seat for one, for writing notes in the
/// library and in a world.
fn noted_content() -> tempfile::TempDir {
    let content = tempfile::tempdir().unwrap();
    let system = content.path().join("systems").join("noted");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::write(
        system.join("system.charmrpg"),
        r#"
system "noted" {
  name    = "Noted"
  version = "0.1.0"
}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 1
  }
  attribute "NOTES" {
    type       = string
    default    = ""
    label      = "Notes"
    written_by = "player"
    visible    = viewer == self
  }
}
sheet "hero" {
  subject_type = hero
  summary      = "Level ${subject.LEVEL}"
  page "main" {
    label = "Main"
    group "g" {
      row "level" {
        value = subject.LEVEL
      }
      text "notes" {
        value = subject.NOTES
      }
    }
  }
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = hero
  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
}
"#,
    )
    .unwrap();
    let scenario = content.path().join("scenarios").join("noted_start");
    std::fs::create_dir_all(&scenario).unwrap();
    // A party made by choices, ready for a newcomer to take
    let party = content.path().join("scenarios").join("noted_party");
    std::fs::create_dir_all(&party).unwrap();
    std::fs::write(
        party.join("scenario.charmrpg"),
        r#"
scenario "noted_party" {
  name               = "Noted Party"
  version            = "0.1.0"
  system             = noted
  min_system_version = "0.1.0"
  players            = [sable, wren]
}
entity "sable" {
  choices {
    version = "0.1.0"
    step "name" { text = "Sable" }
  }
}
entity "wren" {
  choices {
    version = "0.1.0"
    step "name" { text = "Wren" }
  }
}
"#,
    )
    .unwrap();
    std::fs::write(
        scenario.join("scenario.charmrpg"),
        r#"
scenario "noted_start" {
  name               = "Noted Start"
  version            = "0.1.0"
  system             = noted
  min_system_version = "0.1.0"
  players            = [one, two]
}
entity "one" {
  type        = hero
  name        = "One"
  description = "Steady, and *first* in."
}
entity "two" {
  type = hero
  name = "Two"
}
"#,
    )
    .unwrap();
    content
}

/// A library character's notes are written by its owner, one attribute at a
/// time, held to what a world's sheet holds them to; nothing the rules read
/// is written so, and it stays checked. In a world, they are written there,
/// and come back with it (see Notes in docs/engine/sheets.md).
#[tokio::test]
async fn a_library_characters_notes_are_written_by_its_owner_alone() {
    let content = noted_content();
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().to_path_buf(),
    )
    .await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let draft = stack.draft(&bob, "noted").await;
    let name = json!({ "text": { "text": "Sable" } });
    let (status, said) = stack.pick(&bob, &draft, "name", name).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let finish = format!("/api/v1/drafts/{}/finish", text(&draft, "id"));
    let (status, made) = stack
        .send("POST", &finish, Some(&bob), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["checked"], "0.1.0");
    let id = text(&made, "id");
    let notes = format!("/api/v1/characters/{id}/attributes/NOTES");
    let write = |value: &str| Some(json!({ "value": value }));

    let (status, written) = stack
        .send(
            "PUT",
            &notes,
            Some(&bob),
            write("Owes Brannoc *a debt*.\r\nAsk him."),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{written}");
    assert_eq!(
        written["attributes"]["NOTES"],
        json!({"kind": "string", "value": "Owes Brannoc *a debt*.\nAsk him."})
    );
    assert_eq!(
        written["checked"], "0.1.0",
        "it is still as the rules made it"
    );
    // Its sheet says the notes are its owner's to write, and has them
    let (_, sheet) = stack
        .send(
            "GET",
            &format!("/api/v1/characters/{id}/sheet/-"),
            Some(&bob),
            None,
        )
        .await;
    assert!(
        sheet.to_string().contains("\"writes\":\"NOTES\""),
        "{sheet}"
    );
    assert!(sheet.to_string().contains("a debt"), "{sheet}");
    // And its card says what its player writes
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(
        library["systems"][0]["characters"][0]["writes"],
        json!(["Notes"])
    );

    // Nothing the rules read, nothing the game lacks, no markup, and
    // nobody else
    let level = format!("/api/v1/characters/{id}/attributes/LEVEL");
    let (status, said) = stack.send("PUT", &level, Some(&bob), write("9")).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    assert!(
        text(&said, "error").contains("not written by a player"),
        "{said}"
    );
    let none = format!("/api/v1/characters/{id}/attributes/WEALTH");
    let (status, _) = stack.send("PUT", &none, Some(&bob), write("9")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, said) = stack
        .send("PUT", &notes, Some(&bob), write("<b>bold</b>"))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        text(&said, "error").starts_with("Notes is plain text"),
        "{said}"
    );
    let cy = stack.sign_in("cy", "cy@example.org").await;
    let (status, _) = stack.send("PUT", &notes, Some(&cy), write("Mine")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, kept) = stack
        .send("GET", &format!("/api/v1/characters/{id}"), Some(&bob), None)
        .await;
    assert_eq!(kept["attributes"]["NOTES"], written["attributes"]["NOTES"]);
    assert_eq!(
        kept["attributes"].get("LEVEL"),
        written["attributes"].get("LEVEL")
    );

    // In a world, its notes are written there, and the world's copy comes
    // back with it
    let gina = stack.sign_in("gina", "gina@example.org").await;
    let body = json!({ "id": "yard", "system": "noted", "scenario": "noted_start", "seed": 1 });
    let (status, world) = stack
        .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{world}");
    let tokens = stack.operator_tokens("yard").await;
    let manual = json!({ "kind": "gm", "mode": "manual" });
    let gm = text(&tokens, "gm");
    let (status, said) = stack
        .send("POST", "/api/v1/worlds/yard/edits", Some(&gm), Some(manual))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    stack.invited(&bob, "yard", &tokens, "player").await;
    // A seat says what its scenario says of it, for choosing who to play
    let (_, seats) = stack
        .send("GET", "/api/v1/worlds/yard/seats", Some(&bob), None)
        .await;
    assert_eq!(
        seats[0]["description"], "Steady, and *first* in.",
        "{seats}"
    );
    assert!(seats[1].get("description").is_none(), "{seats}");
    let offered = json!({ "library": id });
    let seat = "/api/v1/worlds/yard/seats/one";
    let (status, said) = stack.send("POST", seat, Some(&bob), Some(offered)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, said) = stack.send("PUT", &notes, Some(&bob), write("Here")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(text(&said, "error").contains("offered"), "{said}");
    let accept = format!("/api/v1/worlds/yard/offers/{id}/accept");
    let (status, said) = stack.send("POST", &accept, Some(&gina), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    // Written from the library, it is written in the world's copy, the one
    // played, as an edit by its player on the Timeline: before any session
    // has started, and between two
    let in_play = "/api/v1/worlds/yard/entities/one/attributes/NOTES";
    let in_sheet = "/api/v1/worlds/yard/entities/one/sheet/hero";
    let (status, said) = stack
        .send("PUT", &notes, Some(&bob), write("Next time: ask Brannoc."))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(
        said["attributes"]["NOTES"],
        json!({"kind": "string", "value": "Next time: ask Brannoc."}),
        "{said}"
    );
    let (_, sheet) = stack.send("GET", in_sheet, Some(&bob), None).await;
    assert!(sheet.to_string().contains("ask Brannoc"), "{sheet}");
    let (_, library) = stack
        .send(
            "GET",
            &format!("/api/v1/characters/{id}/sheet/-"),
            Some(&bob),
            None,
        )
        .await;
    assert!(
        library.to_string().contains("ask Brannoc"),
        "the library's sheet reads the world's: {library}"
    );
    let (_, gm_sheet) = stack.send("GET", in_sheet, Some(&gm), None).await;
    assert!(gm_sheet.to_string().contains("ask Brannoc"), "{gm_sheet}");
    let (_, timeline) = stack
        .send(
            "GET",
            "/api/v1/worlds/yard/timeline?limit=1000",
            Some(&gm),
            None,
        )
        .await;
    assert!(
        timeline.to_string().contains("ask Brannoc"),
        "it is on the Timeline: {timeline}"
    );
    // Plain text still, and the rules' own values are not written so
    let (status, said) = stack
        .send("PUT", &notes, Some(&bob), write("<b>no</b>"))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, _) = stack.send("PUT", &level, Some(&bob), write("9")).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // Between sessions, the world's sheet and the library's write alike
    let session = "/api/v1/worlds/yard/session";
    let (status, said) = stack
        .send("POST", session, Some(&gm), Some(json!({"kind": "start"})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let end = json!({"kind": "end", "played": ["one"]});
    let (status, said) = stack.send("POST", session, Some(&gm), Some(end)).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, said) = stack
        .send("PUT", &notes, Some(&bob), write("Between: the key."))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, sheet) = stack.send("GET", in_sheet, Some(&bob), None).await;
    assert!(sheet.to_string().contains("Between: the key."), "{sheet}");
    let (status, said) = stack
        .send("PUT", in_play, Some(&bob), write("Between: the lock."))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["kind"], "accepted", "{said}");
    // Nobody else writes it from their library
    let (status, _) = stack.send("PUT", &notes, Some(&cy), write("Mine")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, said) = stack
        .send("PUT", in_play, Some(&bob), write("Brannoc paid me back."))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["kind"], "accepted", "{said}");
    let back = format!("{seat}/take-back");
    let (status, said) = stack.send("POST", &back, Some(&bob), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, kept) = stack
        .send("GET", &format!("/api/v1/characters/{id}"), Some(&bob), None)
        .await;
    assert_eq!(
        kept["attributes"]["NOTES"],
        json!({"kind": "string", "value": "Brannoc paid me back."}),
        "{kept}"
    );
    // And it is written in the library again
    let (status, said) = stack.send("PUT", &notes, Some(&bob), write("Home.")).await;
    assert_eq!(status, StatusCode::OK, "{said}");
}

/// A scenario's party made by choices is offered in Make a character, and a
/// character taken is copied into the library as it is: made by the same
/// choices, its own, whoever takes the same one (see Ready-made characters in
/// PAGE.md).
#[tokio::test]
async fn a_ready_made_character_is_copied_into_the_library_as_it_is() {
    let content = noted_content();
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().to_path_buf(),
    )
    .await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let (status, ready) = stack
        .send("GET", "/api/v1/ready-made", Some(&bob), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{ready}");
    // Only the scenario whose party is made by choices; each says what it is
    let scenarios = ready["scenarios"].as_array().unwrap();
    assert_eq!(scenarios.len(), 1, "{ready}");
    assert_eq!(scenarios[0]["scenario"], "noted_party");
    assert_eq!(scenarios[0]["system"], "noted");
    assert_eq!(
        scenarios[0]["characters"],
        json!([
            {"seat": "sable", "name": "Sable", "summary": "Level 1"},
            {"seat": "wren", "name": "Wren", "summary": "Level 1"},
        ]),
        "{ready}"
    );
    let take = |seat: &str| Some(json!({ "scenario": "noted_party", "seat": seat }));
    let (status, got) = stack
        .send("POST", "/api/v1/ready-made", Some(&bob), take("sable"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{got}");
    assert_eq!(got["name"], "Sable");
    assert_eq!(got["system"], "noted");
    assert_eq!(got["checked"], "0.1.0");
    // It is in the library, as any character is, and takes notes
    let id = text(&got, "id");
    let (_, library) = stack
        .send("GET", "/api/v1/characters", Some(&bob), None)
        .await;
    assert_eq!(library["systems"][0]["characters"][0]["id"], id);
    assert_eq!(library["systems"][0]["characters"][0]["summary"], "Level 1");
    let notes = format!("/api/v1/characters/{id}/attributes/NOTES");
    let (status, _) = stack
        .send("PUT", &notes, Some(&bob), Some(json!({"value": "Mine."})))
        .await;
    assert_eq!(status, StatusCode::OK);
    // Another takes the same one, and has a copy of their own
    let cy = stack.sign_in("cy", "cy@example.org").await;
    let (status, theirs) = stack
        .send("POST", "/api/v1/ready-made", Some(&cy), take("sable"))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{theirs}");
    assert_ne!(theirs["id"], got["id"]);
    assert_eq!(theirs["attributes"]["NOTES"]["value"], "", "{theirs}");
    // What is not there is refused, and nobody signed out takes one
    let (status, _) = stack
        .send("POST", "/api/v1/ready-made", Some(&bob), take("nobody"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let none = Some(json!({ "scenario": "none", "seat": "sable" }));
    let (status, _) = stack
        .send("POST", "/api/v1/ready-made", Some(&bob), none)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack
        .send("POST", "/api/v1/ready-made", None, take("sable"))
        .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}
