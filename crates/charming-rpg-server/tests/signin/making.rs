//! Characters made by a game's choices, in drafts, through the API.

use super::*;

#[tokio::test]
async fn a_character_is_made_through_the_api() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let draft = stack.draft(&ann, "dicey").await;
    assert_eq!(draft["budgets"][0]["left"], "14");
    assert_eq!(draft["steps"][0]["kind"], "text");
    assert_eq!(draft["can_finish"], false);
    let id = draft["id"].as_str().unwrap();
    let path = format!("/api/v1/drafts/{id}");

    let (status, page) = stack
        .send(
            "GET",
            &format!("{path}/steps/attributes/options"),
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["options"][0]["label"], "Brawn");
    assert_eq!(page["options"][0]["short"], "Hits hard, and carries more.");
    assert_eq!(page["options"][0]["raise"]["cost"], "1 point");

    let after = stack.rate(&ann, &draft, "attributes", "BRAWN", "4").await;
    assert_eq!(after["budgets"][0]["left"], "11");

    let (_, list) = stack.send("GET", "/api/v1/drafts", Some(&ann), None).await;
    assert_eq!(list["drafts"][0]["name"], "Dicey");
    assert_eq!(list["drafts"][0]["available"], true);

    // The rules are the server's
    let too_much = json!({ "value": { "id": "BRAWN", "value": "9" } });
    let (status, said) = stack.pick(&ann, &draft, "attributes", too_much).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert_eq!(said["error"], "Brawn is from 1 to 6");
    let (status, said) = stack
        .send(
            "POST",
            &format!("{path}/finish"),
            Some(&ann),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("Name is needed"),
        "{said}"
    );
}

#[tokio::test]
async fn a_stale_tab_is_told_and_changes_nothing() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let draft = stack.draft(&ann, "dicey").await;
    let id = draft["id"].as_str().unwrap();
    stack.rate(&ann, &draft, "attributes", "BRAWN", "2").await;
    let body = json!({ "revision": draft["revision"], "choice": { "value": { "id": "BRAWN", "value": "3" } } });
    let (status, _) = stack
        .send(
            "PUT",
            &format!("/api/v1/drafts/{id}/steps/attributes"),
            Some(&ann),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, now) = stack
        .send("GET", &format!("/api/v1/drafts/{id}"), Some(&ann), None)
        .await;
    assert_eq!(now["budgets"][0]["left"], "13");
}

