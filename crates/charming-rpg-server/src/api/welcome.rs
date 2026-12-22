//! The first sign-in page, Safety and privacy (see The first sign-in page in
//! MVP62.md, and Safety and privacy in docs/API.md): read by every signed-in
//! user, each read recorded by the page's version; its words changed by the
//! server's operators.

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::extract::State;
use charming_rpg_storage::{UserSummary, WelcomeRead, WelcomeWords};
use serde::Deserialize;
use serde_json::json;

use super::extract::{Operator, Session};
use super::safety::age_sent;
use super::users::record;
use super::{Answer, ApiError, Json, Sent, blocking, no_nulls, no_sign_in};
use crate::welcome::{
    CODE_OF_CONDUCT, MAX_CONTACT, MAX_WORDS, OWN, Page, changed_since, charming_words, page,
    posts_to_discord, section_ids, title,
};
use crate::worlds::Worlds;

/// The page as it is now, from the operators' words.
pub(super) fn current(worlds: &Worlds) -> Result<Page, ApiError> {
    let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
    Ok(page(&sign_in.users().welcome_words()?, posts_to_discord()))
}

/// Whether a user has read the page as it is now: `current`, `older` or
/// `never`, as an operator's list of users says.
pub(super) fn read_state(page: &Page, user: &UserSummary) -> &'static str {
    match &user.welcome_version {
        Some(v) if *v == page.version => "current",
        Some(_) => "older",
        None => "never",
    }
}

/// The page as one user reads it: each section marked where it changed
/// since their read, and whether they have read it as it is.
fn as_read(page: &Page, read: Option<&WelcomeRead>) -> serde_json::Value {
    let changed = read
        .map(|r| changed_since(page, &r.sections))
        .unwrap_or_default();
    let sections: Vec<_> = page
        .sections
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "title": s.title,
                "text": s.text,
                "by": s.by,
                "version": s.version,
                "changed": changed.contains(&s.id),
            })
        })
        .collect();
    no_nulls(json!({
        "version": page.version,
        "min_age": page.min_age,
        "sections": sections,
        "read": read.map(|r| json!({ "version": r.version, "at": r.at, "age": r.age })),
        "current": read.is_some_and(|r| r.version == page.version),
    }))
}

/// The page, for the signed-in user, with their latest read.
pub(super) async fn read_page(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let page = current(&worlds)?;
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let read = sign_in.users().welcome_read(&user.id)?;
        Ok(Json(as_read(&page, read.as_ref())))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReadBody {
    /// The version read, as the page gave it.
    version: String,
    /// The least age the reader says they are, where the page asks.
    #[serde(default)]
    age: Option<serde_json::Value>,
}

/// Records that the signed-in user has read the page, as it was when they
/// read it, and the least age they confirmed.
pub(super) async fn record_read(
    State(worlds): State<Arc<Worlds>>,
    Session(user): Session,
    Sent(body): Sent<ReadBody>,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let page = current(&worlds)?;
        if body.version != page.version {
            return Err(ApiError::conflict(
                "Safety and privacy changed as you read it: read it again, as it is now",
            ));
        }
        let age = body
            .age
            .as_ref()
            .map(|a| age_sent(a, "an age"))
            .transpose()?;
        if let Some(least) = page.min_age
            && age.is_none_or(|age| age < least)
        {
            return Err(ApiError::bad_request(format!(
                "This server is for people aged {least} and older: say you are, or sign out."
            )));
        }
        let read = WelcomeRead {
            version: page.version.clone(),
            at: worlds.now(),
            sections: page
                .sections
                .iter()
                .map(|s| (s.id.to_string(), s.version.clone()))
                .collect(),
            age: page.min_age,
        };
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        if !sign_in.users().read_welcome(&user.id, &read)? {
            // A user whose record was lost, e.g. with a database restored,
            // is recorded again first
            sign_in
                .remember(&user, worlds.now())
                .map_err(ApiError::unavailable)?;
            sign_in.users().read_welcome(&user.id, &read)?;
        }
        Ok(Json(as_read(&page, Some(&read))))
    })
    .await
}

