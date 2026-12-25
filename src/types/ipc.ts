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
