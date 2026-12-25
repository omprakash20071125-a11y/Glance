pub mod app_error;

#[allow(
    unused_imports,
    reason = "AppErrorCode is part of the error module API"
)]
pub use app_error::{AppError, AppErrorCode};
