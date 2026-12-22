//! One world in its own thread (see Each world in its own worker in
//! docs/server/api-server.md). The worker owns the world's `Game`, and runs requests one at a
//! time, in the order they were sent. `Game` is never shared, so it needs no
//! locks, and its storage need not be shareable between threads.
//!
//! A worker is started when it is first needed, and closes itself after a
//! time with no requests, if it has an idle time. It is opened again by the
//! next request.
//!
//! A long stretch of time passes a part at a time, between requests (see
//! Time passing in docs/engine/time.md): those which only read are served between
//! its parts, and the rest wait, in the order they were sent, until it has
//! passed.

use std::collections::{BTreeMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SendError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, TryLockError, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use charming_rpg_engine::storage::Storage;
use charming_rpg_engine::{Game, GameError};
use tokio::sync::oneshot;

use crate::telemetry::Limit;

/// What a request does to its world.
type Work<S> = Box<dyn FnOnce(&mut Game<S>) + Send>;

/// A request to a world: whether it only reads the world, and what it does.
struct Job<S: Storage> {
    reads: bool,
    run: Work<S>,
}

/// Told after each part of a stretch of time passing in parts, with the
/// world and the last Timeline entry before the part, e.g. to send a
/// notice (see `Worker::new`).
pub type OnPart<S> = Arc<dyn Fn(&mut Game<S>, u64) + Send + Sync>;

/// How long a part of a stretch of time passing in parts runs at most, so
/// how often its progress is stored and told.
const PART_MOST: Duration = Duration::from_secs(1);

/// How long a part runs at least, while a request waits to read, so a
/// stretch read often is not stored a unit at a time.
const PART_LEAST: Duration = Duration::from_millis(50);

/// The most requests which may wait for one world, counting the one it is
/// working on. More are refused at once, so one slow world cannot take all
/// the server's threads, or its memory, from the rest.
pub const MAX_WAITING: usize = 64;

/// How many of a world's places are kept for the GM, and what is not asked
/// by a named player: the players share the rest, so they cannot crowd the
/// GM out, however slow they are.
pub const GM_PLACES: usize = 16;

/// How many of a world's places one player may hold at once, so one
/// member's slow requests leave the others places.
pub const PLAYER_PLACES: usize = 16;

/// Who asks a world for something, for its places (see `Worker::queue`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asker {
    /// Tells one sender from another: their token.
    pub key: String,
    /// The GM, whose places are their own.
    pub gm: bool,
}

/// Opens the world, e.g. by resuming it from its file.
pub type Opener<S> = Arc<dyn Fn() -> Result<Game<S>, GameError> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerError {
    /// The world could not be opened.
    Open(String),
    /// The worker stopped before answering, e.g. because the request
    /// panicked. The world is opened again from its file, and later requests
    /// are answered.
    Stopped,
    /// `MAX_WAITING` requests already wait for the world, or all but the
    /// `GM_PLACES` kept for its GM, and this is a player's.
    Busy,
    /// This player's own `PLAYER_PLACES` places are all taken.
    Crowded,
    /// The world was removed, and its worker retired, so it is never opened
    /// again (see `Worker::retire`).
    Removed,
    /// The server is stopping, and has closed its worlds, so none is opened
    /// again (see `Worker::shut`).
    ShutDown,
}

impl std::fmt::Display for WorkerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WorkerError::Open(e) => write!(f, "the world could not be opened: {e}"),
            WorkerError::Stopped => {
                f.write_str("the world stopped before answering; send the request again")
            }
            WorkerError::Busy => write!(
                f,
                "the world is busy: {MAX_WAITING} requests are already waiting for it; send the request again in a moment"
            ),
            WorkerError::Crowded => write!(
                f,
                "you already have {PLAYER_PLACES} requests waiting for this world; wait for some of them to be answered"
            ),
            WorkerError::Removed => f.write_str("the world has been removed"),
            WorkerError::ShutDown => {
                f.write_str("the server is stopping; send the request again once it is back")
            }
        }
    }
}

