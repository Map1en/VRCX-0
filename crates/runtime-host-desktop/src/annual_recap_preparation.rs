use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use vrcx_0_application_core::Error as ApplicationError;
use vrcx_0_host_desktop::background_thread::spawn_background_thread;

use crate::Result;

const READINESS_POLL: Duration = Duration::from_secs(5);
const UNREACHABLE_SCREENSHOTS_WAIT: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotIndex {
    Settled,
    Scanning,
    Unreachable,
}

pub trait AnnualRecapReadiness {
    fn database_available(&self) -> bool;
    fn screenshot_index(&self) -> ScreenshotIndex;
    fn rescan_screenshots(&self);
}

#[derive(Default)]
struct Claim {
    generation: u64,
    owner: String,
}

fn lock_claim(claim: &Mutex<Claim>) -> MutexGuard<'_, Claim> {
    claim.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone)]
pub struct AnnualRecapCancellation {
    claim: Arc<Mutex<Claim>>,
    generation: u64,
}

impl AnnualRecapCancellation {
    pub fn is_cancelled(&self) -> bool {
        lock_claim(&self.claim).generation != self.generation
    }

    fn ensure_wanted(&self) -> Result<()> {
        if self.is_cancelled() {
            return Err(cancelled());
        }
        Ok(())
    }
}

fn cancelled() -> crate::Error {
    ApplicationError::Custom("annual recap preparation cancelled".into()).into()
}

pub struct AnnualRecapPreparation {
    poll: Duration,
    unreachable_wait: Duration,
    flight: tokio::sync::Mutex<()>,
    claim: Arc<Mutex<Claim>>,
}

struct ReadinessWait {
    started: Instant,
    folder_lost: bool,
}

pub struct AnnualRecapTurn<'a> {
    _flight: tokio::sync::MutexGuard<'a, ()>,
    cancellation: AnnualRecapCancellation,
}

impl AnnualRecapTurn<'_> {
    pub async fn run<T, F>(self, work: F) -> Result<T>
    where
        T: Send + 'static,
        F: FnOnce(AnnualRecapCancellation) -> Result<T> + Send + 'static,
    {
        self.cancellation.ensure_wanted()?;
        let cancellation = self.cancellation.clone();
        run_in_background(move || work(cancellation)).await
    }
}

impl Default for AnnualRecapPreparation {
    fn default() -> Self {
        Self::with_timing(READINESS_POLL, UNREACHABLE_SCREENSHOTS_WAIT)
    }
}

impl AnnualRecapPreparation {
    fn with_timing(poll: Duration, unreachable_wait: Duration) -> Self {
        Self {
            poll,
            unreachable_wait,
            flight: tokio::sync::Mutex::new(()),
            claim: Arc::default(),
        }
    }

    fn claim(&self, owner: &str) -> AnnualRecapCancellation {
        let mut claim = lock_claim(&self.claim);
        if claim.owner != owner {
            claim.generation += 1;
            claim.owner = owner.to_string();
        }
        AnnualRecapCancellation {
            claim: self.claim.clone(),
            generation: claim.generation,
        }
    }

    pub async fn turn<S>(
        &self,
        owner: &str,
        readiness: &(dyn AnnualRecapReadiness + Sync),
        snapshot_exists: S,
    ) -> Result<AnnualRecapTurn<'_>>
    where
        S: FnOnce() -> Result<bool> + Send + 'static,
    {
        let cancellation = self.claim(owner);
        let flight = self.flight.lock().await;
        cancellation.ensure_wanted()?;
        if !run_in_background(snapshot_exists).await? {
            let mut wait = ReadinessWait {
                started: Instant::now(),
                folder_lost: false,
            };
            while !self.ready(readiness, &mut wait) {
                cancellation.ensure_wanted()?;
                tokio::time::sleep(self.poll).await;
            }
        }
        cancellation.ensure_wanted()?;
        Ok(AnnualRecapTurn {
            _flight: flight,
            cancellation,
        })
    }

    fn ready(
        &self,
        readiness: &(dyn AnnualRecapReadiness + Sync),
        wait: &mut ReadinessWait,
    ) -> bool {
        if !readiness.database_available() {
            return false;
        }
        match readiness.screenshot_index() {
            ScreenshotIndex::Settled if wait.folder_lost => {
                wait.folder_lost = false;
                readiness.rescan_screenshots();
                false
            }
            ScreenshotIndex::Settled => true,
            ScreenshotIndex::Scanning => false,
            ScreenshotIndex::Unreachable => {
                wait.folder_lost = true;
                wait.started.elapsed() >= self.unreachable_wait
            }
        }
    }
}

