//! Always-on MT760 raw-movement telemetry. The Windows adapter counts only
//! movement reports from the active radio receiver's top-level HID collection.
//! No input is injected, consumed, intercepted or written to the device.
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicUsize, Ordering},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const SAMPLE: Duration = Duration::from_millis(250);
const HISTORY: Duration = Duration::from_secs(60);
const IDLE: Duration = Duration::from_millis(500);
const ANOMALY_AFTER: Duration = Duration::from_secs(1);
const MAX_SAMPLES: usize = 240;
const MAX_EVENTS: usize = 20;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub at_ms: u64,
    pub hz: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Anomaly {
    pub at_ms: u64,
    pub minimum_hz: u32,
    pub maximum_interval_ms: u32,
    pub duration_ms: u32,
    pub polling: u32,
    #[serde(default = "recovered_by_default")]
    pub recovered: bool,
    #[serde(default)]
    pub active: bool,
}
fn recovered_by_default() -> bool {
    true
}
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub connected: bool,
    pub moving: bool,
    pub current_hz: u32,
    pub average_hz: u32,
    pub fluctuation_hz: u32,
    pub peak_hz: u32,
    pub polling: u32,
    pub samples: Vec<Sample>,
    pub anomalies: Vec<Anomaly>,
}
impl Default for Snapshot {
    fn default() -> Self {
        Self {
            connected: false,
            moving: false,
            current_hz: 0,
            average_hz: 0,
            fluctuation_hz: 0,
            peak_hz: 0,
            polling: 1000,
            samples: Vec::new(),
            anomalies: Vec::new(),
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct Movement {
    count: u32,
    maximum_interval: Duration,
}
#[derive(Clone, Debug)]
struct ActiveAnomaly {
    started: Instant,
    at_ms: u64,
    minimum_hz: u32,
    maximum_interval: Duration,
}
#[derive(Debug)]
pub struct Monitor {
    window: VecDeque<(Instant, Movement)>,
    recent: VecDeque<(Instant, Sample)>,
    anomalies: VecDeque<Anomaly>,
    last_report: Option<Instant>,
    current: u32,
    active: Option<ActiveAnomaly>,
    recorded: bool,
    alerted: bool,
    polling: u32,
    connected: bool,
    threshold_percent: u8,
    alert_seconds: u8,
    persisted_anomalies: Vec<Anomaly>,
    anomalies_dirty_since: Option<Instant>,
}
impl Default for Monitor {
    fn default() -> Self {
        Self {
            window: VecDeque::new(),
            recent: VecDeque::new(),
            anomalies: VecDeque::new(),
            last_report: None,
            current: 0,
            active: None,
            recorded: false,
            alerted: false,
            polling: 1000,
            connected: true,
            threshold_percent: 80,
            alert_seconds: 3,
            persisted_anomalies: Vec::new(),
            anomalies_dirty_since: None,
        }
    }
}
fn wall_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(u64::MAX)
}
fn hz(count: u32, elapsed: Duration) -> u32 {
    if elapsed.is_zero() {
        0
    } else {
        (f64::from(count) / elapsed.as_secs_f64()).round() as u32
    }
}
impl Monitor {
    pub fn record(&mut self, now: Instant, interval: Duration) {
        if !self.connected {
            return;
        }
        if self
            .last_report
            .is_some_and(|last| now.duration_since(last) > IDLE)
        {
            self.finish(now);
        }
        self.last_report = Some(now);
        if interval.is_zero() || interval > IDLE {
            return;
        }
        if let Some(entry) = self.window.back_mut() {
            if now.duration_since(entry.0) < SAMPLE {
                entry.1.count += 1;
                entry.1.maximum_interval = entry.1.maximum_interval.max(interval);
                return;
            }
        }
        self.window.push_back((
            now,
            Movement {
                count: 1,
                maximum_interval: interval,
            },
        ));
        while self.window.len() > MAX_SAMPLES {
            self.window.pop_front();
        }
    }
    fn rates_since(&self, since: Instant) -> Vec<(Instant, u32, Duration)> {
        self.window
            .iter()
            .filter(|(at, _)| *at >= since)
            .map(|(at, movement)| (*at, hz(movement.count, SAMPLE), movement.maximum_interval))
            .collect()
    }
    pub fn tick(&mut self, now: Instant, connected: bool, polling: u32) {
        if self.connected != connected {
            self.interrupt(now);
            self.connected = connected;
            self.current = 0;
            self.active = None;
            self.recorded = false;
            self.alerted = false;
            self.window.clear();
            self.recent.clear();
            if !connected {
                self.last_report = None;
                return;
            }
        }
        if self.polling != polling {
            self.interrupt(now);
            self.window.clear();
            self.recent.clear();
        }
        self.polling = polling;
        let rates = self.rates_since(now.checked_sub(2 * SAMPLE).unwrap_or(now));
        // A 250ms bin is only complete once its start + SAMPLE <= now. The
        // newest bin is still being filled and must be excluded, otherwise a
        // partial bin undercounts and produces false low-rate alerts.
        let completed: Vec<_> = rates
            .iter()
            .filter(|(at, _, _)| *at + SAMPLE <= now)
            .collect();
        let mut sum = 0u32;
        for (_, rate, _) in &completed {
            sum += *rate;
        }
        self.current = if self.moving(now) && !completed.is_empty() {
            (sum / completed.len() as u32).min(10000)
        } else {
            0
        };
        while self
            .recent
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > HISTORY)
        {
            self.recent.pop_front();
        }
        if self.current > 0 {
            self.recent.push_back((
                now,
                Sample {
                    at_ms: wall_time(),
                    hz: self.current,
                },
            ));
            while self
                .recent
                .front()
                .is_some_and(|(at, _)| now.duration_since(*at) > HISTORY)
                || self.recent.len() > MAX_SAMPLES
            {
                self.recent.pop_front();
            }
        }
        if !self.moving(now) {
            self.interrupt(now);
            return;
        }
        let threshold = polling.saturating_mul(u32::from(self.threshold_percent)) / 100;
        if self.current > 0 && self.current < threshold {
            let maximum_interval = rates
                .iter()
                .map(|(_, _, interval)| *interval)
                .max()
                .unwrap_or_default();
            if self.active.is_none() {
                self.active = Some(ActiveAnomaly {
                    started: now,
                    at_ms: wall_time(),
                    minimum_hz: self.current,
                    maximum_interval,
                });
                self.recorded = false;
                self.alerted = false;
            } else if let Some(active) = self.active.as_mut() {
                active.minimum_hz = active.minimum_hz.min(self.current);
                active.maximum_interval = active.maximum_interval.max(maximum_interval);
            }
            // Record one event per uninterrupted anomaly without clearing it.
            let duration = now.saturating_duration_since(self.active.as_ref().unwrap().started);
            if !self.recorded && duration >= ANOMALY_AFTER {
                let active = self.active.as_ref().unwrap().clone();
                self.push_anomaly(&active, duration, false, true, true);
                self.recorded = true;
            } else if self.recorded {
                let active = self.active.as_ref().unwrap().clone();
                self.push_anomaly(&active, duration, false, true, false);
            }
        } else if self.current >= threshold && self.active.is_some() {
            // Only a measured recovery clears an active anomaly. current==0
            // means no valid sample (transition frame), which must not abort
            // an in-progress anomaly.
            self.finish(now);
        }
        while self
            .recent
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at) > HISTORY)
        {
            self.recent.pop_front();
        }
    }
    fn push_anomaly(
        &mut self,
        active: &ActiveAnomaly,
        duration: Duration,
        recovered: bool,
        is_active: bool,
        new_event: bool,
    ) {
        let anomaly = Anomaly {
            at_ms: active.at_ms,
            minimum_hz: active.minimum_hz,
            maximum_interval_ms: active
                .maximum_interval
                .as_millis()
                .try_into()
                .unwrap_or(u32::MAX),
            duration_ms: duration.as_millis().try_into().unwrap_or(u32::MAX),
            polling: self.polling,
            recovered,
            active: is_active,
        };
        if new_event {
            self.anomalies.push_back(anomaly);
        } else if let Some(existing) = self.anomalies.back_mut() {
            *existing = anomaly;
        }
        while self.anomalies.len() > MAX_EVENTS {
            self.anomalies.pop_front();
        }
        self.anomalies_dirty_since.get_or_insert_with(Instant::now);
    }
    fn finish(&mut self, now: Instant) {
        if let Some(active) = self.active.take() {
            let duration = now.saturating_duration_since(active.started);
            if !self.recorded && duration >= ANOMALY_AFTER {
                self.push_anomaly(&active, duration, true, false, true);
            } else if self.recorded {
                if let Some(event) = self.anomalies.back_mut() {
                    event.recovered = true;
                    event.active = false;
                    event.duration_ms = duration.as_millis().try_into().unwrap_or(u32::MAX);
                    self.anomalies_dirty_since.get_or_insert_with(Instant::now);
                }
            }
        }
        self.recorded = false;
        self.alerted = false;
    }
    fn interrupt(&mut self, now: Instant) {
        if let Some(active) = self.active.take() {
            let duration = now.saturating_duration_since(active.started);
            if duration >= ANOMALY_AFTER {
                if self.recorded {
                    if let Some(event) = self.anomalies.back_mut() {
                        event.active = false;
                        event.recovered = false;
                        event.duration_ms = duration.as_millis().try_into().unwrap_or(u32::MAX);
                        self.anomalies_dirty_since.get_or_insert_with(Instant::now);
                    }
                } else {
                    self.push_anomaly(&active, duration, false, false, true);
                }
            }
        }
        self.recorded = false;
        self.alerted = false;
    }
    pub fn moving(&self, now: Instant) -> bool {
        self.last_report
            .is_some_and(|last| now.saturating_duration_since(last) <= IDLE)
    }
    pub fn snapshot(&self, now: Instant) -> Snapshot {
        let rates: Vec<u32> = self.recent.iter().map(|(_, sample)| sample.hz).collect();
        let minimum = rates.iter().copied().min().unwrap_or(0);
        let maximum = rates.iter().copied().max().unwrap_or(0);
        Snapshot {
            connected: self.connected,
            moving: self.connected && self.moving(now),
            current_hz: if self.moving(now) { self.current } else { 0 },
            average_hz: if rates.is_empty() {
                0
            } else {
                rates.iter().sum::<u32>() / rates.len() as u32
            },
            fluctuation_hz: maximum.saturating_sub(minimum),
            peak_hz: maximum,
            polling: self.polling,
            samples: self
                .recent
                .iter()
                .map(|(_, sample)| sample.clone())
                .collect(),
            anomalies: self.anomalies.iter().cloned().collect(),
        }
    }
    pub fn take_alert(&mut self, now: Instant) -> bool {
        if !self.alerted
            && self.active.as_ref().is_some_and(|active| {
                now.saturating_duration_since(active.started)
                    >= Duration::from_secs(u64::from(self.alert_seconds))
            })
        {
            self.alerted = true;
            true
        } else {
            false
        }
    }
}
#[derive(Clone, Default)]
pub struct Store {
    inner: Arc<Mutex<Monitor>>,
}
impl Store {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn snapshot(&self) -> Snapshot {
        self.inner.lock().unwrap().snapshot(Instant::now())
    }
    pub fn restore(&self, anomalies: Vec<Anomaly>) {
        let mut monitor = self.inner.lock().unwrap();
        monitor.anomalies = anomalies
            .into_iter()
            .filter(|event| {
                [125, 250, 500, 1000].contains(&event.polling)
                    && event.minimum_hz > 0
                    && event.minimum_hz <= 10000
                    && event.maximum_interval_ms <= 60000
                    && event.duration_ms >= 1000
            })
            .rev()
            .take(MAX_EVENTS)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        monitor.persisted_anomalies = monitor.anomalies.iter().cloned().collect();
    }
    pub fn anomalies(&self) -> Vec<Anomaly> {
        self.inner
            .lock()
            .unwrap()
            .anomalies
            .iter()
            .cloned()
            .collect()
    }
    fn record(&self, at: Instant, interval: Duration) {
        self.inner.lock().unwrap().record(at, interval);
    }
    fn tick(&self, connected: bool, polling: u32) {
        self.inner
            .lock()
            .unwrap()
            .tick(Instant::now(), connected, polling);
    }
    fn set_alert_policy(&self, threshold_percent: u8, duration_seconds: u8) {
        let mut monitor = self.inner.lock().unwrap();
        monitor.threshold_percent =
            if (50..=95).contains(&threshold_percent) && threshold_percent % 5 == 0 {
                threshold_percent
            } else {
                80
            };
        monitor.alert_seconds = if [3, 5, 10].contains(&duration_seconds) {
            duration_seconds
        } else {
            3
        };
    }
    fn take_alert(&self) -> bool {
        self.inner.lock().unwrap().take_alert(Instant::now())
    }
    fn finish(&self) {
        self.inner.lock().unwrap().interrupt(Instant::now());
    }
    fn take_dirty_anomalies(&self, now: Instant) -> Option<Vec<Anomaly>> {
        let mut monitor = self.inner.lock().unwrap();
        let dirty_since = monitor.anomalies_dirty_since?;
        if now.saturating_duration_since(dirty_since) < Duration::from_secs(1) {
            return None;
        }
        monitor.anomalies_dirty_since = None;
        let anomalies: Vec<_> = monitor.anomalies.iter().cloned().collect();
        if anomalies == monitor.persisted_anomalies {
            return None;
        }
        monitor.persisted_anomalies = anomalies.clone();
        Some(anomalies)
    }
}