impl std::error::Error for WorkerError {}

/// A handle to a world's worker. Clones share the same worker.
pub struct Worker<S: Storage + 'static> {
    inner: Arc<Inner<S>>,
}

impl<S: Storage + 'static> Clone for Worker<S> {
    fn clone(&self) -> Self {
        Worker {
            inner: Arc::clone(&self.inner),
        }
    }
}

struct Inner<S: Storage + 'static> {
    open: Opener<S>,
    idle: Option<Duration>,
    on_part: Option<OnPart<S>>,
    /// The world's id, for its spans, once it is named (see `Worker::named`).
    world: OnceLock<String>,
    /// The requests sent and not yet done, which `MAX_WAITING` bounds.
    waiting: Arc<Mutex<Queue>>,
    /// Requests are sent while holding this lock, and an idle worker closes
    /// only while holding it, after checking no request waits. So a request
    /// is never sent to a worker which is closing.
    state: Mutex<State<S>>,
}

struct State<S: Storage + 'static> {
    /// Where to send requests, while the worker runs.
    jobs: Option<Sender<Job<S>>>,
    /// Counts the threads started, so a thread only ever closes itself.
    generation: u64,
    /// The last thread started, which a new one waits for, so two threads
    /// never have the same world open (e.g. one still finishing its requests
    /// after `close`).
    thread: Option<JoinHandle<()>>,
    /// Retired, as its world is removed: it refuses every request, and never
    /// opens the world again.
    retired: bool,
    /// Shut, as the server stops: the same, with `ShutDown`.
    shut: bool,
}

impl<S: Storage + 'static> State<S> {
    /// Why every request is refused, if it is: retired or shut.
    fn refused(&self) -> Option<WorkerError> {
        if self.retired {
            Some(WorkerError::Removed)
        } else if self.shut {
            Some(WorkerError::ShutDown)
        } else {
            None
        }
    }
}

