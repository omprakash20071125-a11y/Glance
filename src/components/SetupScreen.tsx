import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import { initializeWhisperModel } from "../services/interaction";
import { GlanceIpcError } from "../services/ipc";
import { checkMicrophoneAccess, checkScreenAccess } from "../services/settings";
import type {
  WhisperModelDownloadProgressPayload,
  WhisperModelStatusPayload,
} from "../types/ipc";

export interface SetupScreenProps {
  onBack: () => Promise<void>;
  onFinish: () => Promise<void>;
}

type PermissionState = "unchecked" | "checking" | "ready" | "no_access";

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
  if (state === "ready") return "#00668A";
  if (state === "no_access") return "#BA1A1A";
  return "#3E484F";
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

function Card({
  title,
  icon,
  badgeText,
  badgeColor,
  actionLabel,
  actionOnClick,
  keycap = false,
}: {
  title: string;
  icon: string;
  badgeText: string;
  badgeColor: string;
  actionLabel: string;
  actionOnClick: () => void;
  keycap?: boolean;
}) {
  return (
    <article className="welcome-feature-card">
      <div className="welcome-feature-header">
        <div className="welcome-feature-heading">
          <h2 className="welcome-feature-title">{title}</h2>
          <span className="welcome-feature-icon" aria-hidden="true">
            {icon}
          </span>
        </div>
      </div>
      <div
        className={keycap ? "setup-shortcut-keycap" : "welcome-feature-badge"}
        aria-live="polite"
        style={{
          backgroundColor: keycap ? "#FFFFFF" : badgeColor,
          color: keycap ? "#1B1D21" : "#FFFFFF",
        }}
      >
        {badgeText}
      </div>
      <button
        type="button"
        className="welcome-feature-action"
        onClick={actionOnClick}
      >
        {actionLabel}
      </button>
    </article>
  );
}

export function SetupScreen({ onBack, onFinish }: SetupScreenProps) {
  const [os, setOS] = useState<"macOS" | "Windows" | "Linux">("macOS");
  const [screenReady, setScreenReady] = useState<PermissionState>("unchecked");
  const [micReady, setMicReady] = useState<PermissionState>("unchecked");
  const [engineStatus, setEngineStatus] =
    useState<WhisperModelStatusPayload>(CHECKING_STATUS);
  const [downloadProgress, setDownloadProgress] = useState<number | null>(null);
  const mountedRef = useRef(true);

  const verifyScreenAccess = useCallback(async (): Promise<void> => {
    setScreenReady("checking");

    try {
      const granted = await checkScreenAccess();
      if (!mountedRef.current) return;
      setScreenReady(granted ? "ready" : "no_access");
    } catch {
      if (mountedRef.current) setScreenReady("no_access");
    }
  }, []);

  const testMic = useCallback(async (): Promise<void> => {
    setMicReady("checking");

    try {
      const granted = await checkMicrophoneAccess();
      if (!mountedRef.current) return;
      setMicReady(granted ? "ready" : "no_access");
    } catch {
      if (mountedRef.current) setMicReady("no_access");
    }
  }, []);

  const initializeEngine = useCallback(async (): Promise<void> => {
    setEngineStatus(CHECKING_STATUS);
    setDownloadProgress(null);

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
    void verifyScreenAccess();
    void testMic();
    void initializeEngine();

    return () => {
      disposed = true;
      unlistenCallbacks.forEach((unlisten) => unlisten());
    };
  }, [initializeEngine, testMic, verifyScreenAccess]);

  const canFinish =
    screenReady === "ready" &&
    micReady === "ready" &&
    engineStatus.state === "ready";

  const shortcut =
    os === "macOS" ? "⌘ + Shift + S" : "Ctrl + Shift + S";

  return (
    <div className="setup-screen">
      <header className="setup-header">
        <div className="setup-header-dots">
          <span className="setup-header-dot" />
          <span className="setup-header-dot" />
          <span className="setup-header-dot" />
        </div>
        <h1 className="setup-title">Glance Setup</h1>
        <span className="setup-local-label">100% Local</span>
        <hr className="setup-divider" />
      </header>

      <main className="setup-main">
        <h2 className="setup-heading">
          Configure Local Screen &amp; Voice
        </h2>

        <div className="setup-os-switch">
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
            icon={ICONS.desktopWindows}
            badgeText={permissionBadge(screenReady)}
            badgeColor={permissionColor(screenReady)}
            actionLabel="Verify Access"
            actionOnClick={() => void verifyScreenAccess()}
          />

          <Card
            title="Microphone"
            icon={ICONS.mic}
            badgeText={permissionBadge(micReady)}
            badgeColor={permissionColor(micReady)}
            actionLabel="Test Mic"
            actionOnClick={() => void testMic()}
          />

          <Card
            title="Local On-Device Engine"
            icon={ICONS.memory}
            badgeText={engineBadge(engineStatus)}
            badgeColor={
              engineStatus.state === "ready"
                ? "#00668A"
                : engineStatus.state === "error"
                  ? "#BA1A1A"
                  : "#3E484F"
            }
            actionLabel={
              engineStatus.state === "ready" ? "Ready" : "Initialize"
            }
            actionOnClick={() => void initializeEngine()}
          />

          <Card
            title="Desktop Shortcut"
            icon={ICONS.keyboard}
            badgeText={shortcut}
            badgeColor="#00668A"
            actionLabel="Works over any app"
            actionOnClick={() => {}}
            keycap
          />
        </div>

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
      </main>

      <footer className="setup-footer">
        <div className="setup-footer-divider" />
        <div style={{ display: "flex", gap: "8px" }}>
          <button
            type="button"
            className="setup-btn-outline"
            onClick={() => void onBack()}
          >
            Back
          </button>
          <button
            type="button"
            className="setup-btn-primary"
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
