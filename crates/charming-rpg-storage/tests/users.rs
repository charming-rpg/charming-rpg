//! What every `UserStore` must do. It runs on `MemoryUsers` always, and on
//! PostgreSQL when `CHARMING_TEST_DATABASE_URL` names a database to use, e.g.
//! `postgres://charming:secret@localhost:5432/charming_test`. Every run uses
//! new users, so the database need not be empty.

#![allow(clippy::unwrap_used)] // unwrap is allowed in tests (see AGENTS.md)

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use charming_rpg_engine::draft::ForDesign;
use charming_rpg_engine::draft::{Draft, HeldItem};
use charming_rpg_engine::edit::{Change, Editing};
use charming_rpg_engine::world::Value;
use charming_rpg_storage::{
    Agreement, AgreementSignature, AppliedEdit, Character, DESIGN_VERSIONS_KEPT, DRAFT_KEPT_IDLE,
    Design, INVITE_KEPT_AFTER_EXPIRY, Invite, MemoryUsers, Placement, PostgresUsers, Publishing,
    RemovalAsk, RenewalTurn, Role, SavedPool, SignatureKept, TakenBack, TestKind, UserKey,
    UserRecord, UserStore, WelcomeRead, WelcomeWords, WorldRole,
};

static NEXT: AtomicU64 = AtomicU64::new(0);

/// A name no other run has used.
fn fresh(what: &str) -> String {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{what}-{now}-{n}")
}

fn user(store: &dyn UserStore) -> String {
    let id = fresh("user");
    let record = UserRecord {
        id: id.clone(),
        email: Some("ann@example.org".into()),
        name: Some("Ann".into()),
    };
    store.save_user(&record, 1).unwrap();
    id
}

