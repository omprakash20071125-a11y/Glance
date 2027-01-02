use crate::domain::capture::{
    InteractionAnswerDeltaPayload, InteractionFailedPayload, InteractionScreenshotReadyPayload,
    InteractionSnapshot, InteractionStartedPayload, OllamaStatusPayload, PreparedImageMetadata,
    QuickAskMode, RecordingSnapshot, RecordingStoppedPayload, SubmitQuestionResponse,
    WhisperModelDownloadProgressPayload, WhisperModelState, WhisperModelStatusPayload,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::interaction_workflow_service::{
    InteractionWorkflowService, RecordingEvent, RecordingEventSink, ShortcutAction,
    TranscriptionEvent, TranscriptionEventSink,
};
use crate::services::ocr_service::OcrProvider;
use crate::services::ollama_client::{OllamaClient, OllamaTransport};
use crate::services::whisper_model_manager::WhisperModelEventSink;
use crate::services::window_service::CaptureWindow;
use crate::services::window_service::TauriWindowController;
use crate::state::AppState;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

const EVENT_INTERACTION_STARTED: &str = "interaction_started";
const EVENT_INTERACTION_SCREENSHOT_READY: &str = "interaction_screenshot_ready";
const EVENT_INTERACTION_FAILED: &str = "interaction_failed";
const EVENT_INTERACTION_ANSWER_DELTA: &str = "interaction_answer_delta";
const EVENT_RECORDING_STARTED: &str = "recording_started";
const EVENT_RECORDING_STOPPED: &str = "recording_stopped";
const EVENT_RECORDING_FAILED: &str = "recording_failed";
const EVENT_TRANSCRIPTION_STARTED: &str = "transcription_started";
const EVENT_TRANSCRIPTION_COMPLETED: &str = "transcription_completed";
const EVENT_TRANSCRIPTION_FAILED: &str = "transcription_failed";
const EVENT_WHISPER_MODEL_STATUS: &str = "whisper_model_status";
const EVENT_WHISPER_MODEL_DOWNLOAD_PROGRESS: &str = "whisper_model_download_progress";

struct TauriWhisperModelEventSink {
    app: AppHandle,
}

impl WhisperModelEventSink for TauriWhisperModelEventSink {
    fn on_status(&self, status: &WhisperModelStatusPayload) {
        let _ = self.app.emit(EVENT_WHISPER_MODEL_STATUS, status);
    }

    fn on_progress(&self, progress: &WhisperModelDownloadProgressPayload) {
        let _ = self
            .app
            .emit(EVENT_WHISPER_MODEL_DOWNLOAD_PROGRESS, progress);
    }
}

pub fn install_whisper_model_event_sink(app: &AppHandle, state: &AppState) {
    state
        .whisper_model_manager
        .set_event_sink(Arc::new(TauriWhisperModelEventSink { app: app.clone() }));
}

pub fn emit_whisper_model_status(app: &AppHandle, status: &WhisperModelStatusPayload) {
    let _ = app.emit(EVENT_WHISPER_MODEL_STATUS, status);
}

struct TauriRecordingEventSink {
    app: AppHandle,
}

impl RecordingEventSink for TauriRecordingEventSink {
    fn emit(&self, event: RecordingEvent) {
        match event {
            RecordingEvent::Started(payload) => {
                let _ = self.app.emit(EVENT_RECORDING_STARTED, payload);
            }
            RecordingEvent::Stopped(payload) => {
                let _ = self.app.emit(EVENT_RECORDING_STOPPED, payload);
            }
            RecordingEvent::Failed(payload) => {
                let _ = self.app.emit(EVENT_RECORDING_FAILED, payload);
            }
        }
    }
}

struct TauriTranscriptionEventSink {
    app: AppHandle,
}

impl TranscriptionEventSink for TauriTranscriptionEventSink {
    fn emit(&self, event: TranscriptionEvent) {
        match event {
            TranscriptionEvent::Started(payload) => {
                let _ = self.app.emit(EVENT_TRANSCRIPTION_STARTED, payload);
            }
            TranscriptionEvent::Completed(payload) => {
                let _ = self.app.emit(EVENT_TRANSCRIPTION_COMPLETED, payload);
            }
            TranscriptionEvent::Failed(payload) => {
                let _ = self.app.emit(EVENT_TRANSCRIPTION_FAILED, payload);
            }
        }
    }
}

pub fn install_recording_event_sink(app: &AppHandle, state: &AppState) {
    state
        .interaction_workflow
        .set_recording_event_sink(Arc::new(TauriRecordingEventSink { app: app.clone() }));

    state
        .interaction_workflow
        .set_transcription_event_sink(Arc::new(TauriTranscriptionEventSink { app: app.clone() }));
}

pub fn handle_shortcut_pressed(app: &AppHandle) -> Result<(), AppError> {
    eprintln!("[GLANCE] Global shortcut pressed");

    let state = app.state::<AppState>();

    match state.interaction_workflow.shortcut_action()? {
        ShortcutAction::StartInteraction => {
            if let Ok(true) = super::palette::is_palette_visible(app.clone()) {
                eprintln!("[GLANCE-PALETTE] Palette already visible; hiding it");

                super::palette::hide_palette_internal(app)?;
                return Ok(());
            }

            eprintln!("[GLANCE-PALETTE] Starting new interaction");

            start_interaction_internal(app, &state)?;
        }

        ShortcutAction::CancelPending => {
            eprintln!("[GLANCE] Cancelling pending interaction");
            state.interaction_workflow.cancel_interaction(None)?;
        }

        ShortcutAction::StopRecording => {
            eprintln!("[GLANCE] Stopping recording");
            state.interaction_workflow.stop_recording(None)?;
        }
    }

    Ok(())
}

fn main_window_controller(app: &AppHandle) -> Result<TauriWindowController, AppError> {
    let window = app.get_webview_window("main").ok_or_else(|| {
        AppError::new(
            AppErrorCode::WindowUnavailable,
            "Glance window is unavailable for interaction capture.",
        )
    })?;

    Ok(TauriWindowController::new(window))
}

struct PaletteCaptureWindow {
    main: tauri::WebviewWindow,
    palette: tauri::WebviewWindow,
}

impl PaletteCaptureWindow {
    fn new(app: &AppHandle) -> Result<Self, AppError> {
        let main = app.get_webview_window("main").ok_or_else(|| {
            AppError::new(
                AppErrorCode::WindowUnavailable,
                "Glance window is unavailable for interaction capture.",
            )
        })?;

        let palette = app.get_webview_window("palette").ok_or_else(|| {
            AppError::new(
                AppErrorCode::WindowUnavailable,
                "Glance palette window is unavailable.",
            )
        })?;

        Ok(Self { main, palette })
    }
}

impl CaptureWindow for PaletteCaptureWindow {
    fn hide(&self) -> Result<(), AppError> {
        let main = self.main.clone();
        let palette = self.palette.clone();

        let (tx, rx) = mpsc::sync_channel(1);

        main.clone()
            .run_on_main_thread(move || {
                eprintln!("[GLANCE-PALETTE] capture_hide started");

                let palette_result = palette.hide();

                if let Err(error) = &palette_result {
                    eprintln!("[GLANCE-PALETTE] capture_hide palette.hide failed: {error}");
                }

                let main_result = main.hide();

                if let Err(error) = &main_result {
                    eprintln!("[GLANCE-PALETTE] capture_hide main.hide failed: {error}");
                }

                let result = palette_result.and(main_result);
                let _ = tx.send(result);
            })
            .map_err(|error| {
                eprintln!("[GLANCE-PALETTE] capture_hide dispatch failed: {error}");

                AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance windows could not be hidden before capture.",
                )
            })?;

        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => {
                eprintln!("[GLANCE-PALETTE] capture_hide completed");
                Ok(())
            }

            Ok(Err(error)) => {
                eprintln!("[GLANCE-PALETTE] capture_hide failed: {error}");

                let palette = self.palette.clone();

                let _ = self.main.run_on_main_thread(move || {
                    let _ = palette.set_always_on_top(true);
                    let _ = palette.show();
                    let _ = palette.set_focus();
                });

                Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance windows could not be hidden before capture.",
                ))
            }

            Err(error) => {
                eprintln!("[GLANCE-PALETTE] capture_hide timed out: {error}");

                Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Timed out while hiding Glance windows.",
                ))
            }
        }
    }

    fn show(&self) -> Result<(), AppError> {
        let main = self.main.clone();
        let palette = self.palette.clone();

        let (tx, rx) = mpsc::sync_channel(1);

        main.clone()
            .run_on_main_thread(move || {
                eprintln!("[GLANCE-PALETTE] capture_restore started");

                let result = (|| -> Result<(), String> {
                    if let Err(error) = main.hide() {
                        eprintln!("[GLANCE-PALETTE] main.hide during restore failed: {error}");
                    }

                    let (left, top) =
                        super::palette::position_palette_with_anchor(&palette, 575.0, 48.0, 28.0);

                    eprintln!("[GLANCE-PALETTE] restoring at physical position ({left}, {top})");

                    palette
                        .set_size(tauri::LogicalSize::new(575.0, 180.0))
                        .map_err(|error| format!("palette.set_size failed: {error}"))?;

                    palette
                        .set_position(tauri::PhysicalPosition::new(left, top))
                        .map_err(|error| format!("palette.set_position failed: {error}"))?;

                    palette
                        .set_always_on_top(true)
                        .map_err(|error| format!("palette.set_always_on_top failed: {error}"))?;

                    palette
                        .show()
                        .map_err(|error| format!("palette.show failed: {error}"))?;

                    eprintln!("[GLANCE-PALETTE] palette.show succeeded");

                    match palette.is_visible() {
                        Ok(visible) => {
                            eprintln!("[GLANCE-PALETTE] is_visible after show: {visible}");
                        }
                        Err(error) => {
                            eprintln!("[GLANCE-PALETTE] is_visible failed: {error}");
                        }
                    }

                    match palette.is_minimized() {
                        Ok(minimized) => {
                            eprintln!("[GLANCE-PALETTE] is_minimized: {minimized}");
                        }
                        Err(error) => {
                            eprintln!("[GLANCE-PALETTE] is_minimized failed: {error}");
                        }
                    }

                    match palette.outer_position() {
                        Ok(position) => {
                            eprintln!(
                                "[GLANCE-PALETTE] actual outer position: ({}, {})",
                                position.x, position.y
                            );
                        }
                        Err(error) => {
                            eprintln!("[GLANCE-PALETTE] outer_position failed: {error}");
                        }
                    }

                    match palette.outer_size() {
                        Ok(size) => {
                            eprintln!(
                                "[GLANCE-PALETTE] actual outer size: {}x{}",
                                size.width, size.height
                            );
                        }
                        Err(error) => {
                            eprintln!("[GLANCE-PALETTE] outer_size failed: {error}");
                        }
                    }

                    match palette.is_always_on_top() {
                        Ok(always_on_top) => {
                            eprintln!("[GLANCE-PALETTE] is_always_on_top: {always_on_top}");
                        }
                        Err(error) => {
                            eprintln!("[GLANCE-PALETTE] is_always_on_top failed: {error}");
                        }
                    }

                    if let Err(error) = palette.set_focus() {
                        eprintln!("[GLANCE-PALETTE] palette.set_focus failed: {error}");
                    } else {
                        eprintln!("[GLANCE-PALETTE] palette focused");
                    }

                    Ok(())
                })();

                if let Err(error) = &result {
                    eprintln!("[GLANCE-PALETTE] capture_restore failed: {error}");
                }

                let _ = tx.send(result);
            })
            .map_err(|error| {
                eprintln!("[GLANCE-PALETTE] capture_restore dispatch failed: {error}");

                AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance palette could not be restored after capture.",
                )
            })?;

        match rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => {
                eprintln!("[GLANCE-PALETTE] capture_restore completed");
                Ok(())
            }

            Ok(Err(error)) => {
                eprintln!("[GLANCE-PALETTE] capture_restore returned error: {error}");

                Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance palette could not be restored after capture.",
                ))
            }

            Err(error) => {
                eprintln!("[GLANCE-PALETTE] capture_restore timed out: {error}");

                Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Timed out while restoring Glance palette.",
                ))
            }
        }
    }

    fn focus(&self) -> Result<(), AppError> {
        self.palette.set_focus().map_err(|error| {
            eprintln!("[GLANCE-PALETTE] focus failed: {error}");

            AppError::new(
                AppErrorCode::CaptureUnavailable,
                "Glance palette could not be focused.",
            )
        })
    }
}

