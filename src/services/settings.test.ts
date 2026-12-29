import { beforeEach, describe, expect, it, vi } from "vitest";
import {
  acknowledgeWelcome,
  checkMicrophoneAccess,
  checkScreenAccess,
  getAppSettings,
  quitApplication,
} from "./settings";
import { invokeCommand } from "./ipc";

vi.mock("./ipc", () => ({
  invokeCommand: vi.fn(),
}));

const invokeCommandMock = vi.mocked(invokeCommand);

describe("settings service", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("calls get_app_settings and returns typed settings", async () => {
    invokeCommandMock.mockResolvedValue({
      welcomeAcknowledged: false,
      setupCompleted: true,
    });

    const settings = await getAppSettings();

    expect(invokeCommandMock).toHaveBeenCalledWith("get_app_settings");
    expect(settings).toEqual({
      welcomeAcknowledged: false,
      setupCompleted: true,
    });
  });

  it("calls acknowledge_welcome without mutating setup state arguments", async () => {
    invokeCommandMock.mockResolvedValue({
      welcomeAcknowledged: true,
      setupCompleted: false,
    });

    const settings = await acknowledgeWelcome();

    expect(invokeCommandMock).toHaveBeenCalledWith("acknowledge_welcome");
    expect(settings.welcomeAcknowledged).toBe(true);
    expect(settings.setupCompleted).toBe(false);
  });

  it("calls check_screen_access", async () => {
    invokeCommandMock.mockResolvedValue(true);

    const granted = await checkScreenAccess();

    expect(invokeCommandMock).toHaveBeenCalledWith("check_screen_access");
    expect(granted).toBe(true);
  });

  it("calls check_microphone_access", async () => {
    invokeCommandMock.mockResolvedValue(false);

    const granted = await checkMicrophoneAccess();

    expect(invokeCommandMock).toHaveBeenCalledWith("check_microphone_access");
    expect(granted).toBe(false);
  });

  it("calls quit_application", async () => {
    invokeCommandMock.mockResolvedValue(undefined);

    await quitApplication();

    expect(invokeCommandMock).toHaveBeenCalledWith("quit_application");
  });

  it("propagates invokeCommand errors", async () => {
    invokeCommandMock.mockRejectedValue(new Error("read failed"));

    await expect(getAppSettings()).rejects.toThrow("read failed");
  });
});