fn character(system: &str, name: &str) -> Character {
    let number: Value = serde_json::from_str(r#"{"Number": "40.125"}"#).unwrap();
    let nested = Value::Object(BTreeMap::from([(
        "list".to_string(),
        Value::List(vec![Value::Null, Value::Bool(true), Value::whole(3)]),
    )]));
    Character {
        id: fresh("character"),
        system: system.into(),
        system_version: "0.1.0".into(),
        name: name.into(),
        attributes: BTreeMap::from([
            ("strength".to_string(), number),
            ("title".to_string(), Value::String("the Bold".into())),
            ("nested".to_string(), nested),
        ]),
        created: 5,
        updated: 5,
        checked: None,
        items: Vec::new(),
        entity_type: None,
        made_from: None,
        edits: Vec::new(),
        edits_played: 0,
        sent_back: None,
        shown_to_gms: false,
        portrait: None,
    }
}

fn exercise(store: &dyn UserStore) {
    drafts_are_kept_for_their_owner(store);
    let (ann, bob) = (user(store), user(store));
    assert_eq!(store.characters(&ann).unwrap(), []);

    // Kept exactly, and only for its owner.
    let uugh = character("uugh", "Uugh");
    store.add_character(&ann, &uugh).unwrap();
    assert_eq!(store.character(&ann, &uugh.id).unwrap().unwrap(), uugh);
    assert_eq!(store.character(&bob, &uugh.id).unwrap(), None);
    assert_eq!(store.characters(&bob).unwrap(), []);

    // A lineage, as its archives carry, its owner's alone, and no change to it
    let lineage = "6f1c0e8a9d2b47e3a5c4f0b1d2e3a4b5";
    assert_eq!(store.character_lineage(&ann, &uugh.id).unwrap(), None);
    assert!(
        !store
            .set_character_lineage(&bob, &uugh.id, lineage)
            .unwrap()
    );
    assert!(
        store
            .set_character_lineage(&ann, &uugh.id, lineage)
            .unwrap()
    );
    assert_eq!(
        store.character_lineage(&ann, &uugh.id).unwrap().as_deref(),
        Some(lineage)
    );
    assert_eq!(store.character_lineage(&bob, &uugh.id).unwrap(), None);
    assert_eq!(store.character(&ann, &uugh.id).unwrap().unwrap(), uugh);

    // Nobody else can change or remove it.
    let attributes = BTreeMap::from([("strength".to_string(), Value::whole(1))]);
    let changed = store.update_character(&bob, &uugh.id, "Mine", &attributes, 9);
    assert_eq!(changed.unwrap(), None);
    assert!(!store.remove_character(&bob, &uugh.id).unwrap());
    assert_eq!(store.character(&ann, &uugh.id).unwrap().unwrap(), uugh);

    let changed = store
        .update_character(&ann, &uugh.id, "Uugh Big", &attributes, 9)
        .unwrap()
        .unwrap();
    assert_eq!(changed.name, "Uugh Big");
    assert_eq!(changed.attributes, attributes);
    assert_eq!((changed.created, changed.updated), (5, 9));
    assert_eq!(changed.system, "uugh");

    // Shown to its owner's GMs, and hidden again, by its owner alone, and
    // nothing else of it changes, not even when it was last changed.
    assert!(!changed.shown_to_gms);
    assert_eq!(store.show_character(&bob, &uugh.id, true).unwrap(), None);
    let shown = store.show_character(&ann, &uugh.id, true).unwrap().unwrap();
    assert_eq!(
        shown,
        Character {
            shown_to_gms: true,
            ..changed.clone()
        }
    );
    assert_eq!(store.character(&ann, &uugh.id).unwrap().unwrap(), shown);
    let hidden = store.show_character(&ann, &uugh.id, false).unwrap();
    assert_eq!(hidden.unwrap(), changed);
    assert_eq!(store.show_character(&ann, "no-such", true).unwrap(), None);

    // One attribute written, what its player writes, by its owner alone:
    // the rest stays as it was, and so does whether it is checked.
    let noted = Character {
        checked: Some("0.1.0".into()),
        ..character("mysystem", "Noted")
    };
    store.add_character(&ann, &noted).unwrap();
    let note = Value::String("Owes Brannoc.".into());
    let written = store.write_character_attribute(&bob, &noted.id, "NOTES", &note, 10);
    assert_eq!(written.unwrap(), None);
    let written = store
        .write_character_attribute(&ann, &noted.id, "NOTES", &note, 10)
        .unwrap()
        .unwrap();
    let mut expected = noted.clone();
    expected.attributes.insert("NOTES".into(), note.clone());
    expected.updated = 10;
    assert_eq!(written, expected);
    assert_eq!(store.character(&ann, &noted.id).unwrap().unwrap(), written);
    let missing = store.write_character_attribute(&ann, "no-such", "NOTES", &note, 10);
    assert_eq!(missing.unwrap(), None);
    assert!(store.remove_character(&ann, &noted.id).unwrap());

    // By system, then name, comparing bytes: upper case before lower.
    let others = [
        character("zork", "Adam"),
        character("mysystem", "zed"),
        character("mysystem", "Zed"),
        character("mysystem", "alf"),
    ];
    for c in &others {
        store.add_character(&ann, c).unwrap();
    }
    let order: Vec<(String, String)> = store
        .characters(&ann)
        .unwrap()
        .into_iter()
        .map(|c| (c.system, c.name))
        .collect();
    let pair = |s: &str, n: &str| (s.to_string(), n.to_string());
    assert_eq!(
        order,
        [
            pair("mysystem", "Zed"),
            pair("mysystem", "alf"),
            pair("mysystem", "zed"),
            pair("uugh", "Uugh Big"),
            pair("zork", "Adam"),
        ]
    );

    assert!(store.remove_character(&ann, &uugh.id).unwrap());
    assert!(!store.remove_character(&ann, &uugh.id).unwrap());
    assert_eq!(store.character(&ann, &uugh.id).unwrap(), None);

    // Saving a user again changes them, and leaves their characters alone.
    let again = UserRecord {
        id: ann.clone(),
        email: Some("new@example.org".into()),
        name: None,
    };
    store.save_user(&again, 2).unwrap();
    assert_eq!(store.characters(&ann).unwrap().len(), 4);

    // A character needs a user.
    let orphan = character("uugh", "Nobody's");
    assert!(store.add_character(&fresh("no-user"), &orphan).is_err());
}

#[test]
fn memory_users_keep_their_promises() {
    exercise(&MemoryUsers::new());
}

#[test]
fn memory_users_are_recorded() {
    let store = MemoryUsers::new();
    let id = user(&store);
    assert_eq!(store.user(&id).unwrap().name.as_deref(), Some("Ann"));
}

/// What every store must do with members. Worlds are named by `fresh`, as a
/// database can hold those of earlier runs.
fn exercise_members(store: &dyn UserStore) {
    let (ann, bob) = (user(store), user(store));
    let world = fresh("world");
    let other = fresh("world");

    assert_eq!(store.member_role(&world, &ann).unwrap(), None);
    assert!(!store.joined_world(&ann).unwrap());
    assert!(!store.joined_world("nobody").unwrap());
    assert!(
        store
            .add_member(&world, "nobody", Role::Player, false)
            .is_err()
    );
    let gm = store.add_member(&world, &ann, Role::Gm, true).unwrap();
    assert_eq!(gm, Role::Gm);
    assert!(store.joined_world(&ann).unwrap());
    assert!(!store.joined_world(&bob).unwrap());
    let player = store.add_member(&world, &bob, Role::Player, false).unwrap();
    assert!(store.joined_world(&bob).unwrap());
    assert_eq!(player, Role::Player);
    store.add_member(&other, &ann, Role::Player, false).unwrap();

    // Nobody loses a role or being the creator; the player can rise.
    let kept = store.add_member(&world, &ann, Role::Player, false).unwrap();
    assert_eq!(kept, Role::Gm);
    let raised = store.add_member(&other, &ann, Role::Gm, false).unwrap();
    assert_eq!(raised, Role::Gm);

    let mut worlds: Vec<_> = store.worlds_of(&ann).unwrap();
    assert_eq!(worlds.len(), 2);
    assert!(worlds[0].id < worlds[1].id);
    worlds.retain(|w| w.id == world);
    assert_eq!(worlds[0].role, Role::Gm);

    let members = store.members(&world).unwrap();
    assert_eq!(members.len(), 2);
    assert!(members[0].id < members[1].id);
    let first = members.iter().find(|m| m.id == ann).unwrap();
    assert!(first.creator);
    assert_eq!(first.email.as_deref(), Some("ann@example.org"));
    assert_eq!(first.name.as_deref(), Some("Ann"));

    // A seat has one holder, and a holder one seat.
    assert!(store.claim_seat(&world, &ann, "uugh").unwrap());
    assert!(!store.claim_seat(&world, &bob, "uugh").unwrap());
    assert!(store.claim_seat(&world, &bob, "ugga").unwrap());
    assert!(store.claim_seat(&world, &bob, "ogg").unwrap());
    assert!(
        store.claim_seat(&world, &ann, "ugga").unwrap(),
        "it is free again"
    );
    assert!(!store.claim_seat(&world, "nobody", "ogg").unwrap());
    assert!(
        store.claim_seat(&other, &ann, "ugga").unwrap(),
        "worlds are apart"
    );
    let seat_of = |id: &str| {
        let members = store.members(&world).unwrap();
        members.into_iter().find(|m| m.id == id).unwrap().character
    };
    assert_eq!(seat_of(&ann).as_deref(), Some("ugga"));
    assert!(store.free_seat(&world, "ugga").unwrap());
    assert!(!store.free_seat(&world, "ugga").unwrap());
    assert_eq!(seat_of(&ann), None);
    assert_eq!(seat_of(&bob).as_deref(), Some("ogg"));

    // Replacing the tokens turns out all but the creator, and takes back
    // the invitations with them, so nobody keeps a way in.
    let invite = Invite {
        id: fresh("invite"),
        role: Role::Player,
        expires: 100,
        seat: None,
    };
    store.add_invite(&world, &invite, &fresh("code")).unwrap();
    store.keep_creator(&world).unwrap();
    assert_eq!(store.member_role(&world, &bob).unwrap(), None);
    assert!(store.joined_world(&bob).unwrap(), "kept after leaving");
    assert_eq!(store.member_role(&world, &ann).unwrap(), Some(Role::Gm));
    assert_eq!(store.invites(&world, 1).unwrap(), []);

    assert!(store.remove_member(&other, &ann).unwrap());
    assert!(!store.remove_member(&other, &ann).unwrap());
    store.add_invite(&world, &invite, &fresh("code")).unwrap();
    store.forget_world(&world).unwrap();
    assert_eq!(store.members(&world).unwrap(), []);
    assert_eq!(store.invites(&world, 1).unwrap(), [], "forgotten with it");
}

/// What every store must do with invitations.
fn exercise_invites(store: &dyn UserStore) {
    let (world, other) = (fresh("world"), fresh("world"));
    let ann = user(store);
    let invite = |id: &str, role, expires| Invite {
        id: format!("{world}-{id}"),
        role,
        expires,
        seat: None,
    };
    let first = invite("a", Role::Player, 100);
    let code = fresh("code");
    store.add_invite(&world, &first, &code).unwrap();
    store
        .add_invite(&world, &invite("b", Role::Gm, 200), &fresh("code"))
        .unwrap();

    assert_eq!(store.invites(&world, 1).unwrap().len(), 2);
    assert_eq!(
        store.invites(&world, 100).unwrap().len(),
        1,
        "one has run out"
    );
    assert_eq!(store.invites(&other, 1).unwrap(), []);

    assert_eq!(
        store.join_by_invite(&other, &ann, &code, 1).unwrap(),
        None,
        "another world's"
    );
    assert_eq!(
        store.join_by_invite(&world, &ann, &code, 100).unwrap(),
        None,
        "it ran out"
    );
    assert_eq!(
        store.join_by_invite(&world, &ann, "wrong", 1).unwrap(),
        None
    );
    assert_eq!(store.member_role(&world, &ann).unwrap(), None);

    // Joining fails for someone who is not a user, and the invitation is
    // not used up by it.
    let nobody = fresh("user");
    assert!(store.join_by_invite(&world, &nobody, &code, 1).is_err());
    assert_eq!(store.member_role(&world, &nobody).unwrap(), None);
    assert_eq!(
        store.join_by_invite(&world, &ann, &code, 1).unwrap(),
        Some(Role::Player)
    );
    assert_eq!(store.member_role(&world, &ann).unwrap(), Some(Role::Player));
    assert_eq!(
        store.join_by_invite(&world, &ann, &code, 1).unwrap(),
        None,
        "it works once"
    );

    let last = invite("c", Role::Player, 300);
    let code = fresh("code");
    store.add_invite(&world, &last, &code).unwrap();
    assert!(!store.remove_invite(&other, &last.id).unwrap());
    assert!(store.remove_invite(&world, &last.id).unwrap());
    assert_eq!(store.join_by_invite(&world, &ann, &code, 1).unwrap(), None);

    // What a code gives is known before it is used
    let code = fresh("code");
    store
        .add_invite(&world, &invite("d", Role::Gm, 300), &code)
        .unwrap();
    assert_eq!(
        store.invitation(&code, 1).unwrap(),
        Some((world.clone(), Role::Gm, None))
    );
    // An invitation may name the seat it is for, which is told with it and
    // listed, and is kept as it is
    let named = Invite {
        seat: Some("ogg".into()),
        ..invite("named", Role::Player, 300)
    };
    let seat_code = fresh("code");
    store.add_invite(&world, &named, &seat_code).unwrap();
    assert_eq!(
        store.invitation(&seat_code, 1).unwrap(),
        Some((world.clone(), Role::Player, Some("ogg".into())))
    );
    assert!(store.invites(&world, 1).unwrap().contains(&named));
    assert_eq!(store.invitation(&code, 300).unwrap(), None, "run out");
    assert_eq!(store.invitation("wrong", 1).unwrap(), None);

    // Someone made GM gives up their seat as they join, with whoever is
    // seated in it, at once; a player joining keeps theirs.
    let bob = user(store);
    store.add_member(&world, &bob, Role::Player, false).unwrap();
    assert!(store.claim_seat(&world, &bob, "ogg").unwrap());
    let grok = character("uugh", "Grok");
    store.add_character(&bob, &grok).unwrap();
    let mut seated = placement(&grok.id, &bob, &world, "ogg");
    assert!(store.place_character(&seated).unwrap());
    assert!(store.seat_placement(&grok.id, 1).unwrap());
    seated.seated = true;
    let player = fresh("code");
    store
        .add_invite(&world, &invite("e", Role::Player, 300), &player)
        .unwrap();
    assert_eq!(
        store.join_by_invite(&world, &bob, &player, 1).unwrap(),
        Some(Role::Player)
    );
    assert_eq!(store.placement(&grok.id).unwrap(), Some(seated));
    assert_eq!(
        store.join_by_invite(&world, &bob, &code, 1).unwrap(),
        Some(Role::Gm)
    );
    let held = store.members(&world).unwrap();
    let held = held.into_iter().find(|m| m.id == bob).unwrap();
    assert_eq!(held.character, None);
    assert_eq!(store.placement(&grok.id).unwrap(), None);

    store.keep_creator(&world).unwrap();
    assert_eq!(store.invites(&world, 1).unwrap(), []);
}

fn placement(character: &str, owner: &str, world: &str, seat: &str) -> Placement {
    Placement {
        character: character.into(),
        owner: owner.into(),
        world: world.into(),
        seat: seat.into(),
        seated: false,
        chapter: 1,
    }
}

fn exercise_placements(store: &dyn UserStore) {
    let (ann, bob) = (user(store), user(store));
    let (world, other) = (fresh("world"), fresh("world"));
    let own = |owner: &str, name: &str| {
        let made = character("uugh", name);
        store.add_character(owner, &made).unwrap();
        made.id
    };
    let (grok, ook) = (own(&ann, "Grok"), own(&bob, "Ook"));
    for (who, seat) in [(&ann, "uugh"), (&bob, "ugga")] {
        store.add_member(&world, who, Role::Player, false).unwrap();
        store.claim_seat(&world, who, seat).unwrap();
    }

    // One world at a time.
    let offered = placement(&grok, &ann, &world, "uugh");
    assert!(store.place_character(&offered).unwrap());
    let elsewhere = placement(&grok, &ann, &other, "uugh");
    assert!(!store.place_character(&elsewhere).unwrap());
    assert_eq!(store.placement(&grok).unwrap().unwrap(), offered);

    // One character to a seat, once seated. Two may be offered for it.
    let rival = placement(&ook, &bob, &world, "uugh");
    assert!(store.place_character(&rival).unwrap());
    assert_eq!(store.placements(&world).unwrap().len(), 2);
    // Each with its character, in the same order, in one read.
    let placed = store.placed_characters(&world).unwrap();
    let wanted: Vec<_> = store
        .placements(&world)
        .unwrap()
        .into_iter()
        .map(|p| {
            let c = store.character(&p.owner, &p.character).unwrap().unwrap();
            (p, c)
        })
        .collect();
    assert_eq!(placed.len(), 2);
    assert_eq!(placed, wanted);
    assert!(store.seat_placement(&grok, 2).unwrap());
    assert!(!store.seat_placement(&ook, 2).unwrap());
    let seated = store.placement(&grok).unwrap().unwrap();
    assert_eq!((seated.seated, seated.chapter), (true, 2));
    assert_eq!(store.placements_of(&ann).unwrap(), [seated]);
    assert!(!store.withdraw_offer(&other, &ook).unwrap(), "not there");
    assert!(store.withdraw_offer(&world, &ook).unwrap());
    assert!(!store.withdraw_offer(&world, &ook).unwrap());
    assert!(
        !store.withdraw_offer(&world, &grok).unwrap(),
        "a seated character is taken back, not withdrawn"
    );
    assert!(store.placement(&grok).unwrap().is_some());

    // Only a member places, and removing one cannot leave an offer behind.
    let stranger = user(store);
    let theirs = own(&stranger, "Aag");
    assert!(
        !store
            .place_character(&placement(&theirs, &stranger, &world, "ogg"))
            .unwrap()
    );
    assert_eq!(store.placement(&theirs).unwrap(), None);

    // Freeing the seat releases who is in it, and not a waiting offer.
    let waiting = placement(&ook, &bob, &world, "uugh");
    assert!(store.place_character(&waiting).unwrap());
    store.free_seat(&world, "uugh").unwrap();
    assert_eq!(store.placement(&grok).unwrap(), None);
    assert_eq!(store.placement(&ook).unwrap(), Some(waiting));

    // Leaving, being turned out, and the world going all release too.
    assert!(store.remove_member(&world, &bob).unwrap());
    assert_eq!(store.placement(&ook).unwrap(), None);

    store.add_member(&world, &bob, Role::Player, false).unwrap();
    store.add_member(&world, &ann, Role::Gm, true).unwrap();
    assert!(
        store
            .place_character(&placement(&ook, &bob, &world, "a"))
            .unwrap()
    );
    assert!(
        store
            .place_character(&placement(&grok, &ann, &world, "b"))
            .unwrap()
    );
    store.keep_creator(&world).unwrap();
    assert_eq!(store.placement(&ook).unwrap(), None);
    assert!(store.placement(&grok).unwrap().is_some());
    store.forget_world(&world).unwrap();
    assert_eq!(store.placement(&grok).unwrap(), None);

    // Taking back replaces what is stored, and gives up the place and seat.
    store.add_member(&world, &ann, Role::Player, false).unwrap();
    store.add_member(&world, &bob, Role::Player, false).unwrap();
    store.claim_seat(&world, &ann, "uugh").unwrap();
    assert!(store.place_character(&offered).unwrap());
    let changed = TakenBack {
        name: "Grok the Big".into(),
        attributes: BTreeMap::from([("THROW".to_string(), Value::whole(41))]),
        system_version: "2.0.0".into(),
        items: Vec::new(),
        made_from: None,
        edits: Vec::new(),
        portrait: charming_rpg_storage::PortraitBack::Unchanged,
    };
    assert_eq!(
        store.take_back(&offered, &changed, 9).unwrap(),
        None,
        "not seated"
    );
    assert!(store.seat_placement(&grok, 1).unwrap());
    // Nothing of it is written in the library while it is in a world
    let note = Value::String("Here".into());
    let written = store.write_character_attribute(&ann, &grok, "NOTES", &note, 9);
    assert_eq!(written.unwrap(), None, "placed");
    // Shown to the GMs while in a world, and still once it is back
    assert!(store.show_character(&ann, &grok, true).unwrap().is_some());
    let back = store.take_back(&offered, &changed, 9).unwrap().unwrap();
    assert_eq!(back.name, "Grok the Big");
    assert!(back.shown_to_gms);
    // Edits made from now on are made since it last played
    assert_eq!(back.edits_played, back.edits.len() as u64);
    assert!(back.edits_since_played().is_empty());
    assert_eq!(back.attributes, changed.attributes);
    assert_eq!((back.system_version.as_str(), back.updated), ("2.0.0", 9));
    assert_eq!(store.placement(&grok).unwrap(), None);
    assert!(
        store.claim_seat(&world, &bob, "uugh").unwrap(),
        "the seat is free"
    );
    assert_eq!(
        store.take_back(&offered, &changed, 9).unwrap(),
        None,
        "only once"
    );

    // Taking back gives up the owner's seat, and nobody else's: here Ann has
    // moved on to another seat and Bob holds the one Grok is in.
    store.free_seat(&world, "uugh").unwrap();
    assert!(store.claim_seat(&world, &ann, "uugh").unwrap());
    assert!(store.place_character(&offered).unwrap());
    assert!(store.seat_placement(&grok, 1).unwrap());
    assert!(store.claim_seat(&world, &ann, "ugga").unwrap());
    assert!(store.claim_seat(&world, &bob, "uugh").unwrap());
    assert!(store.take_back(&offered, &changed, 9).unwrap().is_some());
    let holds = |who: &str| {
        let members = store.members(&world).unwrap();
        members.into_iter().find(|m| m.id == who).unwrap().character
    };
    assert_eq!(holds(&bob).as_deref(), Some("uugh"));
    assert_eq!(holds(&ann).as_deref(), Some("ugga"));
    store.free_seat(&world, "uugh").unwrap();

    // A character placed in a world is neither changed nor removed: the
    // check is in the write, so a placing cannot come between them.
    assert!(store.place_character(&offered).unwrap());
    let attributes = BTreeMap::new();
    let changed = store.update_character(&ann, &grok, "Grok Again", &attributes, 10);
    assert_eq!(changed.unwrap(), None);
    assert!(!store.remove_character(&ann, &grok).unwrap());
    let kept = store.character(&ann, &grok).unwrap().unwrap();
    assert_eq!(kept.name, "Grok the Big");
    assert_eq!(store.placement(&grok).unwrap(), Some(offered));
    assert!(store.withdraw_offer(&world, &grok).unwrap());
    assert!(store.remove_character(&ann, &grok).unwrap());
}

/// Designs: kept by their owner alone, saved from the revision they are at,
/// and their versions, the newest `DESIGN_VERSIONS_KEPT` (see Designs in
/// MVP44.md).
fn exercise_designs(store: &dyn UserStore) {
    let ann = user(store);
    let bob = user(store);
    // Another run's, or process's, is not this one's to find taken
    let crypt = fresh("crypt");
    let crypt_two = format!("{crypt}_two");
    let files = BTreeMap::from([(
        "scenario.charmrpg".to_string(),
        "scenario \"crypt\" {}\n".to_string(),
    )]);
    let design = Design {
        id: fresh("design"),
        name: "The Cellar".into(),
        system: "mysystem".into(),
        revision: 1,
        files: files.clone(),
        created: 10,
        updated: 10,
    };
    store.add_design(&ann, &design).unwrap();
    assert_eq!(
        store.design(&ann, &design.id).unwrap(),
        Some(design.clone())
    );
    let listed = store.designs(&ann).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].name.as_str(), listed[0].files),
        ("The Cellar", 1)
    );
    // Another user cannot reach it
    assert_eq!(store.design(&bob, &design.id).unwrap(), None);
    assert!(store.designs(&bob).unwrap().is_empty());
    assert_eq!(
        store
            .save_design(&bob, &design.id, 1, &files, &BTreeMap::new(), 11)
            .unwrap(),
        None
    );

    // A save from the revision it is at makes the next
    let mut more = files.clone();
    more.insert("monsters.csv".into(), "id,name\nwight,Wight\n".into());
    let changed = vec!["monsters.csv".to_string()];
    let lines = charming_rpg_storage::lines_changed(&files, &more, &changed);
    assert_eq!(
        lines["monsters.csv"],
        charming_rpg_storage::Lines {
            added: 2,
            removed: 0
        }
    );
    assert_eq!(
        store
            .save_design(&ann, &design.id, 1, &more, &lines, 20)
            .unwrap(),
        Some(2)
    );
    // One from an old revision is refused, and changes nothing
    assert_eq!(
        store
            .save_design(&ann, &design.id, 1, &files, &BTreeMap::new(), 21)
            .unwrap(),
        None
    );
    let now = store.design(&ann, &design.id).unwrap().unwrap();
    assert_eq!(
        (now.revision, now.files, now.updated),
        (2, more.clone(), 20)
    );

    // Versions, newest first, and one with its files
    let versions = store.design_versions(&ann, &design.id).unwrap();
    let kept: Vec<(u64, Vec<String>)> = versions
        .iter()
        .map(|v| (v.revision, v.changed.clone()))
        .collect();
    assert_eq!(
        kept,
        [(2, changed), (1, vec!["scenario.charmrpg".to_string()])]
    );
    assert!(versions[0].files.is_empty());
    // Each with the lines it changed: the first, all its own
    assert_eq!(versions[0].lines, lines);
    assert_eq!(versions[1].lines["scenario.charmrpg"].removed, 0);
    assert!(versions[1].lines["scenario.charmrpg"].added > 0);
    assert_eq!(
        store
            .design_version(&ann, &design.id, 1)
            .unwrap()
            .unwrap()
            .files,
        files
    );
    assert_eq!(store.design_version(&bob, &design.id, 1).unwrap(), None);

    // A version is named by its owner alone, and the name taken off
    assert!(
        !store
            .name_design_version(&bob, &design.id, 2, Some("Wight added"))
            .unwrap()
    );
    assert!(
        !store
            .name_design_version(&ann, &design.id, 9, Some("Nothing"))
            .unwrap()
    );
    assert!(
        store
            .name_design_version(&ann, &design.id, 1, Some("Scratch"))
            .unwrap()
    );
    assert!(
        store
            .name_design_version(&ann, &design.id, 1, None)
            .unwrap()
    );
    assert_eq!(
        store.design_versions(&ann, &design.id).unwrap()[1].name,
        None
    );
    assert!(
        store
            .name_design_version(&ann, &design.id, 2, Some("Wight added"))
            .unwrap()
    );
    assert_eq!(
        store
            .design_version(&ann, &design.id, 2)
            .unwrap()
            .unwrap()
            .name
            .as_deref(),
        Some("Wight added")
    );

    // Only the newest are kept, and those with names
    for revision in 2..DESIGN_VERSIONS_KEPT + 5 {
        store
            .save_design(&ann, &design.id, revision, &more, &lines, 30)
            .unwrap()
            .unwrap();
    }
    let versions = store.design_versions(&ann, &design.id).unwrap();
    assert_eq!(versions.len() as u64, DESIGN_VERSIONS_KEPT + 1);
    assert_eq!(versions[0].revision, DESIGN_VERSIONS_KEPT + 5);
    let last = versions.last().unwrap();
    assert_eq!(
        (last.revision, last.name.as_deref()),
        (2, Some("Wight added"))
    );

    // Worlds made from it, by when they were made, until one is removed
    let (first, second) = (fresh("world"), fresh("world"));
    store
        .add_design_world(&ann, &design.id, &second, 20, TestKind::Draw)
        .unwrap();
    store
        .add_design_world(&ann, &design.id, &first, 15, TestKind::Play)
        .unwrap();
    let tests = store.design_worlds(&ann).unwrap();
    let names: Vec<&str> = tests.iter().map(|t| t.world.as_str()).collect();
    assert_eq!(names, [first.as_str(), second.as_str()]);
    assert_eq!(tests[0].name, "The Cellar");
    // Each says what it was made for
    let kinds: Vec<TestKind> = tests.iter().map(|t| t.kind).collect();
    assert_eq!(kinds, [TestKind::Play, TestKind::Draw]);
    assert!(store.design_worlds(&bob).unwrap().is_empty());
    store.forget_world(&first).unwrap();
    assert_eq!(store.design_worlds(&ann).unwrap().len(), 1);

    // A lineage, as its archives carry, by which it is found again
    let lineage = "6f1c0e8a9d2b47e3a5c4f0b1d2e3a4b5";
    assert_eq!(store.design_lineage(&ann, &design.id).unwrap(), None);
    assert!(!store.set_design_lineage(&bob, &design.id, lineage).unwrap());
    assert!(store.set_design_lineage(&ann, &design.id, lineage).unwrap());
    assert_eq!(
        store.design_lineage(&ann, &design.id).unwrap().as_deref(),
        Some(lineage)
    );
    assert_eq!(
        store.design_of_lineage(&ann, lineage).unwrap(),
        Some(design.id.clone())
    );
    assert_eq!(store.design_of_lineage(&bob, lineage).unwrap(), None);

    // Published as a scenario, by its id, with its files as they were;
    // one id for one design, whoever's
    assert!(store.published(&ann).unwrap().is_empty());
    assert_eq!(
        store
            .publish_design(&bob, &design.id, 3, &crypt, &files)
            .unwrap(),
        Publishing::NoDesign
    );
    assert_eq!(
        store
            .publish_design(&ann, &design.id, 3, &crypt, &files)
            .unwrap(),
        Publishing::Published
    );
    let published = store.published_as(&crypt).unwrap().unwrap();
    assert_eq!(
        (
            published.owner.as_str(),
            published.revision,
            published.name.as_str()
        ),
        (ann.as_str(), 3, "The Cellar")
    );
    assert_eq!(published.files, files);
    assert_eq!(
        store.published(&ann).unwrap(),
        std::slice::from_ref(&published)
    );
    let other = Design {
        id: fresh("design"),
        ..design.clone()
    };
    store.add_design(&bob, &other).unwrap();
    assert_eq!(
        store
            .publish_design(&bob, &other.id, 1, &crypt, &files)
            .unwrap(),
        Publishing::Taken
    );
    assert_eq!(
        store
            .publish_design(&bob, &other.id, 1, &crypt_two, &files)
            .unwrap(),
        Publishing::Published
    );
    // Again, in place of what it published before
    assert_eq!(
        store
            .publish_design(&ann, &design.id, 4, &crypt, &files)
            .unwrap(),
        Publishing::Published
    );
    assert_eq!(store.published_as(&crypt).unwrap().unwrap().revision, 4);
    assert!(store.unpublish_design(&bob, &other.id).unwrap());
    assert!(!store.unpublish_design(&bob, &other.id).unwrap());
    assert_eq!(store.published_as(&crypt_two).unwrap(), None);
    assert!(store.remove_design(&bob, &other.id).unwrap());

    // The party it is measured against, kept by its owner alone
    assert_eq!(store.design_party(&ann, &design.id).unwrap(), None);
    let party = serde_json::json!({ "of": "stand_in", "count": 4 });
    assert!(!store.set_design_party(&bob, &design.id, &party).unwrap());
    assert!(store.set_design_party(&ann, &design.id, &party).unwrap());
    assert_eq!(store.design_party(&ann, &design.id).unwrap(), Some(party));
    assert_eq!(store.design_party(&bob, &design.id).unwrap(), None);

    assert!(!store.remove_design(&bob, &design.id).unwrap());
    assert!(store.remove_design(&ann, &design.id).unwrap());
    assert_eq!(store.design_party(&ann, &design.id).unwrap(), None);
    // Removing the design forgets its worlds
    assert!(store.design_worlds(&ann).unwrap().is_empty());
    assert_eq!(store.design(&ann, &design.id).unwrap(), None);
    assert!(store.design_versions(&ann, &design.id).unwrap().is_empty());
    // What it published goes with it
    assert_eq!(store.published_as(&crypt).unwrap(), None);
    assert_eq!(store.design_of_lineage(&ann, lineage).unwrap(), None);
    // For good: a design made again with its id has none of them. The
    // memory store kept them, hidden, and they came back
    store.add_design(&ann, &design).unwrap();
    assert!(store.design_worlds(&ann).unwrap().is_empty());
}

