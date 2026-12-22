//! A character's portrait, from its maker into a world and back.

use super::*;

const PORTRAIT_SYSTEM: &str = r#"
system "s" {
  name    = "S"
  version = "1"
}
entity_type "hero" {}
choice_process "creation" {
  label   = "Make a hero"
  creates = hero
  sheet   = hero

  step "name" {
    kind      = "text"
    label     = "Name"
    attribute = self.name
  }
  step "portrait" {
    kind  = "picture"
    label = "Portrait"
  }
}
view "hero" {
  subject = viewer
  panels  = []
}
"#;

const PORTRAIT_SCENARIO: &str = r#"
scenario "sc" {
  name    = "Sc"
  system  = s
  gm      = "manual"
  players = [hero, rat]
}
entity "hero" {
  type = hero
}
entity "rat" {
  type = hero
}
"#;

impl Stack {
    /// A hero made with a portrait chosen from `session`'s library.
    async fn hero_with(&self, session: &str, name: &str, portrait: Option<&str>) -> Value {
        let draft = self.draft(session, "s").await;
        let text = json!({ "text": { "text": name } });
        let (status, said) = self.pick(session, &draft, "name", text).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        if let Some(id) = portrait {
            let choice = json!({ "picture": { "asset": id } });
            let (status, said) = self.pick(session, &draft, "portrait", choice).await;
            assert_eq!(status, StatusCode::OK, "{said}");
        }
        let (status, made) = self.finish_draft(session, &draft).await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        made
    }

    async fn card(&self, session: &str, id: &str) -> Value {
        let (_, library) = self
            .send("GET", "/api/v1/characters", Some(session), None)
            .await;
        library["systems"][0]["characters"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == id)
            .unwrap()
            .clone()
    }
}

