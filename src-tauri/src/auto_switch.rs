use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForegroundSample {
    pub process: String,
    pub title: String,
    pub revision: u64,
    pub window: usize,
    pub path: String,
}
pub fn completed_sample(sample: ForegroundSample, current: bool) -> Option<ForegroundSample> {
    current.then_some(sample)
}

/// Coalesce device broadcasts and resume events. An event arriving while a
/// recovery is running remains pending until that newer epoch is processed.
pub struct RecoveryGate {
    observed: u64,
    pending: Option<(u64, Instant)>,
    attempts: u8,
}
impl RecoveryGate {
    pub fn new(epoch: u64) -> Self {
        Self {
            observed: epoch,
            pending: None,
            attempts: 0,
        }
    }
    pub fn observe(&mut self, epoch: u64, now: Instant) -> bool {
        if epoch == self.observed {
            return false;
        }
        self.observed = epoch;
        self.attempts = 0;
        self.pending = Some((epoch, now + Duration::from_millis(500)));
        true
    }
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub fn ready(&self, now: Instant) -> Option<u64> {
        self.pending
            .filter(|(_, due)| now >= *due)
            .map(|(epoch, _)| epoch)
    }
    pub fn complete(&mut self, epoch: u64, read: bool, now: Instant) {
        if self.pending.is_some_and(|(pending, _)| pending == epoch) {
            self.attempts += 1;
            self.pending = if read || self.attempts >= 3 {
                None
            } else {
                Some((epoch, now + Duration::from_secs(1)))
            };
        }
    }
}

/// One device job at a time. The caller keeps sampling foreground state and
/// schedules the latest sample after this slot completes; no stale FIFO.
pub struct BackgroundTask<T> {
    receiver: Option<std::sync::mpsc::Receiver<T>>,
}
impl<T: Send + 'static> BackgroundTask<T> {
    pub fn new() -> Self {
        Self { receiver: None }
    }
    pub fn busy(&self) -> bool {
        self.receiver.is_some()
    }
    pub fn start(&mut self, work: impl FnOnce() -> T + Send + 'static) -> bool {
        if self.busy() {
            return false;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        self.receiver = Some(receiver);
        tauri::async_runtime::spawn_blocking(move || {
            let _ = sender.send(work());
        });
        true
    }
    pub fn poll(&mut self) -> Option<Result<T, String>> {
        use std::sync::mpsc::TryRecvError;
        match self.receiver.as_ref()?.try_recv() {
            Ok(result) => {
                self.receiver = None;
                Some(Ok(result))
            }
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                Some(Err("后台设备任务意外退出".into()))
            }
        }
    }
}

