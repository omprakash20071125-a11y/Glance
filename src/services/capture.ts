import { invokeCommand } from "./ipc";
import type {
  CaptureWorkflowSnapshot,
  PendingCaptureMetadata,
  PreparedImageMetadata,
} from "../types/ipc";

export async function captureMonitor(): Promise<PendingCaptureMetadata> {
  return invokeCommand<PendingCaptureMetadata>("capture_monitor");
}

export async function recaptureMonitor(): Promise<PendingCaptureMetadata> {
  return invokeCommand<PendingCaptureMetadata>("recapture_monitor");
}

export async function getCaptureState(): Promise<CaptureWorkflowSnapshot> {
  return invokeCommand<CaptureWorkflowSnapshot>("get_capture_state");
}

export async function getPendingCapture(): Promise<PendingCaptureMetadata | null> {
  return invokeCommand<PendingCaptureMetadata | null>("get_pending_capture");
}

export async function discardPendingCapture(): Promise<boolean> {
  return invokeCommand<boolean>("discard_pending_capture");
}

export async function cancelCapture(): Promise<boolean> {
  return invokeCommand<boolean>("cancel_capture");
}

export async function finalizeCaptureFull(
  operationId: string,
): Promise<PreparedImageMetadata> {
  return invokeCommand<PreparedImageMetadata>("finalize_capture_full", {
    operationId,
  });
}
