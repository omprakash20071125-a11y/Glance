/*
 * NATIVE SETUP (required for Liquid Glass; React cannot do this part)
 *
 * 1) src-tauri/tauri.conf.json (merge into your settings)
 *    "app": {
 *      "macOSPrivateApi": true,
 *      "windows": [{ "label": "palette", "transparent": true,
 *                    "decorations": false, "shadow": false }]
 *    }
 *
 * 2) src-tauri/Cargo.toml, under [dependencies]
 *    window-vibrancy = "0.8"
 *
 * 3) Rust, with `use tauri::Manager;` at the top, inside .setup(|app| { ... })
 *    #[cfg(target_os = "macos")]
 *    {
 *        use window_vibrancy::*;
 *        let window = app.get_webview_window("palette").expect("no palette window");
 *        let glass = LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular).radius(32.0);
 *        if apply_liquid_glass(&window, glass).is_err() {
 *            apply_vibrancy(&window, NSVisualEffectMaterial::HudWindow,
 *                Some(NSVisualEffectState::Active), Some(32.0))?;
 *        }
 *    }
 */
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import {
  getInteractionState,
  getRecordingState,
  startInteraction,
  stopRecording,
  submitInteractionQuestion,
} from "../services/interaction";
import { hidePalette, resizePalette } from "../services/palette";
import { GlanceIpcError } from "../services/ipc";
import type {
  InteractionAnswerDeltaPayload,
  InteractionFailedPayload,
  InteractionScreenshotReadyPayload,
  InteractionStartedPayload,
  PreparedImageMetadata,
  RecordingSnapshot,
  TranscriptionCompletedPayload,
  TranscriptionFailedPayload,
  TranscriptionStartedPayload,
} from "../types/ipc";

