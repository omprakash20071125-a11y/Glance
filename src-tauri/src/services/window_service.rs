use crate::errors::{AppError, AppErrorCode};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const MAIN_THREAD_ACK_TIMEOUT: Duration = Duration::from_secs(2);

pub trait CaptureWindow: Send + Sync {
    fn hide(&self) -> Result<(), AppError>;
    fn show(&self) -> Result<(), AppError>;
    fn focus(&self) -> Result<(), AppError>;
}

fn hide_unavailable_error() -> AppError {
    AppError::new(
        AppErrorCode::CaptureUnavailable,
        "Glance window could not be hidden before capture.",
    )
}

fn wait_for_main_thread_ack<T, E>(
    rx: Receiver<Result<T, E>>,
    timeout: Duration,
) -> Result<T, AppError> {
    match rx.recv_timeout(timeout) {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(_))
        | Err(mpsc::RecvTimeoutError::Disconnected)
        | Err(mpsc::RecvTimeoutError::Timeout) => Err(hide_unavailable_error()),
    }
}

pub struct TauriWindowController {
    window: tauri::WebviewWindow,
}

impl TauriWindowController {
    pub fn new(window: tauri::WebviewWindow) -> Self {
        Self { window }
    }

    fn dispatch_main_thread_task<F>(&self, task: F) -> Result<(), AppError>
    where
        F: FnOnce() + Send + 'static,
    {
        self.window
            .run_on_main_thread(task)
            .map_err(|_| hide_unavailable_error())
    }

    fn restore_best_effort(&self) {
        let window = self.window.clone();
        let _ = self.dispatch_main_thread_task(move || {
            let _ = window.show();
            let _ = window.set_focus();
        });
    }

    fn hide_and_acknowledge(&self) -> Result<(), AppError> {
        let result = (|| {
            let window = self.window.clone();
            let (tx, rx) = mpsc::sync_channel(1);
            self.dispatch_main_thread_task(move || {
                let hide_result = window.hide();
                if tx.send(hide_result).is_err() {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            })?;
            wait_for_main_thread_ack(rx, MAIN_THREAD_ACK_TIMEOUT)?;

            let (tx, rx) = mpsc::sync_channel(1);
            self.dispatch_main_thread_task(move || {
                let _ = tx.send(Ok::<(), ()>(()));
            })?;
            wait_for_main_thread_ack(rx, MAIN_THREAD_ACK_TIMEOUT)
        })();

        if result.is_err() {
            self.restore_best_effort();
        }
        result
    }
}

impl CaptureWindow for TauriWindowController {
    fn hide(&self) -> Result<(), AppError> {
        self.hide_and_acknowledge()
    }

    fn show(&self) -> Result<(), AppError> {
        self.window.show().map_err(|_| {
            AppError::new(
                AppErrorCode::CaptureUnavailable,
                "Glance window could not be restored after capture.",
            )
        })
    }

    fn focus(&self) -> Result<(), AppError> {
        self.window.set_focus().map_err(|_| {
            AppError::new(
                AppErrorCode::CaptureUnavailable,
                "Glance window could not be focused after capture.",
            )
        })
    }
}

pub struct WindowRestoreGuard<'a> {
    window: &'a dyn CaptureWindow,
    restored: bool,
}

impl<'a> WindowRestoreGuard<'a> {
    pub fn hide(window: &'a dyn CaptureWindow) -> Result<Self, AppError> {
        window.hide()?;
        Ok(Self {
            window,
            restored: false,
        })
    }

    pub fn restore(mut self) -> Result<(), AppError> {
        self.restored = true;
        self.window.show()?;
        self.window.focus()
    }
}

