import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";

import { MainExperience } from "./components/MainExperience";
import { SetupScreen } from "./components/SetupScreen";
import { WelcomeScreen } from "./components/WelcomeScreen";
import { GlanceIpcError } from "./services/ipc";
import { showPalette } from "./services/palette";
import {
  acknowledgeWelcome,
  completeSetup,
  getAppSettings,
  quitApplication,
} from "./services/settings";

import "./index.css";
import "./welcome.css";

type Route = "loading" | "welcome" | "setup" | "main";

function actionErrorMessage(caught: unknown, fallback: string): string {
  return caught instanceof GlanceIpcError ? caught.message : fallback;
}

export default function App() {
  const [route, setRoute] = useState<Route>("loading");
  const [error, setError] = useState<string | null>(null);
  const mountedRef = useRef(true);
  const ackInFlightRef = useRef(false);
  const finishInFlightRef = useRef(false);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  useEffect(() => {
    let disposed = false;

    void (async () => {
      try {
        const settings = await getAppSettings();
        if (disposed || !mountedRef.current) return;

        setRoute(
          !settings.welcomeAcknowledged
            ? "welcome"
            : settings.setupCompleted
              ? "main"
              : "setup",
        );
      } catch {
        if (disposed || !mountedRef.current) return;
        setRoute("main");
      }
    })();

    return () => {
      disposed = true;
    };
  }, []);

  useEffect(() => {
    if (route !== "welcome" && route !== "setup") return;

    let disposed = false;
    let unlisten: (() => void) | null = null;

    void (async () => {
      const unsubscribe = await listen("interaction_started", () => {
        if (!disposed && mountedRef.current) {
          setError(null);
          setRoute("main");
        }
      });

      if (disposed) {
        unsubscribe();
        return;
      }

      unlisten = unsubscribe;
    })();

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [route]);

  const handleSetUpGlance = useCallback(async () => {
    if (ackInFlightRef.current) return;
    ackInFlightRef.current = true;
    setError(null);

    try {
      await acknowledgeWelcome();
      if (mountedRef.current) {
        setRoute("setup");
      }
    } catch (caught) {
      if (mountedRef.current) {
        setError(
          actionErrorMessage(
            caught,
            "Glance could not save its local settings.",
          ),
        );
      }
    } finally {
      ackInFlightRef.current = false;
    }
  }, []);

  const handleQuit = useCallback(async () => {
    try {
      await quitApplication();
    } catch (caught) {
      if (mountedRef.current) {
        setError(actionErrorMessage(caught, "Glance could not quit."));
      }
    }
  }, []);

  const handleBack = useCallback(async () => {
    setError(null);
    if (mountedRef.current) {
      setRoute("welcome");
    }
  }, []);

  const handleFinish = useCallback(async () => {
    if (finishInFlightRef.current) return;
    finishInFlightRef.current = true;
    setError(null);

    try {
      await completeSetup();
      await showPalette();
      if (mountedRef.current) {
        setRoute("main");
      }
    } catch (caught) {
      if (mountedRef.current) {
        setError(
          actionErrorMessage(
            caught,
            "Glance could not save its local settings.",
          ),
        );
      }
    } finally {
      finishInFlightRef.current = false;
    }
  }, []);

  if (route === "welcome") {
    return (
      <>
        <WelcomeScreen
          onSetUpGlance={handleSetUpGlance}
          onQuitApplication={handleQuit}
        />
        {error && <p role="alert">{error}</p>}
      </>
    );
  }

  if (route === "setup") {
    return (
      <>
        <SetupScreen onBack={handleBack} onFinish={handleFinish} />
        {error && <p role="alert">{error}</p>}
      </>
    );
  }

  return <MainExperience />;
}
