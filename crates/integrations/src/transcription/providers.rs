//! Request and answer formats of the speech services.
use base64::Engine;
use reqwest::multipart::{Form, Part};
use reqwest::{RequestBuilder, Url};
use serde::Deserialize;
use serde_json::json;

use super::{SpokenPart, TranscriptionError, TranscriptionTarget};

const AZURE_API_VERSION: &str = "2025-10-15";
/// Most different speakers expected within one phrase.
const MAX_PHRASE_SPEAKERS: u32 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TranscriptionApi {
    #[default]
    OpenAi,
    Deepgram,
    ElevenLabs,
    AssemblyAi,
    Azure,
    Google,
}

impl TranscriptionApi {
    /// `None` when every user has an address of their own.
    pub fn default_address(self) -> Option<&'static str> {
        match self {
            Self::OpenAi | Self::Azure => None,
            Self::Deepgram => Some("https://api.deepgram.com/v1"),
            Self::ElevenLabs => Some("https://api.elevenlabs.io/v1"),
            Self::AssemblyAi => Some("https://sync.assemblyai.com/v1"),
            Self::Google => Some("https://speech.googleapis.com/v1"),
        }
    }

    /// Empty when the service picks a model itself.
    pub fn default_model(self) -> &'static str {
        match self {
            Self::OpenAi | Self::Azure | Self::Google => "",
            Self::Deepgram => "nova-3",
            Self::ElevenLabs => "scribe_v2",
            Self::AssemblyAi => "universal-3-6-pro",
        }
    }

    pub(super) fn path(self) -> &'static str {
        match self {
            Self::OpenAi => "/audio/transcriptions",
            Self::Deepgram => "/listen",
            Self::ElevenLabs => "/speech-to-text",
            Self::AssemblyAi => "/transcribe",
            Self::Azure => "/speechtotext/transcriptions:transcribe",
            Self::Google => "/speech:recognize",
        }
    }

    pub(super) fn parse(self, body: &str) -> serde_json::Result<Vec<SpokenPart>> {
        match self {
            Self::OpenAi | Self::AssemblyAi => {
                let answer: TextAnswer = serde_json::from_str(body)?;
                Ok(vec![whole(answer.text)])
            }
            Self::Deepgram => parse_deepgram(body),
            Self::ElevenLabs => parse_eleven_labs(body),
            Self::Azure => parse_azure(body),
            Self::Google => parse_google(body),
        }
    }
}

/// Azure and Google want a region, not only a language.
fn locale(language: &str) -> String {
    let region = match language {
        "ar" => "EG",
        "cs" => "CZ",
        "da" => "DK",
        "el" => "GR",
        "en" => "US",
        "fa" => "IR",
        "he" => "IL",
        "hi" => "IN",
        "ja" => "JP",
        "ko" => "KR",
        "ms" => "MY",
        "no" => return "nb-NO".into(),
        "pt" => "BR",
        "sv" => "SE",
        "uk" => "UA",
        "vi" => "VN",
        "zh" => "CN",
        // Named after its country, such as `de-DE`.
        _ if language.len() == 2 => return format!("{language}-{}", language.to_uppercase()),
        _ => return language.into(),
    };
    format!("{language}-{region}")
}

impl TranscriptionTarget {
    pub(super) fn check_language(&self) -> Result<(), TranscriptionError> {
        if self.api == TranscriptionApi::Google && self.language.is_empty() {
            return Err(TranscriptionError::LanguageNeeded("Google Cloud"));
        }
        Ok(())
    }

    fn model_or_default(&self) -> &str {
        if self.model.is_empty() {
            self.api.default_model()
        } else {
            &self.model
        }
    }

