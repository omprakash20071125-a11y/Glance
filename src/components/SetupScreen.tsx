import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import { getOllamaStatus, initializeWhisperModel } from "../services/interaction";
import { GlanceIpcError } from "../services/ipc";
import { checkMicrophoneAccess, checkScreenAccess } from "../services/settings";
import type {
  OllamaStatusPayload,
  WhisperModelDownloadProgressPayload,
  WhisperModelStatusPayload,
} from "../types/ipc";

export interface SetupScreenProps {
  onBack: () => Promise<void>;
  onFinish: () => Promise<void>;
}

type PermissionState = "unchecked" | "checking" | "ready" | "no_access";
type OllamaSetupState =
  | "unchecked"
  | "checking"
  | "ready"
  | "unreachable"
  | "model_missing";

const ICONS = {
  desktopWindows: "\uE30C",
  mic: "\uE029",
  memory: "\uE221",
  keyboard: "\uE228",
} as const;

const CHECKING_STATUS: WhisperModelStatusPayload = {
  state: "checking",
  message: "Checking speech recognition...",
  downloadedBytes: null,
  totalBytes: null,
  progress: null,
};

function normalizeStatus(status: Partial<WhisperModelStatusPayload> | null): WhisperModelStatusPayload {
  return {
    state: status?.state ?? "error",
    message: status?.message ?? "Glance couldn't initialize speech recognition.",
    downloadedBytes: status?.downloadedBytes ?? null,
    totalBytes: status?.totalBytes ?? null,
    progress: status?.progress ?? null,
  };
}

function permissionBadge(state: PermissionState): string {
  switch (state) {
    case "ready":
      return "Ready";
    case "checking":
      return "Checking...";
    case "no_access":
      return "No access";
    default:
      return "Not checked";
  }
}

function permissionColor(state: PermissionState): string {
  if (state === "ready") return "setup-badge-green";
  if (state === "no_access") return "setup-badge-red";
  if (state === "checking") return "setup-badge-blue";
  return "setup-badge-neutral";
}

function engineBadge(status: WhisperModelStatusPayload): string {
  switch (status.state) {
    case "ready":
      return "Local model verified";
    case "checking":
      return "Checking...";
    case "downloading":
      return "Downloading...";
    case "loading":
      return "Loading...";
    case "error":
      return "Error";
    default:
      return "Not initialized";
  }
}

function ollamaBadge(state: OllamaSetupState): string {
  switch (state) {
    case "ready":
      return "Ready";
    case "checking":
      return "Checking...";
    case "unreachable":
      return "Ollama unavailable";
    case "model_missing":
      return "Model missing";
    default:
      return "Not checked";
  }
}

function ollamaColor(state: OllamaSetupState): string {
  if (state === "ready") return "setup-badge-green";
  if (state === "unreachable" || state === "model_missing") return "setup-badge-red";
  if (state === "checking") return "setup-badge-blue";
  return "setup-badge-neutral";
}

function ollamaInstruction(state: OllamaSetupState): string | null {
  switch (state) {
    case "unreachable":
      return "Install Ollama from https://ollama.com, start the Ollama server, then check again.";
    case "model_missing":
      return "Run ollama pull llava:latest in your terminal, then check again.";
    case "ready":
      return "Ollama is running and llava:latest is available.";
    default:
      return null;
  }
}

function Card({
  title,
  description,
  icon,
  badgeText,
  badgeColor,
  actionLabel,
  actionOnClick,
}: {
  title: string;
  description: string;
  icon: string;
  badgeText: string;
  badgeColor: string;
  actionLabel: string;
  actionOnClick: () => void;
}) {
  return (
    <article className="setup-card">
      <div className="setup-card-header">
        <div className="setup-card-left">
          <span className="setup-card-icon-wrap" aria-hidden="true">
            <span className="setup-card-icon">{icon}</span>
          </span>
          <div className="setup-card-title-block">
            <h2 className="setup-card-title">{title}</h2>
            <p className="setup-card-description">{description}</p>
          </div>
        </div>
        <span className={`setup-badge ${badgeColor}`} aria-live="polite">
          <span className="setup-badge-dot" aria-hidden="true" />
          {badgeText}
        </span>
      </div>
      <div className="setup-card-action-row">
        <button type="button" className="setup-card-action" onClick={actionOnClick}>
          {actionLabel}
        </button>
      </div>
    </article>
  );
}

