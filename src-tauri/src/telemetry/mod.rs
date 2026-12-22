//! The sampling engine. One dedicated OS thread owns all `sysinfo` state, so
//! the handles are never locked; only the finished results are shared.

pub mod bios;
pub mod cpu;
pub mod io_net;
pub mod memory;

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::error::{ErrorPayload, Result, TelemetryError};

pub const MIN_INTERVAL_MS: u64 = 500;
pub const MAX_INTERVAL_MS: u64 = 2_000;
pub const DEFAULT_INTERVAL_MS: u64 = 1_000;
pub const HISTORY_CAPACITY: usize = 180;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub sequence: u64,
    pub timestamp_ms: u64,
    /// Measured length of the interval that the rates cover.
    pub elapsed_ms: u64,
    pub uptime_secs: Option<u64>,
    pub cpu: cpu::CpuSnapshot,
    pub memory: memory::MemorySnapshot,
    pub disks: io_net::DiskSnapshot,
    pub network: io_net::NetworkSnapshot,
}

/// Compact time-series record; the full `Snapshot` is never retained.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPoint {
    pub sequence: u64,
    pub timestamp_ms: u64,
    /// True for the first sample after a pause, so charts break the line.
    pub gap: bool,
    pub cpu: f32,
    pub cores: Vec<f32>,
    pub load_one: Option<f64>,
    pub memory_percent: f32,
    pub swap_percent: f32,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub net_rx_bps: f64,
    pub net_tx_bps: f64,
}

impl HistoryPoint {
    fn from_snapshot(snapshot: &Snapshot, gap: bool) -> Self {
        let memory = &snapshot.memory;
        Self {
            sequence: snapshot.sequence,
            timestamp_ms: snapshot.timestamp_ms,
            gap,
            cpu: snapshot.cpu.usage_percent,
            cores: snapshot.cpu.cores.iter().map(|c| c.usage_percent).collect(),
            load_one: snapshot.cpu.load_average.map(|load| load.one),
            memory_percent: memory::percent(memory.used_bytes, memory.total_bytes),
            swap_percent: memory::percent(memory.swap_used_bytes, memory.swap_total_bytes),
            disk_read_bps: snapshot.disks.read_bps,
            disk_write_bps: snapshot.disks.write_bps,
            net_rx_bps: snapshot.network.rx_bps,
            net_tx_bps: snapshot.network.tx_bps,
        }
    }
}

/// Fixed-capacity ring buffer.
#[derive(Debug)]
pub struct History {
    points: VecDeque<HistoryPoint>,
    capacity: usize,
}

