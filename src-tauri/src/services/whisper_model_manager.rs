use crate::domain::capture::{
    WhisperModelDownloadProgressPayload, WhisperModelState, WhisperModelStatusPayload,
};
use crate::errors::{AppError, AppErrorCode};
use crate::services::transcription_service::TranscriptionService;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::future::Future;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex as AsyncMutex;

pub const GGML_FILE_MAGIC: u32 = 0x6767_6d6c;

pub const WHISPER_BASE_EN: ModelArtifact = ModelArtifact {
    filename: "ggml-base.en.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin",
    expected_size: 147_964_211,
    expected_sha256: "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002",
    expected_magic: GGML_FILE_MAGIC,
};

#[derive(Debug, Clone, Copy)]
pub struct ModelArtifact {
    pub filename: &'static str,
    pub url: &'static str,
    pub expected_size: u64,
    pub expected_sha256: &'static str,
    pub expected_magic: u32,
}

pub trait ModelPathProvider: Send + Sync {
    fn app_data_dir(&self) -> Result<PathBuf, AppError>;
}

pub trait ModelDownloader: Send + Sync {
    fn download(
        &self,
        url: &str,
        destination: &Path,
        on_progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync>,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'static>>;
}

pub trait ModelInitializer: Send + Sync {
    fn initialize(&self, path: &Path) -> Result<(), AppError>;
    fn is_loaded(&self) -> bool;
}

pub trait WhisperModelEventSink: Send + Sync {
    fn on_status(&self, status: &WhisperModelStatusPayload);
    fn on_progress(&self, progress: &WhisperModelDownloadProgressPayload);
}

pub struct HttpModelDownloader {
    client: reqwest::Client,
}

impl Default for HttpModelDownloader {
    fn default() -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { client }
    }
}

impl ModelDownloader for HttpModelDownloader {
    fn download(
        &self,
        url: &str,
        destination: &Path,
        on_progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync>,
    ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'static>> {
        let client = self.client.clone();
        let url = url.to_string();
        let destination = destination.to_path_buf();
        Box::pin(async move {
            let mut response =
                tokio::time::timeout(Duration::from_secs(30), client.get(&url).send())
                    .await
                    .map_err(|_| download_error())?
                    .map_err(|_| download_error())?;

            if !response.status().is_success() {
                return Err(download_error());
            }

            let total = response.content_length();
            let mut file = tokio::fs::File::create(destination)
                .await
                .map_err(|_| download_error())?;
            let mut downloaded = 0_u64;

            loop {
                let next = tokio::time::timeout(Duration::from_secs(60), response.chunk())
                    .await
                    .map_err(|_| download_error())?
                    .map_err(|_| download_error())?;
                let Some(chunk) = next else {
                    break;
                };

                if chunk.is_empty() {
                    continue;
                }

                file.write_all(&chunk).await.map_err(|_| download_error())?;
                downloaded = downloaded.saturating_add(chunk.len() as u64);
                on_progress(downloaded, total);
            }

            if total.is_some_and(|expected| downloaded != expected) {
                return Err(download_error());
            }

            file.flush().await.map_err(|_| download_error())?;
            Ok(())
        })
    }
}

pub struct TranscriptionModelInitializer {
    transcription: Arc<TranscriptionService>,
}

impl TranscriptionModelInitializer {
    pub fn new(transcription: Arc<TranscriptionService>) -> Self {
        Self { transcription }
    }
}

impl ModelInitializer for TranscriptionModelInitializer {
    fn initialize(&self, path: &Path) -> Result<(), AppError> {
        self.transcription.load_model(path)
    }

    fn is_loaded(&self) -> bool {
        self.transcription.is_loaded()
    }
}

pub struct WhisperModelManager {
    artifact: ModelArtifact,
    paths: Arc<dyn ModelPathProvider>,
    downloader: Arc<dyn ModelDownloader>,
    initializer: Arc<dyn ModelInitializer>,
    status: Arc<Mutex<WhisperModelStatusPayload>>,
    sink: Mutex<Option<Arc<dyn WhisperModelEventSink>>>,
    ensure_lock: AsyncMutex<()>,
}

