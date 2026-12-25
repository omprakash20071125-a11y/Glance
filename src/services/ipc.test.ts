import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { GlanceIpcError, invokeCommand, parseIpcError } from "./ipc";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe("parseIpcError", () => {
  it("preserves structured Rust error payloads", () => {
    const parsed = parseIpcError({
      code: "invalid_input",
      message: "Message must not be empty.",
    });

    expect(parsed).toBeInstanceOf(GlanceIpcError);
    expect(parsed.code).toBe("invalid_input");
    expect(parsed.message).toBe("Message must not be empty.");
  });

  it("falls back safely for string errors", () => {
    const parsed = parseIpcError("/Users/secret/file.rs:42 panicked");

    expect(parsed.code).toBe("internal");
    expect(parsed.message).toBe("An unexpected error occurred. Please try again.");
    expect(parsed.message).not.toContain("/Users/secret");
  });

  it("falls back safely for unknown and malformed errors", () => {
    for (const input of [null, undefined, 42, {}, { code: "unknown_code", message: "x" }, { code: "invalid_input", message: "" }]) {
      const parsed = parseIpcError(input);

      expect(parsed.code).toBe("internal");
      expect(parsed.message).toBe("An unexpected error occurred. Please try again.");
    }
  });
});

describe("invokeCommand", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("returns a typed successful response", async () => {
    invokeMock.mockResolvedValue({ message: "hello", appName: "Glance" });

    const result = await invokeCommand<{ message: string; appName: string }>(
      "example_echo",
      { request: { message: "hello" } },
    );

    expect(invokeMock).toHaveBeenCalledWith("example_echo", {
      request: { message: "hello" },
    });
    expect(result).toEqual({ message: "hello", appName: "Glance" });
  });

  it("normalizes structured invoke rejections", async () => {
    invokeMock.mockRejectedValue({
      code: "invalid_input",
      message: "Message must not be empty.",
    });

    await expect(invokeCommand("example_echo", {})).rejects.toMatchObject({
      name: "GlanceIpcError",
      code: "invalid_input",
      message: "Message must not be empty.",
    });
  });

  it("normalizes unknown invoke rejections to safe errors", async () => {
    invokeMock.mockRejectedValue("internal panic details");

    await expect(invokeCommand("example_echo", {})).rejects.toMatchObject({
      name: "GlanceIpcError",
      code: "internal",
      message: "An unexpected error occurred. Please try again.",
    });
  });
});
