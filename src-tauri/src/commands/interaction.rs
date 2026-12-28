use crate::domain::capture::{
    InteractionFailedPayload, InteractionScreenshotReadyPayload, InteractionSnapshot,
    InteractionStartedPayload, OllamaStatusPayload, PreparedImageMetadata, RecordingSnapshot,
    RecordingStoppedPayload, SubmitQuestionResponse, WhisperModelStatusPayload,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::interaction_workflow_service::{
    InteractionWorkflowService, RecordingEvent, RecordingEventSink, ShortcutAction,
    TranscriptionEvent, TranscriptionEventSink,
};
use crate::services::ollama_client::{OllamaClient, OllamaTransport};
use crate::services::window_service::CaptureWindow;
use crate::services::window_service::TauriWindowController;
use crate::state::AppState;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

const EVENT_INTERACTION_STARTED: &str = "interaction_started";
const EVENT_INTERACTION_SCREENSHOT_READY: &str = "interaction_screenshot_ready";
const EVENT_INTERACTION_FAILED: &str = "interaction_failed";
const EVENT_RECORDING_STARTED: &str = "recording_started";
const EVENT_RECORDING_STOPPED: &str = "recording_stopped";
const EVENT_RECORDING_FAILED: &str = "recording_failed";
const EVENT_TRANSCRIPTION_STARTED: &str = "transcription_started";
const EVENT_TRANSCRIPTION_COMPLETED: &str = "transcription_completed";
const EVENT_TRANSCRIPTION_FAILED: &str = "transcription_failed";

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
    let state = app.state::<AppState>();
    match state.interaction_workflow.shortcut_action()? {
        ShortcutAction::StartInteraction => {
            start_interaction_internal(app, &state)?;
        }
        ShortcutAction::CancelPending => {
            state.interaction_workflow.cancel_interaction(None)?;
        }
        ShortcutAction::StopRecording => {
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
    let window: Arc<dyn CaptureWindow> = Arc::new(main_window_controller(app)?);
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
                // Emit synchronously after op allocation and before the capture task can complete.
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
    // M5: screenshot preparation is backgrounded and recording starts immediately.
    // Keep command as a safe compatibility surface for older callers.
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
    state: State<'_, AppState>,
) -> Result<WhisperModelStatusPayload, AppError> {
    state
        .transcription_service
        .load_model(std::path::Path::new(&model_path))?;
    Ok(WhisperModelStatusPayload {
        loaded: state.transcription_service.is_loaded(),
    })
}

#[tauri::command]
pub fn get_whisper_model_status(
    state: State<'_, AppState>,
) -> Result<WhisperModelStatusPayload, AppError> {
    Ok(WhisperModelStatusPayload {
        loaded: state.transcription_service.is_loaded(),
    })
}

pub async fn submit_question_with<T: OllamaTransport>(
    workflow: &InteractionWorkflowService,
    client: &OllamaClient<T>,
    operation_id: &str,
    question: &str,
) -> Result<SubmitQuestionResponse, AppError> {
    let trimmed = question.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid_input("Question cannot be empty."));
    }

    let prepared = workflow.claim_submission_and_take_prepared(operation_id)?;

    let answer = match client.ask_with_image(trimmed, &prepared.bytes).await {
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
    operation_id: String,
    question: String,
    state: State<'_, AppState>,
) -> Result<SubmitQuestionResponse, AppError> {
    let workflow = state.interaction_workflow.clone();
    let client = state.ollama_client.clone();
    submit_question_with(&workflow, &client, &operation_id, &question).await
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
    use crate::services::audio_service::{AudioService, FakeCaptureBackend, RecordingPolicy};
    use crate::services::capture_service::{
        CaptureBackend, CaptureService, CursorPositionProvider,
    };
    use crate::services::capture_workflow_service::CaptureWorkflowService;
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
        gate: Option<Signal>,
        entered: Option<Signal>,
        posts: Arc<Mutex<Vec<Value>>>,
    }

    impl TestTransport {
        fn ok(answer: &str) -> Self {
            Self {
                response: Ok(json!({ "message": { "content": answer } })),
                gate: None,
                entered: None,
                posts: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn failing(error: OllamaClientError) -> Self {
            Self {
                response: Err(error),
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

        async fn get_json(&self, _url: String) -> Result<TransportResponse, OllamaClientError> {
            unreachable!("command tests do not call /api/tags")
        }
    }

    #[test]
    fn submit_question_with_sends_prepared_screenshot_and_returns_answer() {
        tauri::async_runtime::block_on(async {
            let workflow = make_workflow();
            let png = vec![0x89, b'P', b'N', b'G', 7, 8, 9];
            // Prepare stopped state with retained PNG via test helper path.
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
}