    pub(super) fn request(
        &self,
        http: &reqwest::Client,
        mut url: Url,
        wav: Vec<u8>,
    ) -> reqwest::Result<RequestBuilder> {
        let wav_part = |wav| {
            Part::bytes(wav)
                .file_name("speech.wav")
                .mime_str("audio/wav")
        };
        let key = |request: RequestBuilder, header: &str, prefix: &str| {
            if self.api_key.is_empty() {
                request
            } else {
                request.header(header, format!("{prefix}{}", self.api_key))
            }
        };
        Ok(match self.api {
            TranscriptionApi::OpenAi => key(
                http.post(url).multipart(self.open_ai_form(wav_part(wav)?)),
                "Authorization",
                "Bearer ",
            ),
            TranscriptionApi::Deepgram => {
                {
                    let mut query = url.query_pairs_mut();
                    query
                        .append_pair("model", self.model_or_default())
                        .append_pair("smart_format", "true");
                    if self.language.is_empty() {
                        query.append_pair("detect_language", "true");
                    } else {
                        query.append_pair("language", &self.language);
                    }
                    if self.split_speakers {
                        query.append_pair("diarize_model", "latest");
                    }
                }
                let request = http.post(url).header("Content-Type", "audio/wav").body(wav);
                key(request, "Authorization", "Token ")
            }
            TranscriptionApi::ElevenLabs => {
                let mut form = Form::new()
                    .part("file", wav_part(wav)?)
                    .text("model_id", self.model_or_default().to_string())
                    .text("tag_audio_events", "false")
                    .text("diarize", self.split_speakers.to_string());
                if !self.language.is_empty() {
                    form = form.text("language_code", self.language.clone());
                }
                key(http.post(url).multipart(form), "xi-api-key", "")
            }
            TranscriptionApi::AssemblyAi => {
                let mut form = Form::new().part("audio", wav_part(wav)?);
                if !self.language.is_empty() {
                    let config = json!({ "language_codes": [self.language] });
                    form = form.part(
                        "config",
                        Part::text(config.to_string()).mime_str("application/json")?,
                    );
                }
                let request = http
                    .post(url)
                    .header("X-AAI-Model", self.model_or_default())
                    .multipart(form);
                key(request, "Authorization", "")
            }
            TranscriptionApi::Azure => {
                url.query_pairs_mut()
                    .append_pair("api-version", AZURE_API_VERSION);
                let mut definition = json!({});
                // Without a locale Azure finds the language itself.
                if !self.language.is_empty() {
                    definition["locales"] = json!([locale(&self.language)]);
                }
                if self.split_speakers {
                    definition["diarization"] =
                        json!({ "enabled": true, "maxSpeakers": MAX_PHRASE_SPEAKERS });
                }
                let form = Form::new()
                    .part("audio", wav_part(wav)?)
                    .text("definition", definition.to_string());
                key(
                    http.post(url).multipart(form),
                    "Ocp-Apim-Subscription-Key",
                    "",
                )
            }
            TranscriptionApi::Google => {
                let mut config = json!({
                    "languageCode": locale(&self.language),
                    "enableAutomaticPunctuation": true,
                    "enableWordTimeOffsets": true,
                });
                if !self.model.is_empty() {
                    config["model"] = json!(self.model);
                }
                if self.split_speakers {
                    config["diarizationConfig"] = json!({
                        "enableSpeakerDiarization": true,
                        "minSpeakerCount": 1,
                        "maxSpeakerCount": MAX_PHRASE_SPEAKERS,
                    });
                }
                let content = base64::engine::general_purpose::STANDARD.encode(wav);
                let body = json!({ "config": config, "audio": { "content": content } });
                key(
                    http.post(url)
                        .header("Content-Type", "application/json")
                        .body(body.to_string()),
                    "X-Goog-Api-Key",
                    "",
                )
            }
        })
    }
}

fn whole(text: String) -> SpokenPart {
    SpokenPart { text, range: None }
}

/// A piece of text as a service reported it.
struct Piece {
    speaker: Option<String>,
    text: String,
    start: f32,
    end: f32,
}

