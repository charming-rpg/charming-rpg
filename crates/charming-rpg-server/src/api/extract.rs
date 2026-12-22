//! What a handler takes from a request, with `ApiError` as the rejection of
//! each, so a request is refused in the API's words and in the order
//! docs/API.md gives: its path, then who it is from, then its query, then
//! its body. A handler asks for these as arguments in that order, and a
//! route which reads a world has `WorldRole` among them, so it cannot be
//! written without saying who may use it (`tests/extractors.rs` holds the
//! handlers to it).

use std::marker::PhantomData;
use std::sync::Arc;

use axum::extract::{FromRequestParts, Path, Query};
use axum::http::request::Parts;
use charming_rpg_storage::Role;
use serde::de::DeserializeOwned;

use super::designs::designer;
use super::{ApiError, authorise, authorise_keeper, server_access, signed_in};
use crate::signin::User;
use crate::worlds::Worlds;

/// Who may use a route to a world: the least a token must be.
pub(super) trait Needs {
    const WHO: Who;
}

/// What `Needs` asks of a token.
pub(super) enum Who {
    Player,
    Gm,
    Keeper,
}

/// Any member of the world: a player, or the GM.
pub(super) struct Player;

/// The world's GM.
pub(super) struct Gm;

/// Whoever looks after the world: its GM, or the user who created it (see
/// A world with an automatic GM in docs/server/roles.md).
pub(super) struct Keeper;

impl Needs for Player {
    const WHO: Who = Who::Player;
}

impl Needs for Gm {
    const WHO: Who = Who::Gm;
}

impl Needs for Keeper {
    const WHO: Who = Who::Keeper;
}

/// A path whose first part is a world's id.
pub(super) trait InWorld {
    fn world(&self) -> &str;
}

impl InWorld for String {
    fn world(&self) -> &str {
        self
    }
}

macro_rules! in_world {
    ($($rest:ident),+) => {
        impl<$($rest),+> InWorld for (String, $($rest),+) {
            fn world(&self) -> &str {
                &self.0
            }
        }
    };
}
in_world!(A);
in_world!(A, B);
in_world!(A, B, C);

/// The path of a route to a world, `P` its parts with the world first, and
/// the role of whoever sends it, once `N` has let them in.
pub(super) struct WorldRole<N, P = String> {
    pub(super) path: P,
    pub(super) role: Role,
    needs: PhantomData<N>,
}

impl<N, P> FromRequestParts<Arc<Worlds>> for WorldRole<N, P>
where
    N: Needs,
    P: InWorld + DeserializeOwned + Send,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        let Path(path) = Path::<P>::from_request_parts(parts, worlds).await?;
        let world = path.world();
        let role = match N::WHO {
            Who::Player => authorise(worlds, world, &parts.headers, Role::Player).await?,
            Who::Gm => authorise(worlds, world, &parts.headers, Role::Gm).await?,
            Who::Keeper => authorise_keeper(worlds, world, &parts.headers).await?,
        };
        let said = match role {
            Role::Player => "player",
            Role::Gm => "gm",
        };
        tracing::Span::current().record("charming.role", said);
        Ok(WorldRole {
            path,
            role,
            needs: PhantomData,
        })
    }
}

/// The signed-in user sending the request.
pub(super) struct Session(pub(super) User);

impl FromRequestParts<Arc<Worlds>> for Session {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        signed_in(worlds, &parts.headers).map(Session)
    }
}

/// The request is from someone who may create and list worlds.
pub(super) struct ServerAccess;

impl FromRequestParts<Arc<Worlds>> for ServerAccess {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        server_access(worlds, &parts.headers).map(|()| ServerAccess)
    }
}

/// The parts of a path which names no world, such as a library
/// character's id or a game system's, read with `ApiError` as the
/// rejection.
pub(super) struct PathOf<P>(pub(super) P);

impl<P: DeserializeOwned + Send> FromRequestParts<Arc<Worlds>> for PathOf<P> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        let Path(path) = Path::<P>::from_request_parts(parts, worlds).await?;
        Ok(PathOf(path))
    }
}

/// A request's query, read as `Q`.
pub(super) struct Queried<Q>(pub(super) Q);

impl<Q: DeserializeOwned> FromRequestParts<Arc<Worlds>> for Queried<Q> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        let Query(query) = Query::<Q>::from_request_parts(parts, worlds).await?;
        Ok(Queried(query))
    }
}

/// The signed-in user sending the request, who is one of the server's GMs
/// (see Who may design in MVP44.md).
pub(super) struct Designer(pub(super) User);

impl FromRequestParts<Arc<Worlds>> for Designer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        designer(worlds, &parts.headers).map(Designer)
    }
}

/// Whoever may see the graph of a scenario's content, which tells its
/// secrets: a server's GM, or whoever sends the server's own token.
pub(super) struct GraphReader;

impl FromRequestParts<Arc<Worlds>> for GraphReader {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        super::graph::designer(worlds, &parts.headers).map(|()| GraphReader)
    }
}

/// An operator of the server: a signed-in one, or `None` for the server's
/// token (see Operators in SERVER.md).
pub(super) struct Operator(pub(super) Option<User>);

impl FromRequestParts<Arc<Worlds>> for Operator {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, worlds: &Arc<Worlds>) -> Result<Self, ApiError> {
        super::users::operator(worlds, &parts.headers).map(Operator)
    }
}

#[cfg(test)]
mod tests {
    /// A handler asks for who sends a request, and its path, query and body,
    /// by the extractors above, not by hand, so it cannot read a body before
    /// it knows who sent it. What does it by hand is listed here, with why.
    const BY_HAND: &[(&str, usize)] = &[
        // The GM may invite a GM, which a keeper who is not one may not
        ("members.rs", 2),
        // Who may leave, or send one away
        ("offers.rs", 1),
        // What the GM may read depends on the query
        ("records.rs", 1),
        // The server's operators need no world's token
        ("worlds.rs", 4),
        // Which channel decides who may change it
        ("discord.rs", 3),
        // A file is signed, and not found, not refused
        ("assets.rs", 1),
    ];

    #[test]
    fn handlers_ask_for_who_sends_by_extractors() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/api");
        let mut found = std::collections::BTreeMap::new();
        for entry in std::fs::read_dir(&dir).expect("the api's source") {
            let path = entry.expect("a file").path();
            let name = path
                .file_name()
                .expect("a name")
                .to_string_lossy()
                .to_string();
            if name == "mod.rs" || name == "extract.rs" || !name.ends_with(".rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("source");
            // Only code, not the tests at the foot
            let text = text.split("\n#[cfg(test)]").next().unwrap_or_default();
            let by_hand = text
                .lines()
                .filter(|l| {
                    let l = l.trim_start();
                    !l.starts_with("//")
                        && (l.contains("Result<Path<")
                            || l.contains("Result<Query<")
                            || l.contains(": Body<")
                            || l.contains("authorise(&worlds")
                            || l.contains("authorise_keeper(&worlds")
                            || l.contains("signed_in(&worlds")
                            || l.contains("server_access(&worlds"))
                })
                .count();
            if by_hand > 0 {
                found.insert(name, by_hand);
            }
        }
        let allowed: std::collections::BTreeMap<String, usize> = BY_HAND
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(f, n)| (f.to_string(), *n))
            .collect();
        assert_eq!(
            found, allowed,
            "a handler asks for its path, query, body and who sends it by `WorldRole`, `Session` and the other extractors in `api/extract.rs`; if one must do it by hand, say why in `BY_HAND`"
        );
    }
}