impl<S: Storage + 'static> Worker<S> {
    /// A worker which opens its world with `open` when first needed, and
    /// closes after `idle` with no requests, if given. `on_part` is told
    /// after each part of a stretch of time passing in parts.
    pub fn new(open: Opener<S>, idle: Option<Duration>, on_part: Option<OnPart<S>>) -> Self {
        Worker {
            inner: Arc::new(Inner {
                open,
                idle,
                on_part,
                world: OnceLock::new(),
                waiting: Arc::new(Mutex::new(Queue::default())),
                state: Mutex::new(State {
                    jobs: None,
                    generation: 0,
                    thread: None,
                    retired: false,
                    shut: false,
                }),
            }),
        }
    }

    /// The same worker, which says its world is `id` in the spans of time
    /// passing in parts, so a stretch is found by world.
    pub fn named(self, id: &str) -> Self {
        let _ = self.inner.world.set(id.to_string());
        self
    }

    /// Starts the worker with a world made by `first`, e.g. a new one. Later
    /// openings use the worker's opener. Does nothing if it is running.
    pub fn start(
        &self,
        first: impl FnOnce() -> Result<Game<S>, GameError> + Send + 'static,
    ) -> Result<(), WorkerError> {
        let mut state = self.lock();
        if let Some(refused) = state.refused() {
            return Err(refused);
        }
        if state.jobs.is_none() {
            self.spawn(&mut state, first)?;
        }
        Ok(())
    }

    /// Runs `f` on the world, after every request sent before it, and gives
    /// its result.
    pub fn call<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Game<S>) -> R + Send + 'static,
    ) -> Result<R, WorkerError> {
        let (place, ahead) = self.queue(None)?;
        let f = traced(ahead, f);
        let (reply, answer) = mpsc::sync_channel(1);
        self.send(Job {
            reads: false,
            run: Box::new(move |game| {
                let result = f(game);
                // The place is given back before the answer, so whoever
                // reads the answer finds the queue without it.
                drop(place);
                // Nobody may be waiting any more; the work is done either way.
                let _ = reply.send(result);
            }),
        })?;
        answer.recv().map_err(|_| WorkerError::Stopped)
    }

    /// As `call`, but the answer is waited for without a thread, so a
    /// request waiting for a slow world holds none of the server's. Sending
    /// may still open the world, which waits until it is open. The answer
    /// fails if the worker stopped before giving it, as `Stopped` does.
    pub fn call_async<R: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Game<S>) -> R + Send + 'static,
    ) -> Result<oneshot::Receiver<R>, WorkerError> {
        self.call_async_with(None, false, f)
    }

    /// As `call_async`, for a request `asker` sent: a player, who has a
    /// share of the places, or the GM, who has places of their own. With no
    /// asker, the request is the server's own, and counts as the GM's.
    pub fn call_async_for<R: Send + 'static>(
        &self,
        asker: Option<&Asker>,
        f: impl FnOnce(&mut Game<S>) -> R + Send + 'static,
    ) -> Result<oneshot::Receiver<R>, WorkerError> {
        self.call_async_with(asker, false, f)
    }

    /// As `call_async`, for a request which only `reads` the world, or
    /// not: one which reads is served while time passes in parts, between
    /// them, and any other waits until it has passed.
    pub fn call_async_as<R: Send + 'static>(
        &self,
        reads: bool,
        f: impl FnOnce(&mut Game<S>) -> R + Send + 'static,
    ) -> Result<oneshot::Receiver<R>, WorkerError> {
        self.call_async_with(None, reads, f)
    }

    /// As `call_async`, for a request `asker` sent (see `call_async_for`),
    /// which only `reads` the world, or not (see `call_async_as`).
    pub fn call_async_with<R: Send + 'static>(
        &self,
        asker: Option<&Asker>,
        reads: bool,
        f: impl FnOnce(&mut Game<S>) -> R + Send + 'static,
    ) -> Result<oneshot::Receiver<R>, WorkerError> {
        let (place, ahead) = self.queue(asker)?;
        let f = traced(ahead, f);
        let (reply, answer) = oneshot::channel();
        self.send(Job {
            reads,
            run: Box::new(move |game| {
                let result = f(game);
                // The place is given back before the answer, so whoever
                // reads the answer finds the queue without it.
                drop(place);
                // Nobody may be waiting any more; the work is done either way.
                let _ = reply.send(result);
            }),
        })?;
        Ok(answer)
    }

    /// A place in the world's queue, given back as the job it goes with is
    /// done or dropped, whether or not anyone still waits for its answer,
    /// and how many were in the queue before it.
    fn queue(&self, asker: Option<&Asker>) -> Result<(Place, usize), WorkerError> {
        let mut queue = self
            .inner
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let ahead = queue.total;
        // A named player's request is counted against the places the GM's
        // are not kept from.
        let player = asker.filter(|a| !a.gm);
        let refused = if ahead >= MAX_WAITING
            || (player.is_some() && queue.players >= MAX_WAITING - GM_PLACES)
        {
            Some(WorkerError::Busy)
        } else if player
            .is_some_and(|a| queue.by_player.get(&a.key).copied().unwrap_or(0) >= PLAYER_PLACES)
        {
            Some(WorkerError::Crowded)
        } else {
            None
        };
        if let Some(refused) = refused {
            drop(queue);
            crate::telemetry::refused(match refused {
                WorkerError::Crowded => Limit::PlayerPlaces,
                _ => Limit::WorldBusy,
            });
            return Err(refused);
        }
        queue.total += 1;
        if let Some(a) = player {
            queue.players += 1;
            *queue.by_player.entry(a.key.clone()).or_insert(0) += 1;
        }
        Ok((
            Place {
                queue: Arc::clone(&self.inner.waiting),
                player: player.map(|a| a.key.clone()),
            },
            ahead,
        ))
    }

    /// How many requests wait for the world, counting the one it works on.
    pub fn waiting(&self) -> usize {
        self.inner
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .total
    }

    /// Whether the worker's thread is running.
    pub fn is_running(&self) -> bool {
        self.lock().jobs.is_some()
    }

    /// Closes the worker once the requests already sent are done. The next
    /// request opens it again.
    pub fn close(&self) {
        self.lock().jobs = None;
    }

    /// Closes the worker, and waits until the requests already sent are
    /// done and its world is closed, e.g. when the server stops.
    pub fn close_and_wait(&self) {
        let thread = {
            let mut state = self.lock();
            state.jobs = None;
            state.thread.take()
        };
        // Waited for without the lock, which an idle thread may want.
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }

    /// Closes the worker for good, as its world is being removed: waits
    /// until the requests already sent are done and its world is closed, and
    /// refuses every request after, with `Removed`, never opening the world
    /// again. A request which got this worker before it was retired, and
    /// sends after, is refused too, so it is never answered by a world opened
    /// again only to be removed under it.
    pub fn retire(&self) {
        let thread = {
            let mut state = self.lock();
            state.retired = true;
            state.jobs = None;
            state.thread.take()
        };
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }

    /// Closes the worker for good, as the server stops, as `retire` does,
    /// but refusing with `ShutDown`: nothing which still holds it, such as a
    /// Discord poster, opens its world again after the server has closed
    /// it, which would keep its file from the next server to open it.
    pub fn shut(&self) {
        let thread = {
            let mut state = self.lock();
            state.shut = true;
            state.jobs = None;
            state.thread.take()
        };
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }

    fn lock(&self) -> MutexGuard<'_, State<S>> {
        self.inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn send(&self, job: Job<S>) -> Result<(), WorkerError> {
        let mut state = self.lock();
        if let Some(refused) = state.refused() {
            return Err(refused);
        }
        let job = match &state.jobs {
            Some(jobs) => match jobs.send(job) {
                Ok(()) => return Ok(()),
                // Its thread has gone, e.g. after a panic: start another.
                Err(SendError(job)) => job,
            },
            None => job,
        };
        let open = Arc::clone(&self.inner.open);
        let jobs = self.spawn(&mut state, move || open())?;
        jobs.send(job).map_err(|_| WorkerError::Stopped)
    }

    /// Starts a thread which opens the world with `open`, and waits until it
    /// is open.
    fn spawn(
        &self,
        state: &mut State<S>,
        open: impl FnOnce() -> Result<Game<S>, GameError> + Send + 'static,
    ) -> Result<Sender<Job<S>>, WorkerError> {
        // The last thread has no requests left to wait for, so it ends
        // without needing the lock held here (see `run`).
        if let Some(last) = state.thread.take() {
            let _ = last.join();
        }
        state.generation += 1;
        let generation = state.generation;
        let (jobs, received) = mpsc::channel();
        let (opened, wait) = mpsc::sync_channel(1);
        let inner = Arc::downgrade(&self.inner);
        // Opening the world is part of the request which opened it, though
        // its own thread does it; the jobs after carry their own spans
        let opening = tracing::info_span!("world opens");
        let thread = thread::Builder::new()
            .name(format!("world worker {generation}"))
            .spawn(move || {
                let game = opening.in_scope(open).map(|mut game| {
                    // A long stretch of time passes between its requests
                    game.set_parts(true);
                    game
                });
                // Ended now, as a span open would hold its request's open
                // too, for as long as the world is
                drop(opening);
                match game {
                    Ok(game) => {
                        let _ = opened.send(Ok(()));
                        run(game, &received, &inner, generation);
                    }
                    Err(e) => {
                        let _ = opened.send(Err(WorkerError::Open(e.to_string())));
                    }
                }
            })
            .map_err(|e| WorkerError::Open(e.to_string()))?;
        state.thread = Some(thread);
        wait.recv().map_err(|_| WorkerError::Stopped)??;
        state.jobs = Some(jobs.clone());
        Ok(jobs)
    }
}