impl WhisperModelManager {
    pub fn new(
        paths: Arc<dyn ModelPathProvider>,
        downloader: Arc<dyn ModelDownloader>,
        initializer: Arc<dyn ModelInitializer>,
    ) -> Self {
        Self::with_artifact(WHISPER_BASE_EN, paths, downloader, initializer)
    }

    pub fn with_artifact(
        artifact: ModelArtifact,
        paths: Arc<dyn ModelPathProvider>,
        downloader: Arc<dyn ModelDownloader>,
        initializer: Arc<dyn ModelInitializer>,
    ) -> Self {
        Self {
            artifact,
            paths,
            downloader,
            initializer,
            status: Arc::new(Mutex::new(checking_status())),
            sink: Mutex::new(None),
            ensure_lock: AsyncMutex::new(()),
        }
    }

    pub fn set_event_sink(&self, sink: Arc<dyn WhisperModelEventSink>) {
        if let Ok(mut current) = self.sink.lock() {
            *current = Some(sink);
        }
    }

    pub fn status(&self) -> WhisperModelStatusPayload {
        self.status
            .lock()
            .map(|status| status.clone())
            .unwrap_or_else(|_| checking_status())
    }

    pub fn is_ready(&self) -> bool {
        self.status().state == WhisperModelState::Ready && self.initializer.is_loaded()
    }

    pub async fn ensure_ready(&self) -> Result<WhisperModelStatusPayload, AppError> {
        let _guard = self.ensure_lock.lock().await;

        if self.is_ready() {
            return Ok(self.status());
        }

        self.set_status(
            WhisperModelState::Checking,
            "Checking speech recognition...",
            None,
        );

        match self.ensure_ready_inner().await {
            Ok(()) => Ok(self.status()),
            Err(error) => Err(self.record_error(error)),
        }
    }

    async fn ensure_ready_inner(&self) -> Result<(), AppError> {
        let data_dir = self.paths.app_data_dir().map_err(|_| model_unavailable())?;
        fs::create_dir_all(&data_dir).map_err(|_| model_unavailable())?;

        let model_path = data_dir.join(self.artifact.filename);
        let partial_path = data_dir.join(format!("{}.part", self.artifact.filename));

        if model_path.exists() {
            let cache_check_path = model_path.clone();
            let artifact = self.artifact;
            let valid = tokio::task::spawn_blocking(move || {
                validate_model_file(&cache_check_path, &artifact).is_ok()
            })
            .await
            .unwrap_or(false);

            if !valid {
                let _ = remove_path(&model_path);
            }
        }

        if !model_path.exists() {
            let _ = fs::remove_file(&partial_path);
            self.set_status(
                WhisperModelState::Downloading,
                "Preparing speech recognition...",
                Some(DownloadProgress::new(0, self.artifact.expected_size)),
            );

            let artifact = self.artifact;
            let sink = self.sink.lock().ok().and_then(|sink| sink.clone());
            let status_shared = Arc::clone(&self.status);
            let last_emitted_percent = Arc::new(Mutex::new(0_u64));

            let on_progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync> =
                Arc::new(move |downloaded, total| {
                    let total = total.unwrap_or(artifact.expected_size).max(downloaded);
                    let percent = if total == 0 {
                        100
                    } else {
                        ((downloaded.min(total) * 100) / total) as u64
                    };

                    let should_emit = {
                        let mut last = last_emitted_percent
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if percent > *last || percent == 100 {
                            *last = percent;
                            true
                        } else {
                            false
                        }
                    };

                    if should_emit {
                        let progress = WhisperModelDownloadProgressPayload {
                            downloaded_bytes: downloaded,
                            total_bytes: total,
                            progress: percent as f32,
                        };
                        if let Some(sink) = sink.as_ref() {
                            sink.on_progress(&progress);
                        }
                        if let Ok(mut status) = status_shared.lock() {
                            *status = WhisperModelStatusPayload {
                                state: WhisperModelState::Downloading,
                                message: "Preparing speech recognition...".to_string(),
                                downloaded_bytes: Some(downloaded),
                                total_bytes: Some(total),
                                progress: Some(percent as f32),
                            };
                        }
                    }
                });

            let download_result = self
                .downloader
                .download(artifact.url, &partial_path, on_progress)
                .await;

            if let Err(error) = download_result {
                let _ = fs::remove_file(&partial_path);
                return Err(error);
            }

            let validation_path = partial_path.clone();
            let validation = tokio::task::spawn_blocking(move || {
                validate_model_file(&validation_path, &artifact)
            })
            .await
            .unwrap_or_else(|_| Err(model_unavailable()));
            if let Err(error) = validation {
                let _ = fs::remove_file(&partial_path);
                return Err(error);
            }

            fs::rename(&partial_path, &model_path).map_err(|_| model_unavailable())?;
        }

        self.set_status(
            WhisperModelState::Loading,
            "Loading speech recognition...",
            None,
        );

        let initializer = self.initializer.clone();
        let load_path = model_path.clone();
        tokio::task::spawn_blocking(move || initializer.initialize(&load_path))
            .await
            .map_err(|_| model_unavailable())??;

        if !self.initializer.is_loaded() {
            return Err(model_unavailable());
        }

        self.set_status(WhisperModelState::Ready, "Whisper is ready.", None);
        Ok(())
    }

