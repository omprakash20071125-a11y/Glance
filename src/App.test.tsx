import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import App from "./App";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const invokeMock = vi.mocked(invoke);

describe("App scaffold", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("renders the Glance heading and scaffold status", () => {
    render(<App />);

    expect(
      screen.getByRole("heading", { level: 1, name: "Glance" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("THIS APP CAPTURES THE SCREENSHOT"),
    ).toBeInTheDocument();
  });

  it("displays a successful typed IPC response", async () => {
    invokeMock.mockResolvedValue({ message: "hello", appName: "Glance" });

    render(<App />);
    fireEvent.change(screen.getByLabelText("IPC test message"), {
      target: { value: "hello" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Test IPC" }));

    expect(await screen.findByRole("status")).toHaveTextContent(
      "Glance: hello",
    );
    expect(invokeMock).toHaveBeenCalledWith("example_echo", {
      request: { message: "hello" },
    });
  });

  it("displays a safe structured IPC error", async () => {
    invokeMock.mockRejectedValue({
      code: "invalid_input",
      message: "Message must not be empty.",
    });

    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Test IPC" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "invalid_input: Message must not be empty.",
    );
  });

  it("displays a safe fallback for unknown IPC errors", async () => {
    invokeMock.mockRejectedValue("raw internal details");

    render(<App />);
    fireEvent.click(screen.getByRole("button", { name: "Test IPC" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "internal: An unexpected error occurred. Please try again.",
    );
    expect(alert).not.toHaveTextContent("raw internal details");
  });
});
