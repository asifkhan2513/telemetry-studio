//! Firmware and board metadata. Nothing here needs elevation, nothing is
//! guessed: a value the OS will not give us is reported as such.

use serde::Serialize;
use sysinfo::System;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Field {
    Available { value: String },
    Unavailable,
    PermissionDenied,
}

impl Field {
    /// Trim, and reject the filler strings many board vendors ship.
    pub fn from_raw(raw: impl AsRef<str>) -> Self {
        const PLACEHOLDERS: &[&str] = &[
            "to be filled by o.e.m.",
            "default string",
            "not specified",
            "not applicable",
            "system product name",
            "system manufacturer",
            "system version",
            "none",
            "unknown",
            "n/a",
        ];
        let value = raw
            .as_ref()
            .trim_matches(|c: char| c.is_whitespace() || c == '\0');
        if value.is_empty() || PLACEHOLDERS.contains(&value.to_ascii_lowercase().as_str()) {
            Self::Unavailable
        } else {
            Self::Available {
                value: value.to_owned(),
            }
        }
    }

    #[cfg(any(target_os = "linux", target_os = "windows", test))]
    fn from_io(result: std::io::Result<String>) -> Self {
        match result {
            Ok(value) => Self::from_raw(value),
            Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
                Self::PermissionDenied
            }
            Err(_) => Self::Unavailable,
        }
    }

    fn from_option(value: Option<String>) -> Self {
        value.map_or(Self::Unavailable, Self::from_raw)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Firmware {
    pub vendor: Field,
    pub version: Field,
    pub release_date: Field,
    pub boot_mode: Field,
    pub secure_boot: Field,
}

#[derive(Debug, Clone, Serialize)]
pub struct Board {
    pub manufacturer: Field,
    pub product: Field,
    pub version: Field,
    pub serial: Field,
}

#[derive(Debug, Clone, Serialize)]
pub struct Machine {
    pub manufacturer: Field,
    pub product: Field,
    pub serial: Field,
}

#[derive(Debug, Clone, Serialize)]
pub struct OperatingSystem {
    pub name: Field,
    pub kernel: Field,
    pub host_name: Field,
    pub arch: Field,
}

#[derive(Debug, Clone, Serialize)]
pub struct HardwareInfo {
    pub firmware: Firmware,
    pub board: Board,
    pub machine: Machine,
    pub os: OperatingSystem,
    /// Where the values came from, shown to the user.
    pub source: &'static str,
    pub notes: Vec<&'static str>,
}

struct Platform {
    firmware: Firmware,
    board: Board,
    machine: Machine,
    source: &'static str,
    notes: Vec<&'static str>,
}

/// Blocking: may read files or spawn a system tool. Call off the async runtime.
pub fn collect() -> HardwareInfo {
    let platform = platform::collect();
    HardwareInfo {
        firmware: platform.firmware,
        board: platform.board,
        machine: platform.machine,
        source: platform.source,
        notes: platform.notes,
        os: OperatingSystem {
            name: Field::from_option(System::long_os_version().ok()),
            kernel: Field::from_option(System::kernel_version().ok()),
            host_name: Field::from_option(System::host_name().ok()),
            arch: Field::from_raw(System::cpu_arch()),
        },
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::path::Path;

    use super::{Board, Field, Firmware, Machine, Platform};

    const DMI: &str = "/sys/class/dmi/id";
    const SECURE_BOOT: &str =
        "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c";

    fn dmi(name: &str) -> Field {
        Field::from_io(std::fs::read_to_string(Path::new(DMI).join(name)))
    }

    pub(super) fn collect() -> Platform {
        let has_dmi = Path::new(DMI).is_dir();
        let uefi = Path::new("/sys/firmware/efi").is_dir();
        let boot_mode = if uefi {
            Field::from_raw("UEFI")
        } else if has_dmi && cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            Field::from_raw("Legacy BIOS")
        } else {
            Field::Unavailable
        };
        // efivar layout: 4 attribute bytes, then the value.
        let secure_boot = match std::fs::read(SECURE_BOOT) {
            Ok(bytes) => match bytes.get(4) {
                Some(1) => Field::from_raw("Enabled"),
                Some(0) => Field::from_raw("Disabled"),
                _ => Field::Unavailable,
            },
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Field::PermissionDenied,
            Err(_) => Field::Unavailable,
        };

        let mut notes = vec!["Linux restricts serial numbers to root."];
        let mut board_product = dmi("board_name");
        if !has_dmi {
            notes.push("No SMBIOS/DMI tables: common on ARM boards, containers, WSL and some VMs.");
            if let Field::Available { value } =
                Field::from_io(std::fs::read_to_string("/proc/device-tree/model"))
            {
                board_product = Field::Available { value };
            }
        }

        Platform {
            firmware: Firmware {
                vendor: dmi("bios_vendor"),
                version: dmi("bios_version"),
                release_date: dmi("bios_date"),
                boot_mode,
                secure_boot,
            },
            board: Board {
                manufacturer: dmi("board_vendor"),
                product: board_product,
                version: dmi("board_version"),
                serial: dmi("board_serial"),
            },
            machine: Machine {
                manufacturer: dmi("sys_vendor"),
                product: dmi("product_name"),
                serial: dmi("product_serial"),
            },
            source: "Linux sysfs (/sys/class/dmi/id)",
            notes,
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use windows_sys::Win32::System::SystemInformation::{
        FirmwareTypeBios, FirmwareTypeUefi, GetFirmwareType,
    };
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};

    use super::{Board, Field, Firmware, Machine, Platform};

    fn value(path: &str, name: &str) -> Field {
        Field::from_io(
            RegKey::predef(HKEY_LOCAL_MACHINE)
                .open_subkey(path)
                .and_then(|key| key.get_value::<String, _>(name)),
        )
    }

    pub(super) fn collect() -> Platform {
        let bios = |name| value(r"HARDWARE\DESCRIPTION\System\BIOS", name);
        let mut kind = 0;
        // SAFETY: `kind` is a valid output location for one FIRMWARE_TYPE.
        let ok = unsafe { GetFirmwareType(&mut kind) } != 0;
        let boot_mode = match kind {
            k if ok && k == FirmwareTypeUefi => Field::from_raw("UEFI"),
            k if ok && k == FirmwareTypeBios => Field::from_raw("Legacy BIOS"),
            _ => Field::Unavailable,
        };
        let secure_boot = match RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SYSTEM\CurrentControlSet\Control\SecureBoot\State")
            .and_then(|key| key.get_value::<u32, _>("UEFISecureBootEnabled"))
        {
            Ok(1) => Field::from_raw("Enabled"),
            Ok(_) => Field::from_raw("Disabled"),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Field::PermissionDenied,
            Err(_) => Field::Unavailable,
        };
        Platform {
            firmware: Firmware {
                vendor: bios("BIOSVendor"),
                version: bios("BIOSVersion"),
                release_date: bios("BIOSReleaseDate"),
                boot_mode,
                secure_boot,
            },
            board: Board {
                manufacturer: bios("BaseBoardManufacturer"),
                product: bios("BaseBoardProduct"),
                version: bios("BaseBoardVersion"),
                serial: Field::Unavailable,
            },
            machine: Machine {
                manufacturer: bios("SystemManufacturer"),
                product: bios("SystemProductName"),
                serial: Field::Unavailable,
            },
            source: "Windows registry and firmware API",
            notes: vec!["Serial numbers are not in the registry; reading them needs WMI."],
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::process::Command;

    use super::{Board, Field, Firmware, Machine, Platform};

    fn hardware_profile() -> Option<serde_json::Value> {
        // Absolute path and fixed arguments: nothing comes from user input.
        let output = Command::new("/usr/sbin/system_profiler")
            .args(["SPHardwareDataType", "-json"])
            .output()
            .ok()
            .filter(|o| o.status.success())?;
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
        json.get("SPHardwareDataType")?.get(0).cloned()
    }

    pub(super) fn collect() -> Platform {
        let profile = hardware_profile();
        let get = |key: &str| {
            Field::from_option(
                profile
                    .as_ref()
                    .and_then(|p| p.get(key))
                    .and_then(|v| v.as_str())
                    .map(str::to_owned),
            )
        };
        Platform {
            firmware: Firmware {
                vendor: Field::Unavailable,
                version: get("boot_rom_version"),
                release_date: Field::Unavailable,
                boot_mode: Field::Unavailable,
                secure_boot: Field::Unavailable,
            },
            board: Board {
                manufacturer: Field::Unavailable,
                product: get("machine_model"),
                version: Field::Unavailable,
                serial: Field::Unavailable,
            },
            machine: Machine {
                manufacturer: Field::Unavailable,
                product: get("machine_name"),
                serial: get("serial_number"),
            },
            source: "macOS system_profiler",
            notes: vec![
                "Macs do not publish a firmware vendor or release date.",
                "Secure boot policy needs administrator tools on macOS.",
            ],
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
mod platform {
    use super::{Board, Field, Firmware, Machine, Platform};

    pub(super) fn collect() -> Platform {
        let none = || Field::Unavailable;
        Platform {
            firmware: Firmware {
                vendor: none(),
                version: none(),
                release_date: none(),
                boot_mode: none(),
                secure_boot: none(),
            },
            board: Board {
                manufacturer: none(),
                product: none(),
                version: none(),
                serial: none(),
            },
            machine: Machine {
                manufacturer: none(),
                product: none(),
                serial: none(),
            },
            source: "No firmware provider for this platform",
            notes: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_and_errors_are_not_reported_as_data() {
        assert_eq!(Field::from_raw("  Default string\n"), Field::Unavailable);
        assert_eq!(Field::from_raw("\0"), Field::Unavailable);
        assert_eq!(
            Field::from_raw(" F12\n"),
            Field::Available {
                value: "F12".into()
            }
        );
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(Field::from_io(Err(denied)), Field::PermissionDenied);
    }

    #[test]
    fn collect_never_panics() {
        let _ = collect();
    }
}