fn exercise_pools(store: &dyn UserStore) {
    let ann = user(store);
    let bob = user(store);
    let pool = |name: &str, system: &str| SavedPool {
        id: fresh("pool"),
        system: system.into(),
        name: name.into(),
        dice: "2d20kh1".into(),
        created: 5,
    };
    let (b, a, c) = (
        pool("Bite", "mysystem"),
        pool("Arrows", "mysystem"),
        pool("Stone", "uugh"),
    );
    for p in [&c, &b, &a] {
        store.add_pool(&ann, p).unwrap();
    }
    // By game system, then name.
    let names: Vec<String> = store
        .pools(&ann)
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(names, ["Arrows", "Bite", "Stone"]);
    assert_eq!(store.pools(&ann).unwrap()[0], a);
    assert!(store.pools(&bob).unwrap().is_empty());
    assert!(!store.rename_pool(&bob, &a.id, "Mine").unwrap());
    assert!(store.rename_pool(&ann, &a.id, "Volley").unwrap());
    assert_eq!(store.pools(&ann).unwrap()[1].name, "Volley");
    assert!(!store.remove_pool(&bob, &b.id).unwrap());
    assert!(store.remove_pool(&ann, &b.id).unwrap());
    assert_eq!(store.pools(&ann).unwrap().len(), 2);
}

