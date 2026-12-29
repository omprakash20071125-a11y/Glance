import { useEffect, useRef } from "react";

type OrbPhase =
  | "capturing"
  | "awaiting_orb_ready"
  | "processing"
  | "ready"
  | "recording"
  | "stopped"
  | "failed"
  | "cancelled";

interface InteractionOrbProps {
  operationId: string;
  phase: OrbPhase;
  message?: string | null;
  onReady: (operationId: string) => void;
  onStop?: (operationId: string) => void;
}

const PHASE_LABEL: Record<OrbPhase, string> = {
  capturing: "Preparing your screen",
  awaiting_orb_ready: "Getting ready",
  processing: "Preparing your screen",
  ready: "Ready to listen",
  recording: "Recording (auto-stops in 60s)",
  stopped: "Recording stopped",
  failed: "Something went wrong",
  cancelled: "Cancelled",
};

const PHASE_DETAIL: Record<OrbPhase, string> = {
  capturing: "Capturing a local screenshot in the background.",
  awaiting_orb_ready: "Setting up this interaction.",
  processing: "Getting the screenshot ready.",
  ready: "Screenshot is ready.",
  recording: "Speak naturally. Glance will transcribe locally.",
  stopped: "Processing what you said.",
  failed: "You can try again when you're ready.",
  cancelled: "This interaction was cancelled.",
};

export function InteractionOrb({
  operationId,
  phase,
  message,
  onReady,
  onStop,
}: InteractionOrbProps) {
  const reportedOpRef = useRef<string | null>(null);

  useEffect(() => {
    if (phase !== "awaiting_orb_ready") return;
    if (reportedOpRef.current === operationId) return;
    reportedOpRef.current = operationId;
    onReady(operationId);
  }, [operationId, phase, onReady]);

  const active = phase === "recording" || phase === "processing" || phase === "awaiting_orb_ready" || phase === "capturing";
  const isError = phase === "failed";

  return (
    <aside
      aria-label="Interaction orb"
      data-operation-id={operationId}
      className="mx-orb"
      data-phase={phase}
      style={{
        display: "flex",
        alignItems: "center",
        gap: 16,
        padding: "16px 18px",
        borderRadius: 18,
        border: `1px solid ${isError ? "rgba(240,138,138,0.28)" : active ? "rgba(124,199,243,0.24)" : "rgba(255,255,255,0.08)"}`,
        background: isError ? "rgba(240,138,138,0.06)" : "rgba(20,24,33,0.62)",
        boxShadow: active ? "0 0 0 1px rgba(124,199,243,0.06), 0 12px 28px rgba(0,0,0,0.2)" : "none",
      }}
    >
      <div
        aria-hidden="true"
        style={{
          width: 52,
          height: 52,
          borderRadius: 18,
          display: "grid",
          placeItems: "center",
          flexShrink: 0,
          color: isError ? "#f08a8a" : "#08131a",
          background: isError
            ? "rgba(240,138,138,0.12)"
            : "linear-gradient(180deg, #9fd8f8, #5eb2df)",
          boxShadow: active && !isError ? "0 10px 24px rgba(78,169,220,0.28)" : "none",
          fontSize: 22,
          transition: "transform 180ms ease, box-shadow 180ms ease",
          transform: phase === "recording" ? "scale(1.02)" : "scale(1)",
        }}
      >
        {isError ? "!" : "✦"}
      </div>

      <div style={{ flex: 1, minWidth: 0 }}>
        <p style={{ margin: 0, fontSize: 11, fontWeight: 650, letterSpacing: "0.1em", textTransform: "uppercase", color: "var(--text-subtle, #7f8a9a)", fontFamily: "var(--font-mono, ui-monospace, Menlo, monospace)" }}>
          Glance
        </p>
        <p style={{ margin: "5px 0 0", fontSize: 17, fontWeight: 600, color: "var(--text, #f3f5f8)", letterSpacing: "-0.01em" }}>
          {PHASE_LABEL[phase]}
        </p>
        <p style={{ margin: "4px 0 0", fontSize: 13, lineHeight: 1.55, color: isError ? "#f2a9a9" : "var(--text-muted, #aeb7c6)" }} role={isError ? "alert" : undefined}>
          {message || PHASE_DETAIL[phase]}
        </p>
        {phase === "recording" && (
          <p style={{ margin: "8px 0 0", fontSize: 12, color: "var(--text-subtle, #7f8a9a)" }}>
            Listening now. Auto-stops in 60s.
          </p>
        )}
      </div>

      {phase === "recording" && onStop ? (
        <button
          type="button"
          onClick={() => onStop(operationId)}
          style={{
            minHeight: 38,
            padding: "9px 14px",
            borderRadius: 10,
            border: "1px solid rgba(255,255,255,0.1)",
            background: "rgba(255,255,255,0.05)",
            color: "var(--text, #f3f5f8)",
            fontSize: 13,
            fontWeight: 550,
            cursor: "pointer",
            flexShrink: 0,
          }}
        >
          Stop recording
        </button>
      ) : null}
    </aside>
  );
}
