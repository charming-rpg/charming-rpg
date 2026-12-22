//! A table's agreements, recorded word for word and signed with keys (see
//! Agreements recorded and signed in MVP62.md, and Agreements in
//! docs/API.md): each user's keys, made in their browser, the public half
//! alone kept here; each world's agreements, added and retired by its GM;
//! and each member's signature of one, which the GM countersigns. A
//! signature is checked as it is sent, and kept with what it signed, so
//! anyone can check it again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use charming_rpg_storage::{Agreement, AgreementSignature, Role, SignatureKept, UserKey};
use serde::Deserialize;
use serde_json::{Value, json};

use super::extract::{Gm, Player, Session, WorldRole};
use super::library::new_character_id as new_id;
use super::safety::{tell, user_of};
use super::{Answer, ApiError, Json, Sent, blocking, no_nulls, no_sign_in};
use crate::agreements::{
    DISCLAIMER, EXAMPLE, LEEWAY_MS, MAX_LABEL, MAX_TEXT, MAX_TITLE, PublicKey, SIGNING, Statement,
    check_key, sha256, verify,
};
use crate::worlds::Worlds;

/// The most keys a user has at once, not counting those removed.
const MAX_KEYS: usize = 20;
/// The most keys a user adds in all, those removed too: a key removed stays,
/// to check what it signed, so adding and removing could not end.
const MAX_KEYS_EVER: usize = 100;
/// The most agreements a world has, retired ones too.
const MAX_AGREEMENTS: usize = 50;

fn plain(text: &str, what: &str, most: usize) -> Result<String, ApiError> {
    let text = charming_rpg_engine::written::plain_text_within(text, what, most)
        .map_err(ApiError::bad_request)?;
    if text.trim().is_empty() {
        return Err(ApiError::bad_request(format!("{what} cannot be empty.")));
    }
    Ok(text)
}

/// `plain` of a title or a label, which is one line, as other titles and
/// labels are.
fn plain_line(text: &str, what: &str, most: usize) -> Result<String, ApiError> {
    let text = plain(text, what, most)?;
    if text.contains('\n') {
        return Err(ApiError::bad_request(format!(
            "{what} is one line, with no new lines."
        )));
    }
    Ok(text)
}

/// A key as its owner sees it: never its public half, which they do not
/// need, but what it is called and when it was made.
fn key_json(key: &UserKey) -> Value {
    no_nulls(json!({
        "id": key.id,
        "label": key.label,
        "added": key.added,
        "removed": key.removed,
    }))
}

fn keys_answer(worlds: &Worlds, user: &str) -> Answer<Value> {
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    let keys: Vec<Value> = sign_in.users().keys(user)?.iter().map(key_json).collect();
    Ok(Json(json!({ "keys": keys })))
}

/// The signed-in user's keys, those removed too, oldest first.
pub(super) async fn read_keys(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
) -> Answer<Value> {
    blocking(move || keys_answer(&worlds, &user.id)).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct KeyRequest {
    label: String,
    public_key: PublicKey,
}

/// Keeps the public half of a key the signed-in user made in their browser.
pub(super) async fn add_key(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(request): Sent<KeyRequest>,
) -> Answer<Value> {
    blocking(move || {
        let label = plain_line(&request.label, "A key's name", MAX_LABEL)?;
        check_key(&request.public_key).map_err(ApiError::bad_request)?;
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let users = sign_in.users();
        let kept = users.keys(&user.id)?;
        let live = kept.iter().filter(|k| k.removed.is_none()).count();
        if live >= MAX_KEYS {
            return Err(ApiError::bad_request(format!(
                "You have {MAX_KEYS} keys already: remove one you no longer use first."
            )));
        }
        if kept.len() >= MAX_KEYS_EVER {
            return Err(ApiError::bad_request(format!(
                "You have added {MAX_KEYS_EVER} keys, the most there can be, those removed too, which are kept to check what they signed: ask the server's operator for more."
            )));
        }
        let key = UserKey {
            id: new_id()?,
            label,
            public_key: json!(request.public_key),
            added: worlds.now(),
            removed: None,
        };
        users.add_key(&user.id, &key)?;
        Ok(Json(key_json(&key)))
    })
    .await
}

/// Removes one of the signed-in user's keys: it signs no more, and what it
/// signed stays signed.
pub(super) async fn remove_key(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Path(key): Path<String>,
) -> Answer<Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        if !sign_in.users().remove_key(&user.id, &key, worlds.now())? {
            return Err(ApiError::not_found(format!(
                "you have no key `{key}` to remove; it may have been removed already"
            )));
        }
        keys_answer(&worlds, &user.id)
    })
    .await
}

