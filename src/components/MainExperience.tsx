import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import { HomeScreen } from "./HomeScreen";
import { InteractionOrb } from "./InteractionOrb";
import { WhisperStatus } from "./WhisperStatus";
import {
  cancelCapture,
  captureMonitor,
  discardPendingCapture,
  finalizeCaptureFull,
  getCaptureState,
  getPendingCapture,
  recaptureMonitor,
} from "../services/capture";
import {
  cancelInteraction,
  getInteractionState,
  getWhisperModelStatus,
  initializeWhisperModel,
  startInteraction,
  stopRecording,
  submitInteractionQuestion,
} from "../services/interaction";
import { GlanceIpcError } from "../services/ipc";
import type {
  CaptureWorkflowSnapshot,
  InteractionAnswerDeltaPayload,
  InteractionCaptureReadyPayload,
  InteractionFailedPayload,
  InteractionScreenshotReadyPayload,
  InteractionSnapshot,
  InteractionStartedPayload,
  PendingCaptureMetadata,
  PreparedImageMetadata,
  RecordingFailedPayload,
  RecordingStartedPayload,
  RecordingStoppedPayload,
  TranscriptionCompletedPayload,
  TranscriptionFailedPayload,
  TranscriptionStartedPayload,
  WhisperModelDownloadProgressPayload,
  WhisperModelStatusPayload,
} from "../types/ipc";

type OrbPhase =
  | "capturing"
  | "awaiting_orb_ready"
  | "processing"
  | "ready"
  | "recording"
  | "stopped"
  | "failed"
  | "cancelled";

function operationNumber(operationId: string): number {
  const match = /^cap_(\d+)$/.exec(operationId);
  return match ? Number(match[1]) : -1;
}

function submissionErrorMessage(caught: unknown): string {
  if (caught instanceof GlanceIpcError) {
    switch (caught.code) {
      case "ollama_unavailable":
        return "Ollama is unavailable or timed out. Make sure Ollama is running and try again.";
      case "no_eligible_vision_model":
        return "No vision model is installed in Ollama. Pull a vision model and try again.";
      case "model_request_failed":
        return "Ollama could not generate an answer. Please try again.";
      case "operation_cancelled":
        return "This interaction was cancelled or replaced.";
      default:
        return `${caught.code}: ${caught.message}`;
    }
  }
  return "internal: An unexpected error occurred. Please try again.";
}