/// One part per change of speaker. `full` is used as it is when nobody else
/// spoke, because services format it better than its single words.
fn parts(full: String, pieces: Vec<Piece>, joiner: &str) -> Vec<SpokenPart> {
    let mut parts: Vec<(Option<String>, SpokenPart)> = Vec::new();
    for piece in pieces {
        match parts.last_mut() {
            Some((speaker, part)) if *speaker == piece.speaker || piece.speaker.is_none() => {
                part.text.push_str(joiner);
                part.text.push_str(&piece.text);
                if let Some((_, end)) = &mut part.range {
                    *end = end.max(piece.end);
                }
            }
            _ => parts.push((
                piece.speaker,
                SpokenPart {
                    text: piece.text,
                    range: Some((piece.start, piece.end)),
                },
            )),
        }
    }
    if parts.len() < 2 {
        return vec![whole(full)];
    }
    parts.into_iter().map(|(_, part)| part).collect()
}

#[derive(Deserialize)]
struct TextAnswer {
    text: String,
}

fn parse_deepgram(body: &str) -> serde_json::Result<Vec<SpokenPart>> {
    #[derive(Deserialize)]
    struct Answer {
        results: Results,
    }
    #[derive(Deserialize)]
    struct Results {
        channels: Vec<Channel>,
    }
    #[derive(Deserialize)]
    struct Channel {
        alternatives: Vec<Alternative>,
    }
    #[derive(Deserialize)]
    struct Alternative {
        transcript: String,
        #[serde(default)]
        words: Vec<Word>,
    }
    #[derive(Deserialize)]
    struct Word {
        word: String,
        punctuated_word: Option<String>,
        #[serde(default)]
        start: f32,
        #[serde(default)]
        end: f32,
        speaker: Option<u32>,
    }
    let answer: Answer = serde_json::from_str(body)?;
    let best = answer
        .results
        .channels
        .into_iter()
        .next()
        .and_then(|channel| channel.alternatives.into_iter().next());
    let Some(best) = best else {
        return Ok(Vec::new());
    };
    let pieces = best
        .words
        .into_iter()
        .map(|word| Piece {
            speaker: word.speaker.map(|speaker| speaker.to_string()),
            text: word.punctuated_word.unwrap_or(word.word),
            start: word.start,
            end: word.end,
        })
        .collect();
    Ok(parts(best.transcript, pieces, " "))
}

fn parse_eleven_labs(body: &str) -> serde_json::Result<Vec<SpokenPart>> {
    #[derive(Deserialize)]
    struct Answer {
        text: String,
        #[serde(default)]
        words: Vec<Word>,
    }
    #[derive(Deserialize)]
    struct Word {
        text: String,
        start: Option<f32>,
        end: Option<f32>,
        speaker_id: Option<String>,
    }
    let answer: Answer = serde_json::from_str(body)?;
    let pieces = answer
        .words
        .into_iter()
        .map(|word| Piece {
            speaker: word.speaker_id,
            text: word.text,
            start: word.start.unwrap_or_default(),
            end: word.end.unwrap_or_default(),
        })
        .collect();
    // The spaces between words are entries of their own.
    Ok(parts(answer.text, pieces, ""))
}

fn parse_azure(body: &str) -> serde_json::Result<Vec<SpokenPart>> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Answer {
        #[serde(default)]
        combined_phrases: Vec<TextAnswer>,
        #[serde(default)]
        phrases: Vec<Phrase>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Phrase {
        text: String,
        #[serde(default)]
        offset_milliseconds: f32,
        #[serde(default)]
        duration_milliseconds: f32,
        speaker: Option<u32>,
    }
    let answer: Answer = serde_json::from_str(body)?;
    let full = answer
        .combined_phrases
        .into_iter()
        .map(|phrase| phrase.text)
        .collect::<Vec<_>>()
        .join(" ");
    let pieces = answer
        .phrases
        .into_iter()
        .map(|phrase| Piece {
            speaker: phrase.speaker.map(|speaker| speaker.to_string()),
            text: phrase.text,
            start: phrase.offset_milliseconds / 1000.0,
            end: (phrase.offset_milliseconds + phrase.duration_milliseconds) / 1000.0,
        })
        .collect();
    Ok(parts(full, pieces, " "))
}