/// Each user's pictures and sounds, their own alone (see A library of your
/// own in Assets in a world in docs/server/api-server.md).
fn exercise_library(store: &dyn UserStore) {
    let ann = user(store);
    let bob = user(store);
    let asset = |label: &str, created: u64, hash: char| charming_rpg_storage::LibraryAsset {
        id: fresh("asset"),
        hash: hash.to_string().repeat(64),
        kind: "picture".into(),
        media: "image/png".into(),
        width: Some(800),
        height: Some(600),
        length_ms: None,
        size: 1000,
        label: label.into(),
        description: String::new(),
        licence: String::new(),
        credit: String::new(),
        link: Some("https://example.org/fen.png".into()),
        fetched: Some(created),
        problem: None,
        created,
    };
    let (fen, bell) = (asset("Fen", 5, 'a'), asset("Bell", 9, 'b'));
    store.add_library_asset(&ann, &fen).unwrap();
    store.add_library_asset(&ann, &bell).unwrap();
    // The newest first
    let labels: Vec<String> = store
        .library_assets(&ann)
        .unwrap()
        .into_iter()
        .map(|a| a.label)
        .collect();
    assert_eq!(labels, ["Bell", "Fen"]);
    assert_eq!(
        store.library_asset(&ann, &fen.id).unwrap(),
        Some(fen.clone())
    );
    assert_eq!(store.library_asset(&bob, &fen.id).unwrap(), None);
    assert_eq!(store.library_held(&ann).unwrap(), (2, 2000));
    assert_eq!(store.library_held(&bob).unwrap(), (0, 0));

    let mut changed = fen.clone();
    changed.label = "The fen".into();
    changed.problem = Some("the site answered 404, not the file".into());
    assert!(!store.change_library_asset(&bob, &changed).unwrap());
    assert!(store.change_library_asset(&ann, &changed).unwrap());
    assert_eq!(store.library_asset(&ann, &fen.id).unwrap(), Some(changed));
    assert!(store.library_hashes().unwrap().contains(&"a".repeat(64)));

    assert!(!store.remove_library_asset(&bob, &bell.id).unwrap());
    assert!(store.remove_library_asset(&ann, &bell.id).unwrap());
    assert_eq!(store.library_held(&ann).unwrap(), (1, 1000));
}

/// A library character's portrait: one of its owner's pictures, kept with
/// it, given back by a world, and gone when the picture is removed (see A
/// character's portrait in docs/engine/characters.md).
fn exercise_portraits(store: &dyn UserStore) {
    let (ann, bob) = (user(store), user(store));
    let picture = |kind: &str| charming_rpg_storage::LibraryAsset {
        id: fresh("asset"),
        hash: "c".repeat(64),
        kind: kind.into(),
        media: "image/png".into(),
        width: Some(80),
        height: Some(80),
        length_ms: None,
        size: 100,
        label: "Sable".into(),
        description: String::new(),
        licence: String::new(),
        credit: String::new(),
        link: None,
        fetched: None,
        problem: None,
        created: 1,
    };
    let (fen, sound, bobs) = (picture("picture"), picture("sound"), picture("picture"));
    store.add_library_asset(&ann, &fen).unwrap();
    store.add_library_asset(&ann, &sound).unwrap();
    store.add_library_asset(&bob, &bobs).unwrap();
    let mut grok = character("uugh", "Grok");
    grok.portrait = Some(fen.id.clone());
    store.add_character(&ann, &grok).unwrap();
    assert_eq!(
        store.character(&ann, &grok.id).unwrap().unwrap().portrait,
        Some(fen.id.clone()),
        "made with it"
    );
    let mut plain = character("uugh", "Ook");
    plain.portrait = None;
    store.add_character(&ann, &plain).unwrap();

    // Given one of the owner's pictures, and no one else's, nor a sound
    let set =
        |id: &str, portrait: Option<&str>| store.set_character_portrait(&ann, id, portrait, 7);
    let made = set(&plain.id, Some(&fen.id)).unwrap().unwrap();
    assert_eq!(
        (made.portrait.as_deref(), made.updated),
        (Some(fen.id.as_str()), 7)
    );
    assert_eq!(set(&plain.id, Some(&bobs.id)).unwrap(), None, "bob's");
    assert_eq!(set(&plain.id, Some(&sound.id)).unwrap(), None, "a sound");
    assert_eq!(set(&plain.id, Some("nothing")).unwrap(), None, "none");
    assert_eq!(set("nobody", None).unwrap(), None);
    // One of the game's own, `art:` and a file's name, is no library picture
    let game_own = set(&plain.id, Some("art:rope.webp")).unwrap().unwrap();
    assert_eq!(game_own.portrait.as_deref(), Some("art:rope.webp"));
    assert_eq!(set("nobody", Some("art:rope.webp")).unwrap(), None);
    assert_eq!(set(&plain.id, None).unwrap().unwrap().portrait, None);

    // Placed in a world, a library character's portrait is not changed
    let world = fresh("world");
    store.add_member(&world, &ann, Role::Player, false).unwrap();
    assert!(store.claim_seat(&world, &ann, "uugh").unwrap());
    let offered = placement(&grok.id, &ann, &world, "uugh");
    assert!(store.place_character(&offered).unwrap());
    assert_eq!(set(&grok.id, None).unwrap(), None, "placed");
    assert!(store.seat_placement(&grok.id, 1).unwrap());

    // It comes back with the world's portrait, or the library's own if the
    // world could not say
    let back = |portrait: charming_rpg_storage::PortraitBack| TakenBack {
        name: "Grok".into(),
        attributes: BTreeMap::new(),
        system_version: "0.1.0".into(),
        items: Vec::new(),
        made_from: None,
        edits: Vec::new(),
        portrait,
    };
    let kept = store
        .take_back(
            &offered,
            &back(charming_rpg_storage::PortraitBack::Unchanged),
            9,
        )
        .unwrap()
        .unwrap();
    assert_eq!(kept.portrait, Some(fen.id.clone()));
    let seat_again = || {
        store.free_seat(&world, "uugh").unwrap();
        assert!(store.claim_seat(&world, &ann, "uugh").unwrap());
        assert!(store.place_character(&offered).unwrap());
        assert!(store.seat_placement(&grok.id, 1).unwrap());
    };
    seat_again();
    let other = picture("picture");
    store.add_library_asset(&ann, &other).unwrap();
    let kept = store
        .take_back(
            &offered,
            &back(charming_rpg_storage::PortraitBack::Is(Some(
                other.id.clone(),
            ))),
            9,
        )
        .unwrap()
        .unwrap();
    assert_eq!(kept.portrait, Some(other.id.clone()));
    seat_again();
    let kept = store
        .take_back(
            &offered,
            &back(charming_rpg_storage::PortraitBack::Is(None)),
            9,
        )
        .unwrap()
        .unwrap();
    assert_eq!(kept.portrait, None, "the world had none");

    // Removing the picture takes it off the characters which have it, and
    // off no one else's
    assert_eq!(
        set(&grok.id, Some(&fen.id))
            .unwrap()
            .unwrap()
            .portrait
            .as_deref(),
        Some(fen.id.as_str())
    );
    set(&plain.id, Some(&other.id)).unwrap().unwrap();
    assert!(store.remove_library_asset(&ann, &fen.id).unwrap());
    let portrait = |id: &str| store.character(&ann, id).unwrap().unwrap().portrait;
    assert_eq!(portrait(&grok.id), None);
    assert_eq!(portrait(&plain.id), Some(other.id));
}

/// What the server's operators see and say of users (see The server's users
/// in docs/server/signing-in.md). The store may hold others' users, so only this run's are
/// looked at.
fn exercise_operators(store: &dyn UserStore) {
    let ann = user(store);
    let bob = fresh("user");
    let record = UserRecord {
        id: bob.clone(),
        email: Some("bob@example.org".into()),
        name: Some("Bob".into()),
    };
    store.save_user(&record, 5).unwrap();
    store.save_user(&record, 9).unwrap();
    let world = fresh("world");
    store.add_member(&world, &bob, Role::Gm, true).unwrap();
    store
        .add_character(&bob, &character("hero", "Hero"))
        .unwrap();

    let ours = |store: &dyn UserStore| {
        store
            .users()
            .unwrap()
            .into_iter()
            .filter(|u| u.id == ann || u.id == bob)
            .collect::<Vec<_>>()
    };
    let found = ours(store);
    assert_eq!(found.len(), 2);
    let b = found.iter().find(|u| u.id == bob).unwrap();
    assert_eq!((b.first_seen, b.last_seen), (5, 9));
    assert_eq!(b.email.as_deref(), Some("bob@example.org"));
    assert_eq!(
        b.worlds,
        [WorldRole {
            id: world.clone(),
            role: Role::Gm,
            seat: None,
            creator: true,
        }]
    );
    // A world a user belongs to says the seat they hold in it
    assert!(store.claim_seat(&world, &bob, "red").unwrap());
    assert_eq!(
        store.worlds_of(&bob).unwrap(),
        [WorldRole {
            id: world.clone(),
            role: Role::Gm,
            seat: Some("red".into()),
            creator: true,
        }]
    );
    assert!(store.free_seat(&world, "red").unwrap());
    assert!(!b.gm && !b.blocked);
    // In order of id, as every list is
    let ids: Vec<String> = store.users().unwrap().into_iter().map(|u| u.id).collect();
    let mut sorted = ids.clone();
    sorted.sort();
    assert_eq!(ids, sorted);

    assert!(store.set_gm(&ann, true).unwrap());
    assert!(store.set_blocked(&bob, true).unwrap());
    assert!(!store.set_gm("nobody", true).unwrap());
    let standing = store.standing().unwrap();
    assert!(standing.gms.contains(&ann) && !standing.gms.contains(&bob));
    assert!(standing.blocked.contains(&bob) && !standing.blocked.contains(&ann));
    // Signing in again changes neither
    store.save_user(&record, 12).unwrap();
    assert!(store.standing().unwrap().blocked.contains(&bob));
    assert!(store.set_blocked(&bob, false).unwrap());
    assert!(!store.standing().unwrap().blocked.contains(&bob));

    // A user's sessions ended, the latest time kept, and only for them
    assert_eq!(store.standing().unwrap().sessions_from.get(&ann), None);
    assert!(store.end_sessions(&ann, 20).unwrap());
    assert!(store.end_sessions(&ann, 15).unwrap());
    assert!(!store.end_sessions("nobody", 20).unwrap());
    let from = store.standing().unwrap().sessions_from;
    assert_eq!(from.get(&ann), Some(&20));
    assert_eq!(from.get(&bob), None);
    assert!(store.end_sessions(&ann, 30).unwrap());
    assert_eq!(store.standing().unwrap().sessions_from.get(&ann), Some(&30));

    // Removing a user takes what is theirs with them
    assert!(store.remove_user(&bob).unwrap());
    assert!(!store.remove_user(&bob).unwrap());
    assert_eq!(ours(store).len(), 1);
    assert_eq!(store.members(&world).unwrap(), []);
    assert_eq!(store.characters(&bob).unwrap(), []);

    // Acts are kept, newest first
    let act = |n: u64| charming_rpg_storage::OperatorAct {
        at: n,
        operator: Some(ann.clone()),
        operator_name: Some("ann@example.org".into()),
        act: "blocked".into(),
        subject: bob.clone(),
        said: format!("Act {n} of {ann}"),
    };
    store.record_act(&act(1)).unwrap();
    store.record_act(&act(2)).unwrap();
    let mine: Vec<_> = store
        .acts(1000)
        .unwrap()
        .into_iter()
        .filter(|a| a.said.ends_with(&ann))
        .collect();
    assert_eq!(mine, [act(2), act(1)]);
    assert_eq!(store.acts(1).unwrap().len(), 1);
}

#[test]
fn memory_users_keep_what_operators_say() {
    exercise_operators(&MemoryUsers::new());
}