/// `f`, run in a span of its own, a child of the request's, begun as it is
/// sent, so the span's time is its wait in the world's queue and its work
/// together: `ahead` says how many were before it, and `waited_ms` how long
/// it waited for them (see Traces, logs and metrics in docs/server/api-server.md).
fn traced<S: Storage + 'static, R>(
    ahead: usize,
    f: impl FnOnce(&mut Game<S>) -> R,
) -> impl FnOnce(&mut Game<S>) -> R {
    let span = tracing::info_span!(
        "world job",
        charming.ahead = crate::telemetry::number(ahead),
        charming.waited_ms = tracing::field::Empty,
    );
    let sent = Instant::now();
    move |game| {
        let waited = u64::try_from(sent.elapsed().as_millis()).unwrap_or(u64::MAX);
        crate::telemetry::waited(waited);
        // Only a request which reads is served while time passes in parts
        if game.passing_cause().is_some() {
            crate::telemetry::read_waited(waited);
        }
        span.record("charming.waited_ms", crate::telemetry::number(waited));
        span.in_scope(|| f(game))
    }
}

/// A request's place in a world's queue (see `Worker::queue`).
struct Place {
    queue: Arc<Mutex<Queue>>,
    /// The player it was taken for, if one.
    player: Option<String>,
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.total = queue.total.saturating_sub(1);
        if let Some(key) = self.player.take() {
            queue.players = queue.players.saturating_sub(1);
            if let Some(held) = queue.by_player.get_mut(&key) {
                *held = held.saturating_sub(1);
                if *held == 0 {
                    queue.by_player.remove(&key);
                }
            }
        }
    }
}

