use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{CpuRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

use crate::error::Result;

/// Walking the process table is the costliest step, so it runs less often.
const PROCESS_REFRESH: Duration = Duration::from_secs(2);
const TOP_PROCESSES: usize = 12;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuSnapshot {
    pub usage_percent: f32,
    pub cores: Vec<CoreSample>,
    pub brand: String,
    pub physical_cores: Option<usize>,
    /// `None` on Windows, which has no native load average.
    pub load_average: Option<LoadAverage>,
    pub processes: ProcessSummary,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreSample {
    pub name: String,
    pub usage_percent: f32,
    pub frequency_mhz: Option<u64>,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct LoadAverage {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSummary {
    pub process_count: usize,
    pub thread_count: Option<u64>,
    /// Processes whose thread count the OS let us read.
    pub thread_coverage: usize,
    pub own_threads: Option<u32>,
    pub own_resident_bytes: Option<u64>,
    pub own_virtual_bytes: Option<u64>,
    pub top: Vec<ProcessSample>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessSample {
    pub pid: u32,
    pub name: String,
    /// 100 = one logical core fully busy.
    pub cpu_percent: f32,
    pub threads: Option<u32>,
    pub resident_bytes: u64,
    pub virtual_bytes: u64,
}

pub struct CpuSampler {
    system: System,
    brand: String,
    physical_cores: Option<usize>,
    processes: ProcessSummary,
    processes_at: Instant,
}

fn cpu_kind() -> CpuRefreshKind {
    CpuRefreshKind::nothing().with_usage().with_frequency()
}

fn process_kind() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .without_tasks()
}

impl CpuSampler {
    pub fn new() -> Result<Self> {
        let mut system = System::new_with_specifics(RefreshKind::nothing().with_cpu(cpu_kind()))?;
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, process_kind());
        let brand = system
            .cpus()
            .first()
            .map(|cpu| cpu.brand().trim().to_owned())
            .filter(|brand| !brand.is_empty())
            .unwrap_or_else(|| "Unavailable".to_owned());
        Ok(Self {
            system,
            brand,
            physical_cores: System::physical_core_count().ok(),
            processes: ProcessSummary::default(),
            // Already due, so the first sample carries a process table.
            processes_at: Instant::now()
                .checked_sub(PROCESS_REFRESH)
                .unwrap_or_else(Instant::now),
        })
    }

    pub fn rebaseline(&mut self) {
        self.system.refresh_cpu_specifics(cpu_kind());
    }

    pub fn sample(&mut self) -> CpuSnapshot {
        self.system.refresh_cpu_specifics(cpu_kind());
        if self.processes_at.elapsed() >= PROCESS_REFRESH {
            self.processes = self.sample_processes();
            self.processes_at = Instant::now();
        }
        let cores = self
            .system
            .cpus()
            .iter()
            .map(|cpu| CoreSample {
                name: cpu.name().to_owned(),
                usage_percent: clamp_percent(cpu.usage()),
                frequency_mhz: Some(cpu.frequency()).filter(|mhz| *mhz > 0),
            })
            .collect();
        CpuSnapshot {
            usage_percent: clamp_percent(self.system.global_cpu_usage()),
            cores,
            brand: self.brand.clone(),
            physical_cores: self.physical_cores,
            load_average: load_average(),
            processes: self.processes.clone(),
        }
    }

    fn sample_processes(&mut self) -> ProcessSummary {
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, process_kind());
        let processes = self.system.processes();
        let pids: Vec<u32> = processes.keys().map(|pid| pid.as_u32()).collect();
        let threads: HashMap<u32, u32> = thread_counts(&pids);
        let own_pid = std::process::id();

        let mut top: Vec<ProcessSample> = processes
            .iter()
            .map(|(pid, process)| ProcessSample {
                pid: pid.as_u32(),
                name: process.name().to_string_lossy().into_owned(),
                cpu_percent: process.cpu_usage(),
                threads: threads.get(&pid.as_u32()).copied(),
                resident_bytes: process.memory(),
                virtual_bytes: process.virtual_memory(),
            })
            .collect();
        let own = top.iter().find(|p| p.pid == own_pid).cloned();
        top.sort_by(|a, b| {
            b.cpu_percent
                .total_cmp(&a.cpu_percent)
                .then_with(|| b.resident_bytes.cmp(&a.resident_bytes))
        });
        top.truncate(TOP_PROCESSES);

        ProcessSummary {
            process_count: pids.len(),
            thread_count: (!threads.is_empty())
                .then(|| threads.values().map(|n| u64::from(*n)).sum()),
            thread_coverage: threads.len(),
            own_threads: own.as_ref().and_then(|p| p.threads),
            own_resident_bytes: own.as_ref().map(|p| p.resident_bytes),
            own_virtual_bytes: own.as_ref().map(|p| p.virtual_bytes),
            top,
        }
    }
}

fn clamp_percent(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 100.0)
    } else {
        0.0
    }
}

