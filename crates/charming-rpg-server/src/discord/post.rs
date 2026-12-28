//! Posting: asking Discord about a webhook, and each text channel's poster,
//! which posts the Event Log as it grows (see Posting in SERVER.md).

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use tokio::sync::{broadcast, watch};
use tracing::Instrument;

use charming_rpg_storage::SqliteStorage;

use super::{
    Asked, Channel, DiscordPosting, Posted, Problem, Webhook, WorldLinks, batch, post_span,
};
use crate::notices::{Notice, discord_notice};
use crate::worker::Worker;
use crate::worlds::ClockFactory;

/// How long Discord has to answer, and a stand-in for it.
#[cfg(feature = "discord")]
const TIMEOUT: Duration = Duration::from_secs(10);
#[cfg(feature = "discord")]
const STAND_IN_TIMEOUT: Duration = Duration::from_secs(2);

/// How long a poster waits to try again when Discord cannot be reached,
/// first; it waits twice as long each time, up to `RETRY_MOST`. A stand-in
/// is tried again at once.
#[cfg(feature = "discord")]
const RETRY_FIRST: Duration = Duration::from_secs(5);
#[cfg(feature = "discord")]
const STAND_IN_RETRY: Duration = Duration::from_millis(50);
const RETRY_MOST: Duration = Duration::from_secs(60);

/// How the server reaches Discord: Twilight's HTTP client, which waits out
/// Discord's limits for each webhook alone, as Discord's answers say.
#[cfg(feature = "discord")]
pub struct Client {
    http: twilight_http::Client,
    retry: Duration,
}

/// Without the `discord` feature there is no way to reach Discord, so no
/// client is ever made.
#[cfg(not(feature = "discord"))]
pub struct Client {
    never: std::convert::Infallible,
}

#[cfg(feature = "discord")]
use super::Found;

#[cfg(feature = "discord")]
impl Client {
    /// A client for `posting`, which is not `Off`.
    pub fn new(posting: &DiscordPosting) -> Option<Client> {
        // The provider the server uses for its own TLS, so no other is
        // needed. Already installed is fine.
        let _ = rustls::crypto::ring::default_provider().install_default();
        let builder = twilight_http::Client::builder().remember_invalid_token(false);
        let (builder, retry) = match posting {
            DiscordPosting::StandIn(at) => (
                builder.proxy(at.clone(), true).timeout(STAND_IN_TIMEOUT),
                STAND_IN_RETRY,
            ),
            DiscordPosting::On | DiscordPosting::Off => (builder.timeout(TIMEOUT), RETRY_FIRST),
        };
        Some(Client {
            http: builder.build(),
            retry,
        })
    }

    /// How long to wait first to try again.
    pub fn retry(&self) -> Duration {
        self.retry
    }

    /// What Discord says of `webhook`, which needs no bot and posts
    /// nothing.
    pub async fn ask(&self, webhook: &Webhook) -> Asked {
        use twilight_model::id::Id;
        let Some(id) = Id::new_checked(webhook.id) else {
            return Asked::Unknown;
        };
        let answer = self.http.webhook(id).token(&webhook.token).await;
        let found = match answer {
            Ok(response) => response.model().await,
            Err(e) => return asked_error(&e),
        };
        match found {
            Ok(hook) => match hook.channel_id {
                Some(channel) => Asked::Known(Found {
                    server: hook.guild_id.map(|g| g.get()),
                    channel: channel.get(),
                    name: hook.name.unwrap_or_else(|| "Webhook".into()),
                }),
                None => Asked::Unknown,
            },
            Err(_) => Asked::Unreachable,
        }
    }

    /// Posts `text` by `webhook`, calling nobody, whatever it says.
    pub async fn post(&self, webhook: &Webhook, text: &str) -> Posted {
        use twilight_model::channel::message::AllowedMentions;
        use twilight_model::id::Id;
        let Some(id) = Id::new_checked(webhook.id) else {
            return Posted::Gone;
        };
        let nobody = AllowedMentions::default();
        let sent = self
            .http
            .execute_webhook(id, &webhook.token)
            .content(text)
            .allowed_mentions(Some(&nobody))
            .await;
        match sent {
            Ok(_) => Posted::Done,
            Err(e) => match asked_error(&e) {
                Asked::Unknown => Posted::Gone,
                _ => Posted::Unreachable,
            },
        }
    }
}

