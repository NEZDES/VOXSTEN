use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use reqwest::blocking::{Client, multipart};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::domain::{SegmentState, SourceTrack, TranscriptSegment};

const KEYRING_SERVICE: &str = "com.voxtrace.desktop.external_stt";
const KEYRING_ACCOUNT: &str = "api_key";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExternalSttConfig {
    pub enabled: bool,
    pub base_url: String,
    pub model: String,
    pub language: Option<String>,
    pub prompt: Option<String>,
    pub timeout_secs: u64,
    pub allow_insecure_remote_http: bool,
    pub remote_consent_given: bool,
    pub has_api_key: bool,
}

impl Default for ExternalSttConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            base_url: "http://127.0.0.1:8787/v1".to_string(),
            model: "gigaam-v3-e2e-rnnt".to_string(),
            language: Some("ru".to_string()),
            prompt: None,
            timeout_secs: 180,
            allow_insecure_remote_http: false,
            remote_consent_given: false,
            has_api_key: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExternalSttResult {
    pub text: String,
    pub segments: Vec<TranscriptSegment>,
    pub duration_seconds: f64,
    pub latency_ms: u64,
    pub model_reported: String,
    pub provider_label: String,
    pub timestamps_estimated: bool,
}

pub fn set_api_key(key: &str) -> Result<()> {
    if key.trim().is_empty() {
        let _ = crate::secret_store::delete(KEYRING_SERVICE, KEYRING_ACCOUNT);
    } else {
        crate::secret_store::set(KEYRING_SERVICE, KEYRING_ACCOUNT, key.trim())
            .map_err(|e| anyhow::anyhow!("не удалось сохранить API-ключ в keyring: {e}"))?;
    }
    Ok(())
}

pub fn get_api_key() -> Option<String> {
    crate::secret_store::get(KEYRING_SERVICE, KEYRING_ACCOUNT)
        .ok()
        .flatten()
        .filter(|v| !v.trim().is_empty())
}

pub fn has_api_key() -> bool {
    get_api_key().is_some()
}

pub fn is_loopback_url(raw_url: &str) -> Result<bool> {
    let parsed = Url::parse(raw_url.trim()).context("некорректный URL внешнего STT")?;
    let Some(host) = parsed.host_str() else {
        bail!("в URL внешнего STT отсутствует хост");
    };
    let lower = host.trim_matches(['[', ']']).to_ascii_lowercase();
    Ok(lower == "localhost" || lower == "127.0.0.1" || lower == "::1")
}

pub fn validate_endpoint(config: &ExternalSttConfig, privacy_private_mode: bool) -> Result<Url> {
    let trimmed = config.base_url.trim();
    if trimmed.is_empty() {
        bail!("не указан URL внешнего OpenAI-совместимого STT-сервера");
    }
    let parsed = Url::parse(trimmed).context("некорректный URL внешнего STT")?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        bail!("поддерживаются только http/https URL внешнего STT");
    }
    let loopback = is_loopback_url(trimmed)?;
    if privacy_private_mode && !loopback {
        bail!("Профиль «Приватный»: отправка аудио и текста на внешние серверы запрещена");
    }
    if !loopback && scheme != "https" && !config.allow_insecure_remote_http {
        bail!("Для удалённого внешнего STT требуется HTTPS (или явное разрешение HTTP в настройках)");
    }
    if !loopback && !config.remote_consent_given {
        bail!("Перед отправкой аудио на внешний сервер подтвердите согласие в настройках внешнего STT");
    }
    Ok(parsed)
}

fn endpoint_url(base: &Url, suffix: &str) -> String {
    let base_str = base.as_str().trim_end_matches('/');
    if base_str.ends_with(suffix) {
        base_str.to_string()
    } else if base_str.ends_with("/v1") {
        format!("{base_str}/{suffix}")
    } else {
        format!("{base_str}/v1/{suffix}")
    }
}

