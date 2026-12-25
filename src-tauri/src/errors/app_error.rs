use serde::Serialize;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code, reason = "error categories defined for upcoming milestones")]
pub enum AppErrorCode {
    CaptureUnavailable,
    CapturePermissionDenied,
    WindowUnavailable,
    MonitorUnavailable,
    InvalidCropCoordinates,
    OllamaUnavailable,
    NoEligibleVisionModel,
    CloudModelRejected,
    ModelRequestFailed,
    OperationCancelled,
    AudioDeviceUnavailable,
    AudioPermissionDenied,
    RecordingLimitReached,
    WhisperModelUnavailable,
    TranscriptionFailed,
    SessionMissingOrEnded,
    ExportCancelled,
    ExportFailed,
    InvalidInput,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppError {
    pub code: AppErrorCode,
    pub message: String,
}

impl AppError {
    pub fn new(code: AppErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(AppErrorCode::InvalidInput, message)
    }

    #[allow(dead_code, reason = "used by upcoming service layers")]
    pub fn internal() -> Self {
        Self::new(
            AppErrorCode::Internal,
            "An unexpected error occurred. Please try again.",
        )
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::{AppError, AppErrorCode};
    use serde_json::json;
    use tauri::ipc::InvokeError;

    const ALL_CODES: [AppErrorCode; 20] = [
        AppErrorCode::CaptureUnavailable,
        AppErrorCode::CapturePermissionDenied,
        AppErrorCode::WindowUnavailable,
        AppErrorCode::MonitorUnavailable,
        AppErrorCode::InvalidCropCoordinates,
        AppErrorCode::OllamaUnavailable,
        AppErrorCode::NoEligibleVisionModel,
        AppErrorCode::CloudModelRejected,
        AppErrorCode::ModelRequestFailed,
        AppErrorCode::OperationCancelled,
        AppErrorCode::AudioDeviceUnavailable,
        AppErrorCode::AudioPermissionDenied,
        AppErrorCode::RecordingLimitReached,
        AppErrorCode::WhisperModelUnavailable,
        AppErrorCode::TranscriptionFailed,
        AppErrorCode::SessionMissingOrEnded,
        AppErrorCode::ExportCancelled,
        AppErrorCode::ExportFailed,
        AppErrorCode::InvalidInput,
        AppErrorCode::Internal,
    ];

    const EXPECTED_CODES: [&str; 20] = [
        "capture_unavailable",
        "capture_permission_denied",
        "window_unavailable",
        "monitor_unavailable",
        "invalid_crop_coordinates",
        "ollama_unavailable",
        "no_eligible_vision_model",
        "cloud_model_rejected",
        "model_request_failed",
        "operation_cancelled",
        "audio_device_unavailable",
        "audio_permission_denied",
        "recording_limit_reached",
        "whisper_model_unavailable",
        "transcription_failed",
        "session_missing_or_ended",
        "export_cancelled",
        "export_failed",
        "invalid_input",
        "internal",
    ];

    #[test]
    fn error_code_names_match_frontend_contract() {
        let serialized: Vec<String> = ALL_CODES
            .iter()
            .map(|code| {
                serde_json::to_value(code)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();

        assert_eq!(serialized, EXPECTED_CODES);
    }

    #[test]
    fn structured_error_serializes_to_safe_payload() {
        let error = AppError::invalid_input("Message must not be empty.");

        assert_eq!(
            serde_json::to_value(&error).unwrap(),
            json!({
                "code": "invalid_input",
                "message": "Message must not be empty."
            })
        );
    }

    #[test]
    fn invoke_error_carries_structured_payload() {
        let error = AppError::invalid_input("Message is too long.");

        assert_eq!(
            InvokeError::from(error).0,
            json!({
                "code": "invalid_input",
                "message": "Message is too long."
            })
        );
    }

    #[test]
    fn internal_error_message_is_safe() {
        let error = AppError::internal();

        assert_eq!(error.code, AppErrorCode::Internal);
        assert!(!error.message.contains('/'));
        assert!(!error.message.contains('\\'));
    }
}
