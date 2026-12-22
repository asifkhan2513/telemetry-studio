use std::collections::HashSet;
use std::time::Duration;

use serde::Serialize;
use sysinfo::{DiskKind, DiskRefreshKind, Disks, Networks};

use crate::error::Result;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSnapshot {
    pub read_bps: f64,
    pub write_bps: f64,
    pub devices: Vec<DiskDevice>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskDevice {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub kind: &'static str,
    pub removable: bool,
    pub read_only: bool,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub read_bps: f64,
    pub write_bps: f64,
    /// Cumulative since boot, as counted by the OS.
    pub total_read_bytes: u64,
    pub total_written_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSnapshot {
    /// Sums cover physical interfaces only, to avoid counting tunnels twice.
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub interfaces: Vec<Interface>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interface {
    pub name: String,
    pub kind: InterfaceKind,
    pub mac_address: String,
    pub addresses: Vec<String>,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
    pub errors: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceKind {
    Physical,
    Virtual,
    Loopback,
}

/// Bytes per second over a measured window. A zero window (baseline) is zero.
pub fn rate(delta_bytes: u64, elapsed: Duration) -> f64 {
    let seconds = elapsed.as_secs_f64();
    if seconds > 0.0 {
        delta_bytes as f64 / seconds
    } else {
        0.0
    }
}

/// Name-based heuristic; the OS APIs behind `sysinfo` do not expose this.
pub fn classify(name: &str) -> InterfaceKind {
    let lower = name.to_ascii_lowercase();
    if lower == "lo" || lower == "lo0" || lower.contains("loopback") {
        return InterfaceKind::Loopback;
    }
    const VIRTUAL: &[&str] = &[
        "docker",
        "veth",
        "br-",
        "virbr",
        "vmnet",
        "vboxnet",
        "vethernet",
        "tun",
        "tap",
        "utun",
        "awdl",
        "llw",
        "bridge",
        "wg",
        "tailscale",
        "zt",
        "dummy",
        "ifb",
    ];
    if VIRTUAL.iter().any(|prefix| lower.starts_with(prefix)) {
        InterfaceKind::Virtual
    } else {
        InterfaceKind::Physical
    }
}

pub struct DiskSampler {
    disks: Disks,
}

impl DiskSampler {
    pub fn new() -> Result<Self> {
        Ok(Self {
            disks: Disks::new_with_refreshed_list_specifics(DiskRefreshKind::everything())?,
        })
    }

    pub fn sample(&mut self, elapsed: Duration) -> DiskSnapshot {
        self.disks
            .refresh_specifics(true, DiskRefreshKind::everything());
        let devices: Vec<DiskDevice> = self
            .disks
            .iter()
            .map(|disk| {
                let usage = disk.usage();
                DiskDevice {
                    name: disk.name().to_string_lossy().into_owned(),
                    mount_point: disk.mount_point().to_string_lossy().into_owned(),
                    file_system: disk.file_system().to_string_lossy().into_owned(),
                    kind: match disk.kind() {
                        DiskKind::HDD => "HDD",
                        DiskKind::SSD => "SSD",
                        DiskKind::Unknown(_) => "Unknown",
                    },
                    removable: disk.is_removable(),
                    read_only: disk.is_read_only(),
                    total_bytes: disk.total_space(),
                    available_bytes: disk.available_space(),
                    read_bps: rate(usage.read_bytes, elapsed),
                    write_bps: rate(usage.written_bytes, elapsed),
                    total_read_bytes: usage.total_read_bytes,
                    total_written_bytes: usage.total_written_bytes,
                }
            })
            .collect();
        let (read_bps, write_bps) = disk_totals(&devices);
        DiskSnapshot {
            read_bps,
            write_bps,
            devices,
        }
    }
}

/// Several mounts can share one device (bind mounts, btrfs subvolumes, APFS
/// volumes). Count each device name, and each identical counter pair, once.
fn disk_totals(devices: &[DiskDevice]) -> (f64, f64) {
    let mut names = HashSet::new();
    let mut counters = HashSet::new();
    devices
        .iter()
        .filter(|d| {
            let counter = (d.total_read_bytes, d.total_written_bytes);
            names.insert(d.name.as_str()) && (counter == (0, 0) || counters.insert(counter))
        })
        .fold((0.0, 0.0), |(r, w), d| (r + d.read_bps, w + d.write_bps))
}

pub struct NetworkSampler {
    networks: Networks,
}

impl NetworkSampler {
    pub fn new() -> Result<Self> {
        Ok(Self {
            networks: Networks::new_with_refreshed_list()?,
        })
    }

    pub fn sample(&mut self, elapsed: Duration) -> NetworkSnapshot {
        self.networks.refresh(true);
        let mut interfaces: Vec<Interface> = self
            .networks
            .iter()
            .map(|(name, data)| (name.to_string_lossy().into_owned(), data))
            .map(|(name, data)| Interface {
                kind: classify(&name),
                name,
                mac_address: data.mac_address().to_string(),
                addresses: data.ip_networks().iter().map(ToString::to_string).collect(),
                rx_bps: rate(data.received(), elapsed),
                tx_bps: rate(data.transmitted(), elapsed),
                total_rx_bytes: data.total_received(),
                total_tx_bytes: data.total_transmitted(),
                errors: data
                    .total_errors_on_received()
                    .saturating_add(data.total_errors_on_transmitted()),
            })
            .collect();
        interfaces.sort_by(|a, b| a.name.cmp(&b.name));

        let physical = || {
            interfaces
                .iter()
                .filter(|i| i.kind == InterfaceKind::Physical)
        };
        NetworkSnapshot {
            rx_bps: physical().map(|i| i.rx_bps).sum(),
            tx_bps: physical().map(|i| i.tx_bps).sum(),
            total_rx_bytes: physical().map(|i| i.total_rx_bytes).sum(),
            total_tx_bytes: physical().map(|i| i.total_tx_bytes).sum(),
            interfaces,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_uses_the_measured_window() {
        assert_eq!(rate(3_000, Duration::from_millis(1_500)), 2_000.0);
        assert_eq!(rate(3_000, Duration::ZERO), 0.0);
    }

    #[test]
    fn classifies_interfaces() {
        assert_eq!(classify("lo0"), InterfaceKind::Loopback);
        assert_eq!(classify("docker0"), InterfaceKind::Virtual);
        assert_eq!(classify("enp3s0"), InterfaceKind::Physical);
        assert_eq!(classify("Wi-Fi"), InterfaceKind::Physical);
    }

    #[test]
    fn shared_devices_are_counted_once() {
        let disk = |name: &str, total| DiskDevice {
            name: name.into(),
            mount_point: String::new(),
            file_system: String::new(),
            kind: "SSD",
            removable: false,
            read_only: false,
            total_bytes: 0,
            available_bytes: 0,
            read_bps: 10.0,
            write_bps: 1.0,
            total_read_bytes: total,
            total_written_bytes: total,
        };
        let devices = [disk("a", 5), disk("a", 5), disk("b", 5), disk("c", 9)];
        assert_eq!(disk_totals(&devices), (20.0, 2.0));
    }
}
