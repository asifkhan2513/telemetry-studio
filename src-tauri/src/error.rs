use serde::{Serialize, Serializer, ser::SerializeStruct};

/// Every failure the backend can report to the UI.
#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    #[error("sampling interval must be between {min} and {max} ms, got {got}")]
    InvalidInterval { got: u64, min: u64, max: u64 },
    #[error("the first sample is not ready yet")]
    NotReady,
    #[error("internal telemetry state is unavailable after an earlier crash")]
    StatePoisoned,
    #[error("the sampling worker has stopped")]
    WorkerStopped,
    #[error("could not read system information: {0}")]
    System(#[from] sysinfo::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("background task failed: {0}")]
    Task(String),
    #[error("application runtime error: {0}")]
    Runtime(#[from] tauri::Error),
}

impl TelemetryError {
    /// Stable machine-readable code the frontend can branch on.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidInterval { .. } => "invalid_interval",
            Self::NotReady => "not_ready",
            Self::StatePoisoned => "state_poisoned",
            Self::WorkerStopped => "worker_stopped",
            Self::System(_) => "system",
            Self::Io(_) => "io",
            Self::Task(_) => "task",
            Self::Runtime(_) => "runtime",
        }
    }

    pub fn payload(&self) -> ErrorPayload {
        ErrorPayload {
            code: self.code(),
            message: self.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ErrorPayload {
    pub code: &'static str,
    pub message: String,
}

impl Serialize for TelemetryError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("TelemetryError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

pub type Result<T> = std::result::Result<T, TelemetryError>;
