use std::fs::File;
use std::path::Path;
use std::sync::Mutex;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use super::audio_processing_service::{ProcessedAudio, TARGET_SAMPLE_RATE};
use crate::errors::{AppError, AppErrorCode};

pub trait TranscriptionEngine: Send + Sync {
    fn transcribe(&self, audio: &ProcessedAudio) -> Result<String, AppError>;
}

/// Local Whisper transcription service.
///
/// The model is unloaded until `load_model` is explicitly called. Each
/// transcription creates a separate Whisper state while the loaded context is
/// serialized through a mutex.
#[derive(Debug, Default)]
#[allow(
    dead_code,
    reason = "standalone service is ready for later workflow integration"
)]
pub struct TranscriptionService {
    model: Mutex<ModelState>,
}

#[derive(Debug, Default)]
struct ModelState {
    context: Option<WhisperContext>,
}

#[allow(
    dead_code,
    reason = "standalone service is ready for later workflow integration"
)]
impl TranscriptionService {
    /// Creates a transcription service without loading model weights.
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads a GGML-compatible Whisper model from an explicitly supplied path.
    ///
    /// A failed replacement does not unload or replace a previously loaded model.
    pub fn load_model(&self, model_path: &Path) -> Result<(), AppError> {
        if model_path.as_os_str().is_empty() {
            return Err(Self::model_unavailable("The Whisper model path is empty."));
        }

        if !model_path.exists() {
            return Err(Self::model_unavailable(
                "The Whisper model file does not exist.",
            ));
        }

        if !model_path.is_file() {
            return Err(Self::model_unavailable(
                "The Whisper model path is not a file.",
            ));
        }

        File::open(model_path)
            .map_err(|_| Self::model_unavailable("The Whisper model file could not be read."))?;

        whisper_rs::install_logging_hooks();
        let context =
            WhisperContext::new_with_params(model_path, WhisperContextParameters::default())
                .map_err(|_| {
                    Self::model_unavailable(
                        "The Whisper model file is invalid or could not be loaded.",
                    )
                })?;

        let mut model = self.model.lock().map_err(|_| AppError::internal())?;
        model.context = Some(context);

        Ok(())
    }

    /// Returns whether model weights are currently loaded.
    pub fn is_loaded(&self) -> bool {
        self.model
            .lock()
            .map(|model| model.context.is_some())
            .unwrap_or(false)
    }

    /// Releases the currently loaded model, if one is loaded.
    pub fn unload_model(&self) {
        if let Ok(mut model) = self.model.lock() {
            model.context = None;
        }
    }

    /// Transcribes processed 16 kHz mono PCM audio.
    pub fn transcribe(&self, audio: &ProcessedAudio) -> Result<String, AppError> {
        Self::validate_audio(audio)?;

        let mut model = self.model.lock().map_err(|_| AppError::internal())?;
        let context = model
            .context
            .as_mut()
            .ok_or_else(|| Self::model_unavailable("No Whisper model is loaded."))?;

        let mut state = context.create_state().map_err(|_| {
            AppError::new(
                AppErrorCode::TranscriptionFailed,
                "Speech transcription could not start.",
            )
        })?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_translate(false);
        params.set_language(None);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_no_timestamps(true);

        state.full(params, &audio.samples).map_err(|_| {
            AppError::new(
                AppErrorCode::TranscriptionFailed,
                "Speech transcription failed.",
            )
        })?;

        let mut transcript = String::new();
        for segment in state.as_iter() {
            let text = segment.to_str_lossy().map_err(|_| {
                AppError::new(
                    AppErrorCode::TranscriptionFailed,
                    "Speech transcription produced an invalid result.",
                )
            })?;
            transcript.push_str(text.as_ref());
        }

        let transcript = transcript.trim();
        if transcript.is_empty() {
            return Err(AppError::new(
                AppErrorCode::TranscriptionFailed,
                "Speech transcription returned no text.",
            ));
        }

        Ok(transcript.to_string())
    }

    fn validate_audio(audio: &ProcessedAudio) -> Result<(), AppError> {
        if audio.sample_rate != TARGET_SAMPLE_RATE {
            return Err(AppError::invalid_input(
                "Processed audio must use a 16 kHz sample rate.",
            ));
        }

        if audio.samples.is_empty() {
            return Err(AppError::invalid_input("Processed audio is empty."));
        }

        if audio.samples.iter().any(|sample| !sample.is_finite()) {
            return Err(AppError::invalid_input(
                "Processed audio contains invalid samples.",
            ));
        }

        if audio.samples.len() > i32::MAX as usize {
            return Err(AppError::invalid_input(
                "Processed audio is too long to transcribe.",
            ));
        }

        Ok(())
    }

