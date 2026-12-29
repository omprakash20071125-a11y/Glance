use crate::errors::{AppError, AppErrorCode};
use std::sync::{Mutex, OnceLock};
use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

pub const PALETTE_WINDOW_LABEL: &str = "palette";

const PALETTE_WIDTH_LOGICAL: f64 = 575.0;
const PALETTE_TOP_OFFSET_LOGICAL: f64 = 48.0;
const PALETTE_RIGHT_MARGIN_LOGICAL: f64 = 28.0;
const PALETTE_MIN_HEIGHT_LOGICAL: f64 = 180.0;
const PALETTE_MAX_HEIGHT_SCREEN_RATIO: f64 = 0.70;

#[derive(Debug, Clone, Copy)]
struct PhysicalMonitorRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    scale_factor: f64,
}

#[derive(Debug, Clone, Copy)]
struct PaletteShowAnchor {
    left: i32,
    top: i32,
    monitor_x: i32,
    monitor_y: i32,
    monitor_width: i32,
    monitor_height: i32,
    scale_factor: f64,
}

// A process-wide anchor is necessary because Tauri commands may run
// on different threads. thread_local! is not suitable for this state.
static LOCKED_ANCHOR: OnceLock<Mutex<Option<PaletteShowAnchor>>> = OnceLock::new();

fn anchor_store() -> &'static Mutex<Option<PaletteShowAnchor>> {
    LOCKED_ANCHOR.get_or_init(|| Mutex::new(None))
}

fn get_locked_anchor() -> Option<PaletteShowAnchor> {
    anchor_store()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
        .copied()
}

fn set_locked_anchor(anchor: Option<PaletteShowAnchor>) {
    *anchor_store()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = anchor;
}

fn monitor_rect(monitor: &tauri::Monitor) -> PhysicalMonitorRect {
    let position = monitor.position();
    let size = monitor.size();

    PhysicalMonitorRect {
        x: position.x,
        y: position.y,
        width: size.width as i32,
        height: size.height as i32,
        scale_factor: monitor.scale_factor(),
    }
}

/// Select the monitor containing the cursor.
/// Fall back to primary, current, then the first available monitor.
fn select_monitor(window: &WebviewWindow) -> Option<PhysicalMonitorRect> {
    let monitors = window.available_monitors().ok()?;

    if let Ok(cursor) = window.cursor_position() {
        if let Some(monitor) = monitors.iter().find(|monitor| {
            let rect = monitor_rect(monitor);

            cursor.x >= rect.x as f64
                && cursor.x < (rect.x + rect.width) as f64
                && cursor.y >= rect.y as f64
                && cursor.y < (rect.y + rect.height) as f64
        }) {
            return Some(monitor_rect(monitor));
        }
    }

    if let Ok(Some(primary)) = window.primary_monitor() {
        return Some(monitor_rect(&primary));
    }

    if let Ok(Some(current)) = window.current_monitor() {
        return Some(monitor_rect(&current));
    }

    monitors.first().map(monitor_rect)
}

/// Calculate the right-aligned palette position in physical pixels.
fn compute_anchor_position_px(
    monitor: &PhysicalMonitorRect,
    palette_width_logical: f64,
    top_offset_logical: f64,
    right_margin_logical: f64,
) -> (i32, i32) {
    let scale = monitor.scale_factor;

    let palette_width_px = (palette_width_logical * scale).round() as i32;
    let right_margin_px = (right_margin_logical * scale).round() as i32;
    let top_offset_px = (top_offset_logical * scale).round() as i32;

    let left = (monitor.x + monitor.width - palette_width_px - right_margin_px).max(monitor.x);

    let top = monitor.y + top_offset_px;

    (left, top)
}

/// Calculate the palette height in physical pixels.
fn compute_palette_height_px(
    monitor_height_px: i32,
    scale: f64,
    requested_height_logical: f64,
) -> i32 {
    let min_height = (PALETTE_MIN_HEIGHT_LOGICAL * scale).round() as i32;
    let max_height = ((monitor_height_px as f64) * PALETTE_MAX_HEIGHT_SCREEN_RATIO).floor() as i32;

    let requested_height = (requested_height_logical * scale).round() as i32;

    requested_height.clamp(min_height, max_height.max(min_height))
}