#[cfg(not(target_os = "windows"))]
fn load_average() -> Option<LoadAverage> {
    System::load_average().ok().map(|load| LoadAverage {
        one: load.one,
        five: load.five,
        fifteen: load.fifteen,
    })
}

#[cfg(target_os = "windows")]
fn load_average() -> Option<LoadAverage> {
    None
}

/// Field 20 of `/proc/<pid>/stat`. The command name (field 2) may contain spaces
/// and parentheses, so parsing starts after the last `)`.
#[cfg(any(target_os = "linux", test))]
fn parse_stat_threads(stat: &str) -> Option<u32> {
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_ascii_whitespace().nth(17)?.parse().ok()
}

#[cfg(target_os = "linux")]
fn thread_counts(pids: &[u32]) -> HashMap<u32, u32> {
    pids.iter()
        .filter_map(|&pid| {
            let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
            Some((pid, parse_stat_threads(&stat)?))
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn thread_counts(pids: &[u32]) -> HashMap<u32, u32> {
    pids.iter()
        .filter_map(|&pid| {
            let raw_pid = libc::c_int::try_from(pid).ok()?;
            let size = libc::c_int::try_from(size_of::<libc::proc_taskinfo>()).ok()?;
            // SAFETY: `proc_taskinfo` is plain data, so all-zero is valid.
            let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
            // SAFETY: the buffer is exactly `size` bytes and outlives the call.
            let written = unsafe {
                libc::proc_pidinfo(
                    raw_pid,
                    libc::PROC_PIDTASKINFO,
                    0,
                    (&raw mut info).cast(),
                    size,
                )
            };
            // A short write means the process exited or access was refused.
            (written == size).then_some((pid, u32::try_from(info.pti_threadnum).ok()?))
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn thread_counts(_pids: &[u32]) -> HashMap<u32, u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let mut counts = HashMap::new();
    // SAFETY: no pointers are passed; the handle is checked before use.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return counts;
    }
    // SAFETY: PROCESSENTRY32W is plain data, so all-zero is valid.
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
    // SAFETY: `snapshot` is valid and `entry.dwSize` is set as the API requires.
    let mut more = unsafe { Process32FirstW(snapshot, &mut entry) };
    while more != 0 {
        counts.insert(entry.th32ProcessID, entry.cntThreads);
        // SAFETY: same invariants as above.
        more = unsafe { Process32NextW(snapshot, &mut entry) };
    }
    // SAFETY: the handle came from CreateToolhelp32Snapshot and is closed once.
    unsafe { CloseHandle(snapshot) };
    counts
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
fn thread_counts(_pids: &[u32]) -> HashMap<u32, u32> {
    HashMap::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_thread_count_past_awkward_command_names() {
        let stat = "42 (a ) b) S 1 42 42 0 -1 4194560 100 0 0 0 5 3 0 0 20 0 7 0 12345 1000 10";
        assert_eq!(parse_stat_threads(stat), Some(7));
        assert_eq!(parse_stat_threads("garbage"), None);
    }
}
