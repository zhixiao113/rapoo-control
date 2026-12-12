//! One reminder per low-battery period. Missing readings and reconnects do not
//! re-arm it; a verified recovery above the threshold plus 5% does.
#[derive(Default)]
pub struct Reminder {
    policy: Option<(bool, u8)>,
    notified: bool,
}
impl Reminder {
    pub fn observe(&mut self, enabled: bool, threshold: u8, percent: Option<u8>) -> Option<u8> {
        if self.policy != Some((enabled, threshold)) {
            self.policy = Some((enabled, threshold));
            self.notified = false;
        }
        if !enabled {
            return None;
        }
        let percent = percent.filter(|value| *value <= 100)?;
        if percent >= threshold.saturating_add(5) {
            self.notified = false;
        }
        if percent <= threshold && !self.notified {
            self.notified = true;
            Some(percent)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_disconnect_and_jitter_do_not_repeat_a_low_battery_reminder() {
        let mut r = Reminder::default();
        assert_eq!(r.observe(true, 20, Some(20)), Some(20));
        for reading in [Some(19), None, Some(20), Some(22), Some(0), Some(101)] {
            assert_eq!(r.observe(true, 20, reading), None);
        }
        assert_eq!(r.observe(true, 20, Some(25)), None);
        assert_eq!(r.observe(true, 20, Some(10)), Some(10));
    }
    #[test]
    fn disabled_and_unknown_values_never_alert_and_explicit_policy_changes_rearm() {
        let mut r = Reminder::default();
        assert_eq!(r.observe(false, 20, Some(10)), None);
        assert_eq!(r.observe(true, 20, None), None);
        assert_eq!(r.observe(true, 20, Some(101)), None);
        assert_eq!(r.observe(true, 20, Some(10)), Some(10));
        assert_eq!(r.observe(true, 15, Some(10)), Some(10));
    }
}
