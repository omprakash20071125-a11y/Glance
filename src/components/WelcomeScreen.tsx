import { useCallback, useEffect, useRef, useState } from "react";
import type { MouseEvent as ReactMouseEvent } from "react";
import { GlanceIpcError } from "../services/ipc";

export interface WelcomeScreenProps {
  onSetUpGlance: () => Promise<void>;
  onQuitApplication: () => Promise<void>;
}

const ICONS = {
  desktopWindows: "\uE30C",
  lock: "\uE88D",
  autoAwesome: "\uE65F",
  mic: "\uE029",
  micOff: "\uE02B",
  arrowForward: "\uE5C8",
  pip: "\uF64D",
  stopCircle: "\uEF71",
} as const;

const WAVE_BARS: ReadonlyArray<{
  height: number;
  color: string;
  delayMs: number;
}> = [
  { height: 16, color: "#00668A", delayMs: 0 },
  { height: 28, color: "#38BDF8", delayMs: 120 },
  { height: 36, color: "#00668A", delayMs: 240 },
  { height: 24, color: "#38BDF8", delayMs: 360 },
  { height: 32, color: "#00668A", delayMs: 480 },
  { height: 16, color: "#3B6379", delayMs: 600 },
];

const WAVE_DOTS: readonly string[] = [
  "rgba(0, 102, 138, 0.6)",
  "rgba(0, 102, 138, 0.4)",
  "rgba(0, 102, 138, 0.25)",
];

function actionErrorMessage(caught: unknown, fallback: string): string {
  if (caught instanceof GlanceIpcError) {
    return caught.message;
  }
  return fallback;
}

function VoicePalette({
  listening,
  onToggleListening,
}: {
  listening: boolean;
  onToggleListening: () => void;
}) {
  return (
    <section
      className="welcome-palette"
      aria-label="Glance Voice Palette Preview"
    >
      <div className="welcome-palette-bottom-glow" aria-hidden="true" />
      <div className="welcome-palette-content">
        <div className="welcome-palette-top-row">
          <div className="welcome-palette-identity">
            <span className="welcome-palette-orb" aria-hidden="true">
              <span
                className="welcome-icon welcome-icon-filled welcome-palette-orb-icon"
                aria-hidden="true"
              >
                {ICONS.autoAwesome}
              </span>
            </span>
            <div className="welcome-palette-text">
              <p className="welcome-palette-title">Hey Glance</p>
              <p className="welcome-palette-status" aria-live="polite">
                {listening ? "Listening locally..." : "Tap mic to resume"}
              </p>
            </div>
          </div>

          <div
            className="welcome-waveform"
            aria-hidden="true"
            data-state={listening ? "listening" : "muted"}
          >
            {WAVE_BARS.map((bar, index) => (
              <span
                key={`wave-bar-${index}`}
                className="welcome-wave-bar"
                style={{
                  height: `${bar.height}px`,
                  backgroundColor: bar.color,
                  animationDelay: `${bar.delayMs}ms`,
                }}
              />
            ))}
            {WAVE_DOTS.map((color, index) => (
              <span
                key={`wave-dot-${index}`}
                className="welcome-wave-dot"
                style={{ backgroundColor: color }}
              />
            ))}
          </div>

          <button
            type="button"
            className="welcome-btn welcome-mic-button"
            aria-label="Toggle microphone"
            aria-pressed={listening}
            onClick={onToggleListening}
          >
            <span
              className="welcome-icon welcome-mic-icon"
              data-icon={listening ? "mic" : "mic_off"}
              aria-hidden="true"
            >
              {listening ? ICONS.mic : ICONS.micOff}
            </span>
          </button>
        </div>

        <div className="welcome-response-strip">
          <span className="welcome-response-text">
            Summon on any OS desktop. The palette expands when the answer arrives.
          </span>
          <kbd className="welcome-kbd">⌘ / Ctrl + Shift + S</kbd>
        </div>
      </div>
    </section>
  );
}

