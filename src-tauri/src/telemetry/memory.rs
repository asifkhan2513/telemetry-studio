use serde::Serialize;
use sysinfo::{MemoryRefreshKind, RefreshKind, System};

use crate::error::Result;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemorySnapshot {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub available_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    /// The OS's own pressure signal, when it has one.
    pub pressure: Option<Pressure>,
    /// Platform-specific counters. Contents differ by OS by design.
    pub details: Vec<MemoryDetail>,
    pub cgroup: Option<CgroupMemory>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pressure {
    pub source: &'static str,
    pub level: PressureLevel,
    pub reading: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PressureLevel {
    Normal,
    Elevated,
    Critical,
}

#[derive(Debug, Clone, Serialize)]
pub struct MemoryDetail {
    pub label: &'static str,
    pub bytes: u64,
    pub hint: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CgroupMemory {
    pub limit_bytes: u64,
    pub free_bytes: u64,
}

pub fn percent(part: u64, whole: u64) -> f32 {
    if whole == 0 {
        0.0
    } else {
        ((part as f64 / whole as f64) * 100.0).clamp(0.0, 100.0) as f32
    }
}

pub struct MemorySampler {
    system: System,
}

impl MemorySampler {
    pub fn new() -> Result<Self> {
        let kind = RefreshKind::nothing().with_memory(MemoryRefreshKind::everything());
        Ok(Self {
            system: System::new_with_specifics(kind)?,
        })
    }

    pub fn sample(&mut self) -> MemorySnapshot {
        self.system.refresh_memory();
        let s = &self.system;
        MemorySnapshot {
            total_bytes: s.total_memory(),
            used_bytes: s.used_memory(),
            free_bytes: s.free_memory(),
            available_bytes: s.available_memory(),
            swap_total_bytes: s.total_swap(),
            swap_used_bytes: s.used_swap(),
            pressure: platform::pressure(),
            details: platform::details(),
            cgroup: s.cgroup_limits().map(|limits| CgroupMemory {
                limit_bytes: limits.total_memory,
                free_bytes: limits.free_memory,
            }),
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::{MemoryDetail, Pressure, PressureLevel, parse_meminfo, parse_psi};

    const FIELDS: &[(&str, &str, &str)] = &[
        ("Cached", "Page cache", "File data the kernel can reclaim"),
        ("Buffers", "Buffers", "Block device metadata"),
        ("Shmem", "Shared memory", "tmpfs and shared mappings"),
        ("Slab", "Kernel slab", "Kernel object caches"),
        ("Dirty", "Dirty pages", "Waiting to be written to disk"),
        (
            "AnonPages",
            "Anonymous pages",
            "Heap and stack memory of processes",
        ),
        (
            "PageTables",
            "Page tables",
            "Cost of mapping virtual addresses",
        ),
        (
            "Committed_AS",
            "Committed address space",
            "Memory promised to processes",
        ),
        (
            "CommitLimit",
            "Commit limit",
            "Enforced only in strict overcommit mode",
        ),
        (
            "VmallocTotal",
            "Kernel vmalloc range",
            "Virtual range, not physical memory",
        ),
    ];

    pub fn details() -> Vec<MemoryDetail> {
        let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
            return Vec::new();
        };
        let values = parse_meminfo(&text);
        FIELDS
            .iter()
            .filter_map(|&(key, label, hint)| {
                values
                    .get(key)
                    .map(|&bytes| MemoryDetail { label, bytes, hint })
            })
            .collect()
    }

    /// Pressure Stall Information, kernel 4.20+ with PSI enabled.
    pub fn pressure() -> Option<Pressure> {
        let text = std::fs::read_to_string("/proc/pressure/memory").ok()?;
        let (some, full) = parse_psi(&text)?;
        // These thresholds are this app's choice; the kernel defines none.
        let level = if full >= 5.0 || some >= 40.0 {
            PressureLevel::Critical
        } else if some >= 10.0 {
            PressureLevel::Elevated
        } else {
            PressureLevel::Normal
        };
        Some(Pressure {
            source: "Linux pressure stall information, 10 s average",
            level,
            reading: format!("some tasks stalled {some:.1}%, all tasks stalled {full:.1}%"),
        })
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{MemoryDetail, Pressure, PressureLevel};

    pub fn details() -> Vec<MemoryDetail> {
        Vec::new()
    }

    pub fn pressure() -> Option<Pressure> {
        let mut value: libc::c_int = 0;
        let mut size: libc::size_t = size_of::<libc::c_int>();
        // SAFETY: name is NUL-terminated; `value` and `size` describe one c_int.
        let status = unsafe {
            libc::sysctlbyname(
                c"kern.memorystatus_vm_pressure_level".as_ptr(),
                (&raw mut value).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if status != 0 {
            return None;
        }
        let level = match value {
            1 => PressureLevel::Normal,
            2 => PressureLevel::Elevated,
            4 => PressureLevel::Critical,
            _ => return None,
        };
        Some(Pressure {
            source: "macOS memory status level",
            level,
            reading: format!("kernel level {value}"),
        })
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::{MemoryDetail, Pressure, PressureLevel};
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    fn status() -> Option<MEMORYSTATUSEX> {
        // SAFETY: plain data; dwLength is set before the call as required.
        let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        // SAFETY: `status` is a valid, correctly sized output buffer.
        (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status)
    }

    pub fn details() -> Vec<MemoryDetail> {
        let mut out = Vec::new();
        let size = size_of::<PERFORMANCE_INFORMATION>() as u32;
        // SAFETY: plain data output buffer of the size passed.
        let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: as above.
        if unsafe { GetPerformanceInfo(&mut info, size) } != 0 {
            let page = info.PageSize as u64;
            let mut push = |label, pages: usize, hint| {
                out.push(MemoryDetail {
                    label,
                    bytes: pages as u64 * page,
                    hint,
                });
            };
            push(
                "Committed",
                info.CommitTotal,
                "Memory promised to processes",
            );
            push("Commit limit", info.CommitLimit, "RAM plus page files");
            push("System cache", info.SystemCache, "Reclaimable file cache");
            push("Paged pool", info.KernelPaged, "Pageable kernel memory");
            push(
                "Non-paged pool",
                info.KernelNonpaged,
                "Kernel memory held in RAM",
            );
        }
        if let Some(status) = status() {
            out.push(MemoryDetail {
                label: "Process address space",
                bytes: status.ullTotalVirtual,
                hint: "User-mode virtual range of this app",
            });
        }
        out
    }

    pub fn pressure() -> Option<Pressure> {
        let load = status()?.dwMemoryLoad;
        // Thresholds are this app's choice.
        let level = match load {
            95.. => PressureLevel::Critical,
            85.. => PressureLevel::Elevated,
            _ => PressureLevel::Normal,
        };
        Some(Pressure {
            source: "Windows memory load",
            level,
            reading: format!("{load}% of physical memory in use"),
        })
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    use super::{MemoryDetail, Pressure};

    pub fn details() -> Vec<MemoryDetail> {
        Vec::new()
    }

    pub fn pressure() -> Option<Pressure> {
        None
    }
}

/// `/proc/meminfo` lines are `Key:   123 kB`. Unit-less counts are skipped.
#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(text: &str) -> std::collections::HashMap<&str, u64> {
    text.lines()
        .filter_map(|line| {
            let (key, rest) = line.split_once(':')?;
            let kib: u64 = rest.trim().strip_suffix("kB")?.trim().parse().ok()?;
            Some((key, kib.saturating_mul(1024)))
        })
        .collect()
}

/// Returns the `avg10` values of the `some` and `full` lines.
#[cfg(any(target_os = "linux", test))]
fn parse_psi(text: &str) -> Option<(f32, f32)> {
    let avg10 = |kind: &str| {
        text.lines()
            .find(|line| line.starts_with(kind))?
            .split_ascii_whitespace()
            .find_map(|part| part.strip_prefix("avg10="))?
            .parse::<f32>()
            .ok()
    };
    Some((avg10("some")?, avg10("full")?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_formats() {
        let meminfo = parse_meminfo("Cached:   2048 kB\nHugePages_Total:  0\n");
        assert_eq!(meminfo.get("Cached"), Some(&(2048 * 1024)));
        assert!(!meminfo.contains_key("HugePages_Total"));
        let psi = "some avg10=1.50 avg60=0 total=1\nfull avg10=0.25 avg60=0 total=1\n";
        assert_eq!(parse_psi(psi), Some((1.5, 0.25)));
    }

    #[test]
    fn percent_handles_no_swap() {
        assert_eq!(percent(0, 0), 0.0);
        assert_eq!(percent(1, 4), 25.0);
    }
}