/// Determine and lock the monitor anchor for the current show cycle.
///
/// Existing anchors are reused so resizing cannot move the palette
/// to another monitor if the cursor moves.
pub fn position_palette_with_anchor(
    window: &WebviewWindow,
    palette_width_logical: f64,
    top_offset_logical: f64,
    right_margin_logical: f64,
) -> (i32, i32) {
    if let Some(anchor) = get_locked_anchor() {
        return (anchor.left, anchor.top);
    }

    let monitor = select_monitor(window).unwrap_or(PhysicalMonitorRect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        scale_factor: 1.0,
    });

    let (left, top) = compute_anchor_position_px(
        &monitor,
        palette_width_logical,
        top_offset_logical,
        right_margin_logical,
    );

    set_locked_anchor(Some(PaletteShowAnchor {
        left,
        top,
        monitor_x: monitor.x,
        monitor_y: monitor.y,
        monitor_width: monitor.width,
        monitor_height: monitor.height,
        scale_factor: monitor.scale_factor,
    }));

    (left, top)
}

/// Position the palette using its locked physical-pixel anchor.
pub fn position_palette_at_anchor(window: &WebviewWindow, left: i32, top: i32) {
    if let Err(error) = window.set_position(PhysicalPosition::new(left, top)) {
        eprintln!("[GLANCE-PALETTE] set_position failed: {error}");
    }
}

/// Compatibility helper for callers that only need to position the palette.
pub fn position_palette(window: &WebviewWindow) -> (i32, i32) {
    let (left, top) = position_palette_with_anchor(
        window,
        PALETTE_WIDTH_LOGICAL,
        PALETTE_TOP_OFFSET_LOGICAL,
        PALETTE_RIGHT_MARGIN_LOGICAL,
    );

    position_palette_at_anchor(window, left, top);
    (left, top)
}

fn palette_window(app: &AppHandle) -> Result<WebviewWindow, AppError> {
    app.get_webview_window(PALETTE_WINDOW_LABEL).ok_or_else(|| {
        AppError::new(
            AppErrorCode::WindowUnavailable,
            "Glance palette window is unavailable.",
        )
    })
}

fn log_window_state(window: &WebviewWindow, label: &str) {
    let position = window.outer_position().ok();
    let size = window.outer_size().ok();
    let scale = window.scale_factor().ok();

    eprintln!(
        "[GLANCE-PALETTE] {label} label={} position={:?} size={:?} scale={:?}",
        window.label(),
        position.map(|p| (p.x, p.y)),
        size.map(|s| (s.width, s.height)),
        scale
    );
}

// ============================================================
// Tauri commands
// ============================================================

#[tauri::command]
pub fn show_palette(app: AppHandle) -> Result<(), AppError> {
    let window = palette_window(&app)?;

    eprintln!("[GLANCE-PALETTE] show_palette start");
    log_window_state(&window, "before_show");

    // A previous show cycle must not leave an old monitor anchor behind.
    set_locked_anchor(None);

    let (left, top) = position_palette_with_anchor(
        &window,
        PALETTE_WIDTH_LOGICAL,
        PALETTE_TOP_OFFSET_LOGICAL,
        PALETTE_RIGHT_MARGIN_LOGICAL,
    );

    position_palette_at_anchor(&window, left, top);

    window
        .set_size(LogicalSize::new(
            PALETTE_WIDTH_LOGICAL,
            PALETTE_MIN_HEIGHT_LOGICAL,
        ))
        .map_err(|error| {
            eprintln!("[GLANCE-PALETTE] initial set_size failed: {error}");
            AppError::internal()
        })?;

    window.set_always_on_top(true).map_err(|error| {
        eprintln!("[GLANCE-PALETTE] set_always_on_top failed: {error}");
        AppError::internal()
    })?;

    window.show().map_err(|error| {
        eprintln!("[GLANCE-PALETTE] show failed: {error}");
        AppError::internal()
    })?;

    window.set_focus().map_err(|error| {
        eprintln!("[GLANCE-PALETTE] set_focus failed: {error}");
        AppError::internal()
    })?;

    log_window_state(&window, "after_show");
    Ok(())
}

#[tauri::command]
pub fn hide_palette(app: AppHandle) -> Result<(), AppError> {
    let window = palette_window(&app)?;

    hide_palette_window(&window);
    Ok(())
}

/// Internal helper used by the interaction lifecycle.
/// This is deliberately not a Tauri IPC command.
pub fn hide_palette_internal(app: &AppHandle) -> Result<(), AppError> {
    let window = palette_window(app)?;

    hide_palette_window(&window);
    Ok(())
}

