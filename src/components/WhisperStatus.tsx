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
      <section className="whisper-status" aria-label="Speech recognition">
        <span className="whisper-status-dot" aria-hidden="true" />
        <div>
          <p className="whisper-status-title">Speech recognition</p>
          <p className="whisper-status-detail">Whisper is ready.</p>
        </div>
      </section>
    );
  }

  if (status.state === "error") {
    return (
      <section className="whisper-status whisper-status-error" aria-label="Speech recognition">
        <div>
          <p className="whisper-status-title">Speech recognition</p>
          <p className="whisper-status-detail" role="alert">
            {status.message || "Glance couldn't initialize speech recognition."}
          </p>
        </div>
        <button
          type="button"
          className="whisper-status-retry"
          onClick={onRetry}
          disabled={retryInProgress}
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

  return (
    <section className="whisper-status" aria-label="Speech recognition">
      <span className="whisper-status-dot whisper-status-dot-busy" aria-hidden="true" />
      <div>
        <p className="whisper-status-title">Speech recognition</p>
        <p className="whisper-status-detail" role="status">
          Preparing speech recognition...
          {percent ? ` ${percent}` : ""}
        </p>
      </div>
    </section>
  );
}
