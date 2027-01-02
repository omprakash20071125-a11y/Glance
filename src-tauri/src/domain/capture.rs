use serde::{Deserialize, Serialize};

pub type CaptureOperationId = String;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickAskMode {
    #[default]
    Solve,
    Explain,
    Summarize,
    Review,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionState {
    #[default]
    Idle,
    Capturing,
    AwaitingOrbReady,
    Processing,
    Ready,
    Recording,
    Stopped,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordingSnapshotState {
    #[default]
    Idle,
    Recording,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureStatus {
    Capturing,
    Pending,
    Failed,
    Cancelled,
    Discarded,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureWorkflowState {
    #[default]
    Idle,
    Capturing,
    CapturePendingAwaitingVoice,
    SelectionReady,
    Finalizing,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureWorkflowSnapshot {
    pub state: CaptureWorkflowState,
    pub pending: Option<PendingCaptureMetadata>,
    pub prepared: Option<PreparedImageMetadata>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorMetadata {
    pub id: u32,
    pub name: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingCaptureMetadata {
    pub operation_id: CaptureOperationId,
    pub status: CaptureStatus,
    pub monitor: Option<MonitorMetadata>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedImageMetadata {
    pub operation_id: CaptureOperationId,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub byte_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionStartedPayload {
    pub operation_id: CaptureOperationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionScreenshotReadyPayload {
    pub operation_id: CaptureOperationId,
    pub prepared: PreparedImageMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionFailedPayload {
    pub operation_id: CaptureOperationId,
    pub code: crate::errors::AppErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionAnswerDeltaPayload {
    pub operation_id: CaptureOperationId,
    pub delta: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionSnapshot {
    pub state: InteractionState,
    pub operation_id: Option<CaptureOperationId>,
    pub prepared: Option<PreparedImageMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStartedPayload {
    pub operation_id: CaptureOperationId,
    pub max_duration_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStoppedPayload {
    pub operation_id: CaptureOperationId,
    pub frames: usize,
    pub channels: u16,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingFailedPayload {
    pub operation_id: CaptureOperationId,
    pub code: crate::errors::AppErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingSnapshot {
    pub state: RecordingSnapshotState,
    pub operation_id: Option<CaptureOperationId>,
    pub max_duration_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhisperModelState {
    NotInitialized,
    Checking,
    Downloading,
    Loading,
    Ready,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelStatusPayload {
    pub state: WhisperModelState,
    pub message: String,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub progress: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelDownloadProgressPayload {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub progress: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionStartedPayload {
    pub operation_id: CaptureOperationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionCompletedPayload {
    pub operation_id: CaptureOperationId,
    pub transcript: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionFailedPayload {
    pub operation_id: CaptureOperationId,
    pub code: crate::errors::AppErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitQuestionResponse {
    pub operation_id: CaptureOperationId,
    pub answer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OllamaStatusPayload {
    pub reachable: bool,
    pub model_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedImage {
    pub operation_id: CaptureOperationId,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub bytes: Vec<u8>,
}

impl PreparedImage {
    pub fn metadata(&self) -> PreparedImageMetadata {
        PreparedImageMetadata {
            operation_id: self.operation_id.clone(),
            width: self.width,
            height: self.height,
            format: self.format.clone(),
            byte_len: self.bytes.len(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CapturedImage {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl CapturedImage {
    pub fn validate(&self) -> Result<(), String> {
        crate::services::image_service::ImageService::validate_rgba_dimensions(
            self.width,
            self.height,
            self.rgba.len(),
        )
        .map_err(|err| err.message)
    }
}

#[derive(Debug, Clone)]
pub struct PendingScreenshot {
    pub operation_id: CaptureOperationId,
    pub status: CaptureStatus,
    pub monitor: Option<MonitorMetadata>,
    pub image: Option<CapturedImage>,
    pub error_message: Option<String>,
}

impl PendingScreenshot {
    pub fn metadata(&self) -> PendingCaptureMetadata {
        PendingCaptureMetadata {
            operation_id: self.operation_id.clone(),
            status: self.status,
            monitor: self.monitor.clone(),
            width: self.image.as_ref().map(|img| img.width),
            height: self.image.as_ref().map(|img| img.height),
            error_message: self.error_message.clone(),
        }
    }
}
