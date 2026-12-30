//! Fork: speech to text for live subtitles.
//!
//! Programs the app downloaded, Ollama and most servers take the same OpenAI-style request
//! (`/audio/transcriptions`). Services with a format of their own are in `providers`.
use std::time::Duration;

use reqwest::multipart::{Form, Part};
use reqwest::Url;
use serde::Deserialize;
use vrcx_0_http_client::{Policy, RequestBuilderExt};

mod providers;

pub use providers::TranscriptionApi;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
const LIST_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_ERROR_CHARS: usize = 300;

#[derive(Debug, thiserror::Error)]
pub enum TranscriptionError {
    #[error("enter an address that starts with http:// or https://")]
    InvalidAddress,
    #[error("enter the address of your speech service")]
    MissingAddress,
    #[error("{0} needs a spoken language; pick one in the subtitle settings")]
    LanguageNeeded(&'static str),
    #[error("an address outside your network must start with https://")]
    InsecureAddress,
    #[error("the speech service could not be reached: {0}")]
    Unreachable(String),
    #[error("the speech service refused the API key")]
    Unauthorized,
    #[error("the speech service answered {status}: {message}")]
    Rejected { status: u16, message: String },
    #[error("the speech service sent an answer that could not be read: {0}")]
    BadResponse(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TranscriptionTarget {
    pub api: TranscriptionApi,
    /// Base address, such as `https://api.openai.com/v1`, or empty for the
    /// service's usual one.
    pub address: String,
    pub api_key: String,
    pub model: String,
    /// Language code, or empty to detect it.
    pub language: String,
    /// whisper.cpp takes a missing language as English and needs `auto`.
    pub name_automatic_language: bool,
    /// Asks services that can for a new part whenever the speaker changes.
    pub split_speakers: bool,
}

/// Words that belong together.
#[derive(Clone, Debug, PartialEq)]
pub struct SpokenPart {
    pub text: String,
    /// Start and end in seconds, when it is only a piece of the sound.
    pub range: Option<(f32, f32)>,
}

pub struct TranscriptionClient {
    http: reqwest::Client,
    url: Url,
    target: TranscriptionTarget,
}

fn base_url(address: &str) -> Result<Url, TranscriptionError> {
    let url = Url::parse(address.trim().trim_end_matches('/'))
        .map_err(|_| TranscriptionError::InvalidAddress)?;
    if url.host().is_none() {
        return Err(TranscriptionError::InvalidAddress);
    }
    match url.scheme() {
        "https" => Ok(url),
        "http" if vrcx_0_http_client::is_local(&url) => Ok(url),
        "http" => Err(TranscriptionError::InsecureAddress),
        _ => Err(TranscriptionError::InvalidAddress),
    }
}

fn http_client(url: &Url, timeout: Duration) -> Result<reqwest::Client, TranscriptionError> {
    let mut builder = vrcx_0_http_client::builder()
        .timeout(timeout)
        .user_agent(vrcx_0_core::user_agent::app_user_agent());
    if vrcx_0_http_client::is_local(url) {
        builder = builder.no_proxy();
    }
    builder.build().map_err(unreachable)
}

fn unreachable(error: impl std::fmt::Display) -> TranscriptionError {
    TranscriptionError::Unreachable(error.to_string())
}

impl TranscriptionClient {
    pub fn new(target: TranscriptionTarget) -> Result<Self, TranscriptionError> {
        let address = match target.address.trim() {
            "" => target
                .api
                .default_address()
                .ok_or(TranscriptionError::MissingAddress)?,
            address => address,
        };
        let base = base_url(address)?;
        let url = Url::parse(&format!(
            "{}{}",
            base.as_str().trim_end_matches('/'),
            target.api.path()
        ))
        .map_err(|_| TranscriptionError::InvalidAddress)?;
        target.check_language()?;
        Ok(Self {
            http: http_client(&url, REQUEST_TIMEOUT)?,
            url,
            target,
        })
    }

    /// Text spoken in `samples`, in order. Empty when there were no words.
    pub async fn transcribe(
        &self,
        samples: &[f32],
        sample_rate: u32,
    ) -> Result<Vec<SpokenPart>, TranscriptionError> {
        let request = self
            .target
            .request(
                &self.http,
                self.url.clone(),
                encode_wav(samples, sample_rate),
            )
            .map_err(|error| TranscriptionError::BadResponse(error.to_string()))?;
        // Following a redirect would hand the recording to another server.
        let response = request
            .send_with_policy(Policy::sensitive(false).without_redirects())
            .await
            .map_err(unreachable)?;
        let status = response.status().as_u16();
        let body = response.text().await.map_err(unreachable)?;
        parse_answer(self.target.api, status, &body)
    }
}

impl TranscriptionTarget {
    fn open_ai_form(&self, audio: Part) -> Form {
        let mut form = Form::new()
            .part("file", audio)
            .text("response_format", "json")
            .text("temperature", "0");
        if !self.model.is_empty() {
            form = form.text("model", self.model.clone());
        }
        if !self.language.is_empty() {
            form = form.text("language", self.language.clone());
        } else if self.name_automatic_language {
            form = form.text("language", "auto");
        }
        form
    }
}

fn parse_answer(
    api: TranscriptionApi,
    status: u16,
    body: &str,
) -> Result<Vec<SpokenPart>, TranscriptionError> {
    match status {
        200..=299 => {}
        401 | 403 => return Err(TranscriptionError::Unauthorized),
        _ => {
            return Err(TranscriptionError::Rejected {
                status,
                message: error_message(body),
            })
        }
    }
    let parts = api
        .parse(body)
        .map_err(|error| TranscriptionError::BadResponse(error.to_string()))?;
    Ok(parts
        .into_iter()
        .filter_map(|part| {
            spoken_text(&part.text).map(|text| SpokenPart {
                text,
                range: part.range,
            })
        })
        .collect())
}

fn error_message(body: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let error = ["error", "detail", "err_msg"]
        .iter()
        .find_map(|key| value.get(key))
        .unwrap_or(&value);
    error
        .get("message")
        .unwrap_or(error)
        .as_str()
        .unwrap_or(body)
        .trim()
        .chars()
        .take(MAX_ERROR_CHARS)
        .collect()
}

/// Joins the lines and drops answers that only describe a sound, such as
/// `[BLANK_AUDIO]`, `(music)` or a lone music note.
fn spoken_text(text: &str) -> Option<String> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let described = [('[', ']'), ('(', ')'), ('*', '*'), ('<', '>')]
        .iter()
        .any(|(open, close)| {
            text.strip_prefix(*open)
                .and_then(|rest| rest.strip_suffix(*close))
                .is_some_and(|inner| !inner.contains([*open, *close]))
        });
    (!described && text.chars().any(char::is_alphanumeric)).then_some(text)
}

/// 16-bit mono WAV.
fn encode_wav(samples: &[f32], sample_rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + samples.len() * 2);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        wav.extend_from_slice(&value.to_le_bytes());
    }
    wav
}