pub fn list_models(
    config: &ExternalSttConfig,
    privacy_private_mode: bool,
) -> Result<Vec<String>> {
    let base = validate_endpoint(config, privacy_private_mode)?;
    let url = endpoint_url(&base, "models");
    let client = Client::builder()
        .timeout(Duration::from_secs(15))
        .build()?;
    let mut req = client.get(&url);
    if let Some(key) = get_api_key() {
        req = req.bearer_auth(key);
    }
    let resp = req
        .send()
        .with_context(|| format!("не удалось подключиться к {url}"))?
        .error_for_status()
        .with_context(|| format!("ошибка ответа от {url}"))?;
    let json: serde_json::Value = resp.json()?;
    let mut models = Vec::new();
    if let Some(arr) = json.get("data").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                models.push(id.to_string());
            }
        }
    } else if let Some(arr) = json.get("models").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.as_str() {
                models.push(id.to_string());
            } else if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                models.push(id.to_string());
            }
        }
    }
    Ok(models)
}

#[derive(Deserialize)]
struct OpenAiVerboseSegment {
    start: Option<f64>,
    end: Option<f64>,
    text: String,
}

#[derive(Deserialize)]
struct OpenAiVerboseResponse {
    text: Option<String>,
    duration: Option<f64>,
    segments: Option<Vec<OpenAiVerboseSegment>>,
}

pub fn transcribe_file(
    transcription_id: &str,
    audio_path: &Path,
    audio_duration_hint: f64,
    config: &ExternalSttConfig,
    privacy_private_mode: bool,
    cancelled: &AtomicBool,
) -> Result<ExternalSttResult> {
    if cancelled.load(Ordering::Relaxed) {
        bail!("транскрибация отменена");
    }
    let base = validate_endpoint(config, privacy_private_mode)?;
    let url = endpoint_url(&base, "audio/transcriptions");
    let client = Client::builder()
        .timeout(Duration::from_secs(config.timeout_secs.max(10)))
        .build()?;
    let api_key = get_api_key();

    let started = Instant::now();
    let mut last_error: Option<anyhow::Error> = None;
    for attempt in 0..2 {
        if cancelled.load(Ordering::Relaxed) {
            bail!("транскрибация отменена");
        }
        let mut form = multipart::Form::new()
            .file("file", audio_path)
            .with_context(|| format!("не удалось открыть файл {}", audio_path.display()))?
            .text("model", config.model.trim().to_string())
            .text("response_format", "verbose_json".to_string());
        if let Some(lang) = config.language.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            form = form.text("language", lang.to_string());
        }
        if let Some(prompt) = config.prompt.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            form = form.text("prompt", prompt.to_string());
        }

        let mut req = client.post(&url).multipart(form);
        if let Some(key) = api_key.as_deref() {
            req = req.bearer_auth(key);
        }

        match req.send() {
            Ok(resp) => {
                let status = resp.status();
                if status.is_server_error() && attempt == 0 {
                    last_error = Some(anyhow::anyhow!("HTTP {status} от внешнего STT"));
                    continue;
                }
                if !status.is_success() {
                    let body = resp.text().unwrap_or_default();
                    bail!("внешний STT вернул HTTP {status}: {}", body.chars().take(320).collect::<String>());
                }
                let raw = resp.text()?;
                if cancelled.load(Ordering::Relaxed) {
                    bail!("транскрибация отменена");
                }
                let latency_ms = started.elapsed().as_millis() as u64;
                return parse_openai_response(
                    transcription_id,
                    &raw,
                    audio_duration_hint,
                    latency_ms,
                    &config.model,
                    &url,
                );
            }
            Err(err) => {
                last_error = Some(anyhow::anyhow!("ошибка сети внешнего STT: {err}"));
                if attempt == 0 && !cancelled.load(Ordering::Relaxed) {
                    continue;
                }
            }
        }
    }

    Err(last_error.unwrap_or_else(|| anyhow::anyhow!("внешний STT недоступен")))
}

