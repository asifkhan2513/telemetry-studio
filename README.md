# Telemetry Studio

A desktop system telemetry dashboard: Tauri v2, Rust, React, TypeScript, Tailwind.

## Prerequisites

| Platform | Needs |
|---|---|
| All | Rust 1.95 or newer (`rustup update`), Node 20.19+ or 22.12+ |
| Windows | Microsoft C++ Build Tools, WebView2 (preinstalled on Windows 11) |
| macOS | `xcode-select --install` |
| Ubuntu/Debian | `sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` |

## Run

```sh
npm install
npm run tauri dev       # development, hot reload
npm run tauri build     # installers in src-tauri/target/release/bundle/
```

## Test

```sh
npm run build                       # type-check and bundle the UI
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings
```

## How this project was scaffolded

You do not need to repeat this; it is recorded for reference.

```sh
npm create tauri-app@latest telemetry-studio -- --template react-ts --manager npm
npm install -D tailwindcss @tailwindcss/vite
npm install @fontsource-variable/archivo
cd src-tauri
cargo add sysinfo@=0.40.5 --no-default-features --features system,disk,network
cargo add thiserror@2 serde_json
cargo add serde@1 --features derive,rc
cargo add tokio@1 --features sync
cargo add --target 'cfg(target_os = "macos")' libc
cargo add --target 'cfg(target_os = "windows")' winreg@0.55 windows-sys@0.61
```

## Layout

```
telemetry-studio/
├─ src/                      React UI
│  ├─ App.tsx                navigation and view routing
│  ├─ types/telemetry.ts     mirror of the Rust serde types
│  ├─ lib/                   useTelemetry (IPC), formatting
│  ├─ components/            TopBar, TimeChart, CoreStrip, ui
│  └─ views/                 Overview, CpuThreads, Memory, Hardware, IoNetwork
└─ src-tauri/
   ├─ src/
   │  ├─ main.rs, lib.rs     startup, event wiring
   │  ├─ commands.rs         IPC surface
   │  ├─ error.rs            typed errors
   │  └─ telemetry/          mod (engine, history), cpu, memory, bios, io_net
   ├─ capabilities/          Tauri permissions
   └─ tauri.conf.json
```

## Engineering notes

### Design

- One OS thread owns every `sysinfo` handle. `sysinfo` calls block, so a dedicated
  thread is simpler than an async task, and the handles need no lock.
- A mutex guards only the latest snapshot, settings and history, and is never held
  while sampling or emitting. Commands are `async`, so they stay off the UI thread.
- Samples are pushed as `telemetry://sample` events; `get_bootstrap` backfills
  history when the window loads or reloads.
- Rates divide by the measured interval, not the requested one. After a pause the
  baseline is re-read and the chart shows a gap instead of an average over the pause.
- History is a `VecDeque` of 180 compact points (3 to 6 minutes, by interval).
- The process table refreshes at most every 2 s because it is the costliest step.

### OS caveats

| Topic | Linux | Windows | macOS |
|---|---|---|---|
| Firmware source | `/sys/class/dmi/id` | Registry, `GetFirmwareType` | `system_profiler` |
| Serial numbers | Root only | Not read (needs WMI) | Shown on request |
| Release date, vendor | Yes, if DMI exists | Yes | Not published |
| Load average | Yes | None | Yes |
| Thread counts | `/proc/<pid>/stat` | ToolHelp snapshot | `proc_pidinfo`, partial without privileges |
| Memory pressure | PSI (kernel 4.20+) | Memory load % | Kernel pressure level |
| Extra memory counters | `/proc/meminfo` | `GetPerformanceInfo` | None yet |

- ARM boards, containers, WSL and some VMs have no DMI tables.
- CPU clock may be absent or nominal, notably on Apple Silicon and in VMs.
- Disk kind is what the OS reports. Virtual disks often appear as HDD.
- Disk totals count each device once. Unmounted devices are not listed, and APFS
  or btrfs setups may need per-device APIs for exact figures.
- Network totals include only interfaces classified as physical, by name prefix.
  Unusual names can be misclassified.
- Pressure thresholds on Linux and Windows are this app's own choice.

### Extending with native APIs

Each OS-specific part sits in a `mod platform` or a `#[cfg(target_os)]` function
with the same signature on every target. Add the data there, extend the struct,
then mirror it in `src/types/telemetry.ts`.

- Windows serials and memory modules: the `wmi` crate (`Win32_BIOS`,
  `Win32_PhysicalMemory`). Run it on a blocking thread, since it initialises COM.
- macOS memory breakdown: `host_statistics64` with `HOST_VM_INFO64`; firmware and
  board details: IOKit registry instead of spawning `system_profiler`.
- Linux memory modules: SMBIOS type 17 from `/sys/firmware/dmi/tables`, root only.
  Put it behind a small privileged helper; do not run the GUI as root.
- True physical disk throughput: `/proc/diskstats`, IOKit `IOBlockStorageDriver`,
  or Windows `IOCTL_DISK_PERFORMANCE`.

### Before shipping

- Change `identifier` in `tauri.conf.json` and replace the placeholder icon.
- Sign and notarise builds for Windows and macOS.
