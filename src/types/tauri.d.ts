declare global {
  interface Window {
    __TAURI_INTERNALS__: any; // eslint-disable-line @typescript-eslint/no-explicit-any
  }
}
