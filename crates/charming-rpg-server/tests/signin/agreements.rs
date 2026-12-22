//! The first sign-in page, and a table's agreements and keys.

use super::*;

/// Safety and privacy, the first sign-in page (see The first sign-in page
/// in MVP62.md): read by everyone signed in, each read recorded by version,
/// and an operator's change showing it again, with what changed marked.
#[tokio::test]
async fn the_first_sign_in_page_is_read_recorded_and_read_again_when_it_changes() {
    let (stack, _) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let ann = stack.sign_in("ann", "ann@example.org").await;
    let (status, _) = stack.send("GET", "/api/v1/welcome", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, page) = stack.send("GET", "/api/v1/welcome", Some(&ann), None).await;
    assert_eq!(status, StatusCode::OK, "{page}");
    assert_eq!(page["current"], false);
    assert_eq!(page.get("read"), None);
    let titles: Vec<&str> = page["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles[0], "Before you play");
    assert!(titles.contains(&"What your GM sees"), "{titles:?}");
    assert!(
        page["sections"][1]["text"]
            .as_str()
            .unwrap()
            .contains("X-card")
    );
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(listed(&list, "ann")["welcome"], "never");

    // A version which is not the page's now is refused, as it changed
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/welcome/read",
            Some(&ann),
            Some(json!({ "version": "old" })),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    let version = page["version"].clone();
    let (status, read) = stack
        .send(
            "POST",
            "/api/v1/welcome/read",
            Some(&ann),
            Some(json!({ "version": version })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["current"], true);
    assert_eq!(read["read"]["at"], NOW_SECONDS * 1000);
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(listed(&list, "ann")["welcome"], "current");

    // Only an operator changes the words
    let words = json!({
        "words": { "gm": "Our GMs read everything.", "own": "Be kind. Mail us at ops@example.org." },
        "min_age": 16,
    });
    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&ann),
            Some(words.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, said) = stack
        .send("PUT", "/api/v1/welcome/words", Some(&admin), Some(words))
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert!(said["example"].as_str().unwrap().contains("Be kind."));
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(listed(&list, "ann")["welcome"], "older");
    assert_eq!(
        list["acts"][0]["said"],
        "Changed Safety and privacy: What your GM sees, From the people who run this server, the least age, 16"
    );

    // Read again, what changed is marked, and the operator's words are theirs
    let (_, page) = stack.send("GET", "/api/v1/welcome", Some(&ann), None).await;
    assert_eq!(page["current"], false);
    assert_eq!(page["min_age"], 16);
    let section = |id: &str| {
        page["sections"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == id)
            .unwrap_or_else(|| panic!("no {id} in {page}"))
            .clone()
    };
    assert_eq!(
        (&section("gm")["by"], &section("gm")["changed"]),
        (&json!("operator"), &json!(true))
    );
    assert_eq!(section("table")["changed"], false);
    assert_eq!(section("own")["changed"], true);
    assert!(
        section("age")["text"]
            .as_str()
            .unwrap()
            .contains("aged 16 and older")
    );

    // The least age must be confirmed
    let version = page["version"].clone();
    for age in [json!(null), json!(13)] {
        let (status, said) = stack
            .send(
                "POST",
                "/api/v1/welcome/read",
                Some(&ann),
                Some(json!({ "version": version, "age": age })),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
        assert!(
            said["error"]
                .as_str()
                .unwrap()
                .contains("aged 16 and older"),
            "{said}"
        );
    }
    // An age out of range is said so in the page's words, however large
    for age in [json!(100), json!(256), json!(100_000), json!(u64::MAX)] {
        let (status, said) = stack
            .send(
                "POST",
                "/api/v1/welcome/read",
                Some(&ann),
                Some(json!({ "version": version, "age": age })),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{age}: {said}");
        assert!(
            said["error"].as_str().unwrap().contains("from 1 to 99"),
            "{age}: {said}"
        );
    }
    let (status, read) = stack
        .send(
            "POST",
            "/api/v1/welcome/read",
            Some(&ann),
            Some(json!({ "version": version, "age": 16 })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(read["read"]["age"], 16);

    // Words which are not plain text, a section there is not, an age out of
    // range, and a section of Charming's left empty, are refused
    for words in [
        json!({ "words": { "gm": "<script>alert(1)</script>" } }),
        json!({ "words": { "nowhere": "Hello" } }),
        json!({ "min_age": 0 }),
        json!({ "min_age": 100 }),
        json!({ "min_age": 256 }),
        json!({ "min_age": u64::MAX }),
        json!({ "words": { "gm": "  " } }),
    ] {
        let (status, said) = stack
            .send(
                "PUT",
                "/api/v1/welcome/words",
                Some(&admin),
                Some(words.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{words}: {said}");
        if words.get("min_age").is_some() {
            assert!(
                said["error"].as_str().unwrap().contains("from 1 to 99"),
                "{words}: {said}"
            );
        }
    }

    // Back to Charming's words is the page as it was, which ann read first
    let (status, said) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&admin),
            Some(json!({})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    assert_eq!(said["sections"][2].get("theirs"), None);
    assert!(
        said["sections"][2]["charming"]
            .as_str()
            .unwrap()
            .contains("Your GM")
    );
}

/// A world's least age is never below the server's, which the operator
/// sets, and Safety says the highest of them (see Age in MVP62.md).
#[tokio::test]
async fn a_worlds_least_age_is_never_below_the_servers() {
    let (stack, _) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let gail = stack.sign_in("gail", "gm@example.org").await;
    // Morning Bonk has an automatic GM, so its maker says they are its GM
    let make = json!({"id": "aged", "system": "uugh", "scenario": "morning_bonk", "seed": 0, "role": "gm"});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gail), Some(make))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let (_, told) = stack
        .send("GET", "/api/v1/worlds/aged/safety", Some(&gail), None)
        .await;
    assert_eq!(told.get("age"), None, "{told}");

    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&admin),
            Some(json!({ "min_age": 16 })),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    let (_, told) = stack
        .send("GET", "/api/v1/worlds/aged/safety", Some(&gail), None)
        .await;
    assert_eq!(told["age"], json!({ "counts": 16, "server": 16 }));
    let (status, said) = stack
        .send(
            "PUT",
            "/api/v1/worlds/aged/safety/age",
            Some(&gail),
            Some(json!({ "min_age": 13 })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert_eq!(
        said["error"],
        "This server is for 16 and older, so its worlds are too."
    );
    let (status, told) = stack
        .send(
            "PUT",
            "/api/v1/worlds/aged/safety/age",
            Some(&gail),
            Some(json!({ "min_age": 18 })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{told}");
    assert_eq!(
        told["age"],
        json!({ "counts": 18, "world": 18, "set": true, "server": 16 })
    );
}

/// A key as a browser makes it, made here from fixed bytes: its signing
/// half, and its public half as the page sends it.
fn browser_key(seed: u8) -> (p256::ecdsa::SigningKey, Value) {
    use base64::Engine;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let signing = p256::ecdsa::SigningKey::from_slice(&[seed; 32]).unwrap();
    let point = signing.verifying_key().to_encoded_point(false);
    let public = json!({
        "kty": "EC",
        "crv": "P-256",
        "x": URL_SAFE_NO_PAD.encode(point.x().unwrap()),
        "y": URL_SAFE_NO_PAD.encode(point.y().unwrap()),
    });
    (signing, public)
}

impl Stack {
    /// Signs an agreement, or countersigns a signature of it, with a key:
    /// asks for the statement, signs it, and sends it.
    async fn sign_agreement(
        &self,
        session: &str,
        world: &str,
        agreement: &str,
        countersigns: Option<&str>,
        (signing, key): (&p256::ecdsa::SigningKey, &str),
    ) -> (StatusCode, Value) {
        let base = format!("/api/v1/worlds/{world}/agreements/{agreement}");
        let asked = countersigns.map_or_else(|| json!({}), |c| json!({ "countersigns": c }));
        let (status, statement) = self
            .send(
                "POST",
                &format!("{base}/statement"),
                Some(session),
                Some(asked),
            )
            .await;
        if status != StatusCode::OK {
            return (status, statement);
        }
        let statement = statement["statement"].as_str().unwrap().to_string();
        let body =
            json!({ "statement": statement, "signature": signed(signing, &statement), "key": key });
        self.send(
            "POST",
            &format!("{base}/signatures"),
            Some(session),
            Some(body),
        )
        .await
    }
}

/// A table's agreement, added by its GM, signed by a player with a key of
/// theirs, countersigned by the GM, retired, and its signature gone with
/// the player, counted (see Agreements recorded and signed in MVP62.md).
#[tokio::test]
async fn an_agreement_is_signed_with_a_key_countersigned_and_kept_word_for_word() {
    let (stack, _) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let gail = stack.sign_in("gail", "gm@example.org").await;
    let pip = stack.sign_in("pip", "pip@example.org").await;
    let make = json!({"id": "pact", "system": "uugh", "scenario": "morning_bonk", "seed": 0, "role": "gm"});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gail), Some(make))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let (status, invite) = stack.invitation(&gail, "pact", "player").await;
    assert_eq!(status, StatusCode::CREATED, "{invite}");
    let (status, joined) = stack
        .join(&pip, "pact", invite["code"].as_str().unwrap())
        .await;
    assert_eq!(status, StatusCode::OK, "{joined}");

    // A key, the public half alone, P-256 and on the curve
    let (pip_signing, pip_public) = browser_key(7);
    let mut wrong = pip_public.clone();
    wrong["crv"] = json!("P-384");
    let (status, said) = stack
        .send(
            "POST",
            "/api/v1/keys",
            Some(&pip),
            Some(json!({"label": "Laptop", "public_key": wrong})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    let (status, key) = stack
        .send(
            "POST",
            "/api/v1/keys",
            Some(&pip),
            Some(json!({"label": "Laptop", "public_key": pip_public})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{key}");
    assert_eq!(key["label"], "Laptop");
    assert_eq!(key.get("public_key"), None);
    let pip_key = key["id"].as_str().unwrap().to_string();

    // A key's name is one line, and holds nothing which cannot be seen
    for label in ["Lap\ntop", "Lap\u{202E}top", "Lap\u{200B}top"] {
        let (status, said) = stack
            .send(
                "POST",
                "/api/v1/keys",
                Some(&pip),
                Some(json!({"label": label, "public_key": pip_public})),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{label:?}: {said}");
    }

    // Only the GM adds one
    let agreement =
        json!({"title": "Our table", "text": "We play nicely.\n\nWe stop when anyone asks."});
    let (status, _) = stack
        .send(
            "POST",
            "/api/v1/worlds/pact/agreements",
            Some(&pip),
            Some(agreement.clone()),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // A title is one line, and the text, signed by its hash, holds nothing
    // which cannot be seen
    for bad in [
        json!({"title": "Our\ntable", "text": "We play nicely."}),
        json!({"title": "Our table", "text": "We play\u{202E} nicely."}),
        json!({"title": "Our table", "text": "We play\u{200B}nicely."}),
        json!({"title": "Our\u{FEFF}table", "text": "We play nicely."}),
    ] {
        let (status, said) = stack
            .send(
                "POST",
                "/api/v1/worlds/pact/agreements",
                Some(&gail),
                Some(bad.clone()),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad}: {said}");
    }
    let (status, all) = stack
        .send(
            "POST",
            "/api/v1/worlds/pact/agreements",
            Some(&gail),
            Some(agreement),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    assert!(all["example"].as_str().unwrap().contains("table"), "{all}");
    assert!(all["disclaimer"].is_string());
    let one = &all["agreements"][0];
    assert_eq!(one["title"], "Our table");
    assert_eq!(one["unsigned"].as_array().unwrap().len(), 2, "{one}");
    let id = one["id"].as_str().unwrap().to_string();

    // The player is asked, signs, and cannot sign twice
    let (_, seen) = stack
        .send("GET", "/api/v1/worlds/pact/agreements", Some(&pip), None)
        .await;
    assert_eq!(seen.get("example"), None);
    assert_eq!(seen["agreements"][0]["you"], "unsigned");
    let (status, all) = stack
        .sign_agreement(&pip, "pact", &id, None, (&pip_signing, &pip_key))
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let one = &all["agreements"][0];
    assert_eq!(one["you"], "signed");
    let signature = &one["signatures"][0];
    assert_eq!(signature["yours"], true);
    assert_eq!(signature["key"], pip_key.as_str());
    // With the key's public half, so anyone can check it again
    assert_eq!(signature["public_key"], pip_public);
    assert!(
        signature["statement"]
            .as_str()
            .unwrap()
            .contains("\"by\":\"pip\""),
        "{signature}"
    );
    // The player is told a count, not who has not signed
    assert_eq!(one.get("unsigned"), None, "{one}");
    assert_eq!(
        (one["signed_count"].as_u64(), one["member_count"].as_u64()),
        (Some(1), Some(2))
    );
    let pip_signature = signature["id"].as_str().unwrap().to_string();
    let (status, _) = stack
        .sign_agreement(&pip, "pact", &id, None, (&pip_signing, &pip_key))
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // A statement signed by another key, or signed late, is refused
    let base = "/api/v1/worlds/pact/agreements";
    let (_, statement) = stack
        .send(
            "POST",
            &format!("{base}/{id}/statement"),
            Some(&gail),
            Some(json!({})),
        )
        .await;
    let statement = statement["statement"].as_str().unwrap().to_string();
    let (gail_signing, gail_public) = browser_key(9);
    let (_, key) = stack
        .send(
            "POST",
            "/api/v1/keys",
            Some(&gail),
            Some(json!({"label": "Desk", "public_key": gail_public})),
        )
        .await;
    let gail_key = key["id"].as_str().unwrap().to_string();
    let forged = json!({"statement": statement, "signature": signed(&pip_signing, &statement), "key": gail_key});
    let (status, said) = stack
        .send(
            "POST",
            &format!("{base}/{id}/signatures"),
            Some(&gail),
            Some(forged),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"].as_str().unwrap().contains("not this key's"),
        "{said}"
    );
    stack.pass_time(11 * 60);
    let late = json!({"statement": statement, "signature": signed(&gail_signing, &statement), "key": gail_key});
    let (status, said) = stack
        .send(
            "POST",
            &format!("{base}/{id}/signatures"),
            Some(&gail),
            Some(late),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        said["error"].as_str().unwrap().contains("ten minutes"),
        "{said}"
    );

    // The GM countersigns the player's; a player cannot
    let (status, _) = stack
        .sign_agreement(
            &pip,
            "pact",
            &id,
            Some(&pip_signature),
            (&pip_signing, &pip_key),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, all) = stack
        .sign_agreement(
            &gail,
            "pact",
            &id,
            Some(&pip_signature),
            (&gail_signing, &gail_key),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let counter = &all["agreements"][0]["signatures"][0]["countersigned"];
    assert_eq!(counter["yours"], true, "{all}");
    assert!(
        counter["statement"]
            .as_str()
            .unwrap()
            .contains(&format!("\"countersigns\":\"{pip_signature}\""))
    );

    // A key removed signs no more
    let (status, keys) = stack
        .send(
            "DELETE",
            &format!("/api/v1/keys/{pip_key}"),
            Some(&pip),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{keys}");
    assert!(keys["keys"][0]["removed"].is_u64(), "{keys}");

    // Retired, it is kept with its signatures, and signed no more
    let (status, all) = stack
        .send("DELETE", &format!("{base}/{id}"), Some(&gail), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    assert!(all["agreements"][0]["retired"].is_u64());
    assert_eq!(
        all["agreements"][0]["signatures"].as_array().unwrap().len(),
        1
    );
    let (status, said) = stack
        .sign_agreement(&gail, "pact", &id, None, (&gail_signing, &gail_key))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");

    // The player removed, their signature goes, and is counted
    let (status, said) = stack
        .send("DELETE", "/api/v1/users/pip", Some(&admin), None)
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (_, all) = stack
        .send("GET", "/api/v1/worlds/pact/agreements", Some(&gail), None)
        .await;
    assert_eq!(all["agreements"][0]["signatures"], json!([]));
    assert_eq!(all["agreements"][0]["removed_signers"], 1);
}

/// Only whoever looks after a world is told who signed its agreements: a
/// player is told their own signature and a count, and a world's token, which
/// names nobody, a count alone (see welcome/players.md).
#[tokio::test]
async fn only_the_gm_is_told_who_signed() {
    let (stack, _) = operated().await;
    let gail = stack.sign_in("gail", "gm@example.org").await;
    let pip = stack.sign_in("pip", "pip@example.org").await;
    let bea = stack.sign_in("bea", "bea@example.org").await;
    let make = json!({"id": "pact", "system": "uugh", "scenario": "morning_bonk", "seed": 0, "role": "gm"});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gail), Some(make))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    for who in [&pip, &bea] {
        let (_, invite) = stack.invitation(&gail, "pact", "player").await;
        let (status, joined) = stack
            .join(who, "pact", invite["code"].as_str().unwrap())
            .await;
        assert_eq!(status, StatusCode::OK, "{joined}");
    }
    let (gail_signing, gail_public) = browser_key(9);
    let (pip_signing, pip_public) = browser_key(7);
    let (bea_signing, bea_public) = browser_key(5);
    let mut keys = Vec::new();
    for (who, public) in [(&gail, gail_public), (&pip, pip_public), (&bea, bea_public)] {
        let (_, key) = stack
            .send(
                "POST",
                "/api/v1/keys",
                Some(who),
                Some(json!({"label": "Laptop", "public_key": public})),
            )
            .await;
        keys.push(key["id"].as_str().unwrap().to_string());
    }
    let (_, all) = stack
        .send(
            "POST",
            "/api/v1/worlds/pact/agreements",
            Some(&gail),
            Some(json!({"title": "Our table", "text": "We play nicely."})),
        )
        .await;
    let id = all["agreements"][0]["id"].as_str().unwrap().to_string();
    // Bea signs and Gail countersigns; Pip has not signed
    let (status, all) = stack
        .sign_agreement(&bea, "pact", &id, None, (&bea_signing, &keys[2]))
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let bea_signature = all["agreements"][0]["signatures"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, all) = stack
        .sign_agreement(
            &gail,
            "pact",
            &id,
            Some(&bea_signature),
            (&gail_signing, &keys[0]),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");

    // The GM is told all of it
    let one = &all["agreements"][0];
    assert_eq!(one["unsigned"], json!(["gail", "pip"]), "{one}");
    assert!(
        one["signatures"][0]["statement"]
            .as_str()
            .unwrap()
            .contains("\"by\":\"bea\"")
    );
    assert_eq!(one["signatures"][0]["countersigned"]["yours"], true);

    // A player is told no one else's, nor who has not signed
    let (_, seen) = stack
        .send("GET", "/api/v1/worlds/pact/agreements", Some(&pip), None)
        .await;
    let one = &seen["agreements"][0];
    assert_eq!(one["you"], "unsigned");
    assert_eq!(one["signatures"], json!([]), "{one}");
    assert_eq!(one.get("unsigned"), None, "{one}");
    assert_eq!(
        (one["signed_count"].as_u64(), one["member_count"].as_u64()),
        (Some(1), Some(3))
    );
    let (status, signed_by_pip) = stack
        .sign_agreement(&pip, "pact", &id, None, (&pip_signing, &keys[1]))
        .await;
    assert_eq!(status, StatusCode::OK, "{signed_by_pip}");
    let one = &signed_by_pip["agreements"][0];
    assert_eq!(one["signed_count"], 2);
    let mine = one["signatures"].as_array().unwrap();
    assert_eq!(mine.len(), 1, "{one}");
    assert_eq!(mine[0]["yours"], true);
    // Bea is a number to the others
    let seen = serde_json::to_string(&seen).unwrap();
    for hidden in ["\"bea\"", "bea\\\"", "bea@example.org"] {
        assert!(!seen.contains(hidden), "{hidden} in {seen}");
    }

    // A world's token names nobody: a count alone
    let tokens = stack.operator_tokens("pact").await;
    for role in ["player", "gm"] {
        let (status, seen) = stack
            .send(
                "GET",
                "/api/v1/worlds/pact/agreements",
                Some(&text(&tokens, role)),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{seen}");
        let one = &seen["agreements"][0];
        if role == "player" {
            assert_eq!(one["signatures"], json!([]), "{one}");
            assert_eq!(one.get("unsigned"), None, "{one}");
            assert_eq!(one["signed_count"], 2);
        } else {
            assert_eq!(one["signatures"].as_array().unwrap().len(), 2, "{one}");
        }
    }
}

/// What agreements and keys refuse: a reader who is no member, a world
/// token which signs, a user's 21st live key and their 101st in all, a
/// world's 51st agreement and a least age above 99.
#[tokio::test]
async fn agreements_and_keys_refuse_what_they_must() {
    let (stack, _) = operated().await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let gail = stack.sign_in("gail", "gm@example.org").await;
    let eve = stack.sign_in("eve", "eve@example.org").await;
    let make = json!({"id": "limits", "system": "uugh", "scenario": "morning_bonk", "seed": 0, "role": "gm"});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gail), Some(make))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let base = "/api/v1/worlds/limits/agreements";

    // Someone who is no member reads none, and adds none
    let (status, said) = stack.send("GET", base, Some(&eve), None).await;
    assert!(status.is_client_error(), "{status} {said}");
    let (status, said) = stack
        .send(
            "POST",
            base,
            Some(&eve),
            Some(json!({"title": "T", "text": "x"})),
        )
        .await;
    assert!(status.is_client_error(), "{status} {said}");

    // A world's token names nobody, so it signs nothing
    let (status, all) = stack
        .send(
            "POST",
            base,
            Some(&gail),
            Some(json!({"title": "Our table", "text": "We play nicely."})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{all}");
    let id = all["agreements"][0]["id"].as_str().unwrap().to_string();
    let tokens = stack.operator_tokens("limits").await;
    for token in ["gm", "player"] {
        let token = text(&tokens, token);
        let (status, said) = stack
            .send(
                "POST",
                &format!("{base}/{id}/statement"),
                Some(&token),
                Some(json!({})),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
        let body = json!({"statement": "{}", "signature": "x", "key": "x"});
        let (status, said) = stack
            .send(
                "POST",
                &format!("{base}/{id}/signatures"),
                Some(&token),
                Some(body),
            )
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{said}");
    }

    // 50 agreements in a world, retired ones too, and no more
    for n in 1..50 {
        let (status, said) = stack
            .send(
                "POST",
                base,
                Some(&gail),
                Some(json!({"title": format!("Agreement {n}"), "text": "x"})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{n}: {said}");
    }
    let (status, said) = stack
        .send(
            "POST",
            base,
            Some(&gail),
            Some(json!({"title": "One too many", "text": "x"})),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("50 agreements"),
        "{said}"
    );

    // 20 keys at once, and 100 in all, those removed counted
    let add = |n: u8| {
        let (_, public) = browser_key(n);
        json!({"label": "Key", "public_key": public})
    };
    let mut first = String::new();
    for n in 1..=20 {
        let (status, key) = stack
            .send("POST", "/api/v1/keys", Some(&eve), Some(add(n)))
            .await;
        assert_eq!(status, StatusCode::OK, "{n}: {key}");
        if n == 1 {
            first = key["id"].as_str().unwrap().to_string();
        }
    }
    let (status, said) = stack
        .send("POST", "/api/v1/keys", Some(&eve), Some(add(21)))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("20 keys"),
        "{said}"
    );
    // Removing and adding again goes on until 100 have been added
    let mut removing = first;
    for n in 21..=100 {
        let (status, gone) = stack
            .send(
                "DELETE",
                &format!("/api/v1/keys/{removing}"),
                Some(&eve),
                None,
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{n}: {gone}");
        let (status, key) = stack
            .send("POST", "/api/v1/keys", Some(&eve), Some(add(n as u8)))
            .await;
        assert_eq!(status, StatusCode::OK, "{n}: {key}");
        removing = key["id"].as_str().unwrap().to_string();
    }
    let (status, gone) = stack
        .send(
            "DELETE",
            &format!("/api/v1/keys/{removing}"),
            Some(&eve),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{gone}");
    let (status, said) = stack
        .send("POST", "/api/v1/keys", Some(&eve), Some(add(101)))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("100 keys"),
        "{said}"
    );

    // A least age is from 1 to 99, by the world's GM and by the operator
    for age in [100, 255] {
        let (status, said) = stack
            .send(
                "PUT",
                "/api/v1/worlds/limits/safety/age",
                Some(&gail),
                Some(json!({ "min_age": age })),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{age}: {said}");
        assert!(
            said["error"].as_str().unwrap().contains("from 1 to 99"),
            "{said}"
        );
        let (status, said) = stack
            .send(
                "PUT",
                "/api/v1/welcome/words",
                Some(&admin),
                Some(json!({ "min_age": age })),
            )
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{age}: {said}");
    }
}

/// What changes between a route's checks and its insert is met as the
/// store keeps the signature: an agreement retired, a key removed, and a
/// signature taken away as its user is removed, each refused in words, not
/// stored, and not a 500.
#[tokio::test]
async fn a_signature_is_not_kept_for_what_went_between_the_checks_and_the_insert() {
    let users = Arc::new(Flaky::default());
    let stack = stack_naming(
        Arc::clone(&users) as Arc<dyn UserStore>,
        &[],
        &[],
        content(),
        &["gm@example.org"],
    )
    .await;
    let gail = stack.sign_in("gail", "gm@example.org").await;
    let pip = stack.sign_in("pip", "pip@example.org").await;
    let make = json!({"id": "race", "system": "uugh", "scenario": "morning_bonk", "seed": 0, "role": "gm"});
    let (status, made) = stack
        .send("POST", "/api/v1/worlds", Some(&gail), Some(make))
        .await;
    assert_eq!(status, StatusCode::CREATED, "{made}");
    let (_, invite) = stack.invitation(&gail, "race", "player").await;
    let (status, joined) = stack
        .join(&pip, "race", invite["code"].as_str().unwrap())
        .await;
    assert_eq!(status, StatusCode::OK, "{joined}");
    let base = "/api/v1/worlds/race/agreements";
    let mut ids = Vec::new();
    for title in ["One", "Two", "Three"] {
        let (status, all) = stack
            .send(
                "POST",
                base,
                Some(&gail),
                Some(json!({"title": title, "text": "We play nicely."})),
            )
            .await;
        assert_eq!(status, StatusCode::OK, "{all}");
        ids.push(
            all["agreements"].as_array().unwrap().last().unwrap()["id"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }
    let (signing, public) = browser_key(3);
    let (status, key) = stack
        .send(
            "POST",
            "/api/v1/keys",
            Some(&pip),
            Some(json!({"label": "Laptop", "public_key": public})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{key}");
    let key = key["id"].as_str().unwrap().to_string();

    // The agreement is retired as the signature is about to be kept
    let id = ids[0].clone();
    *users.before_signature.lock().unwrap() = Some(Box::new(move |store| {
        assert!(store.retire_agreement("race", &id, 1).unwrap());
    }));
    let (status, said) = stack
        .sign_agreement(&pip, "race", &ids[0], None, (&signing, &key))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("retired"),
        "{said}"
    );

    // The key is removed as it is about to be kept
    let id = key.clone();
    let pip_id = users
        .users
        .users()
        .unwrap()
        .into_iter()
        .find(|u| u.email.as_deref() == Some("pip@example.org"))
        .unwrap()
        .id;
    let owner = pip_id.clone();
    *users.before_signature.lock().unwrap() = Some(Box::new(move |store| {
        assert!(store.remove_key(&owner, &id, 1).unwrap());
    }));
    let (status, said) = stack
        .sign_agreement(&pip, "race", &ids[1], None, (&signing, &key))
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{said}");
    assert!(said["error"].as_str().unwrap().contains("key"), "{said}");
    assert_eq!(
        users.users.signatures("race").unwrap(),
        [],
        "nothing was stored"
    );

    // The signature to countersign goes with its user, as it is countersigned
    let (signing, public) = browser_key(4);
    let (_, key) = stack
        .send(
            "POST",
            "/api/v1/keys",
            Some(&pip),
            Some(json!({"label": "Phone", "public_key": public})),
        )
        .await;
    let key = key["id"].as_str().unwrap().to_string();
    let (status, theirs) = stack
        .sign_agreement(&pip, "race", &ids[2], None, (&signing, &key))
        .await;
    assert_eq!(status, StatusCode::OK, "{theirs}");
    let signature = users.users.signatures("race").unwrap()[0].id.clone();
    let (gm_signing, gm_public) = browser_key(5);
    let (_, gm_key) = stack
        .send(
            "POST",
            "/api/v1/keys",
            Some(&gail),
            Some(json!({"label": "Desk", "public_key": gm_public})),
        )
        .await;
    let gm_key = gm_key["id"].as_str().unwrap().to_string();
    *users.before_signature.lock().unwrap() = Some(Box::new(move |store| {
        assert!(store.remove_user(&pip_id).unwrap());
    }));
    let (status, said) = stack
        .sign_agreement(
            &gail,
            "race",
            &ids[2],
            Some(&signature),
            (&gm_signing, &gm_key),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("taken away"),
        "{said}"
    );
}

/// Two operators changing the words at once: the second change was made
/// from words which are not there now, so it is refused, saying so, rather
/// than overwriting the first and recording the wrong change.
#[tokio::test]
async fn an_operators_change_of_the_words_made_from_words_since_changed_is_refused() {
    let users = Arc::new(Flaky::default());
    let stack = stack_naming(
        Arc::clone(&users) as Arc<dyn UserStore>,
        &[],
        &[],
        content(),
        &[],
    )
    .await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let theirs = WelcomeWords {
        words: BTreeMap::from([("own".to_string(), "Another operator's.".to_string())]),
        min_age: Some(18),
        contact: None,
    };
    let kept = theirs.clone();
    *users.before_words.lock().unwrap() = Some(Box::new(move |store| {
        assert!(
            store
                .set_welcome_words(&WelcomeWords::default(), &kept)
                .unwrap()
        );
    }));
    let (status, said) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&admin),
            Some(json!({"words": {"own": "Mine."}, "min_age": 16})),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert_eq!(users.users.welcome_words().unwrap(), theirs);
    let (_, list) = stack.send("GET", "/api/v1/users", Some(&admin), None).await;
    assert_eq!(list["acts"], json!([]), "nothing was recorded as done");

    // Read again, the change is made on theirs
    let (status, said) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&admin),
            Some(json!({"words": {"own": "Mine."}, "min_age": 16})),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
}

/// An operator's change names the page's version it was read at: one read
/// before another operator's change is refused with `409`, in words, and
/// records nothing. One with no version is made on what is there.
#[tokio::test]
async fn an_operators_change_of_the_words_names_the_version_it_was_read_at() {
    let stack = stack_naming(
        Arc::new(Flaky::default()) as Arc<dyn UserStore>,
        &[],
        &[],
        content(),
        &[],
    )
    .await;
    let first = stack.sign_in("root", "admin@example.org").await;
    let second = first.clone();
    let (_, read) = stack
        .send("GET", "/api/v1/welcome/words", Some(&first), None)
        .await;
    let version = read["version"].as_str().unwrap().to_string();
    let put = |version: &str, text: &str| json!({"words": {"own": text}, "version": version});
    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&first),
            Some(put(&version, "First.")),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // The second read it as the first had, and changes it afterwards
    let (status, said) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&second),
            Some(put(&version, "Second.")),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{said}");
    assert!(
        said["error"].as_str().unwrap().contains("read it again"),
        "{said}"
    );
    let (_, now) = stack
        .send("GET", "/api/v1/welcome/words", Some(&second), None)
        .await;
    let own = now["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "own")
        .unwrap();
    assert_eq!(own["theirs"], "First.", "the first change stands");
    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&second),
            Some(put(now["version"].as_str().unwrap(), "Second.")),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    // Without a version, it is made on what is there
    let (status, _) = stack
        .send(
            "PUT",
            "/api/v1/welcome/words",
            Some(&first),
            Some(json!({"words": {"own": "Third."}})),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
}