fn emit_started(app: &AppHandle, operation_id: &str) -> Result<(), AppError> {
    app.emit(
        EVENT_INTERACTION_STARTED,
        InteractionStartedPayload {
            operation_id: operation_id.to_string(),
        },
    )
    .map_err(|_| AppError::internal())
}

fn emit_screenshot_ready(app: &AppHandle, operation_id: &str, prepared: PreparedImageMetadata) {
    let _ = app.emit(
        EVENT_INTERACTION_SCREENSHOT_READY,
        InteractionScreenshotReadyPayload {
            operation_id: operation_id.to_string(),
            prepared,
        },
    );
}

fn emit_interaction_failed(app: &AppHandle, operation_id: &str, err: &AppError) {
    let _ = app.emit(
        EVENT_INTERACTION_FAILED,
        InteractionFailedPayload {
            operation_id: operation_id.to_string(),
            code: err.code,
            message: err.message.clone(),
        },
    );
}

pub fn start_interaction_internal(app: &AppHandle, state: &AppState) -> Result<String, AppError> {
    let window: Arc<dyn CaptureWindow> = match PaletteCaptureWindow::new(app) {
        Ok(palette_window) => Arc::new(palette_window),
        Err(error) => {
            eprintln!(
                "[GLANCE-PALETTE] Could not create palette capture window: {}",
                error.message
            );

            Arc::new(main_window_controller(app)?)
        }
    };

    let workflow = state.interaction_workflow.clone();
    let workflow_for_started = workflow.clone();
    let app_handle = app.clone();
    let app_for_started = app.clone();

    let operation_id = workflow.start_interaction_with_handler(
        window,
        move |op| {
            if let Ok(snapshot) = workflow_for_started.runtime_snapshot()
                && snapshot.current_operation_id.as_deref() == Some(op.as_str())
            {
                let _ = emit_started(&app_for_started, op);
            }
        },
        move |workflow, op, result, failure_applied| match result {
            Ok(()) => {
                if let Ok(snapshot) = workflow.runtime_snapshot() {
                    let is_active = snapshot.current_operation_id.as_deref() == Some(op.as_str());

                    if is_active
                        && let Some(prepared) = snapshot.prepared
                        && prepared.operation_id == op
                    {
                        emit_screenshot_ready(&app_handle, &op, prepared.metadata());
                    }
                }
            }

            Err(err) => {
                if failure_applied {
                    emit_interaction_failed(&app_handle, &op, &err);
                } else {
                    let _ = workflow;
                }
            }
        },
    )?;

    Ok(operation_id)
}

