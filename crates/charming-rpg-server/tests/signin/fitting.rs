//! Characters fitting a scenario: what it requires and prefers.

use super::*;

/// Tryout with the two scenarios which ask things of their heroes (see
/// Characters fitting a scenario in docs/dsl/scenarios.md), in a folder of
/// their own, the cellar's GM as given: "manual", a person, or "auto", the rules.
fn asking_content(gm: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    let from = web_content();
    copy_tree(&from.join("systems/tryout"), &root.join("systems/tryout"));
    for scenario in ["tryout_cellar", "tryout_veterans"] {
        let to = root.join("scenarios").join(scenario);
        copy_tree(&from.join("scenarios").join(scenario), &to);
        let file = to.join("scenario.charmrpg");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(
            &file,
            text.replace(
                "gm                 = \"manual\"",
                &format!("gm                 = \"{gm}\""),
            ),
        )
        .unwrap();
    }
    dir
}

impl Stack {
    /// A world of `scenario` on Tryout, made by Gina, with Bob a player.
    async fn asking_world(&self, scenario: &str) -> (Value, String, String) {
        let gina = self.sign_in("gina", "gina@example.org").await;
        let body = json!({ "id": "w", "system": "tryout", "scenario": scenario, "seed": 0 });
        let (status, made) = self
            .send("POST", "/api/v1/worlds", Some(&gina), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{made}");
        // Gina made it, and a world run by the rules has no GM's token but
        // the server operator's
        let tokens = self.operator_tokens("w").await;
        let bob = self.sign_in("bob", "bob@example.org").await;
        let (status, joined) = self.invited(&bob, "w", &tokens, "player").await;
        assert_eq!(status, StatusCode::OK, "{joined}");
        (tokens, gina, bob)
    }

    /// A page of a draft's step's options.
    async fn options_of(&self, session: &str, draft: &Value, step: &str) -> Vec<Value> {
        let id = draft["id"].as_str().unwrap();
        let (status, page) = self
            .send(
                "GET",
                &format!("/api/v1/drafts/{id}/steps/{step}/options"),
                Some(session),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{page}");
        page["options"].as_array().unwrap().clone()
    }

    /// A Tryout hero with this ware, made by the game alone or for a world's
    /// seat, up to what the game asks, in the library or still a draft.
    async fn hero_with_ware(
        &self,
        session: &str,
        world: Option<&str>,
        ware: &str,
    ) -> (StatusCode, Value) {
        match self.drafted_hero(session, world, ware).await {
            Ok(draft) => self.finish_draft(session, &draft).await,
            Err(refused) => refused,
        }
    }

    /// As `hero_with_ware`, left as a draft, or what refused it.
    async fn drafted_hero(
        &self,
        session: &str,
        world: Option<&str>,
        ware: &str,
    ) -> Result<Value, (StatusCode, Value)> {
        let body = match world {
            Some(w) => json!({ "system": "tryout", "world": w }),
            None => json!({ "system": "tryout" }),
        };
        let (status, draft) = self
            .send("POST", "/api/v1/drafts", Some(session), Some(body))
            .await;
        assert_eq!(status, StatusCode::CREATED, "{draft}");
        let name = json!({ "text": { "text": "Moth" } });
        self.pick(session, &draft, "name", name).await;
        let id = draft["id"].as_str().unwrap();
        let path = format!("/api/v1/drafts/{id}");
        let (_, now) = self.send("GET", &path, Some(session), None).await;
        let body = json!({ "revision": now["revision"] });
        let (status, rolled) = self
            .send(
                "POST",
                &format!("{path}/steps/roll/roll"),
                Some(session),
                Some(body),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{rolled}");
        let values: Vec<String> = rolled["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "scores")
            .unwrap()["values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect();
        for (id, value) in ["MIGHT", "GRACE", "WITS"].iter().zip(&values) {
            self.rate(session, &draft, "scores", id, value).await;
        }
        let pick = json!({ "picked": { "chosen": [ware] } });
        let (status, said) = self.pick(session, &draft, "wares", pick).await;
        if !status.is_success() {
            return Err((status, said));
        }
        Ok(draft)
    }
}

/// A character made for a seat is worked out by its world's game: the
/// scenario's patch, its requirements and its preferences reach it, and not a
/// character made in the library (see Characters fitting a scenario in
/// docs/dsl/scenarios.md).
#[tokio::test]
async fn a_character_made_for_a_seat_has_what_its_scenario_asks() {
    let content = asking_content("manual");
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().join("content"),
    )
    .await;
    let (_, _, bob) = stack.asking_world("tryout_cellar").await;

    let seat = json!({ "system": "tryout", "world": "w" });
    let (status, made) = stack
        .send("POST", "/api/v1/drafts", Some(&bob), Some(seat))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    assert_eq!(made["state"]["world"], "w");
    let options = stack.options_of(&bob, &made, "wares").await;
    let ids: Vec<&str> = options.iter().map(|o| o["id"].as_str().unwrap()).collect();
    // What the scenario prefers is first, with its reason
    assert_eq!(ids, ["candle", "rope", "lamp"], "{options:?}");
    assert_eq!(
        options[0]["preferred"],
        "The cellar is dark: this scenario suits a candle."
    );
    // What it requires is refused, with its reason; its patch is seen
    assert_eq!(
        options[2]["unavailable"],
        "The cellar's warden lets in nothing dear."
    );
    assert_eq!(options[2]["short"], "Light for the dark, but dim here.");
    let pick = json!({ "picked": { "chosen": ["lamp"] } });
    let (status, said) = stack.pick(&bob, &made, "wares", pick).await;
    assert!(
        !status.is_success() && said.to_string().contains("nothing dear"),
        "{said}"
    );
    // The module is given the same rules, the world's, not the game's
    let rules_at = |query: &'static str| {
        let request = Request::builder()
            .uri(format!("/api/v1/systems/tryout/creation{query}"))
            .header(header::AUTHORIZATION, format!("Bearer {bob}"))
            .body(Body::empty())
            .unwrap();
        let router = stack.router.clone();
        async move {
            let response = router.oneshot(request).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK);
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            String::from_utf8(bytes.to_vec()).unwrap()
        }
    };
    assert!(rules_at("?world=w").await.contains("nothing dear"));
    assert!(!rules_at("").await.contains("nothing dear"));

    // In the library, no world, the game's own: nothing marked or refused
    let alone = stack.draft(&bob, "tryout").await;
    assert!(alone["state"].get("world").is_none());
    let options = stack.options_of(&bob, &alone, "wares").await;
    assert!(
        options
            .iter()
            .all(|o| o.get("preferred").is_none() && o.get("unavailable").is_none()),
        "{options:?}"
    );
    assert_eq!(options[0]["id"], "rope");
    assert_ne!(options[1]["short"], "Light for the dark, but dim here.");

    // A world is a member's: a stranger cannot make one for it, and not both
    // a world and house rules
    let eve = stack.sign_in("eve", "eve@example.org").await;
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/drafts",
            Some(&eve),
            Some(json!({ "system": "tryout", "world": "w" })),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    let both = json!({ "system": "tryout", "world": "w", "layers": ["x"] });
    let (status, said) = stack
        .send("POST", "/api/v1/drafts", Some(&bob), Some(both))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    // Finished, it is a library character, in no world
    let (status, done) = stack.hero_with_ware(&bob, Some("w"), "candle").await;
    assert_eq!(status, StatusCode::CREATED, "{done}");
    assert!(done["made_from"].get("world").is_none(), "{done}");
}

/// A library character offered to a world is held to its scenario's rules: a
/// human GM is told what does not fit, and may accept it all the same, which
/// the Timeline says; an automatic one refuses what a scenario requires, and
/// tells its player of what it prefers.
#[tokio::test]
async fn an_offer_which_does_not_fit_is_said_and_a_gm_may_accept_it() {
    let content = asking_content("manual");
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().join("content"),
    )
    .await;
    let (tokens, gina, bob) = stack.asking_world("tryout_cellar").await;
    // Made with the game alone, taking a lamp, which the cellar refuses
    let (status, lamp) = stack.hero_with_ware(&bob, None, "lamp").await;
    assert_eq!(status, StatusCode::CREATED, "{lamp}");
    let body = json!({ "library": lamp["id"] });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/newcomer",
            Some(&bob),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["offered"], true);
    assert_eq!(
        said["not_fit"][0],
        "Lamp (Wares): The cellar's warden lets in nothing dear."
    );
    let (_, offers) = stack
        .send("GET", "/api/v1/worlds/w/offers", Some(&gina), None)
        .await;
    assert_eq!(
        offers[0]["not_fit"][0], "Lamp (Wares): The cellar's warden lets in nothing dear.",
        "{offers}"
    );
    assert!(
        offers[0]["against"][0]
            .as_str()
            .unwrap()
            .contains("this scenario suits a candle")
    );
    // The GM may accept it all the same
    let gm = text(&tokens, "gm");
    let id = lamp["id"].as_str().unwrap();
    let (status, said) = stack
        .send(
            "POST",
            &format!("/api/v1/worlds/w/offers/{id}/accept"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, line) = stack
        .send(
            "GET",
            "/api/v1/worlds/w/timeline?limit=1000",
            Some(&gm),
            None,
        )
        .await;
    assert!(
        line.to_string().contains("takes this seat, against what this scenario asks: Lamp (Wares): The cellar's warden lets in nothing dear."),
        "{line}"
    );
}

#[tokio::test]
async fn an_automatic_gm_refuses_what_a_scenario_requires_and_tells_of_what_it_prefers() {
    let content = asking_content("auto");
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().join("content"),
    )
    .await;
    let (_, _, bob) = stack.asking_world("tryout_cellar").await;
    let (_, lamp) = stack.hero_with_ware(&bob, None, "lamp").await;
    let body = json!({ "library": lamp["id"] });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/newcomer",
            Some(&bob),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(said.to_string().contains("Moth does not fit this scenario: Lamp (Wares): The cellar's warden lets in nothing dear."), "{said}");
    // Refused, it is not left in the seat
    let (status, rope) = stack.hero_with_ware(&bob, None, "rope").await;
    assert_eq!(status, StatusCode::CREATED, "{rope}");
    let body = json!({ "library": rope["id"] });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/newcomer",
            Some(&bob),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["offered"], false);
    assert!(said.get("not_fit").is_none());
    assert!(
        said["against"][0]
            .as_str()
            .unwrap()
            .contains("Rope (Wares) is not what this scenario suits"),
        "{said}"
    );
}

