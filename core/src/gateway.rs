//! AI gateway: OpenAI-compatible streaming chat completions.
//! Works with OpenRouter, OpenAI-compatible providers, and local servers.
//! HTTPS only, except HTTP on localhost for local models.

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use zeroize::Zeroize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderKind {
    OpenRouter,
    OpenAiCompatible,
    Local,
}

impl ProviderKind {
    pub fn from_config(value: &str) -> Self {
        match value {
            "openai-compatible" => Self::OpenAiCompatible,
            "local" => Self::Local,
            _ => Self::OpenRouter,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter",
            Self::OpenAiCompatible => "openai-compatible",
            Self::Local => "local",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::OpenRouter => "OpenRouter",
            Self::OpenAiCompatible => "OpenAI-compatible",
            Self::Local => "Local (localhost)",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::OpenAiCompatible => "https://api.openai.com/v1",
            Self::Local => "http://127.0.0.1:8787/v1",
        }
    }

    pub fn requires_key(self) -> bool {
        !matches!(self, Self::Local)
    }
}

pub const PROVIDER_OPTIONS: [(&str, &str); 3] = [
    ("openrouter", "OpenRouter"),
    ("openai-compatible", "OpenAI-compatible"),
    ("local", "Local (localhost)"),
];

/// Remote providers must use HTTPS. HTTP is allowed only for localhost.
pub fn validate_base_url(_kind: ProviderKind, base_url: &str) -> Result<(), String> {
    let url = base_url.trim();
    if url.is_empty() {
        return Err("Base URL is required.".to_string());
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("https://") {
        return Ok(());
    }
    if lower.starts_with("http://") {
        let host = lower
            .trim_start_matches("http://")
            .split(['/', ':'])
            .next()
            .unwrap_or("");
        let is_local_host = host == "localhost" || host == "127.0.0.1" || host == "[::1]";
        if is_local_host {
            return Ok(());
        }
        return Err(
            "Use https:// for remote providers. http:// is allowed only for localhost.".to_string(),
        );
    }
    Err("Base URL must start with https:// (or http:// for localhost).".to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    NoInternet,
    BadKey,
    RateLimited,
    Timeout,
    ModelNotFound,
    ProviderError,
    Cancelled,
}

impl ErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoInternet => "no_internet",
            Self::BadKey => "bad_key",
            Self::RateLimited => "rate_limited",
            Self::Timeout => "timeout",
            Self::ModelNotFound => "model_not_found",
            Self::ProviderError => "provider_error",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::NoInternet => "Cannot reach the provider.",
            Self::BadKey => "The API key was rejected.",
            Self::RateLimited => "The provider rate limit was reached.",
            Self::Timeout => "The provider did not answer in time.",
            Self::ModelNotFound => "The model was not found.",
            Self::ProviderError => "The provider returned an error.",
            Self::Cancelled => "The answer was cancelled.",
        }
    }

    pub fn action(self) -> &'static str {
        match self {
            Self::NoInternet => "Check your internet connection and the base URL.",
            Self::BadKey => "Check the API key in Settings, then test again.",
            Self::RateLimited => "Wait a moment and retry.",
            Self::Timeout => "Check the connection and retry.",
            Self::ModelNotFound => "Check the model name in Settings.",
            Self::ProviderError => "Try again. If it repeats, check the provider status.",
            Self::Cancelled => "Ask again when you are ready.",
        }
    }

    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::RateLimited | Self::Timeout | Self::ProviderError
        )
    }

    /// All error codes and their user-facing text (for the help page).
    pub fn all() -> Vec<ErrorCode> {
        vec![
            Self::NoInternet,
            Self::BadKey,
            Self::RateLimited,
            Self::Timeout,
            Self::ModelNotFound,
            Self::ProviderError,
            Self::Cancelled,
        ]
    }

    pub fn full_text(self) -> String {
        format!("{} {}", self.message(), self.action())
    }
}

#[derive(Debug, Clone)]
pub struct GatewayError {
    pub code: ErrorCode,
    /// Extra detail for logs. Do not show raw provider bodies to the user.
    pub detail: String,
}

impl GatewayError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }

    pub fn code_str(&self) -> &'static str {
        self.code.as_str()
    }

    pub fn user_message(&self) -> String {
        self.code.full_text()
    }
}

