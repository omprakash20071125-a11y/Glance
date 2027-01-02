import { invokeCommand } from "./ipc";
import type {
  InteractionSnapshot,
  InteractionStartedPayload,
  OllamaStatusPayload,
  PreparedImageMetadata,
  RecordingSnapshot,
  RecordingStoppedPayload,
  SubmitQuestionResponse,
  WhisperModelStatusPayload,
} from "../types/ipc";

export async function startInteraction(): Promise<InteractionStartedPayload> {
  return invokeCommand<InteractionStartedPayload>("start_interaction");
}

export async function acknowledgeInteractionReady(
  operationId: string,
): Promise<PreparedImageMetadata> {
  return invokeCommand<PreparedImageMetadata>("acknowledge_interaction_ready", {
    operationId,
  });
}

export async function cancelInteraction(operationId?: string): Promise<void> {
  return invokeCommand<void>("cancel_interaction", { operationId: operationId ?? null });
}

export async function getInteractionState(): Promise<InteractionSnapshot> {
  return invokeCommand<InteractionSnapshot>("get_interaction_state");
}

export async function stopRecording(
  operationId?: string,
): Promise<RecordingStoppedPayload | null> {
  return invokeCommand<RecordingStoppedPayload | null>("stop_recording", {
    operationId: operationId ?? null,
  });
}

export async function getRecordingState(): Promise<RecordingSnapshot> {
  return invokeCommand<RecordingSnapshot>("get_recording_state");
}

export async function loadWhisperModel(
  modelPath: string,
): Promise<WhisperModelStatusPayload> {
  return invokeCommand<WhisperModelStatusPayload>("load_whisper_model", {
    modelPath,
  });
}

export async function getWhisperModelStatus(): Promise<WhisperModelStatusPayload> {
  return invokeCommand<WhisperModelStatusPayload>("get_whisper_model_status");
}

export async function initializeWhisperModel(): Promise<WhisperModelStatusPayload> {
  return invokeCommand<WhisperModelStatusPayload>("initialize_whisper_model");
}

export async function submitInteractionQuestion(
  operationId: string,
  question: string,
  mode: import("../types/ipc").QuickAskMode = "solve",
): Promise<SubmitQuestionResponse> {
  return invokeCommand<SubmitQuestionResponse>("submit_interaction_question", {
    operationId,
    question,
    mode,
  });
}

export async function getOllamaStatus(): Promise<OllamaStatusPayload> {
  return invokeCommand<OllamaStatusPayload>("get_ollama_status");
}