pub enum Message {
    Move { at: Instant, interval: Duration },
    Stop,
}
fn process_message(message: Message, store: &Store) -> bool {
    match message {
        Message::Move { at, interval } => {
            store.record(at, interval);
            false
        }
        Message::Stop => {
            store.finish();
            true
        }
    }
}
pub struct Service {
    pub window: Arc<AtomicUsize>,
    sender: Option<mpsc::SyncSender<Message>>,
    worker: Mutex<Option<thread::JoinHandle<()>>>,
}
impl Service {
    pub fn stopped() -> Self {
        Self {
            window: Arc::new(AtomicUsize::new(0)),
            sender: None,
            worker: Mutex::new(None),
        }
    }
    pub fn start(store: Store, app: tauri::AppHandle) -> Self {
        let (sender, receiver) = mpsc::sync_channel::<Message>(8192);
        let worker = thread::spawn(move || {
            use tauri::{Emitter, Manager};
            let mut last_tick = Instant::now();
            let mut last_emit = Instant::now() - Duration::from_secs(1);
            loop {
                match receiver.recv_timeout(Duration::from_millis(100)) {
                    Ok(message) => {
                        if process_message(message, &store) {
                            break;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        store.finish();
                        break;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
                let mut stop = false;
                for _ in 0..8192 {
                    match receiver.try_recv() {
                        Ok(message) => {
                            if process_message(message, &store) {
                                stop = true;
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                if stop {
                    break;
                }
                let now = Instant::now();
                if now.duration_since(last_tick) >= SAMPLE {
                    let core = app.state::<Arc<crate::controller::Controller>>();
                    let (connected, polling, alert, threshold, duration) = core.telemetry_policy();
                    store.set_alert_policy(threshold, duration);
                    store.tick(connected, polling);
                    if let Some(records) = store.take_dirty_anomalies(now) {
                        if let Err(error) = core.persist_telemetry_records(records) {
                            crate::log_background(&format!("回报率记录保存失败：{error}"));
                        }
                    }
                    if alert && store.take_alert() {
                        core.push_signal_notice();
                    }
                    last_tick = now;
                }
                if now.duration_since(last_emit) >= Duration::from_millis(500) {
                    if app.get_webview_window("main").is_some() {
                        let _ = app.emit("polling-rate", store.snapshot());
                    }
                    last_emit = now;
                }
            }
        });
        Self {
            window: Arc::new(AtomicUsize::new(0)),
            sender: Some(sender),
            worker: Mutex::new(Some(worker)),
        }
    }
    pub fn sender(&self) -> Option<mpsc::SyncSender<Message>> {
        self.sender.clone()
    }
    /// Signals both loops to stop and waits for the telemetry worker. The Raw
    /// Input thread watches `window` reaching zero and posts WM_STOP itself.
    pub fn stop(&self) {
        self.window.store(0, Ordering::Relaxed);
        if let Some(sender) = self.sender.as_ref() {
            let _ = sender.send(Message::Stop);
        }
        if let Some(worker) = self.worker.lock().unwrap().take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn moving(monitor: &mut Monitor, start: Instant, seconds: u32, rate: u32, polling: u32) {
        let interval = Duration::from_secs_f64(1.0 / f64::from(rate));
        let steps = seconds * rate;
        let mut next_tick = start + SAMPLE;
        for index in 0..steps {
            let at = start + interval * index;
            monitor.record(at, interval);
            // Advance state on 250ms boundaries using a time threshold rather
            // than modulo arithmetic, which is unreliable for fractional rates.
            if at >= next_tick {
                monitor.tick(at, true, polling);
                next_tick += SAMPLE;
            }
        }
    }
    #[test]
    fn stable_movement_produces_real_frequency_and_rolling_metrics() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 3, 1000, 1000);
        let snapshot = monitor.snapshot(start + Duration::from_secs(3));
        assert!((970..=1030).contains(&snapshot.current_hz));
        assert!(snapshot.moving);
        assert!(snapshot.peak_hz >= snapshot.current_hz - 40);
        assert!(snapshot.anomalies.is_empty());
        assert!(!monitor.take_alert(start + Duration::from_secs(3)));
    }
    #[test]
    fn idle_and_disconnect_are_not_anomalies_or_alerts() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 2, 1000, 1000);
        let idle = start + Duration::from_secs(8);
        monitor.tick(idle, true, 1000);
        assert_eq!(monitor.snapshot(idle).current_hz, 0);
        assert!(monitor.snapshot(idle).anomalies.is_empty());
        monitor.tick(idle, false, 1000);
        assert!(monitor.snapshot(idle).samples.is_empty());
        assert!(!monitor.take_alert(idle));
    }
    #[test]
    fn sustained_low_rate_records_one_anomaly_and_one_alert_until_recovery() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 2, 1000, 1000);
        moving(&mut monitor, start + Duration::from_secs(2), 5, 500, 1000);
        let at = start + Duration::from_secs(7);
        monitor.tick(at, true, 1000);
        assert_eq!(monitor.snapshot(at).anomalies.len(), 1);
        assert!(monitor.take_alert(at));
        assert!(!monitor.take_alert(at));
        moving(&mut monitor, at, 2, 1000, 1000);
        monitor.tick(at + Duration::from_secs(2), true, 1000);
        moving(&mut monitor, at + Duration::from_secs(2), 4, 500, 1000);
        monitor.tick(at + Duration::from_secs(6), true, 1000);
        assert!(monitor.take_alert(at + Duration::from_secs(6)));
    }
    #[test]
    fn bounded_history_and_events_do_not_grow_forever() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 75, 1000, 1000);
        assert!(
            monitor
                .snapshot(start + Duration::from_secs(75))
                .samples
                .len()
                <= MAX_SAMPLES
        );
        for index in 0..30 {
            let at = start + Duration::from_secs(100 + index * 10);
            moving(&mut monitor, at, 2, 300, 1000);
            monitor.tick(at + Duration::from_secs(3), true, 1000);
        }
        assert_eq!(monitor.snapshot(Instant::now()).anomalies.len(), MAX_EVENTS);
    }
    #[test]
    fn rate_change_clears_mixed_samples_and_uses_the_new_target() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 2, 1000, 1000);
        assert!(!monitor
            .snapshot(start + Duration::from_secs(2))
            .samples
            .is_empty());
        monitor.tick(start + Duration::from_secs(2), true, 500);
        let snapshot = monitor.snapshot(start + Duration::from_secs(2));
        assert!(snapshot.samples.is_empty());
        assert_eq!(snapshot.polling, 500);
        assert_eq!(snapshot.current_hz, 0);
    }
    #[test]
    fn recorded_anomaly_updates_while_active_and_closes_on_recovery() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 2, 1000, 1000);
        moving(&mut monitor, start + Duration::from_secs(2), 5, 500, 1000);
        let active_at = start + Duration::from_secs(7);
        monitor.tick(active_at, true, 1000);
        let active = monitor.snapshot(active_at).anomalies;
        assert_eq!(active.len(), 1);
        assert!(!active[0].recovered);
        assert!(active[0].active);
        let previous_duration = active[0].duration_ms;

        moving(&mut monitor, active_at, 2, 1000, 1000);
        let recovered_at = active_at + Duration::from_secs(2);
        monitor.tick(recovered_at, true, 1000);
        let events = monitor.snapshot(recovered_at).anomalies;
        assert_eq!(events.len(), 1);
        assert!(events[0].recovered);
        assert!(!events[0].active);
        assert!(events[0].duration_ms >= previous_duration);
    }
    #[test]
    fn idle_period_prunes_history_and_disconnected_queue_is_ignored() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 2, 1000, 1000);
        let idle = start + Duration::from_secs(63);
        monitor.tick(idle, true, 1000);
        assert!(monitor.snapshot(idle).samples.is_empty());
        monitor.tick(idle, false, 1000);
        monitor.record(idle + Duration::from_millis(10), Duration::from_millis(1));
        let snapshot = monitor.snapshot(idle + Duration::from_millis(20));
        assert!(!snapshot.connected);
        assert!(!snapshot.moving);
        assert_eq!(snapshot.current_hz, 0);
        assert!(snapshot.samples.is_empty());
    }
    #[test]
    fn disconnect_marks_an_active_anomaly_as_interrupted() {
        let start = Instant::now();
        let mut monitor = Monitor::default();
        moving(&mut monitor, start, 2, 1000, 1000);
        moving(&mut monitor, start + Duration::from_secs(2), 5, 500, 1000);
        let at = start + Duration::from_secs(7);
        monitor.tick(at, true, 1000);
        monitor.tick(at + Duration::from_millis(20), false, 1000);
        let event = monitor
            .snapshot(at + Duration::from_millis(20))
            .anomalies
            .pop()
            .unwrap();
        assert!(!event.active);
        assert!(!event.recovered);
    }
}