/// A portrait chosen as a character is made is the character's own: its
/// library card has it, a world's seat has it as its portrait, and it comes
/// back, with the world's choice, when the character is taken back (see A
/// character's portrait in docs/engine/characters.md).
#[tokio::test]
async fn a_portrait_chosen_in_the_maker_goes_into_a_world_and_back() {
    let content = tempfile::tempdir().unwrap();
    let root = content.path();
    std::fs::create_dir_all(root.join("systems/s")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    std::fs::write(root.join("systems/s/system.charmrpg"), PORTRAIT_SYSTEM).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        PORTRAIT_SCENARIO,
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
    let cy = stack.sign_in("cy", "cy@example.org").await;
    stack.invited(&bob, "w", &made["tokens"], "player").await;
    stack.invited(&cy, "w", &made["tokens"], "player").await;

    // The step asks for a picture of the player's own library
    let draft = stack.draft(&bob, "s").await;
    let step = draft["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "portrait")
        .unwrap();
    assert_eq!(step["kind"], "picture", "{draft}");
    let (_, lilac) = stack.add_to_library(&bob, a_png(200), "Lilac").await;
    let (_, cys) = stack.add_to_library(&cy, a_png(90), "Cy's").await;
    let (_, sound) = stack.add_to_library(&bob, a_png(10), "Third").await;
    let lilac_id = lilac["id"].as_str().unwrap();
    // Not someone else's, nor one which is not there
    for not_mine in [cys["id"].as_str().unwrap(), "nothing"] {
        let choice = json!({ "picture": { "asset": not_mine } });
        let (status, said) = stack.pick(&bob, &draft, "portrait", choice).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    }
    // Chosen, it is seen in the draft, and the character has it
    let choice = json!({ "picture": { "asset": lilac_id } });
    let (status, said) = stack.pick(&bob, &draft, "portrait", choice).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let seen = said["steps"].as_array().unwrap().clone();
    let seen = seen.iter().find(|s| s["id"] == "portrait").unwrap();
    assert_eq!(seen["picture"], lilac_id, "{said}");
    let text = json!({ "text": { "text": "Ash" } });
    let (status, said) = stack.pick(&bob, &draft, "name", text).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, ash) = stack.finish_draft(&bob, &draft).await;
    assert_eq!(status, StatusCode::CREATED, "{ash}");
    assert_eq!(ash["portrait"], lilac_id);
    let card = stack.card(&bob, ash["id"].as_str().unwrap()).await;
    assert_eq!(card["portrait"], lilac_id);
    assert!(
        card["portrait_url"].as_str().unwrap().contains("files/"),
        "{card}"
    );
    // What it was made from keeps no picture of a library's
    assert!(card.get("made_from").is_none());

    // A hero made with none, leaving it for later, has none
    let plain = stack.hero_with(&bob, "Bran", None).await;
    assert!(plain.get("portrait").is_none(), "{plain}");
    // One is given later, its owner's, and taken off
    let at = format!(
        "/api/v1/characters/{}/portrait",
        plain["id"].as_str().unwrap()
    );
    let (status, said) = stack
        .send("PUT", &at, Some(&bob), Some(json!({"asset": cys["id"]})))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, said) = stack
        .send("PUT", &at, Some(&bob), Some(json!({"asset": lilac_id})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["portrait"], lilac_id);
    let (status, said) = stack
        .send("PUT", &at, Some(&bob), Some(json!({"asset": null})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said.get("portrait").is_none(), "{said}");

    // Offered to a seat and accepted, it is the seat's portrait, a picture
    // of the world's
    let ash_id = ash["id"].as_str().unwrap();
    let body = json!({ "library": ash_id });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/hero",
            Some(&bob),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let accept = format!("/api/v1/worlds/w/offers/{ash_id}/accept");
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, assets) = stack
        .send("GET", "/api/v1/worlds/w/assets", Some(&gina), None)
        .await;
    let held = assets["assets"].as_array().unwrap();
    assert_eq!(held.len(), 1, "{assets}");
    assert_eq!(held[0]["label"], "Lilac");
    assert_eq!(held[0]["source"], lilac_id);
    assert_eq!(held[0]["portrait_of"].as_array().unwrap().len(), 1);

    // Another picture of the world's is its portrait now, the player's
    // choice, which is what goes back. The library's first goes first, so
    // the one the world has is a copy of a file the library no longer has
    let (_, sent) = {
        let from = json!({"from": sound["id"]});
        stack
            .send(
                "POST",
                "/api/v1/worlds/w/assets/from",
                Some(&bob),
                Some(from),
            )
            .await
    };
    let world_number = sent["id"].clone();
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/portrait",
            Some(&bob),
            Some(json!({"asset": world_number})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, _) = stack
        .send(
            "DELETE",
            &format!("/api/v1/assets/{}", sound["id"].as_str().unwrap()),
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, back) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/hero/take-back",
            Some(&bob),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{back}");
    let card = stack.card(&bob, ash_id).await;
    let kept = card["portrait"].as_str().unwrap();
    assert_ne!(kept, lilac_id, "the world's choice came back");
    let (_, library) = stack.send("GET", "/api/v1/assets", Some(&bob), None).await;
    let ids: Vec<&str> = library["assets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&kept),
        "a library picture of the world's copy: {library}"
    );

    // Seated again, with its portrait, and taken back, it is the same
    // picture, and the library has no more of them
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/hero",
            Some(&bob),
            Some(json!({"library": ash_id})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, back) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/hero/take-back",
            Some(&bob),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert_eq!(stack.card(&bob, ash_id).await["portrait"], kept);
    let (_, again) = stack.send("GET", "/api/v1/assets", Some(&bob), None).await;
    assert_eq!(
        again["assets"].as_array().unwrap().len(),
        library["assets"].as_array().unwrap().len()
    );

    // Taking its picture out of the library takes the portrait off the card
    let (status, _) = stack
        .send(
            "DELETE",
            &format!("/api/v1/assets/{kept}"),
            Some(&bob),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert!(stack.card(&bob, ash_id).await.get("portrait").is_none());
}

/// A portrait which is one of the game system's own pictures is kept as a
/// reference, `art:` and the file's name, which costs no library room: the
/// card draws it from the game's art, the world's seat has the file as a
/// picture of its own, and it goes back as the reference (see A character's
/// portrait in docs/engine/characters.md).
#[tokio::test]
async fn a_portrait_from_the_games_own_pictures_costs_the_library_nothing() {
    let content = tempfile::tempdir().unwrap();
    let root = content.path();
    std::fs::create_dir_all(root.join("systems/s/art")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/sc")).unwrap();
    let system = PORTRAIT_SYSTEM.replace(
        "    label = \"Portrait\"\n",
        "    label = \"Portrait\"\n    art   = [\"rope.png\"]\n",
    );
    std::fs::write(root.join("systems/s/system.charmrpg"), system).unwrap();
    std::fs::write(root.join("systems/s/art/rope.png"), a_png(120)).unwrap();
    std::fs::write(
        root.join("scenarios/sc/scenario.charmrpg"),
        PORTRAIT_SCENARIO,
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

    // The step offers it to one with no pictures of their own
    let draft = stack.draft(&bob, "s").await;
    let step = draft["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "portrait")
        .unwrap();
    assert_eq!(step["offered"][0]["id"], "art:rope.png", "{draft}");
    assert_eq!(step["offered"][0]["image"], "rope.png");
    assert_eq!(step["offered"][0]["label"], "Rope");
    // Only one it offers
    let choice = json!({ "picture": { "asset": "art:ghost.png" } });
    let (status, said) = stack.pick(&bob, &draft, "portrait", choice).await;
    assert!(!status.is_success(), "{said}");
    let choice = json!({ "picture": { "asset": "art:rope.png" } });
    let (status, said) = stack.pick(&bob, &draft, "portrait", choice).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let text = json!({ "text": { "text": "Ash" } });
    let (status, said) = stack.pick(&bob, &draft, "name", text).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, ash) = stack.finish_draft(&bob, &draft).await;
    assert_eq!(status, StatusCode::CREATED, "{ash}");
    assert_eq!(ash["portrait"], "art:rope.png");
    let ash_id = ash["id"].as_str().unwrap();
    let card = stack.card(&bob, ash_id).await;
    assert_eq!(card["portrait_url"], "/art/s/rope.png", "{card}");
    // No library picture was made of it
    let (_, library) = stack.send("GET", "/api/v1/assets", Some(&bob), None).await;
    assert!(
        library["assets"].as_array().unwrap().is_empty(),
        "{library}"
    );

    // Given later, it is the game's own, which the game must ship
    let plain = stack.hero_with(&bob, "Bran", None).await;
    let at = format!(
        "/api/v1/characters/{}/portrait",
        plain["id"].as_str().unwrap()
    );
    let (status, said) = stack
        .send(
            "PUT",
            &at,
            Some(&bob),
            Some(json!({"asset": "art:ghost.png"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, said) = stack
        .send(
            "PUT",
            &at,
            Some(&bob),
            Some(json!({"asset": "art:../x.png"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, said) = stack
        .send(
            "PUT",
            &at,
            Some(&bob),
            Some(json!({"asset": "art:rope.png"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["portrait"], "art:rope.png");

    // Seated, its file is the world's own picture, whose source says which
    let body = json!({ "library": ash_id });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/hero",
            Some(&bob),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let accept = format!("/api/v1/worlds/w/offers/{ash_id}/accept");
    let (status, said) = stack
        .send("POST", &accept, Some(&gina), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, assets) = stack
        .send("GET", "/api/v1/worlds/w/assets", Some(&gina), None)
        .await;
    let held = assets["assets"].as_array().unwrap();
    assert_eq!(held.len(), 1, "{assets}");
    assert_eq!(held[0]["source"], "art:rope.png");
    assert_eq!(held[0]["label"], "Rope");
    assert_eq!(held[0]["portrait_of"].as_array().unwrap().len(), 1);
    assert!(
        held[0]["url"].as_str().unwrap().contains("files/"),
        "{assets}"
    );
    let (_, library) = stack.send("GET", "/api/v1/assets", Some(&bob), None).await;
    assert!(
        library["assets"].as_array().unwrap().is_empty(),
        "{library}"
    );

    // Taken back, it is the reference again, and still no library picture
    let (status, back) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/hero/take-back",
            Some(&bob),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{back}");
    assert_eq!(stack.card(&bob, ash_id).await["portrait"], "art:rope.png");
    let (_, library) = stack.send("GET", "/api/v1/assets", Some(&bob), None).await;
    assert!(
        library["assets"].as_array().unwrap().is_empty(),
        "{library}"
    );
}
