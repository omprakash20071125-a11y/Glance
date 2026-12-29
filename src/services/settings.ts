import { invokeCommand } from "./ipc";
import type { AppSettings } from "../types/ipc";

export async function getAppSettings(): Promise<AppSettings> {
  return invokeCommand<AppSettings>("get_app_settings");
}

export async function acknowledgeWelcome(): Promise<AppSettings> {
  return invokeCommand<AppSettings>("acknowledge_welcome");
}

export async function completeSetup(): Promise<AppSettings> {
  return invokeCommand<AppSettings>("complete_setup");
}

export async function checkScreenAccess(): Promise<boolean> {
  return invokeCommand<boolean>("check_screen_access");
}

export async function checkMicrophoneAccess(): Promise<boolean> {
  return invokeCommand<boolean>("check_microphone_access");
}

export async function quitApplication(): Promise<void> {
  return invokeCommand<void>("quit_application");
}
