import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { listen } from "@tauri-apps/api/event";
import { PaletteWindow } from "./PaletteWindow";
import {
  getInteractionState,
  getRecordingState,
  startInteraction,
  submitInteractionQuestion,
} from "../services/interaction";
import { hidePalette } from "../services/palette";

const mocks = vi.hoisted(() => ({
  listeners: new Map<string, (event: { payload: unknown }) => void>(),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (event: string, handler: (event: { payload: unknown }) => void) => {
    mocks.listeners.set(event, handler);
    return () => {
      mocks.listeners.delete(event);
    };
  }),
}));

vi.mock("../services/interaction", () => ({
  getInteractionState: vi.fn(),
  getRecordingState: vi.fn(),
  startInteraction: vi.fn(),
  submitInteractionQuestion: vi.fn(),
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

    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Stop listening" }));
    expect(hidePalette).not.toHaveBeenCalled(); // Stop should not hide palette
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
    const textarea = screen.getByRole("textbox", { name: "Transcript" });
    expect(textarea).toHaveValue("When is the public release?");

    // Click explicit Submit button
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));

    await waitFor(() => {
      expect(submitInteractionQuestion).toHaveBeenCalledWith(
        "op-1",
        "When is the public release?",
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
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));
    await waitFor(() => expect(screen.findByText("The release is on Friday.")).toBeInTheDocument());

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
    fireEvent.click(screen.getByRole("button", { name: "Submit" }));
    await waitFor(() => expect(screen.findByText("The release is on Friday.")).toBeInTheDocument());

    fireEvent.click(screen.getByRole("button", { name: "Ask Again" }));
    expect(startInteraction).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("Glance Listening")).toBeInTheDocument();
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

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "audio_permission_denied: Microphone permission is disabled.",
    );
  });
});
