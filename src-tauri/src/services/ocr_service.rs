use crate::domain::capture::{
    OcrError, OcrLine, OcrNormalizedRect, OcrResult, sort_ocr_lines_reading_order,
};

pub trait OcrProvider: Send + Sync {
    fn recognize_png(&self, png_bytes: &[u8]) -> Result<OcrResult, OcrError>;
}

#[derive(Debug, Default)]
pub struct NoopOcrProvider;

impl OcrProvider for NoopOcrProvider {
    fn recognize_png(&self, _png_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        Ok(OcrResult::default())
    }
}

#[derive(Debug, Default)]
pub struct UnavailableOcrService;

impl OcrProvider for UnavailableOcrService {
    fn recognize_png(&self, _png_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        Err(OcrError::Unavailable)
    }
}

#[cfg(target_os = "macos")]
#[derive(Debug, Default)]
pub struct VisionOcrService;

#[cfg(target_os = "macos")]
impl OcrProvider for VisionOcrService {
    fn recognize_png(&self, png_bytes: &[u8]) -> Result<OcrResult, OcrError> {
        recognize_png_with_vision(png_bytes)
    }
}

#[cfg(target_os = "macos")]
fn recognize_png_with_vision(png_bytes: &[u8]) -> Result<OcrResult, OcrError> {
    use objc2::AnyThread;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSArray, NSData, NSDictionary};
    use objc2_vision::{
        VNImageOption, VNImageRequestHandler, VNRecognizeTextRequest, VNRequest,
        VNRequestTextRecognitionLevel,
    };

    if png_bytes.is_empty() {
        return Err(OcrError::InvalidImage);
    }

    autoreleasepool(|_| {
        let data = NSData::with_bytes(png_bytes);
        let options: Retained<NSDictionary<VNImageOption, AnyObject>> = NSDictionary::new();
        let handler = VNImageRequestHandler::initWithData_options(
            VNImageRequestHandler::alloc(),
            &data,
            &options,
        );

        let request = VNRecognizeTextRequest::new();
        request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
        request.setUsesLanguageCorrection(false);
        unsafe {
            request.setPreferBackgroundProcessing(true);
        }

        let request_for_results = request.clone();
        let upcast: Retained<VNRequest> = request.into_super().into_super();
        let requests: Retained<NSArray<VNRequest>> = NSArray::from_retained_slice(&[upcast]);

        handler
            .performRequests_error(&requests)
            .map_err(|_| OcrError::RecognitionFailed)?;

        let Some(observations) = request_for_results.results() else {
            return Ok(OcrResult::default());
        };

        let mut lines = Vec::new();
        for observation in observations.iter() {
            let candidates = observation.topCandidates(1);
            let Some(candidate) = candidates.iter().next() else {
                continue;
            };
            let text = candidate.string().to_string();
            if text.trim().is_empty() {
                continue;
            }
            let confidence = candidate.confidence();
            let bounding_box = unsafe { observation.boundingBox() };
            let rect = OcrNormalizedRect::from_vision_bounding_box(
                bounding_box.origin.x as f32,
                bounding_box.origin.y as f32,
                bounding_box.size.width as f32,
                bounding_box.size.height as f32,
            );
            lines.push(OcrLine::new(text, confidence, rect));
        }

        sort_ocr_lines_reading_order(&mut lines);
        Ok(OcrResult { lines })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noop_provider_returns_empty_result() {
        let provider = NoopOcrProvider;
        let result = provider.recognize_png(b"not-a-real-png").unwrap();
        assert!(result.lines.is_empty());
    }

    #[test]
    fn unavailable_provider_returns_unavailable_error() {
        let provider = UnavailableOcrService;
        let err = provider.recognize_png(b"png").unwrap_err();
        assert_eq!(err, OcrError::Unavailable);
    }

    #[cfg(target_os = "macos")]
    mod macos {
        use super::*;
        use image::{ImageBuffer, Rgba};
        use std::io::Cursor;

        fn png_bytes(width: u32, height: u32) -> Vec<u8> {
            let image: ImageBuffer<Rgba<u8>, Vec<u8>> =
                ImageBuffer::from_pixel(width, height, Rgba([255, 255, 255, 255]));
            let mut bytes = Cursor::new(Vec::new());
            image
                .write_to(&mut bytes, image::ImageFormat::Png)
                .expect("png encode");
            bytes.into_inner()
        }

        #[test]
        fn vision_service_rejects_empty_input() {
            let service = VisionOcrService;
            let err = service.recognize_png(&[]).unwrap_err();
            assert_eq!(err, OcrError::InvalidImage);
        }

        #[test]
        fn vision_service_returns_empty_result_for_blank_image() {
            let service = VisionOcrService;
            let result = service.recognize_png(&png_bytes(200, 100)).unwrap();
            assert!(result.lines.is_empty());
        }

        #[test]
        fn vision_service_returns_error_for_invalid_png() {
            let service = VisionOcrService;
            let err = service.recognize_png(b"not png").unwrap_err();
            assert_eq!(err, OcrError::RecognitionFailed);
        }

        #[derive(Debug)]
        struct TempPngFile(std::path::PathBuf);

        impl TempPngFile {
            fn path(&self) -> &std::path::Path {
                &self.0
            }
        }

        impl Drop for TempPngFile {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }

        fn temp_png_path(label: &str) -> std::path::PathBuf {
            static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let unique = format!(
                "glance-ocr-{}-{}-{}-{}.png",
                label,
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0),
                n
            );
            std::env::temp_dir().join(unique)
        }

        fn render_text_png(label: &str, width: u32, height: u32, draw_swift: &str) -> Vec<u8> {
            let temp = TempPngFile(temp_png_path(label));
            let script = format!(
                r#"
import AppKit
let width = {width}
let height = {height}
let image = NSImage(size: NSSize(width: width, height: height))
image.lockFocus()
NSColor.white.setFill()
NSRect(x: 0, y: 0, width: width, height: height).fill()
{draw_swift}
image.unlockFocus()
guard let tiff = image.tiffRepresentation,
      let rep = NSBitmapImageRep(data: tiff),
      let data = rep.representation(using: .png, properties: [:]) else {{
    fputs("render failed\n", stderr)
    exit(2)
}}
do {{
    try data.write(to: URL(fileURLWithPath: "{path}"), options: .atomic)
}} catch {{
    fputs("write failed\n", stderr)
    exit(3)
}}
"#,
                width = width,
                height = height,
                draw_swift = draw_swift,
                path = temp.path().display()
            );
            let output = std::process::Command::new("/usr/bin/swift")
                .arg("-e")
                .arg(script)
                .output()
                .expect("swift renderer should launch");
            assert!(
                output.status.success(),
                "swift renderer failed with status {:?}",
                output.status.code()
            );
            let bytes = std::fs::read(temp.path()).expect("rendered png should be readable");
            drop(temp);
            bytes
        }

        fn assert_valid_ocr_lines(result: &crate::domain::capture::OcrResult) {
            for line in &result.lines {
                assert!(line.confidence.is_finite(), "confidence must be finite");
                assert!(
                    (0.0..=1.0).contains(&line.confidence),
                    "confidence must be normalized"
                );
                let b = line.bounding_box;
                for value in [b.x, b.y, b.width, b.height] {
                    assert!(value.is_finite(), "bbox values must be finite");
                    assert!(
                        (0.0..=1.0).contains(&value),
                        "bbox values must be normalized"
                    );
                }
                assert!(b.width > 0.0, "bbox width must be positive");
                assert!(b.height > 0.0, "bbox height must be positive");
                assert!(b.x + b.width <= 1.0001, "bbox must remain within bounds");
                assert!(b.y + b.height <= 1.0001, "bbox must remain within bounds");
            }
        }

        fn normalized_text(result: &crate::domain::capture::OcrResult) -> String {
            result
                .lines
                .iter()
                .map(|line| line.text.to_lowercase())
                .collect::<Vec<_>>()
                .join("\n")
        }

        fn contains_token(result: &crate::domain::capture::OcrResult, token: &str) -> bool {
            let needle = token.to_lowercase();
            normalized_text(result).contains(&needle)
        }

        fn line_index_for_token(
            result: &crate::domain::capture::OcrResult,
            token: &str,
        ) -> Option<usize> {
            let needle = token.to_lowercase();
            result
                .lines
                .iter()
                .position(|line| line.text.to_lowercase().contains(&needle))
        }

        fn assert_contains_tokens(result: &crate::domain::capture::OcrResult, tokens: &[&str]) {
            for token in tokens {
                assert!(
                    contains_token(result, token),
                    "expected OCR token missing: {}",
                    token
                );
            }
        }

        #[test]
        #[ignore = "real Apple Vision recognition; run explicitly on macOS"]
        fn real_vision_recognizes_normal_ui_text() {
            let png = render_text_png(
                "normal-ui",
                1200,
                360,
                r#"
let attrs: [NSAttributedString.Key: Any] = [
    .font: NSFont.systemFont(ofSize: 96, weight: .regular),
    .foregroundColor: NSColor.black
]
("Settings" as NSString).draw(at: NSPoint(x: 80, y: 180), withAttributes: attrs)
("Save" as NSString).draw(at: NSPoint(x: 560, y: 180), withAttributes: attrs)
("Cancel" as NSString).draw(at: NSPoint(x: 820, y: 180), withAttributes: attrs)
"#,
            );
            let result = VisionOcrService
                .recognize_png(&png)
                .expect("real Vision should return a result");
            assert!(
                !result.lines.is_empty(),
                "expected recognized UI text lines"
            );
            assert_valid_ocr_lines(&result);
            assert_contains_tokens(&result, &["Settings", "Save", "Cancel"]);
        }

        #[test]
        #[ignore = "real Apple Vision recognition; run explicitly on macOS"]
        fn real_vision_recognizes_small_dense_text() {
            let png = render_text_png(
                "dense-text",
                1400,
                700,
                r#"
let font = NSFont.monospacedSystemFont(ofSize: 28, weight: .regular)
let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black]
let lines = [
    "Invoice 1042  Total 58.90  Status PAID",
    "User alice@example.com  Role admin  ID 7781",
    "Server api.internal.local  Port 8443  Retries 3",
    "Build 2026.04.19  Commit abc123  Passed true"
]
for (i, line) in lines.enumerated() {
    let y = CGFloat(560 - (i * 90))
    (line as NSString).draw(at: NSPoint(x: 60, y: y), withAttributes: attrs)
}
"#,
            );
            let result = VisionOcrService
                .recognize_png(&png)
                .expect("real Vision should return a result");
            assert!(
                result.lines.len() >= 3,
                "expected multiple dense text lines"
            );
            assert_valid_ocr_lines(&result);
            assert_contains_tokens(&result, &["Invoice", "1042", "alice", "8443", "Commit"]);
        }

        #[test]
        #[ignore = "real Apple Vision recognition; run explicitly on macOS"]
        fn real_vision_recognizes_multiple_lines_in_reading_order() {
            let png = render_text_png(
                "multi-line",
                1200,
                500,
                r#"
let attrs: [NSAttributedString.Key: Any] = [
    .font: NSFont.systemFont(ofSize: 84, weight: .regular),
    .foregroundColor: NSColor.black
]
("Line 1" as NSString).draw(at: NSPoint(x: 120, y: 360), withAttributes: attrs)
("Line 2" as NSString).draw(at: NSPoint(x: 120, y: 220), withAttributes: attrs)
("Line 3" as NSString).draw(at: NSPoint(x: 120, y: 80), withAttributes: attrs)
"#,
            );
            let result = VisionOcrService
                .recognize_png(&png)
                .expect("real Vision should return a result");
            assert!(
                result.lines.len() >= 3,
                "expected multiple recognized lines"
            );
            assert_valid_ocr_lines(&result);
            assert_contains_tokens(&result, &["Line 1", "Line 2", "Line 3"]);
            let i1 = line_index_for_token(&result, "Line 1").expect("line 1 index");
            let i2 = line_index_for_token(&result, "Line 2").expect("line 2 index");
            let i3 = line_index_for_token(&result, "Line 3").expect("line 3 index");
            assert!(i1 < i2 && i2 < i3, "expected top-to-bottom line order");
            let y1 = result.lines[i1].bounding_box.y;
            let y2 = result.lines[i2].bounding_box.y;
            let y3 = result.lines[i3].bounding_box.y;
            assert!(
                y1 < y2 && y2 < y3,
                "expected top-to-bottom bounding box order"
            );
        }

        #[test]
        #[ignore = "real Apple Vision recognition; run explicitly on macOS"]
        fn real_vision_recognizes_two_column_layout_with_reading_order() {
            let png = render_text_png(
                "two-column",
                1400,
                500,
                r#"
let attrs: [NSAttributedString.Key: Any] = [
    .font: NSFont.systemFont(ofSize: 72, weight: .regular),
    .foregroundColor: NSColor.black
]
("Left Top" as NSString).draw(at: NSPoint(x: 100, y: 340), withAttributes: attrs)
("Right Top" as NSString).draw(at: NSPoint(x: 820, y: 340), withAttributes: attrs)
("Left Bottom" as NSString).draw(at: NSPoint(x: 100, y: 140), withAttributes: attrs)
("Right Bottom" as NSString).draw(at: NSPoint(x: 820, y: 140), withAttributes: attrs)
"#,
            );
            let result = VisionOcrService
                .recognize_png(&png)
                .expect("real Vision should return a result");
            assert!(result.lines.len() >= 2, "expected recognized column text");
            assert_valid_ocr_lines(&result);
            assert_contains_tokens(&result, &["Left", "Right", "Top", "Bottom"]);

            let left_top = line_index_for_token(&result, "Left Top");
            let right_top = line_index_for_token(&result, "Right Top");
            let left_bottom = line_index_for_token(&result, "Left Bottom");
            let right_bottom = line_index_for_token(&result, "Right Bottom");

            if let (Some(lt), Some(rt)) = (left_top, right_top) {
                assert!(lt <= rt, "expected left-before-right ordering for top row");
                let lt_box = result.lines[lt].bounding_box;
                let rt_box = result.lines[rt].bounding_box;
                assert!(
                    lt_box.x < rt_box.x,
                    "expected left column x before right column x"
                );
                let vertical_overlap = (lt_box.y + lt_box.height).min(rt_box.y + rt_box.height)
                    - lt_box.y.max(rt_box.y);
                assert!(
                    vertical_overlap >= 0.0,
                    "expected top row boxes to share vertical band"
                );
            }
            if let (Some(lt), Some(lb)) = (left_top, left_bottom) {
                assert!(
                    lt < lb,
                    "expected top-before-bottom ordering for left column"
                );
                assert!(
                    result.lines[lt].bounding_box.y < result.lines[lb].bounding_box.y,
                    "expected top row above bottom row"
                );
            }
            if let (Some(rt), Some(rb)) = (right_top, right_bottom) {
                assert!(
                    rt < rb,
                    "expected top-before-bottom ordering for right column"
                );
                assert!(
                    result.lines[rt].bounding_box.y < result.lines[rb].bounding_box.y,
                    "expected top row above bottom row"
                );
            }
            let recognized_pairs = [
                left_top.is_some(),
                right_top.is_some(),
                left_bottom.is_some(),
                right_bottom.is_some(),
            ]
            .into_iter()
            .filter(|v| *v)
            .count();
            assert!(
                recognized_pairs >= 3,
                "expected most two-column labels to be recognized"
            );
        }

        #[test]
        #[ignore = "real Apple Vision recognition; run explicitly on macOS"]
        fn real_vision_recognizes_code_sql_and_punctuation_tokens() {
            let png = render_text_png(
                "code-sql",
                1600,
                520,
                r#"
let font = NSFont.monospacedSystemFont(ofSize: 54, weight: .regular)
let attrs: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black]
let lines = [
    "SELECT * FROM users WHERE id = 42;",
    "fn main() { let total = (a + b) * 2; }",
    "if value != 0 { print(total); }"
]
for (i, line) in lines.enumerated() {
    let y = CGFloat(390 - (i * 120))
    (line as NSString).draw(at: NSPoint(x: 70, y: y), withAttributes: attrs)
}
"#,
            );
            let result = VisionOcrService
                .recognize_png(&png)
                .expect("real Vision should return a result");
            assert!(!result.lines.is_empty(), "expected recognized code text");
            assert_valid_ocr_lines(&result);
            assert_contains_tokens(&result, &["SELECT", "users", "WHERE", "id", "42"]);
            let text = normalized_text(&result);
            assert!(text.contains("select"), "expected SQL keyword token");
            assert!(text.contains("users"), "expected SQL table token");
            assert!(text.contains("where"), "expected SQL where token");
            assert!(text.contains("42"), "expected numeric token");
            let has_parens = text.contains('(') || text.contains(')');
            let has_braces = text.contains('{') || text.contains('}');
            let has_equals = text.contains('=') || text.contains("!=");
            assert!(has_parens, "expected parentheses token");
            assert!(has_braces, "expected braces token");
            assert!(has_equals, "expected comparison/assignment token");
        }
    }
}