impl fmt::Display for GatewayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.user_message(), self.code.as_str())
    }
}

impl std::error::Error for GatewayError {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".into(),
            content: content.into(),
        }
    }
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".into(),
            content: content.into(),
        }
    }
    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".into(),
            content: content.into(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct GatewayConfig {
    pub provider: ProviderKind,
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub connect_timeout: Duration,
    pub idle_timeout: Duration,
    pub total_timeout: Duration,
    pub max_retries: u32,
    pub retry_base_delay: Duration,
}

impl GatewayConfig {
    pub fn new(
        provider: ProviderKind,
        base_url: impl Into<String>,
        model: impl Into<String>,
        api_key: Option<String>,
    ) -> Self {
        Self {
            provider,
            base_url: base_url.into(),
            model: model.into(),
            api_key,
            connect_timeout: Duration::from_secs(10),
            idle_timeout: Duration::from_secs(60),
            total_timeout: Duration::from_secs(180),
            max_retries: 2,
            retry_base_delay: Duration::from_millis(500),
        }
    }

    pub fn with_timeouts(mut self, connect: Duration, idle: Duration, total: Duration) -> Self {
        self.connect_timeout = connect;
        self.idle_timeout = idle;
        self.total_timeout = total;
        self
    }

    pub fn with_retry(mut self, max_retries: u32, base_delay: Duration) -> Self {
        self.max_retries = max_retries;
        self.retry_base_delay = base_delay;
        self
    }
}

impl Drop for GatewayConfig {
    fn drop(&mut self) {
        if let Some(key) = self.api_key.as_mut() {
            key.zeroize();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatResult {
    pub content: String,
    pub finish_reason: Option<String>,
    pub attempts: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SseItem {
    pub delta: Option<String>,
    pub finish_reason: Option<String>,
    pub done: bool,
    pub error: Option<String>,
}

/// One `data:` payload from an SSE stream.
pub fn parse_sse_data(data: &str) -> SseItem {
    let data = data.trim();
    if data.is_empty() {
        return SseItem::default();
    }
    if data == "[DONE]" {
        return SseItem {
            done: true,
            ..Default::default()
        };
    }
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return SseItem::default();
    };
    if let Some(err) = value.get("error") {
        let msg = err
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("provider error")
            .to_string();
        return SseItem {
            error: Some(msg),
            ..Default::default()
        };
    }
    let Some(choice) = value.get("choices").and_then(|c| c.get(0)) else {
        return SseItem::default();
    };
    let mut text = String::new();
    if let Some(s) = choice.pointer("/delta/content").and_then(|x| x.as_str()) {
        text.push_str(s);
    } else if let Some(s) = choice.pointer("/message/content").and_then(|x| x.as_str()) {
        text.push_str(s);
    } else if let Some(s) = choice.get("text").and_then(|x| x.as_str()) {
        text.push_str(s);
    }
    SseItem {
        delta: if text.is_empty() { None } else { Some(text) },
        finish_reason: choice
            .get("finish_reason")
            .and_then(|x| x.as_str())
            .map(|s| s.to_string()),
        done: false,
        error: None,
    }
}

/// Chunk-safe SSE line splitter. Input chunks can end in the middle of a line.
#[derive(Debug, Default)]
pub struct SseParser {
    buffer: String,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn feed(&mut self, chunk: &str) -> Vec<SseItem> {
        self.buffer.push_str(chunk);
        let mut out = Vec::new();
        while let Some(pos) = self.buffer.find('\n') {
            let line: String = self.buffer[..pos].trim_end_matches('\r').to_string();
            self.buffer.drain(..=pos);
            let Some(rest) = line.strip_prefix("data:") else {
                continue;
            };
            let item = parse_sse_data(rest.trim_start());
            if item != SseItem::default() {
                out.push(item);
            }
        }
        out
    }

    /// Flush a final line without a trailing newline.
    pub fn finish(&mut self) -> Vec<SseItem> {
        let mut out = Vec::new();
        let rest = std::mem::take(&mut self.buffer);
        let line = rest.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("data:") {
            let item = parse_sse_data(rest.trim_start());
            if item != SseItem::default() {
                out.push(item);
            }
        }
        out
    }
}

fn endpoint_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    }
}

fn map_reqwest_error(err: &reqwest::Error) -> GatewayError {
    let code = if err.is_timeout() {
        ErrorCode::Timeout
    } else if err.is_connect() {
        ErrorCode::NoInternet
    } else if err.is_body() || err.is_decode() {
        ErrorCode::ProviderError
    } else {
        ErrorCode::NoInternet
    };
    GatewayError::new(code, err.to_string())
}

async fn wait_for_cancel(cancel: &Arc<AtomicBool>) {
    while !cancel.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn retry_sleep(
    cancel: &Arc<AtomicBool>,
    base: Duration,
    attempt: u32,
) -> Result<(), GatewayError> {
    let shift = attempt.saturating_sub(1).min(4);
    let exp_ms = base.as_millis() as u64 * (1u64 << shift);
    let jitter_max = (exp_ms / 2).max(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64)
        .unwrap_or(0);
    let delay = Duration::from_millis(exp_ms + nanos % jitter_max);
    tokio::select! {
        biased;
        _ = wait_for_cancel(cancel) => Err(GatewayError::new(ErrorCode::Cancelled, "cancelled during retry wait")),
        _ = tokio::time::sleep(delay) => Ok(()),
    }
}

fn short(text: &str, max: usize) -> String {
    let redacted = crate::logging::redact(text);
    let clean = redacted.trim();
    if clean.chars().count() <= max {
        clean.to_string()
    } else {
        let mut out: String = clean.chars().take(max).collect();
        out.push_str("...");
        out
    }
}

pub struct Gateway {
    client: reqwest::Client,
}

impl Gateway {
    pub fn new(cfg: &GatewayConfig) -> Result<Self, GatewayError> {
        let client = reqwest::Client::builder()
            .connect_timeout(cfg.connect_timeout)
            .user_agent(format!("GreenRoom/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| GatewayError::new(ErrorCode::ProviderError, e.to_string()))?;
        Ok(Self { client })
    }

    /// Stream a chat completion. Calls `on_delta` for each text piece.
    /// Stops quickly when `cancel` becomes true.
    pub async fn stream_chat<F>(
        &self,
        cfg: &GatewayConfig,
        messages: &[ChatMessage],
        mut on_delta: F,
        cancel: &Arc<AtomicBool>,
    ) -> Result<ChatResult, GatewayError>
    where
        F: FnMut(&str) + Send,
    {
        if let Err(reason) = validate_base_url(cfg.provider, &cfg.base_url) {
            return Err(GatewayError::new(ErrorCode::ProviderError, reason));
        }
        if cfg.model.trim().is_empty() {
            return Err(GatewayError::new(
                ErrorCode::ModelNotFound,
                "model name is empty",
            ));
        }
        let url = endpoint_url(&cfg.base_url);
        let body = json!({
            "model": cfg.model.trim(),
            "messages": messages,
            "stream": true,
        });
        let started = Instant::now();
        let mut attempt = 0u32;

        loop {
            attempt += 1;
            if cancel.load(Ordering::SeqCst) {
                return Err(GatewayError::new(
                    ErrorCode::Cancelled,
                    "cancelled before request",
                ));
            }
            if started.elapsed() >= cfg.total_timeout {
                return Err(GatewayError::new(ErrorCode::Timeout, "total timeout"));
            }

            let mut request = self
                .client
                .post(&url)
                .header("Accept", "text/event-stream")
                .json(&body);
            if let Some(key) = cfg
                .api_key
                .as_deref()
                .map(str::trim)
                .filter(|k| !k.is_empty())
            {
                request = request.bearer_auth(key);
            }

            let send_result = tokio::select! {
                biased;
                _ = wait_for_cancel(cancel) => {
                    return Err(GatewayError::new(ErrorCode::Cancelled, "cancelled while connecting"));
                }
                res = tokio::time::timeout(cfg.connect_timeout, request.send()) => res,
            };
            let response = match send_result {
                Ok(Ok(response)) => response,
                Ok(Err(err)) => return Err(map_reqwest_error(&err)),
                Err(_) => {
                    return Err(GatewayError::new(
                        ErrorCode::Timeout,
                        "no response headers in time",
                    ));
                }
            };

            let status = response.status();
            if !status.is_success() {
                let http_code = status.as_u16();
                let code = match http_code {
                    401 | 403 => ErrorCode::BadKey,
                    404 => ErrorCode::ModelNotFound,
                    429 => ErrorCode::RateLimited,
                    500..=599 => ErrorCode::ProviderError,
                    _ => ErrorCode::ProviderError,
                };
                let should_retry =
                    matches!(code, ErrorCode::RateLimited | ErrorCode::ProviderError)
                        && attempt <= cfg.max_retries
                        && started.elapsed() < cfg.total_timeout;
                if should_retry {
                    let _ = response.bytes().await;
                    retry_sleep(cancel, cfg.retry_base_delay, attempt).await?;
                    continue;
                }
                let body_text = response
                    .text()
                    .await
                    .map(|t| short(&t, 200))
                    .unwrap_or_default();
                return Err(GatewayError::new(
                    code,
                    format!("HTTP {http_code}: {body_text}"),
                ));
            }

            let mut stream = response.bytes_stream();
            let mut parser = SseParser::new();
            let mut content = String::new();
            let mut finish_reason: Option<String> = None;
            let mut done = false;

            while !done {
                if cancel.load(Ordering::SeqCst) {
                    return Err(GatewayError::new(
                        ErrorCode::Cancelled,
                        "cancelled during stream",
                    ));
                }
                let remaining = cfg.total_timeout.saturating_sub(started.elapsed());
                if remaining.is_zero() {
                    return Err(GatewayError::new(ErrorCode::Timeout, "total timeout"));
                }
                let wait = cfg.idle_timeout.min(remaining);
                let next = tokio::select! {
                    biased;
                    _ = wait_for_cancel(cancel) => {
                        return Err(GatewayError::new(ErrorCode::Cancelled, "cancelled during stream"));
                    }
                    res = tokio::time::timeout(wait, stream.next()) => res,
                };
                let mut stream_ended = false;
                let items: Vec<SseItem> = match next {
                    Err(_) => {
                        return Err(GatewayError::new(ErrorCode::Timeout, "read idle timeout"));
                    }
                    Ok(None) => {
                        stream_ended = true;
                        parser.finish()
                    }
                    Ok(Some(Err(err))) => return Err(map_reqwest_error(&err)),
                    Ok(Some(Ok(bytes))) => {
                        let text = String::from_utf8_lossy(&bytes);
                        parser.feed(&text)
                    }
                };
                for item in items {
                    if item.done {
                        done = true;
                        break;
                    }
                    if let Some(err) = item.error {
                        return Err(GatewayError::new(
                            ErrorCode::ProviderError,
                            short(&err, 200),
                        ));
                    }
                    if let Some(text) = item.delta {
                        if !text.is_empty() {
                            content.push_str(&text);
                            on_delta(&text);
                        }
                    }
                    if item.finish_reason.is_some() {
                        finish_reason = item.finish_reason;
                    }
                }
                if stream_ended {
                    break;
                }
            }

            return Ok(ChatResult {
                content,
                finish_reason,
                attempts: attempt,
            });
        }
    }

    /// Run one complete (non-streamed) request and return the full text.
    /// Used for scoring, follow-up questions, reports, and STAR drafts.
    pub async fn complete(
        &self,
        cfg: &GatewayConfig,
        messages: &[ChatMessage],
        cancel: &Arc<AtomicBool>,
    ) -> Result<ChatResult, GatewayError> {
        self.stream_chat(cfg, messages, |_| {}, cancel).await
    }

    /// Send a tiny test prompt and return a short status text.
    pub async fn test_connection(
        cfg: &GatewayConfig,
        cancel: &Arc<AtomicBool>,
    ) -> Result<String, GatewayError> {
        let gateway = Self::new(cfg)?;
        let messages = vec![ChatMessage::user("Reply with the single word: OK")];
        let result = gateway.stream_chat(cfg, &messages, |_| {}, cancel).await?;
        let text = result.content.trim();
        Ok(if text.is_empty() {
            "Connected.".to_string()
        } else {
            format!("Connected. Reply: {}", short(text, 60))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

    const SSE_OK: &str = concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"Hello\"},\"finish_reason\":null}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\" world\"},\"finish_reason\":null}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
        "data: [DONE]\n\n"
    );

    fn sse_template() -> ResponseTemplate {
        ResponseTemplate::new(200)
            .insert_header("content-type", "text/event-stream")
            .set_body_string(SSE_OK)
    }

    fn test_config(server: &MockServer) -> GatewayConfig {
        GatewayConfig::new(
            ProviderKind::OpenAiCompatible,
            format!("{}/v1", server.uri()),
            "test-model",
            Some("test-key".into()),
        )
        .with_retry(2, Duration::from_millis(5))
        .with_timeouts(
            Duration::from_secs(1),
            Duration::from_secs(1),
            Duration::from_secs(5),
        )
    }

    struct SequenceResponder {
        calls: Arc<AtomicUsize>,
        fail_status: u16,
        fail_times: usize,
    }

    impl Respond for SequenceResponder {
        fn respond(&self, _request: &Request) -> ResponseTemplate {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            if n < self.fail_times {
                ResponseTemplate::new(self.fail_status)
            } else {
                sse_template()
            }
        }
    }

    async fn mount_sequence_async(
        server: &MockServer,
        fail_status: u16,
        fail_times: usize,
    ) -> Arc<AtomicUsize> {
        let calls = Arc::new(AtomicUsize::new(0));
        let responder = SequenceResponder {
            calls: calls.clone(),
            fail_status,
            fail_times,
        };
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(responder)
            .mount(server)
            .await;
        calls
    }

    #[test]
    fn sse_parser_splits_chunks_and_handles_done() {
        let mut parser = SseParser::new();
        let mut items = Vec::new();
        items.extend(parser.feed("data: {\"choices\":[{\"delta\":{\"content\":\"Hel"));
        items.extend(
            parser.feed("lo\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\" there\"}}]}\n"),
        );
        items.extend(parser.feed("data: [DONE]\n"));
        let text: String = items
            .iter()
            .filter_map(|i| i.delta.clone())
            .collect::<Vec<_>>()
            .join("");
        assert_eq!(text, "Hello there");
        assert!(items.iter().any(|i| i.done));
    }

    #[test]
    fn sse_parser_handles_error_and_crlf() {
        let mut parser = SseParser::new();
        let items =
            parser.feed("data: {\"error\":{\"message\":\"quota\"}}\r\n\r\ndata: garbage\r\n\r\n");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].error.as_deref(), Some("quota"));
    }

    #[test]
    fn base_url_rules() {
        assert!(
            validate_base_url(ProviderKind::OpenRouter, "https://openrouter.ai/api/v1").is_ok()
        );
        assert!(
            validate_base_url(ProviderKind::OpenRouter, "http://openrouter.ai/api/v1").is_err()
        );
        assert!(
            validate_base_url(ProviderKind::OpenAiCompatible, "http://127.0.0.1:8787/v1").is_ok()
        );
        assert!(
            validate_base_url(ProviderKind::OpenAiCompatible, "http://localhost:8080/v1").is_ok()
        );
        assert!(validate_base_url(ProviderKind::Local, "http://127.0.0.1:8787/v1").is_ok());
        assert!(validate_base_url(ProviderKind::Local, "http://example.com/v1").is_err());
        assert!(validate_base_url(ProviderKind::OpenAiCompatible, "ftp://x").is_err());
        assert!(validate_base_url(ProviderKind::OpenAiCompatible, "").is_err());
    }

    #[test]
    fn error_codes_have_all_fields() {
        for code in ErrorCode::all() {
            assert!(!code.as_str().is_empty());
            assert!(!code.message().is_empty());
            assert!(!code.action().is_empty());
        }
        assert!(ErrorCode::RateLimited.retryable());
        assert!(!ErrorCode::BadKey.retryable());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn streams_answer_text() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(sse_template())
            .mount(&server)
            .await;

        let cfg = test_config(&server);
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let mut deltas = Vec::new();
        let result = gateway
            .stream_chat(
                &cfg,
                &[ChatMessage::user("hi")],
                |text| deltas.push(text.to_string()),
                &cancel,
            )
            .await
            .unwrap();
        assert_eq!(result.content, "Hello world");
        assert_eq!(deltas, vec!["Hello".to_string(), " world".to_string()]);
        assert_eq!(result.finish_reason.as_deref(), Some("stop"));
        assert_eq!(result.attempts, 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn retries_429_then_succeeds() {
        let server = MockServer::start().await;
        let calls = mount_sequence_async(&server, 429, 2).await;
        let cfg = test_config(&server);
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let result = gateway
            .stream_chat(&cfg, &[ChatMessage::user("hi")], |_| {}, &cancel)
            .await
            .unwrap();
        assert_eq!(result.content, "Hello world");
        assert_eq!(result.attempts, 3);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn retries_5xx_then_reports_provider_error() {
        let server = MockServer::start().await;
        let calls = mount_sequence_async(&server, 500, 99).await;
        let cfg = test_config(&server);
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let err = gateway
            .stream_chat(&cfg, &[ChatMessage::user("hi")], |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::ProviderError);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn bad_key_is_not_retried() {
        let server = MockServer::start().await;
        let calls = mount_sequence_async(&server, 401, 99).await;
        let cfg = test_config(&server);
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let err = gateway
            .stream_chat(&cfg, &[ChatMessage::user("hi")], |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::BadKey);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn missing_model_is_not_retried() {
        let server = MockServer::start().await;
        let calls = mount_sequence_async(&server, 404, 99).await;
        let cfg = test_config(&server);
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let err = gateway
            .stream_chat(&cfg, &[ChatMessage::user("hi")], |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::ModelNotFound);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn slow_provider_times_out() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(sse_template().set_delay(Duration::from_millis(900)))
            .mount(&server)
            .await;
        let mut cfg = test_config(&server);
        cfg.connect_timeout = Duration::from_millis(120);
        cfg.idle_timeout = Duration::from_millis(120);
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        let err = gateway
            .stream_chat(&cfg, &[ChatMessage::user("hi")], |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::Timeout);
        assert!(started.elapsed() < Duration::from_millis(700));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn cancel_stops_within_200ms() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(sse_template().set_delay(Duration::from_millis(900)))
            .mount(&server)
            .await;
        let cfg = test_config(&server);
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_task = cancel.clone();
        let task = tokio::spawn(async move {
            let messages = vec![ChatMessage::user("hi")];
            gateway
                .stream_chat(&cfg, &messages, |_| {}, &cancel_task)
                .await
        });
        tokio::time::sleep(Duration::from_millis(60)).await;
        let cancel_started = Instant::now();
        cancel.store(true, Ordering::SeqCst);
        let result = tokio::time::timeout(Duration::from_millis(500), task).await;
        let elapsed = cancel_started.elapsed();
        let join = result.expect("task did not stop in time").unwrap();
        assert!(matches!(join, Err(e) if e.code == ErrorCode::Cancelled));
        assert!(
            elapsed < Duration::from_millis(200),
            "cancel took {:?}",
            elapsed
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn connection_refused_maps_to_no_internet() {
        // Bind a listener and drop it so the port is closed.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let cfg = GatewayConfig::new(
            ProviderKind::Local,
            format!("http://{addr}/v1"),
            "test-model",
            None,
        )
        .with_retry(0, Duration::from_millis(1));
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let err = gateway
            .stream_chat(&cfg, &[ChatMessage::user("hi")], |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::NoInternet);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn error_detail_redacts_api_key() {
        let server = MockServer::start().await;
        let key = "sk-or-v1-supersecret-abcdef123456";
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(401).set_body_string(format!(
                "{{\"error\":{{\"message\":\"Incorrect API key provided: {key}\"}}}}"
            )))
            .mount(&server)
            .await;
        let cfg = GatewayConfig::new(
            ProviderKind::OpenRouter,
            format!("{}/v1", server.uri()),
            "test-model",
            Some(key.to_string()),
        )
        .with_retry(0, Duration::from_millis(1));
        let gateway = Gateway::new(&cfg).unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let err = gateway
            .stream_chat(&cfg, &[ChatMessage::user("hi")], |_| {}, &cancel)
            .await
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::BadKey);
        assert!(!err.detail.contains(key));
        assert!(!err.user_message().contains(key));
        assert!(!format!("{err:?}").contains(key));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn test_connection_works() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(sse_template())
            .mount(&server)
            .await;
        let cfg = test_config(&server);
        let cancel = Arc::new(AtomicBool::new(false));
        let msg = Gateway::test_connection(&cfg, &cancel).await.unwrap();
        assert!(msg.starts_with("Connected."));
    }
}