#[tokio::test]
async fn a_draft_is_its_owners_alone_and_keeps_its_dice_to_itself() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let bob = stack.sign_in("bob", "bob@example.org").await;
    let draft = stack.draft(&ann, "dicey").await;
    assert_eq!(
        draft["state"]["rng"], 0,
        "a client must not see the generator"
    );
    let id = draft["id"].as_str().unwrap();
    let path = format!("/api/v1/drafts/{id}");
    let (status, _) = stack.send("GET", &path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack.send("DELETE", &path, Some(&bob), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = stack.send("GET", &path, None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

/// A character made with a house rule, a Content Layer under any scenario,
/// is made by the game with it, and keeps it as it is saved and read again
/// (see Content Layers in docs/dsl/content-layers.md).
#[tokio::test]
async fn a_character_is_made_with_house_rules() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let body = json!({ "system": "dicey", "layers": ["generous_dicey"] });
    let (status, draft) = stack
        .send("POST", "/api/v1/drafts", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{draft}");
    assert_eq!(draft["budgets"][0]["left"], "16");
    // Read back from the store, it is still the house rules'
    let after = stack.rate(&ann, &draft, "attributes", "BRAWN", "4").await;
    assert_eq!(after["budgets"][0]["left"], "13");
    // The module is given the game system with them
    let (status, rules) = stack
        .send(
            "GET",
            "/api/v1/systems/dicey/creation?layers=generous_dicey",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{rules}");

    // One scenario's alone cannot make a character in a library
    let body = json!({ "system": "uugh", "layers": ["fierce_rabbit"] });
    let (status, said) = stack
        .send("POST", "/api/v1/drafts", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert_eq!(
        said["error"],
        "layer `fierce_rabbit` is for scenario `morning_bonk` alone, so a character in a library cannot be made with it"
    );
}

#[tokio::test]
async fn a_game_with_no_creation_process_cannot_have_a_draft() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let body = json!({ "system": "uugh" });
    let (status, said) = stack
        .send("POST", "/api/v1/drafts", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    assert_eq!(said["error"], "Uugh! has no character creation");
}

#[tokio::test]
async fn a_draft_which_cannot_be_shown_is_not_kept() {
    // A step whose words cannot be worked out: the rules' mistake, which
    // `charming-rpg check` does not see.
    let content = tempfile::tempdir().unwrap();
    let system = content.path().join("systems").join("broken");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::write(
        system.join("system.charmrpg"),
        r#"
system "broken" {
  name    = "Broken"
  version = "0.1.0"
}
entity_type "hero" {}
panel "stats" {
  kind = "attributes"
}
view "sheet" {
  subject_type = hero
  panels       = [stats]
}
choice_process "making" {
  label   = "Make one"
  creates = hero
  sheet   = sheet
  step "name" {
    kind      = "text"
    label     = "Name"
    short     = "Call them ${[1][5]}."
    attribute = self.name
  }
}
"#,
    )
    .unwrap();
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().to_path_buf(),
    )
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let body = json!({ "system": "broken" });
    let (status, said) = stack
        .send("POST", "/api/v1/drafts", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{said}");
    let error = said["error"].as_str().unwrap();
    assert!(
        error.starts_with("The game's rules for making a character have a mistake"),
        "{error}"
    );
    let (_, list) = stack.send("GET", "/api/v1/drafts", Some(&ann), None).await;
    assert_eq!(list["drafts"], json!([]), "nothing is left behind");
}

/// A library character has its sheet's one line, so two of one name can be
/// told apart (new in 1.49.0).
#[tokio::test]
async fn a_library_character_has_its_sheets_summary() {
    let content = tempfile::tempdir().unwrap();
    let system = content.path().join("systems").join("summed");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::write(
        system.join("system.charmrpg"),
        r#"
system "summed" {
  name    = "Summed"
  version = "0.1.0"
}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 1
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
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().to_path_buf(),
    )
    .await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    for level in ["1", "3"] {
        let body = json!({
            "system": "summed",
            "name": "Sable",
            "attributes": { "LEVEL": { "kind": "number", "value": level } },
        });
        let (status, said) = stack
            .send("POST", "/api/v1/characters", Some(&ann), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{said}");
    }
    let (status, library) = stack
        .send("GET", "/api/v1/characters", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{library}");
    let mut summaries: Vec<&str> = library["systems"][0]["characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["summary"].as_str().unwrap())
        .collect();
    summaries.sort_unstable();
    assert_eq!(summaries, ["Level 1", "Level 3"]);
    // And on its sheet
    let id = library["systems"][0]["characters"][0]["id"]
        .as_str()
        .unwrap();
    let (status, sheet) = stack
        .send(
            "GET",
            &format!("/api/v1/characters/{id}/sheet/-"),
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{sheet}");
    assert!(sheet["summary"].as_str().unwrap().starts_with("Level "));
}

/// An offer has its character's sheet line, and the GM reads its sheet
/// though its owner has not shown it; no one else does (new in 1.260.0).
#[tokio::test]
async fn an_offer_has_its_summary_and_its_sheet_to_read() {
    let content = tempfile::tempdir().unwrap();
    let system = content.path().join("systems").join("summed");
    std::fs::create_dir_all(&system).unwrap();
    std::fs::write(
        system.join("system.charmrpg"),
        r#"
system "summed" {
  name    = "Summed"
  version = "0.1.0"
}
entity_type "hero" {
  attribute "LEVEL" {
    type    = number
    default = 1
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
    let scenario = content.path().join("scenarios").join("summed_start");
    std::fs::create_dir_all(&scenario).unwrap();
    std::fs::write(
        scenario.join("scenario.charmrpg"),
        r#"
scenario "summed_start" {
  name               = "Summed Start"
  version            = "0.1.0"
  system             = summed
  min_system_version = "0.1.0"
  players            = [one, two]
}
entity "one" {
  type = hero
  name = "One"
}
entity "two" {
  type = hero
  name = "Two"
}
"#,
    )
    .unwrap();
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().to_path_buf(),
    )
    .await;
    let gina = stack.sign_in("gina", "gina@example.org").await;
    let body = json!({ "id": "yard", "system": "summed", "scenario": "summed_start", "seed": 1 });
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let tokens = stack.operator_tokens("yard").await;
    let gm = text(&tokens, "gm");
    let manual = json!({ "kind": "gm", "mode": "manual" });
    let (status, said) = stack
        .send("POST", "/api/v1/worlds/yard/edits", Some(&gm), Some(manual))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let bob = stack.sign_in("bob", "bob@example.org").await;
    stack.invited(&bob, "yard", &tokens, "player").await;
    let body = json!({
        "system": "summed",
        "name": "Sable",
        "attributes": { "LEVEL": { "kind": "number", "value": "3" } },
    });
    let (status, sable) = stack
        .send("POST", "/api/v1/characters", Some(&bob), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{sable}");
    let offered = json!({ "library": sable["id"] });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/yard/seats/one",
            Some(&bob),
            Some(offered),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");

    let (_, offers) = stack
        .send("GET", "/api/v1/worlds/yard/offers", Some(&gm), None)
        .await;
    assert_eq!(offers[0]["summary"], "Level 3", "{offers}");
    let id = sable["id"].as_str().unwrap();
    let sheet = format!("/api/v1/worlds/yard/offers/{id}/sheet/-");
    let (status, read) = stack.send("GET", &sheet, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["summary"], "Level 3");
    // Not its owner's to read this way, nor another's; nor what is not offered
    let (status, _) = stack.send("GET", &sheet, Some(&bob), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let other = "/api/v1/worlds/yard/offers/nothing/sheet/-";
    let (status, _) = stack.send("GET", other, Some(&gm), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Once it is seated it is no longer an offer
    let accept = format!("/api/v1/worlds/yard/offers/{id}/accept");
    let (status, said) = stack.send("POST", &accept, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, _) = stack.send("GET", &sheet, Some(&gm), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_user_has_only_so_many_drafts() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    for _ in 0..20 {
        stack.draft(&ann, "lanterns").await;
    }
    let body = json!({ "system": "lanterns" });
    let (status, said) = stack
        .send("POST", "/api/v1/drafts", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        said["error"],
        "You have 20 drafts. Finish or throw one away first."
    );
}

#[tokio::test]
async fn a_finished_character_is_checked_until_it_is_changed_by_hand() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let made = stack.made_character(&ann).await;
    assert_eq!(made["checked"], "0.1.0");
    assert_eq!(made["entity_type"], "hero");
    assert_eq!(made["items"][0]["definition"], "paring_knife");
    assert!(made.get("made_from").is_none(), "{made}");

    let (_, list) = stack.send("GET", "/api/v1/drafts", Some(&ann), None).await;
    assert_eq!(list["drafts"], json!([]));

    let id = made["id"].as_str().unwrap();
    let body = json!({ "name": "Sable", "attributes": {} });
    let (status, changed) = stack
        .send(
            "PUT",
            &format!("/api/v1/characters/{id}"),
            Some(&ann),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    assert_eq!(changed["checked"], Value::Null);
}

#[tokio::test]
async fn a_finished_character_plays_with_what_it_bought_and_keeps_it() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let made = stack.made_character(&ann).await;
    let body = json!({ "id": "yard", "system": "dicey", "scenario": "dicey_start", "seed": 1 });
    let (status, world) = stack
        .send("POST", "/api/v1/worlds", Some(&ann), Some(body))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{world}");
    let body = json!({ "library": made["id"] });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/yard/seats/first_hero",
            Some(&ann),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["left_out"], json!([]));

    let (status, sheet) = stack
        .send(
            "GET",
            "/api/v1/worlds/yard/views/character_sheet",
            Some(&ann),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{sheet}");
    let text = sheet.to_string();
    assert!(text.contains("Paring knife"), "{text}");
    assert!(text.contains("Sable"), "{text}");

    let (status, back) = stack
        .send(
            "POST",
            "/api/v1/worlds/yard/seats/first_hero/take-back",
            Some(&ann),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert_eq!(back["items"][0]["definition"], "paring_knife");
    let id = made["id"].as_str().unwrap();
    let (_, stored) = stack
        .send("GET", &format!("/api/v1/characters/{id}"), Some(&ann), None)
        .await;
    assert_eq!(stored["items"], made["items"]);
}

#[tokio::test]
async fn the_rules_for_the_module_hold_no_scenario() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let (status, rules) = stack
        .send("GET", "/api/v1/systems/dicey/creation", Some(&ann), None)
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rules["actions"], json!([]));
    assert_eq!(rules["entities"], json!([]));
    assert_eq!(rules["roll_modifiers"], json!([]));
    assert!(rules["choice_process"]["steps"].is_array());
}

/// The module's game system is gzipped for a client which accepts it, and
/// unzips to the same JSON as the plain answer.
#[tokio::test]
async fn the_rules_for_the_module_are_gzipped() {
    use std::io::Read;
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let (_, plain) = stack
        .send("GET", "/api/v1/systems/dicey/creation", Some(&ann), None)
        .await;
    let request = Request::builder()
        .uri("/api/v1/systems/dicey/creation")
        .header(header::AUTHORIZATION, format!("Bearer {ann}"))
        .header(header::ACCEPT_ENCODING, "gzip, deflate, br")
        .body(Body::empty())
        .unwrap();
    let response = stack.router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_ENCODING], "gzip");
    assert_eq!(response.headers()[header::VARY], "accept-encoding");
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let mut text = String::new();
    flate2::read::GzDecoder::new(&bytes[..])
        .read_to_string(&mut text)
        .unwrap();
    let unzipped: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(unzipped, plain);
    assert!(
        bytes.len() * 4 < text.len(),
        "{} of {}",
        bytes.len(),
        text.len()
    );
}

/// The module's game system, a fifth edition game's 1.6 MB gzipped, is kept by the browser
/// and checked each time by its `ETag`: one which has it is told so, `304`,
/// and sent nothing. It was sent whole each time the maker opened.
#[tokio::test]
async fn the_rules_for_the_module_are_checked_by_their_etag() {
    let stack = stack().await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let ask = |tag: Option<&str>| {
        let mut request = Request::builder()
            .uri("/api/v1/systems/dicey/creation")
            .header(header::AUTHORIZATION, format!("Bearer {ann}"))
            .header(header::ACCEPT_ENCODING, "gzip");
        if let Some(tag) = tag {
            request = request.header(header::IF_NONE_MATCH, tag);
        }
        stack
            .router
            .clone()
            .oneshot(request.body(Body::empty()).unwrap())
    };
    let first = ask(None).await.unwrap();
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(first.headers()[header::CACHE_CONTROL], "private, no-cache");
    let tag = first.headers()[header::ETAG].to_str().unwrap().to_string();
    assert!(tag.starts_with('"') && tag.len() > 10, "{tag}");

    let again = ask(Some(&tag)).await.unwrap();
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(again.headers()[header::ETAG], tag.as_str());
    let bytes = again.into_body().collect().await.unwrap().to_bytes();
    assert!(bytes.is_empty());

    let other = ask(Some("\"0000000000000000\"")).await.unwrap();
    assert_eq!(other.status(), StatusCode::OK);
    // With its house rules, it is another
    let request = Request::builder()
        .uri("/api/v1/systems/dicey/creation?layers=generous_dicey")
        .header(header::AUTHORIZATION, format!("Bearer {ann}"))
        .header(header::IF_NONE_MATCH, &tag)
        .body(Body::empty())
        .unwrap();
    let layered = stack.router.clone().oneshot(request).await.unwrap();
    assert_eq!(layered.status(), StatusCode::OK);
    assert_ne!(layered.headers()[header::ETAG], tag.as_str());
}

/// Made at a higher level (see Advancement in docs/engine/characters.md): creation, then a level added to
/// the draft, finished once, with the level kept as one gained.
#[tokio::test]
async fn a_character_is_made_at_a_higher_level() {
    let stack = stack_of(Arc::new(MemoryUsers::new()), &[], &[], web_content()).await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let draft = stack.draft(&ann, "duel").await;
    let id = draft["id"].as_str().unwrap();
    let name = json!({ "text": { "text": "Vale" } });
    let (_, said) = stack.pick(&ann, &draft, "name", name).await;
    let add = format!("/api/v1/drafts/{id}/levels");
    // No trick yet
    let (status, refused) = stack
        .send(
            "POST",
            &add,
            Some(&ann),
            Some(json!({ "revision": said["state"]["revision"] })),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
    let trick = json!({ "picked": { "chosen": ["riposte"] } });
    let (_, said) = stack.pick(&ann, &draft, "trick", trick).await;
    let (status, level) = stack
        .send(
            "POST",
            &add,
            Some(&ann),
            Some(json!({ "revision": said["state"]["revision"] })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{level}");
    assert_eq!(level["id"], draft["id"]);
    // Nor the draft the level is added to, which could say what the dice
    // will roll
    assert!(level["state"]["base"].is_object(), "{level}");
    assert_eq!(level["state"]["base"]["rng"], 0, "{level}");
    assert_eq!(level["state"]["rng"], 0, "{level}");
    for (step, chosen) in [("school", "blade_school"), ("lesson", "feint")] {
        let pick = json!({ "picked": { "chosen": [chosen] } });
        let (status, said) = stack.pick(&ann, &level, step, pick).await;
        assert_eq!(status, StatusCode::OK, "{said}");
    }
    let (status, made) = stack.finish_draft(&ann, &level).await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["name"], "Vale");
    assert_eq!(
        made["attributes"]["LEVEL"],
        json!({ "kind": "number", "value": "2" })
    );
    let shelved = stack.shelved(&ann, made["id"].as_str().unwrap()).await;
    assert_eq!(shelved["levels"], json!(["The Blade"]));
}

/// A choice which would take others off is not made until the player says
/// so: `409` with `takes_off`, and nothing changed; with `confirm`, it is
/// made, and they are taken off (see Changing your mind in docs/engine/characters.md).
#[tokio::test]
async fn a_choice_which_takes_others_off_waits_to_be_confirmed() {
    let stack = stack().await;
    let (ann, _, _, _) = stack.table().await;
    let draft = stack.draft(&ann, "dicey").await;
    for (id, value) in [("CHARM", "3"), ("WITS", "3")] {
        stack.rate(&ann, &draft, "attributes", id, value).await;
    }
    stack.rate(&ann, &draft, "skills", "HAGGLING", "1").await;
    let lower = json!({ "value": { "id": "CHARM", "value": "2" } });
    let (status, said) = stack.pick(&ann, &draft, "attributes", lower.clone()).await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(said["takes_off"][0]["step"], "skills");
    assert_eq!(said["takes_off"][0]["chosen"], json!(["Haggling 1"]));
    assert_eq!(said["error"], "This takes off Haggling 1 (Skills).");

    let id = draft["id"].as_str().unwrap();
    let path = format!("/api/v1/drafts/{id}");
    let (_, now) = stack.send("GET", &path, Some(&ann), None).await;
    let body = json!({ "revision": now["revision"], "choice": lower, "confirm": true });
    let (status, after) = stack
        .send(
            "PUT",
            &format!("{path}/steps/attributes"),
            Some(&ann),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{after}");
    assert_eq!(
        after["revision"],
        json!(now["revision"].as_u64().unwrap() + 1)
    );
    // Haggling is gone from the skills given; the others stay as they were
    let skills = &after["state"]["choices"]["skills"]["Values"];
    assert!(skills.get("HAGGLING").is_none(), "{skills}");
    assert_eq!(skills["LORE"], "0");
}
