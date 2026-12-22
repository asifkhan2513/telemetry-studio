//! IPC surface. Every command is `async` so it runs off the UI thread, and none
//! of them sample hardware: they only copy what the worker already produced.

use std::sync::Arc;

use tauri::State;
use tokio::sync::OnceCell;

use crate::error::{Result, TelemetryError};
use crate::telemetry::{Bootstrap, Engine, Settings, Snapshot, bios};

pub struct AppState {
    engine: Engine,
    /// Firmware data cannot change while the OS is running, so query it once.
    hardware: OnceCell<bios::HardwareInfo>,
}

impl AppState {
    pub fn new(engine: Engine) -> Self {
        Self {
            engine,
            hardware: OnceCell::new(),
        }
    }
}

#[tauri::command]
pub async fn get_bootstrap(state: State<'_, AppState>) -> Result<Bootstrap> {
    state.engine.bootstrap()
}

#[tauri::command]
pub async fn get_snapshot(state: State<'_, AppState>) -> Result<Arc<Snapshot>> {
    state.engine.latest()
}

#[tauri::command]
pub async fn set_sampling_interval(
    state: State<'_, AppState>,
    interval_ms: u64,
) -> Result<Settings> {
    state.engine.set_interval(interval_ms)
}

#[tauri::command]
pub async fn set_paused(state: State<'_, AppState>, paused: bool) -> Result<Settings> {
    state.engine.set_paused(paused)
}

#[tauri::command]
pub async fn get_hardware_info(state: State<'_, AppState>) -> Result<bios::HardwareInfo> {
    state
        .hardware
        .get_or_try_init(|| async {
            tauri::async_runtime::spawn_blocking(bios::collect)
                .await
                .map_err(|error| TelemetryError::Task(error.to_string()))
        })
        .await
        .cloned()
}
