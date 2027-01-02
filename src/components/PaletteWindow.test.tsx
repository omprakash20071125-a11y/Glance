import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { listen } from "@tauri-apps/api/event";
import { PaletteWindow } from "./PaletteWindow";
import {
  getInteractionState,
  getRecordingState,
  startInteraction,
  stopRecording,
  submitInteractionQuestion,
} from "../services/interaction";
import { hidePalette } from "../services/palette";

const mocks = vi.hoisted(() => ({
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
  unlisteners: [] as Array<ReturnType<typeof vi.fn>>,
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (event: string, handler: (event: { payload: unknown }) => void) => {
    mocks.listeners.set(event, handler);
    const unlisten = vi.fn(() => {
      mocks.listeners.delete(event);
    });
    mocks.unlisteners.push(unlisten);
    return unlisten;
  }),
}));

vi.mock("../services/interaction", () => ({
  getInteractionState: vi.fn(),
  getRecordingState: vi.fn(),
  startInteraction: vi.fn(),
  submitInteractionQuestion: vi.fn(),
  stopRecording: vi.fn().mockResolvedValue(undefined),
}));

vi.mock("../services/palette", () => ({
  hidePalette: vi.fn(),
  resizePalette: vi.fn().mockResolvedValue(undefined),
}));

const prepared = {
  operationId: "op-1",
  width: 1280,
  height: 800,
  format: "png",
  byteLen: 1024,
};

function emit<T>(event: string, payload: T) {
  const handler = mocks.listeners.get(event);
  expect(handler).toBeDefined();
  act(() => {
    handler?.({ payload });
  });
}

