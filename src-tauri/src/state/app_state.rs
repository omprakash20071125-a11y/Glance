use crate::domain::capture::{
    CaptureOperationId, CaptureWorkflowState, InteractionState, PendingScreenshot, PreparedImage,
};
use crate::services::audio_service::{AudioService, CpalCaptureBackend, RecordingPolicy};
use crate::services::capture_service::{CaptureService, SystemCursorPosition, XCapBackend};
use crate::services::capture_workflow_service::CaptureWorkflowService;
use crate::services::interaction_workflow_service::InteractionWorkflowService;
use crate::services::ollama_client::{OllamaClient, OllamaConfig};
use crate::services::transcription_service::TranscriptionService;
use std::sync::{Arc, Mutex};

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
    pub ollama_client: Arc<OllamaClient>,
}

impl Default for AppState {
    fn default() -> Self {
        // One shared runtime is authoritative for capture and interaction state.
        let runtime = Arc::new(Mutex::new(CaptureRuntimeState::default()));

        let capture_service = CaptureService::new(Arc::new(XCapBackend), runtime.clone());

        let capture_workflow = Arc::new(CaptureWorkflowService::new(
            capture_service,
            runtime.clone(),
            Arc::new(SystemCursorPosition),
        ));

        // Keep microphone initialization lazy. Task 3's CPAL backend
        // will be initialized when recording actually starts.
        let recording_policy = RecordingPolicy {
            max_duration_secs: 60,
        };

        let audio_backend = CpalCaptureBackend::new(recording_policy.max_duration_secs)
            .expect("Glance recording policy must be valid");

        let audio_service = Arc::new(Mutex::new(AudioService::new(
            recording_policy,
            Some(Box::new(audio_backend)),
        )));

        let transcription_service = Arc::new(TranscriptionService::new());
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

        Self {
            capture_workflow,
            interaction_workflow,
            transcription_service,
            ollama_client,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
