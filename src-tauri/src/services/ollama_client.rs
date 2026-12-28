use crate::errors::{AppError, AppErrorCode};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use serde_json::{Value, json};
use std::fmt;
use std::future::Future;
use std::time::Duration;

pub const DEFAULT_ENDPOINT: &str = "http://127.0.0.1:11434";
pub const DEFAULT_MODEL: &str = "llava:latest";
pub const DEFAULT_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OllamaConfig {
    pub endpoint: String,
    pub model: String,
    pub timeout: Duration,
}

impl Default for OllamaConfig {
    fn default() -> Self {
        Self {
            endpoint: DEFAULT_ENDPOINT.to_string(),
            model: DEFAULT_MODEL.to_string(),
            timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
        }
    }
}

impl OllamaConfig {
    pub fn from_env() -> Self {
        Self::resolve(|key| std::env::var(key).ok())
    }

    pub fn resolve<F>(get_env: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let defaults = Self::default();
        let endpoint = get_env("GLANCE_OLLAMA_ENDPOINT")
            .map(|value| value.trim().to_string())
            .filter(|value| is_valid_endpoint(value))
            .unwrap_or(defaults.endpoint);
        let model = get_env("GLANCE_OLLAMA_MODEL")
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or(defaults.model);
        let timeout = get_env("GLANCE_OLLAMA_TIMEOUT_SECS")
            .and_then(|value| value.trim().parse::<u64>().ok())
            .filter(|secs| *secs > 0 && *secs <= 86_400)
            .map(Duration::from_secs)
            .unwrap_or(defaults.timeout);

        Self {
            endpoint,
            model,
            timeout,
        }
    }

    pub fn chat_url(&self) -> String {
        format!("{}/api/chat", self.endpoint.trim_end_matches('/'))
    }

    pub fn tags_url(&self) -> String {
        format!("{}/api/tags", self.endpoint.trim_end_matches('/'))
    }
}

fn is_valid_endpoint(value: &str) -> bool {
    match reqwest::Url::parse(value) {
        Ok(url) => {
            (url.scheme() == "http" || url.scheme() == "https")
                && url.host_str().is_some()
                && url.port_or_known_default().is_some()
        }
        Err(_) => false,
    }
}

pub fn normalize_model_name(name: &str) -> String {
    let trimmed = name.trim().to_ascii_lowercase();
    if trimmed.contains(':') {
        trimmed
    } else {
        format!("{trimmed}:latest")
    }
}

