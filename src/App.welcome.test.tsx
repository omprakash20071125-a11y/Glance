
import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import {
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";

import App from "./App";
import { GlanceIpcError } from "./services/ipc";

const mocks = vi.hoisted(() => ({
  listen: vi.fn(),
  getAppSettings: vi.fn(),
  checkScreenAccess: vi.fn(),
  checkMicrophoneAccess: vi.fn(),
  acknowledgeWelcome: vi.fn(),
  completeSetup: vi.fn(),
  showPalette: vi.fn(),
  quitApplication: vi.fn(),

  startInteraction: vi.fn(),
  acknowledgeInteractionReady: vi.fn(),
  cancelInteraction: vi.fn(),
  getInteractionState: vi.fn(),
  stopRecording: vi.fn(),
  getRecordingState: vi.fn(),
  getWhisperModelStatus: vi.fn(),
  initializeWhisperModel: vi.fn(),
  submitInteractionQuestion: vi.fn(),
  getOllamaStatus: vi.fn(),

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

vi.mock("./services/palette", () => ({
  showPalette: mocks.showPalette,
}));

vi.mock("./services/settings", () => ({
  getAppSettings: mocks.getAppSettings,
  checkScreenAccess: mocks.checkScreenAccess,
  checkMicrophoneAccess: mocks.checkMicrophoneAccess,
  acknowledgeWelcome: mocks.acknowledgeWelcome,
  completeSetup: mocks.completeSetup,
  quitApplication: mocks.quitApplication,
}));

vi.mock("./services/interaction", () => ({
  startInteraction: mocks.startInteraction,
  acknowledgeInteractionReady: mocks.acknowledgeInteractionReady,
  cancelInteraction: mocks.cancelInteraction,
  getInteractionState: mocks.getInteractionState,
  stopRecording: mocks.stopRecording,
  getRecordingState: mocks.getRecordingState,
  getWhisperModelStatus: mocks.getWhisperModelStatus,
  initializeWhisperModel: mocks.initializeWhisperModel,
  submitInteractionQuestion: mocks.submitInteractionQuestion,
  getOllamaStatus: mocks.getOllamaStatus,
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

type Handler = (event: { payload: unknown }) => void;

const eventListeners = new Map<string, Set<Handler>>();

function activeListenerCount(name: string): number {
  return eventListeners.get(name)?.size ?? 0;
}

async function emitEvent<T>(name: string, payload: T) {
  await act(async () => {
    const handlers = Array.from(eventListeners.get(name) ?? []);

    for (const handler of handlers) {
      handler({ payload });
    }
  });
}

function setupDefaultBackendMocks() {
  mocks.listen.mockImplementation(
    async (eventName: string, callback: Handler) => {
      let listeners = eventListeners.get(eventName);

      if (!listeners) {
        listeners = new Set();
        eventListeners.set(eventName, listeners);
      }

      listeners.add(callback);

      let active = true;

      return () => {
        if (!active) return;

        active = false;
        listeners?.delete(callback);

        if (listeners?.size === 0) {
          eventListeners.delete(eventName);
        }
      };
    },
  );

  mocks.getAppSettings.mockResolvedValue({
    welcomeAcknowledged: false,
    setupCompleted: false,
  });

  mocks.acknowledgeWelcome.mockResolvedValue({
    welcomeAcknowledged: true,
    setupCompleted: false,
  });

  mocks.completeSetup.mockResolvedValue({
    welcomeAcknowledged: true,
    setupCompleted: true,
  });

  mocks.showPalette.mockResolvedValue(undefined);
  mocks.quitApplication.mockResolvedValue(undefined);

  mocks.checkScreenAccess.mockResolvedValue(true);
  mocks.checkMicrophoneAccess.mockResolvedValue(true);

  mocks.getInteractionState.mockResolvedValue({
    state: "idle",
    operationId: null,
    prepared: null,
  });

  mocks.getCaptureState.mockResolvedValue({
    state: "ready",
    pending: null,
    prepared: null,
  });

  mocks.getPendingCapture.mockResolvedValue(null);

  mocks.startInteraction.mockResolvedValue({
    operationId: "cap_1",
  });

  mocks.acknowledgeInteractionReady.mockResolvedValue(null);
  mocks.cancelInteraction.mockResolvedValue(undefined);
  mocks.stopRecording.mockResolvedValue(null);

  mocks.getWhisperModelStatus.mockResolvedValue({
    state: "ready",
    message: "Whisper is ready.",
    downloadedBytes: null,
    totalBytes: null,
    progress: null,
  });

  mocks.initializeWhisperModel.mockResolvedValue({
    state: "ready",
    message: "Whisper is ready.",
    downloadedBytes: null,
    totalBytes: null,
    progress: null,
  });

  mocks.submitInteractionQuestion.mockResolvedValue({
    operationId: "cap_1",
    answer: "answer",
  });

  mocks.getOllamaStatus.mockResolvedValue({
    reachable: true,
    modelAvailable: true,
  });
}

async function waitForWelcome() {
  return screen.findByRole("button", { name: "Set Up Glance" });
}

async function waitForSetupScreen() {
  return screen.findByRole("heading", { name: "Glance Setup" });
}

async function waitForMainApp() {
  return screen.findByRole("heading", { name: "Interaction" });
}

describe("App first-launch welcome gate", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    eventListeners.clear();
    setupDefaultBackendMocks();
  });

  it("shows welcome on a fresh install without mounting the home screen", async () => {
    render(<App />);

    expect(await waitForWelcome()).toBeInTheDocument();

    expect(
      screen.getByRole("heading", {
        level: 1,
        name: "GLANCE",
      }),
    ).toBeInTheDocument();

    expect(mocks.getAppSettings).toHaveBeenCalledTimes(1);

    expect(
      screen.queryByRole("heading", {
        name: "Interaction (M2)",
      }),
    ).not.toBeInTheDocument();

    expect(mocks.acknowledgeWelcome).not.toHaveBeenCalled();
  });

  it("persists welcome acknowledgement across simulated restarts without localStorage or setupCompleted", async () => {
    const store = {
      welcomeAcknowledged: false,
      setupCompleted: false,
    };

    mocks.getAppSettings.mockImplementation(async () => ({ ...store }));

    mocks.acknowledgeWelcome.mockImplementation(async () => {
      store.welcomeAcknowledged = true;
      return { ...store };
    });

    const localStorageSet = vi.spyOn(Storage.prototype, "setItem");

    try {
      const firstLaunch = render(<App />);

      fireEvent.click(await waitForWelcome());

      await waitForSetupScreen();

      expect(mocks.acknowledgeWelcome).toHaveBeenCalledTimes(1);
      expect(mocks.acknowledgeWelcome).toHaveBeenCalledWith();

      expect(store.welcomeAcknowledged).toBe(true);
      expect(store.setupCompleted).toBe(false);

      firstLaunch.unmount();
      eventListeners.clear();

      render(<App />);

      await waitForSetupScreen();

      expect(
        screen.getByRole("button", { name: "Verify Access" }),
      ).toBeInTheDocument();

      expect(mocks.acknowledgeWelcome).toHaveBeenCalledTimes(1);
      expect(store.setupCompleted).toBe(false);
      expect(localStorageSet).not.toHaveBeenCalled();
    } finally {
      localStorageSet.mockRestore();
    }
  });

  it("bypasses welcome on subsequent launches when setup is incomplete", async () => {
    mocks.getAppSettings.mockResolvedValue({
      welcomeAcknowledged: true,
      setupCompleted: false,
    });

    mocks.getWhisperModelStatus.mockResolvedValue({
      state: "error",
      message: "Glance couldn't initialize speech recognition.",
      downloadedBytes: null,
      totalBytes: null,
      progress: null,
    });

    render(<App />);

    await waitForSetupScreen();

    expect(
      screen.getByRole("button", { name: "Verify Access" }),
    ).toBeInTheDocument();

    await emitEvent("whisper_model_status", {
      state: "error",
      message: "Glance couldn't initialize speech recognition.",
      downloadedBytes: null,
      totalBytes: null,
      progress: null,
    });

    expect(
      screen.getAllByText(
        "Glance couldn't initialize speech recognition.",
      ).length,
    ).toBeGreaterThan(0);

    expect(
      screen.queryByRole("button", { name: "Set Up Glance" }),
    ).not.toBeInTheDocument();
  });

  it("keeps welcome visible when Whisper errors while on welcome", async () => {
    render(<App />);

    await waitForWelcome();

    await emitEvent("whisper_model_status", {
      state: "error",
      message: "Speech recognition failed.",
      downloadedBytes: null,
      totalBytes: null,
      progress: null,
    });

    expect(
      screen.getByRole("button", { name: "Set Up Glance" }),
    ).toBeInTheDocument();

    expect(mocks.acknowledgeWelcome).not.toHaveBeenCalled();
  });

  it("changes only preview state on mic toggle and never acknowledges welcome implicitly", async () => {
    render(<App />);

    await waitForWelcome();

    fireEvent.click(
      screen.getByRole("button", { name: "Toggle microphone" }),
    );

    expect(screen.getByText("Tap mic to resume")).toBeInTheDocument();
    expect(screen.getByText("Screen-Aware")).toBeInTheDocument();
    expect(screen.getByText("100% Local on Device")).toBeInTheDocument();

    expect(mocks.acknowledgeWelcome).not.toHaveBeenCalled();
    expect(mocks.getAppSettings).toHaveBeenCalledTimes(1);
  });

  it("never starts real recording from welcome mic toggle or preview presentation", async () => {
    const getUserMedia = vi.fn();

    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { getUserMedia },
    });

    render(<App />);

    await waitForWelcome();

    fireEvent.click(
      screen.getByRole("button", { name: "Toggle microphone" }),
    );

    fireEvent.click(
      screen.getByRole("button", { name: "Toggle microphone" }),
    );

    fireEvent.click(
      screen.getByRole("button", {
        name: "Preview Desktop Palette",
      }),
    );

    const dialog = screen.getByRole("dialog");

    fireEvent.click(
      within(dialog).getByRole("button", {
        name: "Toggle microphone",
      }),
    );

    fireEvent.keyDown(document, { key: "Escape" });

    fireEvent.click(
      screen.getByRole("button", { name: "Stop Glance" }),
    );

    await waitFor(() => {
      expect(mocks.quitApplication).toHaveBeenCalledTimes(1);
    });

    expect(mocks.startInteraction).not.toHaveBeenCalled();
    expect(mocks.stopRecording).not.toHaveBeenCalled();
    expect(mocks.captureMonitor).not.toHaveBeenCalled();
    expect(mocks.recaptureMonitor).not.toHaveBeenCalled();
    expect(getUserMedia).not.toHaveBeenCalled();
    expect(mocks.acknowledgeWelcome).not.toHaveBeenCalled();

    expect(
      screen.getByRole("button", { name: "Set Up Glance" }),
    ).toBeInTheDocument();
  });

  it("keeps welcome visible with a retryable error when acknowledgement persistence fails", async () => {
    mocks.acknowledgeWelcome
      .mockRejectedValueOnce(
        new GlanceIpcError({
          code: "internal",
          message: "Glance could not save its local settings.",
        }),
      )
      .mockResolvedValueOnce({
        welcomeAcknowledged: true,
        setupCompleted: false,
      });

    render(<App />);

    const button = await waitForWelcome();

    fireEvent.click(button);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Glance could not save its local settings.",
    );

    expect(
      screen.queryByRole("heading", {
        name: "Interaction (M2)",
      }),
    ).not.toBeInTheDocument();

    fireEvent.click(
      screen.getByRole("button", { name: "Set Up Glance" }),
    );

    await waitForSetupScreen();

    expect(mocks.acknowledgeWelcome).toHaveBeenCalledTimes(2);
  });

  it("guards against duplicate acknowledgement submissions and late state updates after unmount", async () => {
    let resolveAck!: (
      value: {
        welcomeAcknowledged: boolean;
        setupCompleted: boolean;
      },
    ) => void;

    mocks.acknowledgeWelcome.mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveAck = resolve;
        }),
    );

    const first = render(<App />);

    const button = await waitForWelcome();

    fireEvent.click(button);
    fireEvent.click(button);

    expect(mocks.acknowledgeWelcome).toHaveBeenCalledTimes(1);

    first.unmount();

    await act(async () => {
      resolveAck({
        welcomeAcknowledged: true,
        setupCompleted: false,
      });
    });

    expect(
      screen.queryByRole("heading", {
        name: "Interaction (M2)",
      }),
    ).not.toBeInTheDocument();
  });

  it("falls back to MainExperience on settings read failure without persisting settings", async () => {
    mocks.getAppSettings.mockRejectedValueOnce(
      new GlanceIpcError({
        code: "internal",
        message: "Glance could not read its local settings.",
      }),
    );

    render(<App />);

    await waitForMainApp();

    expect(mocks.acknowledgeWelcome).not.toHaveBeenCalled();
    expect(mocks.completeSetup).not.toHaveBeenCalled();
    expect(mocks.getAppSettings).toHaveBeenCalledTimes(1);
  });

  it("handles interaction_started on welcome without invisible recording or implicit acknowledgement", async () => {
    render(<App />);

    await waitForWelcome();

    await waitFor(() => {
      expect(activeListenerCount("interaction_started")).toBe(1);
    });

    mocks.getInteractionState.mockResolvedValue({
      state: "recording",
      operationId: "cap_7",
      prepared: null,
    });

    await emitEvent("interaction_started", {
      operationId: "cap_7",
    });

    await waitForMainApp();

    await screen.findByLabelText("Interaction orb");

    await waitFor(() => {
      expect(activeListenerCount("interaction_started")).toBe(1);
      expect(activeListenerCount("whisper_model_status")).toBe(1);
    });

    expect(mocks.acknowledgeWelcome).not.toHaveBeenCalled();
    expect(mocks.startInteraction).not.toHaveBeenCalled();
  });

  it("keeps existing interaction behavior working after completing setup", async () => {
    render(<App />);

    fireEvent.click(await waitForWelcome());

    await waitForSetupScreen();

    const finishButton = screen.getByRole("button", {
      name: "Finish & Open Desktop Palette",
    });

    await waitFor(() => {
      expect(finishButton).toBeEnabled();
    });

    fireEvent.click(finishButton);

    await waitForMainApp();

    await waitFor(() => {
      expect(activeListenerCount("interaction_started")).toBe(1);
    });

    fireEvent.click(
      screen.getByRole("button", {
        name: "Start interaction (dev)",
      }),
    );

    expect(
      await screen.findByLabelText("Interaction orb"),
    ).toBeInTheDocument();

    expect(mocks.startInteraction).toHaveBeenCalledTimes(1);

    expect(
      await screen.findByLabelText("Interaction orb"),
    ).toBeInTheDocument();

    expect(mocks.acknowledgeWelcome).toHaveBeenCalledTimes(1);
    expect(mocks.completeSetup).toHaveBeenCalledTimes(1);
    expect(mocks.showPalette).toHaveBeenCalledTimes(1);
  });
});

