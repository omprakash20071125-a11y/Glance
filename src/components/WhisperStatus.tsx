import type { WhisperModelStatusPayload } from "../types/ipc";

interface WhisperStatusProps {
  status: WhisperModelStatusPayload;
  retryInProgress: boolean;
  onRetry: () => void;
}

export function WhisperStatus({
  status,
  retryInProgress,
  onRetry,
}: WhisperStatusProps) {
  if (status.state === "ready") {
    return (
      <section
        aria-label="Speech recognition"
        style={{
          display: "flex",
          alignItems: "center",
          gap: 12,
          padding: "12px 14px",
          borderRadius: 14,
          border: "1px solid rgba(107,203,154,0.18)",
          background: "rgba(107,203,154,0.06)",
        }}
      >
        <span aria-hidden="true" style={{ width: 8, height: 8, borderRadius: 999, background: "#6bcb9a", flexShrink: 0, boxShadow: "0 0 0 4px rgba(107,203,154,0.1)" }} />
        <div style={{ minWidth: 0 }}>
          <p style={{ margin: 0, fontSize: 13, fontWeight: 600, color: "var(--text, #f3f5f8)" }}>Speech recognition</p>
          <p style={{ margin: "3px 0 0", fontSize: 12, color: "var(--text-muted, #aeb7c6)" }}>{status.message || "Ready for local transcription."}</p>
        </div>
      </section>
    );
  }

  if (status.state === "error") {
    return (
      <section
        aria-label="Speech recognition"
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 16,
          padding: "14px 16px",
          borderRadius: 14,
          border: "1px solid rgba(240,138,138,0.2)",
          background: "rgba(240,138,138,0.06)",
        }}
      >
        <div style={{ minWidth: 0 }}>
          <p style={{ margin: 0, fontSize: 13, fontWeight: 600, color: "var(--text, #f3f5f8)" }}>Speech recognition</p>
          <p style={{ margin: "4px 0 0", fontSize: 12, lineHeight: 1.55, color: "#f2a9a9" }} role="alert">
            {status.message || "Glance couldn't initialize speech recognition."}
          </p>
        </div>
        <button
          type="button"
          onClick={onRetry}
          disabled={retryInProgress}
          style={{
            minHeight: 36,
            padding: "8px 14px",
            borderRadius: 10,
            border: "1px solid rgba(255,255,255,0.12)",
            background: "rgba(255,255,255,0.05)",
            color: "var(--text, #f3f5f8)",
            fontSize: 12,
            fontWeight: 600,
            cursor: retryInProgress ? "not-allowed" : "pointer",
            flexShrink: 0,
          }}
        >
          {retryInProgress ? "Trying..." : "Try again"}
        </button>
      </section>
    );
  }

  const percent =
    status.state === "downloading" && status.progress !== null
      ? `${Math.round(status.progress)}%`
      : null;
  const detail = status.message || "Preparing speech recognition...";
  const showPercent = percent && !detail.includes(percent);

  return (
    <section
      aria-label="Speech recognition"
      style={{
        display: "flex",
        alignItems: "center",
        gap: 12,
        padding: "12px 14px",
        borderRadius: 14,
        border: "1px solid rgba(124,199,243,0.18)",
        background: "rgba(124,199,243,0.05)",
      }}
    >
      <span
        aria-hidden="true"
        style={{
          width: 8,
          height: 8,
          borderRadius: 999,
          background: "#7cc7f3",
          flexShrink: 0,
          boxShadow: "0 0 0 4px rgba(124,199,243,0.1)",
        }}
      />
      <div style={{ minWidth: 0, flex: 1 }}>
        <p style={{ margin: 0, fontSize: 13, fontWeight: 600, color: "var(--text, #f3f5f8)" }}>Speech recognition</p>
        <p style={{ margin: "3px 0 0", fontSize: 12, color: "var(--text-muted, #aeb7c6)" }} role="status">
          {detail}
          {showPercent ? ` ${percent}` : ""}
        </p>
      </div>
    </section>
  );
}
