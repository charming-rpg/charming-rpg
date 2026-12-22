//! The work a picture asks: it is decoded to be checked, and cut into tiles
//! the first time one is asked for (see Pictures on layers in docs/server/api-server.md).
//! Either can take a second and a good deal of memory, and any player who may
//! see a layer can ask for a tile, so the work is limited: only a few
//! decodes and cuts run at once, whoever asks, and a picture is cut once
//! however many ask for its tiles together.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{OwnedMutexGuard, Semaphore, SemaphorePermit};

/// How many pictures are decoded or cut at once, in the whole server.
pub const AT_ONCE: usize = 2;

/// A picture, in a world, by its id.
type Picture = (String, u64);

pub struct PictureWork {
    permits: Semaphore,
    /// The pictures being cut, each with the lock whoever wants it holds.
    cutting: Mutex<BTreeMap<Picture, Arc<tokio::sync::Mutex<()>>>>,
    cuts: AtomicU64,
}

/// Held while a picture's tiles are looked for and, if there are none, cut,
/// so whoever asks next finds them.
pub struct Cutting<'a> {
    work: &'a PictureWork,
    key: Picture,
    lock: Arc<tokio::sync::Mutex<()>>,
    guard: Option<OwnedMutexGuard<()>>,
}

impl PictureWork {
    pub fn new() -> Self {
        PictureWork {
            permits: Semaphore::new(AT_ONCE),
            cutting: Mutex::new(BTreeMap::new()),
            cuts: AtomicU64::new(0),
        }
    }

    /// Waits for a turn to decode or cut a picture, held until dropped.
    pub async fn turn(&self) -> Option<SemaphorePermit<'_>> {
        // The semaphore is never closed, so this does not fail.
        self.permits.acquire().await.ok()
    }

    /// Waits until no one else is cutting this picture of this world.
    pub async fn cutting(&self, world: &str, picture: u64) -> Cutting<'_> {
        let key = (world.to_string(), picture);
        let lock = Arc::clone(
            self.cutting
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(key.clone())
                .or_default(),
        );
        let guard = Arc::clone(&lock).lock_owned().await;
        Cutting {
            work: self,
            key,
            lock,
            guard: Some(guard),
        }
    }

    /// Says a picture was cut.
    pub fn cut(&self) {
        self.cuts.fetch_add(1, Ordering::Relaxed);
    }

    /// How many pictures have been cut since the server started.
    pub fn cuts(&self) -> u64 {
        self.cuts.load(Ordering::Relaxed)
    }
}

impl Default for PictureWork {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Cutting<'_> {
    fn drop(&mut self) {
        self.guard = None;
        let mut cutting = self
            .work
            .cutting
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // Ours and the map's are the only holds when no one else waits.
        if Arc::strong_count(&self.lock) == 2 {
            cutting.remove(&self.key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_a_few_pictures_are_worked_on_at_once() {
        let work = PictureWork::new();
        let mut held = Vec::new();
        for _ in 0..AT_ONCE {
            held.push(work.turn().await);
        }
        let more = tokio::time::timeout(std::time::Duration::from_millis(50), work.turn()).await;
        assert!(more.is_err(), "a turn was given past the limit");
        held.pop();
        assert!(work.turn().await.is_some());
    }

    #[tokio::test]
    async fn a_picture_is_forgotten_once_nobody_is_cutting_it() {
        let work = PictureWork::new();
        drop(work.cutting("w", 1).await);
        let held = work.cutting.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(held.is_empty());
    }
}