#[derive(Debug, Clone)]
pub enum OllamaClientError {
    Connection,
    Timeout,
    HttpStatus(u16),
    MalformedResponse,
    InvalidInput(&'static str),
}

impl fmt::Display for OllamaClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connection => f.write_str("Local Ollama server is unavailable."),
            Self::Timeout => f.write_str("The Ollama request timed out."),
            Self::HttpStatus(_) => f.write_str("Ollama could not process the request."),
            Self::MalformedResponse => f.write_str("Ollama returned an unexpected response."),
            Self::InvalidInput(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for OllamaClientError {}

impl From<OllamaClientError> for AppError {
    fn from(error: OllamaClientError) -> Self {
        match error {
            OllamaClientError::Connection | OllamaClientError::Timeout => AppError::new(
                AppErrorCode::OllamaUnavailable,
                "Local Ollama server is unavailable.",
            ),
            OllamaClientError::HttpStatus(404) => AppError::new(
                AppErrorCode::NoEligibleVisionModel,
                "The configured Ollama vision model is not available.",
            ),
            OllamaClientError::HttpStatus(_) | OllamaClientError::MalformedResponse => {
                AppError::new(
                    AppErrorCode::ModelRequestFailed,
                    "Ollama could not process the request.",
                )
            }
            OllamaClientError::InvalidInput(message) => AppError::invalid_input(message),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TransportResponse {
    pub body: Value,
}

pub trait OllamaTransport: Send + Sync {
    fn post_json(
        &self,
        url: String,
        body: Value,
    ) -> impl Future<Output = Result<TransportResponse, OllamaClientError>> + Send;

    fn get_json(
        &self,
        url: String,
    ) -> impl Future<Output = Result<TransportResponse, OllamaClientError>> + Send;
}

#[derive(Clone)]
pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    pub fn new(timeout: Duration) -> Result<Self, OllamaClientError> {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|_| OllamaClientError::Connection)?;
        Ok(Self { client })
    }
}

fn map_reqwest_error(error: reqwest::Error) -> OllamaClientError {
    if error.is_timeout() {
        OllamaClientError::Timeout
    } else if error.is_decode() {
        OllamaClientError::MalformedResponse
    } else {
        OllamaClientError::Connection
    }
}

impl OllamaTransport for ReqwestTransport {
    async fn post_json(
        &self,
        url: String,
        body: Value,
    ) -> Result<TransportResponse, OllamaClientError> {
        let response = self
            .client
            .post(url)
            .json(&body)
            .send()
            .await
            .map_err(map_reqwest_error)?;
        let status = response.status().as_u16();
        if !response.status().is_success() {
            return Err(OllamaClientError::HttpStatus(status));
        }
        let body = response.json::<Value>().await.map_err(map_reqwest_error)?;
        Ok(TransportResponse { body })
    }

    async fn get_json(&self, url: String) -> Result<TransportResponse, OllamaClientError> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(map_reqwest_error)?;
        let status = response.status().as_u16();
        if !response.status().is_success() {
            return Err(OllamaClientError::HttpStatus(status));
        }
        let body = response.json::<Value>().await.map_err(map_reqwest_error)?;
        Ok(TransportResponse { body })
    }
}

pub struct OllamaClient<T: OllamaTransport = ReqwestTransport> {
    config: OllamaConfig,
    transport: T,
}

impl OllamaClient<ReqwestTransport> {
    pub fn with_default_transport(config: OllamaConfig) -> Result<Self, OllamaClientError> {
        let transport = ReqwestTransport::new(config.timeout)?;
        Ok(Self::new(config, transport))
    }
}

impl<T: OllamaTransport> OllamaClient<T> {
    pub fn new(config: OllamaConfig, transport: T) -> Self {
        Self { config, transport }
    }

    #[allow(dead_code, reason = "used by application-state tests and diagnostics")]
    pub fn config(&self) -> &OllamaConfig {
        &self.config
    }

    pub fn build_chat_request(&self, question: &str, png_bytes: &[u8]) -> Value {
        json!({
            "model": self.config.model,
            "messages": [{
                "role": "user",
                "content": question.trim(),
                "images": [BASE64.encode(png_bytes)]
            }],
            "stream": false
        })
    }

    pub fn parse_chat_response(body: &Value) -> Result<String, OllamaClientError> {
        let content = body
            .get("message")
            .and_then(|message| message.get("content"))
            .and_then(|content| content.as_str())
            .ok_or(OllamaClientError::MalformedResponse)?;
        let answer = content.trim();
        if answer.is_empty() {
            return Err(OllamaClientError::MalformedResponse);
        }
        Ok(answer.to_string())
    }

    pub async fn check_connection(&self) -> Result<(), OllamaClientError> {
        self.transport
            .get_json(self.config.tags_url())
            .await
            .map(|_| ())
    }

    pub async fn is_model_available(&self) -> Result<bool, OllamaClientError> {
        let response = self.transport.get_json(self.config.tags_url()).await?;
        let models = response
            .body
            .get("models")
            .and_then(|models| models.as_array())
            .ok_or(OllamaClientError::MalformedResponse)?;
        let expected = normalize_model_name(&self.config.model);
        Ok(models
            .iter()
            .filter_map(|model| model.get("name").and_then(|name| name.as_str()))
            .any(|name| normalize_model_name(name) == expected))
    }

    pub async fn ask_with_image(
        &self,
        question: &str,
        png_bytes: &[u8],
    ) -> Result<String, OllamaClientError> {
        let trimmed = question.trim();
        if trimmed.is_empty() {
            return Err(OllamaClientError::InvalidInput("Question cannot be empty."));
        }
        if png_bytes.is_empty() {
            return Err(OllamaClientError::InvalidInput(
                "Screenshot is unavailable.",
            ));
        }
        let body = self.build_chat_request(trimmed, png_bytes);
        let response = self
            .transport
            .post_json(self.config.chat_url(), body)
            .await?;
        Self::parse_chat_response(&response.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct MockTransport {
        post_result: Arc<Mutex<Option<Result<TransportResponse, OllamaClientError>>>>,
        get_result: Arc<Mutex<Option<Result<TransportResponse, OllamaClientError>>>>,
        recorded_posts: Arc<Mutex<Vec<(String, Value)>>>,
        recorded_gets: Arc<Mutex<Vec<String>>>,
    }

    impl MockTransport {
        fn with_post(result: Result<Value, OllamaClientError>) -> Self {
            let transport = Self::default();
            *transport.post_result.lock().unwrap() =
                Some(result.map(|body| TransportResponse { body }));
            transport
        }

        fn with_get(result: Result<Value, OllamaClientError>) -> Self {
            let transport = Self::default();
            *transport.get_result.lock().unwrap() =
                Some(result.map(|body| TransportResponse { body }));
            transport
        }
    }

    impl OllamaTransport for MockTransport {
        async fn post_json(
            &self,
            url: String,
            body: Value,
        ) -> Result<TransportResponse, OllamaClientError> {
            self.recorded_posts.lock().unwrap().push((url, body));
            self.post_result
                .lock()
                .unwrap()
                .as_ref()
                .cloned()
                .expect("mock post result must be configured")
        }

        async fn get_json(&self, url: String) -> Result<TransportResponse, OllamaClientError> {
            self.recorded_gets.lock().unwrap().push(url);
            self.get_result
                .lock()
                .unwrap()
                .as_ref()
                .cloned()
                .expect("mock get result must be configured")
        }
    }

    fn client_with(transport: MockTransport) -> OllamaClient<MockTransport> {
        OllamaClient::new(OllamaConfig::default(), transport)
    }

    #[test]
    fn config_defaults_use_local_endpoint_model_and_timeout() {
        let config = OllamaConfig::default();
        assert_eq!(config.endpoint, "http://127.0.0.1:11434");
        assert_eq!(config.model, "llava:latest");
        assert_eq!(config.timeout, Duration::from_secs(120));
        assert_eq!(config.chat_url(), "http://127.0.0.1:11434/api/chat");
        assert_eq!(config.tags_url(), "http://127.0.0.1:11434/api/tags");
    }

    #[test]
    fn config_resolve_applies_valid_environment_overrides() {
        let env: HashMap<&str, String> = [
            ("GLANCE_OLLAMA_ENDPOINT", "http://localhost:12000/"),
            ("GLANCE_OLLAMA_MODEL", "  qwen2.5vl:7b  "),
            ("GLANCE_OLLAMA_TIMEOUT_SECS", "45"),
        ]
        .into_iter()
        .map(|(key, value)| (key, value.to_string()))
        .collect();
        let config = OllamaConfig::resolve(|key| env.get(key).cloned());
        assert_eq!(config.endpoint, "http://localhost:12000/");
        assert_eq!(config.model, "qwen2.5vl:7b");
        assert_eq!(config.timeout, Duration::from_secs(45));
        assert_eq!(config.chat_url(), "http://localhost:12000/api/chat");
    }

    #[test]
    fn config_resolve_ignores_invalid_overrides_safely() {
        let env: HashMap<&str, String> = [
            ("GLANCE_OLLAMA_ENDPOINT", "file:///etc/passwd"),
            ("GLANCE_OLLAMA_MODEL", "   "),
            ("GLANCE_OLLAMA_TIMEOUT_SECS", "0"),
        ]
        .into_iter()
        .map(|(key, value)| (key, value.to_string()))
        .collect();
        let config = OllamaConfig::resolve(|key| env.get(key).cloned());
        assert_eq!(config, OllamaConfig::default());
    }

    #[test]
    fn normalize_model_name_treats_missing_tag_as_latest() {
        assert_eq!(normalize_model_name("llava"), "llava:latest");
        assert_eq!(normalize_model_name("  LLaVA:Latest "), "llava:latest");
        assert_eq!(normalize_model_name("llava:7b"), "llava:7b");
    }

    #[test]
    fn build_chat_request_encodes_exact_png_bytes_and_stream_false() {
        let client = client_with(MockTransport::default());
        let png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0xff];
        let request = client.build_chat_request("  What is on screen?  ", &png);

        assert_eq!(request["model"], "llava:latest");
        assert_eq!(request["stream"], false);
        let messages = request["messages"].as_array().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["role"], "user");
        assert_eq!(messages[0]["content"], "What is on screen?");

        let images = messages[0]["images"].as_array().unwrap();
        assert_eq!(images.len(), 1);
        let encoded = images[0].as_str().unwrap();
        let decoded = BASE64.decode(encoded).unwrap();
        assert_eq!(decoded, png);
    }

    #[test]
    fn ask_with_image_sends_trimmed_question_image_and_parses_answer() {
        tauri::async_runtime::block_on(async {
            let transport = MockTransport::with_post(Ok(json!({
                "model": "llava:latest",
                "message": { "role": "assistant", "content": "  A terminal window.  " },
                "done": true
            })));
            let client = client_with(transport.clone());
            let png = vec![1, 2, 3, 4, 5];

            let answer = client
                .ask_with_image("  Describe this  ", &png)
                .await
                .unwrap();
            assert_eq!(answer, "A terminal window.");

            let posts = transport.recorded_posts.lock().unwrap();
            assert_eq!(posts.len(), 1);
            assert_eq!(posts[0].0, "http://127.0.0.1:11434/api/chat");
            assert_eq!(posts[0].1["messages"][0]["content"], "Describe this");
            assert_eq!(
                BASE64
                    .decode(posts[0].1["messages"][0]["images"][0].as_str().unwrap())
                    .unwrap(),
                png
            );
            assert_eq!(posts[0].1["stream"], false);
        });
    }

    #[test]
    fn parse_chat_response_rejects_malformed_and_empty_answers() {
        assert!(matches!(
            OllamaClient::<MockTransport>::parse_chat_response(&json!({"message": {}})),
            Err(OllamaClientError::MalformedResponse)
        ));
        assert!(matches!(
            OllamaClient::<MockTransport>::parse_chat_response(
                &json!({"message": {"content": "   "}})
            ),
            Err(OllamaClientError::MalformedResponse)
        ));
        assert!(matches!(
            OllamaClient::<MockTransport>::parse_chat_response(
                &json!({"error": "model not found"})
            ),
            Err(OllamaClientError::MalformedResponse)
        ));
    }

    #[test]
    fn ask_with_image_maps_http_and_missing_model_errors() {
        tauri::async_runtime::block_on(async {
            let transport = MockTransport::with_post(Err(OllamaClientError::HttpStatus(500)));
            let err: AppError = client_with(transport)
                .ask_with_image("question", &[1])
                .await
                .unwrap_err()
                .into();
            assert_eq!(err.code, AppErrorCode::ModelRequestFailed);

            let transport = MockTransport::with_post(Err(OllamaClientError::HttpStatus(404)));
            let err: AppError = client_with(transport)
                .ask_with_image("question", &[1])
                .await
                .unwrap_err()
                .into();
            assert_eq!(err.code, AppErrorCode::NoEligibleVisionModel);
        });
    }

    #[test]
    fn ask_with_image_maps_connection_and_timeout_errors() {
        tauri::async_runtime::block_on(async {
            let transport = MockTransport::with_post(Err(OllamaClientError::Connection));
            let err: AppError = client_with(transport)
                .ask_with_image("question", &[1])
                .await
                .unwrap_err()
                .into();
            assert_eq!(err.code, AppErrorCode::OllamaUnavailable);

            let transport = MockTransport::with_post(Err(OllamaClientError::Timeout));
            let err: AppError = client_with(transport)
                .ask_with_image("question", &[1])
                .await
                .unwrap_err()
                .into();
            assert_eq!(err.code, AppErrorCode::OllamaUnavailable);
        });
    }

    #[test]
    fn ask_with_image_rejects_empty_question_and_empty_image() {
        tauri::async_runtime::block_on(async {
            let transport = MockTransport::with_post(Ok(json!({
                "message": { "content": "answer" }
            })));
            let client = client_with(transport.clone());
            assert!(matches!(
                client.ask_with_image("   ", &[1]).await,
                Err(OllamaClientError::InvalidInput(_))
            ));
            assert!(matches!(
                client.ask_with_image("question", &[]).await,
                Err(OllamaClientError::InvalidInput(_))
            ));
            assert!(transport.recorded_posts.lock().unwrap().is_empty());
        });
    }

    #[test]
    fn is_model_available_normalizes_names_and_reports_missing_model() {
        tauri::async_runtime::block_on(async {
            let transport = MockTransport::with_get(Ok(json!({
                "models": [{ "name": "llava:latest" }, { "name": "mistral:7b" }]
            })));
            let config = OllamaConfig {
                model: "llava".to_string(),
                ..Default::default()
            };
            let client = OllamaClient::new(config, transport.clone());

            assert!(client.is_model_available().await.unwrap());
            assert_eq!(
                transport.recorded_gets.lock().unwrap()[0],
                "http://127.0.0.1:11434/api/tags"
            );

            let config = OllamaConfig {
                model: "qwen2.5vl:7b".to_string(),
                ..Default::default()
            };
            let client = OllamaClient::new(config, transport);
            assert!(!client.is_model_available().await.unwrap());
        });
    }

    #[test]
    fn check_connection_calls_tags_endpoint() {
        tauri::async_runtime::block_on(async {
            let transport = MockTransport::with_get(Ok(json!({ "models": [] })));
            let client = client_with(transport.clone());
            client.check_connection().await.unwrap();
            assert_eq!(transport.recorded_gets.lock().unwrap().len(), 1);
        });
    }
}
