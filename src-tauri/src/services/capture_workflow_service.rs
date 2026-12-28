use crate::domain::capture::{
    CaptureOperationId, CaptureStatus, CaptureWorkflowSnapshot, CaptureWorkflowState,
    CapturedImage, MonitorMetadata, PendingCaptureMetadata, PreparedImageMetadata,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::capture_service::{CaptureService, CursorPositionProvider};
use crate::services::image_service::ImageService;
use crate::services::window_service::{CaptureWindow, WindowRestoreGuard};
use crate::state::app_state::CaptureRuntimeState;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureWorkflowOutcome {
    Captured,
    DuplicateIgnored,
}

struct CaptureExecution {
    capture_result: Result<(MonitorMetadata, CapturedImage), AppError>,
    restore_error: Option<AppError>,
}

#[derive(Clone)]
pub struct CaptureWorkflowService {
    capture_service: CaptureService,
    runtime: Arc<Mutex<CaptureRuntimeState>>,
    cursor_provider: Arc<dyn CursorPositionProvider>,
    capture_lock: Arc<Mutex<()>>,
}

impl CaptureWorkflowService {
    pub fn new(
        capture_service: CaptureService,
        runtime: Arc<Mutex<CaptureRuntimeState>>,
        cursor_provider: Arc<dyn CursorPositionProvider>,
    ) -> Self {
        Self {
            capture_service,
            runtime,
            cursor_provider,
            capture_lock: Arc::new(Mutex::new(())),
        }
    }

    pub fn snapshot(&self) -> Result<CaptureWorkflowSnapshot, AppError> {
        let runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        Ok(CaptureWorkflowSnapshot {
            state: runtime.workflow_state,
            pending: runtime.pending.as_ref().map(|p| p.metadata()),
            prepared: runtime.prepared.as_ref().map(|p| p.metadata()),
        })
    }

    pub fn get_pending_metadata(&self) -> Result<Option<PendingCaptureMetadata>, AppError> {
        self.capture_service.get_pending_metadata()
    }

    pub async fn start_capture(
        &self,
        window: Arc<dyn CaptureWindow>,
    ) -> Result<CaptureWorkflowOutcome, AppError> {
        let Some(operation_id) = self.begin_capture()? else {
            return Ok(CaptureWorkflowOutcome::DuplicateIgnored);
        };
        self.run_capture(&operation_id, window).await?;
        Ok(CaptureWorkflowOutcome::Captured)
    }

    pub async fn recapture(
        &self,
        window: Arc<dyn CaptureWindow>,
    ) -> Result<PendingCaptureMetadata, AppError> {
        let operation_id = self.begin_recapture()?;
        self.run_capture(&operation_id, window).await
    }

    /// M2: begin a capture operation for interaction lifecycle.
    /// Sets current_operation_id + pending Capturing + workflow Capturing.
    /// Caller (InteractionWorkflowService) owns interaction_state transitions.
    pub fn begin_m2_operation_locked(
        &self,
        runtime: &mut crate::state::app_state::CaptureRuntimeState,
    ) -> Result<CaptureOperationId, AppError> {
        // Caller owns interaction invalidation/reset; keep this method focused on capture op setup.
        runtime.workflow_state = CaptureWorkflowState::Capturing;
        let op = self.capture_service.begin_operation_locked(runtime);
        runtime.pending = Some(crate::domain::capture::PendingScreenshot {
            operation_id: op.clone(),
            status: CaptureStatus::Capturing,
            monitor: None,
            image: None,
            error_message: None,
        });
        runtime.current_operation_id = Some(op.clone());
        Ok(op)
    }

    /// M2: run capture but preserve current_operation_id and do not prepare image.
    pub async fn run_m2_capture(
        &self,
        operation_id: &CaptureOperationId,
        window: Arc<dyn CaptureWindow>,
    ) -> Result<PendingCaptureMetadata, AppError> {
        let cursor = self.cursor_provider.cursor_position();
        let capture_service = self.capture_service.clone();
        let capture_lock = self.capture_lock.clone();
        let blocking_result = tauri::async_runtime::spawn_blocking(move || {
            let _turn = match capture_lock.lock() {
                Ok(guard) => guard,
                Err(_) => {
                    return CaptureExecution {
                        capture_result: Err(AppError::internal()),
                        restore_error: None,
                    };
                }
            };
            let guard = match WindowRestoreGuard::hide(window.as_ref()) {
                Ok(guard) => guard,
                Err(err) => {
                    return CaptureExecution {
                        capture_result: Err(err),
                        restore_error: None,
                    };
                }
            };
            let capture_result = capture_service.capture_full_monitor(cursor);
            let restore_error = guard.restore().err();
            CaptureExecution {
                capture_result,
                restore_error,
            }
        })
        .await;

        let execution = match blocking_result {
            Ok(execution) => execution,
            Err(_) => CaptureExecution {
                capture_result: Err(AppError::internal()),
                restore_error: None,
            },
        };
        let capture_result = execution.capture_result;
        let completed = self
            .capture_service
            .complete_capture_preserve_operation(operation_id, capture_result.clone());
        self.sync_workflow_state_m2_preserve()?;

        if let Some(restore_err) = execution.restore_error {
            return Err(match capture_result {
                Err(capture_err) if capture_err.code != AppErrorCode::Internal => AppError::new(
                    capture_err.code,
                    format!("{} Window restoration also failed.", capture_err.message),
                ),
                _ => restore_err,
            });
        }

        match completed {
            Ok(Some(meta)) => Ok(meta),
            Ok(None) => Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Capture result was superseded by a newer operation.",
            )),
            Err(err) => Err(err),
        }
    }

    fn sync_workflow_state_m2_preserve(&self) -> Result<(), AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        // Do not derive state when an active operation is still owned by interaction lifecycle.
        // But for M2 we keep op id; derive workflow state from pending status when present.
        runtime.workflow_state = match runtime.pending.as_ref().map(|pending| pending.status) {
            Some(CaptureStatus::Capturing) => CaptureWorkflowState::Capturing,
            Some(CaptureStatus::Pending) => CaptureWorkflowState::CapturePendingAwaitingVoice,
            Some(CaptureStatus::Failed) => CaptureWorkflowState::Failed,
            Some(CaptureStatus::Cancelled | CaptureStatus::Discarded) => {
                CaptureWorkflowState::Cancelled
            }
            None => CaptureWorkflowState::Idle,
        };
        Ok(())
    }

    pub fn discard_pending(&self) -> Result<bool, AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        if runtime.workflow_state == CaptureWorkflowState::Finalizing {
            return Err(AppError::new(
                AppErrorCode::InvalidInput,
                "Capture is being finalized. Please try again.",
            ));
        }
        let had = runtime.pending.take().is_some();
        runtime.current_operation_id = None;
        runtime.workflow_state = CaptureWorkflowState::Idle;
        Ok(had)
    }

    pub fn cancel_capture(&self) -> Result<bool, AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        let Some(operation_id) = runtime.current_operation_id.clone() else {
            return Ok(false);
        };
        if runtime.workflow_state != CaptureWorkflowState::Capturing {
            return Ok(false);
        }
        if !self
            .capture_service
            .cancel_operation_locked(&mut runtime, &operation_id)
        {
            return Ok(false);
        }
        runtime.workflow_state = CaptureWorkflowState::Cancelled;
        Ok(true)
    }

    pub async fn finalize_capture_full(
        &self,
        operation_id: &str,
    ) -> Result<PreparedImageMetadata, AppError> {
        self.finalize_capture(operation_id, None).await
    }

    async fn finalize_capture(
        &self,
        operation_id: &str,
        _region: Option<()>,
    ) -> Result<PreparedImageMetadata, AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        let active_match = runtime.current_operation_id.as_deref() == Some(operation_id)
            || (runtime.current_operation_id.is_none()
                && runtime.pending.as_ref().map(|p| p.operation_id.as_str()) == Some(operation_id));
        if !active_match {
            return Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Capture result was superseded by a newer operation.",
            ));
        }
        let image = runtime
            .pending
            .as_mut()
            .and_then(|pending| pending.image.take())
            .ok_or_else(|| {
                AppError::new(AppErrorCode::InvalidInput, "No screenshot is available.")
            })?;
        runtime.workflow_state = CaptureWorkflowState::Finalizing;
        drop(runtime);

        let op = operation_id.to_string();
        let prepared = ImageService::prepare_selected_image(&op, &image)?;
        let metadata = prepared.metadata();

        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        if runtime.current_operation_id.as_deref() == Some(operation_id)
            || (runtime.current_operation_id.is_none()
                && runtime.pending.as_ref().map(|p| p.operation_id.as_str()) == Some(operation_id))
        {
            runtime.prepared = Some(prepared);
            runtime.pending = None;
            runtime.current_operation_id = None;
            runtime.workflow_state = CaptureWorkflowState::Idle;
            Ok(metadata)
        } else {
            // stale finalize completed late; do not overwrite newer state
            Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Capture result was superseded by a newer operation.",
            ))
        }
    }

    fn begin_capture(&self) -> Result<Option<CaptureOperationId>, AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        if matches!(
            runtime.workflow_state,
            CaptureWorkflowState::Capturing | CaptureWorkflowState::CapturePendingAwaitingVoice
        ) {
            return Ok(None);
        }
        runtime.workflow_state = CaptureWorkflowState::Capturing;
        Ok(Some(
            self.capture_service.begin_operation_locked(&mut runtime),
        ))
    }

    fn begin_recapture(&self) -> Result<CaptureOperationId, AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        runtime.current_operation_id = None;
        runtime.pending = None;
        runtime.workflow_state = CaptureWorkflowState::Capturing;
        Ok(self.capture_service.begin_operation_locked(&mut runtime))
    }

    async fn run_capture(
        &self,
        operation_id: &CaptureOperationId,
        window: Arc<dyn CaptureWindow>,
    ) -> Result<PendingCaptureMetadata, AppError> {
        let cursor = self.cursor_provider.cursor_position();
        let capture_service = self.capture_service.clone();
        let capture_lock = self.capture_lock.clone();
        let blocking_result = tauri::async_runtime::spawn_blocking(move || {
            let _turn = match capture_lock.lock() {
                Ok(guard) => guard,
                Err(_) => {
                    return CaptureExecution {
                        capture_result: Err(AppError::internal()),
                        restore_error: None,
                    };
                }
            };
            let guard = match WindowRestoreGuard::hide(window.as_ref()) {
                Ok(guard) => guard,
                Err(err) => {
                    return CaptureExecution {
                        capture_result: Err(err),
                        restore_error: None,
                    };
                }
            };
            let capture_result = capture_service.capture_full_monitor(cursor);
            let restore_error = guard.restore().err();
            CaptureExecution {
                capture_result,
                restore_error,
            }
        })
        .await;

        let execution = match blocking_result {
            Ok(execution) => execution,
            Err(_) => CaptureExecution {
                capture_result: Err(AppError::internal()),
                restore_error: None,
            },
        };
        let capture_result = execution.capture_result;

        let completed = self
            .capture_service
            .complete_capture(operation_id, capture_result.clone());
        self.sync_workflow_state()?;

        if let Some(restore_err) = execution.restore_error {
            return Err(match capture_result {
                Err(capture_err) if capture_err.code != AppErrorCode::Internal => AppError::new(
                    capture_err.code,
                    format!("{} Window restoration also failed.", capture_err.message),
                ),
                _ => restore_err,
            });
        }

        match completed {
            Ok(Some(meta)) => Ok(meta),
            Ok(None) => Err(AppError::new(
                AppErrorCode::OperationCancelled,
                "Capture result was superseded by a newer operation.",
            )),
            Err(err) => Err(err),
        }
    }

    fn sync_workflow_state(&self) -> Result<(), AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        if runtime.current_operation_id.is_some() {
            return Ok(());
        }
        runtime.workflow_state = match runtime.pending.as_ref().map(|pending| pending.status) {
            Some(CaptureStatus::Capturing) => CaptureWorkflowState::Capturing,
            Some(CaptureStatus::Pending) => CaptureWorkflowState::CapturePendingAwaitingVoice,
            Some(CaptureStatus::Failed) => CaptureWorkflowState::Failed,
            Some(CaptureStatus::Cancelled | CaptureStatus::Discarded) => {
                CaptureWorkflowState::Cancelled
            }
            None => CaptureWorkflowState::Idle,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::capture::{CapturedImage, MonitorMetadata};
    use crate::services::capture_service::{CaptureBackend, select_monitor_for_cursor};
    use std::sync::Condvar;
    use std::time::Duration;

    type MockResult = Result<CapturedImage, AppError>;

    struct Gate {
        state: Mutex<GateState>,
        condvar: Condvar,
    }

    #[derive(Default)]
    struct GateState {
        entered: bool,
        release: bool,
    }

    impl Gate {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new(GateState::default()),
                condvar: Condvar::new(),
            })
        }

        fn wait_until_entered(&self) {
            let mut state = self.state.lock().unwrap();
            while !state.entered {
                let (next, _) = self
                    .condvar
                    .wait_timeout(state, Duration::from_secs(5))
                    .unwrap();
                state = next;
                assert!(state.entered, "timed out waiting for capture to start");
            }
        }

        fn enter_and_wait(&self) {
            let mut state = self.state.lock().unwrap();
            state.entered = true;
            self.condvar.notify_all();
            while !state.release {
                let (next, _) = self
                    .condvar
                    .wait_timeout(state, Duration::from_secs(5))
                    .unwrap();
                state = next;
                assert!(state.release, "timed out waiting for gate release");
            }
        }

        fn release(&self) {
            let mut state = self.state.lock().unwrap();
            state.release = true;
            self.condvar.notify_all();
        }
    }

    #[derive(Clone)]
    struct MockBackend {
        monitors: Vec<MonitorMetadata>,
        results: Arc<Mutex<Vec<MockResult>>>,
        captured_monitor_ids: Arc<Mutex<Vec<u32>>>,
        gate: Option<Arc<Gate>>,
        trace: Option<Arc<Mutex<Vec<&'static str>>>>,
        panic: bool,
    }

    impl MockBackend {
        fn primary() -> MonitorMetadata {
            MonitorMetadata {
                id: 1,
                name: Some("Mock primary".into()),
                x: 0,
                y: 0,
                width: 100,
                height: 100,
                scale_factor: 1.0,
                is_primary: true,
            }
        }

        fn secondary() -> MonitorMetadata {
            MonitorMetadata {
                id: 2,
                name: Some("Mock secondary".into()),
                x: 100,
                y: 0,
                width: 80,
                height: 60,
                scale_factor: 2.0,
                is_primary: false,
            }
        }

        fn default_image() -> CapturedImage {
            CapturedImage {
                rgba: vec![42; 16],
                width: 2,
                height: 2,
            }
        }

        fn ok() -> Self {
            Self {
                monitors: vec![Self::primary(), Self::secondary()],
                results: Arc::new(Mutex::new(Vec::new())),
                captured_monitor_ids: Arc::new(Mutex::new(Vec::new())),
                gate: None,
                trace: None,
                panic: false,
            }
        }

        fn err(code: AppErrorCode, message: &str) -> Self {
            let backend = Self::ok();
            backend
                .results
                .lock()
                .unwrap()
                .push(Err(AppError::new(code, message)));
            backend
        }
    }

    impl CaptureBackend for MockBackend {
        fn list_monitors(&self) -> Result<Vec<MonitorMetadata>, AppError> {
            Ok(self.monitors.clone())
        }

        fn capture_monitor(&self, monitor: &MonitorMetadata) -> Result<CapturedImage, AppError> {
            if let Some(gate) = &self.gate {
                gate.enter_and_wait();
            }
            if let Some(trace) = &self.trace {
                trace.lock().unwrap().push("capture");
            }
            if self.panic {
                panic!("simulated capture panic");
            }
            self.captured_monitor_ids.lock().unwrap().push(monitor.id);
            let mut results = self.results.lock().unwrap();
            if results.is_empty() {
                Ok(Self::default_image())
            } else {
                results.remove(0)
            }
        }
    }

    struct MockCursor {
        position: Option<(i32, i32)>,
    }

    impl CursorPositionProvider for MockCursor {
        fn cursor_position(&self) -> Option<(i32, i32)> {
            self.position
        }
    }

    #[derive(Default)]
    struct MockWindow {
        calls: Arc<Mutex<Vec<&'static str>>>,
        hide_error: bool,
        hide_error_on_call: Option<usize>,
        show_error: bool,
        focus_error: bool,
        hide_gate: Option<Arc<Gate>>,
        trace: Option<Arc<Mutex<Vec<&'static str>>>>,
    }

    impl CaptureWindow for MockWindow {
        fn hide(&self) -> Result<(), AppError> {
            let call_number = {
                let mut calls = self.calls.lock().unwrap();
                calls.push("hide");
                calls.iter().filter(|&&call| call == "hide").count()
            };
            if let Some(trace) = &self.trace {
                trace.lock().unwrap().push("hide_start");
            }
            if let Some(gate) = &self.hide_gate {
                gate.enter_and_wait();
            }
            if self.hide_error || self.hide_error_on_call == Some(call_number) {
                return Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance window could not be hidden before capture.",
                ));
            }
            if let Some(trace) = &self.trace {
                trace.lock().unwrap().push("hide_end");
            }
            Ok(())
        }

        fn show(&self) -> Result<(), AppError> {
            self.calls.lock().unwrap().push("show");
            if let Some(trace) = &self.trace {
                trace.lock().unwrap().push("show");
            }
            if self.show_error {
                return Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance window could not be restored after capture.",
                ));
            }
            Ok(())
        }

        fn focus(&self) -> Result<(), AppError> {
            self.calls.lock().unwrap().push("focus");
            if let Some(trace) = &self.trace {
                trace.lock().unwrap().push("focus");
            }
            if self.focus_error {
                return Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance window could not be focused after capture.",
                ));
            }
            Ok(())
        }
    }

    fn wait_for_new_operation(
        runtime: &Arc<Mutex<CaptureRuntimeState>>,
        previous: &CaptureOperationId,
    ) {
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            let current = runtime.lock().unwrap().current_operation_id.clone();
            if current.as_ref().is_some_and(|id| id != previous) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("timed out waiting for recapture operation");
    }

    struct Harness {
        workflow: CaptureWorkflowService,
        capture_service: CaptureService,
        runtime: Arc<Mutex<CaptureRuntimeState>>,
        backend: Arc<MockBackend>,
    }

    impl Harness {
        fn new(backend: MockBackend, cursor: Option<(i32, i32)>) -> Self {
            let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));
            let backend = Arc::new(backend);
            let capture_service = CaptureService::new(backend.clone(), runtime.clone());
            let cursor_provider: Arc<dyn CursorPositionProvider> =
                Arc::new(MockCursor { position: cursor });
            Self {
                workflow: CaptureWorkflowService::new(
                    capture_service.clone(),
                    runtime.clone(),
                    cursor_provider,
                ),
                capture_service,
                runtime,
                backend,
            }
        }
    }

    #[test]
    fn start_capture_stores_pending_and_restores_window() {
        let harness = Harness::new(MockBackend::ok(), Some((150, 30)));
        let window = Arc::new(MockWindow::default());
        let outcome =
            tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone())).unwrap();
        assert_eq!(outcome, CaptureWorkflowOutcome::Captured);
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
        assert_eq!(
            *harness.backend.captured_monitor_ids.lock().unwrap(),
            vec![2]
        );

        let snapshot = harness.workflow.snapshot().unwrap();
        assert_eq!(
            snapshot.state,
            CaptureWorkflowState::CapturePendingAwaitingVoice
        );
        let pending = snapshot.pending.unwrap();
        assert_eq!(pending.status, CaptureStatus::Pending);
        assert_eq!((pending.width, pending.height), (Some(2), Some(2)));
        assert_eq!(pending.monitor.unwrap().id, 2);
        let stored = harness.runtime.lock().unwrap().pending.clone().unwrap();
        assert_eq!(stored.image.unwrap().rgba, vec![42; 16]);
    }

    #[test]
    fn cursor_fallback_selects_primary_monitor() {
        let harness = Harness::new(MockBackend::ok(), None);
        let window = Arc::new(MockWindow::default());
        tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone())).unwrap();
        assert_eq!(
            *harness.backend.captured_monitor_ids.lock().unwrap(),
            vec![1]
        );
    }

    #[test]
    fn duplicate_start_while_busy_is_ignored() {
        let mut backend = MockBackend::ok();
        let gate = Gate::new();
        backend.gate = Some(gate.clone());
        let harness = Arc::new(Harness::new(backend, Some((150, 30))));
        let window = Arc::new(MockWindow::default());

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        gate.wait_until_entered();
        let duplicate =
            tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone())).unwrap();
        assert_eq!(duplicate, CaptureWorkflowOutcome::DuplicateIgnored);
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide"]);

        gate.release();
        assert_eq!(
            first.join().unwrap().unwrap(),
            CaptureWorkflowOutcome::Captured
        );
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::CapturePendingAwaitingVoice
        );
    }

    #[test]
    fn recapture_invalidates_previous_operation_and_replaces_pending() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        let window = Arc::new(MockWindow::default());
        let first =
            tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone())).unwrap();
        assert_eq!(first, CaptureWorkflowOutcome::Captured);
        let first_meta = harness.workflow.get_pending_metadata().unwrap().unwrap();

        let second_meta =
            tauri::async_runtime::block_on(harness.workflow.recapture(window.clone())).unwrap();
        assert_ne!(second_meta.operation_id, first_meta.operation_id);
        assert_eq!(second_meta.status, CaptureStatus::Pending);
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::CapturePendingAwaitingVoice
        );
        let stale = harness
            .capture_service
            .complete_capture(
                &first_meta.operation_id,
                Ok((
                    MockBackend::primary(),
                    CapturedImage {
                        rgba: vec![0; 4],
                        width: 1,
                        height: 1,
                    },
                )),
            )
            .unwrap();
        assert!(stale.is_none());
        assert_eq!(
            harness
                .workflow
                .get_pending_metadata()
                .unwrap()
                .unwrap()
                .operation_id,
            second_meta.operation_id
        );
    }

    #[test]
    fn overlapping_recapture_restores_before_new_hide() {
        let mut backend = MockBackend::ok();
        let gate = Gate::new();
        backend.gate = Some(gate.clone());
        let harness = Arc::new(Harness::new(backend, Some((10, 10))));
        let window = Arc::new(MockWindow::default());

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        gate.wait_until_entered();
        let first_operation_id = harness
            .runtime
            .lock()
            .unwrap()
            .current_operation_id
            .clone()
            .unwrap();

        let second_harness = harness.clone();
        let second_window = window.clone();
        let second = std::thread::spawn(move || {
            tauri::async_runtime::block_on(second_harness.workflow.recapture(second_window.clone()))
        });

        wait_for_new_operation(&harness.runtime, &first_operation_id);
        std::thread::sleep(Duration::from_millis(50));
        gate.release();
        let first_err = first.join().unwrap().unwrap_err();
        assert_eq!(first_err.code, AppErrorCode::OperationCancelled);
        let second_meta = second.join().unwrap().unwrap();
        assert_ne!(second_meta.operation_id, first_operation_id);
        assert_eq!(second_meta.status, CaptureStatus::Pending);
        assert_eq!(
            *window.calls.lock().unwrap(),
            vec!["hide", "show", "focus", "hide", "show", "focus"]
        );
        assert_eq!(
            harness.backend.captured_monitor_ids.lock().unwrap().len(),
            2
        );
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::CapturePendingAwaitingVoice
        );
    }

    #[test]
    fn overlapping_recapture_hide_failure_releases_lock_and_keeps_state_failed() {
        let mut backend = MockBackend::ok();
        let gate = Gate::new();
        backend.gate = Some(gate.clone());
        let harness = Arc::new(Harness::new(backend, Some((10, 10))));
        let window = Arc::new(MockWindow {
            hide_error_on_call: Some(2),
            ..Default::default()
        });

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        gate.wait_until_entered();
        let first_operation_id = harness
            .runtime
            .lock()
            .unwrap()
            .current_operation_id
            .clone()
            .unwrap();
        let second_harness = harness.clone();
        let second_window = window.clone();
        let second = std::thread::spawn(move || {
            tauri::async_runtime::block_on(second_harness.workflow.recapture(second_window.clone()))
        });

        wait_for_new_operation(&harness.runtime, &first_operation_id);
        std::thread::sleep(Duration::from_millis(50));
        gate.release();
        assert_eq!(
            first.join().unwrap().unwrap_err().code,
            AppErrorCode::OperationCancelled
        );
        assert_eq!(
            second.join().unwrap().unwrap_err().code,
            AppErrorCode::CaptureUnavailable
        );
        assert_eq!(
            *window.calls.lock().unwrap(),
            vec!["hide", "show", "focus", "hide"]
        );
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::Failed
        );
    }

    #[test]
    fn discard_pending_releases_image_and_resets_workflow() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        let window = Arc::new(MockWindow::default());
        tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone())).unwrap();
        assert!(harness.workflow.discard_pending().unwrap());
        assert!(!harness.workflow.discard_pending().unwrap());
        let snapshot = harness.workflow.snapshot().unwrap();
        assert_eq!(snapshot.state, CaptureWorkflowState::Idle);
        assert!(snapshot.pending.is_none());
    }

    #[test]
    fn cancel_capture_cancels_in_flight_operation_and_ignores_late_result() {
        let mut backend = MockBackend::ok();
        let gate = Gate::new();
        backend.gate = Some(gate.clone());
        let harness = Arc::new(Harness::new(backend, Some((10, 10))));
        let window = Arc::new(MockWindow::default());

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        gate.wait_until_entered();
        assert!(harness.workflow.cancel_capture().unwrap());
        assert!(!harness.workflow.cancel_capture().unwrap());
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::Cancelled
        );

        gate.release();
        let err = first.join().unwrap().unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        let snapshot = harness.workflow.snapshot().unwrap();
        assert_eq!(snapshot.state, CaptureWorkflowState::Cancelled);
        let pending = snapshot.pending.unwrap();
        assert_eq!(pending.status, CaptureStatus::Cancelled);
        assert!(pending.width.is_none());
        assert!(
            harness
                .runtime
                .lock()
                .unwrap()
                .pending
                .as_ref()
                .unwrap()
                .image
                .is_none()
        );
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
    }

    #[test]
    fn hide_failure_sets_failed_state_without_capturing() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        let window = Arc::new(MockWindow {
            hide_error: true,
            ..Default::default()
        });
        let err = tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone()))
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide"]);
        assert!(
            harness
                .backend
                .captured_monitor_ids
                .lock()
                .unwrap()
                .is_empty()
        );
        let snapshot = harness.workflow.snapshot().unwrap();
        assert_eq!(snapshot.state, CaptureWorkflowState::Failed);
        assert_eq!(snapshot.pending.unwrap().status, CaptureStatus::Failed);
    }

    #[test]
    fn capture_does_not_begin_while_hide_is_pending() {
        let trace = Arc::new(Mutex::new(Vec::new()));
        let hide_gate = Gate::new();
        let mut backend = MockBackend::ok();
        backend.trace = Some(trace.clone());
        let harness = Arc::new(Harness::new(backend, Some((10, 10))));
        let window = Arc::new(MockWindow {
            hide_gate: Some(hide_gate.clone()),
            trace: Some(trace.clone()),
            ..Default::default()
        });

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        hide_gate.wait_until_entered();
        assert_eq!(*trace.lock().unwrap(), vec!["hide_start"]);
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide"]);
        assert!(
            harness
                .backend
                .captured_monitor_ids
                .lock()
                .unwrap()
                .is_empty()
        );

        hide_gate.release();
        assert_eq!(
            first.join().unwrap().unwrap(),
            CaptureWorkflowOutcome::Captured
        );
        assert_eq!(
            *trace.lock().unwrap(),
            vec!["hide_start", "hide_end", "capture", "show", "focus"]
        );
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
        assert_eq!(
            *harness.backend.captured_monitor_ids.lock().unwrap(),
            vec![1]
        );
    }

    #[test]
    fn hide_failure_after_gate_prevents_capture() {
        let trace = Arc::new(Mutex::new(Vec::new()));
        let hide_gate = Gate::new();
        let mut backend = MockBackend::ok();
        backend.trace = Some(trace.clone());
        let harness = Arc::new(Harness::new(backend, Some((10, 10))));
        let window = Arc::new(MockWindow {
            hide_error: true,
            hide_gate: Some(hide_gate.clone()),
            trace: Some(trace.clone()),
            ..Default::default()
        });

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        hide_gate.wait_until_entered();
        assert!(
            harness
                .backend
                .captured_monitor_ids
                .lock()
                .unwrap()
                .is_empty()
        );

        hide_gate.release();
        let err = first.join().unwrap().unwrap_err();
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        assert_eq!(*trace.lock().unwrap(), vec!["hide_start"]);
        assert!(
            harness
                .backend
                .captured_monitor_ids
                .lock()
                .unwrap()
                .is_empty()
        );
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide"]);
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::Failed
        );
    }

    #[test]
    fn gated_hide_capture_failure_restores_window() {
        let trace = Arc::new(Mutex::new(Vec::new()));
        let hide_gate = Gate::new();
        let mut backend = MockBackend::err(
            AppErrorCode::CapturePermissionDenied,
            "Screen capture permission was denied.",
        );
        backend.trace = Some(trace.clone());
        let harness = Arc::new(Harness::new(backend, Some((10, 10))));
        let window = Arc::new(MockWindow {
            hide_gate: Some(hide_gate.clone()),
            trace: Some(trace.clone()),
            ..Default::default()
        });

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        hide_gate.wait_until_entered();
        hide_gate.release();
        let err = first.join().unwrap().unwrap_err();
        assert_eq!(err.code, AppErrorCode::CapturePermissionDenied);
        assert_eq!(
            *trace.lock().unwrap(),
            vec!["hide_start", "hide_end", "capture", "show", "focus"]
        );
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
    }

    #[test]
    fn gated_hide_capture_panic_restores_window() {
        let trace = Arc::new(Mutex::new(Vec::new()));
        let hide_gate = Gate::new();
        let mut backend = MockBackend::ok();
        backend.panic = true;
        backend.trace = Some(trace.clone());
        let harness = Arc::new(Harness::new(backend, Some((10, 10))));
        let window = Arc::new(MockWindow {
            hide_gate: Some(hide_gate.clone()),
            trace: Some(trace.clone()),
            ..Default::default()
        });

        let first_harness = harness.clone();
        let first_window = window.clone();
        let first = std::thread::spawn(move || {
            tauri::async_runtime::block_on(
                first_harness.workflow.start_capture(first_window.clone()),
            )
        });

        hide_gate.wait_until_entered();
        hide_gate.release();
        let err = first.join().unwrap().unwrap_err();
        assert_eq!(err.code, AppErrorCode::Internal);
        assert_eq!(
            *trace.lock().unwrap(),
            vec!["hide_start", "hide_end", "capture", "show", "focus"]
        );
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
    }

    #[test]
    fn capture_failure_restores_window_and_maps_error() {
        let harness = Harness::new(
            MockBackend::err(
                AppErrorCode::CapturePermissionDenied,
                "Screen capture permission was denied.",
            ),
            Some((10, 10)),
        );
        let window = Arc::new(MockWindow::default());
        let err = tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone()))
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::CapturePermissionDenied);
        assert_eq!(err.message, "Screen capture permission was denied.");
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
        let snapshot = harness.workflow.snapshot().unwrap();
        assert_eq!(snapshot.state, CaptureWorkflowState::Failed);
        assert_eq!(snapshot.pending.unwrap().status, CaptureStatus::Failed);
    }

    #[test]
    fn blocking_task_panic_restores_window_and_returns_safe_error() {
        let mut backend = MockBackend::ok();
        backend.panic = true;
        let harness = Harness::new(backend, Some((10, 10)));
        let window = Arc::new(MockWindow::default());
        let err = tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone()))
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::Internal);
        assert_eq!(
            err.message,
            "An unexpected error occurred. Please try again."
        );
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::Failed
        );
    }

    #[test]
    fn restore_failure_is_reported_even_when_capture_succeeds() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        let window = Arc::new(MockWindow {
            show_error: true,
            ..Default::default()
        });
        let err = tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone()))
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        assert!(err.message.contains("could not be restored"));
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show"]);
    }

    #[test]
    fn restore_failure_preserves_capture_error_context() {
        let harness = Harness::new(
            MockBackend::err(
                AppErrorCode::CapturePermissionDenied,
                "Screen capture permission was denied.",
            ),
            Some((10, 10)),
        );
        let window = Arc::new(MockWindow {
            show_error: true,
            ..Default::default()
        });
        let err = tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone()))
            .unwrap_err();
        assert_eq!(err.code, AppErrorCode::CapturePermissionDenied);
        assert!(
            err.message
                .contains("Screen capture permission was denied.")
        );
        assert!(err.message.contains("Window restoration also failed."));
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show"]);
    }

    #[test]
    fn select_monitor_for_cursor_handles_boundary_and_out_of_range() {
        let monitors = vec![MockBackend::primary(), MockBackend::secondary()];
        assert_eq!(
            select_monitor_for_cursor(&monitors, Some((100, 0)))
                .unwrap()
                .id,
            2
        );
        assert_eq!(
            select_monitor_for_cursor(&monitors, Some((180, 60)))
                .unwrap()
                .id,
            1
        );
    }

    #[test]
    fn finalize_capture_full_stores_prepared_and_releases_pending() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        let window = Arc::new(MockWindow::default());
        tauri::async_runtime::block_on(harness.workflow.start_capture(window)).unwrap();
        let pending = harness.workflow.get_pending_metadata().unwrap().unwrap();
        let meta = tauri::async_runtime::block_on(
            harness
                .workflow
                .finalize_capture_full(&pending.operation_id),
        )
        .unwrap();
        assert_eq!(meta.operation_id, pending.operation_id);
        assert_eq!((meta.width, meta.height), (2, 2));
        assert_eq!(meta.format, "png");
        assert!(meta.byte_len > 0);
        let runtime = harness.runtime.lock().unwrap();
        assert!(runtime.pending.is_none());
        assert_eq!(runtime.workflow_state, CaptureWorkflowState::Idle);
        let prepared = runtime.prepared.as_ref().unwrap();
        assert_eq!(prepared.operation_id, pending.operation_id);
        assert_eq!(prepared.bytes.len(), meta.byte_len);
    }

    #[test]
    fn discard_pending_clears_pending_but_keeps_prepared() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        let window = Arc::new(MockWindow::default());
        tauri::async_runtime::block_on(harness.workflow.start_capture(window)).unwrap();
        let pending = harness.workflow.get_pending_metadata().unwrap().unwrap();
        tauri::async_runtime::block_on(
            harness
                .workflow
                .finalize_capture_full(&pending.operation_id),
        )
        .unwrap();
        tauri::async_runtime::block_on(
            harness
                .workflow
                .start_capture(Arc::new(MockWindow::default())),
        )
        .unwrap();
        assert!(harness.workflow.discard_pending().unwrap());
        let runtime = harness.runtime.lock().unwrap();
        assert!(runtime.pending.is_none());
        assert_eq!(runtime.workflow_state, CaptureWorkflowState::Idle);
        assert!(runtime.prepared.is_some());
        assert_eq!(
            runtime.prepared.as_ref().unwrap().operation_id,
            pending.operation_id
        );
    }

    #[test]
    fn duplicate_start_is_ignored_while_capture_pending() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        let window = Arc::new(MockWindow::default());
        tauri::async_runtime::block_on(harness.workflow.start_capture(window.clone())).unwrap();
        let pending = harness.workflow.get_pending_metadata().unwrap().unwrap();
        let outcome =
            tauri::async_runtime::block_on(harness.workflow.start_capture(window)).unwrap();
        assert_eq!(outcome, CaptureWorkflowOutcome::DuplicateIgnored);
        let pending_after = harness.workflow.get_pending_metadata().unwrap().unwrap();
        assert_eq!(pending_after.operation_id, pending.operation_id);
    }

    #[test]
    fn stale_finalize_does_not_overwrite_newer_prepared_image() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        tauri::async_runtime::block_on(
            harness
                .workflow
                .start_capture(Arc::new(MockWindow::default())),
        )
        .unwrap();
        let first = harness.workflow.get_pending_metadata().unwrap().unwrap();
        tauri::async_runtime::block_on(harness.workflow.finalize_capture_full(&first.operation_id))
            .unwrap();

        let second = tauri::async_runtime::block_on(
            harness.workflow.recapture(Arc::new(MockWindow::default())),
        )
        .unwrap();
        let err = tauri::async_runtime::block_on(
            harness.workflow.finalize_capture_full(&first.operation_id),
        )
        .unwrap_err();
        assert_eq!(err.code, AppErrorCode::OperationCancelled);
        let meta = tauri::async_runtime::block_on(
            harness.workflow.finalize_capture_full(&second.operation_id),
        )
        .unwrap();
        assert_eq!(meta.operation_id, second.operation_id);
        assert_eq!(
            harness
                .runtime
                .lock()
                .unwrap()
                .prepared
                .as_ref()
                .unwrap()
                .operation_id,
            second.operation_id
        );
    }

    #[test]
    fn prepared_image_remains_available_after_workflow_resets() {
        let harness = Harness::new(MockBackend::ok(), Some((10, 10)));
        tauri::async_runtime::block_on(
            harness
                .workflow
                .start_capture(Arc::new(MockWindow::default())),
        )
        .unwrap();
        let pending = harness.workflow.get_pending_metadata().unwrap().unwrap();
        tauri::async_runtime::block_on(
            harness
                .workflow
                .finalize_capture_full(&pending.operation_id),
        )
        .unwrap();
        assert_eq!(
            harness.workflow.snapshot().unwrap().state,
            CaptureWorkflowState::Idle
        );
        assert!(harness.workflow.snapshot().unwrap().prepared.is_some());
        assert!(!harness.workflow.discard_pending().unwrap());
        assert!(harness.workflow.snapshot().unwrap().prepared.is_some());
    }
}
