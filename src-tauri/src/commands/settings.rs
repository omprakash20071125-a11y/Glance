use crate::config::settings::AppSettings;
use crate::errors::AppError;
use crate::state::AppState;
use cpal::traits::HostTrait;
use tauri::{AppHandle, State};

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.app_config.get()
}

#[tauri::command]
pub fn acknowledge_welcome(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.app_config.acknowledge_welcome()
}

#[tauri::command]
pub fn complete_setup(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.app_config.complete_setup()
}

#[tauri::command]
pub fn check_screen_access() -> Result<bool, AppError> {
    match xcap::Monitor::all() {
        Ok(monitors) => Ok(!monitors.is_empty()),
        Err(_) => Ok(false),
    }
}

#[tauri::command]
pub fn check_microphone_access() -> Result<bool, AppError> {
    Ok(cpal::default_host().default_input_device().is_some())
}

#[tauri::command]
pub fn quit_application(app: AppHandle) {
    app.exit(0);
}
