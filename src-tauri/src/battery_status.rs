//! Battery presentation and polling deadlines, independent of profile snapshots.
//! Only verified readings renew freshness. Radio sleep/one missed reply may use
//! the recent reading briefly; a transport change never borrows another mode's.
use crate::connection::Connection;
use std::time::{Duration, Instant};

const MAX_AGE: Duration = Duration::from_secs(90);

#[derive(Default)]
pub struct DisplayCache {
    mode: Option<Connection>,
    reading: Option<(u8, Instant)>,
}
impl DisplayCache {
    pub fn observe(&mut self, mode: Option<Connection>, percent: Option<u8>, now: Instant) {
        if mode.is_some() && mode != self.mode {
            self.clear();
        }
        let valid = percent.filter(|value| *value <= 100);
        if let Some(mode) = mode {
            self.mode = Some(mode);
            if mode != Connection::Wired {
                if let Some(percent) = valid {
                    self.reading = Some((percent, now));
                    return;
                }
            }
        }
        // A radio read can fail while an idle mouse sleeps. Bluetooth failures
        // stay unknown; neither Bluetooth nor wired may reuse a receiver value.
        if self.mode != Some(Connection::Radio) {
            self.reading = None;
        }
    }
    pub fn clear(&mut self) {
        self.mode = None;
        self.reading = None;
    }
    pub fn value(&self, now: Instant) -> Option<u8> {
        self.reading
            .filter(|(_, at)| now.saturating_duration_since(*at) < MAX_AGE)
            .map(|(value, _)| value)
    }
}

pub struct Poll {
    due: Instant,
}
impl Poll {
    pub fn new(now: Instant) -> Self {
        Self { due: now }
    }
    pub fn due(&self, now: Instant) -> bool {
        now >= self.due
    }
    pub fn request(&mut self, now: Instant) {
        self.due = now;
    }
    pub fn complete(&mut self, reading: Option<Option<u8>>, now: Instant) {
        // None means IO was busy; Some(None) means the device did not reply.
        let seconds = match reading {
            Some(Some(0..=100)) => 30,
            Some(_) => 5,
            None => 1,
        };
        self.due = now + Duration::from_secs(seconds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radio_failures_never_renew_freshness_and_expire_without_a_window() {
        let now = Instant::now();
        let mut cache = DisplayCache::default();
        cache.observe(Some(Connection::Radio), Some(81), now);
        for second in 1..90 {
            cache.observe(
                Some(Connection::Radio),
                None,
                now + Duration::from_secs(second),
            );
            assert_eq!(cache.value(now + Duration::from_secs(second)), Some(81));
        }
        assert_eq!(cache.value(now + MAX_AGE), None);
        cache.observe(Some(Connection::Radio), Some(80), now + MAX_AGE);
        assert_eq!(cache.value(now + MAX_AGE), Some(80));
        cache.observe(Some(Connection::Radio), Some(101), now + MAX_AGE);
        assert_eq!(cache.value(now + MAX_AGE * 2), None);
    }
    #[test]
    fn transport_changes_and_explicit_invalidation_never_reuse_old_percentages() {
        let now = Instant::now();
        let mut cache = DisplayCache::default();
        cache.observe(None, Some(80), now);
        assert_eq!(cache.value(now), None);
        cache.observe(Some(Connection::Radio), Some(0), now);
        assert_eq!(cache.value(now), Some(0));
        cache.observe(Some(Connection::Bluetooth), None, now);
        assert_eq!(cache.value(now), None);
        cache.observe(Some(Connection::Bluetooth), Some(70), now);
        assert_eq!(cache.value(now), Some(70));
        cache.observe(Some(Connection::Bluetooth), None, now);
        assert_eq!(cache.value(now), None);
        cache.observe(Some(Connection::Radio), None, now);
        assert_eq!(cache.value(now), None);
        cache.observe(Some(Connection::Radio), Some(60), now);
        cache.observe(Some(Connection::Wired), None, now);
        assert_eq!(cache.value(now), None);
        cache.observe(Some(Connection::Radio), Some(50), now);
        cache.clear();
        assert_eq!(cache.value(now), None);
    }
    #[test]
    fn missing_battery_retries_in_five_seconds_instead_of_thirty_and_busy_yields() {
        let now = Instant::now();
        let mut poll = Poll::new(now);
        assert!(poll.due(now));
        for (reading, delay) in [(Some(None), 5), (None, 1), (Some(Some(80)), 30)] {
            poll.complete(reading, now);
            assert!(!poll.due(now + Duration::from_secs(delay - 1)));
            assert!(poll.due(now + Duration::from_secs(delay)));
        }
        poll.request(now);
        assert!(poll.due(now));
    }
}
