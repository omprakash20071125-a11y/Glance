import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MockInstance } from "vitest";

// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";

import { WelcomeScreen } from "./WelcomeScreen";
import { GlanceIpcError } from "../services/ipc";

const serviceSpies = vi.hoisted(() => ({
  startInteraction: vi.fn(),
  stopRecording: vi.fn(),
  cancelInteraction: vi.fn(),
  captureMonitor: vi.fn(),
  recaptureMonitor: vi.fn(),
}));

vi.mock("../services/interaction", () => ({
  startInteraction: serviceSpies.startInteraction,
  stopRecording: serviceSpies.stopRecording,
  cancelInteraction: serviceSpies.cancelInteraction,
}));

vi.mock("../services/capture", () => ({
  captureMonitor: serviceSpies.captureMonitor,
  recaptureMonitor: serviceSpies.recaptureMonitor,
}));

const LEFT_BODY =
  "Reads your active desktop window to answer spoken questions about what you are looking at—not a generic chatbot.";
const RIGHT_BODY =
  "Runs locally on macOS, Windows, and Linux. Zero cloud uploads, zero accounts, complete privacy.";
const RESPONSE_TEXT =
  "Summon on any OS desktop. The palette expands when the answer arrives.";

function renderWelcome(
  overrides: Partial<{
    onSetUpGlance: () => Promise<void>;
    onQuitApplication: () => Promise<void>;
  }> = {},
) {
  const props = {
    onSetUpGlance: overrides.onSetUpGlance ?? vi.fn().mockResolvedValue(undefined),
    onQuitApplication:
      overrides.onQuitApplication ?? vi.fn().mockResolvedValue(undefined),
  };
  return { ...render(<WelcomeScreen {...props} />), props };
}

