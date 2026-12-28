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

  const label =
    phase === "capturing"
      ? "Capturing screenshot..."
      : phase === "awaiting_orb_ready"
        ? "Orb ready"
        : phase === "processing"
          ? "Preparing image..."
          : phase === "ready"
            ? "Image ready"
            : phase === "recording"
              ? "Recording (auto-stops in 60s)"
              : phase === "stopped"
                ? "Recording stopped"
                : phase === "cancelled"
                  ? "Cancelled"
                  : "Interaction failed";

  return (
    <aside aria-label="Interaction orb" data-operation-id={operationId} style={{ border: "1px solid #888", padding: 12, margin: "12px 0" }}>
      <strong>Glance Orb</strong>
      <p>State: {label}</p>
      <p>Operation: {operationId}</p>
      {phase === "recording" && onStop ? (
        <button type="button" onClick={() => onStop(operationId)}>
          Stop recording
        </button>
      ) : null}
      {message ? <p role="status">{message}</p> : null}
    </aside>
  );
}
