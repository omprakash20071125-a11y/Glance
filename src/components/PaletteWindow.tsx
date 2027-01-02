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
  QuickAskMode,
  RecordingFailedPayload,
  RecordingSnapshot,
  RecordingStoppedPayload,
  TranscriptionCompletedPayload,
  TranscriptionFailedPayload,
  TranscriptionStartedPayload,
} from "../types/ipc";

const STYLES = `
html, body, #root {
  margin: 0 !important; padding: 0 !important; overflow: hidden !important;
  background: transparent !important; background-color: transparent !important;
}
#root { border-radius: 32px; overflow: hidden !important; }
.gl-card {
  --gl-bg: rgba(24, 28, 36, 0.94);
  --gl-bg-elev: rgba(35, 42, 56, 0.72);
  --gl-border: rgba(255,255,255,0.10);
  --gl-border-strong: rgba(124,199,243,0.28);
  --gl-text: #f3f5f8;
  --gl-muted: #aeb7c6;
  --gl-subtle: #7f8a9a;
  --gl-accent: #7cc7f3;
  --gl-accent-strong: #4ea9dc;
  --gl-danger: #f08a8a;
  box-sizing: border-box; width: 100%; height: max-content !important; min-height: 0 !important;
  align-self: flex-start; flex: none; overflow: hidden;
  border-radius: 32px; /* must match the native radius */
  background: linear-gradient(180deg, rgba(34,40,52,0.96), var(--gl-bg));
  box-shadow: inset 0 0 0 1px rgba(255,255,255,0.09), inset 0 1px 0 rgba(255,255,255,0.10);
  color: var(--gl-text); color-scheme: dark; user-select: none;
  font: 14px/1.5 var(--font-sans, "Commissioner", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif);
  -webkit-font-smoothing: antialiased;
}
.gl-card * { box-sizing: border-box; }
.gl-card h1, .gl-card p { margin: 0; }
.gl-card button { border: 0; font: inherit; cursor: pointer; transition: background 140ms ease, border-color 140ms ease, transform 100ms ease, color 140ms ease, opacity 140ms ease; }
.gl-card button:active:not(:disabled) { transform: scale(0.97); }
.gl-card button:disabled { opacity: 0.45; cursor: default; }
.gl-card button:focus-visible { outline: 2px solid var(--gl-accent); outline-offset: 2px; }

.gl-header { display: flex; align-items: center; gap: 14px; padding: 18px 20px 14px; }
.gl-heading { flex: 1; min-width: 0; }
.gl-eyebrow { display: inline-flex; align-items: center; gap: 6px; margin-bottom: 4px; font: 600 10px/1 var(--font-mono, ui-monospace, Menlo, monospace); letter-spacing: 0.1em; text-transform: uppercase; color: var(--gl-subtle); }
.gl-heading h1 { font-family: var(--font-display, "Hubot Sans", var(--font-sans, sans-serif)); font-size: 20px; font-weight: 650; letter-spacing: -0.02em; line-height: 1.25; color: var(--gl-text); }
.gl-heading p { margin-top: 4px !important; color: var(--gl-muted); font-size: 13px; font-weight: 450; }
.gl-orb {
  width: 42px; height: 42px; flex-shrink: 0; display: grid; place-items: center;
  border-radius: 14px; color: #08131a; font-size: 18px;
  background: linear-gradient(180deg, #9fd8f8, #5eb2df);
  box-shadow: 0 8px 18px rgba(78,169,220,0.28), inset 0 1px 0 rgba(255,255,255,0.55);
}
.gl-pill, .gl-round { background: rgba(255,255,255,0.05); border: 1px solid var(--gl-border); color: var(--gl-text); }
.gl-pill { display: flex; align-items: center; gap: 3px; height: 40px; padding: 0 14px; border-radius: 12px; }
.gl-pill span { width: 3px; border-radius: 3px; background: rgba(124,199,243,0.35); min-height: 8px; }
.gl-pill span:nth-child(3n) { background: var(--gl-accent); }
.gl-pill span:nth-child(odd) { background: rgba(124,199,243,0.65); }
.gl-pill.is-live { border-color: var(--gl-border-strong); background: rgba(124,199,243,0.10); }
.gl-pill.is-live span { animation: wave 1s ease-in-out infinite; }
.gl-round { width: 40px; height: 40px; flex-shrink: 0; display: grid; place-items: center; border-radius: 12px; color: var(--gl-muted); }
.gl-round:hover:not(:disabled) { background: rgba(255,255,255,0.09); color: var(--gl-text); }

.gl-transcript {
  margin: 0 16px 16px; padding: 14px 16px; border-radius: 16px;
  background: rgba(14,17,22,0.42); border: 1px solid var(--gl-border);
  transition: background 160ms ease, border-color 160ms ease, box-shadow 160ms ease;
}
.gl-row { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
.gl-live { display: flex; align-items: center; gap: 8px; color: var(--gl-accent); font: 500 11px/1 var(--font-mono, ui-monospace, Menlo, monospace); letter-spacing: 0.04em; }
.gl-live::before { content: ""; width: 7px; height: 7px; border-radius: 50%; background: var(--gl-accent); box-shadow: 0 0 0 4px rgba(124,199,243,0.10); }
.gl-live.is-done { color: var(--gl-muted); }
.gl-live.is-done::before { background: #6bcb9a; box-shadow: none; }
.gl-live.is-error { color: var(--gl-danger); }
.gl-live.is-error::before { background: var(--gl-danger); box-shadow: none; }
.gl-kbd { font: 11px/1 var(--font-mono, ui-monospace, Menlo, monospace); color: var(--gl-subtle); }
.gl-modes { display: flex; gap: 6px; margin-top: 10px; flex-wrap: wrap; }
.gl-mode { min-height: 28px; padding: 5px 10px; border-radius: 999px; background: rgba(255,255,255,0.04); border: 1px solid var(--gl-border); color: var(--gl-muted); font-size: 11px; font-weight: 600; }
.gl-mode:hover:not(:disabled) { background: rgba(255,255,255,0.08); color: var(--gl-text); }
.gl-mode[aria-pressed="true"] { background: rgba(124,199,243,0.14); border-color: var(--gl-border-strong); color: var(--gl-accent); }
/* !important beats the app's global textarea styles */
.gl-card textarea.gl-input {
  display: block; width: 100% !important; min-height: 0 !important; max-height: 140px;
  margin: 10px 0 0 !important; padding: 0 !important; resize: none !important; overflow-y: auto;
  appearance: none; -webkit-appearance: none;
  border: 0 !important; border-radius: 0 !important; outline: 0 !important; box-shadow: none !important;
  background: transparent !important; color: var(--gl-text) !important; -webkit-text-fill-color: var(--gl-text);
  font: 450 16px/1.55 var(--font-sans, "Commissioner", sans-serif) !important;
  caret-color: var(--gl-accent); user-select: text;
}
.gl-card textarea.gl-input::placeholder { color: #7f8a9a; -webkit-text-fill-color: #7f8a9a; }
.gl-card textarea.gl-input::selection { background: rgba(124,199,243,0.24); }
.gl-transcript.is-editable { cursor: text; }
.gl-transcript.is-editable:focus-within { background: rgba(20,24,33,0.78); border-color: var(--gl-border-strong); box-shadow: 0 0 0 3px rgba(124,199,243,0.08); }
.gl-hint { color: var(--gl-subtle); font-size: 12px; margin-top: 8px !important; }
.gl-footer { display: flex; align-items: center; justify-content: flex-end; gap: 10px; margin-top: 14px; }

.gl-panel { padding: 16px 20px 20px; background: linear-gradient(180deg, rgba(255,255,255,0.01), rgba(124,199,243,0.05)); border-top: 1px solid var(--gl-border); }
.gl-source { display: flex; align-items: center; gap: 8px; font-size: 12px; font-weight: 500; color: var(--gl-muted); }
.gl-from { color: var(--gl-accent); font-size: 12px; font-weight: 600; font-family: var(--font-sans, sans-serif); }
.gl-answer {
  max-height: 340px; overflow-y: auto; margin-top: 12px !important;
  font-size: 15px; line-height: 1.7; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text;
}
.gl-card p.gl-answer { color: #e8edf3 !important; opacity: 1 !important; overscroll-behavior: contain; }
.gl-answer::-webkit-scrollbar { width: 5px; }
.gl-answer::-webkit-scrollbar-thumb { background: rgba(124,199,243,0.28); border-radius: 5px; }
.gl-answer strong { color: var(--gl-accent); font-weight: 650; }
.gl-stream-caret { display: inline-block; width: 6px; height: 1em; margin-left: 2px; vertical-align: text-bottom; border-radius: 2px; background: var(--gl-accent); opacity: 0.8; animation: blink 1s steps(1) infinite; }
.gl-actions { margin-top: 18px; display: flex; gap: 10px; align-items: center; }
.gl-btn {
  display: inline-flex; align-items: center; justify-content: center; gap: 8px; min-height: 38px; padding: 9px 18px; border-radius: 10px;
  background: rgba(255,255,255,0.05) !important; color: var(--gl-text) !important; font-size: 13px; font-weight: 600 !important;
  border: 1px solid var(--gl-border) !important; box-shadow: none;
}
.gl-btn:hover:not(:disabled) { background: rgba(255,255,255,0.09) !important; color: var(--gl-text) !important; filter: none; }
.gl-btn:active:not(:disabled) { background: rgba(255,255,255,0.12) !important; }
.gl-btn.is-primary { background: var(--gl-accent-strong) !important; color: #08131a !important; border-color: transparent !important; }
.gl-btn.is-primary:hover:not(:disabled) { background: var(--gl-accent) !important; color: #08131a !important; }
.gl-btn.is-primary:active:not(:disabled) { background: #3f9fd3 !important; }
.gl-card button.gl-btn:disabled, .gl-card button.gl-btn.is-primary:disabled { background: rgba(255,255,255,0.05) !important; color: var(--gl-muted) !important; border-color: var(--gl-border) !important; }
.gl-error-wrap { margin: 0 16px 16px; padding: 12px 14px; border-radius: 12px; background: rgba(240,138,138,0.08); border: 1px solid rgba(240,138,138,0.2); }
.gl-error { color: #f2a9a9; font-size: 13px; line-height: 1.55; padding: 0; user-select: text; }
.gl-error-title { display: block; margin-bottom: 4px; color: #f6bcbc; font-size: 12px; font-weight: 650; }
.gl-thinking { margin-top: 12px; color: var(--gl-muted); font-size: 12px; font-weight: 500; }
.gl-thinking i {
  display: block; height: 3px; margin-top: 10px; border-radius: 3px;
  background: linear-gradient(90deg, transparent, rgba(124,199,243,0.15), var(--gl-accent), rgba(124,199,243,0.15), transparent) no-repeat;
  background-size: 45% 100%; animation: sweep 1.4s linear infinite;
}
@keyframes sweep { from { background-position: -80% 0; } to { background-position: 180% 0; } }
@keyframes wave { 50% { transform: scaleY(0.32); opacity: 0.45; } }
@keyframes blink { 50% { opacity: 0; } }
@media (prefers-reduced-motion: reduce) { .gl-card *, .gl-card *::before { animation: none !important; transition: none !important; } }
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

const QUICK_ASK_MODES: Array<{ value: QuickAskMode; label: string }> = [
  { value: "solve", label: "Solve" },
  { value: "explain", label: "Explain" },
  { value: "summarize", label: "Summarize" },
  { value: "review", label: "Review" },
];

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
  const [mode, setMode] = useState<QuickAskMode>("solve");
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
    setMode("solve");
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
      const response = await submitInteractionQuestion(operationId, trimmed, mode);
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
      setAnswer("");
      setState("review");
    } finally {
      if (!isStale()) submitInFlightRef.current = false;
    }
  }, [mode]);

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
          on<RecordingStoppedPayload>("recording_stopped", () => {
            setErrorMessage("");
            setState((current) => (current === "listening" ? "processing" : current));
          }),
          on<RecordingFailedPayload>("recording_failed", fail),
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
  const statusText =
    state === "listening"
      ? "Speak naturally. Your question stays on this device."
      : state === "processing"
        ? "Transcribing your question locally."
        : state === "review"
          ? "Edit your question, then ask Glance."
          : state === "answering"
            ? "Generating a local answer from your screen."
            : state === "answered"
              ? "Screen-aware · 100% Local"
              : "Something needs attention before you continue.";

  return (
    <main ref={contentRef} className="gl-card" aria-label="Glance palette">
      <style>{STYLES}</style>

      <header className="gl-header" data-tauri-drag-region>
        <div className="gl-orb" aria-hidden="true">✦</div>

        <div className="gl-heading" data-tauri-drag-region>
          <div className="gl-eyebrow" aria-hidden="true">Local assistant</div>
          <h1>{state === "listening" ? "Glance Listening" : TITLES[state]}</h1>
          <p>{statusText}</p>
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
          title={state === "listening" ? "Stop listening" : "Ask a new question"}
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
            <span className={`gl-live ${state === "review" ? "is-done" : ""}`}>
              {state === "review" ? "Your question" : state === "processing" ? "Transcribing" : "Live transcript"}
            </span>
            <kbd className="gl-kbd">⌘ / Ctrl + Shift + S</kbd>
          </div>
          <textarea
            ref={inputRef}
            className="gl-input"
            rows={1}
            spellCheck={state === "review"}
            value={transcript}
            readOnly={state !== "review"}
            placeholder={state === "listening" ? "Speak your question…" : "Transcribing your question…"}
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
            <>
              <div className="gl-modes" role="radiogroup" aria-label="Quick ask mode">
                {QUICK_ASK_MODES.map((option) => (
                  <button
                    key={option.value}
                    type="button"
                    role="radio"
                    aria-checked={mode === option.value}
                    aria-pressed={mode === option.value}
                    className="gl-mode"
                    onClick={() => setMode(option.value)}
                  >
                    {option.label}
                  </button>
                ))}
              </div>
              <div className="gl-footer">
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
            </>
          )}
          {state === "processing" && (
            <div className="gl-thinking" role="status">
              <span>Working on it locally…</span>
              <i aria-hidden="true" />
            </div>
          )}
        </section>
      )}

      {hasAnswer && (
        <section className="gl-panel">
          <div className="gl-row">
            <span className="gl-source">
              <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.2" aria-hidden="true">
                <rect x="4" y="10" width="16" height="11" rx="2" />
                <path d="M8 10V7a4 4 0 0 1 8 0v3" />
              </svg>
              Answered locally on device
            </span>
            <span className="gl-from">From active window</span>
          </div>

          {answer ? (
            <p className="gl-answer" aria-live="polite">
              {highlight(answer)}
              {state === "answering" && <span className="gl-stream-caret" aria-hidden="true" />}
            </p>
          ) : (
            <div className="gl-thinking" role="status">
              <span>Reading your screen…</span>
              <i aria-hidden="true" />
            </div>
          )}

          {state === "answered" && (
            <div className="gl-actions">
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
          <div className="gl-error-wrap">
            <span className="gl-error-title">{state === "no_permission" ? "Access needed" : "Something went wrong"}</span>
            <p className="gl-error">{errorMessage || "Glance could not complete this request. Please try again."}</p>
          </div>
          <div className="gl-actions">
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