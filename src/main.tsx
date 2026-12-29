import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import PaletteWindow from "./components/PaletteWindow";
import "./index.css";
import "./welcome.css";

function currentWindowLabel(): string {
  if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
    try {
      return getCurrentWindow().label;
    } catch {
      return "main";
    }
  }
  return "main";
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {currentWindowLabel() === "palette" ? <PaletteWindow /> : <App />}
  </React.StrictMode>,
);