describe("PaletteWindow", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.listeners.clear();
    mocks.unlisteners.length = 0;
    vi.mocked(getInteractionState).mockResolvedValue({
      state: "idle",
      operationId: null,
      prepared: null,
    });
    vi.mocked(getRecordingState).mockResolvedValue({
      state: "idle",
      operationId: null,
      maxDurationSecs: 30,
    });
    vi.mocked(hidePalette).mockResolvedValue(undefined);
    vi.mocked(startInteraction).mockResolvedValue({ operationId: "op-1" });
    vi.mocked(submitInteractionQuestion).mockResolvedValue({
      operationId: "op-1",
      answer: "The release is on Friday.",
    });
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: { writeText: vi.fn().mockResolvedValue(undefined) },
    });
  });

  it("shows listening state and stop button", async () => {
    render(<PaletteWindow />);

    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Stop listening" }));
    expect(hidePalette).not.toHaveBeenCalled(); // Stop should not hide palette
    expect(stopRecording).toHaveBeenCalledWith("op-1"); // Stop should call stopRecording
    expect(listen).toHaveBeenCalledWith(
      "interaction_started",
      expect.any(Function),
    );
  });

  it("populates transcript in textarea and submit sends edited question", async () => {
    render(<PaletteWindow />);

    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();

    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    // Transcription completes - transcript goes to textarea, NOT auto-submitted
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "When is the public release?",
    });

    // Wait for transcript to appear in textarea
    const textarea = screen.getByRole("textbox", { name: "Your question" });
    expect(textarea).toHaveValue("When is the public release?");

    // Click explicit Submit button
    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));

    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledWith(
        "op-1",
        "When is the public release?",
        "solve",
      );
    });

    expect(
      await screen.findByText("The release is on Friday."),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/Answered locally on device/),
    ).toBeInTheDocument();
    expect(screen.getByText(/100% Local/)).toBeInTheDocument();
  });

  it("copies the answer and marks it copied", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "When is the public release?",
    });

    // Click explicit Submit button to get the answer
    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));
    expect(await screen.findByText("The release is on Friday.")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Copy Answer" }));

    await waitFor(() => {
      expect(navigator.clipboard.writeText).toHaveBeenCalledWith("The release is on Friday.");
    });
    expect(await screen.findByText("Copied")).toBeInTheDocument();
  });

  it("restarts interaction from Ask Again", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "When is the public release?",
    });

    // Click Submit to display the answer first
    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));
    expect(await screen.findByText("The release is on Friday.")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Ask Again" }));
    expect(startInteraction).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
  });

  it("shows mode selector and submits selected mode", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "Review this SQL",
    });

    expect(screen.getByRole("radiogroup", { name: "Quick ask mode" })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Solve" })).toHaveAttribute("aria-checked", "true");

    fireEvent.click(screen.getByRole("radio", { name: "Review" }));
    expect(screen.getByRole("radio", { name: "Review" })).toHaveAttribute("aria-checked", "true");

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));
    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledWith("op-1", "Review this SQL", "review");
    });
  });

  it("resets mode to solve for a new interaction", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", { operationId: "op-1", transcript: "Explain this" });
    fireEvent.click(screen.getByRole("radio", { name: "Explain" }));
    expect(screen.getByRole("radio", { name: "Explain" })).toHaveAttribute("aria-checked", "true");

    emit("interaction_started", { operationId: "op-2" });
    emit("interaction_screenshot_ready", { operationId: "op-2", prepared: { ...prepared, operationId: "op-2" } });
    emit("transcription_completed", { operationId: "op-2", transcript: "Next question" });

    expect(await screen.findByDisplayValue("Next question")).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Solve" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));
    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledWith("op-2", "Next question", "solve");
    });
  });

  it("shows permission errors", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_failed", {
      operationId: "op-1",
      code: "audio_permission_denied",
      message: "Microphone permission is disabled.",
    });

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Microphone permission is disabled.");
  });

  it("ignores stale events from an older operation", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_started", { operationId: "op-2" });

    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "stale transcript",
    });
    emit("interaction_answer_delta", {
      operationId: "op-1",
      delta: "stale answer",
    });
    emit("recording_failed", {
      operationId: "op-1",
      code: "audio_permission_denied",
      message: "Stale recording failure.",
    });
    emit("transcription_failed", {
      operationId: "op-1",
      code: "transcription_failed",
      message: "Stale transcription failure.",
    });
    emit("interaction_failed", {
      operationId: "op-1",
      code: "internal",
      message: "Stale interaction failure.",
    });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });

    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(screen.queryByDisplayValue("stale transcript")).not.toBeInTheDocument();
    expect(screen.queryByText("stale answer")).not.toBeInTheDocument();

    // Stale screenshot must not make op-2 submittable.
    emit("transcription_completed", {
      operationId: "op-2",
      transcript: "current question",
    });
    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The screenshot is not ready yet. Please try again.",
    );
    expect(submitInteractionQuestion).not.toHaveBeenCalled();
  });

  it("shows transcription failure and recovers with Ask Again", async () => {
    vi.mocked(startInteraction)
      .mockResolvedValueOnce({ operationId: "op-1" })
      .mockResolvedValueOnce({ operationId: "op-2" });

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("transcription_failed", {
      operationId: "op-1",
      code: "transcription_failed",
      message: "Speech recognition failed.",
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Speech recognition failed.",
    );

    fireEvent.click(screen.getByRole("button", { name: "Try Again" }));

    await waitFor(() => {
      expect(startInteraction).toHaveBeenCalledTimes(1);
    });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("shows interaction failure and recovers with Ask Again", async () => {
    vi.mocked(startInteraction)
      .mockResolvedValueOnce({ operationId: "op-1" })
      .mockResolvedValueOnce({ operationId: "op-2" });

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_failed", {
      operationId: "op-1",
      code: "internal",
      message: "Interaction could not be completed.",
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Interaction could not be completed.",
    );

    fireEvent.click(screen.getByRole("button", { name: "Try Again" }));

    await waitFor(() => {
      expect(startInteraction).toHaveBeenCalledTimes(1);
    });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
  });

  it("shows recording-start failure and recovers with Ask Again", async () => {
    vi.mocked(startInteraction)
      .mockResolvedValueOnce({ operationId: "op-1" })
      .mockResolvedValueOnce({ operationId: "op-2" });

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
      expect(mocks.listeners.has("recording_failed")).toBe(true);
    });

    // Shortcut/start path: interaction id is known before recording fails.
    emit("interaction_started", { operationId: "op-1" });
    emit("recording_failed", {
      operationId: "op-1",
      code: "audio_permission_denied",
      message: "Microphone permission is disabled.",
    });

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Microphone permission is disabled.");
    expect(screen.queryByText("Glance Listening")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Try Again" }));

    await waitFor(() => {
      expect(startInteraction).toHaveBeenCalledTimes(1);
    });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("blocks submit when screenshot is not ready and shows a clear error", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "What is on screen?",
    });

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "The screenshot is not ready yet. Please try again.",
    );
    expect(submitInteractionQuestion).not.toHaveBeenCalled();
  });

  it("keeps question and allows retry after submission failure", async () => {
    vi.mocked(submitInteractionQuestion)
      .mockRejectedValueOnce(
        new Error("Ollama is unavailable or timed out. Make sure Ollama is running and try again."),
      )
      .mockResolvedValueOnce({
        operationId: "op-1",
        answer: "The release is on Friday.",
      });

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "When is the public release?",
    });

    const textarea = screen.getByRole("textbox", { name: "Your question" });
    expect(textarea).toHaveValue("When is the public release?");

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Ollama is unavailable or timed out. Make sure Ollama is running and try again.",
    );
    expect(screen.getByRole("textbox", { name: "Your question" })).toHaveValue(
      "When is the public release?",
    );
    expect(screen.getByRole("button", { name: "Ask Glance" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Try Again" })).not.toBeInTheDocument();
    expect(startInteraction).not.toHaveBeenCalled();
    expect(submitInteractionQuestion).toHaveBeenCalledTimes(1);
    expect(submitInteractionQuestion).toHaveBeenNthCalledWith(
      1,
      "op-1",
      "When is the public release?",
      "solve",
    );

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));

    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledTimes(2);
    });
    expect(submitInteractionQuestion).toHaveBeenNthCalledWith(
      2,
      "op-1",
      "When is the public release?",
      "solve",
    );
    expect(
      await screen.findByText("The release is on Friday."),
    ).toBeInTheDocument();
  });

  it("accumulates answer deltas and renders the final answer", async () => {
    let resolveSubmit!: (value: { operationId: string; answer: string }) => void;
    vi.mocked(submitInteractionQuestion).mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveSubmit = resolve;
        }),
    );

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "When is the public release?",
    });

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));

    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledTimes(1);
    });

    emit("interaction_answer_delta", { operationId: "op-1", delta: "The release " });
    emit("interaction_answer_delta", { operationId: "op-1", delta: "is on Friday." });

    expect(await screen.findByText("The release is on Friday.")).toBeInTheDocument();

    await act(async () => {
      resolveSubmit({ operationId: "op-1", answer: "The release is on Friday." });
    });

    expect(await screen.findByText("The release is on Friday.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Copy Answer" })).toBeInTheDocument();
  });

  it("handles Escape: stops recording when listening, otherwise hides palette", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(stopRecording).toHaveBeenCalledWith("op-1");
    });
    expect(hidePalette).not.toHaveBeenCalled();

    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "ready question",
    });
    expect(await screen.findByDisplayValue("ready question")).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(hidePalette).toHaveBeenCalledTimes(1);
    });
  });

  it("cleans up listeners on unmount and ignores late events", async () => {
    const { unmount } = render(<PaletteWindow />);

    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
      expect(mocks.listeners.has("interaction_failed")).toBe(true);
    });

    const captured = new Map(mocks.listeners);
    expect(mocks.unlisteners.length).toBeGreaterThan(0);

    unmount();

    mocks.unlisteners.forEach((unlisten) => {
      expect(unlisten).toHaveBeenCalled();
    });
    expect(mocks.listeners.size).toBe(0);

    act(() => {
      captured.get("interaction_started")?.({ payload: { operationId: "late-op" } });
      captured.get("interaction_failed")?.({
        payload: { operationId: "late-op", code: "internal", message: "late failure" },
      });
      captured.get("transcription_completed")?.({
        payload: { operationId: "late-op", transcript: "late transcript" },
      });
    });

    expect(startInteraction).not.toHaveBeenCalled();
    expect(stopRecording).not.toHaveBeenCalled();
    expect(submitInteractionQuestion).not.toHaveBeenCalled();
    expect(hidePalette).not.toHaveBeenCalled();
    expect(captured.size).toBeGreaterThan(0);
  });

  it("shows error and allows retry when stop recording fails", async () => {
    vi.mocked(stopRecording)
      .mockRejectedValueOnce(new Error("Microphone stop failed."))
      .mockResolvedValueOnce({
        operationId: "op-1",
        frames: 1,
        channels: 1,
        sampleRate: 16000,
      });

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Stop listening" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("Microphone stop failed.");
    expect(screen.getByText("Glance Listening")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stop listening" })).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Stop listening" }));

    await waitFor(() => {
      expect(stopRecording).toHaveBeenCalledTimes(2);
    });
    expect(stopRecording).toHaveBeenNthCalledWith(1, "op-1");
    expect(stopRecording).toHaveBeenNthCalledWith(2, "op-1");
  });

  it("transitions from listening to processing when recording_stopped arrives", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("recording_stopped")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();

    emit("recording_stopped", {
      operationId: "op-1",
      frames: 128,
      channels: 1,
      sampleRate: 16000,
    });

    expect(await screen.findByText("Thinking")).toBeInTheDocument();
    expect(screen.getByText(/Working on it locally/i)).toBeInTheDocument();
    expect(screen.queryByText("Glance Listening")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Stop listening" })).not.toBeInTheDocument();
  });

  it("ignores stale recording_stopped events", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("recording_stopped")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_started", { operationId: "op-2" });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();

    emit("recording_stopped", {
      operationId: "op-1",
      frames: 128,
      channels: 1,
      sampleRate: 16000,
    });

    expect(screen.getByText("Glance Listening")).toBeInTheDocument();
    expect(screen.queryByText("Thinking")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Stop listening" })).toBeInTheDocument();
  });

  it("handles recording_stopped then transcription events to reach review", async () => {
    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("recording_stopped")).toBe(true);
      expect(mocks.listeners.has("transcription_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("recording_stopped", {
      operationId: "op-1",
      frames: 128,
      channels: 1,
      sampleRate: 16000,
    });
    expect(await screen.findByText("Thinking")).toBeInTheDocument();

    emit("transcription_started", { operationId: "op-1" });
    expect(screen.getByText(/Working on it locally/i)).toBeInTheDocument();

    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "When is the public release?",
    });

    expect(await screen.findByRole("textbox", { name: "Your question" })).toHaveValue(
      "When is the public release?",
    );
    expect(screen.getByText("Ready to ask")).toBeInTheDocument();
    expect(screen.queryByText("Thinking")).not.toBeInTheDocument();
  });

  it("ignores stale in-flight answer after a new interaction starts", async () => {
    let resolveOldSubmit!: (value: { operationId: string; answer: string }) => void;
    vi.mocked(submitInteractionQuestion).mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveOldSubmit = resolve;
        }),
    );

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "Old question",
    });

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));
    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledTimes(1);
    });
    expect(submitInteractionQuestion).toHaveBeenCalledWith("op-1", "Old question", "solve");

    // A new interaction starts while the previous answer request is still in flight.
    emit("interaction_started", { operationId: "op-2" });
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
    expect(screen.queryByText("Old question")).not.toBeInTheDocument();

    await act(async () => {
      resolveOldSubmit({ operationId: "op-1", answer: "Old stale answer" });
    });

    expect(screen.queryByText("Old stale answer")).not.toBeInTheDocument();
    expect(screen.getByText("Glance Listening")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Copy Answer" })).not.toBeInTheDocument();

    emit("interaction_screenshot_ready", {
      operationId: "op-2",
      prepared: { ...prepared, operationId: "op-2" },
    });
    emit("transcription_completed", {
      operationId: "op-2",
      transcript: "New question",
    });

    vi.mocked(submitInteractionQuestion).mockResolvedValueOnce({
      operationId: "op-2",
      answer: "Fresh answer",
    });

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));
    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledTimes(2);
    });
    expect(submitInteractionQuestion).toHaveBeenLastCalledWith("op-2", "New question", "solve");
    expect(await screen.findByText("Fresh answer")).toBeInTheDocument();
  });

  it("handles duplicate interaction_started events for the same operation", async () => {
    vi.mocked(submitInteractionQuestion).mockResolvedValue({
      operationId: "op-1",
      answer: "The release is on Friday.",
    });

    render(<PaletteWindow />);
    await waitFor(() => {
      expect(mocks.listeners.has("interaction_started")).toBe(true);
    });

    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_started", { operationId: "op-1" });
    emit("interaction_started", { operationId: "op-1" });

    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();

    emit("interaction_screenshot_ready", { operationId: "op-1", prepared });
    emit("transcription_completed", {
      operationId: "op-1",
      transcript: "When is the public release?",
    });

    const textarea = screen.getByRole("textbox", { name: "Your question" });
    expect(textarea).toHaveValue("When is the public release?");

    fireEvent.click(screen.getByRole("button", { name: "Ask Glance" }));
    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledTimes(1);
    });
    expect(submitInteractionQuestion).toHaveBeenCalledWith(
      "op-1",
      "When is the public release?",
      "solve",
    );
    expect(await screen.findByText("The release is on Friday.")).toBeInTheDocument();
  });
});