fn parse_openai_response(
    transcription_id: &str,
    raw: &str,
    duration_hint: f64,
    latency_ms: u64,
    model: &str,
    url: &str,
) -> Result<ExternalSttResult> {
    let parsed: OpenAiVerboseResponse = serde_json::from_str(raw)
        .with_context(|| format!("не удалось разобрать JSON ответа внешнего STT ({url})"))?;
    let full_text = parsed.text.unwrap_or_default().trim().to_string();
    let total_duration = parsed
        .duration
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or_else(|| duration_hint.max(0.1));

    let mut segments = Vec::new();
    let mut timestamps_estimated = true;

    if let Some(raw_segments) = parsed.segments {
        for raw_seg in raw_segments {
            let trimmed = raw_seg.text.trim();
            if trimmed.is_empty() {
                continue;
            }
            let start = raw_seg.start.unwrap_or(0.0).max(0.0);
            let end = raw_seg.end.unwrap_or(total_duration).max(start);
            segments.push(
                TranscriptSegment::new(
                    transcription_id,
                    segments.len(),
                    start,
                    end,
                    trimmed.to_string(),
                    SourceTrack::File,
                    SegmentState::Final,
                )
                .map_err(anyhow::Error::msg)?,
            );
        }
        if !segments.is_empty() {
            timestamps_estimated = false;
        }
    }

    if segments.is_empty() && !full_text.is_empty() {
        segments.push(
            TranscriptSegment::new(
                transcription_id,
                0,
                0.0,
                total_duration,
                full_text.clone(),
                SourceTrack::File,
                SegmentState::Final,
            )
            .map_err(anyhow::Error::msg)?,
        );
    }

    let joined = if full_text.is_empty() {
        segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        full_text
    };

    Ok(ExternalSttResult {
        text: joined,
        segments,
        duration_seconds: total_duration,
        latency_ms,
        model_reported: model.to_string(),
        provider_label: format!("External STT ({url})"),
        timestamps_estimated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_mode_blocks_remote_but_allows_loopback() {
        let remote = ExternalSttConfig {
            base_url: "https://api.example.com/v1".into(),
            remote_consent_given: true,
            ..Default::default()
        };
        assert!(validate_endpoint(&remote, true).is_err());

        let local = ExternalSttConfig {
            base_url: "http://127.0.0.1:8787/v1".into(),
            ..Default::default()
        };
        assert!(validate_endpoint(&local, true).is_ok());
    }

    #[test]
    fn remote_requires_https_and_consent() {
        let http_remote = ExternalSttConfig {
            base_url: "http://example.com/v1".into(),
            remote_consent_given: true,
            allow_insecure_remote_http: false,
            ..Default::default()
        };
        assert!(validate_endpoint(&http_remote, false).is_err());

        let no_consent = ExternalSttConfig {
            base_url: "https://example.com/v1".into(),
            remote_consent_given: false,
            ..Default::default()
        };
        assert!(validate_endpoint(&no_consent, false).is_err());
    }

    #[test]
    fn parses_verbose_and_plain_json_responses() {
        let verbose = r#"{"text":"Привет мир","duration":2.5,"segments":[{"start":0.0,"end":2.5,"text":"Привет мир"}]}"#;
        let out = parse_openai_response("tx1", verbose, 2.5, 420, "whisper-1", "http://127.0.0.1:8787/v1").unwrap();
        assert!(!out.timestamps_estimated);
        assert_eq!(out.segments.len(), 1);
        assert_eq!(out.text, "Привет мир");

        let plain = r#"{"text":"Только текст"}"#;
        let out2 = parse_openai_response("tx2", plain, 4.0, 210, "whisper-1", "http://127.0.0.1:8787/v1").unwrap();
        assert!(out2.timestamps_estimated);
        assert_eq!(out2.segments.len(), 1);
        assert_eq!(out2.segments[0].end_seconds, 4.0);
    }
}
