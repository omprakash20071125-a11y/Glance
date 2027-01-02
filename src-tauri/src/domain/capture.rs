use serde::{Deserialize, Serialize};

pub type CaptureOperationId = String;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuickAskMode {
    #[default]
    Solve,
    Explain,
    Summarize,
    Review,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionState {
    #[default]
    Idle,
    Capturing,
    AwaitingOrbReady,
    Processing,
    Ready,
    Recording,
    Stopped,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordingSnapshotState {
    #[default]
    Idle,
    Recording,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureStatus {
    Capturing,
    Pending,
    Failed,
    Cancelled,
    Discarded,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptureWorkflowState {
    #[default]
    Idle,
    Capturing,
    CapturePendingAwaitingVoice,
    SelectionReady,
    Finalizing,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureWorkflowSnapshot {
    pub state: CaptureWorkflowState,
    pub pending: Option<PendingCaptureMetadata>,
    pub prepared: Option<PreparedImageMetadata>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorMetadata {
    pub id: u32,
    pub name: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f32,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingCaptureMetadata {
    pub operation_id: CaptureOperationId,
    pub status: CaptureStatus,
    pub monitor: Option<MonitorMetadata>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedImageMetadata {
    pub operation_id: CaptureOperationId,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub byte_len: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionStartedPayload {
    pub operation_id: CaptureOperationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionScreenshotReadyPayload {
    pub operation_id: CaptureOperationId,
    pub prepared: PreparedImageMetadata,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionFailedPayload {
    pub operation_id: CaptureOperationId,
    pub code: crate::errors::AppErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionAnswerDeltaPayload {
    pub operation_id: CaptureOperationId,
    pub delta: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionSnapshot {
    pub state: InteractionState,
    pub operation_id: Option<CaptureOperationId>,
    pub prepared: Option<PreparedImageMetadata>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStartedPayload {
    pub operation_id: CaptureOperationId,
    pub max_duration_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStoppedPayload {
    pub operation_id: CaptureOperationId,
    pub frames: usize,
    pub channels: u16,
    pub sample_rate: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingFailedPayload {
    pub operation_id: CaptureOperationId,
    pub code: crate::errors::AppErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingSnapshot {
    pub state: RecordingSnapshotState,
    pub operation_id: Option<CaptureOperationId>,
    pub max_duration_secs: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhisperModelState {
    NotInitialized,
    Checking,
    Downloading,
    Loading,
    Ready,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelStatusPayload {
    pub state: WhisperModelState,
    pub message: String,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub progress: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperModelDownloadProgressPayload {
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub progress: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionStartedPayload {
    pub operation_id: CaptureOperationId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionCompletedPayload {
    pub operation_id: CaptureOperationId,
    pub transcript: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptionFailedPayload {
    pub operation_id: CaptureOperationId,
    pub code: crate::errors::AppErrorCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitQuestionResponse {
    pub operation_id: CaptureOperationId,
    pub answer: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OllamaStatusPayload {
    pub reachable: bool,
    pub model_available: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedImage {
    pub operation_id: CaptureOperationId,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub bytes: Vec<u8>,
}

impl PreparedImage {
    pub fn metadata(&self) -> PreparedImageMetadata {
        PreparedImageMetadata {
            operation_id: self.operation_id.clone(),
            width: self.width,
            height: self.height,
            format: self.format.clone(),
            byte_len: self.bytes.len(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CapturedImage {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

impl CapturedImage {
    pub fn validate(&self) -> Result<(), String> {
        crate::services::image_service::ImageService::validate_rgba_dimensions(
            self.width,
            self.height,
            self.rgba.len(),
        )
        .map_err(|err| err.message)
    }
}

#[derive(Debug, Clone)]
pub struct PendingScreenshot {
    pub operation_id: CaptureOperationId,
    pub status: CaptureStatus,
    pub monitor: Option<MonitorMetadata>,
    pub image: Option<CapturedImage>,
    pub error_message: Option<String>,
}

impl PendingScreenshot {
    pub fn metadata(&self) -> PendingCaptureMetadata {
        PendingCaptureMetadata {
            operation_id: self.operation_id.clone(),
            status: self.status,
            monitor: self.monitor.clone(),
            width: self.image.as_ref().map(|img| img.width),
            height: self.image.as_ref().map(|img| img.height),
            error_message: self.error_message.clone(),
        }
    }
}

pub const OCR_MAX_LINES: usize = 150;
pub const OCR_MAX_PROMPT_CHARS: usize = 6000;
pub const OCR_TRUNCATION_MARKER: &str = "[OCR text truncated]";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OcrNormalizedRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl OcrNormalizedRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x: clamp_unit(x),
            y: clamp_unit(y),
            width: clamp_unit(width),
            height: clamp_unit(height),
        }
        .normalized()
    }

    pub fn from_vision_bounding_box(x: f32, y: f32, width: f32, height: f32) -> Self {
        let x = clamp_unit(x);
        let y_bottom_left = clamp_unit(y);
        let width = clamp_unit(width);
        let height = clamp_unit(height);
        let top_left_y = clamp_unit(1.0 - (y_bottom_left + height));
        Self {
            x,
            y: top_left_y,
            width,
            height,
        }
        .normalized()
    }

    fn normalized(mut self) -> Self {
        if self.x + self.width > 1.0 {
            self.width = (1.0 - self.x).max(0.0);
        }
        if self.y + self.height > 1.0 {
            self.height = (1.0 - self.y).max(0.0);
        }
        self
    }
}

fn clamp_unit(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

#[derive(Debug, Clone, PartialEq)]
pub struct OcrLine {
    pub text: String,
    pub confidence: f32,
    pub bounding_box: OcrNormalizedRect,
}

impl OcrLine {
    pub fn new(text: impl Into<String>, confidence: f32, bounding_box: OcrNormalizedRect) -> Self {
        Self {
            text: text.into(),
            confidence: normalize_confidence(confidence),
            bounding_box,
        }
    }
}

fn normalize_confidence(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OcrResult {
    pub lines: Vec<OcrLine>,
}

impl OcrResult {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrError {
    Unavailable,
    InvalidImage,
    RecognitionFailed,
}

pub fn sort_ocr_lines_reading_order(lines: &mut [OcrLine]) {
    lines.sort_by(|a, b| {
        a.bounding_box
            .y
            .total_cmp(&b.bounding_box.y)
            .then(a.bounding_box.x.total_cmp(&b.bounding_box.x))
            .then(b.confidence.total_cmp(&a.confidence))
            .then(a.text.cmp(&b.text))
    });

    let mut i = 0;
    while i < lines.len() {
        let row_top = lines[i].bounding_box.y;
        let row_bottom = lines[i].bounding_box.y + lines[i].bounding_box.height;
        let mut j = i + 1;
        while j < lines.len() {
            let next = &lines[j].bounding_box;
            let next_bottom = next.y + next.height;
            let overlap = (row_bottom.min(next_bottom) - row_top.max(next.y)).max(0.0);
            let min_height = lines[i]
                .bounding_box
                .height
                .min(next.height)
                .max(f32::EPSILON);
            let same_row = next.y <= row_bottom && overlap >= min_height * 0.5;
            if !same_row {
                break;
            }
            j += 1;
        }
        lines[i..j].sort_by(|a, b| {
            a.bounding_box
                .x
                .total_cmp(&b.bounding_box.x)
                .then(a.bounding_box.y.total_cmp(&b.bounding_box.y))
                .then(b.confidence.total_cmp(&a.confidence))
                .then(a.text.cmp(&b.text))
        });
        i = j;
    }
}

pub fn format_ocr_context(ocr: Option<&OcrResult>, max_chars: usize) -> Option<String> {
    let result = ocr?;
    let mut lines = result
        .lines
        .iter()
        .filter_map(|line| {
            let trimmed = line.text.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        })
        .take(OCR_MAX_LINES)
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return None;
    }

    let mut output = String::new();
    let mut truncated = result.lines.len() > OCR_MAX_LINES;
    for (index, line) in lines.drain(..).enumerate() {
        let separator = if index == 0 { "" } else { "\n" };
        let needed = separator.chars().count() + line.chars().count();
        if output.chars().count() + needed > max_chars {
            truncated = true;
            break;
        }
        if !separator.is_empty() {
            output.push_str(separator);
        }
        output.push_str(&line);
    }

    if output.is_empty() {
        let mut first = result
            .lines
            .iter()
            .filter_map(|line| {
                let trimmed = line.text.trim();
                if trimmed.is_empty() {
                    None
                } else {
                    Some(trimmed.to_string())
                }
            })
            .next()?;
        let marker_len = OCR_TRUNCATION_MARKER.chars().count() + 1;
        let available = max_chars.saturating_sub(marker_len);
        first = first.chars().take(available).collect();
        if first.is_empty() {
            return None;
        }
        output = first;
        truncated = true;
    }

    if truncated && output.chars().count() + 1 + OCR_TRUNCATION_MARKER.chars().count() <= max_chars
    {
        output.push('\n');
        output.push_str(OCR_TRUNCATION_MARKER);
    } else if truncated && !output.ends_with(OCR_TRUNCATION_MARKER) {
        let marker_len = OCR_TRUNCATION_MARKER.chars().count();
        if max_chars >= marker_len {
            output = OCR_TRUNCATION_MARKER.chars().take(max_chars).collect();
        }
    }

    Some(output)
}

#[cfg(test)]
mod tests {
    use super::{
        OCR_MAX_LINES, OCR_MAX_PROMPT_CHARS, OCR_TRUNCATION_MARKER, OcrLine, OcrNormalizedRect,
        OcrResult, format_ocr_context, sort_ocr_lines_reading_order,
    };

    fn line(text: &str, x: f32, y: f32, width: f32, height: f32) -> OcrLine {
        OcrLine::new(text, 0.9, OcrNormalizedRect::new(x, y, width, height))
    }

    #[test]
    fn bounding_box_new_clamps_values() {
        let rect = OcrNormalizedRect::new(-0.2, 1.2, 2.0, -1.0);
        assert_eq!(rect, OcrNormalizedRect::new(0.0, 1.0, 1.0, 0.0));
    }

    #[test]
    fn bounding_box_normalizes_overflow() {
        let rect = OcrNormalizedRect::new(0.8, 0.9, 0.5, 0.4);
        assert!((rect.x - 0.8).abs() < 0.0001);
        assert!((rect.y - 0.9).abs() < 0.0001);
        assert!((rect.width - 0.2).abs() < 0.0001);
        assert!((rect.height - 0.1).abs() < 0.0001);
    }

    #[test]
    fn vision_bounding_box_converts_bottom_left_to_top_left() {
        let rect = OcrNormalizedRect::from_vision_bounding_box(0.1, 0.2, 0.3, 0.4);
        assert!((rect.x - 0.1).abs() < 0.0001);
        assert!((rect.y - 0.4).abs() < 0.0001);
        assert!((rect.width - 0.3).abs() < 0.0001);
        assert!((rect.height - 0.4).abs() < 0.0001);
    }

    #[test]
    fn sort_orders_top_to_bottom_then_left_to_right() {
        let mut lines = vec![
            line("row2-right", 0.5, 0.5, 0.2, 0.1),
            line("row1-left", 0.1, 0.1, 0.2, 0.1),
            line("row2-left", 0.1, 0.5, 0.2, 0.1),
            line("row1-right", 0.6, 0.1, 0.2, 0.1),
        ];

        sort_ocr_lines_reading_order(&mut lines);

        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(
            texts,
            vec!["row1-left", "row1-right", "row2-left", "row2-right"]
        );
    }

    #[test]
    fn sort_groups_lines_with_slight_vertical_offset_in_same_row() {
        let mut lines = vec![
            line("B", 0.4, 0.102, 0.1, 0.05),
            line("A", 0.1, 0.100, 0.1, 0.05),
            line("C", 0.7, 0.101, 0.1, 0.05),
        ];

        sort_ocr_lines_reading_order(&mut lines);

        let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(texts, vec!["A", "B", "C"]);
    }

    #[test]
    fn format_empty_results_returns_none() {
        assert_eq!(format_ocr_context(None, OCR_MAX_PROMPT_CHARS), None);
        assert_eq!(
            format_ocr_context(Some(&OcrResult::default()), OCR_MAX_PROMPT_CHARS),
            None
        );
        let whitespace = OcrResult {
            lines: vec![line("   ", 0.0, 0.0, 0.1, 0.1)],
        };
        assert_eq!(
            format_ocr_context(Some(&whitespace), OCR_MAX_PROMPT_CHARS),
            None
        );
    }

    #[test]
    fn format_preserves_text_and_uses_newlines() {
        let result = OcrResult {
            lines: vec![
                line("SELECT * FROM users;", 0.0, 0.0, 0.2, 0.1),
                line("WHERE id = 42;", 0.0, 0.1, 0.2, 0.1),
            ],
        };

        assert_eq!(
            format_ocr_context(Some(&result), OCR_MAX_PROMPT_CHARS).as_deref(),
            Some("SELECT * FROM users;\nWHERE id = 42;")
        );
    }

    #[test]
    fn format_enforces_line_limit() {
        let lines = (0..(OCR_MAX_LINES + 5))
            .map(|i| line(&format!("line-{i}"), 0.0, i as f32 * 0.001, 0.1, 0.001))
            .collect();
        let result = OcrResult { lines };

        let formatted = format_ocr_context(Some(&result), 20_000).unwrap();
        assert!(formatted.contains("line-0"));
        assert!(formatted.contains(&format!("line-{}", OCR_MAX_LINES - 1)));
        assert!(!formatted.contains(&format!("line-{}", OCR_MAX_LINES)));
        assert!(formatted.ends_with(OCR_TRUNCATION_MARKER));
    }

    #[test]
    fn format_enforces_character_limit_and_adds_marker() {
        let result = OcrResult {
            lines: vec![line(&"a".repeat(50), 0.0, 0.0, 0.1, 0.1)],
        };

        let formatted = format_ocr_context(Some(&result), 30).unwrap();
        assert!(formatted.chars().count() <= 30);
        assert!(formatted.ends_with(OCR_TRUNCATION_MARKER));
    }

    #[test]
    fn format_respects_max_chars_when_no_room_for_full_lines() {
        let result = OcrResult {
            lines: vec![
                line("abcdef", 0.0, 0.0, 0.1, 0.1),
                line("ghijkl", 0.0, 0.1, 0.1, 0.1),
            ],
        };

        let formatted = format_ocr_context(Some(&result), 10).unwrap();
        assert!(formatted.chars().count() <= 10);
        assert!(formatted.contains("abcdef") || formatted.contains(OCR_TRUNCATION_MARKER));
    }
}