#[tauri::command]
pub async fn start_interaction(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<InteractionStartedPayload, AppError> {
    let operation_id = start_interaction_internal(&app, &state)?;

    Ok(InteractionStartedPayload { operation_id })
}

#[tauri::command]
pub async fn acknowledge_interaction_ready(
    operation_id: String,
    state: State<'_, AppState>,
) -> Result<PreparedImageMetadata, AppError> {
    let workflow = state.interaction_workflow.clone();
    let snapshot = workflow.snapshot()?;

    if snapshot.operation_id.as_deref() != Some(operation_id.as_str()) {
        return Err(AppError::new(
            AppErrorCode::OperationCancelled,
            "Stale or unknown operation.",
        ));
    }

    snapshot
        .prepared
        .ok_or_else(|| AppError::invalid_input("Screenshot is still being prepared."))
}

#[tauri::command]
pub fn cancel_interaction(
    operation_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state
        .interaction_workflow
        .cancel_interaction(operation_id.as_deref())
}

#[tauri::command]
pub fn get_interaction_state(state: State<'_, AppState>) -> Result<InteractionSnapshot, AppError> {
    state.interaction_workflow.snapshot()
}

#[tauri::command]
pub fn stop_recording(
    operation_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<Option<RecordingStoppedPayload>, AppError> {
    state
        .interaction_workflow
        .stop_recording(operation_id.as_deref())
}

#[tauri::command]
pub fn get_recording_state(state: State<'_, AppState>) -> Result<RecordingSnapshot, AppError> {
    state.interaction_workflow.recording_snapshot()
}

#[tauri::command]
pub fn load_whisper_model(
    model_path: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<WhisperModelStatusPayload, AppError> {
    state
        .transcription_service
        .load_model(Path::new(&model_path))?;

    let status = WhisperModelStatusPayload {
        state: WhisperModelState::Ready,
        message: "Whisper is ready.".to_string(),
        downloaded_bytes: None,
        total_bytes: None,
        progress: None,
    };

    emit_whisper_model_status(&app, &status);

    Ok(status)
}

#[tauri::command]
pub fn get_whisper_model_status(
    state: State<'_, AppState>,
) -> Result<WhisperModelStatusPayload, AppError> {
    Ok(state.whisper_model_status())
}

#[tauri::command]
pub async fn initialize_whisper_model(
    state: State<'_, AppState>,
) -> Result<WhisperModelStatusPayload, AppError> {
    Ok(state.initialize_whisper_model().await)
}

#[cfg(test)]
pub async fn submit_question_with<T: OllamaTransport>(
    workflow: &InteractionWorkflowService,
    client: &OllamaClient<T>,
    operation_id: &str,
    question: &str,
) -> Result<SubmitQuestionResponse, AppError> {
    submit_question_with_stream(
        workflow,
        client,
        operation_id,
        question,
        QuickAskMode::Solve,
        |_| Ok(()),
    )
    .await
}

pub async fn submit_question_with_stream<T, F>(
    workflow: &InteractionWorkflowService,
    client: &OllamaClient<T>,
    operation_id: &str,
    question: &str,
    mode: QuickAskMode,
    on_delta: F,
) -> Result<SubmitQuestionResponse, AppError>
where
    T: OllamaTransport,
    F: FnMut(String) -> Result<(), crate::services::ollama_client::OllamaClientError> + Send,
{
    submit_question_with_stream_with_ocr(
        workflow,
        client,
        Arc::new(crate::services::ocr_service::NoopOcrProvider),
        operation_id,
        question,
        mode,
        on_delta,
    )
    .await
}

pub async fn submit_question_with_stream_with_ocr<T, F>(
    workflow: &InteractionWorkflowService,
    client: &OllamaClient<T>,
    ocr_service: Arc<dyn OcrProvider>,
    operation_id: &str,
    question: &str,
    mode: QuickAskMode,
    mut on_delta: F,
) -> Result<SubmitQuestionResponse, AppError>
where
    T: OllamaTransport,
    F: FnMut(String) -> Result<(), crate::services::ollama_client::OllamaClientError> + Send,
{
    let trimmed = question.trim();

    if trimmed.is_empty() {
        return Err(AppError::invalid_input("Question cannot be empty."));
    }

    let prepared = workflow.claim_submission_and_take_prepared(operation_id)?;

    if !workflow.is_submission_still_active(operation_id)? {
        return Err(AppError::new(
            AppErrorCode::OperationCancelled,
            "The interaction was cancelled or replaced.",
        ));
    }

    let png_bytes = prepared.bytes.clone();
    let ocr_service_for_task = ocr_service.clone();
    let ocr =
        match tokio::task::spawn_blocking(move || ocr_service_for_task.recognize_png(&png_bytes))
            .await
        {
            Ok(Ok(result)) if !result.is_empty() => Some(result),
            Ok(_) => None,
            Err(_) => None,
        };

    if !workflow.is_submission_still_active(operation_id)? {
        return Err(AppError::new(
            AppErrorCode::OperationCancelled,
            "The interaction was cancelled or replaced.",
        ));
    }

    let answer = match client
        .ask_with_image_stream_with_ocr(trimmed, &prepared.bytes, mode, ocr.as_ref(), |delta| {
            match workflow.is_submission_still_active(operation_id) {
                Ok(true) => on_delta(delta),
                Ok(false) | Err(_) => {
                    Err(crate::services::ollama_client::OllamaClientError::Cancelled)
                }
            }
        })
        .await
    {
        Ok(answer) => answer,
        Err(err) => {
            workflow.release_submission_claim(operation_id);
            return Err(err.into());
        }
    };

    if !workflow.is_submission_still_active(operation_id)? {
        return Err(AppError::new(
            AppErrorCode::OperationCancelled,
            "The interaction was cancelled or replaced.",
        ));
    }

    Ok(SubmitQuestionResponse {
        operation_id: operation_id.to_string(),
        answer,
    })
}

#[tauri::command]
pub async fn submit_interaction_question(
    app: AppHandle,
    operation_id: String,
    question: String,
    mode: QuickAskMode,
    state: State<'_, AppState>,
) -> Result<SubmitQuestionResponse, AppError> {
    let workflow = state.interaction_workflow.clone();
    let client = state.ollama_client.clone();
    let ocr_service = state.ocr_service.clone();
    let op_for_emit = operation_id.clone();
    let app_for_emit = app.clone();

    submit_question_with_stream_with_ocr(
        &workflow,
        &client,
        ocr_service,
        &operation_id,
        &question,
        mode,
        |delta| {
            let _ = app_for_emit.emit(
                EVENT_INTERACTION_ANSWER_DELTA,
                InteractionAnswerDeltaPayload {
                    operation_id: op_for_emit.clone(),
                    delta,
                },
            );
            Ok(())
        },
    )
    .await
}

#[tauri::command]
pub async fn get_ollama_status(
    state: State<'_, AppState>,
) -> Result<OllamaStatusPayload, AppError> {
    let client = state.ollama_client.clone();

    client.check_connection().await.map_err(AppError::from)?;

    let model_available = client.is_model_available().await.map_err(AppError::from)?;

    Ok(OllamaStatusPayload {
        reachable: true,
        model_available,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::capture::{CapturedImage, MonitorMetadata};
    use crate::domain::capture::{OcrError, OcrLine, OcrNormalizedRect, OcrResult};
    use crate::services::audio_service::{AudioService, FakeCaptureBackend, RecordingPolicy};
    use crate::services::capture_service::{
        CaptureBackend, CaptureService, CursorPositionProvider,
    };
    use crate::services::capture_workflow_service::CaptureWorkflowService;
    use crate::services::ocr_service::OcrProvider;
    use crate::services::ollama_client::{OllamaClientError, OllamaConfig, TransportResponse};
    use crate::state::app_state::CaptureRuntimeState;
    use serde_json::{Value, json};
    use std::sync::{Condvar, Mutex};

    type Signal = Arc<(Mutex<bool>, Condvar)>;

    #[derive(Clone)]
    struct NoopBackend;

    impl CaptureBackend for NoopBackend {
        fn list_monitors(&self) -> Result<Vec<MonitorMetadata>, AppError> {
            Ok(vec![])
        }

        fn capture_monitor(&self, _monitor: &MonitorMetadata) -> Result<CapturedImage, AppError> {
            Err(AppError::internal())
        }
    }

    #[derive(Clone)]
    struct NoopCursor;

    impl CursorPositionProvider for NoopCursor {
        fn cursor_position(&self) -> Option<(i32, i32)> {
            None
        }
    }

    fn make_workflow() -> InteractionWorkflowService {
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));

        let capture_service = CaptureService::new(Arc::new(NoopBackend), runtime.clone());

        let workflow = Arc::new(CaptureWorkflowService::new(
            capture_service,
            runtime.clone(),
            Arc::new(NoopCursor),
        ));

        let audio = AudioService::new(
            RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FakeCaptureBackend::new())),
        );

        InteractionWorkflowService::new(runtime, workflow, Arc::new(Mutex::new(audio)))
    }

    #[derive(Clone)]
    struct TestTransport {
        response: Result<Value, OllamaClientError>,
        stream_events: Option<Result<Vec<Value>, OllamaClientError>>,
        gate: Option<Signal>,
        entered: Option<Signal>,
        posts: Arc<Mutex<Vec<Value>>>,
    }

    struct TestOcrProvider {
        result: Mutex<Result<OcrResult, OcrError>>,
        calls: Mutex<Vec<Vec<u8>>>,
        gate: Option<Signal>,
        entered: Option<Signal>,
    }

    impl TestOcrProvider {
        fn ok(text: &str) -> Self {
            Self {
                result: Mutex::new(Ok(OcrResult {
                    lines: vec![OcrLine::new(
                        text,
                        0.99,
                        OcrNormalizedRect::new(0.0, 0.0, 1.0, 0.1),
                    )],
                })),
                calls: Mutex::new(Vec::new()),
                gate: None,
                entered: None,
            }
        }

        fn empty() -> Self {
            Self {
                result: Mutex::new(Ok(OcrResult { lines: vec![] })),
                calls: Mutex::new(Vec::new()),
                gate: None,
                entered: None,
            }
        }

        fn failing(err: OcrError) -> Self {
            Self {
                result: Mutex::new(Err(err)),
                calls: Mutex::new(Vec::new()),
                gate: None,
                entered: None,
            }
        }

        fn gated(text: &str) -> (Arc<Self>, Signal, Signal) {
            let gate = Arc::new((Mutex::new(false), Condvar::new()));
            let entered = Arc::new((Mutex::new(false), Condvar::new()));
            let provider = Arc::new(Self {
                result: Mutex::new(Ok(OcrResult {
                    lines: vec![OcrLine::new(
                        text,
                        0.99,
                        OcrNormalizedRect::new(0.0, 0.0, 1.0, 0.1),
                    )],
                })),
                calls: Mutex::new(Vec::new()),
                gate: Some(gate.clone()),
                entered: Some(entered.clone()),
            });
            (provider, gate, entered)
        }
    }

    impl OcrProvider for TestOcrProvider {
        fn recognize_png(&self, png_bytes: &[u8]) -> Result<OcrResult, OcrError> {
            self.calls.lock().unwrap().push(png_bytes.to_vec());

            if let Some(entered) = &self.entered {
                let (lock, cvar) = &**entered;
                *lock.lock().unwrap() = true;
                cvar.notify_all();
            }

            if let Some(gate) = &self.gate {
                let (lock, cvar) = &**gate;
                let mut released = lock.lock().unwrap();
                while !*released {
                    released = cvar.wait(released).unwrap();
                }
            }

            match &*self.result.lock().unwrap() {
                Ok(result) => Ok(result.clone()),
                Err(OcrError::Unavailable) => Err(OcrError::Unavailable),
                Err(OcrError::InvalidImage) => Err(OcrError::InvalidImage),
                Err(OcrError::RecognitionFailed) => Err(OcrError::RecognitionFailed),
            }
        }
    }

    impl TestTransport {
        fn ok(answer: &str) -> Self {
            Self {
                response: Ok(json!({ "message": { "content": answer } })),
                stream_events: None,
                gate: None,
                entered: None,
                posts: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn failing(error: OllamaClientError) -> Self {
            Self {
                response: Err(error.clone()),
                stream_events: Some(Err(error)),
                gate: None,
                entered: None,
                posts: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn stream(events: Vec<Value>) -> Self {
            Self {
                response: Ok(json!({})),
                stream_events: Some(Ok(events)),
                gate: None,
                entered: None,
                posts: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn gated(answer: &str) -> (Self, Signal, Signal) {
            let gate = Arc::new((Mutex::new(false), Condvar::new()));
            let entered = Arc::new((Mutex::new(false), Condvar::new()));

            let transport = Self {
                response: Ok(json!({ "message": { "content": answer } })),
                stream_events: None,
                gate: Some(gate.clone()),
                entered: Some(entered.clone()),
                posts: Arc::new(Mutex::new(Vec::new())),
            };

            (transport, gate, entered)
        }
    }

    impl OllamaTransport for TestTransport {
        async fn post_json(
            &self,
            _url: String,
            body: Value,
        ) -> Result<TransportResponse, OllamaClientError> {
            self.posts.lock().unwrap().push(body);

            if let Some(entered) = &self.entered {
                let (lock, cvar) = &**entered;
                *lock.lock().unwrap() = true;
                cvar.notify_all();
            }

            if let Some(gate) = &self.gate {
                let (lock, cvar) = &**gate;
                let mut released = lock.lock().unwrap();

                while !*released {
                    released = cvar.wait(released).unwrap();
                }
            }

            self.response.clone().map(|body| TransportResponse { body })
        }

        async fn post_json_stream(
            &self,
            _url: String,
            body: Value,
            on_event: &mut (dyn FnMut(Value) -> Result<(), OllamaClientError> + Send),
        ) -> Result<(), OllamaClientError> {
            self.posts.lock().unwrap().push(body);

            if let Some(entered) = &self.entered {
                let (lock, cvar) = &**entered;
                *lock.lock().unwrap() = true;
                cvar.notify_all();
            }

            if let Some(gate) = &self.gate {
                let (lock, cvar) = &**gate;
                let mut released = lock.lock().unwrap();

                while !*released {
                    released = cvar.wait(released).unwrap();
                }
            }

            if let Some(events) = self.stream_events.clone() {
                for event in events? {
                    on_event(event)?;
                }
                return Ok(());
            }

            let response = self.response.clone()?;
            on_event(response)
        }

        async fn get_json(&self, _url: String) -> Result<TransportResponse, OllamaClientError> {
            unreachable!("command tests do not call /api/tags")
        }
    }

    #[test]
    fn submit_question_with_sends_prepared_screenshot_and_returns_answer() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();
            let png = vec![0x89, b'P', b'N', b'G', 7, 8, 9];

            workflow
                .set_stopped_with_prepared("cap_1", png.clone())
                .unwrap();

            let transport = TestTransport::ok("The screen shows a code editor.");

            let client = OllamaClient::new(OllamaConfig::default(), transport.clone());

            let response = submit_question_with(&workflow, &client, "cap_1", "  What is shown?  ")
                .await
                .unwrap();

            assert_eq!(response.operation_id, "cap_1");
            assert_eq!(response.answer, "The screen shows a code editor.");
            assert_eq!(transport.posts.lock().unwrap().len(), 1);

            assert_eq!(
                base64::Engine::decode(
                    &base64::engine::general_purpose::STANDARD,
                    transport.posts.lock().unwrap()[0]["messages"][0]["images"][0]
                        .as_str()
                        .unwrap()
                )
                .unwrap(),
                png
            );

            assert!(workflow.is_submission_still_active("cap_1").unwrap());

            assert!(
                workflow
                    .claim_submission_and_take_prepared("cap_1")
                    .is_err()
            );
        });
    }

    #[test]
    fn submit_question_response_serializes_to_camel_case() {
        let response = SubmitQuestionResponse {
            operation_id: "cap_1".to_string(),
            answer: "A diagram.".to_string(),
        };

        assert_eq!(
            serde_json::to_value(response).unwrap(),
            json!({ "operationId": "cap_1", "answer": "A diagram." })
        );
    }

    #[test]
    fn submit_question_with_rejects_empty_question_without_claim() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();

            workflow
                .set_stopped_with_prepared("cap_1", vec![1])
                .unwrap();

            let client = OllamaClient::new(OllamaConfig::default(), TestTransport::ok("unused"));

            let err = submit_question_with(&workflow, &client, "cap_1", "   ")
                .await
                .unwrap_err();

            assert_eq!(err.code, AppErrorCode::InvalidInput);

            assert!(workflow.claim_submission_and_take_prepared("cap_1").is_ok());
        });
    }

    #[test]
    fn submit_question_with_releases_claim_after_failed_request() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();

            workflow
                .set_stopped_with_prepared("cap_1", vec![1])
                .unwrap();

            let client = OllamaClient::new(
                OllamaConfig::default(),
                TestTransport::failing(OllamaClientError::Connection),
            );

            let err = submit_question_with(&workflow, &client, "cap_1", "question")
                .await
                .unwrap_err();

            assert_eq!(err.code, AppErrorCode::OllamaUnavailable);

            assert!(workflow.claim_submission_and_take_prepared("cap_1").is_ok());
        });
    }

    #[test]
    fn submit_question_with_rejects_stale_operation() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();

            workflow
                .set_stopped_with_prepared("cap_1", vec![1])
                .unwrap();

            let client = OllamaClient::new(OllamaConfig::default(), TestTransport::ok("unused"));

            let err = submit_question_with(&workflow, &client, "cap_2", "question")
                .await
                .unwrap_err();

            assert_eq!(err.code, AppErrorCode::OperationCancelled);
        });
    }

    #[test]
    fn submit_question_with_discards_answer_when_cancelled_during_inference() {
        let workflow = make_workflow();

        workflow
            .set_stopped_with_prepared("cap_1", vec![1, 2, 3])
            .unwrap();

        let (transport, gate, entered) = TestTransport::gated("should not be shown");

        let client = OllamaClient::new(OllamaConfig::default(), transport);

        let workflow_for_submit = workflow.clone();

        let handle = std::thread::spawn(move || {
            tauri::async_runtime::block_on(submit_question_with(
                &workflow_for_submit,
                &client,
                "cap_1",
                "question",
            ))
        });

        let (lock, cvar) = &*entered;
        let mut has_entered = lock.lock().unwrap();

        while !*has_entered {
            has_entered = cvar.wait(has_entered).unwrap();
        }

        drop(has_entered);

        workflow.cancel_interaction(Some("cap_1")).unwrap();

        let (lock, cvar) = &*gate;
        *lock.lock().unwrap() = true;
        cvar.notify_all();

        let result = handle.join().unwrap();

        assert_eq!(result.unwrap_err().code, AppErrorCode::OperationCancelled);
    }

    #[test]
    fn submit_question_with_discards_answer_when_new_interaction_replaces_old_one() {
        let workflow = make_workflow();

        workflow
            .set_stopped_with_prepared("cap_1", vec![1, 2, 3])
            .unwrap();

        let (transport, gate, entered) = TestTransport::gated("should not be shown");

        let client = OllamaClient::new(OllamaConfig::default(), transport);

        let workflow_for_submit = workflow.clone();

        let handle = std::thread::spawn(move || {
            tauri::async_runtime::block_on(submit_question_with(
                &workflow_for_submit,
                &client,
                "cap_1",
                "question",
            ))
        });

        let (lock, cvar) = &*entered;
        let mut has_entered = lock.lock().unwrap();

        while !*has_entered {
            has_entered = cvar.wait(has_entered).unwrap();
        }

        drop(has_entered);

        let new_id = workflow.begin_interaction().unwrap();

        let (lock, cvar) = &*gate;
        *lock.lock().unwrap() = true;
        cvar.notify_all();

        let result = handle.join().unwrap();

        assert_eq!(result.unwrap_err().code, AppErrorCode::OperationCancelled);

        let runtime = workflow.runtime_snapshot().unwrap();

        assert_eq!(
            runtime.current_operation_id.as_deref(),
            Some(new_id.as_str())
        );

        assert!(runtime.prepared.is_none());
    }

    #[test]
    fn submit_question_with_prevents_concurrent_duplicate_submissions() {
        let workflow = make_workflow();

        workflow
            .set_stopped_with_prepared("cap_1", vec![4, 5, 6])
            .unwrap();

        let (transport, gate, entered) = TestTransport::gated("single answer");

        let client_a = OllamaClient::new(OllamaConfig::default(), transport.clone());

        let client_b = OllamaClient::new(OllamaConfig::default(), transport.clone());

        let workflow_a = workflow.clone();

        let handle_a = std::thread::spawn(move || {
            tauri::async_runtime::block_on(submit_question_with(
                &workflow_a,
                &client_a,
                "cap_1",
                "question",
            ))
        });

        let workflow_b = workflow.clone();

        let handle_b = std::thread::spawn(move || {
            tauri::async_runtime::block_on(submit_question_with(
                &workflow_b,
                &client_b,
                "cap_1",
                "question",
            ))
        });

        let (lock, cvar) = &*entered;
        let mut has_entered = lock.lock().unwrap();

        while !*has_entered {
            has_entered = cvar.wait(has_entered).unwrap();
        }

        drop(has_entered);

        let (lock, cvar) = &*gate;
        *lock.lock().unwrap() = true;
        cvar.notify_all();

        let result_a = handle_a.join().unwrap();
        let result_b = handle_b.join().unwrap();

        let results = [result_a, result_b];

        let successes = results.iter().filter(|result| result.is_ok()).count();

        let duplicates = results
            .iter()
            .filter(|result| {
                result
                    .as_ref()
                    .err()
                    .is_some_and(|err| err.code == AppErrorCode::InvalidInput)
            })
            .count();

        assert_eq!(successes, 1);
        assert_eq!(duplicates, 1);
        assert_eq!(transport.posts.lock().unwrap().len(), 1);
    }

    #[test]
    fn submit_question_with_stream_emits_deltas_in_order() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();
            workflow
                .set_stopped_with_prepared("cap_1", vec![1, 2, 3])
                .unwrap();
            let transport = TestTransport::stream(vec![
                json!({"message":{"content":"Hel"}}),
                json!({"message":{"content":"lo"}}),
                json!({"message":{"content":" world"},"done":true}),
            ]);
            let client = OllamaClient::new(OllamaConfig::default(), transport);
            let mut deltas = Vec::new();
            let response = submit_question_with_stream(
                &workflow,
                &client,
                "cap_1",
                "question",
                crate::domain::capture::QuickAskMode::Solve,
                |d| {
                    deltas.push(d);
                    Ok(())
                },
            )
            .await
            .unwrap();
            assert_eq!(deltas, vec!["Hel", "lo", " world"]);
            assert_eq!(response.answer, "Hello world");
        });
    }

    #[test]
    fn submit_question_with_stream_cancelled_operation_does_not_emit_late_deltas() {
        let workflow = make_workflow();
        workflow
            .set_stopped_with_prepared("cap_1", vec![1, 2, 3])
            .unwrap();
        let transport = TestTransport::stream(vec![
            json!({"message":{"content":"partial"}}),
            json!({"message":{"content":" later"},"done":true}),
        ]);
        let client = OllamaClient::new(OllamaConfig::default(), transport);
        let mut deltas = Vec::new();
        let err = tauri::async_runtime::block_on(submit_question_with_stream(
            &workflow,
            &client,
            "cap_1",
            "question",
            crate::domain::capture::QuickAskMode::Solve,
            |d| {
                workflow.cancel_interaction(Some("cap_1")).unwrap();
                deltas.push(d);
                Ok(())
            },
        ))
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        assert_eq!(deltas, vec!["partial"]);
    }

    #[test]
    fn submit_question_with_allows_retry_after_failed_request() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();

            workflow
                .set_stopped_with_prepared("cap_1", vec![9, 8, 7])
                .unwrap();

            let failing_client = OllamaClient::new(
                OllamaConfig::default(),
                TestTransport::failing(OllamaClientError::Timeout),
            );

            let err = submit_question_with(&workflow, &failing_client, "cap_1", "question")
                .await
                .unwrap_err();

            assert_eq!(err.code, AppErrorCode::OllamaUnavailable);

            let transport = TestTransport::ok("Recovered answer");

            let client = OllamaClient::new(OllamaConfig::default(), transport.clone());

            let response = submit_question_with(&workflow, &client, "cap_1", "question")
                .await
                .unwrap();

            assert_eq!(response.operation_id, "cap_1");
            assert_eq!(response.answer, "Recovered answer");
            assert_eq!(transport.posts.lock().unwrap().len(), 1);
        });
    }

    #[test]
    fn submit_question_with_ocr_passes_text_and_keeps_screenshot() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();
            let png = vec![1, 2, 3, 4];
            workflow
                .set_stopped_with_prepared("cap_1", png.clone())
                .unwrap();
            let transport = TestTransport::ok("ok");
            let client = OllamaClient::new(OllamaConfig::default(), transport.clone());
            let ocr = Arc::new(TestOcrProvider::ok("SELECT 1;"));

            let response = submit_question_with_stream_with_ocr(
                &workflow,
                &client,
                ocr.clone(),
                "cap_1",
                "question",
                QuickAskMode::Solve,
                |_| Ok(()),
            )
            .await
            .unwrap();

            assert_eq!(response.answer, "ok");
            assert_eq!(
                ocr.calls.lock().unwrap().as_slice(),
                [png.clone()].as_slice()
            );
            let posts = transport.posts.lock().unwrap();
            let content = posts[0]["messages"][0]["content"].as_str().unwrap();
            assert!(content.contains("--- BEGIN OCR TEXT ---"));
            assert!(content.contains("SELECT 1;"));
            assert!(content.contains("trust the screenshot"));
            let images = posts[0]["messages"][0]["images"].as_array().unwrap();
            assert_eq!(
                base64::Engine::decode(
                    &base64::engine::general_purpose::STANDARD,
                    images[0].as_str().unwrap()
                )
                .unwrap(),
                png
            );
        });
    }

    #[test]
    fn submit_question_with_empty_or_failed_ocr_falls_back_to_screenshot_only() {
        tauri::async_runtime::block_on(async {
            for (name, provider) in [
                (
                    "empty",
                    Arc::new(TestOcrProvider::empty()) as Arc<dyn OcrProvider>,
                ),
                (
                    "unavailable",
                    Arc::new(TestOcrProvider::failing(OcrError::Unavailable)),
                ),
                (
                    "failed",
                    Arc::new(TestOcrProvider::failing(OcrError::RecognitionFailed)),
                ),
            ] {
                let workflow = make_workflow();
                workflow
                    .set_stopped_with_prepared("cap_1", vec![9, 8])
                    .unwrap();
                let transport = TestTransport::ok("answer");
                let client = OllamaClient::new(OllamaConfig::default(), transport.clone());

                let response = submit_question_with_stream_with_ocr(
                    &workflow,
                    &client,
                    provider,
                    "cap_1",
                    "question",
                    QuickAskMode::Explain,
                    |_| Ok(()),
                )
                .await
                .unwrap();

                assert_eq!(response.answer, "answer", "{name}");
                let content = transport.posts.lock().unwrap()[0]["messages"][0]["content"]
                    .as_str()
                    .unwrap()
                    .to_string();
                assert!(!content.contains("BEGIN OCR TEXT"), "{name}");
                assert!(
                    content.starts_with("Explain the visible content in simple language."),
                    "{name}"
                );
            }
        });
    }

    #[test]
    fn submit_question_with_disabled_noop_ocr_does_not_block_submission() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();
            workflow
                .set_stopped_with_prepared("cap_1", vec![1])
                .unwrap();
            let transport = TestTransport::ok("answer");
            let client = OllamaClient::new(OllamaConfig::default(), transport.clone());

            let response = submit_question_with_stream_with_ocr(
                &workflow,
                &client,
                Arc::new(crate::services::ocr_service::NoopOcrProvider),
                "cap_1",
                "question",
                QuickAskMode::Summarize,
                |_| Ok(()),
            )
            .await
            .unwrap();

            assert_eq!(response.answer, "answer");
            let content = transport.posts.lock().unwrap()[0]["messages"][0]["content"]
                .as_str()
                .unwrap()
                .to_string();
            assert!(content.starts_with("Summarize the visible content concisely."));
            assert!(!content.contains("BEGIN OCR TEXT"));
        });
    }

    #[test]
    fn submit_question_with_ocr_cancellation_during_ocr_prevents_ollama_request() {
        let workflow = make_workflow();
        workflow
            .set_stopped_with_prepared("cap_1", vec![1, 2, 3])
            .unwrap();
        let transport = TestTransport::ok("should not be used");
        let client = OllamaClient::new(OllamaConfig::default(), transport.clone());
        let (ocr, gate, entered) = TestOcrProvider::gated("late text");
        let workflow_for_submit = workflow.clone();
        let handle = std::thread::spawn(move || {
            tauri::async_runtime::block_on(submit_question_with_stream_with_ocr(
                &workflow_for_submit,
                &client,
                ocr,
                "cap_1",
                "question",
                QuickAskMode::Solve,
                |_| Ok(()),
            ))
        });

        let (lock, cvar) = &*entered;
        let mut has_entered = lock.lock().unwrap();
        while !*has_entered {
            has_entered = cvar.wait(has_entered).unwrap();
        }
        drop(has_entered);

        workflow.cancel_interaction(Some("cap_1")).unwrap();

        let (lock, cvar) = &*gate;
        *lock.lock().unwrap() = true;
        cvar.notify_all();

        let err = handle.join().unwrap().unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        assert!(transport.posts.lock().unwrap().is_empty());
    }

    #[test]
    fn submit_question_with_stale_ocr_result_cannot_affect_newer_operation() {
        let workflow = make_workflow();
        workflow
            .set_stopped_with_prepared("cap_1", vec![1, 2, 3])
            .unwrap();
        let transport = TestTransport::ok("should not be used");
        let client = OllamaClient::new(OllamaConfig::default(), transport.clone());
        let (ocr, gate, entered) = TestOcrProvider::gated("stale text");
        let workflow_for_submit = workflow.clone();
        let handle = std::thread::spawn(move || {
            tauri::async_runtime::block_on(submit_question_with_stream_with_ocr(
                &workflow_for_submit,
                &client,
                ocr,
                "cap_1",
                "question",
                QuickAskMode::Solve,
                |_| Ok(()),
            ))
        });

        let (lock, cvar) = &*entered;
        let mut has_entered = lock.lock().unwrap();
        while !*has_entered {
            has_entered = cvar.wait(has_entered).unwrap();
        }
        drop(has_entered);

        let new_id = workflow.begin_interaction().unwrap();

        let (lock, cvar) = &*gate;
        *lock.lock().unwrap() = true;
        cvar.notify_all();

        let err = handle.join().unwrap().unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        assert!(transport.posts.lock().unwrap().is_empty());
        let runtime = workflow.runtime_snapshot().unwrap();
        assert_eq!(
            runtime.current_operation_id.as_deref(),
            Some(new_id.as_str())
        );
    }
}
