//! A design's own characters, the guide and recipes.

use super::*;

impl Stack {
    /// Sable's choices, in a draft made already: her name, her attributes,
    /// her coin rolled, and a paring knife.
    async fn fill_sable(&self, session: &str, draft: &Value) {
        let name = json!({ "text": { "text": "Sable" } });
        let (status, said) = self.pick(session, draft, "name", name).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        for (id, value) in [
            ("BRAWN", "4"),
            ("FINESSE", "4"),
            ("GRIT", "3"),
            ("WITS", "3"),
            ("NERVE", "3"),
            ("CHARM", "3"),
        ] {
            self.rate(session, draft, "attributes", id, value).await;
        }
        let path = format!("/api/v1/drafts/{}", draft["id"].as_str().unwrap());
        let (_, now) = self.send("GET", &path, Some(session), None).await;
        let body = json!({ "revision": now["revision"] });
        let (status, said) = self
            .send(
                "POST",
                &format!("{path}/steps/coin/roll"),
                Some(session),
                Some(body),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let pick = json!({ "picked": { "chosen": ["paring_knife"] } });
        let (status, said) = self.pick(session, draft, "weapon", pick).await;
        assert_eq!(status, StatusCode::OK, "{said}");
    }
}

/// A design's character is made with the character maker, and put in the
/// design as its choices; changed by it again, only its choices change
/// (see For a design in docs/page/making-a-character.md).
#[tokio::test]
async fn a_designs_character_is_made_with_the_character_maker() {
    let (stack, gm) = designing().await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "dicey", "from": "dicey_start"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    // Its party is the scenario's two seats, written by hand
    let (status, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{party}");
    assert_eq!(party["loads"], true);
    assert_eq!(party["makes"], true);
    assert_eq!(party["party"][0]["entity"], "first_hero");
    assert_eq!(party["party"][0]["name"], "First in the yard");
    assert_eq!(party["party"][0]["made"], false);

    // A new one, made and put in
    let (status, draft) = stack
        .send("POST", &at("/drafts"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{draft}");
    // Not the library's: listed with its design
    let (_, listed) = stack.send("GET", "/api/v1/drafts", Some(&gm), None).await;
    assert_eq!(listed["drafts"][0]["design"], id, "{listed}");
    stack.fill_sable(&gm, &draft).await;
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(party["drafts"][0]["name"], "Sable", "{party}");
    // With how far it got: the furthest step reached, of all its steps
    assert_eq!(party["drafts"][0]["at"], "Name", "{party}");
    assert_eq!(party["drafts"][0]["step"], 1, "{party}");
    let reach = format!(
        "/api/v1/drafts/{}/steps/attributes/reach",
        draft["id"].as_str().unwrap()
    );
    let (status, reached) = stack.send("POST", &reach, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{reached}");
    let steps = reached["steps"].as_array().unwrap().len();
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(party["drafts"][0]["at"], "Attributes", "{party}");
    assert_eq!(party["drafts"][0]["step"], 2, "{party}");
    assert_eq!(party["drafts"][0]["steps"], steps, "{party}");
    let finish = format!("/api/v1/drafts/{}/finish", draft["id"].as_str().unwrap());
    let (status, put) = stack
        .send("POST", &finish, Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{put}");
    assert_eq!(put["entity"], "sable");
    assert_eq!(put["revision"], 2);
    assert_eq!(put["check"]["ok"], true, "{put}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let party_file = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(
        party_file.contains("entity \"sable\" {\n  location = yard\n"),
        "{party_file}"
    );
    assert!(
        party_file.contains("    step \"name\" { text = \"Sable\" }\n"),
        "{party_file}"
    );
    assert!(
        party_file.contains("    step \"weapon\" { chosen = [paring_knife] }\n"),
        "{party_file}"
    );
    assert!(
        party_file.contains("    # "),
        "the dice in a comment: {party_file}"
    );
    let scenario = design["files"]["scenario.charmrpg"].as_str().unwrap();
    assert!(
        scenario.contains("players            = [first_hero, second_hero, sable]"),
        "{scenario}"
    );
    // The draft has gone, and nothing went to the library
    let (_, listed) = stack.send("GET", "/api/v1/drafts", Some(&gm), None).await;
    assert_eq!(listed["drafts"], json!([]), "{listed}");
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(party["party"][2]["name"], "Sable", "{party}");
    assert_eq!(party["party"][2]["made"], true);

    // Changed again: only its choices change in the text
    let (status, again) = stack
        .send(
            "POST",
            &at("/drafts"),
            Some(&gm),
            Some(json!({"entity": "sable"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{again}");
    assert_eq!(again["character"], "Sable", "{again}");
    let name = json!({ "text": { "text": "Sable Rook" } });
    let (status, said) = stack.pick(&gm, &again, "name", name).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let finish = format!("/api/v1/drafts/{}/finish", again["id"].as_str().unwrap());
    let (status, put) = stack
        .send("POST", &finish, Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{put}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let after = design["files"]["party.charmrpg"].as_str().unwrap();
    assert_eq!(
        after,
        party_file.replace("{ text = \"Sable\" }", "{ text = \"Sable Rook\" }"),
    );

    // One written by hand is changed in the text
    let (status, said) = stack
        .send(
            "POST",
            &at("/drafts"),
            Some(&gm),
            Some(json!({"entity": "first_hero"})),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("written by hand"),
        "{said}"
    );

    // Played, she takes her seat as made
    let (status, world) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{world}");
}

/// What the GM gives a design's character beside its choices (see Given by the
/// GM, in For a design in docs/page/making-a-character.md): a value which wins over what the choices
/// give, and an item it holds, each written in the text, listed with the party,
/// and taken out again; and what is refused.
#[tokio::test]
async fn a_designs_character_is_given_a_value_and_an_item_beside_its_choices() {
    let (stack, gm) = designing().await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "dicey", "from": "dicey_start"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let (_, draft) = stack
        .send("POST", &at("/drafts"), Some(&gm), Some(json!({})))
        .await;
    stack.fill_sable(&gm, &draft).await;
    let finish = format!("/api/v1/drafts/{}/finish", draft["id"].as_str().unwrap());
    let (status, put) = stack
        .send("POST", &finish, Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{put}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let before = design["files"]["party.charmrpg"]
        .as_str()
        .unwrap()
        .to_string();

    // Nothing given yet; what may be is the hero's
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let sable = &party["party"][2];
    assert_eq!(sable["entity"], "sable", "{party}");
    assert_eq!(
        sable["given"],
        json!({"entity_type": "hero", "values": [], "items": [], "abilities": []}),
        "{party}"
    );
    // One written by hand has nothing to give
    assert_eq!(party["party"][0]["given"], Value::Null, "{party}");
    let gives = &party["gives"]["hero"];
    let brawn = gives["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "BRAWN")
        .unwrap();
    assert_eq!(brawn["label"], "Brawn", "{gives}");
    assert_eq!(brawn["kind"], "number", "{gives}");
    assert!(
        gives["holders"]
            .as_array()
            .unwrap()
            .contains(&json!({"holder": "trinket", "label": "Trinket"})),
        "{gives}"
    );
    let penny = gives["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["definition"] == "bent_penny")
        .unwrap();
    assert_eq!(penny["holders"], json!(["trinket"]), "{gives}");

    // A value, written beside the choices, wins
    let brawn_at = at("/characters/sable/values/BRAWN");
    let (status, saved) = stack
        .send("PUT", &brawn_at, Some(&gm), Some(json!({"value": "5"})))
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let party_file = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(party_file.contains("  BRAWN    = 5\n"), "{party_file}");
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(
        party["party"][2]["given"]["values"],
        json!([{"attribute": "BRAWN", "label": "Brawn", "value": "5", "chosen": "4"}]),
        "{party}"
    );
    // Not a number, and one which is not the hero's
    let (status, said) = stack
        .send("PUT", &brawn_at, Some(&gm), Some(json!({"value": "lots"})))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert_eq!(said["error"], "Brawn is a number, e.g. 3", "{said}");
    let (status, said) = stack
        .send(
            "PUT",
            &at("/characters/sable/values/LUCK"),
            Some(&gm),
            Some(json!({"value": "1"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    // One written by hand is changed in the text
    let (status, said) = stack
        .send(
            "PUT",
            &at("/characters/first_hero/values/BRAWN"),
            Some(&gm),
            Some(json!({"value": "2"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("written by hand"),
        "{said}"
    );

    // An item, written after her, held by her
    let items = at("/characters/sable/items");
    let (status, given) = stack
        .send(
            "POST",
            &items,
            Some(&gm),
            Some(json!({"definition": "bent_penny", "holder": "trinket"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{given}");
    assert_eq!(given["key"], "sable_bent_penny", "{given}");
    assert_eq!(given["check"]["ok"], true, "{given}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let party_file = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(
        party_file.contains("\n\nentity \"sable_bent_penny\" {\n  definition = bent_penny\n  location   = sable\n  holder     = \"trinket\"\n}\n"),
        "{party_file}"
    );
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(
        party["party"][2]["given"]["items"],
        json!([{
            "key": "sable_bent_penny",
            "name": "Bent penny",
            "definition": "bent_penny",
            "holder": "trinket",
            "where": "Trinket",
        }]),
        "{party}"
    );
    // Not where it can be held
    let (status, said) = stack
        .send(
            "POST",
            &items,
            Some(&gm),
            Some(json!({"definition": "bent_penny", "holder": "weapon"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert_eq!(
        said["error"], "Weapon holds weapon, and Bent penny is not one",
        "{said}"
    );

    // Played, she has both
    let (status, world) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{world}");
    let world = format!("/api/v1/worlds/{}/entities", world["id"].as_str().unwrap());
    let (status, seated) = stack
        .send("GET", &format!("{world}/sable"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{seated}");
    assert_eq!(
        seated["attributes"]["BRAWN"],
        json!({"kind": "number", "value": "5"}),
        "{seated}"
    );
    let (status, penny) = stack
        .send("GET", &format!("{world}/sable_bent_penny"), Some(&gm), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{penny}");
    assert_eq!(
        penny["location"],
        json!({"holder": "trinket", "parent": seated["id"]}),
        "{penny}"
    );

    // Both taken out again, and the file is as it was
    let (status, saved) = stack
        .send(
            "DELETE",
            &at("/characters/sable/items/sable_bent_penny"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, saved) = stack.send("DELETE", &brawn_at, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(
        party["party"][2]["given"],
        json!({"entity_type": "hero", "values": [], "items": [], "abilities": []}),
        "{party}"
    );
    assert_eq!(design["files"]["party.charmrpg"], before.as_str());
    // Taken back twice
    let (status, said) = stack.send("DELETE", &brawn_at, Some(&gm), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
}

/// An item is given with the values its type lets a GM set, as the printed
/// Tamsin's cloak is attuned (see Given by the GM, in For a design in docs/page/making-a-character.md):
/// offered by the item's type, written in its block, listed with it, and
/// refused where the type has no such value or it is not one.
#[tokio::test]
async fn an_item_is_given_with_its_values() {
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
    let (_, draft) = stack
        .send("POST", &at("/drafts"), Some(&gm), Some(json!({})))
        .await;
    stack.fill_sable(&gm, &draft).await;
    let finish = format!("/api/v1/drafts/{}/finish", draft["id"].as_str().unwrap());
    let (status, put) = stack
        .send("POST", &finish, Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{put}");

    // What may be set is offered by the item's type, labelled as the game does
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let gives = &party["gives"]["hero"];
    let penny = gives["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["definition"] == "bent_penny")
        .unwrap();
    assert_eq!(penny["entity_type"], "trinket", "{gives}");
    let lucky = gives["item_values"]["trinket"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["name"] == "LUCKY")
        .unwrap();
    assert_eq!(lucky["label"], "Lucky", "{gives}");
    assert_eq!(lucky["kind"], "bool", "{gives}");

    let items = at("/characters/sable/items");
    // Not a value of a trinket, and not a yes or no
    for values in [
        json!({"BRAWN": "3"}),
        json!({"LUCKY": "maybe"}),
        json!({"WEIGHT": "heavy"}),
    ] {
        let (status, said) = stack
            .send(
                "POST",
                &items,
                Some(&gm),
                Some(json!({"definition": "bent_penny", "holder": "trinket", "values": values})),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{values}: {said}");
    }
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert!(
        !design["files"]["party.charmrpg"]
            .as_str()
            .unwrap()
            .contains("bent_penny"),
        "nothing was written by a refusal"
    );

    // Given lucky, and heavier, written in its block in the game's order
    let (status, given) = stack
        .send(
            "POST",
            &items,
            Some(&gm),
            Some(json!({
                "definition": "bent_penny",
                "holder": "trinket",
                "values": {"LUCKY": "true", "WEIGHT": "2"},
            })),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{given}");
    assert_eq!(given["check"]["ok"], true, "{given}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let party_file = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(
        party_file.contains("entity \"sable_bent_penny\" {\n  definition = bent_penny\n  location   = sable\n  holder     = \"trinket\"\n  WEIGHT     = 2\n  LUCKY      = true\n}"),
        "{party_file}"
    );
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(
        party["party"][2]["given"]["items"][0]["values"],
        json!([
            {"label": "Weight", "value": "2"},
            {"label": "Lucky", "value": "true"}
        ]),
        "{party}"
    );
    // Played, it is lucky
    let (status, world) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{world}");
    let (_, penny) = stack
        .send(
            "GET",
            &format!(
                "/api/v1/worlds/{}/entities/sable_bent_penny",
                world["id"].as_str().unwrap()
            ),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(
        penny["attributes"]["LUCKY"],
        json!({"kind": "bool", "value": true}),
        "{penny}"
    );
}

/// A character is taught an ability its game lets it have (see Given by the
/// GM, in For a design in docs/page/making-a-character.md): offered from the game's own abilities, by
/// whose holder the character is, written beside its choices as `abilities`,
/// listed, played with, and taken away; and what is refused.
#[tokio::test]
async fn a_designs_character_is_taught_an_ability_beside_its_choices() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (_, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "duel", "from": "duel_night"})),
        )
        .await;
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let (_, draft) = stack
        .send("POST", &at("/drafts"), Some(&gm), Some(json!({})))
        .await;
    let name = json!({ "text": { "text": "Vale" } });
    let (status, said) = stack.pick(&gm, &draft, "name", name).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let trick = json!({ "picked": { "chosen": ["riposte"] } });
    let (status, said) = stack.pick(&gm, &draft, "trick", trick).await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let finish = format!("/api/v1/drafts/{}/finish", draft["id"].as_str().unwrap());
    let (status, put) = stack
        .send("POST", &finish, Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{put}");
    let key = put["entity"].as_str().unwrap().to_string();
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let before = design["files"]["party.charmrpg"]
        .as_str()
        .unwrap()
        .to_string();

    // What a fighter may be taught: the game's tricks, under what it calls them
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let taught = party["party"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["entity"] == key.as_str())
        .unwrap();
    assert_eq!(taught["given"]["abilities"], json!([]), "{party}");
    let gives = &party["gives"][taught["given"]["entity_type"].as_str().unwrap()];
    let feint = gives["abilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["definition"] == "feint")
        .unwrap();
    assert_eq!(feint["name"], "Feint", "{gives}");
    assert_eq!(feint["kind"], "Tricks", "{gives}");
    assert!(
        gives["abilities"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["definition"] != "blade_school"),
        "a school is no ability: {gives}"
    );

    let abilities = at(&format!("/characters/{key}/abilities"));
    // Not an ability, not one of this game, and one it cannot have
    for definition in ["blade_school", "no_such_thing"] {
        let (status, said) = stack
            .send(
                "POST",
                &abilities,
                Some(&gm),
                Some(json!({"definition": definition})),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{definition}: {said}");
    }

    // Taught, in the text beside the choices
    let (status, saved) = stack
        .send(
            "POST",
            &abilities,
            Some(&gm),
            Some(json!({"definition": "feint"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(text.contains("abilities = [feint]"), "{text}");
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let taught = party["party"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["entity"] == key.as_str())
        .unwrap();
    assert_eq!(
        taught["given"]["abilities"],
        json!([{"definition": "feint", "name": "Feint"}]),
        "{party}"
    );
    // Not twice
    let (status, said) = stack
        .send(
            "POST",
            &abilities,
            Some(&gm),
            Some(json!({"definition": "feint"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    // Played, it knows both: Feint is offered as well as Riposte
    let (status, world) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{world}");
    let (_, actions) = stack
        .send(
            "GET",
            &format!("/api/v1/worlds/{}/actions", world["id"].as_str().unwrap()),
            Some(&gm),
            None,
        )
        .await;
    assert!(
        actions["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["action"] == "feint"),
        "{actions}"
    );

    // Taken away, and the file is as it was; twice is refused
    let gone = at(&format!("/characters/{key}/abilities/feint"));
    let (status, saved) = stack.send("DELETE", &gone, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert_eq!(design["files"]["party.charmrpg"], before.as_str());
    let (status, said) = stack.send("DELETE", &gone, Some(&gm), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    // A kind with some only ready is offered as so, and one may be taught
    // known and not ready, written in `abilities_learnt`
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let gives = &party["gives"][party["party"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["entity"] == key.as_str())
        .unwrap()["given"]["entity_type"]
        .as_str()
        .unwrap()];
    let stance = |name: &str| {
        gives["abilities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["definition"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(stance("high_guard")["readied"], true, "{gives}");
    assert!(stance("feint").get("readied").is_none(), "{gives}");
    // A trick is always ready, so it cannot be known and not ready
    let (status, said) = stack
        .send(
            "POST",
            &abilities,
            Some(&gm),
            Some(json!({"definition": "feint", "learnt": true})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("always ready"),
        "{said}"
    );
    let (status, saved) = stack
        .send(
            "POST",
            &abilities,
            Some(&gm),
            Some(json!({"definition": "high_guard", "learnt": true})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(text.contains("abilities_learnt = [high_guard]"), "{text}");
    assert!(!text.contains("abilities = ["), "{text}");
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let member = party["party"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["entity"] == key.as_str())
        .unwrap();
    assert_eq!(
        member["given"]["abilities"],
        json!([{"definition": "high_guard", "name": "High guard", "learnt": true}]),
        "{party}"
    );
    // In one list or the other, not twice, ready or learnt
    for body in [
        json!({"definition": "high_guard"}),
        json!({"definition": "high_guard", "learnt": true}),
    ] {
        let (status, said) = stack.send("POST", &abilities, Some(&gm), Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    }
    // Taken away from the list it is in, and the file is as it was
    let gone = at(&format!("/characters/{key}/abilities/high_guard"));
    let (status, saved) = stack.send("DELETE", &gone, Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert_eq!(design["files"]["party.charmrpg"], before.as_str());
}

/// An open seat asks for a level where the game's character maker says which
/// attribute is one, in the range the type gives it, and writes it in the
/// seat's block; a game which says none refuses one (see An open seat in For a
/// design in docs/page/making-a-character.md).
#[tokio::test]
async fn an_open_seat_is_asked_for_its_level_where_the_game_declares_one() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "duel", "from": "duel_night"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    // The page is told the attribute, its label, and the range it may be
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(
        party["level"],
        json!({"attribute": "LEVEL", "label": "Level", "default": 1, "min": 0, "max": 20}),
        "{party}"
    );

    // Outside the range is refused, in the game's terms
    for level in [-1, 21] {
        let (status, said) = stack
            .send(
                "POST",
                &at("/seats"),
                Some(&gm),
                Some(json!({"name": "Novice", "level": level})),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
        assert!(
            said["error"]
                .as_str()
                .unwrap()
                .contains("Level is from 0 to 20"),
            "{said}"
        );
    }
    let (status, said) = stack
        .send(
            "POST",
            &at("/seats"),
            Some(&gm),
            Some(json!({"name": "Novice", "level": 0})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{said}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["party.charmrpg"].as_str().unwrap();
    assert!(
        text.contains("name = \"Novice\"") && text.contains("LEVEL = 0\n}"),
        "{text}"
    );

    // Left out, the seat has the type's own value, as before
    let (status, said) = stack
        .send(
            "POST",
            &at("/seats"),
            Some(&gm),
            Some(json!({"name": "Plain"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{said}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["party.charmrpg"].as_str().unwrap();
    let plain = &text[text.find("entity \"plain\"").unwrap()..];
    assert!(!plain.contains("LEVEL"), "{plain}");
}

/// A game whose character maker says no level has none to ask for.
#[tokio::test]
async fn an_open_seat_of_a_game_which_declares_no_level_asks_for_none() {
    let (stack, gm) = designing().await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Yard", "system": "dicey", "from": "dicey_start"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap();
    let (_, party) = stack
        .send(
            "GET",
            &format!("/api/v1/designs/{id}/characters"),
            Some(&gm),
            None,
        )
        .await;
    assert!(party.get("level").is_none(), "{party}");
    let (status, said) = stack
        .send(
            "POST",
            &format!("/api/v1/designs/{id}/seats"),
            Some(&gm),
            Some(json!({"name": "Novice", "level": 3})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, said) = stack
        .send(
            "POST",
            &format!("/api/v1/designs/{id}/seats"),
            Some(&gm),
            Some(json!({"name": "Novice"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{said}");
}

/// Where the party starts (see Where the party starts in For a design in
/// docs/page/making-a-character.md): each character's place and cell as the design has them, the
/// design's maps to choose from, and a character moved to a cell of one,
/// written as its `location` and `at`; and what is refused.
#[tokio::test]
async fn where_a_character_of_the_party_starts_is_chosen_on_a_map() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "The Pit", "system": "duel", "from": "duel_traps"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    let red = &party["party"][0];
    assert_eq!(red["entity"], "red", "{party}");
    assert_eq!(
        red["starts"],
        json!({"place": "pit", "x": "1", "y": "1"}),
        "{party}"
    );
    // Blue starts where the scenario does not say: nowhere it is written
    assert_eq!(party["party"][1].get("starts"), None, "{party}");
    let places: Vec<&str> = party["places"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["key"].as_str().unwrap())
        .collect();
    assert_eq!(places, ["pit", "cellar"], "{party}");
    assert_eq!(party["places"][1]["name"], "The Cellar", "{party}");
    assert_eq!(party["places"][1]["map"]["grid"]["columns"], 6, "{party}");

    let start = at("/characters/red/start");
    // Not a map, not a cell of it, not a number, and not one of the party
    for (path, body, wanted) in [
        (
            &start,
            json!({"place": "ogre", "x": "1", "y": "1"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            &start,
            json!({"place": "cellar", "x": "6", "y": "1"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            &start,
            json!({"place": "cellar", "x": "two", "y": "1"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            &at("/characters/ogre/start"),
            json!({"place": "cellar", "x": "1", "y": "1"}),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let (status, said) = stack.send("PUT", path, Some(&gm), Some(body.clone())).await;
        assert_eq!(status, wanted, "{body}: {said}");
    }
    let (status, saved) = stack
        .send(
            "PUT",
            &start,
            Some(&gm),
            Some(json!({"place": "cellar", "x": "3", "y": "4"})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, design) = stack.send("GET", &at(""), Some(&gm), None).await;
    let text = design["files"]["scenario.charmrpg"].as_str().unwrap();
    assert!(
        text.contains("entity \"red\" {\n  type     = fighter\n  name     = \"Red\"\n  location = cellar\n  at       = point(3, 4)\n}"),
        "{text}"
    );
    let (_, party) = stack.send("GET", &at("/characters"), Some(&gm), None).await;
    assert_eq!(
        party["party"][0]["starts"],
        json!({"place": "cellar", "x": "3", "y": "4"}),
        "{party}"
    );
}

/// The guide and the recipes (see The guide and recipes in docs/API.md): where a design is,
/// from its files; what the game's recipes ask, with what they choose from
/// worked out in the design; and the blocks a recipe makes with answers,
/// which write into the design and load with it.
#[tokio::test]
async fn a_design_just_made_has_its_forms_before_its_party() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Blank", "system": "duel"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    // It has no one to play it, which the check says, in words
    let (_, check) = stack.send("POST", &at("/check"), Some(&gm), None).await;
    assert_eq!(check["ok"], false, "{check}");
    assert!(
        check["errors"][0]["message"]
            .as_str()
            .unwrap()
            .contains("has no characters to play yet"),
        "{check}"
    );
    // Its forms work it out all the same, with its party still to come
    let (status, recipes) = stack.send("GET", &at("/recipes"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{recipes}");
    assert_eq!(recipes["loads"], true, "{recipes}");
    let (status, encounters) = stack.send("GET", &at("/encounters"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{encounters}");
    assert_eq!(encounters["characters"], json!([]), "{encounters}");
    let (status, endings) = stack.send("GET", &at("/endings"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{endings}");
    assert!(
        !endings["offers"].as_array().unwrap().is_empty(),
        "{endings}"
    );
    // The guide still has it to test, and to seat
    let (_, guide) = stack.send("GET", &at("/guide"), Some(&gm), None).await;
    let steps = guide["steps"].as_array().unwrap();
    let step = |id: &str| steps.iter().find(|s| s["id"] == id).unwrap().clone();
    assert_eq!(step("table")["done"], false, "{guide}");
    assert_eq!(step("test")["done"], false, "{guide}");
    // And it is not played until it has a party
    let (status, played) = stack
        .send("POST", &at("/play"), Some(&gm), Some(json!({})))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{played}");
}

#[tokio::test]
async fn a_gm_is_guided_and_makes_a_trap_and_someone_with_recipes() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Traps", "system": "duel", "from": "duel_traps"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap().to_string();
    let at = |rest: &str| format!("/api/v1/designs/{id}{rest}");

    // Where it is: the table, the cast, the places, the challenges and the
    // fights are there; what is going on and how it ends are not
    let (status, guide) = stack.send("GET", &at("/guide"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{guide}");
    assert_eq!(guide["loads"], true);
    assert_eq!(guide["next"], "situation");
    assert_eq!(guide["place_types"], json!(["place"]));
    // Duel's creatures have senses, so a place may hide what they cannot see
    assert_eq!(guide["sees"], true);
    // and its maps measure in feet, which the form for a place says
    assert_eq!(guide["units"], "feet");
    let steps = guide["steps"].as_array().unwrap();
    let done: Vec<(&str, bool)> = steps
        .iter()
        .map(|s| (s["id"].as_str().unwrap(), s["done"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        done,
        [
            ("table", true),
            ("situation", false),
            ("places", true),
            ("cast", true),
            ("challenges", true),
            ("fights", true),
            ("ending", false),
            ("test", true),
        ]
    );
    assert_eq!(steps[0]["number"], 1);
    assert_eq!(steps[0]["title"], "The table");
    assert_eq!(steps[0]["items"][0]["key"], "red");
    assert_eq!(steps[0]["items"][0]["name"], "Red");
    assert_eq!(steps[0]["items"][0]["path"], "scenario.charmrpg");
    assert!(
        steps[1]["why"]
            .as_str()
            .unwrap()
            .contains("what is going on")
    );
    assert_eq!(steps[2]["items"][0]["key"], "pit");
    assert_eq!(steps[4]["items"][0]["key"], "tripwire");

    // The files change in the text, and the guide follows
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let described = scenario.replacen(
        "  name               = \"Traps\"\n",
        "  name               = \"Traps\"\n  description        = \"A duel in a pit.\"\n",
        1,
    );
    assert_ne!(described, scenario);
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": described, "revision": made["revision"]})),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");
    let (_, guide) = stack.send("GET", &at("/guide"), Some(&gm), None).await;
    assert_eq!(guide["next"], "ending", "{guide}");

    // The game's recipes, with what they choose from worked out here
    let (status, read) = stack.send("GET", &at("/recipes"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["loads"], true);
    let recipes = read["recipes"].as_array().unwrap();
    let names: Vec<(&str, &str)> = recipes
        .iter()
        .map(|r| (r["name"].as_str().unwrap(), r["step"].as_str().unwrap()))
        .collect();
    assert_eq!(
        names,
        [
            ("trap", "challenges"),
            ("way_on", "challenges"),
            ("someone", "cast"),
            ("gate", "challenges"),
        ]
    );
    let trap = &recipes[0];
    assert_eq!(trap["label"], "A trap");
    assert_eq!(trap["makes"], json!(["trigger"]));
    let asks: Vec<(&str, &str)> = trap["asks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["name"].as_str().unwrap(), a["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        asks,
        [("name", "text"), ("where", "area"), ("harm", "number")]
    );
    assert_eq!(trap["asks"][1]["visible"], false);
    assert_eq!(trap["asks"][2]["default"], 1);
    assert_eq!(trap["asks"][2]["options"], json!([1, 2, 3]));
    // A place is one of the scenario's, a definition one of a type
    let to = &recipes[1]["asks"][2];
    assert_eq!(to["kind"], "place");
    assert_eq!(to["options"], json!(["pit", "cellar"]), "{to}");
    assert_eq!(to["labels"], json!(["Trap Pit", "The Cellar"]));
    let who = &recipes[2]["asks"][1];
    assert_eq!(who["kind"], "definition");
    assert_eq!(who["entity_type"], "monster");
    assert_eq!(who["options"], json!(["goblin", "troll"]), "{who}");
    assert_eq!(who["labels"], json!(["Goblin", "Troll"]));

    // A trap made: a region and its trigger, inside the pit's block
    let answers = json!({"answers": {
        "name": "Spiked pit",
        "where": {"map": "pit", "cells": [{"x": "6", "y": "3"}, {"x": "6", "y": "4"}]},
        "harm": 2,
    }});
    let (status, made_trap) = stack
        .send("POST", &at("/recipes/trap/made"), Some(&gm), Some(answers))
        .await;
    assert_eq!(status, StatusCode::OK, "{made_trap}");
    assert_eq!(made_trap["recipe"], "trap");
    let blocks = made_trap["blocks"].as_array().unwrap();
    let kinds: Vec<(&str, &str)> = blocks
        .iter()
        .map(|b| (b["kind"].as_str().unwrap(), b["key"].as_str().unwrap()))
        .collect();
    assert_eq!(kinds, [("region", "spiked_pit"), ("trigger", "spiked_pit")]);
    assert_eq!(blocks[0]["in"], "pit");
    assert_eq!(blocks[0]["file"], "scenario.charmrpg");
    assert!(
        blocks[0]["text"]
            .as_str()
            .unwrap()
            .contains("cells   = [point(6, 3), point(6, 4)]\n  visible = false"),
        "{}",
        blocks[0]["text"]
    );
    assert!(blocks[1]["text"].as_str().unwrap().contains("harm = 2"));
    // One edit, in place of the pit's block, which is the first map
    let edits = made_trap["edits"].as_array().unwrap();
    assert_eq!(edits.len(), 1, "{made_trap}");
    assert_eq!(edits[0]["file"], "scenario.charmrpg");
    assert_eq!(edits[0]["edit"]["edit"], "set_block");
    let text = edits[0]["edit"]["text"].as_str().unwrap();
    assert!(text.starts_with("map \"pit\" {"), "{text}");
    assert!(text.contains("trigger \"tripwire\"") && text.contains("trigger \"spiked_pit\""));
    // Nothing is written until the page writes it
    let (_, kept) = stack.send("GET", &at(""), Some(&gm), None).await;
    assert!(
        !kept["files"]["scenario.charmrpg"]
            .as_str()
            .unwrap()
            .contains("spiked_pit")
    );
    // The file as it would be is what the page saves
    let (_, saved) = stack
        .send(
            "PUT",
            &at("/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({
                "text": made_trap["files"]["scenario.charmrpg"],
                "revision": saved["revision"],
            })),
        )
        .await;
    assert_eq!(saved["check"]["ok"], true, "{saved}");

    // Someone to meet: an entity at the top, and a trigger in the pit
    let answers = json!({
        "answers": {
            "name": "Old Grub",
            "who": "goblin",
            "at": {"map": "pit", "x": 8, "y": 2},
            "know": "He sells maps.",
        },
        "file": "scenario.charmrpg",
    });
    let (status, someone) = stack
        .send(
            "POST",
            &at("/recipes/someone/made"),
            Some(&gm),
            Some(answers),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{someone}");
    let blocks = someone["blocks"].as_array().unwrap();
    assert_eq!(blocks[0]["kind"], "entity");
    assert_eq!(blocks[0]["key"], "old_grub");
    assert_eq!(blocks[0]["in"], Value::Null);
    assert_eq!(blocks[0]["file"], "scenario.charmrpg");
    assert!(
        blocks[0]["text"]
            .as_str()
            .unwrap()
            .contains("location   = entity.pit")
    );
    let edits = someone["edits"].as_array().unwrap();
    assert_eq!(edits.len(), 2, "{someone}");
    assert_eq!(
        edits[0]["edit"]["at"].as_array().unwrap().len(),
        1,
        "the pit, in place"
    );
    assert_eq!(
        edits[1]["edit"]["at"],
        json!([]),
        "the entity, after the others"
    );

    // A wrong answer says which
    let wrong = |answers: Value| {
        let stack = &stack;
        let gm = &gm;
        let url = at("/recipes/trap/made");
        async move {
            stack
                .send("POST", &url, Some(gm), Some(json!({"answers": answers})))
                .await
        }
    };
    let area = json!({"map": "pit", "cells": [{"x": "2", "y": "2"}]});
    let (status, bad) = wrong(json!({"name": "x", "where": area, "harm": 9})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    assert_eq!(bad["ask"], "harm");
    assert!(
        bad["error"]
            .as_str()
            .unwrap()
            .contains("must be one of 1, 2, 3"),
        "{bad}"
    );
    let (status, bad) = wrong(json!({"name": "x", "where": area, "harm": "lots"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    assert_eq!(bad["ask"], "harm");
    let (status, bad) = wrong(json!({"name": "x"})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    assert_eq!(bad["ask"], "where");
    assert!(
        bad["error"].as_str().unwrap().contains("needs an answer"),
        "{bad}"
    );
    let (status, bad) =
        wrong(json!({"name": "x", "where": {"map": "nowhere", "cells": [{"x": "1", "y": "1"}]}}))
            .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    assert_eq!(bad["ask"], "where");
    let (status, bad) = wrong(json!({"name": "x", "where": area, "speed": 3})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");
    assert_eq!(bad["ask"], "speed");
    // Cells off the map load no better than they would typed: nothing is offered
    let (status, bad) =
        wrong(json!({"name": "x", "where": {"map": "pit", "cells": [{"x": "99", "y": "99"}]}}))
            .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    // A recipe there is not, and a file which is not the design's
    let (status, _) = stack
        .send(
            "POST",
            &at("/recipes/nothing/made"),
            Some(&gm),
            Some(json!({"answers": {}})),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, bad) = stack
        .send(
            "POST",
            &at("/recipes/someone/made"),
            Some(&gm),
            Some(json!({
                "answers": {
                    "name": "Old Grub", "who": "goblin",
                    "at": {"map": "pit", "x": 8, "y": 2}, "know": "x",
                },
                "file": "other.charmrpg",
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}");

    // A design with errors is guided, and has its game's recipes, but
    // makes nothing
    let (_, broken) = stack
        .send(
            "PUT",
            &at("/files/more.charmrpg"),
            Some(&gm),
            Some(json!({"text": "ending \"x\" {\n}\n", "revision": saved["revision"]})),
        )
        .await;
    assert_eq!(broken["check"]["ok"], false, "{broken}");
    let (status, guide) = stack.send("GET", &at("/guide"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{guide}");
    assert_eq!(guide["loads"], false);
    assert_eq!(guide["steps"][7]["done"], false);
    assert!(
        guide["steps"][7]["why"]
            .as_str()
            .unwrap()
            .contains("The check found")
    );
    let (status, read) = stack.send("GET", &at("/recipes"), Some(&gm), None).await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["loads"], false);
    assert_eq!(read["recipes"].as_array().unwrap().len(), 4);
    assert_eq!(read["recipes"][1]["asks"][2]["options"], json!([]));
    let (status, _) = stack
        .send(
            "POST",
            &at("/recipes/trap/made"),
            Some(&gm),
            Some(json!({"answers": {}})),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    // Nobody else's
    let other = stack.sign_in("other", "other@example.org").await;
    for url in ["/guide", "/recipes"] {
        let (status, _) = stack.send("GET", &at(url), Some(&other), None).await;
        assert!(status == StatusCode::NOT_FOUND || status == StatusCode::FORBIDDEN);
    }
}

/// A design's check gives what `charming-rpg check` warns of, all of it, as
/// warnings which leave it able to be played (see Designs in docs/API.md).
#[tokio::test]
async fn a_design_check_gives_every_warning_charming_check_does() {
    let stack = stack_naming(
        Arc::new(MemoryUsers::new()),
        &[],
        &[],
        web_content(),
        &["gm@example.org"],
    )
    .await;
    let gm = stack.sign_in("gm", "gm@example.org").await;
    let (status, made) = stack
        .send(
            "POST",
            "/api/v1/designs",
            Some(&gm),
            Some(json!({"name": "Gate", "system": "duel", "from": "duel_dark_square"})),
        )
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let id = made["id"].as_str().unwrap();
    let (_, check) = stack
        .send(
            "POST",
            &format!("/api/v1/designs/{id}/check"),
            Some(&gm),
            None,
        )
        .await;
    assert_eq!(check["ok"], true, "{check}");
    assert!(
        check["warnings"].as_array().is_none_or(Vec::is_empty),
        "{check}"
    );

    // A wall which runs under the gate: it blocks even when the gate is open
    let scenario = made["files"]["scenario.charmrpg"].as_str().unwrap();
    let walled = scenario.replace(
        "points = [point(6, 0), point(6, 3)]",
        "points = [point(6, 0), point(6, 8)]",
    );
    assert_ne!(walled, scenario);
    let (status, saved) = stack
        .send(
            "PUT",
            &format!("/api/v1/designs/{id}/files/scenario.charmrpg"),
            Some(&gm),
            Some(json!({"text": walled, "revision": 1})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    for check in [
        &saved["check"],
        &stack
            .send(
                "POST",
                &format!("/api/v1/designs/{id}/check"),
                Some(&gm),
                None,
            )
            .await
            .1,
    ] {
        assert_eq!(check["ok"], true, "{check}");
        let warnings = check["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{check}");
        let message = warnings[0]["message"].as_str().unwrap();
        assert!(
            message.contains(
                "`entity.gate`'s barrier lies on a wall of `map.cellar` from (6, 3) to (6, 5)"
            ),
            "{check}"
        );
        assert_eq!(warnings[0]["file"], "scenario.charmrpg", "{check}");
    }
}