async fn run_in_background<T, F>(work: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    let (sender, receiver) = tokio::sync::oneshot::channel();
    spawn_background_thread("annual-recap", move || {
        let _ = sender.send(work());
    })
    .map_err(|error| ApplicationError::Custom(format!("annual recap thread: {error}")))?;
    receiver
        .await
        .map_err(|_| ApplicationError::Custom("annual recap thread stopped".into()))?
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    #[derive(Default)]
    struct Readiness {
        database: AtomicBool,
        screenshots: AtomicBool,
        unreachable: AtomicBool,
        scan_requests: AtomicUsize,
        rescans: AtomicUsize,
    }

    impl Readiness {
        fn open() -> Self {
            let readiness = Self::default();
            readiness.database.store(true, Ordering::SeqCst);
            readiness.screenshots.store(true, Ordering::SeqCst);
            readiness
        }
    }

    impl AnnualRecapReadiness for Readiness {
        fn database_available(&self) -> bool {
            self.database.load(Ordering::SeqCst)
        }

        fn screenshot_index(&self) -> ScreenshotIndex {
            self.scan_requests.fetch_add(1, Ordering::SeqCst);
            if self.unreachable.load(Ordering::SeqCst) {
                ScreenshotIndex::Unreachable
            } else if self.screenshots.load(Ordering::SeqCst) {
                ScreenshotIndex::Settled
            } else {
                ScreenshotIndex::Scanning
            }
        }

        fn rescan_screenshots(&self) {
            self.rescans.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn preparation() -> Arc<AnnualRecapPreparation> {
        Arc::new(AnnualRecapPreparation::with_timing(
            Duration::from_millis(5),
            Duration::from_millis(60),
        ))
    }

    async fn wait_for_index_check(readiness: &Readiness) {
        tokio::time::timeout(Duration::from_secs(10), async {
            while readiness.scan_requests.load(Ordering::SeqCst) == 0 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .expect("screenshot index was never checked");
    }

    async fn build(
        preparation: &AnnualRecapPreparation,
        owner: &str,
        readiness: &Readiness,
        snapshot: bool,
    ) -> Result<String> {
        let owner_name = owner.to_string();
        preparation
            .turn(owner, readiness, move || Ok(snapshot))
            .await?
            .run(move |_| Ok(owner_name))
            .await
    }

    #[tokio::test]
    async fn builds_once_the_screenshot_index_settles() {
        let preparation = preparation();
        let readiness = Arc::new(Readiness::open());
        readiness.screenshots.store(false, Ordering::SeqCst);
        let waiting = {
            let preparation = preparation.clone();
            let readiness = readiness.clone();
            tokio::spawn(async move { build(&preparation, "usr_a", &readiness, false).await })
        };
        wait_for_index_check(&readiness).await;
        assert!(!waiting.is_finished());

        readiness.screenshots.store(true, Ordering::SeqCst);
        assert_eq!(waiting.await.unwrap().unwrap(), "usr_a");
    }

    #[tokio::test]
    async fn an_unreachable_photos_folder_is_waited_for_only_a_while() {
        let preparation = preparation();
        let readiness = Arc::new(Readiness::open());
        readiness.unreachable.store(true, Ordering::SeqCst);
        let waiting = {
            let preparation = preparation.clone();
            let readiness = readiness.clone();
            tokio::spawn(async move { build(&preparation, "usr_a", &readiness, false).await })
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(!waiting.is_finished());

        assert_eq!(waiting.await.unwrap().unwrap(), "usr_a");
    }

    #[tokio::test]
    async fn a_photos_folder_that_comes_back_is_scanned_again_first() {
        let preparation = Arc::new(AnnualRecapPreparation::with_timing(
            Duration::from_millis(5),
            Duration::from_secs(60),
        ));
        let readiness = Arc::new(Readiness::open());
        readiness.unreachable.store(true, Ordering::SeqCst);
        let waiting = {
            let preparation = preparation.clone();
            let readiness = readiness.clone();
            tokio::spawn(async move { build(&preparation, "usr_a", &readiness, false).await })
        };
        wait_for_index_check(&readiness).await;
        assert_eq!(readiness.rescans.load(Ordering::SeqCst), 0);
        readiness.unreachable.store(false, Ordering::SeqCst);

        assert_eq!(waiting.await.unwrap().unwrap(), "usr_a");
        assert_eq!(readiness.rescans.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_existing_snapshot_skips_the_wait() {
        let preparation = preparation();
        let readiness = Readiness::default();
        assert_eq!(
            build(&preparation, "usr_a", &readiness, true)
                .await
                .unwrap(),
            "usr_a"
        );
        assert_eq!(readiness.scan_requests.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn another_owner_cancels_the_previous_owner() {
        let preparation = preparation();
        let readiness = Arc::new(Readiness::open());
        readiness.database.store(false, Ordering::SeqCst);
        let first = {
            let preparation = preparation.clone();
            let readiness = readiness.clone();
            tokio::spawn(async move { build(&preparation, "usr_a", &readiness, false).await })
        };
        tokio::time::sleep(Duration::from_millis(20)).await;
        let second = {
            let preparation = preparation.clone();
            let readiness = readiness.clone();
            tokio::spawn(async move { build(&preparation, "usr_b", &readiness, false).await })
        };
        assert!(first.await.unwrap().is_err());
        readiness.database.store(true, Ordering::SeqCst);
        assert_eq!(second.await.unwrap().unwrap(), "usr_b");
    }

    #[tokio::test]
    async fn a_running_build_sees_the_owner_change() {
        let preparation = preparation();
        let readiness = Readiness::open();
        let turn = preparation
            .turn("usr_a", &readiness, || Ok(true))
            .await
            .unwrap();
        let cancellation = turn.cancellation.clone();
        drop(turn);
        assert!(!cancellation.is_cancelled());
        preparation.claim("usr_a");
        assert!(!cancellation.is_cancelled());
        preparation.claim("usr_b");
        assert!(cancellation.is_cancelled());
    }
}