const STYLES = `
html:has(.gl-card), body:has(.gl-card), #root:has(.gl-card) {
  margin: 0; padding: 0; overflow: hidden; background: transparent !important;
}
.gl-card {
  box-sizing: border-box; width: 100%; height: auto; overflow: hidden;
  border-radius: 32px; /* must match the native radius */
  background: rgba(252,254,255,0.96);
  box-shadow: inset 0 0 0 1px rgba(255,255,255,0.9);
  color: #172a3a; user-select: none;
  font: 14px/1.5 -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
  -webkit-font-smoothing: antialiased;
}
.gl-card * { box-sizing: border-box; }
.gl-card h1, .gl-card p { margin: 0; }
.gl-card button { border: 0; font: inherit; cursor: pointer; transition: transform 0.1s, filter 0.15s; }
.gl-card button:active:not(:disabled) { transform: scale(0.96); }
.gl-card button:hover:not(:disabled) { filter: brightness(1.05); }
.gl-card button:disabled { opacity: 0.45; cursor: default; }
.gl-card button:focus-visible { outline: 2px solid #2a6489; outline-offset: 2px; }

.gl-header { display: flex; align-items: center; gap: 14px; padding: 22px 22px 14px; }
.gl-heading { flex: 1; min-width: 0; }
.gl-heading h1 { font-size: 19px; font-weight: 700; letter-spacing: -0.01em; line-height: 1.3; }
.gl-heading p { color: #2a6489; font-size: 13px; font-weight: 500; }
.gl-orb {
  width: 46px; height: 46px; flex-shrink: 0; display: grid; place-items: center;
  border-radius: 50%; color: #fff; font-size: 20px;
  background: linear-gradient(160deg, #8fd0ff, #2a6489);
  box-shadow: 0 0 22px rgba(90,180,245,0.45), inset 0 1px 1px rgba(255,255,255,0.8);
}
.gl-pill, .gl-round { background: #fff; box-shadow: 0 4px 16px rgba(30,90,130,0.09); }
.gl-pill { display: flex; align-items: center; gap: 4px; height: 44px; padding: 0 18px; border-radius: 999px; }
.gl-pill span { width: 4px; border-radius: 4px; background: #62b4ef; }
.gl-pill span:nth-child(odd) { background: #9ed2fb; }
.gl-pill span:nth-child(3n) { background: #2a6489; }
.gl-pill.is-live span { animation: wave 1s ease-in-out infinite; }
.gl-round { width: 44px; height: 44px; flex-shrink: 0; display: grid; place-items: center; border-radius: 50%; color: #2a6489; }

.gl-transcript {
  margin: 0 20px 18px; padding: 12px 18px 14px; border-radius: 22px;
  background: rgba(241,247,252,0.8); box-shadow: inset 0 0 0 1px #fff, 0 3px 14px rgba(30,90,130,0.05);
}
.gl-row { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
.gl-live { display: flex; align-items: center; gap: 7px; color: #2a6489; font: 13px ui-monospace, Menlo, monospace; }
.gl-live::before { content: ""; width: 9px; height: 9px; border-radius: 50%; background: #55b2f2; }
.gl-kbd { font: 12px ui-monospace, Menlo, monospace; color: #52616d; }
/* !important beats the app's global textarea styles */
.gl-card { color-scheme: light; height: max-content !important; min-height: 0 !important; align-self: flex-start; flex: none; }
.gl-card textarea.gl-input {
  display: block; width: 100% !important; min-height: 0 !important; max-height: 140px;
  margin: 8px 0 0 !important; padding: 0 !important; resize: none !important; overflow-y: auto;
  appearance: none; -webkit-appearance: none;
  border: 0 !important; border-radius: 0 !important; outline: 0 !important; box-shadow: none !important;
  background: transparent !important; color: #172a3a !important; -webkit-text-fill-color: #172a3a;
  font: inherit !important; font-size: 17px !important; line-height: 1.5 !important;
  caret-color: #2a6489; user-select: text;
}
.gl-card textarea.gl-input::placeholder { color: #748490; -webkit-text-fill-color: #748490; }
.gl-card textarea.gl-input::selection { background: rgba(85,178,242,0.3); }
.gl-transcript { transition: background 0.2s, box-shadow 0.2s; }
.gl-transcript.is-editable { cursor: text; }
.gl-transcript.is-editable:focus-within { background: #fff; box-shadow: 0 0 0 1px rgba(85,178,242,0.55), 0 6px 20px rgba(30,90,130,0.10); }
.gl-hint { color: #6b7b87; font-size: 12px; }

.gl-panel { padding: 20px 22px; background: linear-gradient(180deg, rgba(255,255,255,0), rgba(208,236,252,0.85)); border-top: 1px solid rgba(42,100,137,0.08); }
.gl-source { display: flex; align-items: center; gap: 8px; font-size: 13px; font-weight: 500; color: #46545f; }
.gl-from { color: #2a6489; font-size: 13px; font-weight: 600; }
.gl-answer {
  max-height: 340px; overflow-y: auto; margin-top: 14px !important;
  font-size: 17px; line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text;
}
.gl-card p.gl-answer { color: #172a3a !important; opacity: 1 !important; overscroll-behavior: contain; }
.gl-answer::-webkit-scrollbar { width: 5px; }
.gl-answer::-webkit-scrollbar-thumb { background: rgba(42,100,137,0.28); border-radius: 5px; }
.gl-answer strong { color: #2a6489; font-weight: 700; }
.gl-actions { margin-top: 20px; }
.gl-btn {
  display: inline-flex; align-items: center; gap: 8px; padding: 9px 22px; border-radius: 999px;
  background: #fff; color: #172a3a; font-weight: 600 !important; box-shadow: 0 3px 12px rgba(30,90,130,0.08);
}
.gl-btn.is-primary { background: #2a6489; color: #fff; }
/* Fixed colors for every state, so global button styles can't change them */
.gl-card button.gl-btn { border: 0 !important; background: #fff !important; color: #1f4f6f !important; }
.gl-card button.gl-btn:hover { background: #e6f4fd !important; color: #17405c !important; filter: none; }
.gl-card button.gl-btn:active { background: #d5ecfb !important; }
.gl-card button.gl-btn.is-primary { background: #2a6489 !important; color: #fff !important; }
.gl-card button.gl-btn.is-primary:hover { background: #327299 !important; color: #fff !important; }
.gl-card button.gl-btn.is-primary:active { background: #235676 !important; }
.gl-card button.gl-btn:disabled:hover { background: #2a6489 !important; }
.gl-error { color: #a33b43; font-size: 13px; padding: 0 22px 16px; }
.gl-thinking { margin-top: 12px; color: #2a6489; font-size: 13px; font-weight: 500; }
.gl-thinking i {
  display: block; height: 3px; margin-top: 8px; border-radius: 3px;
  background: linear-gradient(90deg, transparent, #55b2f2, transparent) no-repeat;
  background-size: 45% 100%; animation: sweep 1.3s linear infinite;
}
@keyframes sweep { from { background-position: -80% 0; } to { background-position: 180% 0; } }
@keyframes wave { 50% { transform: scaleY(0.35); } }
@media (prefers-reduced-motion: reduce) { .gl-card * { animation: none !important; } }
`;