// Brief visits to unbound windows must not reset the mouse configuration.
// A bound application or preserved client focus cancels the fallback deadline.
#[derive(Default)]
pub struct DefaultFallback {
    since: Option<Instant>,
}
impl DefaultFallback {
    pub fn ready(&mut self, target: Option<&str>, now: Instant) -> bool {
        match target {
            None => {
                self.since = None;
                false
            }
            Some("daily") => {
                let since = *self.since.get_or_insert(now);
                now.duration_since(since) >= Duration::from_millis(1500)
            }
            Some(_) => {
                self.since = None;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_coalesces_broadcasts_without_losing_new_events_during_slow_work() {
        let now = Instant::now();
        let mut gate = RecoveryGate::new(0);
        assert!(gate.observe(1, now));
        assert_eq!(gate.ready(now + Duration::from_millis(499)), None);
        assert_eq!(gate.ready(now + Duration::from_millis(500)), Some(1));
        assert!(gate.observe(2, now + Duration::from_millis(600)));
        gate.complete(1, true, now + Duration::from_millis(700));
        assert!(gate.pending());
        assert_eq!(gate.ready(now + Duration::from_millis(1100)), Some(2));
        gate.complete(2, false, now + Duration::from_millis(1100));
        assert_eq!(gate.ready(now + Duration::from_millis(2099)), None);
        assert_eq!(gate.ready(now + Duration::from_millis(2100)), Some(2));
        gate.complete(2, true, now + Duration::from_millis(2100));
        assert!(!gate.pending());
        assert!(!gate.observe(2, now + Duration::from_secs(10)));
        assert!(gate.observe(3, now + Duration::from_secs(11)));
        for second in [12, 13, 14] {
            assert_eq!(gate.ready(now + Duration::from_secs(second)), Some(3));
            gate.complete(3, false, now + Duration::from_secs(second));
        }
        assert!(
            !gate.pending(),
            "an unplugged device must not retry forever"
        );
    }
    #[test]
    fn another_window_of_the_same_app_is_not_a_completed_foreground_sample() {
        let before = ForegroundSample {
            path: String::new(),
            process: "chrome.exe".into(),
            title: String::new(),
            revision: 3,
            window: 10,
        };
        let after = ForegroundSample {
            window: 11,
            ..before.clone()
        };
        assert_ne!(before, after);
    }
    #[test]
    fn cancelled_a_to_b_to_a_sample_is_not_marked_completed() {
        let a = ForegroundSample {
            path: String::new(),
            process: "game.exe".into(),
            title: String::new(),
            revision: 3,
            window: 10,
        };
        assert!(completed_sample(a.clone(), false).is_none());
        assert_eq!(completed_sample(a.clone(), true), Some(a));
    }
    fn completed<T: Send + 'static>(work: &mut BackgroundTask<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(result) = work.poll() {
                return result.unwrap();
            }
            assert!(Instant::now() < deadline, "worker did not finish");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    #[test]
    fn slow_device_work_leaves_sampling_free_and_never_queues_obsolete_targets() {
        let mut work = BackgroundTask::new();
        let (release, blocked) = std::sync::mpsc::channel();
        assert!(work.start(move || {
            blocked.recv().unwrap();
            "a"
        }));
        assert!(work.poll().is_none());
        let mut latest = "a";
        for target in ["b", "c"] {
            latest = target; // Foreground samples continue while device work waits.
            assert!(!work.start(move || target));
        }
        release.send(()).unwrap();
        assert_eq!(completed(&mut work), "a");
        assert!(work.start(move || latest));
        assert_eq!(completed(&mut work), "c");
        assert!(!work.busy());
    }
    #[test]
    fn unbound_fallback_waits_1500ms_and_preserved_client_focus_cancels_it() {
        let start = Instant::now();
        let mut gate = DefaultFallback::default();
        assert!(!gate.ready(Some("daily"), start));
        assert!(!gate.ready(Some("daily"), start + Duration::from_millis(1499)));
        assert!(gate.ready(Some("daily"), start + Duration::from_millis(1500)));
        assert!(!gate.ready(None, start + Duration::from_millis(1600)));
        assert!(!gate.ready(Some("daily"), start + Duration::from_millis(1700)));
        assert!(!gate.ready(Some("daily"), start + Duration::from_millis(3199)));
        assert!(gate.ready(Some("daily"), start + Duration::from_millis(3200)));
    }
    #[test]
    fn returning_to_an_unchanged_bound_game_cancels_the_old_fallback_deadline() {
        let start = Instant::now();
        let mut gate = DefaultFallback::default();
        assert!(gate.ready(Some("game"), start));
        assert!(!gate.ready(Some("daily"), start + Duration::from_millis(250)));
        // Even an unchanged game sample must cancel the pending deadline.
        assert!(gate.ready(Some("game"), start + Duration::from_millis(1500)));
        assert!(!gate.ready(Some("daily"), start + Duration::from_millis(1750)));
        assert!(!gate.ready(Some("daily"), start + Duration::from_millis(3249)));
        assert!(gate.ready(Some("daily"), start + Duration::from_millis(3250)));
        assert!(gate.ready(Some("other-bound-app"), start + Duration::from_millis(3300)));
    }
}