    fn set_status(
        &self,
        state: WhisperModelState,
        message: impl Into<String>,
        download: Option<DownloadProgress>,
    ) {
        let status = WhisperModelStatusPayload {
            state,
            message: message.into(),
            downloaded_bytes: download.as_ref().map(|progress| progress.downloaded),
            total_bytes: download.as_ref().map(|progress| progress.total),
            progress: download.as_ref().map(|progress| progress.percent()),
        };

        if let Ok(mut current) = self.status.lock() {
            *current = status.clone();
        }
        if let Some(sink) = self.sink.lock().ok().and_then(|sink| sink.clone()) {
            sink.on_status(&status);
        }
    }

    fn record_error(&self, error: AppError) -> AppError {
        let message = if error.code == AppErrorCode::WhisperModelUnavailable {
            error.message
        } else {
            "Glance couldn't initialize speech recognition. Please try again.".to_string()
        };
        self.set_status(WhisperModelState::Error, message.clone(), None);
        AppError::new(AppErrorCode::WhisperModelUnavailable, message)
    }
}

pub fn validate_model_file(path: &Path, artifact: &ModelArtifact) -> Result<(), AppError> {
    let metadata = fs::metadata(path).map_err(|_| model_unavailable())?;
    if !metadata.is_file() || metadata.len() != artifact.expected_size {
        return Err(model_unavailable());
    }

    let mut file = File::open(path).map_err(|_| model_unavailable())?;
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic)
        .map_err(|_| model_unavailable())?;
    if u32::from_le_bytes(magic) != artifact.expected_magic {
        return Err(model_unavailable());
    }

    let expected_hash = parse_sha256(artifact.expected_sha256).ok_or_else(model_unavailable)?;
    let mut hasher = Sha256::new();
    hasher.update(magic);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|_| model_unavailable())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    if hasher.finalize().as_slice() != expected_hash.as_slice() {
        return Err(model_unavailable());
    }

    Ok(())
}

fn checking_status() -> WhisperModelStatusPayload {
    WhisperModelStatusPayload {
        state: WhisperModelState::Checking,
        message: "Checking speech recognition...".to_string(),
        downloaded_bytes: None,
        total_bytes: None,
        progress: None,
    }
}

