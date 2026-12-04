use std::time::{Duration, Instant};

// A taskbar/desktop transition can precede the client focus event. Delay only
// the unmatched fallback when preserving the viewed profile is enabled.
#[derive(Default)]
pub struct DefaultFallback {
    since: Option<Instant>,
}
impl DefaultFallback {
    pub fn ready(&mut self, target: Option<&str>, preserve_client: bool, now: Instant) -> bool {
        match target {
            None => {
                self.since = None;
                false
            }
            Some("daily") if preserve_client => {
                let since = *self.since.get_or_insert(now);
                now.duration_since(since) >= Duration::from_millis(600)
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
    fn taskbar_transition_is_cancelled_on_client_focus_but_unbound_apps_still_revert() {
        let start = Instant::now();
        let mut gate = DefaultFallback::default();
        assert!(!gate.ready(Some("daily"), true, start));
        assert!(!gate.ready(None, true, start + Duration::from_millis(250)));
        assert!(!gate.ready(Some("daily"), true, start + Duration::from_millis(500)));
        assert!(gate.ready(Some("daily"), true, start + Duration::from_millis(1100)));
        assert!(gate.ready(Some("focus"), true, start + Duration::from_millis(1200)));
        assert!(!gate.ready(Some("daily"), true, start + Duration::from_millis(1300)));
        assert!(gate.ready(Some("daily"), false, start + Duration::from_millis(1400)));
    }
    #[test]
    fn returning_to_an_unchanged_bound_game_cancels_the_old_fallback_deadline() {
        let start = Instant::now();
        let mut gate = DefaultFallback::default();
        assert!(gate.ready(Some("game"), true, start));
        assert!(!gate.ready(Some("daily"), true, start + Duration::from_millis(250)));
        // No device write is needed when returning to that same game, but its
        // sample must still clear the pending unbound timer.
        assert!(gate.ready(Some("game"), true, start + Duration::from_millis(500)));
        assert!(!gate.ready(Some("daily"), true, start + Duration::from_millis(1000)));
        assert!(!gate.ready(None, true, start + Duration::from_millis(1250)));
        assert!(!gate.ready(Some("daily"), true, start + Duration::from_millis(1500)));
        assert!(gate.ready(Some("daily"), true, start + Duration::from_millis(2100)));
    }
}
