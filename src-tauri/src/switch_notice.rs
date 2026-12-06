//! Runtime-only switch outcomes. The GUI consumes only the most recent result.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Switch,
    Battery,
}
#[derive(Clone, Copy)]
pub struct Policy {
    pub switches: bool,
    pub battery: bool,
}
impl Policy {
    pub fn allows(self, notice: &Notice) -> bool {
        match notice.kind {
            Kind::Switch => self.switches,
            Kind::Battery => self.battery,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub kind: Kind,
    /// Full sentence kept for logs and compatibility checks.
    pub text: String,
    /// Profile the switch targeted.
    pub name: String,
    /// Failure reason, present only when `failed` is true.
    pub detail: Option<String>,
    pub failed: bool,
}
impl Notice {
    pub fn battery(percent: u8) -> Self {
        Self {
            kind: Kind::Battery,
            text: format!("MT760 电量不足：{percent}%"),
            name: format!("MT760 剩余 {percent}%"),
            detail: None,
            failed: false,
        }
    }
}

#[derive(Default)]
pub struct Queue {
    pending: Option<Notice>,
    last_error: Option<(String, Instant)>,
}
impl Queue {
    pub fn record(&mut self, name: &str, error: Option<&str>, now: Instant) {
        let notice = Notice {
            kind: Kind::Switch,
            text: match error {
                Some(error) => format!("切换至「{name}」失败：{error}"),
                None => format!("已切换至：{name}"),
            },
            name: name.to_string(),
            detail: error.map(str::to_string),
            failed: error.is_some(),
        };
        if notice.failed {
            if self.last_error.as_ref().is_some_and(|(text, at)| {
                text == &notice.text && now.duration_since(*at) < Duration::from_secs(10)
            }) {
                return;
            }
            self.last_error = Some((notice.text.clone(), now));
        } else {
            self.last_error = None;
        }
        self.pending = Some(notice);
    }
    pub fn take(&mut self, enabled: bool) -> Option<Notice> {
        let notice = self.pending.take();
        if !enabled {
            self.last_error = None;
            return None;
        }
        notice
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_result_wins_and_disabled_results_are_discarded() {
        let mut q = Queue::default();
        let now = Instant::now();
        q.record("游戏配置", None, now);
        q.record("默认配置", None, now);
        assert_eq!(q.take(true).unwrap().text, "已切换至：默认配置");
        assert!(q.take(true).is_none());
        q.record("游戏配置", None, now);
        assert!(q.take(false).is_none());
        assert!(q.take(true).is_none());
    }
    #[test]
    fn repeated_failures_are_limited_and_success_resets_them() {
        let mut q = Queue::default();
        let now = Instant::now();
        q.record("游戏配置", Some("回读失败"), now);
        let error = q.take(true).unwrap();
        assert!(error.failed);
        assert_eq!(error.name, "游戏配置");
        assert_eq!(error.detail.as_deref(), Some("回读失败"));
        assert!(error.text.contains("回读失败"));
        q.record("游戏配置", Some("回读失败"), now + Duration::from_secs(5));
        assert!(q.take(true).is_none());
        q.record("游戏配置", Some("回读失败"), now + Duration::from_secs(10));
        assert!(q.take(true).is_some());
        q.record("游戏配置", None, now + Duration::from_secs(11));
        let ok = q.take(true).unwrap();
        assert!(!ok.failed);
        assert_eq!(ok.detail, None);
        q.record("游戏配置", Some("回读失败"), now + Duration::from_secs(12));
        assert!(q.take(true).unwrap().failed);
    }
}