impl Drop for WindowRestoreGuard<'_> {
    fn drop(&mut self) {
        if !self.restored {
            let _ = self.window.show();
            let _ = self.window.focus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::panic::AssertUnwindSafe;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct MockWindow {
        calls: Arc<Mutex<Vec<&'static str>>>,
        hide_error: bool,
        show_error: bool,
        focus_error: bool,
    }

    impl CaptureWindow for MockWindow {
        fn hide(&self) -> Result<(), AppError> {
            self.calls.lock().unwrap().push("hide");
            if self.hide_error {
                return Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance window could not be hidden before capture.",
                ));
            }
            Ok(())
        }

        fn show(&self) -> Result<(), AppError> {
            self.calls.lock().unwrap().push("show");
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
            if self.focus_error {
                return Err(AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Glance window could not be focused after capture.",
                ));
            }
            Ok(())
        }
    }

    #[test]
    fn hide_and_restore_records_all_operations() {
        let window = MockWindow::default();
        let guard = WindowRestoreGuard::hide(&window).unwrap();
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide"]);
        guard.restore().unwrap();
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
    }

    #[test]
    fn hide_failure_is_reported_without_restore() {
        let window = MockWindow {
            hide_error: true,
            ..Default::default()
        };
        let err = match WindowRestoreGuard::hide(&window) {
            Ok(_) => panic!("expected hide failure"),
            Err(err) => err,
        };
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide"]);
    }

    #[test]
    fn show_failure_is_reported_as_restoration_failure() {
        let window = MockWindow {
            show_error: true,
            ..Default::default()
        };
        let guard = WindowRestoreGuard::hide(&window).unwrap();
        let err = guard.restore().unwrap_err();
        assert!(err.message.contains("could not be restored"));
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show"]);
    }

    #[test]
    fn focus_failure_is_reported_after_successful_show() {
        let window = MockWindow {
            focus_error: true,
            ..Default::default()
        };
        let guard = WindowRestoreGuard::hide(&window).unwrap();
        let err = guard.restore().unwrap_err();
        assert!(err.message.contains("could not be focused"));
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
    }

    #[test]
    fn drop_attempts_restore_on_unwind() {
        let window = MockWindow::default();
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
            let _guard = WindowRestoreGuard::hide(&window).unwrap();
            panic!("simulated blocking task panic");
        }));
        assert!(result.is_err());
        assert_eq!(*window.calls.lock().unwrap(), vec!["hide", "show", "focus"]);
    }

    #[test]
    fn main_thread_ack_returns_success_value() {
        let (tx, rx) = mpsc::sync_channel(1);
        tx.send(Ok::<u32, &'static str>(7)).unwrap();
        assert_eq!(
            wait_for_main_thread_ack(rx, Duration::from_millis(50)).unwrap(),
            7
        );
    }

    #[test]
    fn main_thread_ack_timeout_returns_safe_capture_unavailable_error() {
        let (_tx, rx) = mpsc::sync_channel::<Result<(), &'static str>>(1);
        let err = wait_for_main_thread_ack(rx, Duration::from_millis(20)).unwrap_err();
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        assert_eq!(
            err.message,
            "Glance window could not be hidden before capture."
        );
    }

    #[test]
    fn main_thread_ack_disconnection_returns_safe_error() {
        let (tx, rx) = mpsc::sync_channel::<Result<(), &'static str>>(1);
        drop(tx);
        let err = wait_for_main_thread_ack(rx, Duration::from_millis(50)).unwrap_err();
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        assert_eq!(
            err.message,
            "Glance window could not be hidden before capture."
        );
    }

    #[test]
    fn main_thread_hide_error_is_mapped_to_safe_error() {
        let (tx, rx) = mpsc::sync_channel(1);
        tx.send(Err::<(), &'static str>("internal NSWindow failure 0x7f"))
            .unwrap();
        let err = wait_for_main_thread_ack(rx, Duration::from_millis(50)).unwrap_err();
        assert_eq!(err.code, AppErrorCode::CaptureUnavailable);
        assert_eq!(
            err.message,
            "Glance window could not be hidden before capture."
        );
        assert!(!err.message.contains("0x7f"));
    }

    #[test]
    fn hide_ack_and_event_loop_round_trip_complete_in_order() {
        let calls = Arc::new(Mutex::new(Vec::<&'static str>::new()));
        let (hide_tx, hide_rx) = mpsc::sync_channel(1);
        let (loop_tx, loop_rx) = mpsc::sync_channel(1);
        let (hide_acked_tx, hide_acked_rx) = mpsc::sync_channel(1);
        let (loop_acked_tx, loop_acked_rx) = mpsc::sync_channel(1);
        let calls_for_hide = calls.clone();
        let calls_for_loop = calls.clone();

        let worker = std::thread::spawn(move || {
            wait_for_main_thread_ack::<(), &'static str>(hide_rx, Duration::from_secs(1))?;
            calls_for_hide.lock().unwrap().push("hide_ack");
            hide_acked_tx.send(()).unwrap();
            wait_for_main_thread_ack::<(), &'static str>(loop_rx, Duration::from_secs(1))?;
            calls_for_loop.lock().unwrap().push("event_loop_ack");
            loop_acked_tx.send(()).unwrap();
            Ok::<(), AppError>(())
        });

        calls.lock().unwrap().push("hide_on_main_thread");
        hide_tx.send(Ok::<(), &'static str>(())).unwrap();
        hide_acked_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        calls.lock().unwrap().push("event_loop_round_trip");
        loop_tx.send(Ok::<(), &'static str>(())).unwrap();
        loop_acked_rx.recv_timeout(Duration::from_secs(1)).unwrap();

        worker.join().unwrap().unwrap();
        assert_eq!(
            *calls.lock().unwrap(),
            vec![
                "hide_on_main_thread",
                "hide_ack",
                "event_loop_round_trip",
                "event_loop_ack"
            ]
        );
    }
}
