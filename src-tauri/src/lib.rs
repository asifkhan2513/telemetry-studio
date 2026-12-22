pub mod commands;
pub mod error;
pub mod telemetry;

use tauri::{Emitter, Manager};

use crate::commands::AppState;
use crate::telemetry::{Engine, EngineEvent};

pub const SAMPLE_EVENT: &str = "telemetry://sample";
pub const ERROR_EVENT: &str = "telemetry://error";

/// Build and run the desktop application.
pub fn run() -> Result<(), error::TelemetryError> {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            let engine = Engine::spawn(move |event| {
                // A failed emit only means no window is listening (e.g. during
                // shutdown). The UI can always re-read state through a command.
                let _ = match event {
                    EngineEvent::Sample(sample) => handle.emit(SAMPLE_EVENT, sample),
                    EngineEvent::Failed(payload) => handle.emit(ERROR_EVENT, payload),
                };
            })?;
            app.manage(AppState::new(engine));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_bootstrap,
            commands::get_snapshot,
            commands::set_sampling_interval,
            commands::set_paused,
            commands::get_hardware_info,
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
