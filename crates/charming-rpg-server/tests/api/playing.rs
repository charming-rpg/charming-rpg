//! Playing by the API: actions, Prompts, views, the log and the Timeline.

use super::*;

#[tokio::test]
async fn morning_bonk_through_the_api_gives_the_engines_timeline() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    let mut game = direct("morning_bonk", 0);
    for label in [
        "Wake up",
        "Pick up Tree branch",
        "Go to Outside",
        "Pick up Stone",
        "Hold Stone",
        "Throw Stone at Rabbit",
    ] {
        let outcome = server.take("bonk", label).await;
        assert_eq!(outcome["kind"], "accepted", "{label}: {outcome}");
        take_direct(&mut game, label, false);
        // Looking at views changes nothing.
        server.get("/api/v1/worlds/bonk/views/play").await;
    }
    let summary = server.get("/api/v1/worlds/bonk").await;
    assert_eq!(summary["ended"], "Uugh eat tonight!");
    assert_eq!(server.timeline("bonk").await, timeline_json(&game));
}

#[tokio::test]
async fn a_prompt_is_answered_through_the_api() {
    let server = server();
    server.create("bunny", "bunny_trouble", 1).await;
    let mut game = direct("bunny_trouble", 1);
    for label in ["Wake up", "Pick up Tree branch", "Go to Outside"] {
        server.take("bunny", label).await;
        take_direct(&mut game, label, true);
    }
    let outcome = server.take("bunny", "Hit Vorpal Bunny").await;
    assert_eq!(outcome["kind"], "waiting", "{outcome}");
    let prompt = server.get("/api/v1/worlds/bunny/prompt").await["prompt"].clone();
    assert_eq!(prompt["reaction"], "duck");
    assert_eq!(outcome["question"], prompt["waiting"]);
    let id = prompt["id"].as_u64().unwrap();

    // An answer to some other Prompt is refused, as a game outcome.
    let refused = server
        .post(
            "/api/v1/worlds/bunny/prompt",
            json!({ "prompt": id - 1, "yes": true }),
        )
        .await;
    assert_eq!(refused["kind"], "rejected");

    let mut outcome = server
        .post(
            "/api/v1/worlds/bunny/prompt",
            json!({ "prompt": id, "yes": true }),
        )
        .await;
    while outcome["kind"] == "waiting" {
        let id = server.get("/api/v1/worlds/bunny/prompt").await["prompt"]["id"].clone();
        outcome = server
            .post(
                "/api/v1/worlds/bunny/prompt",
                json!({ "prompt": id, "yes": true }),
            )
            .await;
    }
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    take_direct(&mut game, "Hit Vorpal Bunny", true);
    assert_eq!(server.timeline("bunny").await, timeline_json(&game));
}

