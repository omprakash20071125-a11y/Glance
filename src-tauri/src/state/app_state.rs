use crate::config::settings::AppConfigService;
use crate::domain::capture::{
    CaptureOperationId, CaptureWorkflowState, InteractionState, PendingScreenshot, PreparedImage,
    WhisperModelStatusPayload,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::audio_service::{AudioService, CpalCaptureBackend, RecordingPolicy};
use crate::services::capture_service::{CaptureService, SystemCursorPosition, XCapBackend};
use crate::services::capture_workflow_service::CaptureWorkflowService;
use crate::services::interaction_workflow_service::InteractionWorkflowService;
#[cfg(not(target_os = "macos"))]
use crate::services::ocr_service::UnavailableOcrService;
#[cfg(target_os = "macos")]
use crate::services::ocr_service::VisionOcrService;
use crate::services::ocr_service::{NoopOcrProvider, OcrProvider};
use crate::services::ollama_client::{OllamaClient, OllamaConfig};
use crate::services::transcription_service::TranscriptionService;
use crate::services::whisper_model_manager::{
    HttpModelDownloader, ModelPathProvider, TranscriptionModelInitializer, WhisperModelManager,
};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};

struct TauriModelPathProvider {
    app: AppHandle,
}

impl ModelPathProvider for TauriModelPathProvider {
    fn app_data_dir(&self) -> Result<PathBuf, AppError> {
        self.app.path().app_data_dir().map_err(|_| {
            AppError::new(
                AppErrorCode::Internal,
                "Glance couldn't resolve its local data directory.",
            )
        })
    }
}

struct UnavailableModelPathProvider;

impl ModelPathProvider for UnavailableModelPathProvider {
    fn app_data_dir(&self) -> Result<PathBuf, AppError> {
        Err(AppError::new(
            AppErrorCode::Internal,
            "Glance couldn't resolve its local data directory.",
        ))
    }
}

#[derive(Debug, Clone, Default)]
pub struct CaptureRuntimeState {
    pub current_operation_id: Option<CaptureOperationId>,
    pub workflow_state: CaptureWorkflowState,
    pub interaction_state: InteractionState,
    pub pending: Option<PendingScreenshot>,
    pub prepared: Option<PreparedImage>,
}

pub struct AppState {
    pub capture_workflow: Arc<CaptureWorkflowService>,
    pub interaction_workflow: Arc<InteractionWorkflowService>,
    pub transcription_service: Arc<TranscriptionService>,
    pub whisper_model_manager: Arc<WhisperModelManager>,
    pub ocr_service: Arc<dyn OcrProvider>,
    pub ollama_client: Arc<OllamaClient>,
    pub app_config: AppConfigService,
}

impl AppState {
    /// Creates production application state with persistent settings.
    pub fn new(app: &AppHandle) -> Self {
        let transcription_service = Arc::new(TranscriptionService::new());
        let whisper_model_manager = Arc::new(WhisperModelManager::new(
            Arc::new(TauriModelPathProvider { app: app.clone() }),
            Arc::new(HttpModelDownloader::default()),
            Arc::new(TranscriptionModelInitializer::new(
                transcription_service.clone(),
            )),
        ));

        Self::build(
            AppConfigService::from_app(app),
            transcription_service,
            whisper_model_manager,
        )
    }

    fn build(
        app_config: AppConfigService,
        transcription_service: Arc<TranscriptionService>,
        whisper_model_manager: Arc<WhisperModelManager>,
    ) -> Self {
        Self::build_with_ocr_enabled(
            app_config,
            transcription_service,
            whisper_model_manager,
            !ocr_disabled_from_env(),
        )
    }