export function MainExperience() {
  const [activeOperationId, setActiveOperationId] = useState<string | null>(
    null,
  );
  const [orbPhase, setOrbPhase] = useState<OrbPhase>("capturing");
  const [prepared, setPrepared] = useState<PreparedImageMetadata | null>(null);
  const [interactionError, setInteractionError] = useState<string | null>(null);
  const [transcript, setTranscript] = useState<string>("");
  const [isTranscribing, setIsTranscribing] = useState<boolean>(false);
  const [hasTranscriptError, setHasTranscriptError] = useState<boolean>(false);
  const [transcriptErrorMessage, setTranscriptErrorMessage] = useState<string>(
    "",
  );
  const [submissionInProgress, setSubmissionInProgress] = useState<boolean>(false);
  const [submissionError, setSubmissionError] = useState<string | null>(null);
  const [answer, setAnswer] = useState<string | null>(null);
  const [discardInProgress, setDiscardInProgress] = useState<boolean>(false);

  const [whisperStatus, setWhisperStatus] = useState<WhisperModelStatusPayload>({
    state: "checking",
    message: "Checking speech recognition...",
    downloadedBytes: null,
    totalBytes: null,
    progress: null,
  });
  const [whisperRetryInProgress, setWhisperRetryInProgress] = useState(false);

  const [captureSnapshot, setCaptureSnapshot] =
    useState<CaptureWorkflowSnapshot | null>(null);
  const [pendingCapture, setPendingCapture] =
    useState<PendingCaptureMetadata | null>(null);
  const [captureMessage, setCaptureMessage] = useState<string | null>(null);

  const [error, setError] = useState<string | null>(null);

  const activeOperationRef = useRef<string | null>(null);
  const latestOperationNumberRef = useRef(0);
  const whisperRetryInFlightRef = useRef<boolean>(false);
  const whisperSeqRef = useRef<number>(0);
  const submissionInFlightRef = useRef<boolean>(false);
  const submissionSeqRef = useRef<number>(0);
  const startedAtRef = useRef<number | null>(null);
  const mountedRef = useRef<boolean>(true);

  const showError = useCallback((caught: unknown) => {
    if (caught instanceof GlanceIpcError) {
      setError(`${caught.code}: ${caught.message}`);
    } else {
      setError("internal: An unexpected error occurred. Please try again.");
    }
  }, []);

  const clearInteractionUi = useCallback(() => {
    submissionSeqRef.current += 1;
    submissionInFlightRef.current = false;
    activeOperationRef.current = null;
    startedAtRef.current = null;

    setActiveOperationId(null);
    setPrepared(null);
    setInteractionError(null);
    setOrbPhase("capturing");
    setTranscript("");
    setIsTranscribing(false);
    setHasTranscriptError(false);
    setTranscriptErrorMessage("");
    setSubmissionInProgress(false);
    setSubmissionError(null);
    setAnswer(null);
    setDiscardInProgress(false);
  }, []);

  const acceptStarted = useCallback(
    (payload: InteractionStartedPayload) => {
      const operationId = payload.operationId;

      // A duplicate event or command response must not reset the phase.
      if (activeOperationRef.current === operationId) {
        return;
      }

      const sequence = operationNumber(operationId);

      // Ignore events from older operations.
      if (
        sequence >= 0 &&
        sequence < latestOperationNumberRef.current
      ) {
        return;
      }

      if (sequence >= 0) {
        latestOperationNumberRef.current = sequence;
      }

      submissionSeqRef.current += 1;
      submissionInFlightRef.current = false;
      activeOperationRef.current = operationId;
      startedAtRef.current = performance.now();

      setActiveOperationId(operationId);
      setOrbPhase("recording");
      setPrepared(null);
      setInteractionError(null);
      setError(null);
      setTranscript("");
      setIsTranscribing(false);
      setHasTranscriptError(false);
      setTranscriptErrorMessage("");
      setSubmissionInProgress(false);
      setSubmissionError(null);
      setAnswer(null);
      setDiscardInProgress(false);
    },
    [],
  );

  const handleCaptureReady = useCallback(
    (payload: InteractionCaptureReadyPayload) => {
      // Legacy event: no-op in M5. Screenshot readiness is handled separately.
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }
    },
    [],
  );

  const handleScreenshotReady = useCallback(
    (payload: { operationId: string; prepared: PreparedImageMetadata }) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }
      setPrepared(payload.prepared);
      if (startedAtRef.current !== null) {
        console.info("[glance-perf] screenshot_ready_ms", Math.round(performance.now() - startedAtRef.current), {
          operationId: payload.operationId,
        });
      }
    },
    [],
  );

  const handleInteractionFailed = useCallback(
    (payload: InteractionFailedPayload) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }

      clearInteractionUi();
      setInteractionError(`${payload.code}: ${payload.message}`);
    },
    [clearInteractionUi],
  );

  const handleRecordingStarted = useCallback(
    (payload: RecordingStartedPayload) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }
      if (startedAtRef.current !== null) {
        console.info("[glance-perf] recording_started_ms", Math.round(performance.now() - startedAtRef.current), {
          operationId: payload.operationId,
        });
      }
      setOrbPhase("recording");
    },
    [],
  );

  const handleRecordingStopped = useCallback(
    (payload: RecordingStoppedPayload) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }
      console.info("[glance-perf] recording_stopped", { operationId: payload.operationId });
      setOrbPhase("stopped");
    },
    [],
  );

  const handleRecordingFailed = useCallback(
    (payload: RecordingFailedPayload) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }

      clearInteractionUi();
      setInteractionError(`${payload.code}: ${payload.message}`);
    },
    [clearInteractionUi],
  );

  const handleStopRecording = useCallback(
    async (operationId: string) => {
      if (activeOperationRef.current !== operationId) return;
      setError(null);

      try {
        await stopRecording(operationId);
      } catch (caught) {
        if (activeOperationRef.current !== operationId) return;
        showError(caught);
      }
    },
    [showError],
  );

  const handleTranscriptionStarted = useCallback(
    (payload: TranscriptionStartedPayload) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }
      setIsTranscribing(true);
      setHasTranscriptError(false);
      setTranscriptErrorMessage("");
      setTranscript("");
    },
    [],
  );

  const handleTranscriptionCompleted = useCallback(
    (payload: TranscriptionCompletedPayload) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }
      console.info("[glance-perf] transcript_ready", { operationId: payload.operationId });
      setIsTranscribing(false);
      setHasTranscriptError(false);
      setTranscriptErrorMessage("");
      setTranscript(payload.transcript);
    },
    [],
  );

  const handleInteractionAnswerDelta = useCallback(
    (payload: InteractionAnswerDeltaPayload) => {
      const { operationId, delta } = payload;
      if (activeOperationRef.current !== operationId) {
        return;
      }
      setAnswer((prev) => (prev ? prev + delta : delta));
    },
    [],
  );

  const handleTranscriptionFailed = useCallback(
    (payload: TranscriptionFailedPayload) => {
      if (activeOperationRef.current !== payload.operationId) {
        return;
      }
      setIsTranscribing(false);
      setHasTranscriptError(true);
      setTranscriptErrorMessage(`${payload.code}: ${payload.message}`);
      setTranscript("");
    },
    [],
  );

  const handleTranscriptSubmit = useCallback(async () => {
    if (submissionInFlightRef.current || submissionInProgress) return;
    const operationId = activeOperationRef.current;
    if (!operationId) return;

    const question = transcript.trim();
    if (!question) {
      setSubmissionError("Question cannot be empty.");
      return;
    }
    if (!prepared || prepared.operationId !== operationId) {
      setSubmissionError("Screenshot is still being prepared. Please wait.");
      return;
    }

    const seq = submissionSeqRef.current;
    submissionInFlightRef.current = true;
    setSubmissionInProgress(true);
    setSubmissionError(null);

    try {
      const response = await submitInteractionQuestion(operationId, question);
      if (
        !mountedRef.current ||
        seq !== submissionSeqRef.current ||
        activeOperationRef.current !== operationId
      ) {
        return;
      }
      if (response.operationId !== operationId) {
        setSubmissionError("The answer does not belong to this interaction.");
        return;
      }
      console.info("[glance-perf] answer_ready", { operationId });
      setAnswer(response.answer);
    } catch (caught) {
      if (
        !mountedRef.current ||
        seq !== submissionSeqRef.current ||
        activeOperationRef.current !== operationId
      ) {
        return;
      }
      setSubmissionError(submissionErrorMessage(caught));
      setAnswer(null);
    } finally {
      if (seq === submissionSeqRef.current) {
        submissionInFlightRef.current = false;
        setSubmissionInProgress(false);
      }
    }
  }, [prepared, submissionInProgress, transcript]);

  const handleTranscriptDiscard = useCallback(
    async () => {
      const operationId = activeOperationRef.current;
      if (!operationId || discardInProgress) return;

      setDiscardInProgress(true);
      setError(null);

      try {
        await cancelInteraction(operationId);
        // Only clear if this operation is still the active one.
        if (activeOperationRef.current === operationId) {
          clearInteractionUi();
        }
      } catch (caught) {
        // Preserve transcript and show safe error; do not clear UI.
        if (activeOperationRef.current === operationId) {
          setDiscardInProgress(false);
          showError(caught);
        }
      }
    },
    [clearInteractionUi, discardInProgress, showError],
  );

  const handleRetryWhisperModel = useCallback(async () => {
    if (whisperRetryInFlightRef.current) return;

    const requestSeq = ++whisperSeqRef.current;
    whisperRetryInFlightRef.current = true;
    setWhisperRetryInProgress(true);

    try {
      const status = await initializeWhisperModel();
      if (!mountedRef.current || requestSeq !== whisperSeqRef.current) return;
      setWhisperStatus(status);
    } catch (caught) {
      if (!mountedRef.current || requestSeq !== whisperSeqRef.current) return;
      setWhisperStatus({
        state: "error",
        message:
          caught instanceof GlanceIpcError
            ? caught.message
            : "Glance couldn't initialize speech recognition.",
        downloadedBytes: null,
        totalBytes: null,
        progress: null,
      });
    } finally {
      if (requestSeq === whisperSeqRef.current) {
        whisperRetryInFlightRef.current = false;
        setWhisperRetryInProgress(false);
      }
    }
  }, []);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      whisperSeqRef.current += 1;
      submissionSeqRef.current += 1;
    };
  }, []);

  useEffect(() => {
    let disposed = false;
    const unlistenCallbacks: Array<() => void> = [];

    async function setupWhisperModelStatus() {
      const unlistenStatus = await listen<WhisperModelStatusPayload>(
        "whisper_model_status",
        (event) => {
          if (disposed || !mountedRef.current) return;
          setWhisperStatus(event.payload);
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
          setWhisperStatus((prev) =>
            prev.state === "downloading"
              ? {
                  ...prev,
                  downloadedBytes: event.payload.downloadedBytes,
                  totalBytes: event.payload.totalBytes,
                  progress: event.payload.progress,
                }
              : prev,
          );
        },
      );

      if (disposed) {
        unlistenProgress();
        return;
      }
      unlistenCallbacks.push(unlistenProgress);

      try {
        const status = await getWhisperModelStatus();
        if (disposed || !mountedRef.current) return;
        setWhisperStatus(status);

        if (status.state === "ready" || status.state === "error") {
          return;
        }

        const initialized = await initializeWhisperModel();
        if (disposed || !mountedRef.current) return;
        setWhisperStatus(initialized);
      } catch (caught) {
        if (disposed || !mountedRef.current) return;
        setWhisperStatus({
          state: "error",
          message:
            caught instanceof GlanceIpcError
              ? caught.message
              : "Glance couldn't initialize speech recognition.",
          downloadedBytes: null,
          totalBytes: null,
          progress: null,
        });
      }
    }

    void setupWhisperModelStatus();
    return () => {
      disposed = true;
      unlistenCallbacks.forEach((unlisten) => unlisten());
    };
  }, []);

  // Register listeners before reconciling the current Rust state.
  useEffect(() => {
    let disposed = false;
    const unlistenCallbacks: Array<() => void> = [];

    async function setupListeners() {
      try {
        const unlistenStarted = await listen<InteractionStartedPayload>(
          "interaction_started",
          (event) => acceptStarted(event.payload),
        );

        if (disposed) {
          unlistenStarted();
          return;
        }

        unlistenCallbacks.push(unlistenStarted);

        const unlistenReady = await listen<InteractionCaptureReadyPayload>(
          "interaction_capture_ready",
          (event) => handleCaptureReady(event.payload),
        );

        if (disposed) {
          unlistenReady();
          return;
        }

        unlistenCallbacks.push(unlistenReady);

        const unlistenScreenshotReady = await listen<InteractionScreenshotReadyPayload>(
          "interaction_screenshot_ready",
          (event) => handleScreenshotReady(event.payload),
        );

        if (disposed) {
          unlistenScreenshotReady();
          return;
        }

        unlistenCallbacks.push(unlistenScreenshotReady);

        const unlistenRecordingStarted = await listen<RecordingStartedPayload>(
          "recording_started",
          (event) => handleRecordingStarted(event.payload),
        );

        if (disposed) {
          unlistenRecordingStarted();
          return;
        }

        unlistenCallbacks.push(unlistenRecordingStarted);

        const unlistenRecordingStopped = await listen<RecordingStoppedPayload>(
          "recording_stopped",
          (event) => handleRecordingStopped(event.payload),
        );

        if (disposed) {
          unlistenRecordingStopped();
          return;
        }

        unlistenCallbacks.push(unlistenRecordingStopped);

        const unlistenRecordingFailed = await listen<RecordingFailedPayload>(
          "recording_failed",
          (event) => handleRecordingFailed(event.payload),
        );

        if (disposed) {
          unlistenRecordingFailed();
          return;
        }

        unlistenCallbacks.push(unlistenRecordingFailed);

        const unlistenTranscriptionStarted = await listen<
          TranscriptionStartedPayload
        >(
          "transcription_started",
          (event) => handleTranscriptionStarted(event.payload),
        );

        if (disposed) {
          unlistenTranscriptionStarted();
          return;
        }

        unlistenCallbacks.push(unlistenTranscriptionStarted);

        const unlistenTranscriptionCompleted = await listen<
          TranscriptionCompletedPayload
        >(
          "transcription_completed",
          (event) => handleTranscriptionCompleted(event.payload),
        );

        if (disposed) {
          unlistenTranscriptionCompleted();
          return;
        }

        unlistenCallbacks.push(unlistenTranscriptionCompleted);

        const unlistenAnswerDelta = await listen<
          InteractionAnswerDeltaPayload
        >(
          "interaction_answer_delta",
          (event) => handleInteractionAnswerDelta(event.payload),
        );

        if (disposed) {
          unlistenAnswerDelta();
          return;
        }

        unlistenCallbacks.push(unlistenAnswerDelta);

        const unlistenTranscriptionFailed = await listen<
          TranscriptionFailedPayload
        >(
          "transcription_failed",
          (event) => handleTranscriptionFailed(event.payload),
        );

        if (disposed) {
          unlistenTranscriptionFailed();
          return;
        }

        unlistenCallbacks.push(unlistenTranscriptionFailed);

        const unlistenFailed = await listen<InteractionFailedPayload>(
          "interaction_failed",
          (event) => handleInteractionFailed(event.payload),
        );

        if (disposed) {
          unlistenFailed();
          return;
        }

        unlistenCallbacks.push(unlistenFailed);

        // Reconcile after listeners are registered to avoid missing events.
        const snapshot: InteractionSnapshot = await getInteractionState();

        if (disposed) return;

        if (
          snapshot.operationId &&
          snapshot.state !== "idle" &&
          snapshot.state !== "cancelled" &&
          snapshot.state !== "failed"
        ) {
          acceptStarted({ operationId: snapshot.operationId });
          setPrepared(snapshot.prepared);

          if (snapshot.state === "awaiting_orb_ready" || snapshot.state === "processing" || snapshot.state === "ready") {
            setOrbPhase("recording");
          } else if (snapshot.state === "recording") {
            setOrbPhase("recording");
          } else if (snapshot.state === "stopped") {
            setOrbPhase("stopped");
          } else if (snapshot.state === "capturing") {
            setOrbPhase("recording");
          }
        } else if (
          snapshot.state === "idle" ||
          snapshot.state === "cancelled" ||
          snapshot.state === "failed"
        ) {
          clearInteractionUi();
        }
      } catch (caught) {
        if (!disposed) {
          showError(caught);
        }
      }
    }

    void setupListeners();

    return () => {
      disposed = true;
      unlistenCallbacks.forEach((unlisten) => unlisten());
    };
  }, [
    acceptStarted,
    clearInteractionUi,
    handleCaptureReady,
    handleScreenshotReady,
    handleInteractionFailed,
    handleInteractionAnswerDelta,
    handleRecordingFailed,
    handleRecordingStarted,
    handleRecordingStopped,
    handleTranscriptionStarted,
    handleTranscriptionCompleted,
    handleTranscriptionFailed,
    showError,
  ]);

  const handleOrbReady = useCallback(async () => {
    // M5: no screenshot-ack gating. Recording starts immediately on backend.
  }, []);

  const handleStartInteraction = async () => {
    setError(null);

    try {
      const response = await startInteraction();
      acceptStarted(response);
    } catch (caught) {
      showError(caught);
    }
  };

  const handleCancelInteraction = async () => {
    const operationId = activeOperationRef.current;

    if (!operationId) {
      clearInteractionUi();
      return;
    }

    setError(null);

    try {
      await cancelInteraction(operationId);

      if (activeOperationRef.current === operationId) {
        clearInteractionUi();
      }
    } catch (caught) {
      showError(caught);
    }
  };

  const refreshCaptureState = async () => {
    try {
      const [snapshot, pending] = await Promise.all([
        getCaptureState(),
        getPendingCapture(),
      ]);

      setCaptureSnapshot(snapshot);
      setPendingCapture(pending);
    } catch (caught) {
      showError(caught);
    }
  };

  const handleCapture = async (recapture = false) => {
    setError(null);
    setCaptureMessage(null);

    try {
      const result = recapture
        ? await recaptureMonitor()
        : await captureMonitor();

      setPendingCapture(result);
      setCaptureMessage(`Capture ${result.status}: ${result.operationId}`);

      await refreshCaptureState();
    } catch (caught) {
      showError(caught);
    }
  };

  const handleDiscardCapture = async () => {
    try {
      const discarded = await discardPendingCapture();

      setCaptureMessage(
        discarded
          ? "Pending capture discarded."
          : "No pending capture to discard.",
      );

      await refreshCaptureState();
    } catch (caught) {
      showError(caught);
    }
  };

  const handleCancelCapture = async () => {
    try {
      const cancelled = await cancelCapture();

      setCaptureMessage(
        cancelled
          ? "Capture cancelled."
          : "No active capture to cancel.",
      );

      await refreshCaptureState();
    } catch (caught) {
      showError(caught);
    }
  };

  const handleFinalizeCapture = async () => {
    if (!pendingCapture) return;

    try {
      const metadata = await finalizeCaptureFull(pendingCapture.operationId);

      setCaptureMessage(
        `Prepared ${metadata.width} × ${metadata.height} image (${metadata.byteLen} bytes).`,
      );

      await refreshCaptureState();
    } catch (caught) {
      showError(caught);
    }
  };

  const canSubmit =
    !!prepared &&
    prepared.operationId === activeOperationId &&
    !submissionInProgress &&
    !isTranscribing;

  const interactionPresentation = (
    <div style={{ display: "grid", gap: 18 }}>
      {activeOperationId && (
        <InteractionOrb
          operationId={activeOperationId}
          phase={orbPhase}
          message={interactionError}
          onReady={handleOrbReady}
          onStop={handleStopRecording}
        />
      )}

      {activeOperationId && !prepared && !interactionError ? (
        <div style={{ display: "flex", alignItems: "center", gap: 10, color: "var(--text-muted, #aeb7c6)", fontSize: 13 }} role="status">
          <span aria-hidden="true" style={{ width: 7, height: 7, borderRadius: 999, background: "#7cc7f3", boxShadow: "0 0 0 4px rgba(124,199,243,0.1)", flexShrink: 0 }} />
          <span>Preparing your screen in the background…</span>
        </div>
      ) : null}

      {prepared && activeOperationId ? (
        <p style={{ margin: 0, fontSize: 12, color: "var(--text-subtle, #7f8a9a)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
          Screenshot ready · {prepared.width}×{prepared.height}
        </p>
      ) : null}

      {activeOperationId && (
        <div
          role="region"
          aria-label="Transcript"
          style={{
            marginTop: 2,
            padding: "20px 20px 18px",
            borderRadius: 18,
            border: "1px solid rgba(255,255,255,0.08)",
            background: "rgba(14,17,22,0.36)",
          }}
        >
          <div style={{ display: "flex", alignItems: "baseline", justifyContent: "space-between", gap: 12, marginBottom: 12 }}>
            <div>
              <p style={{ margin: 0, fontSize: 11, fontWeight: 650, letterSpacing: "0.1em", textTransform: "uppercase", color: "var(--text-subtle, #7f8a9a)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
                Your question
              </p>
              <p style={{ margin: "6px 0 0", fontSize: 13, color: "var(--text-muted, #aeb7c6)" }}>
                {isTranscribing ? "Transcribing your voice locally." : hasTranscriptError ? "Transcription couldn't be completed." : transcript ? "Review and edit before sending." : "Waiting for your question."}
              </p>
            </div>
          </div>

          {isTranscribing ? (
            <p style={{ margin: 0, color: "var(--text-muted, #aeb7c6)", fontSize: 14 }} role="status">Transcribing…</p>
          ) : hasTranscriptError ? (
            <p role="alert" style={{ margin: 0, color: "#f2a9a9", fontSize: 13, lineHeight: 1.6 }}>{transcriptErrorMessage}</p>
          ) : transcript !== "" ? (
            <>
              <label htmlFor="glance-transcript" style={{ display: "block", margin: "0 0 8px", fontSize: 13, color: "var(--text-muted, #aeb7c6)" }}>
                Transcript
              </label>
              <textarea
                id="glance-transcript"
                value={transcript}
                onChange={(e) =>
                  setTranscript(e.target.value)
                }
                rows={4}
                disabled={isTranscribing || answer !== null}
                aria-label="Edited transcript"
                style={{
                  width: "100%",
                  padding: "13px 14px",
                  borderRadius: 12,
                  border: "1px solid rgba(255,255,255,0.1)",
                  background: "rgba(24,28,36,0.72)",
                  color: "var(--text, #f3f5f8)",
                  fontSize: 14,
                  lineHeight: 1.65,
                  resize: "vertical",
                }}
              />
              {submissionInProgress && (
                <p role="status" style={{ margin: "12px 0 0", fontSize: 13, color: "var(--text-muted, #aeb7c6)" }}>Getting answer…</p>
              )}
              {submissionError && (
                <p role="alert" style={{ margin: "12px 0 0", fontSize: 13, lineHeight: 1.6, color: "#f2a9a9" }}>{submissionError}</p>
              )}
              {answer !== null && (
                <div
                  role="region"
                  aria-label="Glance answer"
                  style={{
                    marginTop: 16,
                    padding: "16px 18px",
                    borderRadius: 14,
                    border: "1px solid rgba(124,199,243,0.16)",
                    background: "rgba(124,199,243,0.05)",
                    whiteSpace: "pre-wrap",
                  }}
                >
                  <p style={{ margin: 0, fontSize: 11, fontWeight: 650, letterSpacing: "0.1em", textTransform: "uppercase", color: "var(--accent, #7cc7f3)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
                    Answer
                  </p>
                  <p style={{ margin: "10px 0 0", fontSize: 14, lineHeight: 1.75, color: "var(--text, #f3f5f8)" }}>{answer}</p>
                </div>
              )}
              <div style={{ marginTop: 16, display: "flex", gap: 10, flexWrap: "wrap" }}>
                {answer !== null ? (
                  <button
                    type="button"
                    onClick={() => void handleTranscriptDiscard()}
                    disabled={discardInProgress}
                  >
                    {discardInProgress ? "Dismissing..." : "Dismiss"}
                  </button>
                ) : (
                  <>
                    <button
                      type="button"
                      onClick={() => void handleTranscriptSubmit()}
                      disabled={!canSubmit}
                      style={!canSubmit ? undefined : { background: "var(--accent-strong, #4ea9dc)", color: "#08131a", borderColor: "transparent" }}
                    >
                      {submissionInProgress
                        ? "Getting answer..."
                        : !prepared || prepared.operationId !== activeOperationId
                          ? "Waiting for screenshot..."
                          : "Ask Glance"}
                    </button>
                    <button
                      type="button"
                      onClick={() => void handleTranscriptDiscard()}
                      disabled={discardInProgress || submissionInProgress}
                    >
                      {discardInProgress ? "Discarding..." : "Discard"}
                    </button>
                  </>
                )}
              </div>
            </>
          ) : (
            <p style={{ margin: 0, fontSize: 13, color: "var(--text-subtle, #7f8a9a)" }}>Your transcribed question will appear here.</p>
          )}
        </div>
      )}
    </div>
  );

  return (
    <>
      {(import.meta.env.DEV || !activeOperationId) && <HomeScreen />}

      {!import.meta.env.DEV && !activeOperationId && (
        <main className="interaction-shell" style={{ paddingTop: 0, marginTop: -24 }}>
          <section aria-label="Assistant status" style={{ marginTop: 0 }}>
            <div style={{ display: "flex", alignItems: "flex-start", justifyContent: "space-between", gap: 16, flexWrap: "wrap", marginBottom: 18 }}>
              <div>
                <p style={{ margin: 0, fontSize: 11, fontWeight: 650, letterSpacing: "0.12em", textTransform: "uppercase", color: "var(--text-subtle, #7f8a9a)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
                  Ready when you are
                </p>
                <h2 style={{ margin: "8px 0 0", fontSize: 24, fontWeight: 650, letterSpacing: "-0.02em", color: "var(--text, #f3f5f8)" }}>
                  Ask about what’s on your screen
                </h2>
                <p style={{ margin: "8px 0 0", fontSize: 14, lineHeight: 1.7, color: "var(--text-muted, #aeb7c6)", maxWidth: 620 }}>
                  Press <kbd className="home-kbd">⌘</kbd> <kbd className="home-kbd">Shift</kbd> <kbd className="home-kbd">S</kbd> from anywhere. Glance captures your screen, listens locally, and answers on your Mac.
                </p>
              </div>
            </div>
            <WhisperStatus
              status={whisperStatus}
              retryInProgress={whisperRetryInProgress}
              onRetry={() => void handleRetryWhisperModel()}
            />
            {interactionError && <p role="alert" style={{ marginTop: 14, color: "#f2a9a9", fontSize: 13, lineHeight: 1.6 }}>{interactionError}</p>}
            {error && <p role="alert" style={{ marginTop: 14 }}>{error}</p>}
          </section>
        </main>
      )}

      {!import.meta.env.DEV && activeOperationId && (
        <main className="interaction-shell">
          <section aria-label="Current interaction" style={{ marginTop: 0 }}>
            <div style={{ marginBottom: 18 }}>
              <p style={{ margin: 0, fontSize: 11, fontWeight: 650, letterSpacing: "0.12em", textTransform: "uppercase", color: "var(--text-subtle, #7f8a9a)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
                Current interaction
              </p>
              <h2 style={{ margin: "8px 0 0", fontSize: 24, fontWeight: 650, letterSpacing: "-0.02em", color: "var(--text, #f3f5f8)" }}>
                Ask Glance
              </h2>
            </div>
            {interactionPresentation}
            {error && <p role="alert" style={{ marginTop: 14 }}>{error}</p>}
          </section>
        </main>
      )}

      {import.meta.env.DEV && (
        <main className="dev-shell">
          <div style={{ marginBottom: 8 }}>
            <p style={{ margin: 0, fontSize: 11, fontWeight: 650, letterSpacing: "0.12em", textTransform: "uppercase", color: "var(--accent, #7cc7f3)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
              Developer workspace
            </p>
            <h2 style={{ margin: "8px 0 4px", fontSize: 28, fontWeight: 650, letterSpacing: "-0.02em", color: "var(--text, #f3f5f8)" }}>Glance</h2>
            <p style={{ margin: 0, fontSize: 13, color: "var(--text-muted, #aeb7c6)" }}>Local development controls. Normal interaction behavior is unchanged.</p>
          </div>

          <section aria-labelledby="interaction-heading">
            <h2 id="interaction-heading">Interaction</h2>
            <p style={{ marginTop: 0 }}>Global shortcut: <kbd className="home-kbd">⌘</kbd> <kbd className="home-kbd">Shift</kbd> <kbd className="home-kbd">S</kbd></p>

            <div style={{ margin: "16px 0" }}>
              <WhisperStatus
                status={whisperStatus}
                retryInProgress={whisperRetryInProgress}
                onRetry={() => void handleRetryWhisperModel()}
              />
            </div>

            <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
              <button type="button" onClick={handleStartInteraction} style={{ background: "var(--accent-strong, #4ea9dc)", color: "#08131a", borderColor: "transparent" }}>
                Start interaction (dev)
              </button>
              <button
                type="button"
                onClick={handleCancelInteraction}
                disabled={!activeOperationId}
              >
                Cancel interaction
              </button>
              <span style={{ fontSize: 12, color: "var(--text-subtle, #7f8a9a)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
                {activeOperationId ? "Session active" : "No active session"}
              </span>
            </div>

            <div style={{ marginTop: 20 }}>
              {interactionPresentation}
            </div>
            {interactionError && <p role="alert" style={{ marginTop: 14, color: "#f2a9a9", fontSize: 13, lineHeight: 1.6 }}>{interactionError}</p>}
          </section>

          <details style={{ marginTop: 20 }}>
            <summary style={{ cursor: "pointer", color: "var(--text-muted, #aeb7c6)", fontSize: 13, fontWeight: 550 }}>Capture diagnostics</summary>
            <section aria-labelledby="capture-heading" style={{ marginTop: 12 }}>
              <h2 id="capture-heading">Capture</h2>

              <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
                <button type="button" onClick={() => void handleCapture()}>
                  Capture full screen (dev)
                </button>
                <button type="button" onClick={() => void handleCapture(true)}>
                  Recapture full screen (dev)
                </button>
                <button type="button" onClick={() => void refreshCaptureState()}>
                  Dev: Review pending capture
                </button>
                <button type="button" onClick={() => void handleDiscardCapture()}>
                  Discard pending capture
                </button>
                <button type="button" onClick={() => void handleCancelCapture()}>
                  Cancel capture
                </button>
                <button
                  type="button"
                  onClick={() => void handleFinalizeCapture()}
                  disabled={!pendingCapture}
                >
                  Finalize pending capture (dev)
                </button>
              </div>

              {captureMessage && <p role="status">{captureMessage}</p>}
              {captureSnapshot && (
                <p style={{ fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)", fontSize: 12 }}>Workflow: {captureSnapshot.state}</p>
              )}
              {pendingCapture && (
                <p style={{ fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)", fontSize: 12 }}>
                  Pending: {pendingCapture.status}, op={pendingCapture.operationId}
                  {pendingCapture.width !== null && pendingCapture.height !== null
                    ? `, image=${pendingCapture.width}x${pendingCapture.height}`
                    : ""}
                </p>
              )}
            </section>
          </details>

          {error && <p role="alert">{error}</p>}
        </main>
      )}
    </>
  );
}