    fn model_unavailable(message: impl Into<String>) -> AppError {
        AppError::new(AppErrorCode::WhisperModelUnavailable, message)
    }
}

impl TranscriptionEngine for TranscriptionService {
    fn transcribe(&self, audio: &ProcessedAudio) -> Result<String, AppError> {
        TranscriptionService::transcribe(self, audio)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_FILE_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_path(extension: &str) -> PathBuf {
        let id = TEMP_FILE_ID.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "glance-transcription-{id}-{}.{}",
            std::process::id(),
            extension
        ))
    }

    fn valid_audio() -> ProcessedAudio {
        ProcessedAudio {
            samples: vec![0.0; 1_600],
            sample_rate: TARGET_SAMPLE_RATE,
        }
    }

    #[test]
    fn construction_starts_unloaded() {
        let service = TranscriptionService::new();
        assert!(!service.is_loaded());
    }

    #[test]
    fn missing_model_path_is_reported_safely() {
        let service = TranscriptionService::new();
        let path = temp_path("missing.bin");
        let error = service.load_model(&path).unwrap_err();

        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
        assert!(!error.message.contains("No such file"));
        assert!(!service.is_loaded());
    }

    #[test]
    fn directory_is_rejected_as_model_path() {
        let service = TranscriptionService::new();
        let error = service.load_model(&std::env::temp_dir()).unwrap_err();

        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
        assert!(!service.is_loaded());
    }

    #[test]
    fn invalid_model_file_fails_safely() {
        let path = temp_path("invalid.bin");
        std::fs::write(&path, b"not a whisper model").unwrap();
        let service = TranscriptionService::new();

        let error = service.load_model(&path).unwrap_err();

        let _ = std::fs::remove_file(path);
        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
        assert!(!error.message.contains("not a whisper model"));
        assert!(!service.is_loaded());
    }

    #[test]
    fn transcription_without_model_is_safe() {
        let service = TranscriptionService::new();
        let error = service.transcribe(&valid_audio()).unwrap_err();

        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
    }

    #[test]
    fn empty_audio_is_rejected() {
        let service = TranscriptionService::new();
        let audio = ProcessedAudio {
            samples: Vec::new(),
            sample_rate: TARGET_SAMPLE_RATE,
        };

        let error = service.transcribe(&audio).unwrap_err();
        assert_eq!(error.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn incorrect_sample_rate_is_rejected() {
        let service = TranscriptionService::new();
        let audio = ProcessedAudio {
            samples: vec![0.0; 160],
            sample_rate: 44_100,
        };

        let error = service.transcribe(&audio).unwrap_err();
        assert_eq!(error.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn nan_sample_is_rejected() {
        let service = TranscriptionService::new();
        let audio = ProcessedAudio {
            samples: vec![f32::NAN],
            sample_rate: TARGET_SAMPLE_RATE,
        };

        let error = service.transcribe(&audio).unwrap_err();
        assert_eq!(error.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn infinite_sample_is_rejected() {
        let service = TranscriptionService::new();
        let audio = ProcessedAudio {
            samples: vec![f32::INFINITY],
            sample_rate: TARGET_SAMPLE_RATE,
        };

        let error = service.transcribe(&audio).unwrap_err();
        assert_eq!(error.code, AppErrorCode::InvalidInput);
    }

    #[test]
    fn valid_audio_reaches_model_check() {
        let service = TranscriptionService::new();
        assert_eq!(TranscriptionService::validate_audio(&valid_audio()), Ok(()));

        let error = service.transcribe(&valid_audio()).unwrap_err();
        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
    }

    #[test]
    fn failed_loading_does_not_load_service() {
        let path = temp_path("failed.bin");
        std::fs::write(&path, b"invalid").unwrap();
        let service = TranscriptionService::new();

        assert!(service.load_model(&path).is_err());
        assert!(!service.is_loaded());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn real_model_loading_and_unloading_are_supported_when_supplied() {
        let Some(path) = std::env::var_os("GLANCE_TEST_WHISPER_MODEL") else {
            return;
        };

        let service = TranscriptionService::new();
        service.load_model(Path::new(&path)).unwrap();
        assert!(service.is_loaded());
        service.unload_model();
        assert!(!service.is_loaded());
    }
}
