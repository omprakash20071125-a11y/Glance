
export type IpcErrorCode =
  | "capture_unavailable"
  | "capture_permission_denied"
  | "window_unavailable"
  | "monitor_unavailable"
  | "invalid_crop_coordinates"
  | "ollama_unavailable"
  | "no_eligible_vision_model"
  | "cloud_model_rejected"
  | "model_request_failed"
  | "operation_cancelled"
  | "audio_device_unavailable"
  | "audio_permission_denied"
  | "recording_limit_reached"
  | "whisper_model_unavailable"
  | "transcription_failed"
  | "session_missing_or_ended"
  | "export_cancelled"
  | "export_failed"
  | "invalid_input"
  | "internal";

export interface IpcErrorPayload {
  code: IpcErrorCode;
  message: string;
}

export interface EchoRequest {
  message: string;
}

export interface EchoResponse {
  message: string;
  appName: string;
}

// Capture domain

export type InteractionState =
  | "idle"
  | "capturing"
  | "awaiting_orb_ready"
  | "processing"
  | "ready"
  | "recording"
  | "stopped"
  | "failed"
  | "cancelled";

export type CaptureStatus =
  | "capturing"
  | "pending"
  | "failed"
  | "cancelled"
  | "discarded";

export type CaptureWorkflowState =
  | "idle"
  | "capturing"
  | "capture_pending_awaiting_voice"
  | "selection_ready"
  | "finalizing"
  | "failed"
  | "cancelled";

export interface MonitorMetadata {
  id: number;
  name: string | null;
  x: number;
  y: number;
  width: number;
  height: number;
  scaleFactor: number;
  isPrimary: boolean;
}

export interface PendingCaptureMetadata {
  operationId: string;
  status: CaptureStatus;
  monitor: MonitorMetadata | null;
  width: number | null;
  height: number | null;
  errorMessage: string | null;
}

export interface PreparedImageMetadata {
  operationId: string;
  width: number;
  height: number;
  format: string;
  byteLen: number;
}

export interface CaptureWorkflowSnapshot {
  state: CaptureWorkflowState;
  pending: PendingCaptureMetadata | null;
  prepared: PreparedImageMetadata | null;
}

// Interaction domain

export type QuickAskMode = "solve" | "explain" | "summarize" | "review";

export interface InteractionStartedPayload {
  operationId: string;
}

export interface InteractionCaptureReadyPayload {
  operationId: string;
}

export interface InteractionScreenshotReadyPayload {
  operationId: string;
  prepared: PreparedImageMetadata;
}

export interface InteractionFailedPayload {
  operationId: string;
  code: IpcErrorCode;
  message: string;
}

export interface InteractionSnapshot {
  state: InteractionState;
  operationId: string | null;
  prepared: PreparedImageMetadata | null;
}

export type RecordingSnapshotState = "idle" | "recording" | "stopped" | "failed";

export interface RecordingStartedPayload {
  operationId: string;
  maxDurationSecs: number;
}

export interface RecordingStoppedPayload {
  operationId: string;
  frames: number;
  channels: number;
  sampleRate: number;
}

export interface RecordingFailedPayload {
  operationId: string;
  code: IpcErrorCode;
  message: string;
}

export interface RecordingSnapshot {
  state: RecordingSnapshotState;
  operationId: string | null;
  maxDurationSecs: number;
}

export type WhisperModelState =
  | "not_initialized"
  | "checking"
  | "downloading"
  | "loading"
  | "ready"
  | "error";

export interface WhisperModelStatusPayload {
  state: WhisperModelState;
  message: string;
  downloadedBytes: number | null;
  totalBytes: number | null;
  progress: number | null;
}

export interface AppSettings {
  welcomeAcknowledged: boolean;
  setupCompleted: boolean;
}

export interface InteractionAnswerDeltaPayload {
  operationId: string;
  delta: string;
}

export interface WhisperModelDownloadProgressPayload {
  downloadedBytes: number;
  totalBytes: number;
  progress: number;
}

export interface TranscriptionStartedPayload {
  operationId: string;
}

export interface TranscriptionCompletedPayload {
  operationId: string;
  transcript: string;
}

export interface TranscriptionFailedPayload {
  operationId: string;
  code: IpcErrorCode;
  message: string;
}

export interface SubmitQuestionResponse {
  operationId: string;
  answer: string;
}

export interface OllamaStatusPayload {
  reachable: boolean;
  modelAvailable: boolean;
}