const BARS = [14, 24, 36, 22, 40, 32, 36, 24, 34, 18];

const MIC = (
  <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
    <rect x="9" y="3" width="6" height="11" rx="3" />
    <path d="M5 11a7 7 0 0 0 14 0M12 18v3" />
  </svg>
);

// Renders **bold** parts of the answer as highlighted text.
function highlight(text: string) {
  return text
    .split(/\*\*(.+?)\*\*/g)
    .map((part, i) => (i % 2 ? <strong key={i}>{part}</strong> : part));
}

type PaletteState =
  | "listening"
  | "processing"
  | "review"
  | "answering"
  | "answered"
  | "not_found"
  | "no_permission";

const PALETTE_MIN_HEIGHT = 180;
const PALETTE_MAX_HEIGHT = 720;
const ANSWER_MAX_HEIGHT = 340;

const TITLES: Record<PaletteState, string> = {
  listening: "Listening",
  processing: "Thinking",
  review: "Ready to ask",
  answering: "Answering",
  answered: "Glance",
  not_found: "Something went wrong",
  no_permission: "Access needed",
};

function readableError(error: unknown): string {
  if (error instanceof GlanceIpcError || error instanceof Error) {
    return error.message;
  }
  return "Glance could not complete this request. Please try again.";
}

function failureState(code: string): PaletteState {
  const permissionCodes = [
    "capture_permission_denied",
    "audio_permission_denied",
    "capture_unavailable",
    "audio_device_unavailable",
  ];
  return permissionCodes.includes(code) ? "no_permission" : "not_found";
}

