import { invoke } from "@tauri-apps/api/core";
import type { IpcErrorPayload, IpcErrorCode } from "../types/ipc";

const IPC_ERROR_CODES: readonly IpcErrorCode[] = [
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

const SAFE_FALLBACK_MESSAGE = "An unexpected error occurred. Please try again.";

export class GlanceIpcError extends Error {
  readonly code: IpcErrorCode;

  constructor(payload: IpcErrorPayload) {
    super(payload.message);
    this.name = "GlanceIpcError";
    this.code = payload.code;
  }
}

function isIpcErrorCode(value: unknown): value is IpcErrorCode {
  return (
    typeof value === "string" &&
    IPC_ERROR_CODES.includes(value as IpcErrorCode)
  );
}

export function parseIpcError(error: unknown): GlanceIpcError {
  if (typeof error === "object" && error !== null) {
    const candidate = error as Record<string, unknown>;
    if (
      isIpcErrorCode(candidate.code) &&
      typeof candidate.message === "string" &&
      candidate.message.trim().length > 0
    ) {
      return new GlanceIpcError({
        code: candidate.code,
        message: candidate.message,
      });
    }
  }

  return new GlanceIpcError({
    code: "internal",
    message: SAFE_FALLBACK_MESSAGE,
  });
}

export async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw parseIpcError(error);
  }
}
