//! One user signed in on several devices, each renewed by the one refresh
//! token the provider keeps for them (see Sessions in
//! docs/server/signing-in.md).

use super::*;

const ANN: (&str, &str) = ("ann", "ann@example.org");

impl Stack {
    /// Ann's session renewed by `token`, and the refresh token which came
    /// with it.
    async fn ann_renewed(&self, token: &str) -> String {
        let (status, said) = self.refreshed(token, ANN.0, ANN.1).await;
        assert_eq!(status, StatusCode::OK, "{said}");
        let session = text(&said, "access_token");
        assert_eq!(self.status_of_me(&session).await, StatusCode::OK);
        text(&said, "refresh_token")
    }

    async fn ann_signs_out(&self, session: &str) {
        let (status, said) = self
            .send("POST", "/api/v1/auth/sign-out", Some(session), None)
            .await;
        assert_eq!(status, StatusCode::OK, "{said}");
    }
}

/// Signing in on a second device ended the first's renewals, as the provider
/// keeps one token for each user, and each renewal of one ended the other's.
#[tokio::test]
async fn every_device_of_a_user_is_renewed() {
    let stack = stack().await;
    stack.keeps_one_token();
    let (_, mut laptop) = stack.signed_in(ANN.0, ANN.1).await;
    let (_, mut phone) = stack.signed_in(ANN.0, ANN.1).await;
    for _ in 0..3 {
        stack.pass_time(SESSION_SECONDS / 2);
        laptop = stack.ann_renewed(&laptop).await;
        phone = stack.ann_renewed(&phone).await;
    }
    // Each of the provider's was used once
    let sent = stack.tokens_sent();
    let once: std::collections::BTreeSet<_> = sent.iter().collect();
    assert_eq!(once.len(), 6, "{sent:?}");
    // An answer lost on its way leaves the device with the token it had,
    // which renews it all the same
    stack.ann_renewed(&laptop).await;
    stack.ann_renewed(&laptop).await;
}

/// Two devices renewed at the same time take turns, on two servers sharing a
/// users' store, as the provider takes each token once.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn devices_renewed_at_once_take_turns() {
    let stack = stack().await;
    stack.keeps_one_token();
    let (_, laptop) = stack.signed_in(ANN.0, ANN.1).await;
    let (_, phone) = stack.signed_in(ANN.0, ANN.1).await;
    let other = stack.restarted(|_| {});
    stack.script.lock().unwrap().takes = Duration::from_millis(300);
    let (a, b, c) = tokio::join!(
        stack.refreshed(&laptop, ANN.0, ANN.1),
        stack.refreshed(&phone, ANN.0, ANN.1),
        other.refreshed(&laptop, ANN.0, ANN.1),
    );
    for (status, said) in [a, b, c] {
        assert_eq!(status, StatusCode::OK, "{said}");
    }
    assert_eq!(
        stack.tokens_sent(),
        ["refresh 2", "refresh 3", "refresh 4"],
        "one was used twice"
    );
}

/// A server which stopped in the middle of a renewal holds up the user's
/// other devices for its turn and no longer, and they are told to try again.
#[tokio::test]
async fn a_turn_never_finished_ends_by_itself() {
    let stack = stack().await;
    stack.keeps_one_token();
    let (_, laptop) = stack.signed_in(ANN.0, ANN.1).await;
    let now = NOW_SECONDS * 1000;
    stack.users.claim_renewal(ANN.0, now, now + 30_000).unwrap();
    let (status, said) = stack.refreshed(&laptop, ANN.0, ANN.1).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{said}");
    assert!(text(&said, "error").contains("try again"), "{said}");
    assert!(stack.tokens_sent().is_empty());
    stack.pass_time(30);
    stack.ann_renewed(&laptop).await;
}

