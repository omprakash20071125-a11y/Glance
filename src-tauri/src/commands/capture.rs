use crate::domain::capture::{
    CaptureWorkflowSnapshot, PendingCaptureMetadata, PreparedImageMetadata,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::window_service::CaptureWindow;
use crate::services::window_service::TauriWindowController;
use crate::state::AppState;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

fn main_window_controller(app: &AppHandle) -> Result<TauriWindowController, AppError> {
    let window = app.get_webview_window("main").ok_or_else(|| {
        AppError::new(
            AppErrorCode::CaptureUnavailable,
            "Glance window is unavailable for capture.",
        )
    })?;
    Ok(TauriWindowController::new(window))
}

#[tauri::command]
pub async fn capture_monitor(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PendingCaptureMetadata, AppError> {
    let window: Arc<dyn CaptureWindow> = Arc::new(main_window_controller(&app)?);
    let workflow = state.capture_workflow.clone();
    workflow.start_capture(window).await?;
    workflow
        .get_pending_metadata()?
        .ok_or_else(AppError::internal)
}

#[tauri::command]
pub async fn recapture_monitor(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PendingCaptureMetadata, AppError> {
    let window: Arc<dyn CaptureWindow> = Arc::new(main_window_controller(&app)?);
    state.capture_workflow.recapture(window).await
}

#[tauri::command]
pub fn get_capture_state(state: State<'_, AppState>) -> Result<CaptureWorkflowSnapshot, AppError> {
    state.capture_workflow.snapshot()
}

#[tauri::command]
pub fn get_pending_capture(
    state: State<'_, AppState>,
) -> Result<Option<PendingCaptureMetadata>, AppError> {
    state.capture_workflow.get_pending_metadata()
}

#[tauri::command]
pub fn discard_pending_capture(state: State<'_, AppState>) -> Result<bool, AppError> {
    state.capture_workflow.discard_pending()
}

#[tauri::command]
pub fn cancel_capture(state: State<'_, AppState>) -> Result<bool, AppError> {
    state.capture_workflow.cancel_capture()
}

#[tauri::command]
pub async fn finalize_capture_full(
    operation_id: String,
    state: State<'_, AppState>,
) -> Result<PreparedImageMetadata, AppError> {
    state
        .capture_workflow
        .finalize_capture_full(&operation_id)
        .await
}