#[tokio::test]
async fn the_gm_can_cancel_a_prompt() {
    let server = server();
    server.create("bunny", "bunny_trouble", 1).await;
    for label in ["Wake up", "Pick up Tree branch", "Go to Outside"] {
        server.take("bunny", label).await;
    }
    server.take("bunny", "Hit Vorpal Bunny").await;
    let id = server.get("/api/v1/worlds/bunny/prompt").await["prompt"]["id"].clone();
    let (status, outcome) = server
        .send(
            "DELETE",
            &format!("/api/v1/worlds/bunny/prompt?prompt={id}"),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(outcome["kind"], "rejected", "{outcome}");
    let log = server.get("/api/v1/worlds/bunny/log").await;
    assert!(
        log["lines"]
            .as_array()
            .unwrap()
            .contains(&json!("(GM answered no for Uugh: duck)")),
        "{log}"
    );
}

#[tokio::test]
async fn the_gm_answers_requests_for_time() {
    let server = manual_server();
    server.create("bonk", "manual_bonk", 0).await;
    server.take("bonk", "Wake up").await;
    server.take("bonk", "Wait").await;
    let time = server.get("/api/v1/worlds/bonk/time").await;
    assert_eq!(time["gm"], "manual");
    assert_eq!(time["time"]["now"], 0);
    assert_eq!(time["request"]["text"], "1 round");
    // Both actions asked for a round; requests combine, for the largest.
    assert_eq!(time["request"]["reasons"], json!(["Wake up", "Wait"]));

    let outcome = server
        .post("/api/v1/worlds/bonk/time", json!({ "kind": "approve" }))
        .await;
    assert_eq!(outcome["kind"], "accepted");
    let time = server.get("/api/v1/worlds/bonk/time").await;
    assert_eq!(
        (time["time"]["now"].clone(), time["request"].clone()),
        (json!(1), Value::Null)
    );

    server
        .post(
            "/api/v1/worlds/bonk/time",
            json!({ "kind": "advance", "amount": 3 }),
        )
        .await;
    assert_eq!(
        server.get("/api/v1/worlds/bonk/time").await["time"]["text"],
        "4 rounds"
    );

    server.take("bonk", "Wait").await;
    server
        .post("/api/v1/worlds/bonk/time", json!({ "kind": "hold" }))
        .await;
    // Held, no time passes, and the request stays, held, to approve later
    let time = server.get("/api/v1/worlds/bonk/time").await;
    assert_eq!(
        (time["time"]["now"].clone(), time["request"].clone()),
        (
            json!(4),
            json!({ "amount": 1, "asked_by": ["Uugh"], "held": true, "reasons": ["Wait"], "text": "1 round" })
        )
    );
    let again = server
        .post("/api/v1/worlds/bonk/time", json!({ "kind": "hold" }))
        .await;
    assert_eq!(again["kind"], "rejected");
    server
        .post("/api/v1/worlds/bonk/time", json!({ "kind": "approve" }))
        .await;
    let time = server.get("/api/v1/worlds/bonk/time").await;
    assert_eq!(
        (time["time"]["now"].clone(), time["request"].clone()),
        (json!(5), Value::Null)
    );
    let refused = server
        .post("/api/v1/worlds/bonk/time", json!({ "kind": "approve" }))
        .await;
    assert_eq!(
        refused,
        json!({ "kind": "rejected", "reason": "No time has been requested." })
    );
}

#[tokio::test]
async fn the_gm_is_asked_before_passing_more_than_a_hundred_rounds_and_never_more_than_ten_thousand()
 {
    let server = manual_server();
    server.create("bonk", "manual_bonk", 0).await;
    let path = "/api/v1/worlds/bonk/time";
    let now = |time: Value| time["time"]["now"].clone();

    // Not sure yet: a 409 the page can tell from other refusals, with how much
    let (status, asked) = server
        .send(
            "POST",
            path,
            Some(json!({ "kind": "advance", "amount": 500 })),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{asked}");
    assert_eq!(
        asked["not_sure"],
        json!({ "amount": 500, "text": "500 rounds", "limit": 100, "limit_text": "100 rounds" })
    );
    assert!(
        asked["error"].as_str().unwrap().contains("500 rounds"),
        "{asked}"
    );
    assert_eq!(now(server.get(path).await), json!(0), "nothing passed");

    // Sure, it passes, in parts as it is long (see Time passing in
    // docs/engine/time.md), so a read may come part way through
    let done = server
        .post(
            path,
            json!({ "kind": "advance", "amount": 500, "confirm": true }),
        )
        .await;
    assert_eq!(done["kind"], "passing", "{done}");
    assert_eq!(done["amount"], 500, "{done}");
    assert!(now(server.get(path).await).as_u64().unwrap() <= 500);

    // A hundred needs no asking, and waits for the 500 to have passed
    server
        .post(path, json!({ "kind": "advance", "amount": 100 }))
        .await;
    assert_eq!(now(server.get(path).await), json!(600));

    // Too much is refused even when sure
    let refused = server
        .post(
            path,
            json!({ "kind": "advance", "amount": 10001, "confirm": true }),
        )
        .await;
    assert_eq!(refused["kind"], "rejected", "{refused}");
    assert!(
        refused["reason"]
            .as_str()
            .unwrap()
            .contains("at most 10000 rounds"),
        "{refused}"
    );
    assert_eq!(now(server.get(path).await), json!(600));
}

#[tokio::test]
async fn views_log_timeline_and_entities() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    server.take("bonk", "Wake up").await;

    let play = server.get("/api/v1/worlds/bonk/views/play").await;
    assert_eq!(play["panels"][0]["title"], "Cave");
    let sheet = server
        .get("/api/v1/worlds/bonk/views/character_sheet")
        .await;
    assert_eq!(sheet["panels"][0]["kind"], "attributes");

    let branch = server.get("/api/v1/worlds/bonk/entities/branch").await;
    assert_eq!(branch["name"], "Tree branch");
    let by_id = server
        .get(&format!("/api/v1/worlds/bonk/entities/{}", branch["id"]))
        .await;
    assert_eq!(by_id, branch);
    let item = server
        .get(&format!(
            "/api/v1/worlds/bonk/views/item?subject={}",
            branch["id"]
        ))
        .await;
    assert_eq!(item["panels"][0]["title"], "Tree branch");
    let uugh = server.get("/api/v1/worlds/bonk/entities/uugh").await;
    assert_eq!(
        uugh["attributes"]["THROW"],
        json!({ "kind": "number", "value": "40" })
    );
    // What each is declared to hold, so the GM is offered a value which fits
    assert_eq!(uugh["kinds"]["THROW"], "number", "{uugh}");
    let declared = uugh["kinds"].as_object().unwrap();
    for name in uugh["attributes"].as_object().unwrap().keys() {
        assert!(declared.contains_key(name), "{name} has no kind: {uugh}");
    }

    let (status, value) = server
        .send("GET", "/api/v1/worlds/bonk/views/sheet", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        value["error"],
        "there is no view `sheet`; the views are `play`, `character_sheet`, `item`, `creature`, `character`, `place`"
    );
    let (status, value) = server
        .send("GET", "/api/v1/worlds/bonk/views/item", None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(value["error"], "view `item` needs an entity to show");

    let seen = server.get("/api/v1/worlds/bonk").await["last_entry"].clone();
    server.take("bonk", "Pick up Tree branch").await;
    let log = server
        .get(&format!("/api/v1/worlds/bonk/log?after={seen}"))
        .await;
    assert!(
        log["lines"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l.as_str().unwrap().contains("Tree branch")),
        "{log}"
    );
    let all = server.timeline("bonk").await;
    let after = server
        .get(&format!(
            "/api/v1/worlds/bonk/timeline?after={seen}&limit=1000"
        ))
        .await;
    assert_eq!(
        after["entries"].as_array().unwrap()[..],
        all[seen.as_u64().unwrap() as usize..]
    );
    assert_eq!(after["next"], Value::Null);

    let restarted = server.post("/api/v1/worlds/bonk/restart", json!({})).await;
    assert_eq!(restarted["tick"], 0);
}

/// The Event Log is read a page of entries at a time, from the first after
/// `after`, and the journal's `limit` is kept to a page (see Event Log in
/// docs/API.md).
#[tokio::test]
async fn the_event_log_and_a_journal_are_paged() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    server.take("bonk", "Wake up").await;
    server.take("bonk", "Pick up Tree branch").await;
    let log = "/api/v1/worlds/bonk/log";
    let whole = server.get(log).await;
    let all: Vec<Value> = whole["lines"].as_array().unwrap().clone();
    assert!(all.len() >= 2, "{whole}");
    assert!(whole["next"].is_null(), "everything fits a page: {whole}");

    // Paged from the start, the pages are the whole log, one after another
    let mut paged = Vec::new();
    let mut after = 0;
    loop {
        let page = server.get(&format!("{log}?after={after}&limit=3")).await;
        paged.extend(page["lines"].as_array().unwrap().clone());
        assert_eq!(page["last_entry"], whole["last_entry"], "{page}");
        match page["next"].as_u64() {
            Some(next) => {
                assert!(next > after, "it goes on: {page}");
                after = next;
            }
            None => break,
        }
    }
    assert_eq!(paged, all);
    let (status, _) = server.send("GET", &format!("{log}?limit=0"), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // More than a page is a page
    let most = server.get(&format!("{log}?limit=100000")).await;
    assert_eq!(most["lines"].as_array().unwrap(), &all);

    // A journal's limit is kept to a page, and 0 is refused
    let journal = "/api/v1/worlds/bonk/timeline?about=uugh";
    let said = server.get(&format!("{journal}&limit=100000")).await;
    assert!(said["lines"].as_array().unwrap().len() <= 1000, "{said}");
    let (status, _) = server
        .send("GET", &format!("{journal}&limit=0"), None)
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// A view whose content fails says so, and adds nothing to the Timeline;
/// what it found is recorded as something is next done, before what is
/// done (see Reading changes nothing in docs/API.md).
#[tokio::test]
async fn a_view_which_fails_records_nothing_until_something_is_done() {
    let server = failing_server();
    server.create("bonk", "morning_bonk", 0).await;
    let before = server.timeline("bonk").await;
    let errors = |timeline: &[Value]| -> Vec<Value> {
        timeline
            .iter()
            .filter(|e| e["kind"] == "error")
            .cloned()
            .collect()
    };
    assert_eq!(errors(&before), Vec::<Value>::new());
    for _ in 0..2 {
        let sheet = server
            .get("/api/v1/worlds/bonk/views/character_sheet")
            .await;
        let said = sheet["errors"][0].as_str().unwrap_or_default();
        assert!(said.contains("Hit Bonk"), "{sheet}");
        let uugh = server.get("/api/v1/worlds/bonk/entities/uugh").await;
        let look = server
            .get(&format!("/api/v1/worlds/bonk/look/{}", uugh["id"]))
            .await;
        assert!(!look["errors"].as_array().unwrap().is_empty(), "{look}");
    }
    assert_eq!(
        server.timeline("bonk").await,
        before,
        "a read records nothing"
    );

    server.take("bonk", "Wake up").await;
    let after = server.timeline("bonk").await;
    let recorded = errors(&after);
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    let first_done = &after[before.len()];
    assert_eq!(first_done["kind"], recorded[0]["kind"], "{after:?}");
    assert_eq!(first_done["tick"], before.last().unwrap()["tick"]);
}

#[tokio::test]
async fn the_player_looks_at_what_is_nearby() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    server.take("bonk", "Wake up").await;
    let found = server.get("/api/v1/worlds/bonk/nearby?name=tree").await;
    let branch = found["entities"][0]["id"].as_u64().unwrap();
    assert_eq!(
        found,
        json!({ "entities": [{ "id": branch, "name": "Tree branch", "whereabouts": "Cave" }] })
    );
    let all = server.get("/api/v1/worlds/bonk/nearby").await;
    let names: Vec<&str> = all["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Cave", "Uugh", "Tree branch", "Shiny shell"]);

    let item = server
        .get(&format!("/api/v1/worlds/bonk/look/{branch}"))
        .await;
    assert_eq!(item["panels"][0]["title"], "Tree branch");

    // The Rabbit is Outside: the player cannot look at it from the Cave,
    // but the GM can.
    let rabbit = server.get("/api/v1/worlds/bonk/entities/rabbit").await["id"].clone();
    let uri = format!("/api/v1/worlds/bonk/look/{rabbit}");
    let (status, value) = server.send("GET", &uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        value["error"],
        format!("there is no entity {rabbit} here to look at; `nearby` lists what there is")
    );
    let gm = server.token("bonk", true);
    let (status, creature) = server.send_with(gm.as_deref(), "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(creature["panels"][0]["title"], "Rabbit");
}

#[tokio::test]
async fn timeline_entries_come_in_words_too() {
    let server = server();
    server.create("bonk", "morning_bonk", 0).await;
    server.take("bonk", "Wake up").await;
    let timeline = server.timeline("bonk").await;
    assert_eq!(
        timeline[0]["text"],
        "#1 t0.p0.0 lifecycle world created by engine"
    );
    assert_eq!(
        timeline[1]["text"],
        "#2 t0.p0.0 seed random seed 0 by engine"
    );
    assert_eq!(
        timeline[2]["text"],
        "#3 t1.p1.1 action wake_up [Uugh] by uugh"
    );
}

#[tokio::test]
async fn an_actions_inputs_are_chosen_one_after_another() {
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let gm = server.token("vig", true).unwrap();
    // The GM acts for Bryn.
    let as_bryn = |method: &str, uri: &str, body: Option<Value>| {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {gm}"))
            .header("charming-character", "bryn")
            .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
            .unwrap();
        let router = server.router.clone();
        async move {
            let response = router.oneshot(request).await.unwrap();
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            (status, support::answer(&bytes))
        }
    };
    let actions = "/api/v1/worlds/vig/actions";
    let find = |list: &Value, label: &str| -> Value {
        list["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["label"] == label)
            .unwrap_or_else(|| panic!("no {label}: {list}"))
            .clone()
    };
    let (_, list) = as_bryn("GET", actions, None).await;
    let keep = find(&list, "Keep Mend ready");
    let keep = json!({ "action": "keep", "inputs": keep["inputs"] });
    let (status, _) = as_bryn("POST", actions, Some(keep)).await;
    assert_eq!(status, StatusCode::OK);

    let (_, list) = as_bryn("GET", actions, None).await;
    let mend = find(&list, "Mend Bryn");
    assert_eq!(mend["wants"]["resolve"]["kind"], "choose", "{mend}");
    let ask = json!({ "action": "mend", "inputs": mend["inputs"] });
    let (status, choosing) = as_bryn("POST", "/api/v1/worlds/vig/actions/choices", Some(ask)).await;
    assert_eq!(status, StatusCode::OK, "{choosing}");
    assert_eq!(choosing["label"], "Mend Bryn");
    assert_eq!(choosing["next"]["name"], "resolve");
    assert_eq!(choosing["next"]["label"], "How much Resolve?");
    let labels: Vec<&str> = choosing["next"]["options"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        [
            "1 Resolve, mending 3",
            "2 Resolve, mending 6",
            "3 Resolve, mending 9"
        ]
    );
    // What to send back is given, so a client never builds a value itself.
    let mut inputs = mend["inputs"].clone();
    inputs["resolve"] = choosing["next"]["options"][1]["input"].clone();
    let take = json!({ "action": "mend", "inputs": inputs });
    let (status, outcome) = as_bryn("POST", actions, Some(take)).await;
    assert_eq!(status, StatusCode::OK, "{outcome}");
    assert_eq!(outcome["kind"], "accepted", "{outcome}");
    let (_, bryn) = server
        .send_with(Some(&gm), "GET", "/api/v1/worlds/vig/entities/bryn", None)
        .await;
    assert_eq!(
        bryn["attributes"]["RESOLVE"],
        json!({ "kind": "number", "value": "1" }),
        "{bryn}"
    );
}

#[tokio::test]
async fn an_action_is_held_and_taken_when_its_trigger_happens() {
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let gm = server.token("vig", true).unwrap();
    let path = "/api/v1/worlds/vig";
    let turn = format!("{path}/turn");
    let id = |summary: &serde_json::Value, name: &str| -> serde_json::Value {
        let names = summary["turns"]["order"].as_array().unwrap();
        let at = names.iter().position(|n| n == name).unwrap();
        summary["turns"]["slots"][at].clone()
    };

    // How hard it would be, for those ticked, and for some.
    let encounter = format!("{path}/encounters/current");
    let (_, could) = server.send_with(Some(&gm), "GET", &encounter, None).await;
    assert_eq!(could["difficulty"], "Fair", "{could}");
    let (_, two) = server
        .send_with(
            Some(&gm),
            "GET",
            &format!("{encounter}?with=ash,ghoul"),
            None,
        )
        .await;
    assert_eq!(two["difficulty"], "Hard", "{two}");

    let start = Some(json!({"start": true}));
    server.send_with(Some(&gm), "POST", &encounter, start).await;
    let (_, summary) = server.send_with(Some(&gm), "GET", path, None).await;
    let (bryn, ghoul) = (id(&summary, "Bryn"), id(&summary, "Ghoul"));
    for _ in 0..4 {
        let (_, summary) = server.send_with(Some(&gm), "GET", path, None).await;
        if summary["turns"]["who"].as_array().unwrap().contains(&bryn) {
            break;
        }
        server
            .send_with(Some(&gm), "POST", &turn, Some(json!({"kind": "end"})))
            .await;
    }
    let (_, help) = server.send_with(Some(&gm), "GET", &turn, None).await;
    assert_eq!(help["ready"][0]["ready"], "ally_hurt", "{help}");
    assert_eq!(help["ready"][0]["label"], "When one of the watch is hurt");

    let ready = json!({"kind": "ready", "action": "strike", "inputs": {"target": {"kind": "entity", "value": ghoul}}, "ready": "ally_hurt"});
    let (status, held) = server
        .send_with(Some(&gm), "POST", &turn, Some(ready))
        .await;
    assert_eq!(status, StatusCode::OK, "{held}");
    // The ghoul comes next, and its lunge hurts Ash: Bryn is asked.
    assert_eq!(held["kind"], "waiting", "{held}");
    let (_, summary) = server.send_with(Some(&gm), "GET", path, None).await;
    assert!(
        summary["prompt"]["question"]
            .as_str()
            .unwrap()
            .contains("now? (When one of the watch is hurt)")
    );
    let answer = json!({"prompt": summary["prompt"]["id"], "yes": false});
    server
        .send_with(Some(&gm), "POST", &format!("{path}/prompt"), Some(answer))
        .await;
    // Nothing of a tick is kept while it waits, so the hold is there now.
    let (_, summary) = server.send_with(Some(&gm), "GET", path, None).await;
    assert_eq!(summary["turns"]["held"][0]["who"], bryn, "{summary}");

    // The GM has it taken now instead.
    let fire = Some(json!({"kind": "fire", "who": bryn}));
    let (_, fired) = server.send_with(Some(&gm), "POST", &turn, fire).await;
    assert_eq!(fired["kind"], "accepted", "{fired}");
    let (_, help) = server.send_with(Some(&gm), "GET", &turn, None).await;
    assert_eq!(help["held"], json!([]), "{help}");
}

#[tokio::test]
async fn a_character_has_abilities_and_uses_them_up() {
    let server = server();
    let body = json!({ "id": "vig", "system": "vigil", "scenario": "vigil_night", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let (gm, player) = (
        server.token("vig", true).unwrap(),
        server.token("vig", false).unwrap(),
    );
    let path = "/api/v1/worlds/vig";
    let (_, summary) = server.send_with(Some(&player), "GET", path, None).await;
    let ash = summary["player"].clone();

    // Ash's sheet lists the Flare the lantern in its hand gives.
    let sheet = format!("{path}/views/fighter?subject={ash}");
    let (status, view) = server.send_with(Some(&player), "GET", &sheet, None).await;
    assert_eq!(status, StatusCode::OK, "{view}");
    let abilities = &view["panels"][0]["abilities"];
    assert_eq!(abilities[0]["name"], "Flare", "{view}");
    assert_eq!(abilities[0]["kind_label"], "Rites");
    assert_eq!(abilities[0]["uses_left"], 1);
    assert_eq!(abilities[0]["source"], "Lantern");

    // Turns start, and go round to Ash.
    let encounter = format!("{path}/encounters/current");
    server
        .send_with(Some(&gm), "POST", &encounter, Some(json!({"start": true})))
        .await;
    for _ in 0..4 {
        let (_, summary) = server.send_with(Some(&gm), "GET", path, None).await;
        if summary["turns"]["who"].as_array().unwrap().contains(&ash) {
            break;
        }
        server
            .send_with(
                Some(&gm),
                "POST",
                &format!("{path}/turn"),
                Some(json!({"kind": "end"})),
            )
            .await;
    }
    let actions = format!("{path}/actions");
    let flare = |list: &serde_json::Value| {
        list["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["action"] == "flare")
            .cloned()
            .unwrap()
    };
    let (_, list) = server.send_with(Some(&player), "GET", &actions, None).await;
    let option = flare(&list);
    assert_eq!(
        option["inputs"]["source"]["value"], abilities[0]["id"],
        "{option}"
    );
    let take = json!({"action": "flare", "inputs": option["inputs"]});
    let (_, taken) = server
        .send_with(Some(&player), "POST", &actions, Some(take))
        .await;
    assert_eq!(taken["kind"], "accepted", "{taken}");
    let (_, list) = server.send_with(Some(&player), "GET", &actions, None).await;
    assert_eq!(flare(&list)["unavailable"], "Flare has no uses left");
}

/// A pack: a hero who calls a wolf, which the hero's seat commands (see
/// Commanded entities in docs/dsl/maps.md).
const PACK_SYSTEM: &str = r#"
system "pack" {
  name    = "Pack"
  version = "1"
}
event "summoned" {}
entity_type "place" {}
entity_type "being" {
  attribute "HOWLS" {
    type    = number
    default = 0
  }
  attribute "MASTER" {
    type    = being
    default = null
  }
}
entity_type "wolf" {
  extends      = being
  commanded_by = self.MASTER
}
definition "wolf" {
  type = wolf
  name = "Wolf"
}
action "call" {
  label = "Call a wolf"
  actor = being
  when  = !is_a(self, entity_type.wolf) && length(commanding(self)) == 0
  effect "create" {
    definition = definition.wolf
    to         = self.location
    values {
      MASTER = self
    }
  }
}
action "howl" {
  label = "Howl"
  actor = wolf
  effect "change" {
    attribute = self.HOWLS
    by        = 1
  }
}
"#;

const PACK_SCENARIO: &str = r#"
scenario "pack_hunt" {
  name   = "Pack Hunt"
  system = pack
  player = hero
}
entity "home" {
  type = place
}
entity "hero" {
  type     = being
  name     = "Hero"
  location = home
}
entity "rat" {
  type     = being
  name     = "Rat"
  location = home
}
"#;

#[tokio::test]
async fn a_seat_lists_and_takes_the_actions_of_what_it_commands() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("content");
    std::fs::create_dir_all(root.join("systems/pack")).unwrap();
    std::fs::create_dir_all(root.join("scenarios/pack_hunt")).unwrap();
    std::fs::write(root.join("systems/pack/system.charmrpg"), PACK_SYSTEM).unwrap();
    std::fs::write(
        root.join("scenarios/pack_hunt/scenario.charmrpg"),
        PACK_SCENARIO,
    )
    .unwrap();
    let server = server_with(root, dir);
    let body = json!({ "id": "hunt", "system": "pack", "scenario": "pack_hunt", "seed": "1" });
    let (status, created) = server.send("POST", "/api/v1/worlds", Some(body)).await;
    assert_eq!(status, StatusCode::CREATED, "{created}");
    server.remember(&created);
    let uri = "/api/v1/worlds/hunt/actions";
    server.post(uri, json!({ "action": "call" })).await;

    // The wolf's actions are the seat's, under its name, with who takes them.
    let actions = server.get(uri).await;
    let howl = actions["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["action"] == "howl")
        .cloned()
        .unwrap();
    assert_eq!(howl["label"], "Wolf: Howl");
    let wolf = howl["actor"].as_u64().unwrap();
    let summary = server.get("/api/v1/worlds/hunt").await;
    assert_eq!(summary["commands"], json!([wolf]));
    let taken = server
        .post(uri, json!({ "action": "howl", "actor": wolf }))
        .await;
    assert_eq!(taken["kind"], "accepted", "{taken}");

    // The seat cannot act for what it does not command.
    let entities = server.get("/api/v1/worlds/hunt/entities").await;
    let rat = entities["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["name"] == "Rat")
        .and_then(|e| e["id"].as_u64())
        .unwrap();
    let (status, refused) = server
        .send("POST", uri, Some(json!({ "action": "call", "actor": rat })))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{refused}");
}