/// A scenario's starting level is asked of the draft; a level added meets it.
#[tokio::test]
async fn a_scenarios_starting_level_is_asked_and_a_level_meets_it() {
    let content = asking_content("manual");
    let stack = stack_of(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        content.path().join("content"),
    )
    .await;
    let (_, _, bob) = stack.asking_world("tryout_veterans").await;
    let draft = stack.drafted_hero(&bob, Some("w"), "rope").await.unwrap();
    // Short of its level, it cannot finish, and says so, with what to do
    let (status, short) = stack.finish_draft(&bob, &draft).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{short}");
    assert!(short.to_string().contains("start at level 2"), "{short}");
    let id = draft["id"].as_str().unwrap();
    let path = format!("/api/v1/drafts/{id}");
    let (_, now) = stack.send("GET", &path, Some(&bob), None).await;
    assert_eq!(now["can_finish"], false);
    let problem = now["problems"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["level"] == true)
        .unwrap_or_else(|| panic!("{now}"));
    assert!(
        problem["text"].as_str().unwrap().contains("add 1 level"),
        "{problem}"
    );
    // Adding the level is not stopped by it
    let body = json!({ "revision": now["revision"] });
    let (status, level) = stack
        .send("POST", &format!("{path}/levels"), Some(&bob), Some(body))
        .await;
    assert_eq!(status, StatusCode::OK, "{level}");
    let pick = json!({ "picked": { "chosen": ["drill_yard"] } });
    let (status, said) = stack.pick(&bob, &level, "where", pick).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, done) = stack.finish_draft(&bob, &level).await;
    assert_eq!(status, StatusCode::CREATED, "{done}");
    assert_eq!(
        done["attributes"]["LEVEL"],
        json!({ "kind": "number", "value": "2" }),
        "{done}"
    );
    // Its level is told of a character offered which has not gained it
    let (status, low) = stack.hero_with_ware(&bob, None, "rope").await;
    assert_eq!(status, StatusCode::CREATED, "{low}");
    let body = json!({ "library": low["id"] });
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/worlds/w/seats/newcomer",
            Some(&bob),
            Some(body),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(
        said["not_fit"][0]
            .as_str()
            .unwrap()
            .contains("start at level 2"),
        "{said}"
    );
}
