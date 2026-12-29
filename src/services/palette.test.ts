import { beforeEach, describe, expect, it, vi } from "vitest";
import { hidePalette, isPaletteOpen, showPalette, togglePalette } from "./palette";
import { invokeCommand } from "./ipc";

vi.mock("./ipc", () => ({
  invokeCommand: vi.fn(),
}));

describe("palette service", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("shows the palette", async () => {
    await showPalette();
    expect(invokeCommand).toHaveBeenCalledWith("show_palette");
  });

  it("hides the palette", async () => {
    await hidePalette();
    expect(invokeCommand).toHaveBeenCalledWith("hide_palette");
  });

  it("toggles the palette", async () => {
    await togglePalette();
    expect(invokeCommand).toHaveBeenCalledWith("toggle_palette");
  });

  it("reads palette visibility", async () => {
    vi.mocked(invokeCommand).mockResolvedValueOnce(true);
    await expect(isPaletteOpen()).resolves.toBe(true);
    expect(invokeCommand).toHaveBeenCalledWith("is_palette_open");
  });
});