    fn build_with_ocr_enabled(
        app_config: AppConfigService,
        transcription_service: Arc<TranscriptionService>,
        whisper_model_manager: Arc<WhisperModelManager>,
        ocr_enabled: bool,
    ) -> Self {
        // One shared runtime is authoritative for capture and interaction state.
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));

        let capture_service = CaptureService::new(Arc::new(XCapBackend), runtime.clone());

        let capture_workflow = Arc::new(CaptureWorkflowService::new(
            capture_service,
            runtime.clone(),
            Arc::new(SystemCursorPosition),
        ));

        let recording_policy = RecordingPolicy {
            max_duration_secs: 60,
        };

        let audio_backend = CpalCaptureBackend::new(recording_policy.max_duration_secs)
            .expect("Glance recording policy must be valid");

        let audio_service = Arc::new(Mutex::new(AudioService::new(
            recording_policy,
            Some(Box::new(audio_backend)),
        )));

        let interaction_workflow = Arc::new(InteractionWorkflowService::new_with_transcription(
            runtime,
            capture_workflow.clone(),
            audio_service,
            transcription_service.clone(),
        ));

        let ollama_config = OllamaConfig::from_env();

        let ollama_client = Arc::new(
            OllamaClient::with_default_transport(ollama_config)
                .expect("Glance Ollama client configuration must be valid"),
        );

        let ocr_service = create_ocr_service(ocr_enabled);

        Self {
            capture_workflow,
            interaction_workflow,
            transcription_service,
            whisper_model_manager,
            ocr_service,
            ollama_client,
            app_config,
        }
    }

    pub fn whisper_model_status(&self) -> WhisperModelStatusPayload {
        self.whisper_model_manager.status()
    }

    pub async fn initialize_whisper_model(&self) -> WhisperModelStatusPayload {
        let _ = self.whisper_model_manager.ensure_ready().await;
        self.whisper_model_manager.status()
    }
}

impl Default for AppState {
    /// Default state uses ephemeral settings, suitable for tests.
    fn default() -> Self {
        let transcription_service = Arc::new(TranscriptionService::new());
        let whisper_model_manager = Arc::new(WhisperModelManager::new(
            Arc::new(UnavailableModelPathProvider),
            Arc::new(HttpModelDownloader::default()),
            Arc::new(TranscriptionModelInitializer::new(
                transcription_service.clone(),
            )),
        ));

        Self::build(
            AppConfigService::ephemeral(),
            transcription_service,
            whisper_model_manager,
        )
    }
}

fn ocr_disabled_from_env() -> bool {
    matches!(std::env::var("GLANCE_OCR_DISABLED").as_deref(), Ok("1"))
}

fn create_ocr_service(ocr_enabled: bool) -> Arc<dyn OcrProvider> {
    if !ocr_enabled {
        return Arc::new(NoopOcrProvider);
    }

    #[cfg(target_os = "macos")]
    {
        Arc::new(VisionOcrService)
    }

    #[cfg(not(target_os = "macos"))]
    {
        Arc::new(UnavailableOcrService)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::capture::{OcrError, WhisperModelState};

    #[test]
    fn application_state_creates_unloaded_transcription_service() {
        let state = AppState::default();
        assert!(!state.transcription_service.is_loaded());
    }

    #[test]
    fn application_state_creates_local_ollama_client() {
        let state = AppState::default();

        assert_eq!(
            state.ollama_client.config().endpoint,
            crate::services::ollama_client::DEFAULT_ENDPOINT
        );

        assert_eq!(
            state.ollama_client.config().model,
            crate::services::ollama_client::DEFAULT_MODEL
        );
    }

    #[test]
    fn application_state_creates_default_settings() {
        let state = AppState::default();

        assert_eq!(
            state.app_config.get().unwrap(),
            crate::config::settings::AppSettings::default()
        );
    }

    #[tokio::test]
    async fn initializing_without_data_dir_reports_error_status() {
        let state = AppState::default();
        let status = state.initialize_whisper_model().await;
        assert_eq!(status.state, WhisperModelState::Error);
    }

    #[test]
    fn disabled_ocr_uses_noop_provider() {
        let provider = create_ocr_service(false);
        let result = provider.recognize_png(b"not-a-real-png").unwrap();
        assert!(result.lines.is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn enabled_ocr_uses_vision_provider_on_macos() {
        let provider = create_ocr_service(true);
        let err = provider.recognize_png(b"not-a-real-png").unwrap_err();
        assert_eq!(err, OcrError::RecognitionFailed);
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn enabled_ocr_is_unavailable_off_macos() {
        let provider = create_ocr_service(true);
        let err = provider.recognize_png(b"not-a-real-png").unwrap_err();
        assert_eq!(err, OcrError::Unavailable);
    }
}
