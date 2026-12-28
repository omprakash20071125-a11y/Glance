import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  cancelCapture,
  captureMonitor,
  discardPendingCapture,
  finalizeCaptureFull,
  getCaptureState,
  getPendingCapture,
  recaptureMonitor,
} from "./capture";
import { invokeCommand } from "./ipc";

vi.mock("./ipc", () => ({
  invokeCommand: vi.fn(),
}));

const invokeCommandMock = vi.mocked(invokeCommand);

describe("capture service", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("calls capture_monitor", async () => {
    invokeCommandMock.mockResolvedValue({ operationId: "cap_1", status: "pending", monitor: null, width: 1, height: 1, errorMessage: null });
    const res = await captureMonitor();
    expect(invokeCommandMock).toHaveBeenCalledWith("capture_monitor");
    expect(res.status).toBe("pending");
  });

  it("calls recapture_monitor", async () => {
    invokeCommandMock.mockResolvedValue({ operationId: "cap_2", status: "pending", monitor: null, width: 1, height: 1, errorMessage: null });
    const res = await recaptureMonitor();
    expect(invokeCommandMock).toHaveBeenCalledWith("recapture_monitor");
    expect(res.operationId).toBe("cap_2");
  });

  it("calls get_capture_state", async () => {
    invokeCommandMock.mockResolvedValue({ state: "idle", pending: null });
    const res = await getCaptureState();
    expect(invokeCommandMock).toHaveBeenCalledWith("get_capture_state");
    expect(res.state).toBe("idle");
  });

  it("calls get_pending_capture", async () => {
    invokeCommandMock.mockResolvedValue(null);
    const res = await getPendingCapture();
    expect(invokeCommandMock).toHaveBeenCalledWith("get_pending_capture");
    expect(res).toBeNull();
  });

  it("calls discard_pending_capture", async () => {
    invokeCommandMock.mockResolvedValue(true);
    const res = await discardPendingCapture();
    expect(invokeCommandMock).toHaveBeenCalledWith("discard_pending_capture");
    expect(res).toBe(true);
  });

  it("calls cancel_capture", async () => {
    invokeCommandMock.mockResolvedValue(true);
    const res = await cancelCapture();
    expect(invokeCommandMock).toHaveBeenCalledWith("cancel_capture");
    expect(res).toBe(true);
  });

  it("calls finalize_capture_full", async () => {
    invokeCommandMock.mockResolvedValue({ operationId: "cap_1", width: 100, height: 50, format: "png", byteLen: 10 });
    const res = await finalizeCaptureFull("cap_1");
    expect(invokeCommandMock).toHaveBeenCalledWith("finalize_capture_full", { operationId: "cap_1" });
    expect(res.byteLen).toBe(10);
  });
});