export function WelcomeScreen({
  onSetUpGlance,
  onQuitApplication,
}: WelcomeScreenProps) {
  const [listening, setListening] = useState<boolean>(true);
  const [previewOpen, setPreviewOpen] = useState<boolean>(false);
  const [actionError, setActionError] = useState<string | null>(null);
  const [busy, setBusy] = useState<"setup" | "quit" | null>(null);

  const mountedRef = useRef<boolean>(true);
  const busyRef = useRef<boolean>(false);
  const previewButtonRef = useRef<HTMLButtonElement | null>(null);
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const closePreviewButtonRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    if (!previewOpen) return;

    const restoreFocusTarget = previewButtonRef.current;
    closePreviewButtonRef.current?.focus();

    function handleDialogKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        event.preventDefault();
        setPreviewOpen(false);
        return;
      }

      if (event.key !== "Tab") return;

      const dialog = dialogRef.current;
      if (!dialog) return;

      const focusable = Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'button:not(:disabled), [href], [tabindex]:not([tabindex="-1"])',
        ),
      );
      if (focusable.length === 0) {
        event.preventDefault();
        return;
      }

      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      const active = document.activeElement;

      if (event.shiftKey) {
        if (active === first || !dialog.contains(active)) {
          event.preventDefault();
          last.focus();
        }
      } else if (active === last || !dialog.contains(active)) {
        event.preventDefault();
        first.focus();
      }
    }

    document.addEventListener("keydown", handleDialogKeyDown);
    return () => {
      document.removeEventListener("keydown", handleDialogKeyDown);
      restoreFocusTarget?.focus();
    };
  }, [previewOpen]);

  const toggleListening = useCallback(() => {
    setListening((previous) => !previous);
  }, []);

  const handleSetUpGlance = useCallback(async () => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy("setup");
    setActionError(null);

    try {
      await onSetUpGlance();
    } catch (caught) {
      if (mountedRef.current) {
        setActionError(
          actionErrorMessage(
            caught,
            "Glance could not save your settings. Please try again.",
          ),
        );
      }
    } finally {
      busyRef.current = false;
      if (mountedRef.current) {
        setBusy(null);
      }
    }
  }, [onSetUpGlance]);

  const handleQuitGlance = useCallback(async () => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy("quit");
    setActionError(null);

    try {
      await onQuitApplication();
    } catch (caught) {
      if (mountedRef.current) {
        setActionError(
          actionErrorMessage(
            caught,
            "Glance could not quit cleanly. Please try again.",
          ),
        );
      }
    } finally {
      busyRef.current = false;
      if (mountedRef.current) {
        setBusy(null);
      }
    }
  }, [onQuitApplication]);

  const handleOverlayClick = useCallback(
    (event: ReactMouseEvent<HTMLDivElement>) => {
      if (event.target === event.currentTarget) {
        setPreviewOpen(false);
      }
    },
    [],
  );

  return (
    <div className="welcome-screen">
      <div className="welcome-glow-layer" aria-hidden="true">
        <span className="welcome-glow-blob welcome-glow-blob-1" />
        <span className="welcome-glow-blob welcome-glow-blob-2" />
        <span className="welcome-glow-blob welcome-glow-blob-3" />
      </div>

      <div
        className="welcome-content"
        inert={previewOpen}
        aria-hidden={previewOpen ? true : undefined}
      >
        <main className="welcome-main">
          <div className="welcome-container">
            <div className="welcome-wordmark-group">
              <h1 className="welcome-wordmark">GLANCE</h1>
              <p className="welcome-tagline">
                Private On-Device Screen Assistant
              </p>
            </div>

            <div className="welcome-grid">
              <article className="welcome-feature-card welcome-card-left">
                <div className="welcome-feature-header">
                  <div className="welcome-feature-heading">
                    <h2 className="welcome-feature-title">Sees Your Screen</h2>
                    <p className="welcome-feature-subtitle">Screen-Aware</p>
                  </div>
                  <span
                    className="welcome-icon welcome-feature-icon"
                    aria-hidden="true"
                  >
                    {ICONS.desktopWindows}
                  </span>
                </div>
                <p className="welcome-feature-body">
                  Reads your active desktop window to answer spoken questions
                  about what you are looking at—not a generic chatbot.
                </p>
              </article>

              <div className="welcome-center-column">
                <VoicePalette
                  listening={listening}
                  onToggleListening={toggleListening}
                />

                <div className="welcome-actions">
                  <button
                    type="button"
                    className="welcome-btn welcome-primary-button"
                    onClick={() => void handleSetUpGlance()}
                    aria-busy={busy === "setup"}
                  >
                    Set Up Glance
                    <span
                      className="welcome-icon welcome-primary-icon"
                      aria-hidden="true"
                    >
                      {ICONS.arrowForward}
                    </span>
                  </button>

                  <button
                    ref={previewButtonRef}
                    type="button"
                    className="welcome-btn welcome-preview-pill"
                    onClick={() => setPreviewOpen(true)}
                  >
                    <span
                      className="welcome-icon welcome-preview-icon"
                      aria-hidden="true"
                    >
                      {ICONS.pip}
                    </span>
                    Preview Desktop Palette
                  </button>
                </div>

                {actionError && (
                  <p className="welcome-action-error" role="alert">
                    {actionError}
                  </p>
                )}
              </div>

              <article className="welcome-feature-card welcome-card-right">
                <div className="welcome-feature-header">
                  <div className="welcome-feature-heading">
                    <h2 className="welcome-feature-title">Complete Privacy</h2>
                    <p className="welcome-feature-subtitle">
                      100% Local on Device
                    </p>
                  </div>
                  <span
                    className="welcome-icon welcome-feature-icon"
                    aria-hidden="true"
                  >
                    {ICONS.lock}
                  </span>
                </div>
                <p className="welcome-feature-body">
                  Runs locally on macOS, Windows, and Linux. Zero cloud uploads,
                  zero accounts, complete privacy.
                </p>
              </article>
            </div>
          </div>
        </main>

        <footer className="welcome-footer">
          <div className="welcome-footer-pill">
            <span className="welcome-footer-text">
              macOS · Windows · Linux · 100% Local
            </span>
            <span className="welcome-footer-divider" aria-hidden="true" />
            <button
              type="button"
              className="welcome-btn welcome-stop-button"
              onClick={() => void handleQuitGlance()}
              aria-busy={busy === "quit"}
            >
              <span
                className="welcome-icon welcome-stop-icon"
                aria-hidden="true"
              >
                {ICONS.stopCircle}
              </span>
              Stop Glance
            </button>
          </div>
        </footer>
      </div>

      {previewOpen && (
        <div className="welcome-preview-overlay" onClick={handleOverlayClick}>
          <div
            ref={dialogRef}
            className="welcome-preview-dialog"
            role="dialog"
            aria-modal="true"
            aria-labelledby="welcome-preview-title"
            aria-describedby="welcome-preview-desc"
          >
            <div className="welcome-preview-dialog-header">
              <h2
                id="welcome-preview-title"
                className="welcome-preview-dialog-title"
              >
                Desktop Palette Preview
              </h2>
              <button
                ref={closePreviewButtonRef}
                type="button"
                className="welcome-btn welcome-dialog-close-button"
                onClick={() => setPreviewOpen(false)}
              >
                Close preview
              </button>
            </div>
            <p id="welcome-preview-desc" className="welcome-preview-dialog-desc">
              Preview rendered inside this Glance window — not an independent
              desktop window, and never recording audio or capturing your screen.
            </p>
            <VoicePalette
              listening={listening}
              onToggleListening={toggleListening}
            />
          </div>
        </div>
      )}
    </div>
  );
}