/// The first sign-in page: what the operators say on it, and each user's
/// latest read, removed with them (see Reading it recorded in MVP62.md).
/// One provider's token for each user, used by one device at a time.
fn exercise_renewals(store: &dyn UserStore) {
    let given = |token: Option<&str>| RenewalTurn::Given(token.map(String::from));
    let (ann, bob) = (user(store), user(store));
    // None kept yet, and nobody else's turn is taken with hers
    assert_eq!(store.claim_renewal(&ann, 100, 130).unwrap(), given(None));
    assert_eq!(
        store.claim_renewal(&ann, 110, 140).unwrap(),
        RenewalTurn::Taken
    );
    assert_eq!(store.claim_renewal(&bob, 110, 140).unwrap(), given(None));
    // Finished, what the provider gave is the next one's
    store
        .finish_renewal(&ann, 130, None, Some("first"))
        .unwrap();
    assert_eq!(
        store.claim_renewal(&ann, 111, 141).unwrap(),
        given(Some("first"))
    );
    // Finished with nothing new, the one kept stays
    store
        .finish_renewal(&ann, 141, Some("first"), None)
        .unwrap();
    assert_eq!(
        store.claim_renewal(&ann, 112, 142).unwrap(),
        given(Some("first"))
    );
    // A turn never finished, as its server stopped, is over at its end
    assert_eq!(
        store.claim_renewal(&ann, 141, 171).unwrap(),
        RenewalTurn::Taken
    );
    assert_eq!(
        store.claim_renewal(&ann, 142, 172).unwrap(),
        given(Some("first"))
    );
    // and one finished late does not end the turn which came after it
    store
        .finish_renewal(&ann, 142, Some("first"), None)
        .unwrap();
    assert_eq!(
        store.claim_renewal(&ann, 143, 173).unwrap(),
        RenewalTurn::Taken
    );
    // Signing in meanwhile gives a token of its own, which wins
    assert!(store.keep_provider_token(&ann, "signed in").unwrap());
    store
        .finish_renewal(&ann, 172, Some("first"), Some("second"))
        .unwrap();
    assert_eq!(
        store.claim_renewal(&ann, 144, 174).unwrap(),
        given(Some("signed in"))
    );
    // So does signing out, which forgets it
    assert!(store.end_sessions(&ann, 145).unwrap());
    store
        .finish_renewal(&ann, 174, Some("signed in"), Some("third"))
        .unwrap();
    assert_eq!(store.claim_renewal(&ann, 146, 176).unwrap(), given(None));
    // Someone not recorded has nothing kept, and is never kept waiting
    assert!(!store.keep_provider_token("nobody", "a token").unwrap());
    for now in [1, 2] {
        assert_eq!(store.claim_renewal("nobody", now, 30).unwrap(), given(None));
    }
    store
        .finish_renewal("nobody", 30, None, Some("a token"))
        .unwrap();
}

/// Of many devices asking at once, one is given the turn.
fn exercise_renewals_at_once(store: &dyn UserStore) {
    let ann = user(store);
    let given = std::thread::scope(|s| {
        let asking: Vec<_> = (0..8)
            .map(|_| s.spawn(|| store.claim_renewal(&ann, 100, 130).unwrap()))
            .collect();
        asking
            .into_iter()
            .map(|a| a.join().unwrap())
            .filter(|turn| *turn != RenewalTurn::Taken)
            .count()
    });
    assert_eq!(given, 1);
}

fn exercise_welcome(store: &dyn UserStore) {
    let ann = user(store);
    let bob = user(store);
    assert_eq!(store.welcome_read(&ann).unwrap(), None);
    let summary = |id: &str| {
        store
            .users()
            .unwrap()
            .into_iter()
            .find(|u| u.id == id)
            .unwrap()
    };
    assert_eq!(summary(&ann).welcome_version, None);

    // Only the latest read is kept
    let read = |version: &str, age: Option<u8>| WelcomeRead {
        version: version.into(),
        at: 5,
        sections: BTreeMap::from([("intro".to_string(), format!("{version}-intro"))]),
        age,
    };
    assert!(store.read_welcome(&ann, &read("one", None)).unwrap());
    assert!(store.read_welcome(&ann, &read("two", Some(16))).unwrap());
    assert_eq!(
        store.welcome_read(&ann).unwrap(),
        Some(read("two", Some(16)))
    );
    assert_eq!(summary(&ann).welcome_version.as_deref(), Some("two"));
    assert_eq!(store.welcome_read(&bob).unwrap(), None);
    assert!(
        !store
            .read_welcome(&fresh("nobody"), &read("one", None))
            .unwrap()
    );

    // The operators' words replace those before, and are the same for everyone
    let words = WelcomeWords {
        words: BTreeMap::from([("own".to_string(), "Be kind.".to_string())]),
        min_age: Some(16),
        contact: Some("sam@example.org".to_string()),
    };
    let none = WelcomeWords::default();
    assert!(store.set_welcome_words(&none, &words).unwrap());
    assert_eq!(store.welcome_words().unwrap(), words);
    // A change made from what was there before another's is not kept
    let other = WelcomeWords {
        words: BTreeMap::new(),
        min_age: Some(18),
        contact: None,
    };
    assert!(!store.set_welcome_words(&none, &other).unwrap());
    assert_eq!(store.welcome_words().unwrap(), words);
    assert!(store.set_welcome_words(&words, &none).unwrap());
    assert_eq!(store.welcome_words().unwrap(), none);

    // Removed with the user
    assert!(store.remove_user(&ann).unwrap());
    assert_eq!(store.welcome_read(&ann).unwrap(), None);
}

/// A user's request to have their account removed (see Asking the operator
/// to remove an account in docs/server/signing-in.md): asked once however
/// often, turned down only while it waits, taken back, and gone with them.
fn exercise_removal_requests(store: &dyn UserStore) {
    let (ann, bob) = (user(store), user(store));
    let asked = |id: &str| {
        store
            .users()
            .unwrap()
            .into_iter()
            .find(|u| u.id == id)
            .unwrap()
            .removal_asked
    };
    assert_eq!(store.removal_ask(&ann).unwrap(), RemovalAsk::default());
    assert_eq!(asked(&ann), None);
    // Asking twice keeps the one request, as it was first asked
    assert!(store.ask_removal(&ann, 100).unwrap());
    assert!(store.ask_removal(&ann, 200).unwrap());
    assert_eq!(
        store.removal_ask(&ann).unwrap(),
        RemovalAsk {
            asked: Some(100),
            turned_down: None
        }
    );
    assert_eq!(asked(&ann), Some(100));
    // It is the user's own, not another's
    assert_eq!(store.removal_ask(&bob).unwrap(), RemovalAsk::default());
    assert_eq!(asked(&bob), None);
    // Turned down, it no longer waits, and cannot be turned down again
    assert!(store.turn_down_removal(&ann, 300).unwrap());
    assert!(!store.turn_down_removal(&ann, 400).unwrap());
    assert!(!store.turn_down_removal(&bob, 400).unwrap());
    assert_eq!(
        store.removal_ask(&ann).unwrap(),
        RemovalAsk {
            asked: None,
            turned_down: Some(300)
        }
    );
    assert_eq!(asked(&ann), None);
    // Asking again is a new request, and clears the answer
    assert!(store.ask_removal(&ann, 500).unwrap());
    assert_eq!(
        store.removal_ask(&ann).unwrap(),
        RemovalAsk {
            asked: Some(500),
            turned_down: None
        }
    );
    // Taken back
    assert!(store.withdraw_removal(&ann).unwrap());
    assert_eq!(store.removal_ask(&ann).unwrap(), RemovalAsk::default());
    // Nobody there to ask for
    assert!(!store.ask_removal(&fresh("nobody"), 1).unwrap());
    assert!(!store.withdraw_removal(&fresh("nobody")).unwrap());
    // Removing the user clears it
    assert!(store.ask_removal(&bob, 600).unwrap());
    assert!(store.remove_user(&bob).unwrap());
    assert_eq!(store.removal_ask(&bob).unwrap(), RemovalAsk::default());
    assert!(!store.users().unwrap().iter().any(|u| u.id == bob));
}

/// Keys, a world's agreements and their signatures (see Agreements
/// recorded and signed in MVP62.md): a key removed is marked and kept, an
/// agreement retired likewise, a signature kept once each, and a user
/// removed takes theirs, counted, and a world forgotten its agreements.
fn exercise_agreements(store: &dyn UserStore) {
    let (ann, gm) = (user(store), user(store));
    let key = |id: &str, at: u64| UserKey {
        id: id.into(),
        label: "Laptop".into(),
        public_key: serde_json::json!({"kty": "EC", "crv": "P-256", "x": "x", "y": "y"}),
        added: at,
        removed: None,
    };
    let (k1, k2) = (fresh("key"), fresh("key"));
    store.add_key(&ann, &key(&k1, 10)).unwrap();
    store.add_key(&ann, &key(&k2, 20)).unwrap();
    assert!(store.remove_key(&ann, &k1, 30).unwrap());
    assert!(!store.remove_key(&ann, &k1, 40).unwrap());
    assert!(!store.remove_key(&gm, &k2, 40).unwrap());
    let keys = store.keys(&ann).unwrap();
    assert_eq!(
        keys.iter()
            .map(|k| (k.id.clone(), k.removed))
            .collect::<Vec<_>>(),
        [(k1.clone(), Some(30)), (k2.clone(), None)]
    );
    assert_eq!(keys[0].public_key, key(&k1, 10).public_key);

    let world = fresh("world");
    let agreement = Agreement {
        id: fresh("agreement"),
        world: world.clone(),
        title: "Our table".into(),
        text: "We play nicely.".into(),
        sha256: "abc".into(),
        added_by: Some(gm.clone()),
        added: 50,
        retired: None,
        removed_signers: 0,
    };
    // The most there may be, counted as it is added
    let second = Agreement {
        id: fresh("agreement"),
        added: 51,
        ..agreement.clone()
    };
    assert!(!store.add_agreement(&agreement, 0).unwrap());
    assert!(store.add_agreement(&agreement, 2).unwrap());
    assert!(store.add_agreement(&second, 2).unwrap());
    let third = Agreement {
        id: fresh("agreement"),
        added: 52,
        ..agreement.clone()
    };
    assert!(!store.add_agreement(&third, 2).unwrap());
    assert_eq!(store.agreements(&world).unwrap().len(), 2);
    assert!(store.retire_agreement(&world, &second.id, 53).unwrap());
    // A signature is not kept for one retired, or by a key removed
    let late = AgreementSignature {
        id: fresh("signature"),
        agreement: second.id.clone(),
        signer: ann.clone(),
        key: k2.clone(),
        statement: "{}".into(),
        signature: "sig".into(),
        signed: 54,
        countersigns: None,
    };
    assert_eq!(store.add_signature(&late).unwrap(), SignatureKept::Retired);
    let by_removed = AgreementSignature {
        agreement: agreement.id.clone(),
        key: k1,
        ..late.clone()
    };
    assert_eq!(
        store.add_signature(&by_removed).unwrap(),
        SignatureKept::KeyGone
    );
    let by_others = AgreementSignature {
        agreement: agreement.id.clone(),
        signer: gm.clone(),
        ..late.clone()
    };
    assert_eq!(
        store.add_signature(&by_others).unwrap(),
        SignatureKept::KeyGone,
        "a key is its owner's"
    );
    let nothing = AgreementSignature {
        agreement: agreement.id.clone(),
        countersigns: Some(fresh("signature")),
        ..late
    };
    assert_eq!(
        store.add_signature(&nothing).unwrap(),
        SignatureKept::SignatureGone
    );
    assert_eq!(store.signatures(&world).unwrap(), []);
    assert_eq!(
        store.agreements(&world).unwrap(),
        [
            agreement.clone(),
            Agreement {
                retired: Some(53),
                ..second
            }
        ]
    );
    assert_eq!(store.agreements(&fresh("world")).unwrap(), []);
    let signature = AgreementSignature {
        id: fresh("signature"),
        agreement: agreement.id.clone(),
        signer: ann.clone(),
        key: k2,
        statement: "{}".into(),
        signature: "sig".into(),
        signed: 60,
        countersigns: None,
    };
    assert_eq!(
        store.add_signature(&signature).unwrap(),
        SignatureKept::Kept
    );
    // Once each
    let again = AgreementSignature {
        id: fresh("signature"),
        ..signature.clone()
    };
    assert_eq!(store.add_signature(&again).unwrap(), SignatureKept::Twice);
    let counter = AgreementSignature {
        id: fresh("signature"),
        signer: gm.clone(),
        countersigns: Some(signature.id.clone()),
        signed: 70,
        ..signature.clone()
    };
    // The GM needs a key of theirs
    let kg = fresh("key");
    store.add_key(&gm, &key(&kg, 25)).unwrap();
    let counter = AgreementSignature { key: kg, ..counter };
    assert_eq!(store.add_signature(&counter).unwrap(), SignatureKept::Kept);
    let twice = AgreementSignature {
        id: fresh("signature"),
        ..counter.clone()
    };
    assert_eq!(store.add_signature(&twice).unwrap(), SignatureKept::Twice);
    assert_eq!(store.signatures(&world).unwrap(), [signature, counter]);

    assert!(store.retire_agreement(&world, &agreement.id, 80).unwrap());
    assert!(!store.retire_agreement(&world, &agreement.id, 90).unwrap());
    assert_eq!(store.agreements(&world).unwrap()[0].retired, Some(80));

    // Ann removed: her keys, her signature and its countersignature go,
    // and the agreement counts her
    assert!(store.remove_user(&ann).unwrap());
    assert_eq!(store.keys(&ann).unwrap(), []);
    assert_eq!(store.signatures(&world).unwrap(), []);
    assert_eq!(store.agreements(&world).unwrap()[0].removed_signers, 1);

    // The GM who added it removed: it names no one, and the rest stays
    assert_eq!(
        store.agreements(&world).unwrap()[0].added_by,
        Some(gm.clone())
    );
    assert!(store.remove_user(&gm).unwrap());
    let kept = &store.agreements(&world).unwrap()[0];
    assert_eq!((&kept.added_by, &kept.title), (&None, &"Our table".into()));

    // The world forgotten, its agreements go
    store.forget_world(&world).unwrap();
    assert_eq!(store.agreements(&world).unwrap(), []);
}