/// What an error from Discord says of a webhook: one it does not know, or
/// that it could not be asked. Discord answers 404 for a webhook deleted,
/// and 401 for one whose token is wrong.
#[cfg(feature = "discord")]
fn asked_error(e: &twilight_http::Error) -> Asked {
    match e.kind() {
        twilight_http::error::ErrorType::Response { status, .. }
            if matches!(status.get(), 401 | 403 | 404) =>
        {
            Asked::Unknown
        }
        _ => Asked::Unreachable,
    }
}

#[cfg(not(feature = "discord"))]
impl Client {
    pub fn new(_: &DiscordPosting) -> Option<Client> {
        None
    }

    pub fn retry(&self) -> Duration {
        match self.never {}
    }

    pub async fn ask(&self, _: &Webhook) -> Asked {
        match self.never {}
    }

    pub async fn post(&self, _: &Webhook, _: &str) -> Posted {
        match self.never {}
    }
}

/// What a text channel's poster needs.
pub(super) struct Poster {
    pub(super) world: Arc<WorldLinks>,
    pub(super) channel: Channel,
    pub(super) client: Arc<Client>,
    pub(super) worker: Worker<SqliteStorage>,
    pub(super) notices: broadcast::Sender<Notice>,
    pub(super) clock: ClockFactory,
    /// Whether the server takes nothing more, when a poster posts what is
    /// left and ends (see `Discord::finish`).
    pub(super) ending: watch::Receiver<bool>,
}

/// Messages read and not yet all posted.
struct Batch {
    /// The link they were read for.
    generation: u64,
    messages: VecDeque<String>,
    lines: u64,
    /// The last Timeline entry they were read to.
    last: u64,
}

impl Poster {
    fn now(&self) -> u64 {
        (self.clock)().now()
    }

    /// The channel's link now, with its generation, unless it is not linked
    /// or Discord no longer knows its webhook.
    fn linked(&self) -> Option<(u64, Webhook, u64)> {
        let state = self.world.state(self.channel);
        let generation = state.generation.load(Ordering::SeqCst);
        if self.world.status(self.channel).problem == Some(Problem::Gone) {
            return None;
        }
        let links = self.world.links();
        let linked = links.get(self.channel)?;
        // A webhook which could not be read is as if it were not linked
        Some((generation, linked.webhook()?.clone(), linked.posted_to))
    }

    /// Runs `f` on the world, away from the runtime, as sending it may open
    /// the world. `None` if the world cannot be reached, e.g. it was removed.
    async fn on_world<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut charming_rpg_engine::Game<SqliteStorage>) -> R + Send + 'static,
    ) -> Option<R> {
        let worker = self.worker.clone();
        let span = tracing::Span::current();
        let answer = tokio::task::spawn_blocking(move || span.in_scope(|| worker.call_async(f)))
            .await
            .ok()?
            .ok()?;
        answer.await.ok()
    }

    /// The Event Log after entry `after`, as the channel reads it, and the
    /// last entry, read together so they agree.
    async fn read(&self, after: u64) -> Option<(Vec<String>, u64)> {
        let viewer = self.channel.viewer();
        self.on_world(move |g| {
            let last = g.last_entry();
            (g.event_log_after_for(after, viewer), last)
        })
        .await
    }

    /// Notes that everything to entry `last` is posted, if the channel is
    /// still linked as it was.
    fn posted(&self, generation: u64, last: u64) {
        let state = self.world.state(self.channel);
        let mut links = self.world.links();
        if state.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let mut changed = links.clone();
        let Some(linked) = changed.get_mut(self.channel) else {
            return;
        };
        if linked.posted_to >= last {
            return;
        }
        linked.posted_to = last;
        // Kept in memory even if it cannot be saved, so nothing is posted
        // twice while the server runs.
        if let Err(e) = self.world.save(&changed) {
            tracing::warn!("{e}");
        }
        *links = changed;
    }

    /// Sets the channel's problem, telling the GM if it started or ended.
    async fn set_problem(&self, problem: Option<Problem>, waiting: u64) {
        let changed = {
            let mut status = self.world.status(self.channel);
            let changed = status.problem != problem;
            status.problem = problem;
            status.waiting = waiting;
            if waiting == 0 {
                status.since = None;
            } else if status.since.is_none() {
                status.since = Some(self.now());
            }
            changed
        };
        if changed && let Some(notice) = self.on_world(|g| discord_notice(g, true)).await {
            // Nobody may be listening, which is fine.
            let _ = self.notices.send(notice);
        }
    }

    /// Waits to be woken, as the world's Timeline grows or the world is
    /// removed, or as the posting ends.
    async fn woken(&self) {
        tokio::select! {
            () = self.world.state(self.channel).wake.notified() => {}
            () = self.until_ending() => {}
        }
    }

    /// Whether the world was removed, when a poster stops at once.
    fn gone(&self) -> bool {
        self.world.gone.load(Ordering::SeqCst)
    }

    /// Whether to post what is left and end: the server is stopping, or its
    /// worlds were let go of.
    fn ending(&self) -> bool {
        *self.ending.borrow() || self.ending.has_changed().is_err()
    }

    async fn until_ending(&self) {
        let mut ending = self.ending.clone();
        // An error is the sender gone, which ends it too
        let _ = ending.wait_for(|e| *e).await;
    }
}

