import { invokeCommand } from "./ipc";

export async function showPalette(): Promise<void> {
  await invokeCommand<void>("show_palette");
}

export async function hidePalette(): Promise<void> {
  await invokeCommand<void>("hide_palette");
}

export async function togglePalette(): Promise<void> {
  await invokeCommand<void>("toggle_palette");
}

export async function isPaletteOpen(): Promise<boolean> {
  return invokeCommand<boolean>("is_palette_open");
}

export async function resizePalette(requestedHeightLogical: number): Promise<void> {
  await invokeCommand<void>("resize_palette", {
    requestedHeightLogical,
  });
}