/// A world's agreements, each with who signed it, who has not, and the
/// GM's countersignature of each; with the words said wherever they are
/// offered, and, for the GM, Charming's example to start from.
fn agreements_answer(
    worlds: &Worlds,
    world: &str,
    role: Role,
    user: Option<&str>,
) -> Answer<Value> {
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    let users = sign_in.users();
    let members = worlds.members(world)?;
    // Whoever looks after the world sees who signed: its GM, or the user who
    // made it (see A world with an automatic GM in docs/server/roles.md). A player is
    // told their own signature and a count, as welcome/players.md promises.
    let gm = role == Role::Gm;
    let sees_all = gm
        || match user {
            Some(user) => worlds.held(world)?.creators.contains(user),
            None => false,
        };
    // Names everyone in the world may see: the GM sees an email where a
    // member gave no name, as People shows them
    let names: BTreeMap<String, String> = members
        .iter()
        .map(|m| {
            let name = if sees_all {
                m.name.clone().or_else(|| m.email.clone())
            } else {
                m.name.clone()
            };
            (m.id.clone(), name.unwrap_or_else(|| "a member".into()))
        })
        .collect();
    let named = |id: &str| {
        names
            .get(id)
            .cloned()
            .unwrap_or_else(|| "someone who has left this world".into())
    };
    let signatures = users.signatures(world)?;
    // Each signer's keys' public halves, removed ones too, so anyone can
    // check a signature again
    let mut public: BTreeMap<String, Value> = BTreeMap::new();
    for signer in signatures
        .iter()
        .map(|s| &s.signer)
        .collect::<BTreeSet<_>>()
    {
        for key in users.keys(signer)? {
            public.insert(key.id, key.public_key);
        }
    }
    let mut answer: Vec<Value> = Vec::new();
    for agreement in users.agreements(world)? {
        let of: Vec<&AgreementSignature> = signatures
            .iter()
            .filter(|s| s.agreement == agreement.id)
            .collect();
        let countersigned: BTreeMap<&str, &AgreementSignature> = of
            .iter()
            .filter_map(|s| s.countersigns.as_deref().map(|c| (c, *s)))
            .collect();
        let signed: BTreeSet<&str> = of
            .iter()
            .filter(|s| s.countersigns.is_none())
            .map(|s| s.signer.as_str())
            .collect();
        let yours_of = |s: &AgreementSignature| user == Some(s.signer.as_str());
        // A player is not given the GM's countersignature's statement, which
        // names the GM by their id at the identity provider
        let shown = |s: &AgreementSignature, whole: bool| {
            no_nulls(json!({
                "id": s.id,
                "by": named(&s.signer),
                "yours": yours_of(s).then_some(true),
                "signed": s.signed,
                "key": whole.then_some(&s.key),
                "public_key": if whole { public.get(&s.key) } else { None },
                "statement": whole.then_some(&s.statement),
                "signature": whole.then_some(&s.signature),
            }))
        };
        let shown_signatures: Vec<Value> = of
            .iter()
            .filter(|s| s.countersigns.is_none() && (sees_all || yours_of(s)))
            .map(|s| {
                let mut one = shown(s, true);
                if let Some(counter) = countersigned.get(s.id.as_str())
                    && let Some(map) = one.as_object_mut()
                {
                    map.insert("countersigned".into(), shown(counter, sees_all));
                }
                one
            })
            .collect();
        // Who in the world has not signed it, by name, in the order People
        // lists them
        let unsigned: Vec<String> = members
            .iter()
            .filter(|m| !signed.contains(m.id.as_str()))
            .map(|m| named(&m.id))
            .collect();
        let retired = agreement.retired.is_some();
        let yours = user.map(|u| {
            if signed.contains(u) {
                "signed"
            } else {
                "unsigned"
            }
        });
        answer.push(no_nulls(json!({
            "id": agreement.id,
            "title": agreement.title,
            "text": agreement.text,
            "sha256": agreement.sha256,
            "added": agreement.added,
            "added_by": agreement.added_by.as_deref().map(named),
            "retired": agreement.retired,
            "signatures": shown_signatures,
            "unsigned": (sees_all && !retired).then_some(unsigned),
            "signed_count": members.iter().filter(|m| signed.contains(m.id.as_str())).count(),
            "member_count": members.len(),
            "removed_signers": (agreement.removed_signers > 0).then_some(agreement.removed_signers),
            "you": if retired { None } else { yours },
        })));
    }
    let mut all = json!({
        "agreements": answer,
        "disclaimer": DISCLAIMER,
        "signing": SIGNING,
    });
    if gm && let Some(map) = all.as_object_mut() {
        map.insert("example".into(), json!(EXAMPLE));
    }
    Ok(Json(all))
}