/// Whether a server started by the app has loaded its model.
pub async fn local_server_ready(port: u16) -> bool {
    let Ok(url) = Url::parse(&format!("http://127.0.0.1:{port}/health")) else {
        return false;
    };
    let Ok(client) = http_client(&url, LIST_TIMEOUT) else {
        return false;
    };
    // llama.cpp answers 503 while it loads. whisper.cpp only starts to listen
    // once it is loaded, so any other answer means it is ready.
    client
        .get(url)
        .send_with_policy(Policy::sensitive(false).without_redirects())
        .await
        .is_ok_and(|response| response.status().as_u16() != 503)
}

#[derive(Deserialize)]
struct OllamaTags {
    #[serde(default)]
    models: Vec<OllamaModel>,
}

#[derive(Deserialize)]
struct OllamaModel {
    name: String,
}

/// Names of the models an Ollama server has installed.
pub async fn ollama_models(address: &str) -> Result<Vec<String>, TranscriptionError> {
    let base = base_url(address)?;
    let root = base.as_str().trim_end_matches('/');
    let root = root.strip_suffix("/v1").unwrap_or(root);
    let url =
        Url::parse(&format!("{root}/api/tags")).map_err(|_| TranscriptionError::InvalidAddress)?;
    let response = http_client(&url, LIST_TIMEOUT)?
        .get(url)
        .send_with_policy(Policy::sensitive(false).without_redirects())
        .await
        .map_err(unreachable)?;
    let status = response.status().as_u16();
    let body = response.text().await.map_err(unreachable)?;
    if status != 200 {
        return Err(TranscriptionError::Rejected {
            status,
            message: error_message(&body),
        });
    }
    let tags: OllamaTags = serde_json::from_str(&body)
        .map_err(|error| TranscriptionError::BadResponse(error.to_string()))?;
    let mut names: Vec<String> = tags.models.into_iter().map(|model| model.name).collect();
    names.sort();
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_has_a_mono_16_bit_header_and_clamped_samples() {
        let wav = encode_wav(&[0.0, 2.0, -2.0], 16_000);
        assert_eq!(wav.len(), 44 + 6);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 42);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 16_000);
        assert_eq!(i16::from_le_bytes(wav[46..48].try_into().unwrap()), 32_767);
        assert_eq!(i16::from_le_bytes(wav[48..50].try_into().unwrap()), -32_767);
    }

    #[test]
    fn plain_http_is_only_accepted_inside_the_network() {
        assert!(base_url("http://localhost:11434/v1").is_ok());
        assert!(base_url("http://192.168.1.5:8080").is_ok());
        assert!(base_url("https://api.openai.com/v1/").is_ok());
        assert!(matches!(
            base_url("http://example.com/v1"),
            Err(TranscriptionError::InsecureAddress)
        ));
        for address in ["", "example.com", "ftp://example.com"] {
            assert!(matches!(
                base_url(address),
                Err(TranscriptionError::InvalidAddress)
            ));
        }
    }

    #[test]
    fn requests_go_below_the_base_address() {
        let client = TranscriptionClient::new(TranscriptionTarget {
            address: "http://localhost:11434/v1/".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            client.url.as_str(),
            "http://localhost:11434/v1/audio/transcriptions"
        );
    }

    #[test]
    fn answers_without_words_are_dropped() {
        for text in [
            "",
            "  ",
            "[BLANK_AUDIO]",
            "(upbeat music)",
            "*sighs*",
            "...",
        ] {
            assert_eq!(spoken_text(text), None, "{text}");
        }
        assert_eq!(
            spoken_text(" Hello\n there. ").as_deref(),
            Some("Hello there.")
        );
        assert_eq!(
            spoken_text("(laughs) no way (laughs)").as_deref(),
            Some("(laughs) no way (laughs)")
        );
    }

    #[test]
    fn errors_show_the_service_message() {
        let body = r#"{"error":{"message":"model not found"}}"#;
        let parse_answer =
            |status, body: &str| super::parse_answer(TranscriptionApi::OpenAi, status, body);
        match parse_answer(404, body) {
            Err(TranscriptionError::Rejected { status, message }) => {
                assert_eq!((status, message.as_str()), (404, "model not found"));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            parse_answer(401, ""),
            Err(TranscriptionError::Unauthorized)
        ));
        assert!(matches!(
            parse_answer(200, "<html>"),
            Err(TranscriptionError::BadResponse(_))
        ));
        assert_eq!(
            parse_answer(200, r#"{"text":"hi"}"#).unwrap(),
            [SpokenPart {
                text: "hi".into(),
                range: None
            }]
        );
    }
}