fn remove_path(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn model_unavailable() -> AppError {
    AppError::new(
        AppErrorCode::WhisperModelUnavailable,
        "Glance couldn't initialize speech recognition.",
    )
}

fn download_error() -> AppError {
    AppError::new(
        AppErrorCode::WhisperModelUnavailable,
        "Speech recognition is taking longer than expected to download. Check your connection and try again.",
    )
}

struct DownloadProgress {
    downloaded: u64,
    total: u64,
}

impl DownloadProgress {
    fn new(downloaded: u64, total: u64) -> Self {
        Self { downloaded, total }
    }

    fn percent(&self) -> f32 {
        if self.total == 0 {
            100.0
        } else {
            ((self.downloaded.min(self.total) as f32 / self.total as f32) * 100.0).round()
        }
    }
}

fn parse_sha256(hex: &str) -> Option<[u8; 32]> {
    let bytes = hex.as_bytes();
    if bytes.len() != 64 {
        return None;
    }
    let mut out = [0_u8; 32];
    for (index, chunk) in bytes.chunks_exact(2).enumerate() {
        let high = hex_nibble(chunk[0])?;
        let low = hex_nibble(chunk[1])?;
        out[index] = (high << 4) | low;
    }
    Some(out)
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn hex_sha256(bytes: &[u8]) -> String {
        let digest = Sha256::digest(bytes);
        digest.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn fixture(content: &[u8]) -> ModelArtifact {
        ModelArtifact {
            filename: "ggml-base.en.bin",
            url: "https://example.invalid/ggml-base.en.bin",
            expected_size: content.len() as u64,
            expected_sha256: Box::leak(hex_sha256(content).into_boxed_str()),
            expected_magic: GGML_FILE_MAGIC,
        }
    }

    fn valid_bytes() -> Vec<u8> {
        let mut bytes = GGML_FILE_MAGIC.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[7_u8; 256]);
        bytes
    }

    struct TestPaths {
        dir: PathBuf,
        fail: bool,
    }

    impl ModelPathProvider for TestPaths {
        fn app_data_dir(&self) -> Result<PathBuf, AppError> {
            if self.fail {
                Err(AppError::internal())
            } else {
                Ok(self.dir.clone())
            }
        }
    }

    struct TestDownloader {
        result: Mutex<Option<Result<Vec<u8>, AppError>>>,
        calls: AtomicUsize,
        last_url: Mutex<Option<String>>,
        emit_progress: bool,
    }

    impl TestDownloader {
        fn succeeding(bytes: Vec<u8>) -> Self {
            Self {
                result: Mutex::new(Some(Ok(bytes))),
                calls: AtomicUsize::new(0),
                last_url: Mutex::new(None),
                emit_progress: true,
            }
        }

        fn failing() -> Self {
            Self {
                result: Mutex::new(Some(Err(download_error()))),
                calls: AtomicUsize::new(0),
                last_url: Mutex::new(None),
                emit_progress: false,
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl ModelDownloader for TestDownloader {
        fn download(
            &self,
            url: &str,
            destination: &Path,
            on_progress: Arc<dyn Fn(u64, Option<u64>) + Send + Sync>,
        ) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'static>> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut last) = self.last_url.lock() {
                *last = Some(url.to_string());
            }
            let outcome = self
                .result
                .lock()
                .ok()
                .and_then(|mut result| result.take())
                .unwrap_or_else(|| Err(download_error()));
            let destination = destination.to_path_buf();
            let emit_progress = self.emit_progress;

            Box::pin(async move {
                match outcome {
                    Ok(bytes) => {
                        if emit_progress {
                            on_progress((bytes.len() / 2) as u64, Some(bytes.len() as u64));
                            on_progress(bytes.len() as u64, Some(bytes.len() as u64));
                        }
                        tokio::fs::write(destination, &bytes)
                            .await
                            .map_err(|_| download_error())?;
                        Ok(())
                    }
                    Err(error) => {
                        tokio::fs::write(destination, b"partial")
                            .await
                            .map_err(|_| download_error())?;
                        Err(error)
                    }
                }
            })
        }
    }

    struct TestInitializer {
        fail: Mutex<bool>,
        loaded: Mutex<bool>,
        calls: AtomicUsize,
        last_path: Mutex<Option<PathBuf>>,
    }

    impl TestInitializer {
        fn succeeding() -> Self {
            Self {
                fail: Mutex::new(false),
                loaded: Mutex::new(false),
                calls: AtomicUsize::new(0),
                last_path: Mutex::new(None),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl ModelInitializer for TestInitializer {
        fn initialize(&self, path: &Path) -> Result<(), AppError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut last) = self.last_path.lock() {
                *last = Some(path.to_path_buf());
            }
            if *self
                .fail
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
            {
                return Err(model_unavailable());
            }
            if let Ok(mut loaded) = self.loaded.lock() {
                *loaded = true;
            }
            Ok(())
        }

        fn is_loaded(&self) -> bool {
            *self
                .loaded
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }
    }

    struct RecordingSink {
        statuses: Mutex<Vec<WhisperModelStatusPayload>>,
        progress: Mutex<Vec<WhisperModelDownloadProgressPayload>>,
    }

    impl RecordingSink {
        fn new() -> Self {
            Self {
                statuses: Mutex::new(Vec::new()),
                progress: Mutex::new(Vec::new()),
            }
        }
    }

    impl WhisperModelEventSink for RecordingSink {
        fn on_status(&self, status: &WhisperModelStatusPayload) {
            if let Ok(mut statuses) = self.statuses.lock() {
                statuses.push(status.clone());
            }
        }

        fn on_progress(&self, progress: &WhisperModelDownloadProgressPayload) {
            if let Ok(mut events) = self.progress.lock() {
                events.push(progress.clone());
            }
        }
    }

    fn unique_dir(label: &str) -> PathBuf {
        static ID: AtomicUsize = AtomicUsize::new(0);
        let id = ID.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!(
            "glance-whisper-manager-{label}-{}-{id}",
            std::process::id()
        ))
    }

    #[tokio::test]
    async fn downloads_and_initializes_model_in_app_data_dir() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("download");
        let paths = Arc::new(TestPaths {
            dir: dir.clone(),
            fail: false,
        });
        let downloader = Arc::new(TestDownloader::succeeding(bytes.clone()));
        let initializer = Arc::new(TestInitializer::succeeding());
        let manager = WhisperModelManager::with_artifact(
            artifact,
            paths,
            downloader.clone(),
            initializer.clone(),
        );

        let status = manager.ensure_ready().await.unwrap();

        assert_eq!(status.state, WhisperModelState::Ready);
        assert_eq!(downloader.calls(), 1);
        assert_eq!(initializer.calls(), 1);
        assert_eq!(
            initializer.last_path.lock().unwrap().as_deref(),
            Some(dir.join("ggml-base.en.bin").as_path())
        );
        assert_eq!(fs::read(dir.join("ggml-base.en.bin")).unwrap(), bytes);
        assert!(!dir.join("ggml-base.en.bin.part").exists());

        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn reuses_valid_cached_model_without_downloading() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("cached");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ggml-base.en.bin"), &bytes).unwrap();

        let downloader = Arc::new(TestDownloader::succeeding(valid_bytes()));
        let initializer = Arc::new(TestInitializer::succeeding());
        let manager = WhisperModelManager::with_artifact(
            artifact,
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            downloader.clone(),
            initializer.clone(),
        );

        let status = manager.ensure_ready().await.unwrap();

        assert_eq!(status.state, WhisperModelState::Ready);
        assert_eq!(downloader.calls(), 0);
        assert_eq!(initializer.calls(), 1);

        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn replaces_corrupt_cached_model_with_a_fresh_download() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("corrupt");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("ggml-base.en.bin"), b"corrupt").unwrap();

        let downloader = Arc::new(TestDownloader::succeeding(bytes.clone()));
        let initializer = Arc::new(TestInitializer::succeeding());
        let manager = WhisperModelManager::with_artifact(
            artifact,
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            downloader.clone(),
            initializer.clone(),
        );

        assert_eq!(
            manager.ensure_ready().await.unwrap().state,
            WhisperModelState::Ready
        );
        assert_eq!(downloader.calls(), 1);
        assert_eq!(fs::read(dir.join("ggml-base.en.bin")).unwrap(), bytes);

        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn reports_missing_app_data_dir_safely_without_initializing() {
        let dir = unique_dir("bad-dir");
        let downloader = Arc::new(TestDownloader::succeeding(valid_bytes()));
        let initializer = Arc::new(TestInitializer::succeeding());
        let manager = WhisperModelManager::with_artifact(
            fixture(&valid_bytes()),
            Arc::new(TestPaths { dir, fail: true }),
            downloader.clone(),
            initializer.clone(),
        );

        let error = manager.ensure_ready().await.unwrap_err();

        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
        assert!(!error.message.contains('/'));
        assert_eq!(manager.status().state, WhisperModelState::Error);
        assert_eq!(downloader.calls(), 0);
        assert_eq!(initializer.calls(), 0);
    }

    #[tokio::test]
    async fn directory_at_model_path_is_rejected_and_redownloaded() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("directory");
        fs::create_dir_all(dir.join("ggml-base.en.bin")).unwrap();

        let downloader = Arc::new(TestDownloader::succeeding(bytes));
        let initializer = Arc::new(TestInitializer::succeeding());
        let manager = WhisperModelManager::with_artifact(
            artifact,
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            downloader.clone(),
            initializer,
        );

        assert_eq!(
            manager.ensure_ready().await.unwrap().state,
            WhisperModelState::Ready
        );
        assert_eq!(downloader.calls(), 1);

        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn initialization_failure_sets_error_status_and_retry_succeeds() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("retry");
        let downloader = Arc::new(TestDownloader::succeeding(bytes));
        let initializer = Arc::new(TestInitializer::succeeding());
        *initializer.fail.lock().unwrap() = true;

        let manager = WhisperModelManager::with_artifact(
            artifact,
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            downloader.clone(),
            initializer.clone(),
        );

        let error = manager.ensure_ready().await.unwrap_err();
        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
        assert_eq!(manager.status().state, WhisperModelState::Error);
        assert_eq!(downloader.calls(), 1);

        *initializer.fail.lock().unwrap() = false;
        let status = manager.ensure_ready().await.unwrap();
        assert_eq!(status.state, WhisperModelState::Ready);
        assert_eq!(downloader.calls(), 1);
        assert_eq!(initializer.calls(), 2);

        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn download_failure_cleans_partial_file_and_allows_retry() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("partial");
        let downloader = Arc::new(TestDownloader::failing());
        let initializer = Arc::new(TestInitializer::succeeding());
        let manager = WhisperModelManager::with_artifact(
            artifact,
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            downloader.clone(),
            initializer.clone(),
        );

        let error = manager.ensure_ready().await.unwrap_err();
        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
        assert_eq!(manager.status().state, WhisperModelState::Error);
        assert!(!dir.join("ggml-base.en.bin.part").exists());
        assert!(!dir.join("ggml-base.en.bin").exists());

        let replacement = Arc::new(TestDownloader::succeeding(bytes));
        let retry_manager = WhisperModelManager::with_artifact(
            fixture(&valid_bytes()),
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            replacement.clone(),
            initializer,
        );
        assert_eq!(
            retry_manager.ensure_ready().await.unwrap().state,
            WhisperModelState::Ready
        );
        assert_eq!(replacement.calls(), 1);

        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn concurrent_ensure_ready_calls_do_not_duplicate_initialization() {
        let bytes = valid_bytes();
        let dir = unique_dir("concurrent");
        let downloader = Arc::new(TestDownloader::succeeding(bytes.clone()));
        let initializer = Arc::new(TestInitializer::succeeding());
        let manager = Arc::new(WhisperModelManager::with_artifact(
            fixture(&bytes),
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            downloader.clone(),
            initializer.clone(),
        ));

        let first = {
            let manager = manager.clone();
            tokio::spawn(async move { manager.ensure_ready().await })
        };
        let second = {
            let manager = manager.clone();
            tokio::spawn(async move { manager.ensure_ready().await })
        };

        assert_eq!(
            first.await.unwrap().unwrap().state,
            WhisperModelState::Ready
        );
        assert_eq!(
            second.await.unwrap().unwrap().state,
            WhisperModelState::Ready
        );
        assert_eq!(downloader.calls(), 1);
        assert_eq!(initializer.calls(), 1);
        assert!(manager.is_ready());

        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn emits_status_transitions_and_download_progress() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("events");
        let sink = Arc::new(RecordingSink::new());
        let manager = WhisperModelManager::with_artifact(
            artifact,
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            Arc::new(TestDownloader::succeeding(bytes)),
            Arc::new(TestInitializer::succeeding()),
        );
        manager.set_event_sink(sink.clone());

        assert_eq!(
            manager.ensure_ready().await.unwrap().state,
            WhisperModelState::Ready
        );

        let states: Vec<WhisperModelState> = sink
            .statuses
            .lock()
            .unwrap()
            .iter()
            .map(|status| status.state)
            .collect();
        assert_eq!(
            states,
            vec![
                WhisperModelState::Checking,
                WhisperModelState::Downloading,
                WhisperModelState::Loading,
                WhisperModelState::Ready,
            ]
        );
        let progress_events = sink.progress.lock().unwrap();
        assert_eq!(progress_events.len(), 2);
        assert_eq!(progress_events.last().unwrap().progress, 100.0);
        assert_eq!(manager.status().state, WhisperModelState::Ready);

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn validation_rejects_bad_magic_bad_hash_and_wrong_size() {
        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("validation");
        fs::create_dir_all(&dir).unwrap();

        let bad_magic_path = dir.join("bad-magic.bin");
        let mut magic_bytes = bytes.clone();
        magic_bytes[0] = b'x';
        fs::write(&bad_magic_path, &magic_bytes).unwrap();
        assert_eq!(
            validate_model_file(&bad_magic_path, &artifact)
                .unwrap_err()
                .code,
            AppErrorCode::WhisperModelUnavailable
        );

        let bad_hash_path = dir.join("bad-hash.bin");
        let mut hash_bytes = bytes.clone();
        *hash_bytes.last_mut().unwrap() ^= 0xff;
        fs::write(&bad_hash_path, &hash_bytes).unwrap();
        assert_eq!(
            validate_model_file(&bad_hash_path, &artifact)
                .unwrap_err()
                .code,
            AppErrorCode::WhisperModelUnavailable
        );

        let bad_size_path = dir.join("bad-size.bin");
        fs::write(&bad_size_path, &bytes[..bytes.len() - 1]).unwrap();
        assert_eq!(
            validate_model_file(&bad_size_path, &artifact)
                .unwrap_err()
                .code,
            AppErrorCode::WhisperModelUnavailable
        );

        let valid_path = dir.join("valid.bin");
        fs::write(&valid_path, &bytes).unwrap();
        assert!(validate_model_file(&valid_path, &artifact).is_ok());

        let _ = fs::remove_dir_all(dir);
    }

    #[cfg(unix)]
    #[test]
    fn unreadable_model_file_is_rejected_safely() {
        use std::os::unix::fs::PermissionsExt;

        let bytes = valid_bytes();
        let artifact = fixture(&bytes);
        let dir = unique_dir("unreadable");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("unreadable.bin");
        fs::write(&path, &bytes).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();

        let error = validate_model_file(&path, &artifact).unwrap_err();

        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(error.code, AppErrorCode::WhisperModelUnavailable);
        assert!(!error.message.contains('/'));
        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn cached_real_model_path_is_supported_when_explicitly_enabled() {
        let Ok(model_path) = std::env::var("GLANCE_TEST_CACHED_MODEL") else {
            return;
        };
        let source = PathBuf::from(model_path);
        assert!(
            validate_model_file(&source, &WHISPER_BASE_EN).is_ok(),
            "validate_model_file failed"
        );

        let dir = unique_dir("cached-real");
        fs::create_dir_all(&dir).unwrap();
        fs::copy(&source, dir.join(WHISPER_BASE_EN.filename)).unwrap();

        let manager = WhisperModelManager::new(
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            Arc::new(TestDownloader::failing()),
            Arc::new(TranscriptionModelInitializer::new(Arc::new(
                TranscriptionService::new(),
            ))),
        );
        let status = manager.ensure_ready().await.unwrap();
        assert_eq!(status.state, WhisperModelState::Ready);
        assert!(manager.is_ready());
        let _ = fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn real_managed_initialization_when_explicitly_enabled() {
        if std::env::var_os("GLANCE_TEST_REAL_MODEL").is_none() {
            return;
        }

        let dir = unique_dir("real");
        let manager = WhisperModelManager::new(
            Arc::new(TestPaths {
                dir: dir.clone(),
                fail: false,
            }),
            Arc::new(HttpModelDownloader::default()),
            Arc::new(TranscriptionModelInitializer::new(Arc::new(
                TranscriptionService::new(),
            ))),
        );

        let status = manager.ensure_ready().await.unwrap();
        assert_eq!(status.state, WhisperModelState::Ready);
        assert!(manager.is_ready());
        assert!(dir.join(WHISPER_BASE_EN.filename).exists());

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn production_artifact_has_verified_hash_and_magic() {
        assert_eq!(WHISPER_BASE_EN.expected_size, 147_964_211);
        assert_eq!(WHISPER_BASE_EN.expected_magic.to_le_bytes(), *b"lmgg");
        assert!(parse_sha256(WHISPER_BASE_EN.expected_sha256).is_some());
        assert!(
            WHISPER_BASE_EN
                .url
                .starts_with("https://huggingface.co/ggerganov/whisper.cpp/")
        );
    }
}