fn hide_palette_window(window: &WebviewWindow) {
    set_locked_anchor(None);

    let _ = window.set_size(LogicalSize::new(
        PALETTE_WIDTH_LOGICAL,
        PALETTE_MIN_HEIGHT_LOGICAL,
    ));

    if let Err(error) = window.hide() {
        eprintln!("[GLANCE-PALETTE] hide failed: {error}");
    }
}

#[tauri::command]
pub fn resize_palette(app: AppHandle, requested_height_logical: f64) -> Result<(), AppError> {
    if !requested_height_logical.is_finite() || requested_height_logical <= 0.0 {
        return Err(AppError::internal());
    }

    let window = palette_window(&app)?;

    // Reuse the same anchor and monitor dimensions for every resize.
    let anchor = if let Some(anchor) = get_locked_anchor() {
        anchor
    } else {
        position_palette_with_anchor(
            &window,
            PALETTE_WIDTH_LOGICAL,
            PALETTE_TOP_OFFSET_LOGICAL,
            PALETTE_RIGHT_MARGIN_LOGICAL,
        );

        get_locked_anchor().ok_or_else(AppError::internal)?
    };

    let monitor_height = anchor.monitor_height.max(1);
    let scale = anchor.scale_factor;

    let new_height_px = compute_palette_height_px(monitor_height, scale, requested_height_logical);

    let new_width_px = (PALETTE_WIDTH_LOGICAL * scale).round().max(1.0) as u32;

    window
        .set_size(PhysicalSize::new(new_width_px, new_height_px.max(1) as u32))
        .map_err(|error| {
            eprintln!("[GLANCE-PALETTE] resize set_size failed: {error}");
            AppError::internal()
        })?;

    // Keep the palette at the exact same top/right anchor.
    position_palette_at_anchor(&window, anchor.left, anchor.top);

    log_window_state(&window, "after_resize");
    Ok(())
}

#[tauri::command]
pub fn toggle_palette(app: AppHandle) -> Result<(), AppError> {
    let window = palette_window(&app)?;

    let is_visible = window.is_visible().map_err(|error| {
        eprintln!("[GLANCE-PALETTE] visibility check failed: {error}");
        AppError::internal()
    })?;

    if is_visible {
        hide_palette(app)
    } else {
        show_palette(app)
    }
}

#[tauri::command]
pub fn is_palette_open(app: AppHandle) -> Result<bool, AppError> {
    is_palette_visible(app)
}

/// Internal visibility helper used by Rust interaction code.
pub fn is_palette_visible(app: AppHandle) -> Result<bool, AppError> {
    let window = palette_window(&app)?;

    window.is_visible().map_err(|error| {
        eprintln!("[GLANCE-PALETTE] visibility check failed: {error}");
        AppError::internal()
    })
}

// ============================================================
// Tests
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn physical_monitor(
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        scale_factor: f64,
    ) -> PhysicalMonitorRect {
        PhysicalMonitorRect {
            x,
            y,
            width,
            height,
            scale_factor,
        }
    }

    #[test]
    fn position_anchors_right_edge_with_margin_physical() {
        let monitor = physical_monitor(0, 0, 1920, 1080, 1.0);

        let (left, top) = compute_anchor_position_px(&monitor, 575.0, 48.0, 28.0);

        assert_eq!(left + 575, 1920 - 28);
        assert_eq!(top, 48);
    }

    #[test]
    fn position_accounts_for_scale_factor_physical() {
        let monitor = physical_monitor(0, 0, 3840, 2160, 2.0);

        let (left, top) = compute_anchor_position_px(&monitor, 575.0, 48.0, 28.0);

        assert_eq!(left + 1150, 3840 - 56);
        assert_eq!(top, 96);
    }

    #[test]
    fn position_handles_negative_monitor_origin() {
        let monitor = physical_monitor(-1920, 0, 1920, 1080, 1.0);

        let (left, top) = compute_anchor_position_px(&monitor, 575.0, 48.0, 28.0);

        assert_eq!(left, -603);
        assert_eq!(top, 48);
    }

    #[test]
    fn height_is_clamped_to_minimum() {
        let height = compute_palette_height_px(1080, 1.0, 100.0);

        assert_eq!(height, 180);
    }

    #[test]
    fn height_is_clamped_to_maximum() {
        let height = compute_palette_height_px(1080, 1.0, 1000.0);

        assert_eq!(height, 756);
    }

    #[test]
    fn height_respects_scale_factor() {
        let height = compute_palette_height_px(2160, 2.0, 300.0);

        assert_eq!(height, 600);
    }
}