fn parse_google(body: &str) -> serde_json::Result<Vec<SpokenPart>> {
    #[derive(Deserialize)]
    struct Answer {
        // Left out when nothing was said.
        #[serde(default)]
        results: Vec<RecognitionResult>,
    }
    #[derive(Deserialize)]
    struct RecognitionResult {
        #[serde(default)]
        alternatives: Vec<Alternative>,
    }
    #[derive(Default, Deserialize)]
    struct Alternative {
        #[serde(default)]
        transcript: String,
        #[serde(default)]
        words: Vec<Word>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Word {
        word: String,
        start_time: Option<String>,
        end_time: Option<String>,
        #[serde(default)]
        speaker_tag: u32,
    }
    fn seconds(time: Option<String>) -> f32 {
        time.and_then(|time| time.trim_end_matches('s').parse().ok())
            .unwrap_or_default()
    }
    let answer: Answer = serde_json::from_str(body)?;
    let mut best: Vec<Alternative> = answer
        .results
        .into_iter()
        .filter_map(|result| result.alternatives.into_iter().next())
        .collect();
    let full = best
        .iter()
        .map(|alternative| alternative.transcript.trim())
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    // Only the last result carries speakers, for every word so far.
    let pieces = best
        .pop()
        .unwrap_or_default()
        .words
        .into_iter()
        .filter(|word| word.speaker_tag > 0)
        .map(|word| Piece {
            speaker: Some(word.speaker_tag.to_string()),
            text: word.word,
            start: seconds(word.start_time),
            end: seconds(word.end_time),
        })
        .collect();
    Ok(parts(full, pieces, " "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(api: TranscriptionApi) -> TranscriptionTarget {
        TranscriptionTarget {
            api,
            api_key: "secret".into(),
            language: "en".into(),
            split_speakers: true,
            ..Default::default()
        }
    }

    fn request(target: &TranscriptionTarget) -> reqwest::Request {
        let base = target
            .api
            .default_address()
            .unwrap_or("https://example.com");
        let url = Url::parse(&format!("{base}{}", target.api.path())).unwrap();
        target
            .request(&reqwest::Client::new(), url, vec![1, 2, 3])
            .unwrap()
            .build()
            .unwrap()
    }

    fn part(text: &str, start: f32, end: f32) -> SpokenPart {
        SpokenPart {
            text: text.into(),
            range: Some((start, end)),
        }
    }

    #[test]
    fn keys_go_into_the_header_each_service_reads_and_never_into_the_address() {
        for (api, header, value) in [
            (TranscriptionApi::OpenAi, "authorization", "Bearer secret"),
            (TranscriptionApi::Deepgram, "authorization", "Token secret"),
            (TranscriptionApi::ElevenLabs, "xi-api-key", "secret"),
            (TranscriptionApi::AssemblyAi, "authorization", "secret"),
            (
                TranscriptionApi::Azure,
                "ocp-apim-subscription-key",
                "secret",
            ),
            (TranscriptionApi::Google, "x-goog-api-key", "secret"),
        ] {
            let request = request(&target(api));
            assert_eq!(request.headers()[header], value, "{api:?}");
            assert!(!request.url().as_str().contains("secret"), "{api:?}");
        }
    }

    #[test]
    fn requests_follow_the_settings() {
        let mut deepgram = target(TranscriptionApi::Deepgram);
        let url = request(&deepgram).url().to_string();
        assert!(url.starts_with("https://api.deepgram.com/v1/listen?model=nova-3&"));
        assert!(url.contains("language=en") && url.contains("diarize_model=latest"));
        deepgram.language.clear();
        deepgram.split_speakers = false;
        let url = request(&deepgram).url().to_string();
        assert!(url.contains("detect_language=true") && !url.contains("diarize"));

        let google = request(&target(TranscriptionApi::Google));
        let body: serde_json::Value =
            serde_json::from_slice(google.body().unwrap().as_bytes().unwrap()).unwrap();
        assert_eq!(body["config"]["languageCode"], "en-US");
        assert_eq!(body["audio"]["content"], "AQID");

        let mut google = target(TranscriptionApi::Google);
        google.language.clear();
        assert!(matches!(
            google.check_language(),
            Err(TranscriptionError::LanguageNeeded(_))
        ));
        assert_eq!(locale("de"), "de-DE");
        assert_eq!(locale("no"), "nb-NO");
        assert_eq!(locale("yue"), "yue");
    }

    #[test]
    fn a_new_part_starts_when_the_speaker_changes() {
        let deepgram = r#"{"results":{"channels":[{"alternatives":[{
            "transcript":"Hi there. Hey!","words":[
            {"word":"hi","punctuated_word":"Hi","start":0.1,"end":0.4,"speaker":0},
            {"word":"there","punctuated_word":"there.","start":0.4,"end":0.9,"speaker":0},
            {"word":"hey","punctuated_word":"Hey!","start":1.2,"end":1.6,"speaker":1}]}]}]}}"#;
        assert_eq!(
            TranscriptionApi::Deepgram.parse(deepgram).unwrap(),
            [part("Hi there.", 0.1, 0.9), part("Hey!", 1.2, 1.6)]
        );
        let eleven = r#"{"text":"Hi. Hey!","words":[
            {"text":"Hi.","type":"word","start":0.0,"end":0.5,"speaker_id":"speaker_0"},
            {"text":" ","type":"spacing","start":0.5,"end":0.7,"speaker_id":null},
            {"text":"Hey!","type":"word","start":0.7,"end":1.0,"speaker_id":"speaker_1"}]}"#;
        assert_eq!(
            TranscriptionApi::ElevenLabs.parse(eleven).unwrap(),
            [part("Hi. ", 0.0, 0.7), part("Hey!", 0.7, 1.0)]
        );
        let azure = r#"{"combinedPhrases":[{"text":"Hi. Hey!"}],"phrases":[
            {"speaker":1,"offsetMilliseconds":0,"durationMilliseconds":500,"text":"Hi."},
            {"speaker":2,"offsetMilliseconds":700,"durationMilliseconds":300,"text":"Hey!"}]}"#;
        assert_eq!(
            TranscriptionApi::Azure.parse(azure).unwrap(),
            [part("Hi.", 0.0, 0.5), part("Hey!", 0.7, 1.0)]
        );
        let google = r#"{"results":[{"alternatives":[{"transcript":"hi hey"}]},
            {"alternatives":[{"words":[
            {"word":"hi","startTime":"0s","endTime":"0.500s","speakerTag":1},
            {"word":"hey","startTime":"0.700s","endTime":"1s","speakerTag":2}]}]}]}"#;
        assert_eq!(
            TranscriptionApi::Google.parse(google).unwrap(),
            [part("hi", 0.0, 0.5), part("hey", 0.7, 1.0)]
        );
    }

    #[test]
    fn one_speaker_keeps_the_text_as_the_service_wrote_it() {
        let answer = r#"{"results":{"channels":[{"alternatives":[{
            "transcript":"It costs $5.","words":[
            {"word":"it","start":0.0,"end":0.2,"speaker":0},
            {"word":"costs","start":0.2,"end":0.5,"speaker":0}]}]}]}}"#;
        assert_eq!(
            TranscriptionApi::Deepgram.parse(answer).unwrap(),
            [whole("It costs $5.".into())]
        );
        // Google answers with an empty object when nobody spoke.
        assert_eq!(
            TranscriptionApi::Google.parse("{}").unwrap(),
            [whole(String::new())]
        );
    }
}