pub(super) async fn read_agreements(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Player>,
) -> Answer<Value> {
    let user = user_of(&worlds, &headers);
    blocking(move || agreements_answer(&worlds, &world, role, user.as_deref())).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AgreementRequest {
    title: String,
    text: String,
}

/// Adds an agreement to the world, for its GM: kept word for word, never
/// changed, and told to everyone in the world.
pub(super) async fn add_agreement(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: world, role, ..
    }: WorldRole<Gm>,
    Sent(request): Sent<AgreementRequest>,
) -> Answer<Value> {
    let user = user_of(&worlds, &headers);
    let (w, id, by) = (Arc::clone(&worlds), world.clone(), user.clone());
    blocking(move || {
        let title = plain_line(&request.title, "An agreement's title", MAX_TITLE)?;
        let text = plain(&request.text, "An agreement's text", MAX_TEXT)?;
        let sign_in = w.sign_in().ok_or_else(no_sign_in)?;
        let users = sign_in.users();
        let kept = users.add_agreement(
            &Agreement {
                id: new_id()?,
                world: id,
                sha256: sha256(&text),
                title,
                text,
                added_by: by,
                added: w.now(),
                retired: None,
                removed_signers: 0,
            },
            MAX_AGREEMENTS,
        )?;
        if !kept {
            return Err(ApiError::bad_request(format!(
                "This world has {MAX_AGREEMENTS} agreements already, the most it can have."
            )));
        }
        Ok(())
    })
    .await?;
    tell(&worlds, &world, false).await?;
    blocking(move || agreements_answer(&worlds, &world, role, user.as_deref())).await
}

/// Retires one of the world's agreements, for its GM: kept, with its
/// signatures, and signed no more.
pub(super) async fn retire_agreement(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, agreement),
        role,
        ..
    }: WorldRole<Gm, (String, String)>,
) -> Answer<Value> {
    let user = user_of(&worlds, &headers);
    let (w, id) = (Arc::clone(&worlds), world.clone());
    blocking(move || {
        let sign_in = w.sign_in().ok_or_else(no_sign_in)?;
        if !sign_in.users().retire_agreement(&id, &agreement, w.now())? {
            return Err(ApiError::not_found(format!(
                "this world has no agreement `{agreement}` to retire; it may be retired already"
            )));
        }
        Ok(())
    })
    .await?;
    tell(&worlds, &world, false).await?;
    blocking(move || agreements_answer(&worlds, &world, role, user.as_deref())).await
}

/// The signed-in user asking, or why one who is not cannot sign.
fn signer(worlds: &Worlds, headers: &HeaderMap) -> Result<String, ApiError> {
    user_of(worlds, headers).ok_or_else(|| {
        ApiError::forbidden(
            "only a signed-in member signs: a world's token names nobody, so sign in to sign",
        )
    })
}

