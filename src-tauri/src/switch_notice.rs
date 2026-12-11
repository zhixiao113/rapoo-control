//! Runtime-only switch outcomes. The GUI consumes only the most recent result.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Switch,
    Battery,
    Signal,
}
#[derive(Clone)]
pub struct Policy {
    pub switches: bool,
    pub battery: bool,
    pub signal: bool,
    pub active_id: Option<String>,
}
impl Policy {
    pub fn allows(&self, notice: &Notice) -> bool {
        match notice.kind {
            Kind::Switch => {
                self.switches
                    && (notice.failed
                        || (notice.profile_id.as_deref() != Some("daily")
                            && notice.profile_id.is_some()
                            && notice.profile_id == self.active_id))
            }
            Kind::Battery => self.battery,
            Kind::Signal => self.signal,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub kind: Kind,
    pub profile_id: Option<String>,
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
            profile_id: None,
            text: format!("MT760 电量不足：{percent}%"),
            name: format!("MT760 剩余 {percent}%"),
            detail: None,
            failed: false,
        }
    }
    pub fn signal() -> Self {
        Self {
            kind: Kind::Signal,
            profile_id: None,
            text: "MT760 回报率持续偏低，信号可能不稳".into(),
            name: "回报率异常".into(),
            detail: None,
            failed: false,
        }
    }
}

#[derive(Default)]
pub struct Queue {
    pending: Option<Notice>,
    last_error: Option<(String, Instant)>,
    recent_successes: Vec<(String, Instant)>,
}
impl Queue {
    pub fn record(&mut self, id: &str, name: &str, error: Option<&str>, now: Instant) {
        if error.is_none() {
            self.last_error = None;
            self.pending = None;
            self.recent_successes
                .retain(|(_, at)| now.duration_since(*at) < Duration::from_secs(10));
            if id == "daily" || self.recent_successes.iter().any(|(recent, _)| recent == id) {
                return;
            }
            self.recent_successes.push((id.to_owned(), now));
        }
        let notice = Notice {
            kind: Kind::Switch,
            profile_id: Some(id.to_owned()),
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
        }
        self.pending = Some(notice);
    }
    pub fn take(&mut self, enabled: bool) -> Option<Notice> {
        let notice = self.pending.take();
        if !enabled {
            self.last_error = None;
            self.recent_successes.clear();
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
        q.record("game", "游戏配置", None, now);
        q.record("custom", "默认配置", None, now);
        assert_eq!(q.take(true).unwrap().text, "已切换至：默认配置");
        assert!(q.take(true).is_none());
        q.record("game", "游戏配置", None, now + Duration::from_secs(10));
        assert!(q.take(false).is_none());
        assert!(q.take(true).is_none());
    }
    #[test]
    fn repeated_failures_are_limited_and_success_resets_them() {
        let mut q = Queue::default();
        let now = Instant::now();
        q.record("game", "游戏配置", Some("回读失败"), now);
        let error = q.take(true).unwrap();
        assert!(error.failed);
        assert_eq!(error.name, "游戏配置");
        assert_eq!(error.detail.as_deref(), Some("回读失败"));
        assert!(error.text.contains("回读失败"));
        q.record(
            "game",
            "游戏配置",
            Some("回读失败"),
            now + Duration::from_secs(5),
        );
        assert!(q.take(true).is_none());
        q.record(
            "game",
            "游戏配置",
            Some("回读失败"),
            now + Duration::from_secs(10),
        );
        assert!(q.take(true).is_some());
        q.record("game", "游戏配置", None, now + Duration::from_secs(11));
        let ok = q.take(true).unwrap();
        assert!(!ok.failed);
        assert_eq!(ok.detail, None);
        q.record(
            "game",
            "游戏配置",
            Some("回读失败"),
            now + Duration::from_secs(12),
        );
        assert!(q.take(true).unwrap().failed);
    }
    #[test]
    fn default_is_silent_by_id_and_same_custom_profile_is_limited_across_other_switches() {
        let mut q = Queue::default();
        let now = Instant::now();
        q.record("game", "游戏配置", None, now);
        q.record("daily", "已重命名的默认配置", None, now);
        assert!(
            q.take(true).is_none(),
            "silent default cancels the queued success"
        );
        q.record("other", "默认配置", None, now + Duration::from_secs(1));
        assert_eq!(q.take(true).unwrap().profile_id.as_deref(), Some("other"));
        q.record("game", "改名后的游戏", None, now + Duration::from_secs(9));
        assert!(q.take(true).is_none());
        q.record("game", "改名后的游戏", None, now + Duration::from_secs(10));
        assert_eq!(q.take(true).unwrap().name, "改名后的游戏");
        q.record(
            "daily",
            "默认",
            Some("保存失败"),
            now + Duration::from_secs(11),
        );
        assert!(
            q.take(true).unwrap().failed,
            "default failures must remain visible"
        );
        q.record(
            "game",
            "游戏",
            Some("回读失败"),
            now + Duration::from_secs(12),
        );
        assert!(
            q.take(true).unwrap().failed,
            "success throttling must not suppress errors"
        );
        q.take(false);
        q.record("game", "游戏", None, now + Duration::from_secs(13));
        assert!(
            q.take(true).is_some(),
            "disabling clears success throttling"
        );
    }
    #[test]
    fn active_profile_policy_discards_old_success_but_keeps_failure_and_battery() {
        let now = Instant::now();
        let mut q = Queue::default();
        q.record("game", "游戏", None, now);
        let success = q.take(true).unwrap();
        let mut policy = Policy {
            switches: true,
            battery: true,
            signal: true,
            active_id: Some("game".into()),
        };
        assert!(policy.allows(&success));
        policy.active_id = Some("daily".into());
        assert!(!policy.allows(&success));
        assert!(policy.allows(&Notice::battery(15)));
        q.record("game", "游戏", Some("回读失败"), now);
        assert!(policy.allows(&q.take(true).unwrap()));
        policy.switches = false;
        assert!(!policy.allows(&success));
    }
}
