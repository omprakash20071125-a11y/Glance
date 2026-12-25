import { beforeEach, describe, expect, it, vi } from "vitest";
import { echo } from "./example";
import { invokeCommand } from "./ipc";

vi.mock("./ipc", () => ({
  invokeCommand: vi.fn(),
}));

const invokeCommandMock = vi.mocked(invokeCommand);

describe("echo service", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("calls the example_echo command with the typed request wrapper", async () => {
    invokeCommandMock.mockResolvedValue({
      message: "hello",
      appName: "Glance",
    });

    const response = await echo("hello");

    expect(invokeCommandMock).toHaveBeenCalledWith("example_echo", {
      request: { message: "hello" },
    });
    expect(response).toEqual({ message: "hello", appName: "Glance" });
  });
});