/// One of the world's agreements, not retired.
fn open_agreement(worlds: &Worlds, world: &str, id: &str) -> Result<Agreement, ApiError> {
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    let agreement = sign_in
        .users()
        .agreements(world)?
        .into_iter()
        .find(|a| a.id == id)
        .ok_or_else(|| ApiError::not_found(format!("this world has no agreement `{id}`")))?;
    if agreement.retired.is_some() {
        return Err(ApiError::bad_request(format!(
            "\"{}\" is retired, so it is signed no more.",
            agreement.title
        )));
    }
    Ok(agreement)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StatementRequest {
    /// The signature the GM countersigns.
    #[serde(default)]
    countersigns: Option<String>,
}

/// The statement for the signed-in user to sign, as it is now: what they
/// agree to, or, for the GM, which signature they countersign.
pub(super) async fn statement(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, agreement),
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(request): Sent<StatementRequest>,
) -> Answer<Value> {
    let by = signer(&worlds, &headers)?;
    blocking(move || {
        let agreement = open_agreement(&worlds, &world, &agreement)?;
        let statement = Statement {
            agreement: agreement.id,
            by,
            countersigns: request.countersigns,
            sha256: agreement.sha256,
            signed_at: worlds.now(),
            world,
        };
        Ok(Json(json!({ "statement": statement.text() })))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SignRequest {
    /// The statement, as `statement` gave it.
    statement: String,
    /// In base64url: `r` then `s`, as WebCrypto makes it.
    signature: String,
    /// Which of the signer's keys signed it.
    key: String,
}

/// Keeps a signature of an agreement, or the GM's countersignature of one,
/// once it is checked: the statement is the signer's, of this agreement as
/// it is, made now, and signed by a key of theirs not removed.
pub(super) async fn sign(
    State(worlds): State<Arc<Worlds>>,
    headers: HeaderMap,
    WorldRole {
        path: (world, agreement),
        role,
        ..
    }: WorldRole<Player, (String, String)>,
    Sent(request): Sent<SignRequest>,
) -> Answer<Value> {
    let by = signer(&worlds, &headers)?;
    let (w, id, user) = (Arc::clone(&worlds), world.clone(), by.clone());
    blocking(move || {
        let agreement = open_agreement(&w, &id, &agreement)?;
        let statement = Statement::read(&request.statement).ok_or_else(|| {
            ApiError::bad_request("sign the statement exactly as it was given, byte for byte")
        })?;
        if statement.agreement != agreement.id
            || statement.world != id
            || statement.by != user
            || statement.sha256 != agreement.sha256
        {
            return Err(ApiError::bad_request(
                "that statement is not yours, of this agreement as it is: ask for it again",
            ));
        }
        if statement.signed_at.abs_diff(w.now()) > LEEWAY_MS {
            return Err(ApiError::bad_request(
                "that statement was not made in the last ten minutes: ask for it again, and sign it as it is given",
            ));
        }
        let sign_in = w.sign_in().ok_or_else(no_sign_in)?;
        let users = sign_in.users();
        let key = users
            .keys(&user)?
            .into_iter()
            .find(|k| k.id == request.key && k.removed.is_none())
            .ok_or_else(|| {
                ApiError::bad_request(format!(
                    "you have no key `{}` which still signs: add one in Your keys",
                    request.key
                ))
            })?;
        let public: PublicKey = serde_json::from_value(key.public_key)
            .map_err(|e| ApiError::failed(format!("a key kept could not be read: {e}")))?;
        verify(&public, &request.statement, &request.signature).map_err(ApiError::bad_request)?;
        if let Some(countersigns) = &statement.countersigns {
            if role != Role::Gm {
                return Err(ApiError::forbidden("only the GM countersigns a signature"));
            }
            let theirs = users
                .signatures(&id)?
                .into_iter()
                .find(|s| &s.id == countersigns && s.agreement == agreement.id)
                .filter(|s| s.countersigns.is_none())
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "\"{}\" has no signature `{countersigns}` to countersign",
                        agreement.title
                    ))
                })?;
            if theirs.signer == user {
                return Err(ApiError::bad_request(
                    "your own signature is yours as a member: another GM of the world countersigns it",
                ));
            }
        }
        let countersigns = statement.countersigns.clone();
        let kept = users.add_signature(&AgreementSignature {
            id: new_id()?,
            agreement: agreement.id,
            signer: user,
            key: key.id.clone(),
            countersigns: statement.countersigns,
            statement: request.statement,
            signature: request.signature,
            signed: w.now(),
        })?;
        // What was true as it was checked may have changed since, by another
        // request, and the store says so as it keeps the signature
        match kept {
            SignatureKept::Kept => {}
            SignatureKept::Twice => {
                return Err(ApiError::conflict(if countersigns.is_some() {
                    "that signature is countersigned already"
                } else {
                    "you have signed this agreement already"
                }));
            }
            SignatureKept::Retired => {
                return Err(ApiError::bad_request(format!(
                    "\"{}\" is retired, so it is signed no more.",
                    agreement.title
                )));
            }
            SignatureKept::KeyGone => {
                return Err(ApiError::bad_request(format!(
                    "you have no key `{}` which still signs: add one in Your keys",
                    key.id
                )));
            }
            SignatureKept::SignatureGone => {
                return Err(ApiError::not_found(format!(
                    "\"{}\" has no signature `{}` to countersign: it was taken away",
                    agreement.title,
                    countersigns.unwrap_or_default()
                )));
            }
        }
        Ok(())
    })
    .await?;
    tell(&worlds, &world, false).await?;
    blocking(move || agreements_answer(&worlds, &world, role, Some(&by))).await
}