export function SetupScreen({ onBack, onFinish }: SetupScreenProps) {
  const [os, setOS] = useState<"macOS" | "Windows" | "Linux">("macOS");
  const [screenReady, setScreenReady] = useState<PermissionState>("checking");
  const [micReady, setMicReady] = useState<PermissionState>("checking");
  const [engineStatus, setEngineStatus] =
    useState<WhisperModelStatusPayload>(CHECKING_STATUS);
  const [downloadProgress, setDownloadProgress] = useState<number | null>(null);
  const [ollamaStatus, setOllamaStatus] = useState<OllamaSetupState>("checking");
  const [ollamaMessage, setOllamaMessage] = useState<string | null>(null);
  const mountedRef = useRef(true);
  const ollamaCheckSeqRef = useRef(0);

  const runScreenAccessCheck = useCallback(async (): Promise<void> => {
    try {
      const granted = await checkScreenAccess();
      if (!mountedRef.current) return;
      setScreenReady(granted ? "ready" : "no_access");
    } catch {
      if (mountedRef.current) setScreenReady("no_access");
    }
  }, []);

  const verifyScreenAccess = useCallback((): void => {
    setScreenReady("checking");
    void runScreenAccessCheck();
  }, [runScreenAccessCheck]);

  const runMicCheck = useCallback(async (): Promise<void> => {
    try {
      const granted = await checkMicrophoneAccess();
      if (!mountedRef.current) return;
      setMicReady(granted ? "ready" : "no_access");
    } catch {
      if (mountedRef.current) setMicReady("no_access");
    }
  }, []);

  const testMic = useCallback((): void => {
    setMicReady("checking");
    void runMicCheck();
  }, [runMicCheck]);

  const runInitializeEngine = useCallback(async (): Promise<void> => {
    try {
      const status = await initializeWhisperModel();
      if (!mountedRef.current) return;
      setEngineStatus(normalizeStatus(status));
    } catch (caught) {
      if (!mountedRef.current) return;
      setEngineStatus(
        normalizeStatus({
          state: "error",
          message:
            caught instanceof GlanceIpcError
              ? caught.message
              : "Glance couldn't initialize speech recognition.",
        }),
      );
    }
  }, []);

  const initializeEngine = useCallback((): void => {
    setEngineStatus(CHECKING_STATUS);
    setDownloadProgress(null);
    void runInitializeEngine();
  }, [runInitializeEngine]);

  const runOllamaCheck = useCallback(async (): Promise<void> => {
    const seq = ++ollamaCheckSeqRef.current;

    try {
      const status: OllamaStatusPayload = await getOllamaStatus();
      if (!mountedRef.current || seq !== ollamaCheckSeqRef.current) return;

      if (status.reachable && status.modelAvailable) {
        setOllamaStatus("ready");
        setOllamaMessage(null);
      } else if (status.reachable) {
        setOllamaStatus("model_missing");
        setOllamaMessage(null);
      } else {
        setOllamaStatus("unreachable");
        setOllamaMessage(null);
      }
    } catch (caught) {
      if (!mountedRef.current || seq !== ollamaCheckSeqRef.current) return;

      const code = caught instanceof GlanceIpcError ? caught.code : null;
      if (code === "no_eligible_vision_model") {
        setOllamaStatus("model_missing");
        setOllamaMessage(null);
        return;
      }

      // get_ollama_status reports unreachable server as an error (ollama_unavailable).
      setOllamaStatus("unreachable");
      setOllamaMessage(
        caught instanceof GlanceIpcError ? caught.message : "Local Ollama server is unavailable.",
      );
    }
  }, []);

  const checkOllama = useCallback((): void => {
    setOllamaStatus("checking");
    setOllamaMessage(null);
    void runOllamaCheck();
  }, [runOllamaCheck]);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    const unlistenCallbacks: Array<() => void> = [];

    async function setupListeners() {
      const unlistenStatus = await listen<WhisperModelStatusPayload>(
        "whisper_model_status",
        (event) => {
          if (disposed || !mountedRef.current) return;
          setEngineStatus(normalizeStatus(event.payload));
          if (event.payload.progress !== null && event.payload.progress !== undefined) {
            setDownloadProgress(event.payload.progress);
          }
        },
      );

      if (disposed) {
        unlistenStatus();
        return;
      }
      unlistenCallbacks.push(unlistenStatus);

      const unlistenProgress = await listen<WhisperModelDownloadProgressPayload>(
        "whisper_model_download_progress",
        (event) => {
          if (disposed || !mountedRef.current) return;
          setDownloadProgress(event.payload.progress);
        },
      );

      if (disposed) {
        unlistenProgress();
        return;
      }
      unlistenCallbacks.push(unlistenProgress);
    }

    void setupListeners();

    void checkScreenAccess().then(
      (granted) => {
        if (disposed || !mountedRef.current) return;
        setScreenReady(granted ? "ready" : "no_access");
      },
      () => {
        if (disposed || !mountedRef.current) return;
        setScreenReady("no_access");
      },
    );

    void checkMicrophoneAccess().then(
      (granted) => {
        if (disposed || !mountedRef.current) return;
        setMicReady(granted ? "ready" : "no_access");
      },
      () => {
        if (disposed || !mountedRef.current) return;
        setMicReady("no_access");
      },
    );

    void initializeWhisperModel().then(
      (status) => {
        if (disposed || !mountedRef.current) return;
        setEngineStatus(normalizeStatus(status));
      },
      (caught: unknown) => {
        if (disposed || !mountedRef.current) return;
        setEngineStatus(
          normalizeStatus({
            state: "error",
            message:
              caught instanceof GlanceIpcError
                ? caught.message
                : "Glance couldn't initialize speech recognition.",
          }),
        );
      },
    );

    const ollamaSeq = ++ollamaCheckSeqRef.current;
    void getOllamaStatus().then(
      (status: OllamaStatusPayload) => {
        if (disposed || !mountedRef.current || ollamaSeq !== ollamaCheckSeqRef.current) return;

        if (status.reachable && status.modelAvailable) {
          setOllamaStatus("ready");
          setOllamaMessage(null);
        } else if (status.reachable) {
          setOllamaStatus("model_missing");
          setOllamaMessage(null);
        } else {
          setOllamaStatus("unreachable");
          setOllamaMessage(null);
        }
      },
      (caught: unknown) => {
        if (disposed || !mountedRef.current || ollamaSeq !== ollamaCheckSeqRef.current) return;

        const code = caught instanceof GlanceIpcError ? caught.code : null;
        if (code === "no_eligible_vision_model") {
          setOllamaStatus("model_missing");
          setOllamaMessage(null);
          return;
        }

        // get_ollama_status reports unreachable server as an error (ollama_unavailable).
        setOllamaStatus("unreachable");
        setOllamaMessage(
          caught instanceof GlanceIpcError ? caught.message : "Local Ollama server is unavailable.",
        );
      },
    );

    return () => {
      disposed = true;
      unlistenCallbacks.forEach((unlisten) => unlisten());
    };
  }, []);

  const canFinish =
    screenReady === "ready" &&
    micReady === "ready" &&
    engineStatus.state === "ready" &&
    ollamaStatus === "ready";

  const shortcut =
    os === "macOS" ? "⌘ + Shift + S" : "Ctrl + Shift + S";
  const engineBadgeColor =
    engineStatus.state === "ready"
      ? "setup-badge-green"
      : engineStatus.state === "error"
        ? "setup-badge-red"
        : engineStatus.state === "checking" || engineStatus.state === "downloading" || engineStatus.state === "loading"
          ? "setup-badge-blue"
          : "setup-badge-neutral";

  return (
    <div className="setup-screen">
      <header className="setup-header">
        <div className="setup-header-dots" aria-hidden="true">
          <span className="setup-header-dot" />
          <span className="setup-header-dot" />
          <span className="setup-header-dot" />
        </div>
        <h1 className="setup-title">Glance Setup</h1>
        <span className="setup-local-label">100% Local</span>
        <hr className="setup-divider" />
      </header>

      <main className="setup-main">
        <h2 className="setup-heading">Configure Local Screen &amp; Voice</h2>
        <p className="setup-subheading">
          Set up the local permissions and models Glance needs. Everything stays on your device.
        </p>

        <div className="setup-os-switch" aria-label="Operating system">
          {(["macOS", "Windows", "Linux"] as const).map((option) => (
            <button
              key={option}
              type="button"
              className="setup-os-button"
              aria-pressed={os === option}
              onClick={() => setOS(option)}
            >
              {option}
            </button>
          ))}
        </div>

        <div className="setup-cards">
          <Card
            title="Screen Capture"
            description="Allow Glance to capture the active window when you ask a question."
            icon={ICONS.desktopWindows}
            badgeText={permissionBadge(screenReady)}
            badgeColor={permissionColor(screenReady)}
            actionLabel="Verify Access"
            actionOnClick={() => void verifyScreenAccess()}
          />

          <Card
            title="Microphone"
            description="Allow local voice input so Glance can transcribe your question."
            icon={ICONS.mic}
            badgeText={permissionBadge(micReady)}
            badgeColor={permissionColor(micReady)}
            actionLabel="Test Mic"
            actionOnClick={() => void testMic()}
          />

          <Card
            title="Local On-Device Engine"
            description="Whisper runs locally for speech recognition. No audio leaves your Mac."
            icon={ICONS.memory}
            badgeText={engineBadge(engineStatus)}
            badgeColor={engineBadgeColor}
            actionLabel={engineStatus.state === "ready" ? "Ready" : "Initialize"}
            actionOnClick={() => void initializeEngine()}
          />

          <Card
            title="Ollama (Local AI)"
            description="Local vision model used to answer questions about your screen."
            icon={ICONS.memory}
            badgeText={ollamaBadge(ollamaStatus)}
            badgeColor={ollamaColor(ollamaStatus)}
            actionLabel={ollamaStatus === "checking" ? "Checking..." : "Check Ollama"}
            actionOnClick={() => void checkOllama()}
          />
        </div>

        <article className="setup-card setup-shortcut-card" style={{ marginTop: 16 }}>
          <div className="setup-card-header">
            <div className="setup-card-left">
              <span className="setup-card-icon-wrap" aria-hidden="true">
                <span className="setup-card-icon">{ICONS.keyboard}</span>
              </span>
              <div className="setup-card-title-block">
                <h2 className="setup-card-title">Desktop Shortcut</h2>
                <p className="setup-card-description">Summon Glance over any app when you need it.</p>
              </div>
            </div>
            <span className="setup-badge setup-badge-green" aria-live="polite">
              <span className="setup-badge-dot" aria-hidden="true" />
              Ready
            </span>
          </div>
          <div className="setup-shortcut-row">
            <kbd className="setup-kbd">{shortcut}</kbd>
            <span className="setup-shortcut-note">Works over any app</span>
          </div>
        </article>

        {engineStatus.state === "error" && engineStatus.message && (
          <p className="setup-engine-error" role="status">
            {engineStatus.message}
          </p>
        )}

        {engineStatus.state === "downloading" && downloadProgress !== null && (
          <p className="setup-download-progress" role="status">
            Downloading model... {Math.round(downloadProgress)}%
          </p>
        )}

        {ollamaInstruction(ollamaStatus) && (
          <p className="setup-engine-error" role="status">
            {ollamaMessage ? `${ollamaMessage} ` : ""}
            {ollamaInstruction(ollamaStatus)}
          </p>
        )}

        {!canFinish && (
          <p className="setup-engine-error" role="status">
            Finish is available when Screen Capture, Microphone, Whisper, and Ollama (llava:latest) are ready.
          </p>
        )}
      </main>

      <footer className="setup-footer">
        <p className="setup-footer-note">You can change permissions later in your system settings.</p>
        <div className="setup-footer-actions">
          <button type="button" className="setup-btn setup-btn-secondary" onClick={() => void onBack()}>
            Back
          </button>
          <button
            type="button"
            className="setup-btn setup-btn-primary"
            disabled={!canFinish}
            onClick={() => void onFinish()}
          >
            Finish &amp; Open Desktop Palette
          </button>
        </div>
      </footer>
    </div>
  );
}
