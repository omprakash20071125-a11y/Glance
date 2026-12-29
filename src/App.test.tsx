
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import App from "./App";
import { GlanceIpcError } from "./services/ipc";

const mocks = vi.hoisted(() => ({
  listen: vi.fn(),
  startInteraction: vi.fn(),
  acknowledgeInteractionReady: vi.fn(),
  cancelInteraction: vi.fn(),
  getInteractionState: vi.fn(),
  stopRecording: vi.fn(),
  getWhisperModelStatus: vi.fn(),
  initializeWhisperModel: vi.fn(),
  loadWhisperModel: vi.fn(),
  submitInteractionQuestion: vi.fn(),
  captureMonitor: vi.fn(),
  recaptureMonitor: vi.fn(),
  getCaptureState: vi.fn(),
  getPendingCapture: vi.fn(),
  discardPendingCapture: vi.fn(),
  cancelCapture: vi.fn(),
  finalizeCaptureFull: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: mocks.listen,
}));

vi.mock("./services/interaction", () => ({
  startInteraction: mocks.startInteraction,
  acknowledgeInteractionReady: mocks.acknowledgeInteractionReady,
  cancelInteraction: mocks.cancelInteraction,
  getInteractionState: mocks.getInteractionState,
  stopRecording: mocks.stopRecording,
  getWhisperModelStatus: mocks.getWhisperModelStatus,
  initializeWhisperModel: mocks.initializeWhisperModel,
  loadWhisperModel: mocks.loadWhisperModel,
  submitInteractionQuestion: mocks.submitInteractionQuestion,
}));

vi.mock("./services/settings", () => ({
  getAppSettings: vi.fn(async () => ({
    welcomeAcknowledged: true,
    setupCompleted: true,
  })),
  acknowledgeWelcome: vi.fn(),
  completeSetup: vi.fn(),
  quitApplication: vi.fn(),
}));

vi.mock("./services/capture", () => ({
  captureMonitor: mocks.captureMonitor,
  recaptureMonitor: mocks.recaptureMonitor,
  getCaptureState: mocks.getCaptureState,
  getPendingCapture: mocks.getPendingCapture,
  discardPendingCapture: mocks.discardPendingCapture,
  cancelCapture: mocks.cancelCapture,
  finalizeCaptureFull: mocks.finalizeCaptureFull,
}));

type EventCallback<T> = (event: { payload: T }) => void;

const eventCallbacks = new Map<string, EventCallback<unknown>>();

const preparedImage = {
  operationId: "cap_1",
  width: 2048,
  height: 1332,
  format: "png",
  byteLen: 123456,
};

function makeWhisperStatus(
  state: string,
  message: string,
  progress: number | null = null,
) {
  return {
    state,
    message,
    downloadedBytes: null,
    totalBytes: null,
    progress,
  };
}

async function emitEvent<T>(name: string, payload: T) {
  const callback = eventCallbacks.get(name);

  if (!callback) {
    throw new Error(`Listener not registered: ${name}`);
  }

  await act(async () => {
    callback({ payload });
  });
}

async function waitForListeners() {
  await waitFor(() => {
    expect(eventCallbacks.has("interaction_started")).toBe(true);
    expect(eventCallbacks.has("interaction_capture_ready")).toBe(true);
    expect(eventCallbacks.has("interaction_screenshot_ready")).toBe(true);
    expect(eventCallbacks.has("interaction_failed")).toBe(true);
    expect(eventCallbacks.has("recording_started")).toBe(true);
    expect(eventCallbacks.has("recording_stopped")).toBe(true);
    expect(eventCallbacks.has("recording_failed")).toBe(true);
    expect(eventCallbacks.has("transcription_started")).toBe(true);
    expect(eventCallbacks.has("transcription_completed")).toBe(true);
    expect(eventCallbacks.has("transcription_failed")).toBe(true);
  });
}

