use crate::domain::capture::{
    CaptureOperationId, CaptureStatus, CapturedImage, MonitorMetadata, PendingCaptureMetadata,
    PendingScreenshot,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::image_service::ImageService;
use crate::state::app_state::CaptureRuntimeState;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub trait CaptureBackend: Send + Sync {
    fn list_monitors(&self) -> Result<Vec<MonitorMetadata>, AppError>;
    fn capture_monitor(&self, monitor: &MonitorMetadata) -> Result<CapturedImage, AppError>;
}

pub trait CursorPositionProvider: Send + Sync {
    fn cursor_position(&self) -> Option<(i32, i32)>;
}

#[derive(Debug, Clone, Default)]
pub struct SystemCursorPosition;

impl CursorPositionProvider for SystemCursorPosition {
    fn cursor_position(&self) -> Option<(i32, i32)> {
        match mouse_position::mouse_position::Mouse::get_mouse_position() {
            mouse_position::mouse_position::Mouse::Position { x, y } => Some((x, y)),
            mouse_position::mouse_position::Mouse::Error => None,
        }
    }
}

pub fn select_monitor_for_cursor(
    monitors: &[MonitorMetadata],
    cursor: Option<(i32, i32)>,
) -> Result<&MonitorMetadata, AppError> {
    if monitors.is_empty() {
        return Err(AppError::new(
            AppErrorCode::MonitorUnavailable,
            "No monitor was available for capture.",
        ));
    }

    if let Some((x, y)) = cursor
        && let Some(monitor) = monitors.iter().find(|m| {
            let right = i64::from(m.x) + i64::from(m.width);
            let bottom = i64::from(m.y) + i64::from(m.height);
            i64::from(x) >= i64::from(m.x)
                && i64::from(x) < right
                && i64::from(y) >= i64::from(m.y)
                && i64::from(y) < bottom
        })
    {
        return Ok(monitor);
    }

    monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .ok_or_else(|| {
            AppError::new(
                AppErrorCode::MonitorUnavailable,
                "No monitor was available for capture.",
            )
        })
}

#[derive(Debug, Clone, Default)]
pub struct XCapBackend;

impl XCapBackend {
    fn monitor_metadata(monitor: &xcap::Monitor) -> Result<MonitorMetadata, AppError> {
        Ok(MonitorMetadata {
            id: monitor.id().map_err(map_xcap_error)?,
            name: monitor.name().ok(),
            x: monitor.x().map_err(map_xcap_error)?,
            y: monitor.y().map_err(map_xcap_error)?,
            width: monitor.width().map_err(map_xcap_error)?,
            height: monitor.height().map_err(map_xcap_error)?,
            scale_factor: monitor.scale_factor().map_err(map_xcap_error)?,
            is_primary: monitor.is_primary().map_err(map_xcap_error)?,
        })
    }
}

impl CaptureBackend for XCapBackend {
    fn list_monitors(&self) -> Result<Vec<MonitorMetadata>, AppError> {
        let monitors = xcap::Monitor::all().map_err(map_xcap_error)?;
        monitors
            .iter()
            .map(Self::monitor_metadata)
            .collect::<Result<Vec<_>, _>>()
    }

    fn capture_monitor(&self, monitor: &MonitorMetadata) -> Result<CapturedImage, AppError> {
        let monitors = xcap::Monitor::all().map_err(map_xcap_error)?;
        let target = monitors
            .into_iter()
            .find(|m| m.id().ok() == Some(monitor.id))
            .ok_or_else(|| {
                AppError::new(
                    AppErrorCode::MonitorUnavailable,
                    "The selected monitor is no longer available.",
                )
            })?;
        let image = target.capture_image().map_err(map_xcap_error)?;
        let width = image.width();
        let height = image.height();
        let rgba = image.into_raw();
        ImageService::validate_captured_image(width, height, &rgba)?;
        Ok(CapturedImage {
            rgba,
            width,
            height,
        })
    }
}

pub fn map_xcap_error(err: xcap::XCapError) -> AppError {
    let message = err.to_string();
    let lower = message.to_lowercase();
    if lower.contains("permission")
        || lower.contains("denied")
        || lower.contains("not authorized")
        || lower.contains("authoriz")
    {
        return AppError::new(
            AppErrorCode::CapturePermissionDenied,
            "Screen capture permission was denied.",
        );
    }
    if lower.contains("monitor") || lower.contains("display") || lower.contains("not found") {
        return AppError::new(
            AppErrorCode::MonitorUnavailable,
            "The selected monitor is no longer available.",
        );
    }
    AppError::new(
        AppErrorCode::CaptureUnavailable,
        "Screen capture is currently unavailable.",
    )
}

#[derive(Clone)]
pub struct CaptureService {
    backend: Arc<dyn CaptureBackend>,
    runtime: Arc<Mutex<CaptureRuntimeState>>,
    next_operation: Arc<AtomicU64>,
}

impl CaptureService {
    pub fn new(backend: Arc<dyn CaptureBackend>, runtime: Arc<Mutex<CaptureRuntimeState>>) -> Self {
        Self {
            backend,
            runtime,
            next_operation: Arc::new(AtomicU64::new(1)),
        }
    }

    pub fn begin_operation_locked(&self, runtime: &mut CaptureRuntimeState) -> CaptureOperationId {
        let operation_id = format!(
            "cap_{}",
            self.next_operation.fetch_add(1, Ordering::Relaxed)
        );
        runtime.current_operation_id = Some(operation_id.clone());
        runtime.pending = Some(PendingScreenshot {
            operation_id: operation_id.clone(),
            status: CaptureStatus::Capturing,
            monitor: None,
            image: None,
            error_message: None,
        });
        operation_id
    }

    pub fn get_pending_metadata(&self) -> Result<Option<PendingCaptureMetadata>, AppError> {
        let runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        Ok(runtime.pending.as_ref().map(|p| p.metadata()))
    }

    pub fn cancel_operation_locked(
        &self,
        runtime: &mut CaptureRuntimeState,
        operation_id: &str,
    ) -> bool {
        if runtime.current_operation_id.as_deref() != Some(operation_id) {
            return false;
        }
        if let Some(pending) = runtime.pending.as_mut()
            && pending.operation_id == operation_id
        {
            pending.status = CaptureStatus::Cancelled;
            pending.image = None;
        }
        runtime.current_operation_id = None;
        true
    }

    pub fn capture_full_monitor(
        &self,
        cursor: Option<(i32, i32)>,
    ) -> Result<(MonitorMetadata, CapturedImage), AppError> {
        let monitors = self.backend.list_monitors()?;
        let monitor = select_monitor_for_cursor(&monitors, cursor)?.clone();
        let image = self.backend.capture_monitor(&monitor)?;
        ImageService::validate_captured_image(image.width, image.height, &image.rgba)?;
        Ok((monitor, image))
    }

    pub fn complete_capture(
        &self,
        operation_id: &str,
        result: Result<(MonitorMetadata, CapturedImage), AppError>,
    ) -> Result<Option<PendingCaptureMetadata>, AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        if runtime.current_operation_id.as_deref() != Some(operation_id) {
            return Ok(None);
        }

        match result {
            Ok((monitor, image)) => {
                image.validate().map_err(AppError::invalid_input)?;
                let pending = PendingScreenshot {
                    operation_id: operation_id.to_string(),
                    status: CaptureStatus::Pending,
                    monitor: Some(monitor),
                    image: Some(image),
                    error_message: None,
                };
                let meta = pending.metadata();
                runtime.pending = Some(pending);
                runtime.current_operation_id = None;
                Ok(Some(meta))
            }
            Err(err) => {
                let status = if err.code == AppErrorCode::OperationCancelled {
                    CaptureStatus::Cancelled
                } else {
                    CaptureStatus::Failed
                };
                let pending = PendingScreenshot {
                    operation_id: operation_id.to_string(),
                    status,
                    monitor: None,
                    image: None,
                    error_message: Some(err.message.clone()),
                };
                runtime.pending = Some(pending);
                runtime.current_operation_id = None;
                Err(err)
            }
        }
    }

    /// M2: stores capture result but preserves current_operation_id for interaction lifecycle.
    /// M2: stores capture result but preserves current_operation_id for interaction lifecycle.
    pub fn complete_capture_preserve_operation(
        &self,
        operation_id: &str,
        result: Result<(MonitorMetadata, CapturedImage), AppError>,
    ) -> Result<Option<PendingCaptureMetadata>, AppError> {
        let mut runtime = self.runtime.lock().map_err(|_| AppError::internal())?;
        if runtime.current_operation_id.as_deref() != Some(operation_id) {
            return Ok(None);
        }

        match result {
            Ok((monitor, image)) => {
                image.validate().map_err(AppError::invalid_input)?;
                let pending = PendingScreenshot {
                    operation_id: operation_id.to_string(),
                    status: CaptureStatus::Pending,
                    monitor: Some(monitor),
                    image: Some(image),
                    error_message: None,
                };
                let meta = pending.metadata();
                runtime.pending = Some(pending);
                // Preserve current_operation_id for M2 lifecycle.
                Ok(Some(meta))
            }
            Err(err) => {
                let status = if err.code == AppErrorCode::OperationCancelled {
                    CaptureStatus::Cancelled
                } else {
                    CaptureStatus::Failed
                };
                let pending = PendingScreenshot {
                    operation_id: operation_id.to_string(),
                    status,
                    monitor: None,
                    image: None,
                    error_message: Some(err.message.clone()),
                };
                runtime.pending = Some(pending);
                // Preserve current_operation_id for M2 lifecycle.
                Err(err)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::capture::CaptureStatus;
    use std::sync::{Arc, Mutex};

    type MockCaptureResult = Result<CapturedImage, AppError>;

    #[derive(Clone)]
    struct MockBackend {
        monitors: Vec<MonitorMetadata>,
        result: Arc<Mutex<Option<MockCaptureResult>>>,
        captured_monitor_ids: Arc<Mutex<Vec<u32>>>,
    }

    impl MockBackend {
        fn ok() -> Self {
            Self {
                monitors: vec![MockBackend::primary_monitor()],
                result: Arc::new(Mutex::new(Some(Ok(CapturedImage {
                    rgba: vec![0; 16],
                    width: 2,
                    height: 2,
                })))),
                captured_monitor_ids: Arc::new(Mutex::new(Vec::new())),
            }
        }

        fn primary_monitor() -> MonitorMetadata {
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

        fn secondary_monitor() -> MonitorMetadata {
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

        fn err(code: AppErrorCode, msg: &str) -> Self {
            Self {
                monitors: vec![Self::primary_monitor()],
                result: Arc::new(Mutex::new(Some(Err(AppError::new(code, msg))))),
                captured_monitor_ids: Arc::new(Mutex::new(Vec::new())),
            }
        }
    }

    impl CaptureBackend for MockBackend {
        fn list_monitors(&self) -> Result<Vec<MonitorMetadata>, AppError> {
            Ok(self.monitors.clone())
        }

        fn capture_monitor(&self, monitor: &MonitorMetadata) -> Result<CapturedImage, AppError> {
            self.captured_monitor_ids.lock().unwrap().push(monitor.id);
            self.result
                .lock()
                .unwrap()
                .take()
                .unwrap_or_else(|| Err(AppError::internal()))
        }
    }

    fn service(backend: MockBackend) -> (CaptureService, Arc<Mutex<CaptureRuntimeState>>) {
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));
        (
            CaptureService::new(Arc::new(backend), runtime.clone()),
            runtime,
        )
    }

    fn begin(
        svc: &CaptureService,
        runtime: &Arc<Mutex<CaptureRuntimeState>>,
    ) -> CaptureOperationId {
        let mut state = runtime.lock().unwrap();
        svc.begin_operation_locked(&mut state)
    }

    #[test]
    fn selects_monitor_containing_cursor() {
        let monitors = vec![
            MockBackend::primary_monitor(),
            MockBackend::secondary_monitor(),
        ];
        let selected = select_monitor_for_cursor(&monitors, Some((150, 30))).unwrap();
        assert_eq!(selected.id, 2);
    }

    #[test]
    fn selects_primary_monitor_on_cursor_fallback() {
        let monitors = vec![
            MockBackend::primary_monitor(),
            MockBackend::secondary_monitor(),
        ];
        let selected = select_monitor_for_cursor(&monitors, None).unwrap();
        assert_eq!(selected.id, 1);
        let outside = select_monitor_for_cursor(&monitors, Some((9999, 9999))).unwrap();
        assert_eq!(outside.id, 1);
    }

    #[test]
    fn selects_first_monitor_when_no_primary_exists() {
        let mut secondary = MockBackend::secondary_monitor();
        secondary.x = -80;
        let monitors = vec![secondary.clone(), MockBackend::secondary_monitor()];
        let selected = select_monitor_for_cursor(&monitors, None).unwrap();
        assert_eq!(selected.id, secondary.id);
        let on_negative = select_monitor_for_cursor(&monitors, Some((-20, 20))).unwrap();
        assert_eq!(on_negative.id, secondary.id);
    }

    #[test]
    fn rejects_empty_monitor_list() {
        let err = select_monitor_for_cursor(&[], Some((0, 0))).unwrap_err();
        assert_eq!(err.code, AppErrorCode::MonitorUnavailable);
    }

    #[test]
    fn capture_uses_selected_monitor_and_retains_full_resolution_image() {
        let mut backend = MockBackend::ok();
        backend.monitors = vec![
            MockBackend::primary_monitor(),
            MockBackend::secondary_monitor(),
        ];
        let backend = Arc::new(backend);
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));
        let svc = CaptureService::new(backend.clone(), runtime.clone());

        let op = begin(&svc, &runtime);
        let (monitor, image) = svc.capture_full_monitor(Some((150, 30))).unwrap();
        assert_eq!(monitor.id, 2);
        let meta = svc
            .complete_capture(&op, Ok((monitor.clone(), image.clone())))
            .unwrap()
            .unwrap();
        assert_eq!(meta.status, CaptureStatus::Pending);
        assert_eq!(meta.width, Some(image.width));
        assert_eq!(meta.height, Some(image.height));
        let pending = runtime.lock().unwrap().pending.clone().unwrap();
        assert_eq!(pending.image.unwrap().rgba, image.rgba);
        assert_eq!(*backend.captured_monitor_ids.lock().unwrap(), vec![2]);
    }

    #[test]
    fn stores_pending_capture_after_success() {
        let (svc, runtime) = service(MockBackend::ok());
        let op = begin(&svc, &runtime);
        let result = svc.capture_full_monitor(Some((10, 10)));
        let meta = svc.complete_capture(&op, result).unwrap().unwrap();
        assert_eq!(meta.operation_id, op);
        assert_eq!(meta.status, CaptureStatus::Pending);
        assert_eq!(meta.width, Some(2));
    }

    #[test]
    fn stale_operation_does_not_overwrite_newer_pending() {
        let (svc, runtime) = service(MockBackend::ok());
        let old = begin(&svc, &runtime);
        let new = begin(&svc, &runtime);
        let ignored = svc
            .complete_capture(
                &old,
                Ok((
                    MonitorMetadata {
                        id: 1,
                        name: None,
                        x: 0,
                        y: 0,
                        width: 1,
                        height: 1,
                        scale_factor: 1.0,
                        is_primary: true,
                    },
                    CapturedImage {
                        rgba: vec![0, 0, 0, 0],
                        width: 1,
                        height: 1,
                    },
                )),
            )
            .unwrap();
        assert!(ignored.is_none());
        let pending = svc.get_pending_metadata().unwrap().unwrap();
        assert_eq!(pending.operation_id, new);
        assert_eq!(pending.status, CaptureStatus::Capturing);
    }

    #[test]
    fn failed_capture_sets_failed_state() {
        let (svc, runtime) = service(MockBackend::err(
            AppErrorCode::CaptureUnavailable,
            "Screen capture is currently unavailable.",
        ));
        let op = begin(&svc, &runtime);
        let result = svc.capture_full_monitor(None);
        let err = svc.complete_capture(&op, result).unwrap_err();
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        let pending = svc.get_pending_metadata().unwrap().unwrap();
        assert_eq!(pending.status, CaptureStatus::Failed);
    }

    #[test]
    fn map_xcap_error_maps_permission_monitor_and_generic_failures() {
        assert_eq!(
            map_xcap_error(xcap::XCapError::new("Permission denied")).code,
            AppErrorCode::CapturePermissionDenied
        );
        assert_eq!(
            map_xcap_error(xcap::XCapError::new("Monitor not found")).code,
            AppErrorCode::MonitorUnavailable
        );
        assert_eq!(
            map_xcap_error(xcap::XCapError::new("Unexpected capture failure")).code,
            AppErrorCode::CaptureUnavailable
        );
    }
}