#[test]
fn memory_users_take_turns_at_renewing() {
    exercise_renewals(&MemoryUsers::new());
    exercise_renewals_at_once(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_agreements_and_their_signatures() {
    exercise_agreements(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_reads_of_the_first_page() {
    let store = MemoryUsers::new();
    assert_eq!(store.welcome_words().unwrap(), WelcomeWords::default());
    exercise_welcome(&store);
}

#[test]
fn memory_users_keep_requests_to_be_removed() {
    exercise_removal_requests(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_pools() {
    exercise_pools(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_libraries() {
    exercise_library(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_characters_portraits() {
    exercise_portraits(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_designs() {
    exercise_designs(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_placements() {
    exercise_placements(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_members() {
    exercise_members(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_invites() {
    exercise_invites(&MemoryUsers::new());
}

/// A user's row locked, on a connection of its own, for what waits behind
/// it. Only that row, as other tests share the database.
fn locked(url: &str, user: &str) -> postgres::Client {
    let mut holder = postgres::Client::connect(url, postgres::NoTls).unwrap();
    holder.batch_execute("BEGIN").unwrap();
    holder
        .execute("SELECT 1 FROM users WHERE id = $1 FOR UPDATE", &[&user])
        .unwrap();
    holder
}

#[test]
fn a_slow_query_times_out_and_holds_up_nothing_else() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    let store = std::sync::Arc::new(PostgresUsers::open(&url).unwrap());
    let id = user(store.as_ref());
    let holder = locked(&url, &id);

    let waiting = {
        let (store, id) = (std::sync::Arc::clone(&store), id.clone());
        std::thread::spawn(move || {
            let started = Instant::now();
            let record = UserRecord {
                id,
                email: None,
                name: None,
            };
            (store.save_user(&record, 2), started.elapsed())
        })
    };
    // Another request meanwhile gets a connection of its own.
    std::thread::sleep(Duration::from_millis(200));
    let started = Instant::now();
    assert_eq!(store.characters(&id).unwrap(), []);
    assert!(started.elapsed() < Duration::from_secs(2));

    let (answer, took) = waiting.join().unwrap();
    assert!(answer.is_err(), "{answer:?}");
    assert!(took < Duration::from_secs(8), "{took:?}");
    drop(holder);
    store.characters(&id).unwrap();
}

#[test]
fn a_database_which_says_nothing_is_given_up_on() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "postgres://nobody@127.0.0.1:{}/none",
        silent.local_addr().unwrap().port()
    );
    let started = Instant::now();
    let e = PostgresUsers::open(&url).err().unwrap();
    assert!(e.0.contains("cannot connect"), "{e:?}");
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn postgres_users_keep_their_promises() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    exercise(&PostgresUsers::open(&url).unwrap());
    exercise_members(&PostgresUsers::open(&url).unwrap());
    exercise_invites(&PostgresUsers::open(&url).unwrap());
    exercise_placements(&PostgresUsers::open(&url).unwrap());
    exercise_draft_limits(&PostgresUsers::open(&url).unwrap());
    exercise_requested_edits(&PostgresUsers::open(&url).unwrap());
    exercise_clear_unheld_edits(&PostgresUsers::open(&url).unwrap());
    exercise_designs(&PostgresUsers::open(&url).unwrap());
    exercise_pools(&PostgresUsers::open(&url).unwrap());
    exercise_library(&PostgresUsers::open(&url).unwrap());
    exercise_portraits(&PostgresUsers::open(&url).unwrap());
    exercise_operators(&PostgresUsers::open(&url).unwrap());
    exercise_renewals(&PostgresUsers::open(&url).unwrap());
    exercise_renewals_at_once(&PostgresUsers::open(&url).unwrap());
    exercise_welcome(&PostgresUsers::open(&url).unwrap());
    exercise_removal_requests(&PostgresUsers::open(&url).unwrap());
    exercise_agreements(&PostgresUsers::open(&url).unwrap());
    // Opening again finds the layout already there, and keeps what is in it.
    let store = PostgresUsers::open(&url).unwrap();
    let id = user(&store);
    assert_eq!(store.characters(&id).unwrap(), []);
}

/// A store closed, as the server stops, waits for a call which has a
/// connection, closes every one, and answers nothing after.
#[test]
fn postgres_users_close_every_connection() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    let name = fresh("close").replace('-', "_");
    let joiner = if url.contains('?') { '&' } else { '?' };
    let named = format!("{url}{joiner}application_name={name}");
    let store = std::sync::Arc::new(PostgresUsers::open(&named).unwrap());
    let id = user(store.as_ref());
    let mut other = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    let mut open = || -> i64 {
        other
            .query_one(
                "SELECT count(*) FROM pg_stat_activity WHERE application_name = $1",
                &[&name],
            )
            .unwrap()
            .get(0)
    };
    assert!(open() > 0);

    // A call which waits for a row another holds, with its connection
    let holder = locked(&url, &id);
    let held = {
        let store = std::sync::Arc::clone(&store);
        std::thread::spawn(move || {
            let record = UserRecord {
                id,
                email: None,
                name: None,
            };
            store.save_user(&record, 2)
        })
    };
    let busy = Instant::now();
    while store.pool_state().is_some_and(|s| s.open == s.idle) {
        assert!(busy.elapsed() < Duration::from_secs(5), "it never asked");
        std::thread::sleep(Duration::from_millis(5));
    }
    // Held by another for longer than it is given, it is not yet closed
    let closing = {
        let store = std::sync::Arc::clone(&store);
        std::thread::spawn(move || store.close(Duration::from_secs(4)))
    };
    std::thread::sleep(Duration::from_millis(100));
    assert!(!closing.is_finished(), "it did not wait for the call");
    drop(holder);
    held.join().unwrap().unwrap();
    assert!(
        closing.join().unwrap(),
        "not every connection was given back"
    );

    // PostgreSQL forgets each as it hears of it, a moment later
    let start = Instant::now();
    while open() > 0 {
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "one is still open"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let refused = store.standing().unwrap_err();
    assert!(refused.0.contains("stopping"), "{}", refused.0);
    assert!(store.pool_state().is_none());
    assert!(store.close(Duration::ZERO), "closed already");
}

#[test]
fn postgres_users_survive_a_lost_connection() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    let name = fresh("lost").replace('-', "_");
    let joiner = if url.contains('?') { '&' } else { '?' };
    let store = PostgresUsers::open(&format!("{url}{joiner}application_name={name}")).unwrap();
    let id = user(&store);

    // As a restart of the database does, unseen by the store.
    let mut other = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    let ended = other
        .execute(
            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE application_name = $1",
            &[&name],
        )
        .unwrap();
    assert!(ended >= 1, "the store has a connection to end");

    assert_eq!(store.characters(&id).unwrap(), []);
}

#[test]
fn a_database_which_cannot_be_reached_says_so() {
    let Err(e) = PostgresUsers::open("postgres://nobody@127.0.0.1:1/none") else {
        panic!("it connected");
    };
    assert!(
        e.0.contains("cannot connect to the users' database"),
        "{e:?}"
    );
}

fn drafts_are_kept_for_their_owner(store: &dyn UserStore) {
    let (ann, bob) = (user(store), user(store));
    let id = fresh("draft");
    let mut draft = Draft {
        system: "dicey".into(),
        version: "0.1.0".into(),
        revision: 1,
        choices: BTreeMap::new(),
        rolls: BTreeMap::new(),
        rng: u64::MAX,
        reached: vec!["name".into()],
        log: vec!["Rolled 1d6: 3 = 3".into()],
        editing: None,
        levels: Vec::new(),
        base: None,
        design: None,
        // Its house rules are kept with it (see Content Layers in docs/dsl/content-layers.md)
        layers: vec!["generous_dicey".into()],
        world: None,
    };
    store.add_draft(&ann, &id, &draft, 5).unwrap();
    assert_eq!(store.draft(&ann, &id).unwrap().unwrap().draft, draft);
    assert_eq!(store.drafts(&ann).unwrap().len(), 1);
    // Counted without reading them, the same in every store
    assert_eq!(store.draft_count(&ann).unwrap(), 1);
    assert_eq!(store.draft_count(&bob).unwrap(), 0);
    assert_eq!(store.draft(&bob, &id).unwrap(), None);
    assert!(store.drafts(&bob).unwrap().is_empty());

    // Only from the revision it was read at, so two tabs lose nothing
    draft.revision = 2;
    assert!(store.save_draft(&ann, &id, 1, &draft, 6).unwrap());
    assert!(!store.save_draft(&ann, &id, 1, &draft, 7).unwrap());
    assert!(!store.save_draft(&bob, &id, 2, &draft, 7).unwrap());
    assert_eq!(store.draft(&ann, &id).unwrap().unwrap().updated, 6);

    // Finishing is all at once
    let mut made = character("dicey", "Sable");
    made.checked = Some("0.1.0".into());
    made.entity_type = Some("hero".into());
    made.items = vec![
        HeldItem {
            definition: "cudgel".into(),
            holder: "weapon".into(),
            ..HeldItem::default()
        },
        // A companion goes with it: held nowhere, with the values it has of
        // its own, what it holds, and the attribute naming its character
        // (see Companions in docs/engine/characters.md)
        HeldItem {
            definition: "hound".into(),
            companion: true,
            values: BTreeMap::from([("BITE".to_string(), Value::whole(7))]),
            of_holder: vec!["MASTER".into()],
            inside: vec![HeldItem {
                definition: "collar".into(),
                holder: "neck".into(),
                ..HeldItem::default()
            }],
            ..HeldItem::default()
        },
    ];
    made.made_from = Some(draft.clone());
    assert!(!store.finish_draft(&ann, &id, 1, &made).unwrap());
    assert_eq!(store.character(&ann, &made.id).unwrap(), None);
    assert!(store.finish_draft(&ann, &id, 2, &made).unwrap());
    assert_eq!(store.draft(&ann, &id).unwrap(), None);
    let found = store.character(&ann, &made.id).unwrap().unwrap();
    assert_eq!(found, made);
    // Its companion is kept whole, which `==` on an item does not say
    let kept = |c: &Character| serde_json::to_value(&c.items).unwrap();
    assert_eq!(kept(&found), kept(&made));
    let hound = &found.items[1];
    assert!(hound.companion && hound.holder.is_empty());
    assert_eq!(hound.values["BITE"], Value::whole(7));
    assert_eq!(hound.of_holder, ["MASTER"]);
    assert_eq!(hound.inside[0].definition, "collar");

    // A change by hand means it is no longer known to follow the rules
    let changed = store
        .update_character(&ann, &made.id, "Sable", &BTreeMap::new(), 8)
        .unwrap()
        .unwrap();
    assert_eq!(changed.checked, None);
    assert_eq!(changed.items, made.items);

    let other = fresh("draft");
    store.add_draft(&ann, &other, &draft, 9).unwrap();
    assert!(!store.remove_draft(&bob, &other).unwrap());
    assert!(store.remove_draft(&ann, &other).unwrap());

    // An edit replaces the character, keeping its id, and its draft goes,
    // all at once (see Editing a character in play in docs/engine/characters.md)
    let edit = fresh("draft");
    store.add_draft(&ann, &edit, &draft, 10).unwrap();
    let mut edited = found;
    edited.name = "Rouge".into();
    edited.updated = 11;
    edited.edits.push(AppliedEdit {
        at: 11,
        world: None,
        change: Change {
            steps: vec!["Name".into()],
            ..Change::default()
        },
    });
    assert!(!store.finish_edit(&ann, &edit, 1, &edited).unwrap());
    assert!(!store.finish_edit(&bob, &edit, 2, &edited).unwrap());
    // Not while it is placed in a world, and the draft stays
    let world = fresh("world");
    store.add_member(&world, &ann, Role::Player, false).unwrap();
    let placed = placement(&made.id, &ann, &world, "uugh");
    assert!(store.place_character(&placed).unwrap());
    assert!(!store.finish_edit(&ann, &edit, 2, &edited).unwrap());
    assert!(store.draft(&ann, &edit).unwrap().is_some());
    assert!(store.withdraw_offer(&world, &made.id).unwrap());
    assert!(store.finish_edit(&ann, &edit, 2, &edited).unwrap());
    assert_eq!(store.draft(&ann, &edit).unwrap(), None);
    let found = store.character(&ann, &made.id).unwrap().unwrap();
    assert_eq!(found.name, "Rouge");
    assert_eq!(found.created, made.created);
    assert_eq!(found.edits_since_played().len(), 1);
}

/// What a signer signed is found by an index of the signer's own, as the
/// unique one begins with the agreement.
#[test]
fn signatures_have_an_index_by_signer() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    drop(PostgresUsers::open(&url).unwrap());
    let mut raw = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    let found = raw
        .query(
            "SELECT 1 FROM pg_indexes WHERE tablename = 'signatures' AND indexname = 'signatures_of_signer'",
            &[],
        )
        .unwrap();
    assert_eq!(found.len(), 1);
}

/// A design kept when content files were `.hcl` has its files renamed
/// `.charmrpg` as the database is brought up to the current layout, its
/// versions' too, and keeps everything else (see Files in docs/dsl/files.md).
#[test]
fn a_designs_files_kept_as_hcl_are_renamed() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    // A database of its own, as the layout is set back below, which another
    // test opening the shared one at the same time would set forward again
    let name = fresh("layout").replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let mut admin = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    admin
        .batch_execute(&format!("CREATE DATABASE {name}"))
        .unwrap();
    let (base, query) = url
        .split_once('?')
        .map_or((url.as_str(), None), |(b, q)| (b, Some(q)));
    let own = format!(
        "{}/{name}{}",
        &base[..base.rfind('/').unwrap()],
        query.map(|q| format!("?{q}")).unwrap_or_default()
    );
    let url = own;
    let store = PostgresUsers::open(&url).unwrap();
    let owner = user(&store);
    let id = fresh("design");
    let mut raw = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    let files = serde_json::json!({
        "scenario.hcl": "scenario \"s\" {}\n",
        "maps/fen.HCL": "map \"fen\" {}\n",
        "tables/stones.csv": "id\n",
    });
    raw.execute(
        "INSERT INTO designs (id, owner, name, system, revision, files, created, updated)
         VALUES ($1, $2, 'Old', 'uugh', 1, $3, 1, 1)",
        &[&id, &owner, &postgres::types::Json(&files)],
    )
    .unwrap();
    raw.execute(
        "INSERT INTO design_versions (design, revision, saved, changed, files, lines)
         VALUES ($1, 1, 1, $2, $3, $4)",
        &[
            &id,
            &postgres::types::Json(serde_json::json!(["scenario.hcl", "tables/stones.csv"])),
            &postgres::types::Json(&files),
            &postgres::types::Json(serde_json::json!({"scenario.hcl": {"added": 1, "removed": 0}})),
        ],
    )
    .unwrap();
    // The layout as it was before the rename, the 16th step, so it and
    // every step after it runs again
    raw.execute("UPDATE schema_version SET version = $1", &[&15_i64])
        .unwrap();
    let store = PostgresUsers::open(&url).unwrap();
    let design = store.design(&owner, &id).unwrap().unwrap();
    let names: Vec<&str> = design.files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "maps/fen.charmrpg",
            "scenario.charmrpg",
            "tables/stones.csv"
        ]
    );
    assert_eq!(design.files["scenario.charmrpg"], "scenario \"s\" {}\n");
    let versions = store.design_versions(&owner, &id).unwrap();
    assert_eq!(
        versions[0].changed,
        ["scenario.charmrpg", "tables/stones.csv"]
    );
    assert!(versions[0].lines.contains_key("scenario.charmrpg"));
    drop((store, raw));
    admin
        .batch_execute(&format!("DROP DATABASE {name} WITH (FORCE)"))
        .unwrap();
}

/// A character kept before portraits has none when the database is brought
/// up to the current layout, and may be given one.
#[test]
fn a_character_kept_before_portraits_has_none() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    // A database of its own, as the layout is set back below
    let name = fresh("layout").replace(|c: char| !c.is_ascii_alphanumeric(), "_");
    let mut admin = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    admin
        .batch_execute(&format!("CREATE DATABASE {name}"))
        .unwrap();
    let (base, query) = url
        .split_once('?')
        .map_or((url.as_str(), None), |(b, q)| (b, Some(q)));
    let own = format!(
        "{}/{name}{}",
        &base[..base.rfind('/').unwrap()],
        query.map(|q| format!("?{q}")).unwrap_or_default()
    );
    let store = PostgresUsers::open(&own).unwrap();
    let owner = user(&store);
    let grok = character("uugh", "Grok");
    store.add_character(&owner, &grok).unwrap();
    let mut raw = postgres::Client::connect(&own, postgres::NoTls).unwrap();
    // The layout as it was before the column, the last step of 27
    raw.batch_execute("ALTER TABLE characters DROP COLUMN portrait")
        .unwrap();
    raw.execute("UPDATE schema_version SET version = $1", &[&27_i64])
        .unwrap();
    drop(store);
    let store = PostgresUsers::open(&own).unwrap();
    let found = store.character(&owner, &grok.id).unwrap().unwrap();
    assert_eq!(found.portrait, None);
    assert_eq!(found.name, "Grok");
    drop((store, raw));
    admin
        .batch_execute(&format!("DROP DATABASE {name} WITH (FORCE)"))
        .unwrap();
}

fn a_draft(system: &str, editing: Option<Editing>, design: Option<&str>) -> Draft {
    Draft {
        system: system.into(),
        version: "0.1.0".into(),
        revision: 1,
        choices: BTreeMap::new(),
        rolls: BTreeMap::new(),
        rng: 1,
        reached: Vec::new(),
        log: Vec::new(),
        editing,
        levels: Vec::new(),
        base: None,
        design: design.map(|d| ForDesign {
            design: d.into(),
            entity: None,
        }),
        layers: Vec::new(),
        world: None,
    }
}

fn an_edit(character: &str, world: Option<&str>, requested: bool) -> Editing {
    Editing {
        character: character.into(),
        name: "Grok".into(),
        world: world.map(Into::into),
        choices: BTreeMap::new(),
        rolls: BTreeMap::new(),
        gaining: false,
        taken_back: None,
        log_from: 0,
        answers: BTreeMap::new(),
        requested,
        sent_back: None,
        library: None,
    }
}

/// Only a character's owner places it, whoever is a member of the world.
fn exercise_placement_by_owner(store: &dyn UserStore) {
    let (ann, bob) = (user(store), user(store));
    let world = fresh("world");
    for who in [&ann, &bob] {
        store.add_member(&world, who, Role::Player, false).unwrap();
    }
    let grok = character("uugh", "Grok");
    store.add_character(&ann, &grok).unwrap();
    // Bob, a member, offers Ann's character as his own
    assert!(
        !store
            .place_character(&placement(&grok.id, &bob, &world, "uugh"))
            .unwrap()
    );
    assert_eq!(store.placement(&grok.id).unwrap(), None);
    // And one which is nobody's
    assert!(
        !store
            .place_character(&placement("nobody's", &ann, &world, "uugh"))
            .unwrap()
    );
    assert!(
        store
            .place_character(&placement(&grok.id, &ann, &world, "uugh"))
            .unwrap()
    );
}

#[test]
fn memory_only_the_owner_places_a_character() {
    exercise_placement_by_owner(&MemoryUsers::new());
}

/// The limit on drafts is held by the store, of each kind: those of a
/// design, and those with none.
fn exercise_draft_limits(store: &dyn UserStore) {
    exercise_placement_by_owner(store);
    let ann = user(store);
    let (design, other) = (fresh("design"), fresh("design"));
    let limit = 3;
    for _ in 0..limit {
        let id = fresh("draft");
        assert!(
            store
                .add_draft_within(&ann, &id, &a_draft("dicey", None, None), 1, limit)
                .unwrap()
        );
    }
    let id = fresh("draft");
    assert!(
        !store
            .add_draft_within(&ann, &id, &a_draft("dicey", None, None), 1, limit)
            .unwrap()
    );
    assert_eq!(store.draft(&ann, &id).unwrap(), None);
    // A design's drafts are counted by themselves
    for _ in 0..limit {
        let id = fresh("draft");
        let draft = a_draft("dicey", None, Some(&design));
        assert!(store.add_draft_within(&ann, &id, &draft, 1, limit).unwrap());
    }
    let id = fresh("draft");
    let draft = a_draft("dicey", None, Some(&design));
    assert!(!store.add_draft_within(&ann, &id, &draft, 1, limit).unwrap());
    let draft = a_draft("dicey", None, Some(&other));
    assert!(store.add_draft_within(&ann, &id, &draft, 1, limit).unwrap());
    assert_eq!(store.drafts(&ann).unwrap().len(), 7);
}

#[test]
fn memory_users_keep_their_draft_limits() {
    exercise_draft_limits(&MemoryUsers::new());
}

/// The edits waiting for a world's GM are found in one read.
fn exercise_requested_edits(store: &dyn UserStore) {
    let (ann, bob, cat) = (user(store), user(store), user(store));
    let (world, other) = (fresh("world"), fresh("world"));
    for who in [&ann, &bob] {
        store.add_member(&world, who, Role::Player, false).unwrap();
    }
    store.add_member(&other, &cat, Role::Player, false).unwrap();
    let add = |owner: &str, world: Option<&str>, requested: bool| {
        let id = fresh("draft");
        let draft = a_draft("dicey", Some(an_edit("grok", world, requested)), None);
        store.add_draft(owner, &id, &draft, 1).unwrap();
        id
    };
    let (a1, a2) = (add(&ann, Some(&world), true), add(&ann, Some(&world), true));
    let b1 = add(&bob, Some(&world), true);
    // Not waiting, in the library, in another world, a draft of no edit, and
    // a user who is not a member
    add(&ann, Some(&world), false);
    add(&ann, None, true);
    add(&ann, Some(&other), true);
    add(&cat, Some(&world), true);
    store
        .add_draft(&bob, &fresh("draft"), &a_draft("dicey", None, None), 1)
        .unwrap();
    let found = store.requested_edits(&world).unwrap();
    let mut wanted = [(ann.clone(), a1), (ann, a2), (bob, b1)];
    wanted[..2].sort();
    let found: Vec<(String, String)> = found
        .into_iter()
        .map(|(member, stored)| {
            assert_eq!(member.role, Role::Player);
            (member.id, stored.id)
        })
        .collect();
    assert_eq!(found, wanted, "by member, then draft");
    assert_eq!(store.requested_edits(&fresh("world")).unwrap(), []);
}

/// The drafts of edits of seats their owners no longer hold are cleared, as
/// are none of a held seat's, one waiting for the GM, another world's, or a
/// library character's.
fn exercise_clear_unheld_edits(store: &dyn UserStore) {
    let (ann, bob) = (user(store), user(store));
    let (world, other) = (fresh("world"), fresh("world"));
    for who in [&ann, &bob] {
        store.add_member(&world, who, Role::Player, false).unwrap();
    }
    store.claim_seat(&world, &ann, "uugh").unwrap();
    let grok = character("dicey", "Grok");
    store.add_character(&ann, &grok).unwrap();
    assert!(
        store
            .place_character(&placement(&grok.id, &ann, &world, "uugh"))
            .unwrap()
    );
    assert!(store.seat_placement(&grok.id, 1).unwrap());
    let add = |owner: &str, seat: &str, world: Option<&str>, requested: bool| {
        let id = fresh("draft");
        let draft = a_draft("dicey", Some(an_edit(seat, world, requested)), None);
        store.add_draft(owner, &id, &draft, 1).unwrap();
        id
    };
    let held = add(&ann, "uugh", Some(&world), false);
    let waiting = add(&ann, "ugga", Some(&world), true);
    let elsewhere = add(&ann, "ugga", Some(&other), false);
    let library = add(&ann, "ugga", None, false);
    let not_held = add(&ann, "ugga", Some(&world), false);
    let not_theirs = add(&bob, "uugh", Some(&world), false);
    let kept = |owner: &str, id: &str| store.draft(owner, id).unwrap().is_some();

    // One owner's alone
    assert_eq!(store.clear_unheld_edits(&world, Some(&bob)).unwrap(), 1);
    assert!(!kept(&bob, &not_theirs));
    assert!(kept(&ann, &not_held));
    // Everyone's
    assert_eq!(store.clear_unheld_edits(&world, None).unwrap(), 1);
    assert!(!kept(&ann, &not_held));
    for (id, what) in [
        (&held, "held"),
        (&waiting, "waiting for the GM"),
        (&elsewhere, "of another world"),
        (&library, "of the library"),
    ] {
        assert!(kept(&ann, id), "{what}");
    }
    // Once the seat is let go of, the edit of it goes
    assert!(store.free_seat(&world, "uugh").unwrap());
    assert_eq!(store.clear_unheld_edits(&world, None).unwrap(), 1);
    assert!(!kept(&ann, &held));
    assert!(kept(&ann, &waiting));
}

#[test]
fn memory_users_clear_the_edits_of_seats_nobody_holds() {
    exercise_clear_unheld_edits(&MemoryUsers::new());
}

#[test]
fn memory_users_keep_their_requested_edits() {
    exercise_requested_edits(&MemoryUsers::new());
}

/// What nobody can use is cleared, and what someone could is not.
fn exercise_clearing(store: &dyn UserStore) {
    let ann = user(store);
    let world = fresh("world");
    let day = 24 * 60 * 60 * 1000;
    let now = DRAFT_KEPT_IDLE + INVITE_KEPT_AFTER_EXPIRY + 100 * day;
    let invite = |expires: u64| {
        let id = fresh("invite");
        let made = Invite {
            id: id.clone(),
            role: Role::Player,
            expires,
            seat: None,
        };
        store.add_invite(&world, &made, &fresh("code")).unwrap();
        id
    };
    // Long run out, only just run out, and still to run
    invite(now - INVITE_KEPT_AFTER_EXPIRY - 1);
    invite(now - INVITE_KEPT_AFTER_EXPIRY);
    let live = invite(now + day);
    let draft = |updated: u64, requested: bool| {
        let id = fresh("draft");
        let edit = requested.then(|| an_edit("grok", Some(&world), true));
        store
            .add_draft(&ann, &id, &a_draft("dicey", edit, None), updated)
            .unwrap();
        id
    };
    let (idle, fresh_one) = (
        draft(now - DRAFT_KEPT_IDLE - 1, false),
        draft(now - day, false),
    );
    let just_idle = draft(now - DRAFT_KEPT_IDLE, false);
    // Waiting for the GM, however long
    let waiting = draft(1, true);

    let cleared = store.clear_old(now).unwrap();
    assert_eq!((cleared.invites, cleared.drafts), (1, 1));
    let kept: Vec<String> = store
        .drafts(&ann)
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert!(!kept.contains(&idle));
    for id in [&fresh_one, &just_idle, &waiting] {
        assert!(kept.contains(id), "{id} is kept");
    }
    let ids: Vec<String> = store
        .invites(&world, 0)
        .unwrap()
        .into_iter()
        .map(|i| i.id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&live));
    // Nothing more to clear
    assert_eq!(store.clear_old(now).unwrap().invites, 0);
}

#[test]
fn memory_users_clear_what_nobody_can_use() {
    exercise_clearing(&MemoryUsers::new());
}

/// A database of its own on the server `url` names, so a test which clears
/// by time does not clear what others are testing.
fn own_database(url: &str) -> String {
    let (base, query) = url
        .split_once('?')
        .map_or((url, None), |(b, q)| (b, Some(q)));
    let (server, _) = base.rsplit_once('/').unwrap();
    let name = fresh("clearing").replace('-', "_");
    let mut admin = postgres::Client::connect(url, postgres::NoTls).unwrap();
    admin
        .batch_execute(&format!("CREATE DATABASE \"{name}\""))
        .unwrap();
    match query {
        Some(q) => format!("{server}/{name}?{q}"),
        None => format!("{server}/{name}"),
    }
}

#[test]
fn postgres_users_clear_what_nobody_can_use() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    exercise_clearing(&PostgresUsers::open(&own_database(&url)).unwrap());
}

/// Two requests at once cannot both start the draft which is over the limit.
#[test]
fn postgres_users_hold_the_draft_limit_against_two_at_once() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    let store = std::sync::Arc::new(PostgresUsers::open(&url).unwrap());
    let ann = user(store.as_ref());
    let limit = 5;
    let started: usize = (0..16)
        .map(|_| {
            let (store, ann) = (std::sync::Arc::clone(&store), ann.clone());
            std::thread::spawn(move || {
                store
                    .add_draft_within(
                        &ann,
                        &fresh("draft"),
                        &a_draft("dicey", None, None),
                        1,
                        limit,
                    )
                    .unwrap()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| usize::from(t.join().unwrap()))
        .sum();
    assert_eq!(started, limit);
    assert_eq!(store.drafts(&ann).unwrap().len(), limit);
}

/// Two requests at once cannot both add the agreement which is over the
/// limit, and two operators changing the words at once keep one change.
#[test]
fn postgres_users_hold_the_agreement_limit_and_the_words_against_two_at_once() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    let store = std::sync::Arc::new(PostgresUsers::open(&url).unwrap());
    let world = fresh("world");
    let added: usize = (0..16)
        .map(|n| {
            let (store, world) = (std::sync::Arc::clone(&store), world.clone());
            std::thread::spawn(move || {
                let agreement = Agreement {
                    id: fresh("agreement"),
                    world,
                    title: "Our table".into(),
                    text: "We play nicely.".into(),
                    sha256: "abc".into(),
                    added_by: None,
                    added: n,
                    retired: None,
                    removed_signers: 0,
                };
                store.add_agreement(&agreement, 5).unwrap()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| usize::from(t.join().unwrap()))
        .sum();
    assert_eq!(added, 5);
    assert_eq!(store.agreements(&world).unwrap().len(), 5);

    // Each changes the words from what they were, and one of them wins
    let before = store.welcome_words().unwrap();
    let kept: usize = (0..8u8)
        .map(|n| {
            let (store, before) = (std::sync::Arc::clone(&store), before.clone());
            std::thread::spawn(move || {
                let said = WelcomeWords {
                    words: BTreeMap::from([("own".to_string(), format!("Words {n}"))]),
                    min_age: Some(13 + n),
                    contact: None,
                };
                store.set_welcome_words(&before, &said).unwrap()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| usize::from(t.join().unwrap()))
        .sum();
    assert_eq!(kept, 1);
    assert_ne!(store.welcome_words().unwrap(), before);
    // Put back, as other tests read it
    let now = store.welcome_words().unwrap();
    assert!(store.set_welcome_words(&now, &before).unwrap());
}

/// The lists the indexes serve come out of them in order, with no sorting.
#[test]
fn postgres_indexes_give_the_order_the_lists_ask_for() {
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    drop(PostgresUsers::open(&url).unwrap());
    let mut db = postgres::Client::connect(&url, postgres::NoTls).unwrap();
    db.batch_execute("BEGIN; SET LOCAL enable_seqscan = off; SET LOCAL enable_bitmapscan = off")
        .unwrap();
    for (what, sql) in [
        (
            "characters",
            "SELECT id FROM characters WHERE owner = 'x'
             ORDER BY system COLLATE \"C\", name COLLATE \"C\", id COLLATE \"C\"",
        ),
        (
            "drafts",
            "SELECT id FROM drafts WHERE owner = 'x'
             ORDER BY system COLLATE \"C\", id COLLATE \"C\"",
        ),
        (
            "worlds of a member",
            "SELECT world FROM members WHERE member = 'x' ORDER BY world COLLATE \"C\"",
        ),
        (
            "placements of a world",
            "SELECT character FROM placements WHERE world = 'x'
             ORDER BY seat COLLATE \"C\", character COLLATE \"C\"",
        ),
        (
            "placements of an owner",
            "SELECT character FROM placements WHERE owner = 'x'
             ORDER BY world COLLATE \"C\", seat COLLATE \"C\", character COLLATE \"C\"",
        ),
        (
            "designs",
            "SELECT id FROM designs WHERE owner = 'x' ORDER BY name COLLATE \"C\", id COLLATE \"C\"",
        ),
        (
            "pools",
            "SELECT id FROM pools WHERE owner = 'x'
             ORDER BY system COLLATE \"C\", name COLLATE \"C\", id COLLATE \"C\"",
        ),
        (
            "assets",
            "SELECT id FROM assets WHERE owner = 'x' ORDER BY created DESC, id COLLATE \"C\"",
        ),
    ] {
        let plan: Vec<String> = db
            .query(&format!("EXPLAIN {sql}"), &[])
            .unwrap()
            .iter()
            .map(|row| row.get::<_, String>(0))
            .collect();
        assert!(
            !plan.iter().any(|line| line.contains("Sort")),
            "{what} is sorted: {plan:#?}"
        );
    }
    db.batch_execute("ROLLBACK").unwrap();
}

/// The pool says how many of its connections are open and idle, and the
/// store with no pool, as the one in memory, says nothing.
#[test]
fn the_pool_says_how_it_is_used() {
    let memory = MemoryUsers::new();
    assert_eq!(memory.pool_state(), None);
    let Ok(url) = std::env::var("CHARMING_TEST_DATABASE_URL") else {
        eprintln!("CHARMING_TEST_DATABASE_URL is not set, so PostgreSQL is not tested");
        return;
    };
    let store = PostgresUsers::open(&url).unwrap();
    let state = store.pool_state().expect("a pool");
    assert_eq!(state.most, 8);
    assert!(state.open >= 1 && state.idle <= state.open, "{state:?}");
    assert_eq!((state.waiting, state.timeouts), (0, 0));
}