describe("App SetupScreen", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    eventListeners.clear();
    setupDefaultBackendMocks();

    mocks.getAppSettings.mockResolvedValue({
      welcomeAcknowledged: true,
      setupCompleted: false,
    });
  });

  it("renders MainExperience when welcome and setup are already completed", async () => {
    mocks.getAppSettings.mockResolvedValue({
      welcomeAcknowledged: true,
      setupCompleted: true,
    });

    render(<App />);

    expect(await waitForMainApp()).toBeInTheDocument();
    expect(mocks.completeSetup).not.toHaveBeenCalled();
  });

  it("renders SetupScreen with initial permission badges", async () => {
    render(<App />);

    await waitForSetupScreen();

    await waitFor(() => {
      expect(screen.getAllByText("Ready").length).toBeGreaterThan(0);
    });
    expect(screen.getByText("Local model verified")).toBeInTheDocument();
  });

  it("shows Ready when screen capture backend reports ready", async () => {
    mocks.checkScreenAccess.mockResolvedValue(true);

    render(<App />);

    await waitForSetupScreen();

    await waitFor(() => {
      expect(screen.getAllByText("Ready").length).toBeGreaterThan(0);
    });
  });

  it("shows Checking while screen capture access is being verified", async () => {
    mocks.checkScreenAccess.mockImplementation(
      () => new Promise<boolean>(() => {}),
    );

    render(<App />);

    await waitForSetupScreen();

    expect(await screen.findByText("Checking...")).toBeInTheDocument();
  });

  it("shows Ready when microphone backend reports ready", async () => {
    mocks.checkMicrophoneAccess.mockResolvedValue(true);

    render(<App />);

    await waitForSetupScreen();

    await waitFor(() => {
      expect(screen.getAllByText("Ready").length).toBeGreaterThan(0);
    });
  });

  it("shows Checking while microphone access is being verified", async () => {
    mocks.checkMicrophoneAccess.mockImplementation(
      () => new Promise<boolean>(() => {}),
    );

    render(<App />);

    await waitForSetupScreen();

    expect(await screen.findByText("Checking...")).toBeInTheDocument();
  });

  it("shows Checking while Whisper initializes", async () => {
    mocks.initializeWhisperModel.mockResolvedValue({
      state: "checking",
      message: "Initializing...",
    });

    render(<App />);

    await waitForSetupScreen();

    expect(await screen.findByText("Checking...")).toBeInTheDocument();
  });

  it("shows Downloading while Whisper downloads", async () => {
    mocks.initializeWhisperModel.mockResolvedValue({
      state: "downloading",
      message: "Downloading model...",
    });

    render(<App />);

    await waitForSetupScreen();

    expect(await screen.findByText("Downloading...")).toBeInTheDocument();
  });

  it("shows Loading while Whisper loads", async () => {
    mocks.initializeWhisperModel.mockResolvedValue({
      state: "loading",
      message: "Loading model...",
    });

    render(<App />);

    await waitForSetupScreen();

    expect(await screen.findByText("Loading...")).toBeInTheDocument();
  });

  it("shows Local model verified when Whisper is ready", async () => {
    mocks.initializeWhisperModel.mockResolvedValue({
      state: "ready",
      message: "Whisper is ready.",
    });

    render(<App />);

    await waitForSetupScreen();

    expect(
      await screen.findByText("Local model verified"),
    ).toBeInTheDocument();
  });

  it("shows an error state when Whisper initialization fails", async () => {
    mocks.initializeWhisperModel.mockResolvedValue({
      state: "error",
      message: "Error initializing Whisper",
    });

    render(<App />);

    await waitForSetupScreen();

    expect(await screen.findByText("Error")).toBeInTheDocument();
  });

  it("renders the operating system selector", async () => {
    render(<App />);

    await waitForSetupScreen();

    expect(screen.getByText("macOS")).toBeInTheDocument();
    expect(screen.getByText("Windows")).toBeInTheDocument();
    expect(screen.getByText("Linux")).toBeInTheDocument();
  });

  it("renders the desktop shortcut", async () => {
    render(<App />);

    await waitForSetupScreen();

    expect(screen.getByText("⌘ + Shift + S")).toBeInTheDocument();
  });

  it("back navigation returns to welcome without completing setup", async () => {
    render(<App />);

    await waitForSetupScreen();

    fireEvent.click(
      screen.getByRole("button", { name: "Back" }),
    );

    await waitForWelcome();

    expect(mocks.completeSetup).not.toHaveBeenCalled();
  });

  it("blocks finishing setup when required backend states are unavailable", async () => {
    mocks.checkScreenAccess.mockResolvedValue(false);
    mocks.checkMicrophoneAccess.mockResolvedValue(false);

    mocks.getWhisperModelStatus.mockResolvedValue({
      state: "error",
      message: "No access",
      downloadedBytes: null,
      totalBytes: null,
      progress: null,
    });

    mocks.initializeWhisperModel.mockResolvedValue({
      state: "error",
      message: "No access",
    });

    render(<App />);

    await waitForSetupScreen();

    const finishButton = screen.getByRole("button", {
      name: "Finish & Open Desktop Palette",
    });

    await waitFor(() => {
      expect(finishButton).toBeDisabled();
    });

    expect(mocks.completeSetup).not.toHaveBeenCalled();
  });

  it("persists setup completion and navigates to MainExperience", async () => {
    const store = {
      welcomeAcknowledged: true,
      setupCompleted: false,
    };

    mocks.getAppSettings.mockImplementation(async () => ({ ...store }));

    mocks.completeSetup.mockImplementation(async () => {
      store.setupCompleted = true;
      return { ...store };
    });

    const firstLaunch = render(<App />);

    await waitForSetupScreen();

    const finishButton = screen.getByRole("button", {
      name: "Finish & Open Desktop Palette",
    });

    await waitFor(() => {
      expect(finishButton).toBeEnabled();
    });

    fireEvent.click(finishButton);

    await waitForMainApp();

    expect(mocks.completeSetup).toHaveBeenCalledTimes(1);
    expect(store.setupCompleted).toBe(true);

    firstLaunch.unmount();
    eventListeners.clear();

    render(<App />);

    await waitForMainApp();

    expect(mocks.getAppSettings).toHaveBeenCalledTimes(2);
  });

  it("does not navigate to MainExperience when setup persistence fails", async () => {
    mocks.completeSetup.mockRejectedValueOnce(
      new GlanceIpcError({
        code: "internal",
        message: "Glance could not save its local settings.",
      }),
    );

    render(<App />);

    await waitForSetupScreen();

    const finishButton = screen.getByRole("button", {
      name: "Finish & Open Desktop Palette",
    });

    await waitFor(() => {
      expect(finishButton).toBeEnabled();
    });

    fireEvent.click(finishButton);

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Glance could not save its local settings.",
    );

    expect(
      screen.queryByRole("heading", {
        name: "Interaction (M2)",
      }),
    ).not.toBeInTheDocument();
  });

  it("routes correctly on subsequent launches after setup completion", async () => {
    mocks.getAppSettings.mockResolvedValue({
      welcomeAcknowledged: true,
      setupCompleted: true,
    });

    render(<App />);

    expect(await waitForMainApp()).toBeInTheDocument();
    expect(mocks.acknowledgeWelcome).not.toHaveBeenCalled();
    expect(mocks.completeSetup).not.toHaveBeenCalled();
  });
});
