use crate::domain::capture::{CapturedImage, PreparedImage};
use crate::errors::{AppError, AppErrorCode};
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use std::io::Cursor;

pub struct ImageService;

const MAX_MODEL_IMAGE_LONGEST_SIDE: u32 = 2048;
const PREVIEW_IMAGE_FORMAT: &str = "png";

impl ImageService {
    pub fn validate_rgba_dimensions(width: u32, height: u32, len: usize) -> Result<(), AppError> {
        if width == 0 || height == 0 {
            return Err(AppError::invalid_input(
                "Captured image dimensions must be greater than zero.",
            ));
        }

        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| AppError::invalid_input("Captured image dimensions are invalid."))?;

        if len != expected {
            return Err(AppError::invalid_input(
                "Captured image data size does not match its dimensions.",
            ));
        }

        Ok(())
    }

    pub fn validate_captured_image(width: u32, height: u32, rgba: &[u8]) -> Result<(), AppError> {
        Self::validate_rgba_dimensions(width, height, rgba.len())
    }

    pub fn scaled_dimensions(
        width: u32,
        height: u32,
        max_longest_side: u32,
    ) -> Result<(u32, u32), AppError> {
        if width == 0 || height == 0 || max_longest_side == 0 {
            return Err(AppError::invalid_input(
                "Image dimensions must be greater than zero.",
            ));
        }
        let longest = width.max(height);
        if longest <= max_longest_side {
            return Ok((width, height));
        }
        let scaled_width = ((u64::from(width) * u64::from(max_longest_side))
            + u64::from(longest) / 2)
            / u64::from(longest);
        let scaled_height = ((u64::from(height) * u64::from(max_longest_side))
            + u64::from(longest) / 2)
            / u64::from(longest);
        let scaled_width = u32::try_from(scaled_width.max(1))
            .map_err(|_| AppError::invalid_input("Image dimensions are invalid."))?;
        let scaled_height = u32::try_from(scaled_height.max(1))
            .map_err(|_| AppError::invalid_input("Image dimensions are invalid."))?;
        Ok((scaled_width, scaled_height))
    }

    fn rgba_image(width: u32, height: u32, rgba: Vec<u8>) -> Result<RgbaImage, AppError> {
        Self::validate_rgba_dimensions(width, height, rgba.len())?;
        RgbaImage::from_raw(width, height, rgba).ok_or_else(|| {
            AppError::invalid_input("Captured image data size does not match its dimensions.")
        })
    }

    fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, AppError> {
        Self::validate_rgba_dimensions(width, height, rgba.len())?;
        let mut cursor = Cursor::new(Vec::new());
        let encoder = PngEncoder::new(&mut cursor);
        encoder
            .write_image(rgba, width, height, ExtendedColorType::Rgba8)
            .map_err(|_| {
                AppError::new(
                    AppErrorCode::CaptureUnavailable,
                    "Screenshot could not be prepared.",
                )
            })?;
        Ok(cursor.into_inner())
    }

    pub fn prepare_selected_image(
        operation_id: &str,
        source: &CapturedImage,
    ) -> Result<PreparedImage, AppError> {
        let total_started = std::time::Instant::now();
        source.validate().map_err(AppError::invalid_input)?;
        let (target_width, target_height) =
            Self::scaled_dimensions(source.width, source.height, MAX_MODEL_IMAGE_LONGEST_SIDE)?;
        let source_rgba_bytes = source.rgba.len();

        let clone_started = std::time::Instant::now();
        let rgba = source.rgba.clone();
        let clone_copy_ms = clone_started.elapsed().as_millis();
        let image = Self::rgba_image(source.width, source.height, rgba)?;

        let resize_started = std::time::Instant::now();
        let prepared = if (target_width, target_height) == (source.width, source.height) {
            image
        } else {
            image::imageops::resize(&image, target_width, target_height, FilterType::Triangle)
        };
        let resize_ms = resize_started.elapsed().as_millis();

        let encode_started = std::time::Instant::now();
        let bytes = Self::encode_png(prepared.width(), prepared.height(), prepared.as_raw())?;
        let encode_ms = encode_started.elapsed().as_millis();
        let png_bytes = bytes.len();
        let total_ms = total_started.elapsed().as_millis();

        if cfg!(debug_assertions) {
            eprintln!(
                "[glance-perf] op={} prep_breakdown src={}x{} target={}x{} src_rgba_bytes={} png_bytes={} clone_copy_ms={} resize_ms={} encode_ms={} total_ms={}",
                operation_id,
                source.width,
                source.height,
                prepared.width(),
                prepared.height(),
                source_rgba_bytes,
                png_bytes,
                clone_copy_ms,
                resize_ms,
                encode_ms,
                total_ms
            );
        }

        Ok(PreparedImage {
            operation_id: operation_id.to_string(),
            width: prepared.width(),
            height: prepared.height(),
            format: PREVIEW_IMAGE_FORMAT.to_string(),
            bytes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ImageService;
    use crate::domain::capture::CapturedImage;
    use crate::errors::AppErrorCode;
    use image::ImageFormat;
    use std::io::Cursor;

    fn rgba_image(width: u32, height: u32) -> CapturedImage {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                rgba.extend_from_slice(&[
                    (x % 256) as u8,
                    (y % 256) as u8,
                    ((x + y) % 256) as u8,
                    255,
                ]);
            }
        }
        CapturedImage {
            rgba,
            width,
            height,
        }
    }

    #[test]
    fn accepts_valid_rgba_buffer() {
        let rgba = vec![0_u8; 2 * 3 * 4];
        assert!(ImageService::validate_captured_image(2, 3, &rgba).is_ok());
    }

    #[test]
    fn rejects_zero_dimensions() {
        let err = ImageService::validate_captured_image(0, 10, &[]).unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn rejects_mismatched_buffer_size() {
        let err = ImageService::validate_captured_image(2, 2, &[0_u8; 3]).unwrap_err();
        assert_eq!(err.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn scaled_dimensions_preserve_aspect_ratio_and_cap_longest_side() {
        assert_eq!(
            ImageService::scaled_dimensions(5120, 2880, 2048).unwrap(),
            (2048, 1152)
        );
        assert_eq!(
            ImageService::scaled_dimensions(1000, 4000, 2048).unwrap(),
            (512, 2048)
        );
    }

    #[test]
    fn scaled_dimensions_do_not_upscale_small_images() {
        assert_eq!(
            ImageService::scaled_dimensions(800, 600, 2048).unwrap(),
            (800, 600)
        );
    }

    #[test]
    fn png_round_trip_decodes_expected_dimensions() {
        let source = rgba_image(16, 9);
        let prepared = ImageService::prepare_selected_image("cap_rt", &source).unwrap();
        let decoded = image::load_from_memory_with_format(&prepared.bytes, ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(decoded.width(), 16);
        assert_eq!(decoded.height(), 9);
        assert_eq!(decoded.as_raw().len(), 16 * 9 * 4);
        let _ = Cursor::new(&prepared.bytes);
    }

    #[test]
    fn prepare_selected_image_downscales_large_image_preserves_aspect_ratio_and_png_validity() {
        let source = rgba_image(2940, 1912);
        let expected = ImageService::scaled_dimensions(source.width, source.height, 2048).unwrap();

        let prepared = ImageService::prepare_selected_image("cap_perf", &source).unwrap();

        assert_eq!((prepared.width, prepared.height), expected);
        assert_eq!(prepared.width.max(prepared.height), 2048);
        let aspect_cross_left = u64::from(prepared.width) * u64::from(source.height);
        let aspect_cross_right = u64::from(prepared.height) * u64::from(source.width);
        assert!(
            aspect_cross_left.abs_diff(aspect_cross_right)
                <= u64::from(source.width.max(source.height))
        );
        assert_eq!(prepared.format, "png");
        assert_eq!(prepared.metadata().byte_len, prepared.bytes.len());

        let decoded = image::load_from_memory_with_format(&prepared.bytes, ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!((decoded.width(), decoded.height()), expected);
        assert_eq!(
            decoded.as_raw().len(),
            (expected.0 * expected.1 * 4) as usize
        );
    }
}