/// Who holds a world's places.
#[derive(Default)]
struct Queue {
    /// Every request sent and not yet done.
    total: usize,
    /// Those of named players, whom `GM_PLACES` are kept from.
    players: usize,
    /// How many each player holds.
    by_player: BTreeMap<String, usize>,
}

/// The worker's loop: one request at a time, until it is closed, idle, or
/// every handle to it is gone. While time passes in parts, the requests
/// which read are served between its parts, and the rest wait, in order.
fn run<S: Storage + 'static>(
    game: Game<S>,
    jobs: &Receiver<Job<S>>,
    inner: &Weak<Inner<S>>,
    generation: u64,
) {
    let mut game = Some(game);
    let mut waiting: VecDeque<Job<S>> = VecDeque::new();
    loop {
        let Some(g) = game.as_mut() else {
            return;
        };
        if g.passing().is_some() {
            let mut closed = false;
            loop {
                match jobs.try_recv() {
                    Ok(job) if job.reads => {
                        if !run_job(&mut game, job, inner) {
                            return;
                        }
                    }
                    Ok(job) => waiting.push_back(job),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        closed = true;
                        break;
                    }
                }
            }
            if !pass_part(&mut game, inner, waiting.len(), closed) {
                return;
            }
            continue;
        }
        let job = match waiting.pop_front() {
            Some(job) => job,
            None => match next_job(jobs, inner, generation) {
                Some(job) => job,
                None => return,
            },
        };
        if !run_job(&mut game, job, inner) {
            return;
        }
    }
}

/// Runs a request. If it panics, the world may have been part way through a
/// change, so it is opened again from what was committed, for the requests
/// which are waiting. Says whether there is a world to go on with.
fn run_job<S: Storage + 'static>(
    game: &mut Option<Game<S>>,
    job: Job<S>,
    inner: &Weak<Inner<S>>,
) -> bool {
    let Some(g) = game.as_mut() else {
        return false;
    };
    if catch_unwind(AssertUnwindSafe(|| (job.run)(g))).is_ok() {
        crate::telemetry::pages(g.take_page_counts());
        return true;
    }
    open_again(game, inner)
}

/// Opens the world again from its file, after a panic. Says whether it
/// opened.
fn open_again<S: Storage + 'static>(game: &mut Option<Game<S>>, inner: &Weak<Inner<S>>) -> bool {
    drop(game.take());
    let Some(inner) = inner.upgrade() else {
        return false;
    };
    match (inner.open)() {
        Ok(mut g) => {
            g.set_parts(true);
            *game = Some(g);
            true
        }
        Err(_) => false,
    }
}

