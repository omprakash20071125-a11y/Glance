import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach } from "vitest";

// Minimal ResizeObserver mock for jsdom environment
// ResizeObserver is used by PaletteWindow.tsx for dynamic sizing.
if (typeof globalThis.ResizeObserver === "undefined") {
  globalThis.ResizeObserver = class ResizeObserver {
    constructor(callback: ResizeObserverCallback) {
      void callback;
    }

    observe(target: Element, options?: ResizeObserverOptions): void {
      void target;
      void options;
    }

    unobserve(target: Element): void {
      void target;
    }

    disconnect(): void {}
  };
}

afterEach(() => {
  cleanup();
});