/// The words an operator changes: Charming's and theirs for each section,
/// the least age, and Charming's example of their own words.
fn words_json(said: &WelcomeWords, page: &Page) -> serde_json::Value {
    let sections: Vec<_> = section_ids()
        .map(|id| {
            json!({
                "id": id,
                "title": title(id),
                "charming": charming_words(id, posts_to_discord()).map(str::trim),
                "theirs": said.words.get(id),
            })
        })
        .collect();
    no_nulls(json!({
        "sections": sections,
        "min_age": said.min_age,
        "contact": said.contact,
        "example": CODE_OF_CONDUCT.trim(),
        "version": page.version,
    }))
}

/// What the operators say on the page, to change.
pub(super) async fn read_words(
    State(worlds): State<Arc<Worlds>>,
    Operator(_): Operator,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let said = sign_in.users().welcome_words()?;
        let page = page(&said, posts_to_discord());
        Ok(Json(words_json(&said, &page)))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WordsBody {
    /// The operators' words for each section they replace, by id; a
    /// section left out has Charming's.
    #[serde(default)]
    words: BTreeMap<String, String>,
    #[serde(default)]
    min_age: Option<serde_json::Value>,
    /// How to reach the operators, in their words, or none.
    #[serde(default)]
    contact: Option<String>,
    /// The page's `version` as it was read; the change is refused if it is
    /// not the page's now. Without it, the change is made on what is there.
    #[serde(default)]
    version: Option<String>,
}

/// Replaces what the operators say on the page, recorded among what
/// operators did. Everyone is shown the page again at their next sign-in,
/// as its version changes.
pub(super) async fn change_words(
    State(worlds): State<Arc<Worlds>>,
    Operator(by): Operator,
    Sent(body): Sent<WordsBody>,
) -> Answer<serde_json::Value> {
    blocking(move || {
        let sign_in = worlds.sign_in().ok_or_else(no_sign_in)?;
        let mut words = BTreeMap::new();
        for (id, text) in body.words {
            if !section_ids().any(|s| s == id) {
                return Err(ApiError::bad_request(format!(
                    "there is no section `{id}`: the sections are {}",
                    section_ids().collect::<Vec<_>>().join(", ")
                )));
            }
            let title = title(&id);
            let text = charming_rpg_engine::written::plain_text_within(&text, title, MAX_WORDS)
                .map_err(ApiError::bad_request)?;
            if text.trim().is_empty() {
                if id == OWN {
                    continue;
                }
                return Err(ApiError::bad_request(format!(
                    "{title} needs words: give some, or go back to Charming's"
                )));
            }
            words.insert(id, text);
        }
        let min_age = body
            .min_age
            .as_ref()
            .map(|a| age_sent(a, "a least age"))
            .transpose()?;
        let contact = match body.contact.as_deref() {
            Some(text) => {
                let text = charming_rpg_engine::written::plain_text_within(
                    text,
                    "How to reach the operator",
                    MAX_CONTACT,
                )
                .map_err(ApiError::bad_request)?;
                Some(text.trim().to_string()).filter(|t| !t.is_empty())
            }
            None => None,
        };
        let said = WelcomeWords {
            words,
            min_age,
            contact,
        };
        let before = sign_in.users().welcome_words()?;
        if let Some(read) = &body.version
            && *read != page(&before, posts_to_discord()).version
        {
            return Err(ApiError::conflict(
                "another operator changed Safety and privacy since you read it: read it again, and make your change on theirs",
            ));
        }
        if said == before {
            let page = page(&said, posts_to_discord());
            return Ok(Json(words_json(&said, &page)));
        }
        if !sign_in.users().set_welcome_words(&before, &said)? {
            return Err(ApiError::conflict(
                "another operator changed Safety and privacy as you did: read it again, and make your change on theirs",
            ));
        }
        let mut changed: Vec<String> = section_ids()
            .filter(|id| before.words.get(*id) != said.words.get(*id))
            .map(|id| title(id).to_string())
            .collect();
        if before.min_age != said.min_age {
            changed.push(match said.min_age {
                Some(age) => format!("the least age, {age}"),
                None => "no least age".to_string(),
            });
        }
        if before.contact != said.contact {
            changed.push("how to reach the operator".to_string());
        }
        record(
            &worlds,
            by.as_ref(),
            "changed_welcome",
            "welcome",
            format!("Changed Safety and privacy: {}", changed.join(", ")),
        )?;
        let page = page(&said, posts_to_discord());
        Ok(Json(words_json(&said, &page)))
    })
    .await
}