describe("WelcomeScreen", () => {
  let getUserMediaSpy: ReturnType<typeof vi.fn>;
  let openSpy: MockInstance<typeof window.open>;
  let fetchSpy: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    vi.clearAllMocks();

    getUserMediaSpy = vi.fn().mockRejectedValue(new Error("not allowed"));
    Object.defineProperty(navigator, "mediaDevices", {
      configurable: true,
      value: { getUserMedia: getUserMediaSpy },
    });

    openSpy = vi.spyOn(window, "open").mockImplementation(() => null);

    fetchSpy = vi.fn();
    vi.stubGlobal("fetch", fetchSpy);
  });

  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("renders all exact spec copy, roles, labels, and tab order", () => {
    const { container } = renderWelcome();

    expect(
      screen.getByRole("heading", { level: 1, name: "GLANCE" }),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Private On-Device Screen Assistant"),
    ).toBeInTheDocument();

    expect(
      screen.getByRole("heading", { level: 2, name: "Sees Your Screen" }),
    ).toBeInTheDocument();
    expect(screen.getByText("Screen-Aware")).toBeInTheDocument();
    expect(screen.getByText(LEFT_BODY)).toBeInTheDocument();

    expect(
      screen.getByRole("heading", { level: 2, name: "Complete Privacy" }),
    ).toBeInTheDocument();
    expect(screen.getByText("100% Local on Device")).toBeInTheDocument();
    expect(screen.getByText(RIGHT_BODY)).toBeInTheDocument();

    const palette = screen.getByRole("region", {
      name: "Glance Voice Palette Preview",
    });
    expect(within(palette).getByText("Hey Glance")).toBeInTheDocument();

    const status = screen.getByText("Listening locally...");
    expect(status).toHaveAttribute("aria-live", "polite");

    const kbd = screen.getByText("⌘ / Ctrl + Shift + S");
    expect(kbd.tagName).toBe("KBD");
    expect(screen.getByText(RESPONSE_TEXT)).toBeInTheDocument();

    expect(screen.getByText("macOS · Windows · Linux · 100% Local")).toBeInTheDocument();

    const buttons = Array.from(container.querySelectorAll("button"));
    expect(
      buttons.map(
        (button) =>
          button.getAttribute("aria-label") ??
          Array.from(button.childNodes)
            .filter(
              (node) =>
                !(
                  node instanceof Element &&
                  node.classList.contains("welcome-icon")
                ),
            )
            .map((node) => node.textContent)
            .join("")
            .trim(),
      ),
    ).toEqual([
      "Toggle microphone",
      "Set Up Glance",
      "Preview Desktop Palette",
      "Stop Glance",
    ]);
    for (const button of buttons) {
      expect(button.tagName).toBe("BUTTON");
      expect(button).toHaveAttribute("type", "button");
      expect(button.tabIndex).toBe(0);
    }

    expect(screen.getByRole("button", { name: "Set Up Glance" })).not.toHaveAttribute(
      "href",
    );
    expect(
      screen.getByRole("button", { name: "Preview Desktop Palette" }),
    ).not.toHaveAttribute("href");

    const glowLayer = container.querySelector(".welcome-glow-layer");
    expect(glowLayer).toHaveAttribute("aria-hidden", "true");
    for (const icon of container.querySelectorAll(".welcome-icon")) {
      expect(icon).toHaveAttribute("aria-hidden", "true");
    }
    expect(container.querySelector(".welcome-waveform")).toHaveAttribute(
      "aria-hidden",
      "true",
    );
    expect(container.querySelectorAll(".welcome-wave-bar")).toHaveLength(6);
    expect(container.querySelectorAll(".welcome-wave-dot")).toHaveLength(3);
  });

  it("toggles only palette preview state and follows section 10 fixes", () => {
    renderWelcome();
    const micButton = screen.getByRole("button", { name: "Toggle microphone" });
    const waveform = document.querySelector(".welcome-waveform")!;
    const leftSubtitle = screen.getByText("Screen-Aware");
    const rightSubtitle = screen.getByText("100% Local on Device");

    expect(micButton).toHaveAttribute("aria-pressed", "true");
    expect(waveform).toHaveAttribute("data-state", "listening");

    fireEvent.click(micButton);

    expect(micButton).toHaveAttribute("aria-pressed", "false");
    const mutedStatus = screen.getByText("Tap mic to resume");
    expect(mutedStatus).toHaveAttribute("aria-live", "polite");
    expect(waveform).toHaveAttribute("data-state", "muted");
    expect(document.querySelector(".welcome-mic-icon")).toHaveAttribute(
      "data-icon",
      "mic_off",
    );
    expect(leftSubtitle.textContent).toBe("Screen-Aware");
    expect(rightSubtitle.textContent).toBe("100% Local on Device");
    expect(screen.queryByText("Muted")).not.toBeInTheDocument();
    expect(screen.queryByText("Listening Ready")).not.toBeInTheDocument();

    fireEvent.click(micButton);

    expect(micButton).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("Listening locally...")).toHaveAttribute(
      "aria-live",
      "polite",
    );
    expect(screen.queryByText("Listening to voice...")).not.toBeInTheDocument();
    expect(waveform).toHaveAttribute("data-state", "listening");
    expect(document.querySelector(".welcome-mic-icon")).toHaveAttribute(
      "data-icon",
      "mic",
    );
    expect(leftSubtitle.textContent).toBe("Screen-Aware");
    expect(rightSubtitle.textContent).toBe("100% Local on Device");
  });

  it("opens an in-window preview dialog, traps focus, closes on Escape, and restores focus", () => {
    renderWelcome();
    const previewPill = screen.getByRole("button", {
      name: "Preview Desktop Palette",
    });

    previewPill.focus();
    fireEvent.click(previewPill);

    const dialog = screen.getByRole("dialog");
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(dialog).toHaveAccessibleDescription(
      expect.stringMatching(/inside this Glance window/i),
    );
    expect(dialog.textContent).toMatch(/not an independent desktop window/i);
    expect(openSpy).not.toHaveBeenCalled();

    // Background is hidden from assistive tech and inert while modal is open.
    expect(screen.getAllByRole("button", { name: "Toggle microphone" })).toHaveLength(1);
    expect(screen.getAllByRole("button", { name: "Toggle microphone" })[0]).toBe(
      within(dialog).getByRole("button", { name: "Toggle microphone" }),
    );

    const closeButton = within(dialog).getByRole("button", {
      name: "Close preview",
    });
    const dialogMic = within(dialog).getByRole("button", {
      name: "Toggle microphone",
    });
    expect(closeButton).toHaveFocus();

    // Shift+Tab on first wraps to last.
    fireEvent.keyDown(closeButton, { key: "Tab", shiftKey: true });
    expect(dialogMic).toHaveFocus();

    // Tab on last wraps to first.
    fireEvent.keyDown(dialogMic, { key: "Tab" });
    expect(closeButton).toHaveFocus();

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(previewPill).toHaveFocus();

    // Close button path also restores focus and never opens a window.
    fireEvent.click(previewPill);
    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", {
        name: "Close preview",
      }),
    );
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(previewPill).toHaveFocus();
    expect(openSpy).not.toHaveBeenCalled();
  });

  it("never starts recording, capture, IPC, or network requests from preview or mic controls", async () => {
    const { props } = renderWelcome();
    const mic = screen.getByRole("button", { name: "Toggle microphone" });

    fireEvent.click(mic);
    fireEvent.click(mic);
    fireEvent.click(mic);

    fireEvent.click(screen.getByRole("button", { name: "Preview Desktop Palette" }));
    const dialog = screen.getByRole("dialog");
    fireEvent.click(
      within(dialog).getByRole("button", { name: "Toggle microphone" }),
    );
    fireEvent.click(
      within(dialog).getByRole("button", { name: "Close preview" }),
    );

    await act(async () => {
      await Promise.resolve();
    });

    expect(serviceSpies.startInteraction).not.toHaveBeenCalled();
    expect(serviceSpies.stopRecording).not.toHaveBeenCalled();
    expect(serviceSpies.cancelInteraction).not.toHaveBeenCalled();
    expect(serviceSpies.captureMonitor).not.toHaveBeenCalled();
    expect(serviceSpies.recaptureMonitor).not.toHaveBeenCalled();
    expect(getUserMediaSpy).not.toHaveBeenCalled();
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(props.onSetUpGlance).not.toHaveBeenCalled();
    expect(props.onQuitApplication).not.toHaveBeenCalled();
  });

  it("invokes Set Up Glance handler, blocks double submit, and supports retry after failure", async () => {
    let rejectFirst!: (reason: unknown) => void;
    const onSetUpGlance = vi
      .fn()
      .mockImplementationOnce(
        () =>
          new Promise<void>((_resolve, reject) => {
            rejectFirst = reject;
          }),
      )
      .mockResolvedValueOnce(undefined);

    renderWelcome({ onSetUpGlance });
    const button = screen.getByRole("button", { name: "Set Up Glance" });

    fireEvent.click(button);
    fireEvent.click(button);
    expect(onSetUpGlance).toHaveBeenCalledTimes(1);

    await act(async () => {
      rejectFirst(
        new GlanceIpcError({
          code: "internal",
          message: "Glance could not save its local settings.",
        }),
      );
    });

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Glance could not save its local settings.",
    );
    expect(
      screen.getByRole("button", { name: "Set Up Glance" }),
    ).toBeInTheDocument();

    fireEvent.click(button);
    await waitFor(() => {
      expect(onSetUpGlance).toHaveBeenCalledTimes(2);
    });
    await waitFor(() => {
      expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    });
  });

  it("sanitizes unexpected Set Up Glance errors and never leaks raw details", async () => {
    const onSetUpGlance = vi
      .fn()
      .mockRejectedValueOnce(new Error("EACCES /Users/private/settings.json"));

    renderWelcome({ onSetUpGlance });
    fireEvent.click(screen.getByRole("button", { name: "Set Up Glance" }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "Glance could not save your settings. Please try again.",
    );
    expect(alert).not.toHaveTextContent("/Users/private");
  });

  it("wires Stop Glance to the real quit handler with safe error feedback", async () => {
    const onQuitApplication = vi.fn().mockResolvedValueOnce(undefined);
    renderWelcome({ onQuitApplication });

    const stopButton = screen.getByRole("button", { name: "Stop Glance" });
    fireEvent.click(stopButton);

    await waitFor(() => {
      expect(onQuitApplication).toHaveBeenCalledTimes(1);
    });

    onQuitApplication.mockRejectedValueOnce(new Error("raw path /etc/secret"));
    fireEvent.click(stopButton);

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(
      "Glance could not quit cleanly. Please try again.",
    );
    expect(alert).not.toHaveTextContent("/etc/secret");
    expect(onQuitApplication).toHaveBeenCalledTimes(2);
  });

  it("ships self-hosted fonts, spec motion, responsive rules, and reduced motion in CSS", () => {
    const welcomeCss = readFileSync("src/welcome.css", "utf8") as string;
    expect(welcomeCss).toContain("@keyframes wavePulse");
    expect(welcomeCss).toContain("animation: wavePulse 1.35s ease-in-out infinite");
    expect(welcomeCss).toContain("@media (prefers-reduced-motion: reduce)");
    expect(welcomeCss).toMatch(
      /@media \(prefers-reduced-motion: reduce\)[\s\S]*\.welcome-screen \.welcome-wave-bar \{[\s\S]*animation: none !important;/,
    );
    expect(welcomeCss).toContain("outline: 2px solid #00668A");
    expect(welcomeCss).toContain("outline-offset: 2px");
    expect(welcomeCss).toContain("@media (max-width: 1023px)");
    expect(welcomeCss).toContain("@media (max-width: 767px)");
    expect(welcomeCss).toContain("@media (max-width: 479px)");
    expect(welcomeCss).toContain('font-family: "Hubot Sans"');
    expect(welcomeCss).toContain('font-family: "Commissioner"');
    expect(welcomeCss).toContain('font-family: "Reddit Mono"');
    expect(welcomeCss).toContain('font-family: "Material Symbols Outlined"');
    expect(welcomeCss).toContain("./assets/fonts/hubot-sans-latin-500-700.woff2");
    expect(welcomeCss).toContain("./assets/fonts/commissioner-latin-400-600.woff2");
    expect(welcomeCss).toContain("./assets/fonts/reddit-mono-latin-500.woff2");
    expect(welcomeCss).toContain("./assets/fonts/material-symbols-outlined.woff2");
    expect(welcomeCss).not.toContain("http://");
    expect(welcomeCss).not.toContain("https://");
  });
});
