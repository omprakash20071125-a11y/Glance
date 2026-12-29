// M2 Task 1/2: Interaction lifecycle state and service.
// Operation ID is sourced from CaptureRuntimeState::current_operation_id only.

#[cfg(test)]
use crate::domain::capture::CapturedImage;
use crate::domain::capture::{
    CaptureOperationId, PreparedImage, PreparedImageMetadata, RecordingFailedPayload,
    RecordingSnapshot, RecordingSnapshotState, RecordingStartedPayload, RecordingStoppedPayload,
    TranscriptionCompletedPayload, TranscriptionFailedPayload, TranscriptionStartedPayload,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::audio_processing_service::AudioProcessingService;
use crate::services::audio_service::{AudioBuffer, AudioService, AudioServiceError};
use crate::services::image_service::ImageService;
use crate::services::transcription_service::{TranscriptionEngine, TranscriptionService};
use crate::services::window_service::CaptureWindow;
use crate::state::app_state::CaptureRuntimeState;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use crate::domain::capture::InteractionState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordingEvent {
    Started(RecordingStartedPayload),
    Stopped(RecordingStoppedPayload),
    Failed(RecordingFailedPayload),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TranscriptionEvent {
    Started(TranscriptionStartedPayload),
    Completed(TranscriptionCompletedPayload),
    Failed(TranscriptionFailedPayload),
}

pub trait RecordingEventSink: Send + Sync {
    fn emit(&self, event: RecordingEvent);
}

pub trait TranscriptionEventSink: Send + Sync {
    fn emit(&self, event: TranscriptionEvent);
}

struct NoopRecordingEventSink;

impl RecordingEventSink for NoopRecordingEventSink {
    fn emit(&self, _event: RecordingEvent) {}
}

struct NoopTranscriptionEventSink;

impl TranscriptionEventSink for NoopTranscriptionEventSink {
    fn emit(&self, _event: TranscriptionEvent) {}
}

struct CompletedRecording {
    operation_id: CaptureOperationId,
    buffer: AudioBuffer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutAction {
    StartInteraction,
    CancelPending,
    StopRecording,
}

fn map_audio_error(err: &AudioServiceError) -> AppError {
    match err {
        AudioServiceError::ConflictingOperation(_) => {
            AppError::new(AppErrorCode::InvalidInput, "A recording is already active.")
        }
        AudioServiceError::Internal(_) => AppError::new(
            AppErrorCode::AudioDeviceUnavailable,
            "Microphone recording is unavailable.",
        ),
    }
}

#[derive(Clone)]
pub struct InteractionWorkflowService {
    runtime: Arc<Mutex<CaptureRuntimeState>>,
    capture_service: Arc<crate::services::capture_workflow_service::CaptureWorkflowService>,
    audio_service: Arc<Mutex<AudioService>>,
    retained_audio: Arc<Mutex<Option<CompletedRecording>>>,
    recording_events: Arc<Mutex<Arc<dyn RecordingEventSink>>>,
    transcription_events: Arc<Mutex<Arc<dyn TranscriptionEventSink>>>,
    transcription_engine: Arc<dyn TranscriptionEngine>,
    claimed_transcriptions: Arc<Mutex<std::collections::HashSet<CaptureOperationId>>>,
    claimed_submissions: Arc<Mutex<std::collections::HashSet<CaptureOperationId>>>,
}

impl InteractionWorkflowService {
    #[allow(dead_code, reason = "test and compatibility constructor")]
    pub fn new(
        runtime: Arc<Mutex<CaptureRuntimeState>>,
        capture_service: Arc<crate::services::capture_workflow_service::CaptureWorkflowService>,
        audio_service: Arc<Mutex<AudioService>>,
    ) -> Self {
        Self::new_with_transcription(
            runtime,
            capture_service,
            audio_service,
            Arc::new(TranscriptionService::new()),
        )
    }

    pub fn new_with_transcription(
        runtime: Arc<Mutex<CaptureRuntimeState>>,
        capture_service: Arc<crate::services::capture_workflow_service::CaptureWorkflowService>,
        audio_service: Arc<Mutex<AudioService>>,
        transcription_engine: Arc<dyn TranscriptionEngine>,
    ) -> Self {
        Self {
            runtime,
            capture_service,
            audio_service,
            retained_audio: Arc::new(Mutex::new(None)),
            recording_events: Arc::new(Mutex::new(Arc::new(NoopRecordingEventSink))),
            transcription_events: Arc::new(Mutex::new(Arc::new(NoopTranscriptionEventSink))),
            transcription_engine,
            claimed_transcriptions: Arc::new(Mutex::new(std::collections::HashSet::new())),
            claimed_submissions: Arc::new(Mutex::new(std::collections::HashSet::new())),
        }
    }

    pub fn set_recording_event_sink(&self, sink: Arc<dyn RecordingEventSink>) {
        if let Ok(mut current) = self.recording_events.lock() {
            *current = sink;
        }
    }

    pub fn set_transcription_event_sink(&self, sink: Arc<dyn TranscriptionEventSink>) {
        if let Ok(mut current) = self.transcription_events.lock() {
            *current = sink;
        }
    }

    fn emit_event(&self, event: RecordingEvent) {
        let Ok(sink) = self.recording_events.lock() else {
            return;
        };
        sink.emit(event);
    }

    fn emit_transcription_event(&self, event: TranscriptionEvent) {
        let Ok(sink) = self.transcription_events.lock() else {
            return;
        };
        sink.emit(event);
    }

    fn clear_retained_audio(&self) {
        if let Ok(mut retained) = self.retained_audio.lock() {
            *retained = None;
        }
        if let Ok(mut claimed) = self.claimed_transcriptions.lock() {
            claimed.clear();
        }
        if let Ok(mut claimed) = self.claimed_submissions.lock() {
            claimed.clear();
        }
    }

    fn fail_recording_locked(
        &self,
        runtime: &mut CaptureRuntimeState,
        audio: &mut AudioService,
        operation_id: &str,
        err: &AppError,
    ) -> RecordingEvent {
        runtime.interaction_state = InteractionState::Failed;
        runtime.current_operation_id = None;
        runtime.pending = None;
        runtime.prepared = None;
        let _ = audio.reset();
        self.clear_retained_audio();
        RecordingEvent::Failed(RecordingFailedPayload {
            operation_id: operation_id.to_string(),
            code: err.code,
            message: err.message.clone(),
        })
    }

    fn lock_runtime(&self) -> Result<std::sync::MutexGuard<'_, CaptureRuntimeState>, AppError> {
        self.runtime.lock().map_err(|_| AppError::internal())
    }

    pub fn runtime_snapshot(&self) -> Result<CaptureRuntimeState, AppError> {
        Ok(self.lock_runtime()?.clone())
    }

    #[cfg(test)]
    pub fn set_stopped_with_prepared(
        &self,
        operation_id: &str,
        bytes: Vec<u8>,
    ) -> Result<(), AppError> {
        self.set_prepared_for_test(operation_id, bytes)
    }

    #[cfg(test)]
    fn set_prepared_for_test(&self, operation_id: &str, bytes: Vec<u8>) -> Result<(), AppError> {
        let mut runtime = self.lock_runtime()?;
        runtime.current_operation_id = Some(operation_id.to_string());
        runtime.interaction_state = InteractionState::Stopped;
        runtime.prepared = Some(PreparedImage {
            operation_id: operation_id.to_string(),
            width: 1,
            height: 1,
            format: "png".to_string(),
            bytes,
        });
        Ok(())
    }

    #[cfg(test)]
    fn set_pending_capture_for_test(
        &self,
        operation_id: &str,
        image: CapturedImage,
    ) -> Result<(), AppError> {
        let mut runtime = self.lock_runtime()?;
        runtime.current_operation_id = Some(operation_id.to_string());
        runtime.interaction_state = InteractionState::Capturing;
        runtime.pending = Some(crate::domain::capture::PendingScreenshot {
            operation_id: operation_id.to_string(),
            status: crate::domain::capture::CaptureStatus::Pending,
            monitor: None,
            image: Some(image),
            error_message: None,
        });
        runtime.workflow_state =
            crate::domain::capture::CaptureWorkflowState::CapturePendingAwaitingVoice;
        Ok(())
    }

    pub fn cancel_interaction(&self, operation_id: Option<&str>) -> Result<(), AppError> {
        let mut runtime = self.lock_runtime()?;
        if runtime.current_operation_id.is_none()
            && runtime.interaction_state == InteractionState::Idle
        {
            return Err(AppError::new(
                AppErrorCode::InvalidInput,
                "No active interaction.",
            ));
        }
        if let Some(op_id) = operation_id
            && runtime.current_operation_id.as_deref() != Some(op_id)
        {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Stale or unknown operation.",
            ));
        }
        runtime.current_operation_id = None;
        runtime.pending = None;
        runtime.prepared = None;
        self.clear_retained_audio();
        runtime.interaction_state = InteractionState::Cancelled;
        runtime.workflow_state = crate::domain::capture::CaptureWorkflowState::Cancelled;
        match self.audio_service.lock().unwrap().reset() {
            Ok(()) => {}
            Err(e) => {
                return Err(AppError::new(
                    AppErrorCode::Internal,
                    format!("audio reset failed: {e}"),
                ));
            }
        }
        Ok(())
    }

    fn reset_for_new_interaction(runtime: &mut CaptureRuntimeState) {
        runtime.current_operation_id = None;
        runtime.pending = None;
        runtime.prepared = None;
        runtime.interaction_state = InteractionState::Idle;
        runtime.workflow_state = crate::domain::capture::CaptureWorkflowState::Idle;
    }

    /// Begins a new interaction and returns the authoritative operation ID.
    /// Resets previous interaction state and marks Capturing.
    /// Also resets audio service to clear prior recording state.
    pub fn begin_interaction(&self) -> Result<CaptureOperationId, AppError> {
        let mut runtime = self.lock_runtime()?;
        Self::reset_for_new_interaction(&mut runtime);
        self.clear_retained_audio();
        match self.audio_service.lock().unwrap().reset() {
            Ok(()) => {}
            Err(e) => {
                return Err(AppError::new(
                    AppErrorCode::Internal,
                    format!("audio reset failed: {e}"),
                ));
            }
        }
        let op_id = self
            .capture_service
            .begin_m2_operation_locked(&mut runtime)?;
        runtime.interaction_state = InteractionState::Capturing;
        runtime.workflow_state = crate::domain::capture::CaptureWorkflowState::Capturing;
        Ok(op_id)
    }

    #[cfg(test)]
    fn begin_for_test(&self) -> Result<CaptureOperationId, AppError> {
        self.begin_interaction()
    }

    /// Starts M2 interaction capture. Returns operation ID immediately after capture task is spawned.
    /// Starts M2 interaction capture and runs the provided post-capture hook on the spawned task.
    /// The hook is responsible for emitting events / surfacing async capture failure.
    #[cfg(test)]
    pub fn start_recording(&self, operation_id: &str) -> Result<(), AppError> {
        self.start_recording_for_operation(operation_id).map(|_| ())
    }

    pub fn start_recording_for_operation(&self, operation_id: &str) -> Result<u64, AppError> {
        struct StartResult {
            max_duration_secs: u64,
            failure: Option<(AppError, RecordingEvent)>,
        }

        let start_instant = std::time::Instant::now();
        let result = {
            let mut runtime = self.lock_runtime()?;
            let Some(active) = runtime.current_operation_id.clone() else {
                return Err(AppError::new(
                    AppErrorCode::OperationCancelled,
                    "No active interaction.",
                ));
            };
            if active != operation_id {
                return Err(AppError::new(
                    AppErrorCode::OperationCancelled,
                    "Stale or unknown operation.",
                ));
            }
            match runtime.interaction_state {
                InteractionState::Capturing => {}
                InteractionState::Ready => {
                    if runtime
                        .prepared
                        .as_ref()
                        .map(|prepared| prepared.operation_id.as_str())
                        != Some(operation_id)
                    {
                        return Err(AppError::new(
                            AppErrorCode::OperationCancelled,
                            "Prepared image belongs to a different operation.",
                        ));
                    }
                }
                _ => {
                    return Err(AppError::new(
                        AppErrorCode::InvalidInput,
                        "Recording can only start when the interaction is ready to record.",
                    ));
                }
            }
            let mut audio = self
                .audio_service
                .lock()
                .map_err(|_| AppError::internal())?;
            let max_duration_secs = audio.max_duration_secs();
            if let Err(audio_err) = audio.start(operation_id.to_string()) {
                let err = map_audio_error(&audio_err);
                let event =
                    self.fail_recording_locked(&mut runtime, &mut audio, operation_id, &err);
                StartResult {
                    max_duration_secs,
                    failure: Some((err, event)),
                }
            } else {
                runtime.interaction_state = InteractionState::Recording;
                StartResult {
                    max_duration_secs,
                    failure: None,
                }
            }
        };

        if let Some((err, event)) = result.failure {
            self.emit_event(event);
            return Err(err);
        }

        let max_duration_secs = result.max_duration_secs;
        if cfg!(debug_assertions) {
            eprintln!(
                "[glance-perf] op={} recording_started_in_ms={}",
                operation_id,
                start_instant.elapsed().as_millis()
            );
        }
        self.emit_event(RecordingEvent::Started(RecordingStartedPayload {
            operation_id: operation_id.to_string(),
            max_duration_secs,
        }));
        let workflow = self.clone();
        let op = operation_id.to_string();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(max_duration_secs)).await;
            workflow.handle_recording_timeout(&op);
        });
        Ok(max_duration_secs)
    }

    pub fn start_interaction_with_handler<S, F>(
        &self,
        window: Arc<dyn CaptureWindow>,
        on_started: S,
        on_complete: F,
    ) -> Result<CaptureOperationId, AppError>
    where
        S: FnOnce(&CaptureOperationId),
        F: FnOnce(InteractionWorkflowService, CaptureOperationId, Result<(), AppError>, bool)
            + Send
            + 'static,
    {
        let shortcut_received = std::time::Instant::now();
        let operation_id = self.begin_interaction()?;
        // Emit started before recording begins so the frontend can associate
        // any recording start failure with this operation.
        on_started(&operation_id);
        self.start_recording_for_operation(&operation_id)?;
        if cfg!(debug_assertions) {
            eprintln!(
                "[glance-perf] op={} shortcut_to_recording_start_ms={}",
                operation_id,
                shortcut_received.elapsed().as_millis()
            );
        }

        let workflow = self.clone();
        let capture_service = self.capture_service.clone();
        let op_for_task = operation_id.clone();
        tauri::async_runtime::spawn(async move {
            let capture_started = std::time::Instant::now();
            let result = capture_service.run_m2_capture(&op_for_task, window).await;
            let capture_ms = capture_started.elapsed().as_millis();
            let (final_result, failure_applied) = match result {
                Ok(_) => {
                    let pending_image = {
                        let runtime = workflow.lock_runtime();
                        runtime.ok().and_then(|rt| {
                            if rt.current_operation_id.as_deref() == Some(op_for_task.as_str()) {
                                rt.pending.as_ref().and_then(|p| p.image.clone())
                            } else {
                                None
                            }
                        })
                    };
                    if let Some(captured) = pending_image {
                        let prep_started = std::time::Instant::now();
                        let op_for_prep = op_for_task.clone();
                        let prep = tauri::async_runtime::spawn_blocking(move || {
                            ImageService::prepare_selected_image(&op_for_prep, &captured)
                        })
                        .await;
                        let prep_ms = prep_started.elapsed().as_millis();
                        let prep_result = match prep {
                            Ok(Ok(prepared)) => Ok(prepared),
                            Ok(Err(err)) => Err(err),
                            Err(_) => Err(AppError::internal()),
                        };
                        match prep_result {
                            Ok(prepared) => {
                                match workflow.apply_screenshot_prepared(&op_for_task, prepared) {
                                    Ok(applied) => {
                                        if cfg!(debug_assertions) && applied.is_some() {
                                            eprintln!(
                                                "[glance-perf] op={} capture_ms={} prep_ms={} total_screenshot_ready_ms={}",
                                                op_for_task,
                                                capture_ms,
                                                prep_ms,
                                                capture_started.elapsed().as_millis()
                                            );
                                        }
                                        (Ok(()), false)
                                    }
                                    Err(err) => (Err(err), false),
                                }
                            }
                            Err(err) => {
                                let applied = workflow
                                    .handle_screenshot_failure(&op_for_task, err.clone())
                                    .unwrap_or(false);
                                (Err(err), applied)
                            }
                        }
                    } else {
                        (Ok(()), false)
                    }
                }
                Err(err) => {
                    let applied = workflow
                        .handle_capture_failure(&op_for_task, err.clone())
                        .unwrap_or(false);
                    (Err(err), applied)
                }
            };
            on_complete(workflow, op_for_task, final_result, failure_applied);
        });
        Ok(operation_id)
    }

    /// Testable capture-success transition path.
    #[cfg(test)]
    pub fn apply_capture_success(&self, operation_id: &str) -> Result<(), AppError> {
        let runtime = self.lock_runtime()?;
        if runtime.current_operation_id.as_deref() != Some(operation_id)
            || runtime.interaction_state != InteractionState::Capturing
        {
            return Ok(());
        }
        drop(runtime);
        // In M5 capture success is followed by async preparation; tests can call apply_screenshot_prepared.
        Ok(())
    }

    /// Testable capture-failure transition path.
    #[cfg(test)]
    pub fn apply_capture_failure(&self, operation_id: &str, err: AppError) -> Result<(), AppError> {
        self.handle_capture_failure(operation_id, err).map(|_| ())
    }

    #[cfg(test)]
    pub fn begin_interaction_for_test(&self) -> Result<CaptureOperationId, AppError> {
        self.begin_interaction()
    }

    /// Applies capture failure for the active operation. Returns true if applied.
    pub fn apply_screenshot_prepared(
        &self,
        operation_id: &str,
        prepared: PreparedImage,
    ) -> Result<Option<PreparedImageMetadata>, AppError> {
        let mut runtime = self.lock_runtime()?;
        if runtime.current_operation_id.as_deref() != Some(operation_id) {
            return Ok(None);
        }
        if matches!(
            runtime.interaction_state,
            InteractionState::Cancelled | InteractionState::Failed | InteractionState::Idle
        ) {
            return Ok(None);
        }
        if runtime
            .prepared
            .as_ref()
            .is_some_and(|existing| existing.operation_id == operation_id)
        {
            return Ok(None);
        }
        let metadata = prepared.metadata();
        runtime.prepared = Some(prepared);
        runtime.pending = None;
        runtime.workflow_state = crate::domain::capture::CaptureWorkflowState::Idle;
        Ok(Some(metadata))
    }

    pub fn handle_screenshot_failure(
        &self,
        operation_id: &str,
        err: AppError,
    ) -> Result<bool, AppError> {
        let mut runtime = self.lock_runtime()?;
        if runtime.current_operation_id.as_deref() != Some(operation_id) {
            return Ok(false);
        }
        if runtime.interaction_state == InteractionState::Cancelled {
            return Ok(false);
        }
        let _ = err;
        runtime.interaction_state = InteractionState::Failed;
        runtime.current_operation_id = None;
        runtime.pending = None;
        runtime.prepared = None;
        runtime.workflow_state = crate::domain::capture::CaptureWorkflowState::Failed;
        self.clear_retained_audio();
        if let Ok(mut audio) = self.audio_service.lock() {
            let _ = audio.reset();
        }
        Ok(true)
    }

    pub fn handle_capture_failure(
        &self,
        operation_id: &str,
        err: AppError,
    ) -> Result<bool, AppError> {
        let mut runtime = self.lock_runtime()?;
        if runtime.current_operation_id.as_deref() != Some(operation_id) {
            return Ok(false);
        }
        // stale or cancelled/new interaction: ignore
        if runtime.interaction_state == InteractionState::Cancelled {
            return Ok(false);
        }
        let _ = err; // error is surfaced by caller/event emitter for active op.
        runtime.interaction_state = InteractionState::Failed;
        runtime.current_operation_id = None;
        runtime.pending = None;
        runtime.prepared = None;
        runtime.workflow_state = crate::domain::capture::CaptureWorkflowState::Failed;
        self.clear_retained_audio();
        if let Ok(mut audio) = self.audio_service.lock() {
            let _ = audio.reset();
        }
        Ok(true)
    }

    #[cfg(test)]
    pub fn handle_orb_acknowledgement(
        &self,
        operation_id: &str,
    ) -> Result<CapturedImage, AppError> {
        let mut runtime = self.lock_runtime()?;
        let Some(active) = runtime.current_operation_id.clone() else {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "No active interaction.",
            ));
        };
        if active != operation_id {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Stale or unknown operation.",
            ));
        }
        if runtime.interaction_state != InteractionState::AwaitingOrbReady {
            return Err(AppError::new(
                AppErrorCode::InvalidInput,
                "Interaction is not awaiting orb acknowledgement.",
            ));
        }
        let pending = runtime.pending.as_ref().ok_or_else(|| {
            AppError::new(
                AppErrorCode::InvalidInput,
                "No captured screenshot is available.",
            )
        })?;
        if pending.operation_id != operation_id {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Stale or unknown operation.",
            ));
        }
        let image = pending.image.clone().ok_or_else(|| {
            AppError::new(
                AppErrorCode::InvalidInput,
                "No captured screenshot is available.",
            )
        })?;
        // All validations passed; only now transition.
        runtime.interaction_state = InteractionState::Processing;
        Ok(image)
    }

    #[cfg(test)]
    pub async fn complete_preparation(
        &self,
        operation_id: &str,
        captured: CapturedImage,
    ) -> Result<PreparedImageMetadata, AppError> {
        {
            let runtime = self.lock_runtime()?;
            if runtime.current_operation_id.as_deref() != Some(operation_id)
                || runtime.interaction_state != InteractionState::Processing
            {
                return Err(AppError::new(
                    AppErrorCode::OperationCancelled,
                    "Preparation result was superseded by a newer operation.",
                ));
            }
        }

        let op = operation_id.to_string();
        let prep_result = tauri::async_runtime::spawn_blocking(move || {
            ImageService::prepare_selected_image(&op, &captured)
        })
        .await;

        let mapped = match prep_result {
            Ok(Ok(prepared)) => Ok(prepared),
            Ok(Err(err)) => Err(err),
            Err(_) => Err(AppError::internal()),
        };
        self.apply_preparation_result(operation_id, mapped)
    }

    #[cfg(test)]
    fn apply_preparation_result(
        &self,
        operation_id: &str,
        prep_result: Result<crate::domain::capture::PreparedImage, AppError>,
    ) -> Result<PreparedImageMetadata, AppError> {
        let mut runtime = self.lock_runtime()?;
        if runtime.current_operation_id.as_deref() != Some(operation_id)
            || runtime.interaction_state != InteractionState::Processing
        {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Preparation result was superseded by a newer operation.",
            ));
        }

        match prep_result {
            Ok(prepared) => {
                let metadata = prepared.metadata();
                runtime.prepared = Some(prepared);
                runtime.interaction_state = InteractionState::Ready;
                runtime.pending = None;
                Ok(metadata)
            }
            Err(err) => {
                runtime.interaction_state = InteractionState::Failed;
                runtime.prepared = None;
                runtime.pending = None;
                runtime.current_operation_id = None;
                runtime.workflow_state = crate::domain::capture::CaptureWorkflowState::Failed;
                self.clear_retained_audio();
                if let Ok(mut audio) = self.audio_service.lock() {
                    let _ = audio.reset();
                }
                Err(err)
            }
        }
    }

    pub fn snapshot(&self) -> Result<crate::domain::capture::InteractionSnapshot, AppError> {
        let runtime = self.lock_runtime()?;
        Ok(crate::domain::capture::InteractionSnapshot {
            state: runtime.interaction_state,
            operation_id: runtime.current_operation_id.clone(),
            prepared: runtime.prepared.as_ref().map(|p| p.metadata()),
        })
    }

    pub fn shortcut_action(&self) -> Result<ShortcutAction, AppError> {
        let runtime = self.lock_runtime()?;
        Ok(match runtime.interaction_state {
            InteractionState::Recording => ShortcutAction::StopRecording,
            InteractionState::Capturing
            | InteractionState::AwaitingOrbReady
            | InteractionState::Processing
            | InteractionState::Ready => ShortcutAction::CancelPending,
            InteractionState::Idle
            | InteractionState::Stopped
            | InteractionState::Cancelled
            | InteractionState::Failed => ShortcutAction::StartInteraction,
        })
    }

    fn claim_and_start_transcription(&self, operation_id: &str, buffer: AudioBuffer) {
        let mut claimed = match self.claimed_transcriptions.lock() {
            Ok(claimed) => claimed,
            Err(_) => return,
        };
        if !claimed.insert(operation_id.to_string()) {
            return;
        }
        drop(claimed);
        let stop_to_transcript = std::time::Instant::now();

        self.emit_transcription_event(TranscriptionEvent::Started(TranscriptionStartedPayload {
            operation_id: operation_id.to_string(),
        }));

        let workflow = self.clone();
        let engine = self.transcription_engine.clone();
        let op = operation_id.to_string();
        tauri::async_runtime::spawn(async move {
            let blocking_result = tauri::async_runtime::spawn_blocking(move || {
                let processing_service = AudioProcessingService::new();
                let processed = processing_service.process(&buffer).map_err(|error| {
                    match error {
                        crate::services::audio_processing_service::AudioProcessingError::InvalidMetadata(message)
                        | crate::services::audio_processing_service::AudioProcessingError::InvalidSamples(message) => {
                            AppError::invalid_input(message)
                        }
                        crate::services::audio_processing_service::AudioProcessingError::Resampling(_) => {
                            AppError::new(
                                AppErrorCode::TranscriptionFailed,
                                "Audio processing failed.",
                            )
                        }
                    }
                })?;
                engine.transcribe(&processed)
            })
            .await;

            let result = match blocking_result {
                Ok(result) => result,
                Err(_) => Err(AppError::new(
                    AppErrorCode::TranscriptionFailed,
                    "Speech transcription task failed.",
                )),
            };

            let is_current = match workflow.lock_runtime() {
                Ok(runtime) => {
                    runtime.current_operation_id.as_deref() == Some(op.as_str())
                        && !matches!(
                            runtime.interaction_state,
                            InteractionState::Cancelled | InteractionState::Failed
                        )
                }
                Err(_) => false,
            };
            if !is_current {
                return;
            }

            if cfg!(debug_assertions) {
                eprintln!(
                    "[glance-perf] op={} stop_to_transcript_event_ms={}",
                    op,
                    stop_to_transcript.elapsed().as_millis()
                );
            }
            match result {
                Ok(transcript) => workflow.emit_transcription_event(TranscriptionEvent::Completed(
                    TranscriptionCompletedPayload {
                        operation_id: op,
                        transcript,
                    },
                )),
                Err(error) => workflow.emit_transcription_event(TranscriptionEvent::Failed(
                    TranscriptionFailedPayload {
                        operation_id: op,
                        code: error.code,
                        message: error.message,
                    },
                )),
            }
        });
    }

    pub fn stop_recording(
        &self,
        operation_id: Option<&str>,
    ) -> Result<Option<RecordingStoppedPayload>, AppError> {
        struct StopResult {
            payload: Option<RecordingStoppedPayload>,
            event: Option<RecordingEvent>,
            failure: Option<(AppError, RecordingEvent)>,
            transcription: Option<(CaptureOperationId, AudioBuffer)>,
        }

        let result = {
            let mut runtime = self.lock_runtime()?;
            let active = runtime.current_operation_id.clone();

            match (runtime.interaction_state, operation_id) {
                (InteractionState::Recording, provided) => {
                    let Some(op) = active else {
                        return Err(AppError::new(
                            AppErrorCode::OperationCancelled,
                            "Stale or unknown operation.",
                        ));
                    };
                    if provided.is_some_and(|id| id != op) {
                        return Err(AppError::new(
                            AppErrorCode::OperationCancelled,
                            "Stale or unknown operation.",
                        ));
                    }

                    let mut audio = self
                        .audio_service
                        .lock()
                        .map_err(|_| AppError::internal())?;
                    if audio.operation_id() != Some(op.as_str()) {
                        let err = AppError::new(
                            AppErrorCode::OperationCancelled,
                            "Stale or unknown operation.",
                        );
                        let event = self.fail_recording_locked(&mut runtime, &mut audio, &op, &err);
                        StopResult {
                            payload: None,
                            event: None,
                            failure: Some((err, event)),
                            transcription: None,
                        }
                    } else {
                        match audio.stop() {
                            Ok(buffer) => {
                                let payload = RecordingStoppedPayload {
                                    operation_id: op.clone(),
                                    frames: buffer.frames,
                                    channels: buffer.channels,
                                    sample_rate: buffer.sample_rate,
                                };
                                match self.retained_audio.lock() {
                                    Ok(mut retained) => {
                                        *retained = Some(CompletedRecording {
                                            operation_id: op.clone(),
                                            buffer: buffer.clone(),
                                        });
                                        runtime.interaction_state = InteractionState::Stopped;
                                        StopResult {
                                            payload: Some(payload.clone()),
                                            event: Some(RecordingEvent::Stopped(payload)),
                                            failure: None,
                                            transcription: Some((op.clone(), buffer)),
                                        }
                                    }
                                    Err(_) => {
                                        let err = AppError::internal();
                                        let event = self.fail_recording_locked(
                                            &mut runtime,
                                            &mut audio,
                                            &op,
                                            &err,
                                        );
                                        StopResult {
                                            payload: None,
                                            event: None,
                                            failure: Some((err, event)),
                                            transcription: None,
                                        }
                                    }
                                }
                            }
                            Err(audio_err) => {
                                let err = map_audio_error(&audio_err);
                                let event =
                                    self.fail_recording_locked(&mut runtime, &mut audio, &op, &err);
                                StopResult {
                                    payload: None,
                                    event: None,
                                    failure: Some((err, event)),
                                    transcription: None,
                                }
                            }
                        }
                    }
                }
                (InteractionState::Stopped, provided) => {
                    if provided.is_none() || provided == active.as_deref() {
                        StopResult {
                            payload: None,
                            event: None,
                            failure: None,
                            transcription: None,
                        }
                    } else {
                        return Err(AppError::new(
                            AppErrorCode::OperationCancelled,
                            "Stale or unknown operation.",
                        ));
                    }
                }
                (_, None) => StopResult {
                    payload: None,
                    event: None,
                    failure: None,
                    transcription: None,
                },
                (_, Some(_)) => {
                    return Err(AppError::new(
                        AppErrorCode::OperationCancelled,
                        "Stale or unknown operation.",
                    ));
                }
            }
        };

        if let Some(event) = result.event {
            self.emit_event(event);
        }
        if let Some((err, event)) = result.failure {
            self.emit_event(event);
            return Err(err);
        }
        if let Some((operation_id, buffer)) = result.transcription {
            self.claim_and_start_transcription(&operation_id, buffer);
        }
        Ok(result.payload)
    }

    pub fn handle_recording_timeout(&self, operation_id: &str) {
        let _ = self.stop_recording(Some(operation_id));
    }

    pub fn recording_snapshot(&self) -> Result<RecordingSnapshot, AppError> {
        let runtime = self.lock_runtime()?;
        let audio = self
            .audio_service
            .lock()
            .map_err(|_| AppError::internal())?;
        let state = match runtime.interaction_state {
            InteractionState::Recording => RecordingSnapshotState::Recording,
            InteractionState::Stopped => RecordingSnapshotState::Stopped,
            InteractionState::Failed => RecordingSnapshotState::Failed,
            _ => RecordingSnapshotState::Idle,
        };
        Ok(RecordingSnapshot {
            state,
            operation_id: runtime.current_operation_id.clone(),
            max_duration_secs: audio.max_duration_secs(),
        })
    }

    #[allow(dead_code, reason = "M3 Task 6 Whisper handoff")]
    pub fn take_retained_audio(&self, operation_id: &str) -> Option<AudioBuffer> {
        let mut retained = self.retained_audio.lock().ok()?;
        if retained.as_ref()?.operation_id != operation_id {
            return None;
        }
        retained.take().map(|completed| completed.buffer)
    }

    #[allow(dead_code, reason = "M3 readiness check contract")]
    pub fn check_ready(&self) -> Result<bool, AppError> {
        let runtime = self.lock_runtime()?;
        let Some(active) = runtime.current_operation_id.clone() else {
            return Err(AppError::new(
                AppErrorCode::InvalidInput,
                "No active interaction.",
            ));
        };
        if runtime.interaction_state != InteractionState::Ready {
            return Ok(false);
        }
        let Some(prepared) = runtime.prepared.as_ref() else {
            return Ok(false);
        };
        if prepared.operation_id != active {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Prepared image belongs to a different operation.",
            ));
        }
        Ok(true)
    }

    pub fn claim_submission_and_take_prepared(
        &self,
        operation_id: &str,
    ) -> Result<PreparedImage, AppError> {
        let runtime = self.lock_runtime()?;
        if runtime.current_operation_id.as_deref() != Some(operation_id)
            || runtime.interaction_state == InteractionState::Cancelled
        {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Stale or unknown operation.",
            ));
        }
        if runtime.interaction_state != InteractionState::Stopped {
            return Err(AppError::invalid_input(
                "Interaction is not ready for submission.",
            ));
        }
        let Some(prepared) = runtime.prepared.as_ref() else {
            return Err(AppError::invalid_input(
                "Prepared screenshot is unavailable.",
            ));
        };
        if prepared.operation_id != operation_id {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Prepared screenshot belongs to a different operation.",
            ));
        }

        let mut claims = self
            .claimed_submissions
            .lock()
            .map_err(|_| AppError::internal())?;
        if !claims.insert(operation_id.to_string()) {
            return Err(AppError::invalid_input(
                "This interaction has already been submitted.",
            ));
        }

        Ok(prepared.clone())
    }

    pub fn release_submission_claim(&self, operation_id: &str) {
        if let Ok(mut claims) = self.claimed_submissions.lock() {
            claims.remove(operation_id);
        }
    }

    pub fn is_submission_still_active(&self, operation_id: &str) -> Result<bool, AppError> {
        let runtime = self.lock_runtime()?;
        Ok(
            runtime.current_operation_id.as_deref() == Some(operation_id)
                && runtime.interaction_state == InteractionState::Stopped,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::capture::{CapturedImage, MonitorMetadata};
    use crate::services::audio_processing_service::ProcessedAudio;
    use crate::services::capture_service::{CaptureBackend, CaptureService};
    use crate::services::capture_workflow_service::CaptureWorkflowService;
    use crate::state::app_state::CaptureRuntimeState;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::time::Duration;

    #[derive(Clone)]
    struct ScriptedBackend {
        result: Result<CapturedImage, AppError>,
        events: Arc<Mutex<Vec<&'static str>>>,
    }

    impl CaptureBackend for ScriptedBackend {
        fn list_monitors(&self) -> Result<Vec<MonitorMetadata>, AppError> {
            Ok(vec![MonitorMetadata {
                id: 1,
                name: Some("Mock monitor".into()),
                x: 0,
                y: 0,
                width: 2,
                height: 2,
                scale_factor: 1.0,
                is_primary: true,
            }])
        }

        fn capture_monitor(&self, _monitor: &MonitorMetadata) -> Result<CapturedImage, AppError> {
            self.events.lock().unwrap().push("capture");
            self.result.clone()
        }
    }

    struct RecordingWindow {
        events: Arc<Mutex<Vec<&'static str>>>,
    }

    impl crate::services::window_service::CaptureWindow for RecordingWindow {
        fn hide(&self) -> Result<(), AppError> {
            self.events.lock().unwrap().push("hide");
            Ok(())
        }

        fn show(&self) -> Result<(), AppError> {
            self.events.lock().unwrap().push("show");
            Ok(())
        }

        fn focus(&self) -> Result<(), AppError> {
            self.events.lock().unwrap().push("focus");
            Ok(())
        }
    }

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
    impl crate::services::capture_service::CursorPositionProvider for NoopCursor {
        fn cursor_position(&self) -> Option<(i32, i32)> {
            None
        }
    }

    fn make_service() -> (InteractionWorkflowService, Arc<Mutex<CaptureRuntimeState>>) {
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));
        let capture_service = CaptureService::new(Arc::new(NoopBackend), runtime.clone());
        let workflow = Arc::new(CaptureWorkflowService::new(
            capture_service,
            runtime.clone(),
            Arc::new(NoopCursor),
        ));
        let audio = AudioService::new(
            crate::services::audio_service::RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(
                crate::services::audio_service::FakeCaptureBackend::new(),
            )),
        );
        let audio_service = Arc::new(Mutex::new(audio));
        (
            InteractionWorkflowService::new(
                runtime.clone(),
                workflow.clone(),
                audio_service.clone(),
            ),
            runtime,
        )
    }

    fn make_service_with_backend(
        backend: Arc<dyn CaptureBackend>,
    ) -> (
        InteractionWorkflowService,
        Arc<CaptureWorkflowService>,
        Arc<Mutex<CaptureRuntimeState>>,
    ) {
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));
        let capture_service = CaptureService::new(backend, runtime.clone());
        let workflow = Arc::new(CaptureWorkflowService::new(
            capture_service,
            runtime.clone(),
            Arc::new(NoopCursor),
        ));
        let audio = AudioService::new(
            crate::services::audio_service::RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(
                crate::services::audio_service::FakeCaptureBackend::new(),
            )),
        );
        let audio_service = Arc::new(Mutex::new(audio));
        (
            InteractionWorkflowService::new(
                runtime.clone(),
                workflow.clone(),
                audio_service.clone(),
            ),
            workflow,
            runtime,
        )
    }

    fn test_image() -> CapturedImage {
        CapturedImage {
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
            width: 2,
            height: 2,
        }
    }

    #[derive(Clone, Default)]
    struct RecordingEventCollector {
        events: Arc<Mutex<Vec<RecordingEvent>>>,
    }

    impl RecordingEventSink for RecordingEventCollector {
        fn emit(&self, event: RecordingEvent) {
            self.events.lock().unwrap().push(event);
        }
    }

    impl RecordingEventCollector {
        fn events(&self) -> Vec<RecordingEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    #[derive(Clone)]
    struct FakeTranscriptionEngine {
        calls: Arc<AtomicUsize>,
        result: Result<String, AppError>,
    }

    impl TranscriptionEngine for FakeTranscriptionEngine {
        fn transcribe(&self, _audio: &ProcessedAudio) -> Result<String, AppError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.result.clone()
        }
    }

    #[derive(Clone, Default)]
    struct TranscriptionEventCollector {
        events: Arc<Mutex<Vec<TranscriptionEvent>>>,
        notified: Arc<(Mutex<bool>, std::sync::Condvar)>,
    }

    impl TranscriptionEventSink for TranscriptionEventCollector {
        fn emit(&self, event: TranscriptionEvent) {
            self.events.lock().unwrap().push(event);
            let (lock, cvar) = &*self.notified;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        }
    }

    impl TranscriptionEventCollector {
        fn wait_for_count(&self, count: usize) -> bool {
            let (lock, cvar) = &*self.notified;
            let mut ready = lock.lock().unwrap();
            for _ in 0..50 {
                if self.events.lock().unwrap().len() >= count {
                    return true;
                }
                let (next, _) = cvar.wait_timeout(ready, Duration::from_millis(20)).unwrap();
                ready = next;
            }
            self.events.lock().unwrap().len() >= count
        }

        fn events(&self) -> Vec<TranscriptionEvent> {
            self.events.lock().unwrap().clone()
        }
    }

    fn prepare_recording_state(svc: &InteractionWorkflowService, operation_id: &str) {
        let mut runtime = svc.lock_runtime().unwrap();
        InteractionWorkflowService::reset_for_new_interaction(&mut runtime);
        svc.clear_retained_audio();
        svc.audio_service.lock().unwrap().reset().unwrap();
        runtime.current_operation_id = Some(operation_id.to_string());
        runtime.interaction_state = InteractionState::Ready;
        runtime.prepared = Some(crate::domain::capture::PreparedImage {
            operation_id: operation_id.to_string(),
            width: 2,
            height: 2,
            format: "png".into(),
            bytes: vec![0; 4],
        });
    }

    #[test]
    fn normal_recording_and_transcription_do_not_clear_submission_claim() {
        let svc = make_service_with_audio(AudioService::new(
            crate::services::audio_service::RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(
                crate::services::audio_service::FakeCaptureBackend::new(),
            )),
        ));
        prepare_recording_state(&svc, "cap_1");
        svc.start_recording("cap_1").unwrap();
        svc.stop_recording(Some("cap_1")).unwrap();
        assert!(svc.take_retained_audio("cap_1").is_some());

        svc.claim_submission_and_take_prepared("cap_1").unwrap();
        let err = svc.claim_submission_and_take_prepared("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
    }

    fn make_service_with_audio(audio: AudioService) -> InteractionWorkflowService {
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));
        let capture_service = CaptureService::new(Arc::new(NoopBackend), runtime.clone());
        let workflow = Arc::new(CaptureWorkflowService::new(
            capture_service,
            runtime.clone(),
            Arc::new(NoopCursor),
        ));
        InteractionWorkflowService::new(runtime, workflow, Arc::new(Mutex::new(audio)))
    }

    fn make_service_with_transcription(
        engine: Arc<dyn TranscriptionEngine>,
    ) -> (InteractionWorkflowService, Arc<Mutex<CaptureRuntimeState>>) {
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));
        let capture_service = CaptureService::new(Arc::new(NoopBackend), runtime.clone());
        let workflow = Arc::new(CaptureWorkflowService::new(
            capture_service,
            runtime.clone(),
            Arc::new(NoopCursor),
        ));
        let audio = AudioService::new(
            crate::services::audio_service::RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(
                crate::services::audio_service::FakeCaptureBackend::new(),
            )),
        );
        let service = InteractionWorkflowService::new_with_transcription(
            runtime.clone(),
            workflow,
            Arc::new(Mutex::new(audio)),
            engine,
        );
        (service, runtime)
    }

    struct FailingAudioBackend;

    impl crate::services::audio_service::AudioCaptureBackend for FailingAudioBackend {
        fn start(&mut self) -> Result<(), crate::services::audio_service::AudioServiceError> {
            Err(crate::services::audio_service::AudioServiceError::Internal(
                "secret CPAL coreaudio error 123".into(),
            ))
        }

        fn stop(
            &mut self,
        ) -> Result<
            crate::services::audio_service::AudioBuffer,
            crate::services::audio_service::AudioServiceError,
        > {
            unreachable!()
        }

        fn reset(&mut self) -> Result<(), crate::services::audio_service::AudioServiceError> {
            Ok(())
        }
    }

    #[test]
    fn capture_success_transitions_to_awaiting_orb_ready() {
        let (svc, runtime) = make_service();
        let op = "cap_1".to_string();
        svc.set_pending_capture_for_test(&op, test_image()).unwrap();
        svc.apply_capture_success(&op).unwrap();
        let rt = runtime.lock().unwrap();
        // M5: capture success no longer gates recording/ack.
        assert_eq!(rt.interaction_state, InteractionState::Capturing);
        assert_eq!(rt.current_operation_id.as_deref(), Some("cap_1"));
        assert!(rt.pending.as_ref().and_then(|p| p.image.as_ref()).is_some());
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn acknowledgement_in_wrong_state_fails_without_mutation() {
        let (svc, runtime) = make_service();
        let op = "cap_1".to_string();
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some(op.clone());
            rt.interaction_state = InteractionState::Capturing;
            rt.pending = Some(crate::domain::capture::PendingScreenshot {
                operation_id: op.clone(),
                status: crate::domain::capture::CaptureStatus::Pending,
                monitor: None,
                image: Some(test_image()),
                error_message: None,
            });
        }
        let err = svc.handle_orb_acknowledgement(&op).unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Capturing);
    }

    #[test]
    fn stale_acknowledgement_rejected() {
        let (svc, runtime) = make_service();
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some("cap_2".into());
            rt.interaction_state = InteractionState::AwaitingOrbReady;
            rt.pending = Some(crate::domain::capture::PendingScreenshot {
                operation_id: "cap_2".into(),
                status: crate::domain::capture::CaptureStatus::Pending,
                monitor: None,
                image: Some(test_image()),
                error_message: None,
            });
        }
        let err = svc.handle_orb_acknowledgement("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::AwaitingOrbReady);
    }

    #[test]
    fn ack_transitions_to_processing_only_after_validations() {
        let (svc, runtime) = make_service();
        let op = "cap_1".to_string();
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some(op.clone());
            rt.interaction_state = InteractionState::AwaitingOrbReady;
            rt.pending = Some(crate::domain::capture::PendingScreenshot {
                operation_id: op.clone(),
                status: crate::domain::capture::CaptureStatus::Pending,
                monitor: None,
                image: Some(test_image()),
                error_message: None,
            });
        }
        let img = svc.handle_orb_acknowledgement(&op).unwrap();
        assert_eq!(img.width, 2);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Processing);
        assert!(rt.pending.as_ref().unwrap().image.is_some());
    }

    #[test]
    fn check_ready_contract() {
        let (svc, runtime) = make_service();
        let err = svc.check_ready().unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some("cap_1".into());
            rt.interaction_state = InteractionState::AwaitingOrbReady;
        }
        assert!(!svc.check_ready().unwrap());
        {
            let mut rt = runtime.lock().unwrap();
            rt.interaction_state = InteractionState::Ready;
            rt.prepared = None;
        }
        assert!(!svc.check_ready().unwrap());
        {
            let mut rt = runtime.lock().unwrap();
            rt.prepared = Some(crate::domain::capture::PreparedImage {
                operation_id: "cap_2".into(),
                width: 1,
                height: 1,
                format: "png".into(),
                bytes: vec![1],
            });
        }
        let err = svc.check_ready().unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
    }

    #[test]
    fn stale_capture_success_is_ignored() {
        let (svc, runtime) = make_service();
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some("cap_2".into());
            rt.interaction_state = InteractionState::Capturing;
            rt.pending = Some(crate::domain::capture::PendingScreenshot {
                operation_id: "cap_2".into(),
                status: crate::domain::capture::CaptureStatus::Pending,
                monitor: None,
                image: Some(test_image()),
                error_message: None,
            });
        }
        svc.apply_capture_success("cap_1").unwrap();
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some("cap_2"));
        assert_eq!(rt.interaction_state, InteractionState::Capturing);
    }

    #[test]
    fn capture_failure_sets_failed_and_clears_runtime() {
        let (svc, runtime) = make_service();
        let op = "cap_1".to_string();
        svc.set_pending_capture_for_test(&op, test_image()).unwrap();
        svc.apply_capture_failure(&op, AppError::internal())
            .unwrap();
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Failed);
        assert!(rt.current_operation_id.is_none());
        assert!(rt.pending.is_none());
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn begin_interaction_creates_new_authoritative_operation() {
        let (svc, runtime) = make_service();
        let op1 = svc.begin_interaction_for_test().unwrap();
        {
            let rt = runtime.lock().unwrap();
            assert_eq!(rt.current_operation_id.as_deref(), Some(op1.as_str()));
            assert_eq!(rt.interaction_state, InteractionState::Capturing);
        }
        let op2 = svc.begin_interaction_for_test().unwrap();
        assert_ne!(op1, op2);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some(op2.as_str()));
        assert_eq!(rt.interaction_state, InteractionState::Capturing);
    }

    #[test]
    fn new_interaction_invalidates_previous_pending_state() {
        let (svc, runtime) = make_service();
        let op1 = svc.begin_for_test().unwrap();
        svc.set_pending_capture_for_test(&op1, test_image())
            .unwrap();
        svc.apply_capture_success(&op1).unwrap();
        let op2 = svc.begin_for_test().unwrap();
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some(op2.as_str()));
        assert_eq!(rt.interaction_state, InteractionState::Capturing);
        let pending = rt.pending.as_ref().expect("new capture pending");
        assert_eq!(pending.operation_id, op2);
        assert_eq!(
            pending.status,
            crate::domain::capture::CaptureStatus::Capturing
        );
        assert!(pending.image.is_none()); // previous captured image invalidated
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn stale_capture_failure_is_ignored() {
        let (svc, runtime) = make_service();
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some("cap_2".into());
            rt.interaction_state = InteractionState::Capturing;
            rt.pending = Some(crate::domain::capture::PendingScreenshot {
                operation_id: "cap_2".into(),
                status: crate::domain::capture::CaptureStatus::Capturing,
                monitor: None,
                image: None,
                error_message: None,
            });
        }
        svc.apply_capture_failure("cap_1", AppError::internal())
            .unwrap();
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some("cap_2"));
        assert_eq!(rt.interaction_state, InteractionState::Capturing);
    }

    #[test]
    fn cancel_clears_active_interaction() {
        let (svc, runtime) = make_service();
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some("cap_1".into());
            rt.interaction_state = InteractionState::AwaitingOrbReady;
            rt.pending = Some(crate::domain::capture::PendingScreenshot {
                operation_id: "cap_1".into(),
                status: crate::domain::capture::CaptureStatus::Pending,
                monitor: None,
                image: Some(test_image()),
                error_message: None,
            });
        }
        svc.cancel_interaction(None).unwrap();
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Cancelled);
        assert!(rt.current_operation_id.is_none());
        assert!(rt.pending.is_none());
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn cancel_rejects_stale_operation_id() {
        let (svc, runtime) = make_service();
        {
            let mut rt = runtime.lock().unwrap();
            rt.current_operation_id = Some("cap_2".into());
            rt.interaction_state = InteractionState::AwaitingOrbReady;
        }
        let err = svc.cancel_interaction(Some("cap_1")).unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some("cap_2"));
        assert_eq!(rt.interaction_state, InteractionState::AwaitingOrbReady);
    }

    #[test]
    fn stale_preparation_result_is_ignored_when_operation_changes() {
        let (svc, runtime) = make_service();
        let op1 = svc.begin_for_test().unwrap();
        svc.set_pending_capture_for_test(&op1, test_image())
            .unwrap();
        {
            let mut rt = runtime.lock().unwrap();
            rt.interaction_state = InteractionState::AwaitingOrbReady;
        }
        let captured = svc.handle_orb_acknowledgement(&op1).unwrap();
        // new interaction supersedes
        let op2 = svc.begin_for_test().unwrap();
        assert_ne!(op1, op2);
        let err = svc
            .apply_preparation_result(&op1, ImageService::prepare_selected_image(&op1, &captured))
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some(op2.as_str()));
        assert_eq!(rt.interaction_state, InteractionState::Capturing);
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn stale_preparation_result_is_ignored_after_cancel() {
        let (svc, runtime) = make_service();
        let op = svc.begin_for_test().unwrap();
        svc.set_pending_capture_for_test(&op, test_image()).unwrap();
        {
            let mut rt = runtime.lock().unwrap();
            rt.interaction_state = InteractionState::AwaitingOrbReady;
        }
        let captured = svc.handle_orb_acknowledgement(&op).unwrap();
        svc.cancel_interaction(None).unwrap();
        let err = svc
            .apply_preparation_result(&op, ImageService::prepare_selected_image(&op, &captured))
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Cancelled);
        assert!(rt.current_operation_id.is_none());
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn m2_capture_hides_window_before_screen_capture_and_restores_after() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let backend = Arc::new(ScriptedBackend {
            result: Ok(test_image()),
            events: events.clone(),
        });
        let (svc, capture_workflow, _runtime) = make_service_with_backend(backend);
        let op = svc.begin_for_test().unwrap();
        let window: Arc<dyn crate::services::window_service::CaptureWindow> =
            Arc::new(RecordingWindow {
                events: events.clone(),
            });
        let (done_tx, done_rx) = mpsc::channel();
        tauri::async_runtime::spawn(async move {
            let result = capture_workflow.run_m2_capture(&op, window).await;
            done_tx.send(result).unwrap();
        });
        assert!(
            done_rx
                .recv_timeout(Duration::from_secs(5))
                .unwrap()
                .is_ok()
        );
        assert_eq!(
            *events.lock().unwrap(),
            vec!["hide", "capture", "show", "focus"]
        );
    }

    #[test]
    fn start_interaction_with_handler_full_flow_prepares_image() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let backend = Arc::new(ScriptedBackend {
            result: Ok(test_image()),
            events: events.clone(),
        });
        let (svc, _capture_workflow, runtime) = make_service_with_backend(backend);
        let window: Arc<dyn crate::services::window_service::CaptureWindow> =
            Arc::new(RecordingWindow {
                events: events.clone(),
            });
        let (started_tx, started_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let op = svc
            .start_interaction_with_handler(
                window,
                move |started_op| {
                    started_tx.send(started_op.clone()).unwrap();
                },
                move |_workflow, completed_op, result, failure_applied| {
                    done_tx
                        .send((completed_op, result, failure_applied))
                        .unwrap();
                },
            )
            .unwrap();
        assert_eq!(started_rx.recv_timeout(Duration::from_secs(5)).unwrap(), op);
        {
            let rt = runtime.lock().unwrap();
            assert_eq!(rt.current_operation_id.as_deref(), Some(op.as_str()));
            assert_eq!(rt.interaction_state, InteractionState::Recording);
        }
        let (completed_op, result, failure_applied) =
            done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(completed_op, op);
        assert!(result.is_ok());
        assert!(!failure_applied);
        assert_eq!(
            *events.lock().unwrap(),
            vec!["hide", "capture", "show", "focus"]
        );
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some(op.as_str()));
        assert_eq!(rt.interaction_state, InteractionState::Recording);
        assert!(rt.pending.is_none());
        assert_eq!(rt.prepared.as_ref().unwrap().operation_id, op);
    }

    #[test]
    fn capture_failure_emits_only_failure_and_clears_runtime() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let backend = Arc::new(ScriptedBackend {
            result: Err(AppError::new(
                AppErrorCode::CapturePermissionDenied,
                "Screen capture permission was denied.",
            )),
            events: events.clone(),
        });
        let (svc, _capture_workflow, runtime) = make_service_with_backend(backend);
        let window: Arc<dyn crate::services::window_service::CaptureWindow> =
            Arc::new(RecordingWindow {
                events: events.clone(),
            });
        let (done_tx, done_rx) = mpsc::channel();
        let _op = svc
            .start_interaction_with_handler(
                window,
                |_| {},
                move |_workflow, op, result, failure_applied| {
                    done_tx.send((op, result, failure_applied)).unwrap();
                },
            )
            .unwrap();
        let (_op, result, failure_applied) = done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(
            result.unwrap_err().code,
            AppErrorCode::CapturePermissionDenied
        );
        assert!(failure_applied);
        assert_eq!(
            *events.lock().unwrap(),
            vec!["hide", "capture", "show", "focus"]
        );
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Failed);
        assert!(rt.current_operation_id.is_none());
        assert!(rt.pending.is_none());
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn complete_preparation_failure_clears_runtime() {
        let (svc, runtime) = make_service();
        let op = svc.begin_for_test().unwrap();
        svc.set_pending_capture_for_test(
            &op,
            CapturedImage {
                rgba: vec![0; 3],
                width: 2,
                height: 2,
            },
        )
        .unwrap();
        {
            let mut rt = runtime.lock().unwrap();
            rt.interaction_state = InteractionState::AwaitingOrbReady;
        }
        let captured = svc.handle_orb_acknowledgement(&op).unwrap();
        let (prep_tx, prep_rx) = mpsc::channel();
        let prep_svc = svc.clone();
        let prep_op = op.clone();
        tauri::async_runtime::spawn(async move {
            let result = prep_svc.complete_preparation(&prep_op, captured).await;
            prep_tx.send(result).unwrap();
        });
        let err = prep_rx
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Failed);
        assert!(rt.current_operation_id.is_none());
        assert!(rt.pending.is_none());
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn shortcut_action_maps_every_interaction_state() {
        let (svc, runtime) = make_service();
        assert_eq!(
            svc.shortcut_action().unwrap(),
            ShortcutAction::StartInteraction
        );

        for state in [
            InteractionState::Capturing,
            InteractionState::AwaitingOrbReady,
            InteractionState::Processing,
            InteractionState::Ready,
        ] {
            runtime.lock().unwrap().interaction_state = state;
            assert_eq!(
                svc.shortcut_action().unwrap(),
                ShortcutAction::CancelPending
            );
        }

        for state in [
            InteractionState::Recording,
            InteractionState::Stopped,
            InteractionState::Idle,
            InteractionState::Cancelled,
            InteractionState::Failed,
        ] {
            runtime.lock().unwrap().interaction_state = state;
            let expected = if state == InteractionState::Recording {
                ShortcutAction::StopRecording
            } else {
                ShortcutAction::StartInteraction
            };
            assert_eq!(svc.shortcut_action().unwrap(), expected);
        }
    }

    #[test]
    fn start_recording_requires_ready_and_matching_operation() {
        let (svc, runtime) = make_service();
        assert_eq!(
            svc.start_recording("cap_1").unwrap_err().code,
            AppErrorCode::OperationCancelled
        );

        prepare_recording_state(&svc, "cap_1");
        runtime.lock().unwrap().interaction_state = InteractionState::Processing;
        assert_eq!(
            svc.start_recording("cap_1").unwrap_err().code,
            AppErrorCode::InvalidInput
        );
        assert_eq!(
            svc.start_recording("cap_2").unwrap_err().code,
            AppErrorCode::OperationCancelled
        );
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Processing
        );
    }

    #[test]
    fn start_recording_emits_started_and_rejects_double_start() {
        let (svc, runtime) = make_service();
        let collector = RecordingEventCollector::default();
        svc.set_recording_event_sink(Arc::new(collector.clone()));
        prepare_recording_state(&svc, "cap_1");

        svc.start_recording("cap_1").unwrap();
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Recording
        );
        assert_eq!(
            collector.events(),
            vec![RecordingEvent::Started(RecordingStartedPayload {
                operation_id: "cap_1".into(),
                max_duration_secs: 60,
            })]
        );
        assert_eq!(
            svc.start_recording("cap_1").unwrap_err().code,
            AppErrorCode::InvalidInput
        );
        assert_eq!(collector.events().len(), 1);
    }

    #[test]
    fn user_stop_triggers_one_fake_transcription_pipeline() {
        let calls = Arc::new(AtomicUsize::new(0));
        let engine = Arc::new(FakeTranscriptionEngine {
            calls: calls.clone(),
            result: Ok("deterministic transcript".into()),
        });
        let (svc, _runtime) = make_service_with_transcription(engine);
        let collector = TranscriptionEventCollector::default();
        svc.set_transcription_event_sink(Arc::new(collector.clone()));
        prepare_recording_state(&svc, "cap_transcribe");
        svc.start_recording("cap_transcribe").unwrap();

        svc.stop_recording(Some("cap_transcribe")).unwrap();
        assert!(collector.wait_for_count(2));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(collector.events().len(), 2);
        assert!(matches!(
            collector.events()[0],
            TranscriptionEvent::Started(_)
        ));
        assert!(matches!(
            collector.events()[1],
            TranscriptionEvent::Completed(ref payload)
                if payload.operation_id == "cap_transcribe"
                    && payload.transcript == "deterministic transcript"
        ));

        svc.stop_recording(Some("cap_transcribe")).unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn automatic_timeout_uses_fake_transcription_pipeline() {
        let calls = Arc::new(AtomicUsize::new(0));
        let engine = Arc::new(FakeTranscriptionEngine {
            calls: calls.clone(),
            result: Ok("timeout transcript".into()),
        });
        let (svc, _runtime) = make_service_with_transcription(engine);
        let collector = TranscriptionEventCollector::default();
        svc.set_transcription_event_sink(Arc::new(collector.clone()));
        prepare_recording_state(&svc, "cap_timeout");
        svc.start_recording("cap_timeout").unwrap();

        svc.handle_recording_timeout("cap_timeout");
        assert!(collector.wait_for_count(2));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(matches!(
            collector.events()[1],
            TranscriptionEvent::Completed(ref payload)
                if payload.operation_id == "cap_timeout"
                    && payload.transcript == "timeout transcript"
        ));
    }

    #[test]
    fn fake_missing_model_failure_is_published_safely() {
        let calls = Arc::new(AtomicUsize::new(0));
        let engine = Arc::new(FakeTranscriptionEngine {
            calls: calls.clone(),
            result: Err(AppError::new(
                AppErrorCode::WhisperModelUnavailable,
                "No Whisper model is loaded.",
            )),
        });
        let (svc, _runtime) = make_service_with_transcription(engine);
        let collector = TranscriptionEventCollector::default();
        svc.set_transcription_event_sink(Arc::new(collector.clone()));
        prepare_recording_state(&svc, "cap_missing_model");
        svc.start_recording("cap_missing_model").unwrap();

        svc.stop_recording(Some("cap_missing_model")).unwrap();
        assert!(collector.wait_for_count(2));
        assert!(matches!(
            collector.events()[1],
            TranscriptionEvent::Failed(ref payload)
                if payload.operation_id == "cap_missing_model"
                    && payload.code == AppErrorCode::WhisperModelUnavailable
        ));
    }

    #[test]
    fn stop_recording_is_idempotent_and_retains_buffer() {
        let (svc, runtime) = make_service();
        let collector = RecordingEventCollector::default();
        svc.set_recording_event_sink(Arc::new(collector.clone()));
        prepare_recording_state(&svc, "cap_1");
        svc.start_recording("cap_1").unwrap();

        let stopped = svc.stop_recording(Some("cap_1")).unwrap().unwrap();
        assert_eq!(stopped.operation_id, "cap_1");
        assert_eq!(stopped.frames, 10);
        assert_eq!(stopped.channels, 1);
        assert_eq!(stopped.sample_rate, 44_100);
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Stopped
        );
        assert_eq!(
            collector.events().last(),
            Some(&RecordingEvent::Stopped(stopped.clone()))
        );

        assert_eq!(svc.stop_recording(Some("cap_1")).unwrap(), None);
        assert_eq!(svc.stop_recording(None).unwrap(), None);
        assert_eq!(collector.events().len(), 2);

        let buffer = svc.take_retained_audio("cap_1").unwrap();
        assert_eq!(buffer.samples.len(), 10);
        assert!(svc.take_retained_audio("cap_1").is_none());
    }

    #[test]
    fn stop_recording_rejects_stale_and_superseded_operations() {
        let (svc, runtime) = make_service();
        assert_eq!(svc.stop_recording(None).unwrap(), None);
        assert_eq!(
            svc.stop_recording(Some("cap_1")).unwrap_err().code,
            AppErrorCode::OperationCancelled
        );

        prepare_recording_state(&svc, "cap_1");
        svc.start_recording("cap_1").unwrap();
        assert_eq!(
            svc.stop_recording(Some("cap_2")).unwrap_err().code,
            AppErrorCode::OperationCancelled
        );
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Recording
        );
        svc.stop_recording(Some("cap_1")).unwrap();
        assert_eq!(
            svc.stop_recording(Some("cap_2")).unwrap_err().code,
            AppErrorCode::OperationCancelled
        );
    }

    #[test]
    fn stale_timeout_does_not_stop_newer_recording() {
        let (svc, runtime) = make_service();
        prepare_recording_state(&svc, "cap_1");
        svc.start_recording("cap_1").unwrap();

        svc.handle_recording_timeout("cap_1");
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Stopped
        );

        prepare_recording_state(&svc, "cap_2");
        svc.start_recording("cap_2").unwrap();
        svc.handle_recording_timeout("cap_1");
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Recording
        );
        assert!(svc.take_retained_audio("cap_1").is_none());

        svc.handle_recording_timeout("cap_2");
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Stopped
        );
        assert!(svc.take_retained_audio("cap_2").is_some());
    }

    #[test]
    fn cancellation_and_new_interaction_discard_retained_audio() {
        let (svc, runtime) = make_service();
        prepare_recording_state(&svc, "cap_1");
        svc.start_recording("cap_1").unwrap();
        svc.stop_recording(None).unwrap();
        assert!(svc.take_retained_audio("cap_1").is_some());

        svc.cancel_interaction(Some("cap_1")).unwrap();
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Cancelled
        );
        assert_eq!(
            svc.audio_service.lock().unwrap().state(),
            &crate::services::audio_service::RecordingState::Idle
        );

        prepare_recording_state(&svc, "cap_2");
        svc.start_recording("cap_2").unwrap();
        svc.stop_recording(None).unwrap();
        svc.begin_interaction().unwrap();
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Capturing
        );
        assert_eq!(
            svc.audio_service.lock().unwrap().state(),
            &crate::services::audio_service::RecordingState::Idle
        );
    }

    #[test]
    fn recording_start_failure_emits_safe_error_and_clears_state() {
        let audio = AudioService::new(
            crate::services::audio_service::RecordingPolicy {
                max_duration_secs: 60,
            },
            Some(Box::new(FailingAudioBackend)),
        );
        let svc = make_service_with_audio(audio);
        let collector = RecordingEventCollector::default();
        svc.set_recording_event_sink(Arc::new(collector.clone()));
        prepare_recording_state(&svc, "cap_1");

        let err = svc.start_recording("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::AudioDeviceUnavailable);
        assert!(!err.message.contains("secret"));
        assert!(!err.message.contains("CPAL"));
        assert_eq!(
            svc.runtime_snapshot().unwrap().interaction_state,
            InteractionState::Failed
        );
        assert_eq!(
            collector.events(),
            vec![RecordingEvent::Failed(RecordingFailedPayload {
                operation_id: "cap_1".into(),
                code: AppErrorCode::AudioDeviceUnavailable,
                message: err.message,
            })]
        );
    }

    #[test]
    fn recording_snapshot_exposes_only_safe_metadata() {
        let (svc, runtime) = make_service();
        let snapshot = svc.recording_snapshot().unwrap();
        assert_eq!(snapshot.state, RecordingSnapshotState::Idle);
        assert_eq!(snapshot.max_duration_secs, 60);

        prepare_recording_state(&svc, "cap_1");
        svc.start_recording("cap_1").unwrap();
        let snapshot = svc.recording_snapshot().unwrap();
        assert_eq!(snapshot.state, RecordingSnapshotState::Recording);
        assert_eq!(snapshot.operation_id.as_deref(), Some("cap_1"));

        svc.stop_recording(None).unwrap();
        assert_eq!(
            svc.recording_snapshot().unwrap().state,
            RecordingSnapshotState::Stopped
        );
        assert_eq!(
            runtime.lock().unwrap().interaction_state,
            InteractionState::Stopped
        );
    }

    #[test]
    fn claim_submission_retrieves_prepared_screenshot_for_valid_operation() {
        let (svc, runtime) = make_service();
        let png = vec![0x89, b'P', b'N', b'G', 1, 2, 3];
        svc.set_prepared_for_test("cap_1", png.clone()).unwrap();

        let prepared = svc.claim_submission_and_take_prepared("cap_1").unwrap();
        assert_eq!(prepared.operation_id, "cap_1");
        assert_eq!(prepared.bytes, png);
        assert_eq!(
            runtime.lock().unwrap().prepared.as_ref().unwrap().bytes,
            png
        );
    }

    #[test]
    fn claim_submission_rejects_wrong_operation_id() {
        let (svc, _runtime) = make_service();
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        let err = svc.claim_submission_and_take_prepared("cap_2").unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
    }

    #[test]
    fn claim_submission_rejects_cancelled_operation_id() {
        let (svc, _runtime) = make_service();
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        svc.cancel_interaction(Some("cap_1")).unwrap();

        let err = svc.claim_submission_and_take_prepared("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
    }

    #[test]
    fn claim_submission_rejects_non_stopped_interaction() {
        let (svc, runtime) = make_service();
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        runtime.lock().unwrap().interaction_state = InteractionState::Recording;

        let err = svc.claim_submission_and_take_prepared("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn claim_submission_rejects_missing_prepared_image() {
        let (svc, runtime) = make_service();
        runtime.lock().unwrap().current_operation_id = Some("cap_1".to_string());
        runtime.lock().unwrap().interaction_state = InteractionState::Stopped;

        let err = svc.claim_submission_and_take_prepared("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn claim_submission_rejects_prepared_operation_mismatch() {
        let (svc, runtime) = make_service();
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        runtime
            .lock()
            .unwrap()
            .prepared
            .as_mut()
            .unwrap()
            .operation_id = "cap_2".to_string();

        let err = svc.claim_submission_and_take_prepared("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
    }

    #[test]
    fn cancel_interaction_clears_prepared_screenshot_and_submission_claim() {
        let (svc, runtime) = make_service();
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        svc.claim_submission_and_take_prepared("cap_1").unwrap();

        svc.cancel_interaction(Some("cap_1")).unwrap();

        assert!(runtime.lock().unwrap().prepared.is_none());
        assert!(!svc.is_submission_still_active("cap_1").unwrap());
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        assert!(svc.claim_submission_and_take_prepared("cap_1").is_ok());
    }

    #[test]
    fn duplicate_submission_claim_is_rejected() {
        let (svc, _runtime) = make_service();
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        svc.claim_submission_and_take_prepared("cap_1").unwrap();

        let err = svc.claim_submission_and_take_prepared("cap_1").unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn release_submission_claim_allows_retry_after_failure() {
        let (svc, _runtime) = make_service();
        svc.set_prepared_for_test("cap_1", vec![1, 2, 3]).unwrap();
        svc.claim_submission_and_take_prepared("cap_1").unwrap();
        svc.release_submission_claim("cap_1");

        assert!(svc.claim_submission_and_take_prepared("cap_1").is_ok());
    }

    #[test]
    fn new_interaction_cannot_access_previous_screenshot() {
        let (svc, runtime) = make_service();
        svc.set_prepared_for_test("cap_9", vec![1, 2, 3]).unwrap();
        svc.claim_submission_and_take_prepared("cap_9").unwrap();

        svc.begin_interaction().unwrap();

        assert!(runtime.lock().unwrap().prepared.is_none());
        let err = svc.claim_submission_and_take_prepared("cap_9").unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        let new_op = runtime
            .lock()
            .unwrap()
            .current_operation_id
            .clone()
            .unwrap();
        let err = svc.claim_submission_and_take_prepared(&new_op).unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
    }

    struct GatedBackend {
        release: Arc<Mutex<mpsc::Receiver<()>>>,
        events: Arc<Mutex<Vec<&'static str>>>,
    }

    impl CaptureBackend for GatedBackend {
        fn list_monitors(&self) -> Result<Vec<MonitorMetadata>, AppError> {
            Ok(vec![MonitorMetadata {
                id: 1,
                name: Some("Mock monitor".into()),
                x: 0,
                y: 0,
                width: 2,
                height: 2,
                scale_factor: 1.0,
                is_primary: true,
            }])
        }

        fn capture_monitor(&self, _monitor: &MonitorMetadata) -> Result<CapturedImage, AppError> {
            self.events.lock().unwrap().push("capture");
            self.release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .map_err(|_| AppError::internal())?;
            Ok(test_image())
        }
    }

    #[test]
    fn recording_starts_before_background_capture_finishes() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let (release_tx, release_rx) = mpsc::channel();
        let backend = Arc::new(GatedBackend {
            release: Arc::new(Mutex::new(release_rx)),
            events: events.clone(),
        });
        let (svc, _capture_workflow, runtime) = make_service_with_backend(backend);
        let collector = RecordingEventCollector::default();
        svc.set_recording_event_sink(Arc::new(collector.clone()));
        let window: Arc<dyn crate::services::window_service::CaptureWindow> =
            Arc::new(RecordingWindow {
                events: events.clone(),
            });
        let (done_tx, done_rx) = mpsc::channel();

        let op = svc
            .start_interaction_with_handler(
                window,
                |_| {},
                move |_svc, op, result, failed| {
                    done_tx.send((op, result, failed)).unwrap();
                },
            )
            .unwrap();

        {
            let rt = runtime.lock().unwrap();
            assert_eq!(rt.current_operation_id.as_deref(), Some(op.as_str()));
            assert_eq!(rt.interaction_state, InteractionState::Recording);
            assert!(rt.prepared.is_none());
        }
        assert!(collector.events().iter().any(|event| matches!(
            event,
            RecordingEvent::Started(payload) if payload.operation_id == op
        )));

        release_tx.send(()).unwrap();
        let (completed_op, result, failure_applied) =
            done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(completed_op, op);
        assert!(result.is_ok());
        assert!(!failure_applied);
        let rt = runtime.lock().unwrap();
        assert_eq!(rt.interaction_state, InteractionState::Recording);
        assert_eq!(rt.prepared.as_ref().unwrap().operation_id, op);
    }

    #[test]
    fn apply_screenshot_prepared_ignores_stale_terminal_and_duplicate_results() {
        let (svc, runtime) = make_service();
        let op = svc.begin_interaction().unwrap();
        let prepared = ImageService::prepare_selected_image(&op, &test_image()).unwrap();

        assert!(
            svc.apply_screenshot_prepared("cap_stale", prepared.clone())
                .unwrap()
                .is_none()
        );
        assert!(runtime.lock().unwrap().prepared.is_none());

        let metadata = svc
            .apply_screenshot_prepared(&op, prepared.clone())
            .unwrap()
            .unwrap();
        assert_eq!(metadata.operation_id, op);
        assert!(
            svc.apply_screenshot_prepared(&op, prepared)
                .unwrap()
                .is_none()
        );

        svc.cancel_interaction(None).unwrap();
        assert!(runtime.lock().unwrap().prepared.is_none());
    }

    #[test]
    fn handle_screenshot_failure_clears_active_interaction_and_ignores_stale() {
        let (svc, runtime) = make_service();
        let op = svc.begin_interaction().unwrap();
        let err = AppError::internal();

        assert!(
            !svc.handle_screenshot_failure("cap_stale", err.clone())
                .unwrap()
        );
        assert_eq!(
            runtime.lock().unwrap().current_operation_id.as_deref(),
            Some(op.as_str())
        );

        assert!(svc.handle_screenshot_failure(&op, err).unwrap());
        let rt = runtime.lock().unwrap();
        assert!(rt.current_operation_id.is_none());
        assert_eq!(rt.interaction_state, InteractionState::Failed);
        assert!(rt.pending.is_none());
        assert!(rt.prepared.is_none());
    }

    #[test]
    fn stale_background_screenshot_does_not_overwrite_new_interaction() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let (release_tx, release_rx) = mpsc::channel();
        let backend = Arc::new(GatedBackend {
            release: Arc::new(Mutex::new(release_rx)),
            events: events.clone(),
        });
        let (svc, _capture_workflow, runtime) = make_service_with_backend(backend);
        let window: Arc<dyn crate::services::window_service::CaptureWindow> =
            Arc::new(RecordingWindow {
                events: events.clone(),
            });
        let (done_tx, done_rx) = mpsc::channel();
        let op1 = svc
            .start_interaction_with_handler(
                window,
                |_| {},
                move |_svc, op, result, failed| {
                    done_tx.send((op, result, failed)).unwrap();
                },
            )
            .unwrap();

        svc.cancel_interaction(None).unwrap();
        let op2 = svc.begin_interaction().unwrap();
        assert_ne!(op1, op2);

        release_tx.send(()).unwrap();
        let (completed_op, result, failure_applied) =
            done_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(completed_op, op1);
        assert_eq!(result.unwrap_err().code, AppErrorCode::OperationCancelled);
        assert!(!failure_applied);

        let rt = runtime.lock().unwrap();
        assert_eq!(rt.current_operation_id.as_deref(), Some(op2.as_str()));
        assert!(rt.prepared.is_none());
    }
}
