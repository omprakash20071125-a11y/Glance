import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  acknowledgeInteractionReady,
  cancelInteraction,
  getInteractionState,
  getOllamaStatus,
  getRecordingState,
  getWhisperModelStatus,
  initializeWhisperModel,
  loadWhisperModel,
  startInteraction,
  stopRecording,
  submitInteractionQuestion,
} from "./interaction";
import { invokeCommand } from "./ipc";
import type { QuickAskMode } from "../types/ipc";

vi.mock("./ipc", () => ({
  invokeCommand: vi.fn(),
}));

const invokeCommandMock = vi.mocked(invokeCommand);

function readyWhisperStatus() {
  return {
    state: "ready",
    message: "Whisper is ready.",
    downloadedBytes: null,
    totalBytes: null,
    progress: null,
  };
}

describe("interaction service", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("calls start_interaction", async () => {
    invokeCommandMock.mockResolvedValue({ operationId: "op_1" });
    const res = await startInteraction();
    expect(invokeCommandMock).toHaveBeenCalledWith("start_interaction");
    expect(res.operationId).toBe("op_1");
  });

  it("calls acknowledge_interaction_ready", async () => {
    invokeCommandMock.mockResolvedValue({
      operationId: "op_1",
      width: 10,
      height: 20,
      format: "png",
      byteLen: 100,
    });
    const res = await acknowledgeInteractionReady("op_1");
    expect(invokeCommandMock).toHaveBeenCalledWith("acknowledge_interaction_ready", {
      operationId: "op_1",
    });
    expect(res.operationId).toBe("op_1");
  });

  it("calls cancel_interaction with operation id", async () => {
    invokeCommandMock.mockResolvedValue(undefined);
    await cancelInteraction("op_1");
    expect(invokeCommandMock).toHaveBeenCalledWith("cancel_interaction", {
      operationId: "op_1",
    });
  });

  it("calls cancel_interaction with null when omitted", async () => {
    invokeCommandMock.mockResolvedValue(undefined);
    await cancelInteraction();
    expect(invokeCommandMock).toHaveBeenCalledWith("cancel_interaction", {
      operationId: null,
    });
  });

  it("calls get_interaction_state", async () => {
    invokeCommandMock.mockResolvedValue({ state: "idle", operationId: null, prepared: null });
    const res = await getInteractionState();
    expect(invokeCommandMock).toHaveBeenCalledWith("get_interaction_state");
    expect(res.state).toBe("idle");
  });

  it("calls stop_recording with an operation id", async () => {
    invokeCommandMock.mockResolvedValue({
      operationId: "op_1",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });
    const res = await stopRecording("op_1");
    expect(invokeCommandMock).toHaveBeenCalledWith("stop_recording", {
      operationId: "op_1",
    });
    expect(res?.operationId).toBe("op_1");
  });

  it("calls stop_recording with null when omitted", async () => {
    invokeCommandMock.mockResolvedValue(null);
    const res = await stopRecording();
    expect(invokeCommandMock).toHaveBeenCalledWith("stop_recording", {
      operationId: null,
    });
    expect(res).toBeNull();
  });

  it("calls load_whisper_model with the supplied model path", async () => {
    invokeCommandMock.mockResolvedValue(readyWhisperStatus());
    const res = await loadWhisperModel("/tmp/ggml-base.en.bin");
    expect(invokeCommandMock).toHaveBeenCalledWith("load_whisper_model", {
      modelPath: "/tmp/ggml-base.en.bin",
    });
    expect(res.state).toBe("ready");
  });

  it("calls get_whisper_model_status", async () => {
    invokeCommandMock.mockResolvedValue({
      state: "checking",
      message: "Checking speech recognition...",
      downloadedBytes: null,
      totalBytes: null,
      progress: null,
    });
    const res = await getWhisperModelStatus();
    expect(invokeCommandMock).toHaveBeenCalledWith("get_whisper_model_status");
    expect(res.state).toBe("checking");
  });

  it("calls get_recording_state", async () => {
    invokeCommandMock.mockResolvedValue({
      state: "recording",
      operationId: "op_1",
      maxDurationSecs: 60,
    });
    const res = await getRecordingState();
    expect(invokeCommandMock).toHaveBeenCalledWith("get_recording_state");
    expect(res.state).toBe("recording");
    expect(res.maxDurationSecs).toBe(60);
  });

  it("calls submit_interaction_question with operation id, question, and default mode", async () => {
    invokeCommandMock.mockResolvedValue({
      operationId: "cap_1",
      answer: "The screen shows a chart.",
    });
    const res = await submitInteractionQuestion("cap_1", "  What is shown?  ");
    expect(invokeCommandMock).toHaveBeenCalledWith("submit_interaction_question", {
      operationId: "cap_1",
      question: "  What is shown?  ",
      mode: "solve",
    });
    expect(res).toEqual({
      operationId: "cap_1",
      answer: "The screen shows a chart.",
    });
  });

  it("calls submit_interaction_question with a selected mode", async () => {
    invokeCommandMock.mockResolvedValue({
      operationId: "cap_1",
      answer: "Summary.",
    });
    const mode: QuickAskMode = "summarize";
    await submitInteractionQuestion("cap_1", "What is shown?", mode);
    expect(invokeCommandMock).toHaveBeenCalledWith("submit_interaction_question", {
      operationId: "cap_1",
      question: "What is shown?",
      mode: "summarize",
    });
  });

  it("propagates IPC errors from submit_interaction_question", async () => {
    invokeCommandMock.mockRejectedValue({
      code: "ollama_unavailable",
      message: "Ollama is unreachable.",
    });
    await expect(
      submitInteractionQuestion("cap_1", "What is shown?", "explain"),
    ).rejects.toMatchObject({
      code: "ollama_unavailable",
      message: "Ollama is unreachable.",
    });
  });

  it("calls initialize_whisper_model", async () => {
    invokeCommandMock.mockResolvedValue(readyWhisperStatus());
    const res = await initializeWhisperModel();
    expect(invokeCommandMock).toHaveBeenCalledWith("initialize_whisper_model");
    expect(res).toEqual(readyWhisperStatus());
  });

  it("propagates IPC errors from initialize_whisper_model", async () => {
    invokeCommandMock.mockRejectedValue({
      code: "whisper_load_failed",
      message: "Whisper model could not be loaded.",
    });
    await expect(initializeWhisperModel()).rejects.toMatchObject({
      code: "whisper_load_failed",
      message: "Whisper model could not be loaded.",
    });
  });

  it("calls get_ollama_status", async () => {
    invokeCommandMock.mockResolvedValue({
      reachable: true,
      modelAvailable: true,
    });
    const res = await getOllamaStatus();
    expect(invokeCommandMock).toHaveBeenCalledWith("get_ollama_status");
    expect(res).toEqual({
      reachable: true,
      modelAvailable: true,
    });
  });

  it("propagates IPC errors from get_ollama_status", async () => {
    invokeCommandMock.mockRejectedValue({
      code: "ollama_unavailable",
      message: "Ollama is unreachable.",
    });
    await expect(getOllamaStatus()).rejects.toMatchObject({
      code: "ollama_unavailable",
      message: "Ollama is unreachable.",
    });
  });
});