impl History {
    pub fn new(capacity: usize) -> Self {
        Self {
            points: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    pub fn push(&mut self, point: HistoryPoint) {
        if self.capacity == 0 {
            return;
        }
        while self.points.len() >= self.capacity {
            self.points.pop_front();
        }
        self.points.push_back(point);
    }

    pub fn to_vec(&self) -> Vec<HistoryPoint> {
        self.points.iter().cloned().collect()
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub interval_ms: u64,
    pub paused: bool,
    pub history_capacity: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bootstrap {
    pub snapshot: Option<Arc<Snapshot>>,
    pub history: Vec<HistoryPoint>,
    pub settings: Settings,
    pub error: Option<ErrorPayload>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Sample {
    pub snapshot: Arc<Snapshot>,
    pub point: HistoryPoint,
}

pub enum EngineEvent {
    Sample(Sample),
    Failed(ErrorPayload),
}

struct Shared {
    settings: Settings,
    latest: Option<Arc<Snapshot>>,
    history: History,
    error: Option<ErrorPayload>,
}

fn lock(shared: &Mutex<Shared>) -> Result<MutexGuard<'_, Shared>> {
    shared.lock().map_err(|_| TelemetryError::StatePoisoned)
}

/// Handle to the worker. Dropping it closes the channel, which stops the thread.
pub struct Engine {
    shared: Arc<Mutex<Shared>>,
    wake: Sender<()>,
}

impl Engine {
    pub fn spawn<F>(on_event: F) -> Result<Self>
    where
        F: Fn(EngineEvent) + Send + 'static,
    {
        let shared = Arc::new(Mutex::new(Shared {
            settings: Settings {
                interval_ms: DEFAULT_INTERVAL_MS,
                paused: false,
                history_capacity: HISTORY_CAPACITY,
            },
            latest: None,
            history: History::new(HISTORY_CAPACITY),
            error: None,
        }));
        let (wake, wake_rx) = mpsc::channel();
        let worker_state = Arc::clone(&shared);
        thread::Builder::new()
            .name("telemetry-sampler".into())
            .spawn(move || {
                if let Err(error) = run_worker(&worker_state, &wake_rx, &on_event) {
                    let payload = error.payload();
                    if let Ok(mut state) = lock(&worker_state) {
                        state.error = Some(payload.clone());
                    }
                    on_event(EngineEvent::Failed(payload));
                }
            })?;
        Ok(Self { shared, wake })
    }

    pub fn bootstrap(&self) -> Result<Bootstrap> {
        let state = lock(&self.shared)?;
        Ok(Bootstrap {
            snapshot: state.latest.clone(),
            history: state.history.to_vec(),
            settings: state.settings,
            error: state.error.clone(),
        })
    }

    pub fn latest(&self) -> Result<Arc<Snapshot>> {
        lock(&self.shared)?
            .latest
            .clone()
            .ok_or(TelemetryError::NotReady)
    }

    pub fn set_interval(&self, interval_ms: u64) -> Result<Settings> {
        if !(MIN_INTERVAL_MS..=MAX_INTERVAL_MS).contains(&interval_ms) {
            return Err(TelemetryError::InvalidInterval {
                got: interval_ms,
                min: MIN_INTERVAL_MS,
                max: MAX_INTERVAL_MS,
            });
        }
        self.update(|settings| settings.interval_ms = interval_ms)
    }

    pub fn set_paused(&self, paused: bool) -> Result<Settings> {
        self.update(|settings| settings.paused = paused)
    }

    fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let settings = {
            let mut state = lock(&self.shared)?;
            change(&mut state.settings);
            state.settings
        };
        self.wake
            .send(())
            .map_err(|_| TelemetryError::WorkerStopped)?;
        Ok(settings)
    }
}

struct Sampler {
    cpu: cpu::CpuSampler,
    memory: memory::MemorySampler,
    disks: io_net::DiskSampler,
    network: io_net::NetworkSampler,
    last: Instant,
}

impl Sampler {
    /// Creating the collectors also takes the baseline reading for all deltas.
    fn new() -> Result<Self> {
        Ok(Self {
            cpu: cpu::CpuSampler::new()?,
            memory: memory::MemorySampler::new()?,
            disks: io_net::DiskSampler::new()?,
            network: io_net::NetworkSampler::new()?,
            last: Instant::now(),
        })
    }

    /// Discard everything accumulated while paused.
    fn rebaseline(&mut self) {
        self.cpu.rebaseline();
        self.disks.sample(Duration::ZERO);
        self.network.sample(Duration::ZERO);
        self.last = Instant::now();
    }

    fn sample(&mut self, sequence: u64) -> Snapshot {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last);
        self.last = now;
        Snapshot {
            sequence,
            timestamp_ms: unix_millis(),
            elapsed_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
            uptime_secs: sysinfo::System::uptime().ok(),
            cpu: self.cpu.sample(),
            memory: self.memory.sample(),
            disks: self.disks.sample(elapsed),
            network: self.network.sample(elapsed),
        }
    }
}

fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

fn run_worker(
    shared: &Mutex<Shared>,
    wake: &Receiver<()>,
    on_event: &dyn Fn(EngineEvent),
) -> Result<()> {
    let mut sampler = Sampler::new()?;
    let mut sequence = 0_u64;
    let mut was_paused = false;
    let mut gap = false;

    loop {
        let settings = lock(shared)?.settings;

        if settings.paused {
            was_paused = true;
            if wake.recv().is_err() {
                return Ok(());
            }
            continue;
        }
        if was_paused {
            sampler.rebaseline();
            was_paused = false;
            gap = true;
        }

        // Deadline is relative to the previous sample, so changing the interval
        // takes effect immediately without producing a too-short delta.
        let deadline = sampler.last + Duration::from_millis(settings.interval_ms);
        match wake.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(()) => continue,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
            Err(RecvTimeoutError::Timeout) => {}
        }

        sequence += 1;
        let snapshot = Arc::new(sampler.sample(sequence));
        let point = HistoryPoint::from_snapshot(&snapshot, std::mem::take(&mut gap));
        {
            let mut state = lock(shared)?;
            // A pause may have arrived while we were sampling.
            if state.settings.paused {
                continue;
            }
            state.latest = Some(Arc::clone(&snapshot));
            state.history.push(point.clone());
        }
        // Emit outside the lock so IPC commands are never held up by it.
        on_event(EngineEvent::Sample(Sample { snapshot, point }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(sequence: u64) -> HistoryPoint {
        HistoryPoint {
            sequence,
            timestamp_ms: 0,
            gap: false,
            cpu: 0.0,
            cores: vec![],
            load_one: None,
            memory_percent: 0.0,
            swap_percent: 0.0,
            disk_read_bps: 0.0,
            disk_write_bps: 0.0,
            net_rx_bps: 0.0,
            net_tx_bps: 0.0,
        }
    }

    #[test]
    fn history_is_bounded_and_drops_oldest() {
        let mut history = History::new(3);
        (1..=10).for_each(|n| history.push(point(n)));
        let kept: Vec<u64> = history.to_vec().iter().map(|p| p.sequence).collect();
        assert_eq!(kept, [8, 9, 10]);
    }

    #[test]
    fn engine_samples_pauses_resumes_and_validates() {
        let (tx, rx) = mpsc::channel();
        let engine = Engine::spawn(move |event| {
            if let EngineEvent::Sample(sample) = event {
                let _ = tx.send(sample);
            }
        })
        .unwrap();
        assert!(engine.set_interval(100).is_err());
        assert!(engine.set_interval(5_000).is_err());
        engine.set_interval(500).unwrap();

        let timeout = Duration::from_secs(10);
        let first = rx.recv_timeout(timeout).unwrap();
        assert!(first.snapshot.memory.total_bytes > 0);
        assert!(!first.snapshot.cpu.cores.is_empty());
        assert!(first.snapshot.elapsed_ms >= 450);

        engine.set_paused(true).unwrap();
        thread::sleep(Duration::from_millis(300));
        while rx.try_recv().is_ok() {}
        assert!(rx.recv_timeout(Duration::from_millis(1_200)).is_err());

        engine.set_paused(false).unwrap();
        let resumed = rx.recv_timeout(timeout).unwrap();
        assert!(resumed.point.gap);
        // The paused time must not be folded into the rate window.
        assert!(resumed.snapshot.elapsed_ms < 1_200);
        assert!(engine.bootstrap().unwrap().history.len() <= HISTORY_CAPACITY);
    }
}