export function PaletteWindow() {
  const [state, setState] = useState<PaletteState>("listening");
  const [transcript, setTranscript] = useState("");
  const [answer, setAnswer] = useState("");
  const [errorMessage, setErrorMessage] = useState("");
  const [copied, setCopied] = useState(false);

  const mountedRef = useRef(false);
  const contentRef = useRef<HTMLElement>(null);
  const windowHeightRef = useRef(0);
  const operationIdRef = useRef<string | null>(null);
  const preparedRef = useRef<PreparedImageMetadata | null>(null);
  const submitInFlightRef = useRef(false);
  const copiedTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const clearCopied = useCallback(() => {
    if (copiedTimerRef.current) clearTimeout(copiedTimerRef.current);
    copiedTimerRef.current = null;
    setCopied(false);
  }, []);

  const clearContent = useCallback(() => {
    preparedRef.current = null;
    submitInFlightRef.current = false;
    setTranscript("");
    setAnswer("");
    setErrorMessage("");
    clearCopied();
    setState("listening");
  }, [clearCopied]);

  const resetForOperation = useCallback(
    (operationId: string) => {
      operationIdRef.current = operationId;
      clearContent();
    },
    [clearContent],
  );

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      if (copiedTimerRef.current) clearTimeout(copiedTimerRef.current);
    };
  }, []);

  // Keep the native window as tall as the card.
  const syncHeight = useCallback((force = false) => {
    const card = contentRef.current;
    if (!card) return;

    // Everything except the answer has a fixed height. The answer takes
    // what is left of the real window and scrolls, so buttons never clip.
    const box = card.querySelector<HTMLElement>(".gl-answer");
    const chrome = card.offsetHeight - (box?.offsetHeight ?? 0);
    const wanted = chrome + (box ? Math.min(box.scrollHeight, ANSWER_MAX_HEIGHT) : 0);

    if (box) {
      const room = Math.max(60, Math.min(ANSWER_MAX_HEIGHT, window.innerHeight - chrome));
      box.style.maxHeight = `${room}px`;
    }

    const height = Math.min(
      PALETTE_MAX_HEIGHT,
      Math.max(PALETTE_MIN_HEIGHT, Math.ceil(wanted)),
    );
    if (!force && Math.abs(height - windowHeightRef.current) < 2) return;

    windowHeightRef.current = height;
    void Promise.resolve(resizePalette(height)).catch((error) => {
      windowHeightRef.current = 0;
      console.error("[Glance Palette] Failed to resize:", error);
    });
  }, []);

  useLayoutEffect(() => {
    const element = contentRef.current;
    if (!element) return;

    let retries = 0;
    const observer = new ResizeObserver(() => {
      retries = 0;
      syncHeight();
    });
    observer.observe(element);

    // If something else resizes the native window, restore our height.
    const onWindowResize = () => {
      syncHeight(); // refit the answer to the new window height
      if (Math.abs(window.innerHeight - windowHeightRef.current) > 2 && retries < 3) {
        retries += 1;
        syncHeight(true);
      }
    };
    window.addEventListener("resize", onWindowResize);

    return () => {
      observer.disconnect();
      window.removeEventListener("resize", onWindowResize);
    };
  }, [syncHeight]);

  // Streamed text can outgrow the box without changing the card's size.
  useLayoutEffect(() => {
    syncHeight();
  }, [answer, syncHeight]);

  // The backend may reset the window size when a new question starts,
  // so send the height again shortly after every state change.
  useEffect(() => {
    const timer = setTimeout(() => syncHeight(true), 150);
    return () => clearTimeout(timer);
  }, [state, syncHeight]);

  const inputRef = useRef<HTMLTextAreaElement>(null);

  // Grow the question box to fit all of its text.
  useLayoutEffect(() => {
    const input = inputRef.current;
    if (!input) return;
    input.style.setProperty("height", "0px", "important");
    input.style.setProperty("height", `${input.scrollHeight}px`, "important");
  }, [transcript, state]);

  // When the question is ready, put the cursor at its end.
  useEffect(() => {
    const input = inputRef.current;
    if (state !== "review" || !input) return;
    input.focus();
    input.setSelectionRange(input.value.length, input.value.length);
  }, [state]);

  const submitQuestion = useCallback(async (question: string) => {
    const operationId = operationIdRef.current;
    const trimmed = question.trim();

    if (!operationId || !trimmed || submitInFlightRef.current) return;

    if (preparedRef.current?.operationId !== operationId) {
      setErrorMessage("The screenshot is not ready yet. Please try again.");
      return;
    }

    submitInFlightRef.current = true;
    setState("answering");
    setErrorMessage("");
    setAnswer("");

    const isStale = () =>
      !mountedRef.current || operationIdRef.current !== operationId;

    try {
      const response = await submitInteractionQuestion(operationId, trimmed);
      if (isStale()) return;

      if (response.operationId !== operationId) {
        setErrorMessage("The answer does not belong to this interaction.");
        setState("not_found");
        return;
      }

      // The final response is complete; streamed text may be partial.
      setAnswer((current) => response.answer || current);
      setState("answered");
    } catch (error) {
      if (isStale()) return;
      setErrorMessage(readableError(error));
      setState("not_found");
    } finally {
      if (!isStale()) submitInFlightRef.current = false;
    }
  }, []);

  useEffect(() => {
    let disposed = false;
    const unlisteners: Array<() => void> = [];

    // Registers a listener that ignores events from older operations.
    const on = <T extends { operationId: string }>(
      event: string,
      handler: (payload: T) => void,
    ) =>
      listen<T>(event, ({ payload }) => {
        if (!disposed && operationIdRef.current === payload.operationId) {
          handler(payload);
        }
      }).then((unlisten) => {
        if (disposed) unlisten();
        else unlisteners.push(unlisten);
      });

    const fail = (payload: { code: string; message: string }) => {
      setErrorMessage(payload.message);
      setState(failureState(payload.code));
    };

    const initialize = async () => {
      try {
        await Promise.all([
          listen<InteractionStartedPayload>("interaction_started", ({ payload }) => {
            if (!disposed) resetForOperation(payload.operationId);
          }).then((unlisten) => {
            if (disposed) unlisten();
            else unlisteners.push(unlisten);
          }),
          on<InteractionScreenshotReadyPayload>(
            "interaction_screenshot_ready",
            (payload) => {
              preparedRef.current = payload.prepared;
            },
          ),
          on<TranscriptionStartedPayload>("transcription_started", () => {
            setErrorMessage("");
            setState("processing");
          }),
          on<TranscriptionCompletedPayload>("transcription_completed", (payload) => {
            setTranscript(payload.transcript);
            if (!submitInFlightRef.current) {
              setState((s) => (s === "answered" ? s : "review"));
            }
          }),
          on<InteractionAnswerDeltaPayload>("interaction_answer_delta", (payload) => {
            if (!payload.delta) return;
            setAnswer((current) => current + payload.delta);
            // If the backend answers on its own, nothing else marks completion.
            setState(submitInFlightRef.current ? "answering" : "answered");
          }),
          on<TranscriptionFailedPayload>("transcription_failed", fail),
          on<InteractionFailedPayload>("interaction_failed", fail),
        ]);

        if (disposed) return;

        const [interaction, recording] = await Promise.all([
          getInteractionState().catch(() => null),
          getRecordingState().catch(() => null as RecordingSnapshot | null),
        ]);

        // A live event that arrived meanwhile is newer than the snapshot.
        if (disposed || operationIdRef.current) return;

        if (interaction?.operationId) {
          resetForOperation(interaction.operationId);
          preparedRef.current = interaction.prepared;
          if (interaction.state === "processing") setState("processing");
          if (interaction.state === "ready") setState("review");
        }

        if (recording?.state === "recording" && recording.operationId) {
          if (operationIdRef.current !== recording.operationId) {
            resetForOperation(recording.operationId);
          }
          setState("listening");
        }
      } catch (error) {
        if (disposed) return;
        console.error("[Glance Palette] Initialization failed:", error);
        setErrorMessage(readableError(error));
        setState("not_found");
      }
    };

    void initialize();

    return () => {
      disposed = true;
      unlisteners.forEach((unlisten) => unlisten());
    };
  }, [resetForOperation]);

  const handleDismiss = useCallback(() => {
    void Promise.resolve(hidePalette()).catch((error) => {
      console.error("[Glance Palette] Failed to hide:", error);
    });
  }, []);

  const handleStopRecording = () => {
    const operationId = operationIdRef.current;
    if (!operationId) return;

    void Promise.resolve(stopRecording(operationId)).catch((error) => {
      if (mountedRef.current) setErrorMessage(readableError(error));
    });
  };

  const handleAskAgain = () => {
    operationIdRef.current = null; // ignore late events from the old question
    clearContent();

    void Promise.resolve(startInteraction()).catch((error) => {
      if (!mountedRef.current) return;
      setErrorMessage(readableError(error));
      setState("not_found");
    });
  };

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(answer);
      if (!mountedRef.current) return;

      clearCopied();
      setCopied(true);
      copiedTimerRef.current = setTimeout(() => setCopied(false), 2000);
    } catch {
      if (mountedRef.current) setErrorMessage("Could not copy the answer.");
    }
  };

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing) return;

      // First Escape stops a live mic; otherwise it closes the palette.
      const operationId = operationIdRef.current;
      if (state === "listening" && operationId) {
        void Promise.resolve(stopRecording(operationId)).catch((error) => {
          setErrorMessage(readableError(error));
        });
      } else {
        handleDismiss();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [handleDismiss, state]);

  const isError = state === "not_found" || state === "no_permission";
  const hasAnswer = state === "answering" || state === "answered";
  const isBusy = state === "processing" || state === "answering";

  return (
    <main ref={contentRef} className="gl-card" aria-label="Glance palette">
      <style>{STYLES}</style>

      <header className="gl-header" data-tauri-drag-region>
        <div className="gl-orb" aria-hidden="true">✦</div>

        <div className="gl-heading" data-tauri-drag-region>
          <h1>{state === "listening" ? "Glance Listening" : TITLES[state]}</h1>
          <p>Screen-aware · 100% Local</p>
        </div>

        <div className={`gl-pill ${state === "listening" || isBusy ? "is-live" : ""}`} aria-hidden="true">
          {BARS.map((height, i) => (
            <span key={i} style={{ height: height * 0.8, animationDelay: `${i * -0.13}s` }} />
          ))}
        </div>

        <button
          type="button"
          className="gl-round"
          aria-label={state === "listening" ? "Stop listening" : "Ask a new question"}
          disabled={isBusy}
          onClick={state === "listening" ? handleStopRecording : handleAskAgain}
        >
          {MIC}
        </button>
      </header>

      {!isError && (
        <section
          className={`gl-transcript ${state === "review" ? "is-editable" : ""}`}
          onClick={() => inputRef.current?.focus()}
        >
          <div className="gl-row">
            <span className="gl-live">{state === "review" ? "Your question" : "Live Transcript"}</span>
            <kbd className="gl-kbd">⌘ / Ctrl + Shift + S</kbd>
          </div>
          <textarea
            ref={inputRef}
            className="gl-input"
            rows={1}
            spellCheck={state === "review"}
            value={transcript}
            readOnly={state !== "review"}
            placeholder={state === "listening" ? "Speak your question…" : "Transcribing…"}
            aria-label="Your question"
            onChange={(event) => setTranscript(event.target.value)}
            onKeyDown={(event) => {
              if (
                event.key === "Enter" &&
                !event.shiftKey &&
                !event.nativeEvent.isComposing &&
                state === "review"
              ) {
                event.preventDefault();
                void submitQuestion(transcript);
              }
            }}
          />
          {state === "review" && (
            <div className="gl-row" style={{ marginTop: 12 }}>
              <span className="gl-hint">Edit anything, then press Return</span>
              <button
                type="button"
                className="gl-btn is-primary"
                disabled={!transcript.trim()}
                onClick={() => void submitQuestion(transcript)}
              >
                Ask Glance
              </button>
            </div>
          )}
          {state === "processing" && (
            <div className="gl-thinking" role="status">
              <span>Working on it…</span>
              <i aria-hidden="true" />
            </div>
          )}
        </section>
      )}

      {hasAnswer && (
        <section className="gl-panel">
          <div className="gl-row">
            <span className="gl-source">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.4" aria-hidden="true">
                <rect x="4" y="10" width="16" height="11" rx="2" />
                <path d="M8 10V7a4 4 0 0 1 8 0v3" />
              </svg>
              Answered locally on device
            </span>
            <span className="gl-from">From active window</span>
          </div>

          {answer ? (
            <p className="gl-answer" aria-live="polite">{highlight(answer)}</p>
          ) : (
            <div className="gl-thinking" role="status">
              <span>Reading your screen…</span>
              <i aria-hidden="true" />
            </div>
          )}

          {state === "answered" && (
            <div className="gl-row gl-actions">
              <button type="button" className="gl-btn" onClick={() => void handleCopy()}>
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
                  <rect x="9" y="7" width="11" height="14" rx="2" />
                  <path d="M5 17V5a2 2 0 0 1 2-2h9" />
                </svg>
                {copied ? "Copied" : "Copy Answer"}
              </button>
              <button type="button" className="gl-btn is-primary" onClick={handleAskAgain}>
                {MIC}
                Ask Again
              </button>
            </div>
          )}
        </section>
      )}

      {isError && (
        <section className="gl-panel" role="alert">
          <p>{errorMessage || "Something went wrong."}</p>
          <div className="gl-row gl-actions">
            <button type="button" className="gl-btn" onClick={handleDismiss}>Dismiss</button>
            <button type="button" className="gl-btn is-primary" onClick={handleAskAgain}>Try Again</button>
          </div>
        </section>
      )}

      {errorMessage && !isError && <p className="gl-error" role="alert">{errorMessage}</p>}
    </main>
  );
}

export default PaletteWindow;