describe("App interaction lifecycle", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    eventCallbacks.clear();

    mocks.listen.mockImplementation(
      async (eventName: string, callback: EventCallback<unknown>) => {
        eventCallbacks.set(eventName, callback);
        return () => eventCallbacks.delete(eventName);
      },
    );

    mocks.getInteractionState.mockResolvedValue({
      state: "idle",
      operationId: null,
      prepared: null,
    });

    mocks.getCaptureState.mockResolvedValue({
      state: "idle",
      pending: null,
      prepared: null,
    });

    mocks.getPendingCapture.mockResolvedValue(null);

    mocks.startInteraction.mockResolvedValue({
      operationId: "cap_1",
    });

    mocks.acknowledgeInteractionReady.mockResolvedValue(preparedImage);
    mocks.cancelInteraction.mockResolvedValue(undefined);
    mocks.stopRecording.mockResolvedValue({
      operationId: "cap_1",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });
    const readyStatus = {
      state: "ready",
      message: "Whisper is ready.",
      downloadedBytes: null,
      totalBytes: null,
      progress: null,
    };
    mocks.getWhisperModelStatus.mockResolvedValue(readyStatus);
    mocks.initializeWhisperModel.mockResolvedValue(readyStatus);
    mocks.loadWhisperModel.mockResolvedValue(readyStatus);
    mocks.submitInteractionQuestion.mockResolvedValue({
      operationId: "cap_1",
      answer: "The screen shows a chart.",
    });
  });

  it("renders Glance and registers all interaction event listeners", async () => {
    render(<App />);

    expect(
      screen.getByRole("heading", { level: 1, name: "Glance" }),
    ).toBeInTheDocument();

    expect(
      screen.getByRole("heading", { name: "Interaction (M2)" }),
    ).toBeInTheDocument();

    await waitForListeners();
  });

  it("shows the orb immediately on interaction start and keeps screenshot preparing in background", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await screen.findByText("Active operation: cap_1");

    expect(mocks.startInteraction).toHaveBeenCalledOnce();
    expect(await screen.findByLabelText("Interaction orb")).toBeInTheDocument();
    expect(screen.getByText(/Preparing screenshot in background/)).toBeInTheDocument();
    expect(mocks.acknowledgeInteractionReady).not.toHaveBeenCalled();

    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });

    expect(
      await screen.findByText(/Prepared: op=cap_1/),
    ).toBeInTheDocument();
  });

  it("cancels an active interaction and clears prepared metadata", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await screen.findByText("Active operation: cap_1");

    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });

    await screen.findByText(/Prepared: op=cap_1/);

    fireEvent.click(
      screen.getByRole("button", { name: "Cancel interaction" }),
    );

    await waitFor(() => {
      expect(mocks.cancelInteraction).toHaveBeenCalledWith("cap_1");
      expect(screen.getByText("Active operation: None")).toBeInTheDocument();
    });

    expect(screen.queryByLabelText("Interaction orb")).not.toBeInTheDocument();
    expect(screen.queryByText(/Prepared: op=cap_1/)).not.toBeInTheDocument();
  });

  it("clears the interaction when Rust reports a failure", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await screen.findByText("Active operation: cap_1");

    await emitEvent("interaction_failed", {
      operationId: "cap_1",
      code: "capture_unavailable",
      message: "Capture failed.",
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "capture_unavailable: Capture failed.",
    );

    expect(screen.getByText("Active operation: None")).toBeInTheDocument();
    expect(screen.queryByLabelText("Interaction orb")).not.toBeInTheDocument();
  });

  it("ignores screenshot-ready events from an older operation", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await screen.findByText("Active operation: cap_1");

    await emitEvent("interaction_started", {
      operationId: "cap_2",
    });

    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });

    expect(screen.getByText("Active operation: cap_2")).toBeInTheDocument();
    expect(screen.getByLabelText("Interaction orb")).toBeInTheDocument();
    expect(screen.queryByText(/Prepared: op=cap_1/)).not.toBeInTheDocument();
    expect(mocks.acknowledgeInteractionReady).not.toHaveBeenCalled();
  });

  it("does not reset the orb phase when the start command response repeats the started event", async () => {
    let resolveStart!: (value: { operationId: string }) => void;

    mocks.startInteraction.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveStart = resolve;
        }),
    );

    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await emitEvent("interaction_started", {
      operationId: "cap_1",
    });

    expect(await screen.findByLabelText("Interaction orb")).toBeInTheDocument();

    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });

    await act(async () => {
      resolveStart({ operationId: "cap_1" });
    });

    expect(screen.getByLabelText("Interaction orb")).toBeInTheDocument();
    expect(screen.getByText(/Prepared: op=cap_1/)).toBeInTheDocument();
    expect(mocks.acknowledgeInteractionReady).not.toHaveBeenCalled();
  });

  it("does not apply a preparation response after a newer interaction starts", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await screen.findByText("Active operation: cap_1");

    await emitEvent("interaction_started", {
      operationId: "cap_2",
    });

    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });

    expect(screen.getByText("Active operation: cap_2")).toBeInTheDocument();
    expect(screen.queryByText(/Prepared: op=cap_1/)).not.toBeInTheDocument();
    expect(mocks.acknowledgeInteractionReady).not.toHaveBeenCalled();
  });

  it("shows a safe error when starting an interaction fails", async () => {
    mocks.startInteraction.mockRejectedValue(
      new GlanceIpcError({
        code: "capture_unavailable",
        message: "No display available.",
      }),
    );

    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "capture_unavailable: No display available.",
    );
  });

  it("shows a safe error when the IPC error is unknown", async () => {
    mocks.startInteraction.mockRejectedValue("raw internal details");

    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    const alert = await screen.findByRole("alert");

    expect(alert).toHaveTextContent(
      "internal: An unexpected error occurred. Please try again.",
    );
    expect(alert).not.toHaveTextContent("raw internal details");
  });

  async function enterRecordingPhase() {
    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await screen.findByText("Active operation: cap_1");
    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });
    await screen.findByText(/Prepared: op=cap_1/);
    await emitEvent("recording_started", {
      operationId: "cap_1",
      maxDurationSecs: 60,
    });
  }

  it("shows the recording phase, invokes backend stop from the orb, and shows stopped", async () => {
    render(<App />);
    await waitForListeners();
    await enterRecordingPhase();

    expect(screen.getByText(/Recording \(auto-stops in 60s\)/)).toBeInTheDocument();

    fireEvent.click(
      screen.getByRole("button", { name: "Stop recording" }),
    );

    await waitFor(() => {
      expect(mocks.stopRecording).toHaveBeenCalledWith("cap_1");
    });

    await emitEvent("recording_stopped", {
      operationId: "cap_1",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });

    expect(screen.getByText(/Recording stopped/)).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Stop recording" }),
    ).not.toBeInTheDocument();
  });

  it("ignores stale recording events from an older operation", async () => {
    render(<App />);
    await waitForListeners();
    await enterRecordingPhase();

    await emitEvent("recording_started", {
      operationId: "cap_0",
      maxDurationSecs: 60,
    });
    await emitEvent("recording_stopped", {
      operationId: "cap_0",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });
    await emitEvent("recording_failed", {
      operationId: "cap_0",
      code: "audio_device_unavailable",
      message: "Old microphone error.",
    });

    expect(screen.getByText(/Recording \(auto-stops in 60s\)/)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("clears the orb and shows a safe error when recording fails", async () => {
    render(<App />);
    await waitForListeners();
    await enterRecordingPhase();

    await emitEvent("recording_failed", {
      operationId: "cap_1",
      code: "audio_device_unavailable",
      message: "Microphone recording is unavailable.",
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "audio_device_unavailable: Microphone recording is unavailable.",
    );
    expect(screen.getByText("Active operation: None")).toBeInTheDocument();
    expect(screen.queryByLabelText("Interaction orb")).not.toBeInTheDocument();
  });

  it("does not overwrite the recording phase when readiness resolves after recording_started", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );

    await screen.findByText("Active operation: cap_1");
    await emitEvent("recording_started", {
      operationId: "cap_1",
      maxDurationSecs: 60,
    });

    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });

    expect(screen.getByText(/Recording \(auto-stops in 60s\)/)).toBeInTheDocument();
    expect(screen.queryByText(/Image ready/)).not.toBeInTheDocument();
    expect(screen.getByText(/Prepared: op=cap_1/)).toBeInTheDocument();
  });

  it("cleans up recording UI on cancellation and ignores late events", async () => {
    render(<App />);
    await waitForListeners();
    await enterRecordingPhase();

    fireEvent.click(
      screen.getByRole("button", { name: "Cancel interaction" }),
    );

    await waitFor(() => {
      expect(screen.getByText("Active operation: None")).toBeInTheDocument();
    });

    await emitEvent("recording_stopped", {
      operationId: "cap_1",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });
    await emitEvent("recording_failed", {
      operationId: "cap_1",
      code: "audio_device_unavailable",
      message: "Late error.",
    });

    expect(screen.queryByLabelText("Interaction orb")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("queries Whisper model status on initialization and shows checking when not ready", async () => {
    mocks.getWhisperModelStatus.mockResolvedValueOnce(
      makeWhisperStatus("checking", "Checking speech recognition..."),
    );
    mocks.initializeWhisperModel.mockResolvedValueOnce(
      makeWhisperStatus("loading", "Loading speech recognition..."),
    );

    render(<App />);
    await waitForListeners();

    expect(mocks.getWhisperModelStatus).toHaveBeenCalledOnce();
    expect(mocks.initializeWhisperModel).toHaveBeenCalledOnce();
    expect(
      await screen.findByText("Preparing speech recognition..."),
    ).toBeInTheDocument();
  });

  it("displays an already-ready Whisper status from initialization", async () => {
    render(<App />);
    await waitForListeners();

    expect(await screen.findByText("Whisper is ready.")).toBeInTheDocument();
    expect(mocks.initializeWhisperModel).not.toHaveBeenCalled();
  });

  it("automatically initializes Whisper when status is not ready", async () => {
    mocks.getWhisperModelStatus.mockResolvedValueOnce(
      makeWhisperStatus("checking", "Checking speech recognition..."),
    );
    mocks.initializeWhisperModel.mockResolvedValueOnce(
      makeWhisperStatus("ready", "Whisper is ready."),
    );

    render(<App />);
    await waitForListeners();

    await waitFor(() => {
      expect(mocks.initializeWhisperModel).toHaveBeenCalledOnce();
    });
    expect(await screen.findByText("Whisper is ready.")).toBeInTheDocument();
  });

  it("shows downloading progress from Whisper status events", async () => {
    mocks.getWhisperModelStatus.mockResolvedValueOnce(
      makeWhisperStatus("downloading", "Preparing speech recognition...", 12),
    );
    mocks.initializeWhisperModel.mockResolvedValueOnce(
      makeWhisperStatus("downloading", "Preparing speech recognition...", 12),
    );

    render(<App />);
    await waitForListeners();

    expect(await screen.findByText(/12%/)).toBeInTheDocument();

    await emitEvent("whisper_model_download_progress", {
      downloadedBytes: 500,
      totalBytes: 1000,
      progress: 50,
    });

    expect(await screen.findByText(/50%/)).toBeInTheDocument();
  });

  it("shows error and retries Whisper initialization on demand", async () => {
    mocks.getWhisperModelStatus.mockResolvedValueOnce(
      makeWhisperStatus("error", "Glance couldn't initialize speech recognition."),
    );
    mocks.initializeWhisperModel.mockResolvedValueOnce(
      makeWhisperStatus("ready", "Whisper is ready."),
    );

    render(<App />);
    await waitForListeners();

    expect(
      await screen.findByText("Glance couldn't initialize speech recognition."),
    ).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Try again" }));

    await waitFor(() => {
      expect(mocks.initializeWhisperModel).toHaveBeenCalledOnce();
    });
    expect(await screen.findByText("Whisper is ready.")).toBeInTheDocument();
  });

  it("prevents duplicate Whisper retry requests while one is in flight", async () => {
    let resolveInit!: (value: ReturnType<typeof makeWhisperStatus>) => void;
    mocks.getWhisperModelStatus.mockResolvedValueOnce(
      makeWhisperStatus("error", "Glance couldn't initialize speech recognition."),
    );
    mocks.initializeWhisperModel.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveInit = resolve;
        }),
    );

    render(<App />);
    await waitForListeners();

    await screen.findByRole("button", { name: "Try again" });
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    fireEvent.click(screen.getByRole("button", { name: "Trying..." }));

    expect(mocks.initializeWhisperModel).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveInit(makeWhisperStatus("ready", "Whisper is ready."));
    });

    expect(await screen.findByText("Whisper is ready.")).toBeInTheDocument();
  });

  it("shows a safe error when Whisper initialization IPC fails", async () => {
    mocks.getWhisperModelStatus.mockResolvedValueOnce(
      makeWhisperStatus("checking", "Checking speech recognition..."),
    );
    mocks.initializeWhisperModel.mockRejectedValueOnce(
      new GlanceIpcError({
        code: "whisper_model_unavailable",
        message: "Model file missing.",
      }),
    );

    render(<App />);
    await waitForListeners();

    expect(await screen.findByText("Model file missing.")).toBeInTheDocument();
  });

  it("does not update state from initial Whisper status after unmount", async () => {
    let resolveStatus!: (value: ReturnType<typeof makeWhisperStatus>) => void;
    mocks.getWhisperModelStatus.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveStatus = resolve;
        }),
    );
    const consoleError = vi.spyOn(console, "error").mockImplementation(() => {});

    const { unmount } = render(<App />);
    await waitForListeners();
    unmount();

    await act(async () => {
      resolveStatus(makeWhisperStatus("ready", "Whisper is ready."));
    });

    expect(consoleError).not.toHaveBeenCalled();
    consoleError.mockRestore();
  });

  it("discard calls cancelInteraction with the current operation id and clears UI on success", async () => {
    let resolveCancel!: (value: void) => void;
    mocks.cancelInteraction.mockImplementation(() => new Promise((resolve) => { resolveCancel = resolve; }));

    render(<App />);
    await waitForListeners();

    fireEvent.click(screen.getByRole("button", { name: "Start interaction (dev)" }));
    await screen.findByText("Active operation: cap_1");
    await emitEvent("interaction_screenshot_ready", { operationId: "cap_1", prepared: { ...preparedImage, operationId: "cap_1" } });
    await screen.findByLabelText("Interaction orb");
    await emitEvent("recording_started", { operationId: "cap_1" });
    await emitEvent("recording_stopped", { operationId: "cap_1" });
    await emitEvent("transcription_completed", { operationId: "cap_1", transcript: "hello world" });

    expect(await screen.findByDisplayValue("hello world")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Discard" }));

    expect(mocks.cancelInteraction).toHaveBeenCalledWith("cap_1");
    expect(screen.getByRole("button", { name: "Discarding..." })).toBeDisabled();

    await act(async () => { resolveCancel(undefined); });

    await waitFor(() => {
      expect(screen.getByText("Active operation: None")).toBeInTheDocument();
    });
    expect(screen.queryByDisplayValue("hello world")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Interaction orb")).not.toBeInTheDocument();
  });

  it("does not falsely clear transcript when discard cancellation fails", async () => {
    mocks.cancelInteraction.mockRejectedValueOnce(new GlanceIpcError({ code: "internal", message: "Cancel failed." }));

    render(<App />);
    await waitForListeners();

    fireEvent.click(screen.getByRole("button", { name: "Start interaction (dev)" }));
    await screen.findByText("Active operation: cap_1");
    await emitEvent("interaction_screenshot_ready", { operationId: "cap_1", prepared: { ...preparedImage, operationId: "cap_1" } });
    await emitEvent("recording_started", { operationId: "cap_1" });
    await emitEvent("recording_stopped", { operationId: "cap_1" });
    await emitEvent("transcription_completed", { operationId: "cap_1", transcript: "keep me" });

    expect(await screen.findByDisplayValue("keep me")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Discard" }));

    expect(await screen.findByText("internal: Cancel failed.")).toBeInTheDocument();
    expect(screen.getByDisplayValue("keep me")).toBeInTheDocument();
    expect(screen.getByText("Active operation: cap_1")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Discard" })).not.toBeDisabled();
  });

  it("prevents repeated discard requests while cancellation is in progress", async () => {
    let resolveCancel!: (value: void) => void;
    mocks.cancelInteraction.mockImplementation(() => new Promise((resolve) => { resolveCancel = resolve; }));

    render(<App />);
    await waitForListeners();

    fireEvent.click(screen.getByRole("button", { name: "Start interaction (dev)" }));
    await screen.findByText("Active operation: cap_1");
    await emitEvent("interaction_screenshot_ready", { operationId: "cap_1", prepared: { ...preparedImage, operationId: "cap_1" } });
    await emitEvent("recording_started", { operationId: "cap_1" });
    await emitEvent("recording_stopped", { operationId: "cap_1" });
    await emitEvent("transcription_completed", { operationId: "cap_1", transcript: "hello" });
    await screen.findByDisplayValue("hello");

    fireEvent.click(screen.getByRole("button", { name: "Discard" }));
    fireEvent.click(screen.getByRole("button", { name: "Discarding..." }));

    expect(mocks.cancelInteraction).toHaveBeenCalledTimes(1);

    await act(async () => { resolveCancel(undefined); });
  });

  it("a late discard cancellation response cannot clear a newer interaction", async () => {
    let resolveCancel!: (value: void) => void;
    mocks.cancelInteraction.mockImplementation(() => new Promise((resolve) => { resolveCancel = resolve; }));
    render(<App />);
    await waitForListeners();

    fireEvent.click(screen.getByRole("button", { name: "Start interaction (dev)" }));
    await screen.findByText("Active operation: cap_1");
    await emitEvent("interaction_screenshot_ready", { operationId: "cap_1", prepared: { ...preparedImage, operationId: "cap_1" } });
    await emitEvent("recording_started", { operationId: "cap_1" });
    await emitEvent("recording_stopped", { operationId: "cap_1" });
    await emitEvent("transcription_completed", { operationId: "cap_1", transcript: "old transcript" });
    await screen.findByDisplayValue("old transcript");

    fireEvent.click(screen.getByRole("button", { name: "Discard" }));
    expect(mocks.cancelInteraction).toHaveBeenCalledWith("cap_1");

    await emitEvent("interaction_started", { operationId: "cap_2" });
    await screen.findByText("Active operation: cap_2");
    await emitEvent("interaction_screenshot_ready", { operationId: "cap_2", prepared: { ...preparedImage, operationId: "cap_2" } });
    await emitEvent("recording_started", { operationId: "cap_2" });
    await emitEvent("recording_stopped", { operationId: "cap_2" });
    await emitEvent("transcription_completed", { operationId: "cap_2", transcript: "new transcript" });
    expect(await screen.findByDisplayValue("new transcript")).toBeInTheDocument();

    await act(async () => { resolveCancel(undefined); });

    expect(screen.getByText("Active operation: cap_2")).toBeInTheDocument();
    expect(screen.getByDisplayValue("new transcript")).toBeInTheDocument();
  });

  it("late transcription events cannot restore a discarded transcript", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(screen.getByRole("button", { name: "Start interaction (dev)" }));
    await screen.findByText("Active operation: cap_1");
    await emitEvent("interaction_screenshot_ready", { operationId: "cap_1", prepared: { ...preparedImage, operationId: "cap_1" } });
    await emitEvent("recording_started", { operationId: "cap_1" });
    await emitEvent("recording_stopped", { operationId: "cap_1" });
    await emitEvent("transcription_completed", { operationId: "cap_1", transcript: "old" });
    await screen.findByDisplayValue("old");

    fireEvent.click(screen.getByRole("button", { name: "Discard" }));
    await waitFor(() => expect(screen.getByText("Active operation: None")).toBeInTheDocument());

    await emitEvent("transcription_completed", { operationId: "cap_1", transcript: "stale old" });

    expect(screen.queryByDisplayValue("stale old")).not.toBeInTheDocument();
    expect(screen.getByText("Active operation: None")).toBeInTheDocument();
  });

});

describe("App Ollama submission", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    eventCallbacks.clear();

    mocks.listen.mockImplementation(
      async (eventName: string, callback: EventCallback<unknown>) => {
        eventCallbacks.set(eventName, callback);
        return () => eventCallbacks.delete(eventName);
      },
    );

    mocks.getInteractionState.mockResolvedValue({
      state: "idle",
      operationId: null,
      prepared: null,
    });
    mocks.getCaptureState.mockResolvedValue({
      state: "idle",
      pending: null,
      prepared: null,
    });
    mocks.getPendingCapture.mockResolvedValue(null);
    mocks.startInteraction.mockResolvedValue({ operationId: "cap_1" });
    mocks.acknowledgeInteractionReady.mockResolvedValue(preparedImage);
    mocks.cancelInteraction.mockResolvedValue(undefined);
    mocks.stopRecording.mockResolvedValue({
      operationId: "cap_1",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });
    const readyStatus = {
      state: "ready",
      message: "Whisper is ready.",
      downloadedBytes: null,
      totalBytes: null,
      progress: null,
    };
    mocks.getWhisperModelStatus.mockResolvedValue(readyStatus);
    mocks.initializeWhisperModel.mockResolvedValue(readyStatus);
    mocks.loadWhisperModel.mockResolvedValue(readyStatus);
    mocks.submitInteractionQuestion.mockResolvedValue({
      operationId: "cap_1",
      answer: "The screen shows a chart.",
    });
  });

  async function enterTranscriptPhase(transcript = "what is on screen") {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );
    await screen.findByText("Active operation: cap_1");
    await emitEvent("interaction_screenshot_ready", { operationId: "cap_1", prepared: { ...preparedImage, operationId: "cap_1" } });
    await screen.findByLabelText("Interaction orb");
    await emitEvent("recording_started", {
      operationId: "cap_1",
      maxDurationSecs: 60,
    });
    await emitEvent("recording_stopped", {
      operationId: "cap_1",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });
    await emitEvent("transcription_completed", {
      operationId: "cap_1",
      transcript,
    });
    return (await screen.findByDisplayValue(transcript)) as HTMLTextAreaElement;
  }

  it("disables Submit until screenshot readiness matches the active operation", async () => {
    render(<App />);
    await waitForListeners();

    fireEvent.click(
      screen.getByRole("button", { name: "Start interaction (dev)" }),
    );
    await screen.findByText("Active operation: cap_1");
    await emitEvent("recording_started", {
      operationId: "cap_1",
      maxDurationSecs: 60,
    });
    await emitEvent("recording_stopped", {
      operationId: "cap_1",
      frames: 10,
      channels: 1,
      sampleRate: 44100,
    });
    await emitEvent("transcription_completed", {
      operationId: "cap_1",
      transcript: "what is on screen",
    });
    await screen.findByDisplayValue("what is on screen");

    expect(
      screen.getByRole("button", { name: "Waiting for screenshot..." }),
    ).toBeDisabled();
    expect(mocks.submitInteractionQuestion).not.toHaveBeenCalled();

    await emitEvent("interaction_screenshot_ready", {
      operationId: "cap_1",
      prepared: preparedImage,
    });

    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    await waitFor(() => {
      expect(mocks.submitInteractionQuestion).toHaveBeenCalledWith(
        "cap_1",
        "what is on screen",
      );
    });
  });

  it("submits the edited transcript and displays the answer while preserving the question", async () => {
    const textarea = await enterTranscriptPhase("original whisper text");
    fireEvent.change(textarea, {
      target: { value: "  edited question text  " },
    });

    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    await waitFor(() => {
      expect(mocks.submitInteractionQuestion).toHaveBeenCalledWith(
        "cap_1",
        "edited question text",
      );
    });
    expect(screen.queryByText("original whisper text")).not.toBeInTheDocument();
    expect(
      await screen.findByText("The screen shows a chart."),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Glance answer:").closest('[aria-label="Glance answer"]'),
    ).toHaveStyle({ whiteSpace: "pre-wrap" });
    expect(
      screen.getByLabelText("Edited transcript"),
    ).toHaveValue("  edited question text  ");
    expect(
      screen.getByRole("button", { name: "Dismiss" }),
    ).toBeInTheDocument();
  });

  it("rejects an empty or whitespace-only transcript without calling the backend", async () => {
    const textarea = await enterTranscriptPhase("initial text");
    fireEvent.change(textarea, { target: { value: "   " } });

    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    expect(await screen.findByText("Question cannot be empty.")).toBeInTheDocument();
    expect(mocks.submitInteractionQuestion).not.toHaveBeenCalled();
  });

  it("shows a processing state and disables Submit and Discard while getting an answer", async () => {
    let resolveAnswer!: (value: {
      operationId: string;
      answer: string;
    }) => void;
    mocks.submitInteractionQuestion.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveAnswer = resolve;
        }),
    );

    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    expect(
      screen.getByRole("button", { name: "Getting answer..." }),
    ).toBeDisabled();
    expect(screen.getByRole("status")).toHaveTextContent("Getting answer...");
    expect(screen.getByRole("button", { name: "Discard" })).toBeDisabled();

    await act(async () => {
      resolveAnswer({ operationId: "cap_1", answer: "Line one\nLine two" });
    });

    expect(
      (await screen.findByLabelText("Glance answer")).textContent,
    ).toContain("Line one\nLine two");
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });

  it("prevents duplicate submissions from repeated clicks", async () => {
    let resolveAnswer!: (value: {
      operationId: string;
      answer: string;
    }) => void;
    mocks.submitInteractionQuestion.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveAnswer = resolve;
        }),
    );

    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));
    fireEvent.click(
      screen.getByRole("button", { name: "Getting answer..." }),
    );

    expect(mocks.submitInteractionQuestion).toHaveBeenCalledTimes(1);

    await act(async () => {
      resolveAnswer({ operationId: "cap_1", answer: "Only one answer" });
    });
    expect(await screen.findByText("Only one answer")).toBeInTheDocument();
  });

  it("shows a safe Ollama unavailable error, preserves the transcript, and allows retry", async () => {
    mocks.submitInteractionQuestion
      .mockRejectedValueOnce(
        new GlanceIpcError({
          code: "ollama_unavailable",
          message: "tcp connection refused 127.0.0.1:11434",
        }),
      )
      .mockResolvedValueOnce({
        operationId: "cap_1",
        answer: "Recovered answer",
      });

    await enterTranscriptPhase("keep this question");
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(/Ollama is unavailable/);
    expect(alert).not.toHaveTextContent("tcp connection refused");
    expect(screen.getByLabelText("Edited transcript")).toHaveValue(
      "keep this question",
    );
    expect(screen.getByRole("button", { name: "Submit" })).not.toBeDisabled();

    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    expect(await screen.findByText("Recovered answer")).toBeInTheDocument();
    expect(mocks.submitInteractionQuestion).toHaveBeenCalledTimes(2);
  });

  it("shows a safe model-not-installed error", async () => {
    mocks.submitInteractionQuestion.mockRejectedValueOnce(
      new GlanceIpcError({
        code: "no_eligible_vision_model",
        message: "model llava:latest not found",
      }),
    );

    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      /No vision model is installed in Ollama/,
    );
    expect(screen.getByLabelText("Edited transcript")).toHaveValue(
      "what is on screen",
    );
  });

  it("shows a safe fallback error for unexpected IPC failures", async () => {
    mocks.submitInteractionQuestion.mockRejectedValueOnce(
      new Error("secret internal stack trace"),
    );

    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "internal: An unexpected error occurred. Please try again.",
    );
    expect(alert).not.toHaveTextContent("secret internal stack trace");
  });

  it("ignores a successful response whose operation ID does not match", async () => {
    mocks.submitInteractionQuestion.mockResolvedValueOnce({
      operationId: "cap_2",
      answer: "wrong interaction answer",
    });

    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The answer does not belong to this interaction.",
    );
    expect(screen.queryByText("wrong interaction answer")).not.toBeInTheDocument();
  });

  it("ignores a stale successful response after a new interaction starts", async () => {
    let resolveAnswer!: (value: {
      operationId: string;
      answer: string;
    }) => void;
    mocks.submitInteractionQuestion.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveAnswer = resolve;
        }),
    );

    await enterTranscriptPhase("old question");
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    await emitEvent("interaction_started", { operationId: "cap_2" });
    await screen.findByText("Active operation: cap_2");

    await act(async () => {
      resolveAnswer({ operationId: "cap_1", answer: "stale answer" });
    });

    expect(screen.queryByText("stale answer")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Glance answer")).not.toBeInTheDocument();
    expect(screen.getByText("Active operation: cap_2")).toBeInTheDocument();
  });

  it("ignores a stale response after cancellation", async () => {
    let resolveAnswer!: (value: {
      operationId: string;
      answer: string;
    }) => void;
    mocks.submitInteractionQuestion.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveAnswer = resolve;
        }),
    );

    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel interaction" }));
    await waitFor(() =>
      expect(screen.getByText("Active operation: None")).toBeInTheDocument(),
    );

    await act(async () => {
      resolveAnswer({ operationId: "cap_1", answer: "late answer" });
    });

    expect(screen.queryByText("late answer")).not.toBeInTheDocument();
    expect(screen.queryByLabelText("Glance answer")).not.toBeInTheDocument();
  });

  it("ignores a stale error after cancellation", async () => {
    let rejectAnswer!: (reason: unknown) => void;
    mocks.submitInteractionQuestion.mockImplementation(
      () =>
        new Promise((_resolve, reject) => {
          rejectAnswer = reject;
        }),
    );

    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel interaction" }));
    await waitFor(() =>
      expect(screen.getByText("Active operation: None")).toBeInTheDocument(),
    );

    await act(async () => {
      rejectAnswer(
        new GlanceIpcError({
          code: "model_request_failed",
          message: "old error",
        }),
      );
    });

    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("clears the previous answer and submission error when a new interaction starts", async () => {
    await enterTranscriptPhase("first question");
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));
    expect(await screen.findByText("The screen shows a chart.")).toBeInTheDocument();

    await emitEvent("interaction_started", { operationId: "cap_2" });

    expect(screen.queryByLabelText("Glance answer")).not.toBeInTheDocument();
    expect(screen.queryByDisplayValue("first question")).not.toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.getByText("Active operation: cap_2")).toBeInTheDocument();
  });

  it("dismisses the completed interaction and clears the backend claim", async () => {
    await enterTranscriptPhase();
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));
    await screen.findByText("The screen shows a chart.");

    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));

    await waitFor(() => {
      expect(mocks.cancelInteraction).toHaveBeenCalledWith("cap_1");
      expect(screen.getByText("Active operation: None")).toBeInTheDocument();
    });
    expect(screen.queryByLabelText("Glance answer")).not.toBeInTheDocument();
  });
});