/// Passes the next part of the stretch of time passing in parts: up to
/// `PART_MOST`, or `PART_LEAST` once a request waits to read, which is more
/// than the `waiting` held back are, and tells `on_part`. If the worker
/// is `closed`, the stretch stops where it has got to, and says so. Says
/// whether there is a world to go on with.
fn pass_part<S: Storage + 'static>(
    game: &mut Option<Game<S>>,
    inner: &Weak<Inner<S>>,
    waiting: usize,
    closed: bool,
) -> bool {
    let Some(g) = game.as_mut() else {
        return false;
    };
    let shared = inner.upgrade();
    let before = g.last_entry();
    // Each part of a stretch has its own trace, no request being its
    // parent, so the stretch's world and cause tie its parts together
    let amount = g.passing().map_or(0, |p| p.amount);
    let part = tracing::info_span!(
        "world passes time",
        charming.world = tracing::field::Empty,
        charming.stretch = g.passing_cause().map_or(0, crate::telemetry::number),
        charming.amount = crate::telemetry::number(amount),
        charming.passed = tracing::field::Empty,
        charming.held_back = crate::telemetry::number(waiting),
    );
    if let Some(world) = shared.as_ref().and_then(|i| i.world.get()) {
        part.record("charming.world", world.as_str());
    }
    let started = Instant::now();
    let passed = part.in_scope(|| {
        catch_unwind(AssertUnwindSafe(|| {
            if closed {
                return g.stop_passing("the world closed").map(|()| None);
            }
            let start = Instant::now();
            let queued = shared.as_ref().map(|i| Arc::clone(&i.waiting));
            let mut more = || {
                let ran = start.elapsed();
                let asked = queued.as_ref().is_some_and(|q| {
                    q.lock().unwrap_or_else(PoisonError::into_inner).total > waiting
                });
                ran < PART_MOST && !(asked && ran >= PART_LEAST)
            };
            g.pass_part(&mut more).map(Some)
        }))
    });
    // How far it got, which is all of it once it ends
    let passed_so_far = game
        .as_ref()
        .map_or(amount, |g| g.passing().map_or(amount, |p| p.passed));
    part.record("charming.passed", crate::telemetry::number(passed_so_far));
    crate::telemetry::part_passed(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX));
    match passed {
        Ok(Ok(_)) => {}
        // Nobody waits for its answer: the GM was answered as it began
        Ok(Err(e)) => tracing::error!("time stopped passing: {e}"),
        Err(_) => {
            tracing::error!("time stopped passing, as passing it panicked");
            return open_again(game, inner);
        }
    }
    if let (Some(g), Some(on_part)) = (game.as_mut(), shared.and_then(|i| i.on_part.clone())) {
        on_part(g, before);
    }
    true
}

/// The next request, or nothing if the worker is to end: it is closed, idle,
/// or every handle to it is gone.
fn next_job<S: Storage + 'static>(
    jobs: &Receiver<Job<S>>,
    inner: &Weak<Inner<S>>,
    generation: u64,
) -> Option<Job<S>> {
    loop {
        let Some(idle) = inner.upgrade().and_then(|i| i.idle) else {
            return jobs.recv().ok();
        };
        match jobs.recv_timeout(idle) {
            Ok(job) => return Some(job),
            Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => {}
        }
        let inner = inner.upgrade()?;
        // Not waited for: whoever holds the lock is sending a request, or has
        // closed this worker and may be waiting for it to end. Either way,
        // the next `recv` sees it.
        let mut state = match inner.state.try_lock() {
            Ok(state) => state,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => continue,
        };
        // Sent just before the lock was taken.
        if let Ok(job) = jobs.try_recv() {
            return Some(job);
        }
        if state.generation == generation {
            state.jobs = None;
        }
        return None;
    }
}