/// A device's own copy of the provider's token renews it while the users'
/// store is away, and after, though the store's is then an old one.
#[tokio::test]
async fn a_device_is_renewed_without_the_users_store() {
    let users = Arc::new(Flaky::default());
    let stack = stack_with(users.clone()).await;
    stack.keeps_one_token();
    let (_, laptop) = stack.signed_in(ANN.0, ANN.1).await;
    users.down.store(true, Ordering::SeqCst);
    let laptop = stack.ann_renewed(&laptop).await;
    let laptop = stack.ann_renewed(&laptop).await;
    users.down.store(false, Ordering::SeqCst);
    stack.ann_renewed(&laptop).await;
    // Tried first, as it is the newest there is but for a time like this
    assert_eq!(
        stack.tokens_sent(),
        ["refresh 1", "refresh 2", "refresh 1", "refresh 3"]
    );
    // and what came of it is kept, for every device
    let (_, kept) = stack.signed_in(ANN.0, ANN.1).await;
    stack.ann_renewed(&laptop).await;
    stack.ann_renewed(&kept).await;
}

/// A device signed out does not use up the token of one signed in since,
/// whether this server knows it was signed out or finds out as it asks.
#[tokio::test]
async fn a_session_ended_leaves_the_others_their_token() {
    let stack = stack().await;
    stack.keeps_one_token();
    let other = stack.restarted(|_| {});
    let (session, laptop) = stack.signed_in(ANN.0, ANN.1).await;
    stack.pass_time(1);
    stack.ann_signs_out(&session).await;
    stack.pass_time(1);
    let (_, phone) = stack.signed_in(ANN.0, ANN.1).await;

    let (status, said) = stack.refreshed(&laptop, ANN.0, ANN.1).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    assert!(stack.tokens_sent().is_empty());
    // The other server has not read the store since
    let (status, said) = other.refreshed(&laptop, ANN.0, ANN.1).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    assert_eq!(stack.tokens_sent(), ["refresh 2"]);
    stack.ann_renewed(&phone).await;
}

/// A blocked user's refresh says that they were blocked, not only that their
/// session was ended, and the provider is not asked.
#[tokio::test]
async fn a_blocked_users_refresh_says_so() {
    let stack = stack().await;
    let (_, laptop) = stack.signed_in(ANN.0, ANN.1).await;
    let admin = stack.sign_in("root", "admin@example.org").await;
    let (status, said) = stack
        .send(
            "PUT",
            "/api/v1/users/ann/blocked",
            Some(&admin),
            Some(json!({ "blocked": true })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{said}");
    let (status, said) = stack.refreshed(&laptop, ANN.0, ANN.1).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    let error = text(&said, "error");
    assert!(error.contains("stopped this account"), "{said}");
    assert!(stack.tokens_sent().is_empty());
}

/// A refresh token is good for 30 days, and each refresh gives a new one.
/// One made before they ran out has no end, and none of its user's is in the
/// store: it is renewed by the provider's in it.
#[tokio::test]
async fn a_refresh_token_not_used_runs_out() {
    let stack = stack().await;
    stack.keeps_one_token();
    let (_, laptop) = stack.signed_in(ANN.0, ANN.1).await;
    stack.pass_time(REFRESH_SECONDS - 1);
    let next = stack.ann_renewed(&laptop).await;
    stack.pass_time(1);
    let (status, said) = stack.refreshed(&laptop, ANN.0, ANN.1).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{said}");
    assert!(text(&said, "error").contains("sign in again"), "{said}");
    stack.ann_renewed(&next).await;

    let before = json!({
        "iss": "charming",
        "aud": "charming-refresh",
        "sub": "bob",
        "signed_at": NOW_SECONDS * 1000,
        "provider": "refresh 3",
    });
    let before = jsonwebtoken::encode(
        &Header::new(Algorithm::HS256),
        &before,
        &EncodingKey::from_secret(SESSION_SECRET.as_bytes()).unwrap(),
    )
    .unwrap();
    let (status, said) = stack.refreshed(&before, "bob", "bob@example.org").await;
    assert_eq!(status, StatusCode::OK, "{said}");
}