/// A text channel's poster: wakes as the world's Timeline grows, reads what
/// is new for the channel, and posts it, in order, once. It never holds the
/// world up: the world is read in one quick job, and Discord waited for
/// away from it. It runs until the world is removed, or the server stops,
/// when it posts what is left first.
pub(super) async fn poster(p: Poster) {
    let mut pending: Option<Batch> = None;
    let mut retry = p.client.retry();
    loop {
        if p.gone() {
            return;
        }
        // Known before the world is read, so a poster which ends has read
        // all that was recorded before it was told to
        let ending = p.ending();
        let Some((generation, webhook, posted_to)) = p.linked() else {
            if ending {
                return;
            }
            pending = None;
            p.woken().await;
            // Linked, or linked again, as it woke: lines recorded meanwhile
            // are read now, not after the next wakes it
            if p.linked().is_some() {
                p.world.state(p.channel).wake.notify_one();
            }
            continue;
        };
        if pending.as_ref().is_some_and(|b| b.generation != generation) {
            pending = None;
        }
        let mut batch = match pending.take() {
            Some(batch) => batch,
            None => {
                if !ending {
                    p.woken().await;
                }
                if p.gone() {
                    return;
                }
                let Some((lines, last)) = p.read(posted_to).await else {
                    // Its world is closed for good, so nothing more is read
                    if ending {
                        return;
                    }
                    continue;
                };
                if lines.is_empty() {
                    p.posted(generation, last);
                    if ending {
                        return;
                    }
                    continue;
                }
                let outage = p.world.status(p.channel).problem.is_some();
                Batch {
                    generation,
                    messages: batch(&lines, outage),
                    lines: lines.len() as u64,
                    last,
                }
            }
        };
        let mut outcome = Posted::Done;
        let mut relinked = false;
        while let Some(text) = batch.messages.front() {
            // Unlinked, or linked anew, since the batch was read, perhaps
            // while this waited to be woken or for Discord: nothing more goes
            // by the webhook it was read for (see `unlink`)
            if p.world.state(p.channel).generation.load(Ordering::SeqCst) != batch.generation {
                relinked = true;
                break;
            }
            let span = post_span(&p.world.id, p.channel, webhook.id);
            outcome = p.client.post(&webhook, text).instrument(span).await;
            if outcome != Posted::Done {
                break;
            }
            batch.messages.pop_front();
        }
        if relinked {
            continue;
        }
        match outcome {
            Posted::Done => {
                p.posted(generation, batch.last);
                p.set_problem(None, 0).await;
                retry = p.client.retry();
                // Anything recorded meanwhile is read at once.
                p.world.state(p.channel).wake.notify_one();
            }
            Posted::Gone => {
                p.set_problem(Some(Problem::Gone), 0).await;
            }
            Posted::Unreachable => {
                let newer = p.read(batch.last).await.map_or(0, |(l, _)| l.len() as u64);
                p.set_problem(Some(Problem::Unreachable), batch.lines + newer)
                    .await;
                // Not waited for as the server stops: they are posted once it
                // starts again
                if ending {
                    return;
                }
                pending = Some(batch);
                // Tried once more, at once, if the server stops meanwhile
                tokio::select! {
                    () = tokio::time::sleep(retry) => {}
                    () = p.until_ending() => {}
                }
                retry = (retry * 2).min(RETRY_MOST);
            }
        }
    }
}
