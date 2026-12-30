//! What the user chose for live subtitles, kept in one config value.
use serde::{Deserialize, Serialize};
use vrcx_0_application_core::ConfigStore;
use vrcx_0_integrations::speech_models::{speech_model, DEFAULT_SPEECH_MODEL};
use vrcx_0_integrations::transcription::TranscriptionApi;
use vrcx_0_persistence::secrets;
use vrcx_0_persistence::subtitle_log::{SubtitleKeep, SubtitleRetention, SubtitleRuleMatch};

/// Also excluded from Settings Sync by this name.
pub const LIVE_SUBTITLES_CONFIG_KEY: &str = "liveSubtitles";
const MAX_HISTORY_RULES: usize = 100;
/// 100 years; "forever" is its own choice.
const MAX_KEEP_HOURS: u32 = 876_000;
pub const DEFAULT_OLLAMA_ADDRESS: &str = "http://localhost:11434/v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SubtitleEngine {
    /// A model the app downloads and runs on this PC.
    #[default]
    Download,
    /// Ollama, which the user already runs.
    Ollama,
    /// A server the user runs or an online service.
    Server,
}

/// The kind of request a server understands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SubtitleServerApi {
    /// Most servers, and services such as OpenAI and Groq.
    #[default]
    OpenAi,
    Deepgram,
    ElevenLabs,
    AssemblyAi,
    Azure,
    Google,
}

impl From<SubtitleServerApi> for TranscriptionApi {
    fn from(api: SubtitleServerApi) -> Self {
        match api {
            SubtitleServerApi::OpenAi => Self::OpenAi,
            SubtitleServerApi::Deepgram => Self::Deepgram,
            SubtitleServerApi::ElevenLabs => Self::ElevenLabs,
            SubtitleServerApi::AssemblyAi => Self::AssemblyAi,
            SubtitleServerApi::Azure => Self::Azure,
            SubtitleServerApi::Google => Self::Google,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SubtitlePosition {
    Top,
    Center,
    #[default]
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SubtitleContent {
    Original,
    Translation,
    #[default]
    Both,
}

impl SubtitleContent {
    /// The main and second line to show. Until a translation arrives the
    /// original stands in for it.
    pub(super) fn lines(self, text: &str, translation: &str) -> (String, String) {
        match self {
            Self::Original => (text.into(), String::new()),
            Self::Translation if !translation.is_empty() => (translation.into(), String::new()),
            Self::Translation => (text.into(), String::new()),
            Self::Both => (text.into(), translation.into()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum SubtitleHistoryRuleKind {
    #[default]
    User,
    Friends,
    /// Anyone the safety settings warn about.
    WatchedUsers,
    Group,
    /// Every group on the safety watchlist.
    WatchedGroups,
    World,
    /// The kind of instance, such as `public`.
    Access,
}

impl SubtitleHistoryRuleKind {
    fn needs_value(self) -> bool {
        !matches!(
            self,
            Self::Friends | Self::WatchedUsers | Self::WatchedGroups
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct SubtitleHistoryRule {
    pub kind: SubtitleHistoryRuleKind,
    pub value: String,
    /// The user's own note about what `value` is.
    pub label: String,
    /// 0 never saves, `None` keeps forever.
    pub keep_hours: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct SubtitleHistorySettings {
    pub enabled: bool,
    /// For lines no rule matches. 0 never saves, `None` keeps forever.
    pub keep_hours: Option<u32>,
    pub rules: Vec<SubtitleHistoryRule>,
}

impl Default for SubtitleHistorySettings {
    fn default() -> Self {
        Self {
            enabled: false,
            keep_hours: Some(7 * 24),
            rules: Vec::new(),
        }
    }
}

fn keep(hours: Option<u32>) -> SubtitleKeep {
    match hours {
        None => SubtitleKeep::Forever,
        Some(0) => SubtitleKeep::Never,
        Some(hours) => SubtitleKeep::Seconds(i64::from(hours) * 3600),
    }
}

impl SubtitleHistorySettings {
    fn normalized(self) -> Self {
        let limit = |hours: Option<u32>| hours.map(|hours| hours.min(MAX_KEEP_HOURS));
        let mut rules: Vec<SubtitleHistoryRule> = Vec::new();
        for mut rule in self.rules {
            rule.value = if rule.kind.needs_value() {
                rule.value.trim().to_string()
            } else {
                String::new()
            };
            rule.label = rule.label.trim().to_string();
            rule.keep_hours = limit(rule.keep_hours);
            if rule.kind.needs_value() && rule.value.is_empty() {
                continue;
            }
            // A second rule for the same thing replaces the first.
            rules.retain(|other| (other.kind, &other.value) != (rule.kind, &rule.value));
            rules.push(rule);
        }
        rules.truncate(MAX_HISTORY_RULES);
        Self {
            enabled: self.enabled,
            keep_hours: limit(self.keep_hours),
            rules,
        }
    }

    pub(super) fn retention(&self, watched_groups: &[String]) -> SubtitleRetention {
        SubtitleRetention {
            default_keep: keep(self.keep_hours),
            rules: self
                .rules
                .iter()
                .map(|rule| {
                    let value = rule.value.clone();
                    let matches = match rule.kind {
                        SubtitleHistoryRuleKind::User => SubtitleRuleMatch::User(value),
                        SubtitleHistoryRuleKind::Friends => SubtitleRuleMatch::Friends,
                        SubtitleHistoryRuleKind::WatchedUsers => SubtitleRuleMatch::Watched,
                        SubtitleHistoryRuleKind::Group => SubtitleRuleMatch::Groups(vec![value]),
                        SubtitleHistoryRuleKind::WatchedGroups => {
                            SubtitleRuleMatch::Groups(watched_groups.to_vec())
                        }
                        SubtitleHistoryRuleKind::World => SubtitleRuleMatch::World(value),
                        SubtitleHistoryRuleKind::Access => SubtitleRuleMatch::Access(value),
                    };
                    (matches, keep(rule.keep_hours))
                })
                .collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct LiveSubtitlesSettings {
    pub enabled: bool,
    pub engine: SubtitleEngine,
    pub download_model: String,
    pub use_graphics_card: bool,
    pub ollama_address: String,
    pub ollama_model: String,
    pub server_api: SubtitleServerApi,
    /// Empty for the service's usual address.
    pub server_address: String,
    /// Empty for the service's usual model.
    pub server_model: String,
    /// Spoken language, or empty to detect it.
    pub language: String,
    /// Numbers lines by voice, with a model of its own.
    pub separate_voices: bool,
    pub hud_enabled: bool,
    pub hud_position: SubtitlePosition,
    pub hud_text_percent: u8,
    pub hud_opacity_percent: u8,
    pub hud_seconds: u8,
    pub hud_content: SubtitleContent,
    pub wrist_content: SubtitleContent,
    pub translate: bool,
    pub translate_to: String,
    /// Languages the user reads without help.
    pub translate_skip: Vec<String>,
    pub history: SubtitleHistorySettings,
}

impl Default for LiveSubtitlesSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            engine: SubtitleEngine::Download,
            download_model: DEFAULT_SPEECH_MODEL.into(),
            use_graphics_card: true,
            ollama_address: DEFAULT_OLLAMA_ADDRESS.into(),
            ollama_model: String::new(),
            server_api: SubtitleServerApi::OpenAi,
            server_address: String::new(),
            server_model: String::new(),
            language: String::new(),
            separate_voices: false,
            hud_enabled: true,
            hud_position: SubtitlePosition::Bottom,
            hud_text_percent: 100,
            hud_opacity_percent: 90,
            hud_seconds: 6,
            hud_content: SubtitleContent::Both,
            wrist_content: SubtitleContent::Both,
            translate: false,
            translate_to: "en".into(),
            translate_skip: Vec::new(),
            history: SubtitleHistorySettings::default(),
        }
    }
}

/// `de` for `de-DE`, `DE` or ` de `.
pub(super) fn base_language(code: &str) -> String {
    code.trim()
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

impl LiveSubtitlesSettings {
    pub(super) fn normalized(mut self) -> Self {
        if speech_model(&self.download_model).is_none() {
            self.download_model = DEFAULT_SPEECH_MODEL.into();
        }
        for text in [
            &mut self.ollama_address,
            &mut self.ollama_model,
            &mut self.server_address,
            &mut self.server_model,
            &mut self.translate_to,
        ] {
            *text = text.trim().to_string();
        }
        if self.ollama_address.is_empty() {
            self.ollama_address = DEFAULT_OLLAMA_ADDRESS.into();
        }
        if self.translate_to.is_empty() {
            self.translate_to = "en".into();
        }
        self.language = base_language(&self.language);
        let mut skip = Vec::new();
        for language in &self.translate_skip {
            let language = base_language(language);
            if !language.is_empty() && !skip.contains(&language) {
                skip.push(language);
            }
        }
        self.translate_skip = skip;
        self.history = self.history.normalized();
        self.hud_text_percent = self.hud_text_percent.clamp(50, 200);
        self.hud_opacity_percent = self.hud_opacity_percent.clamp(10, 100);
        self.hud_seconds = self.hud_seconds.clamp(2, 30);
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct StoredSettings {
    #[serde(flatten)]
    pub(super) settings: LiveSubtitlesSettings,
    /// API key for `server_address`, encrypted for this PC.
    pub(super) server_key: String,
}

impl StoredSettings {
    pub(super) fn load(config: &dyn ConfigStore) -> Self {
        let stored = config
            .get_json(LIVE_SUBTITLES_CONFIG_KEY, serde_json::Value::Null)
            .unwrap_or_default();
        let mut loaded: Self = serde_json::from_value(stored).unwrap_or_default();
        loaded.settings = loaded.settings.normalized();
        loaded
    }

    pub(super) fn save(&self, config: &dyn ConfigStore) -> vrcx_0_application_core::Result<()> {
        let value = serde_json::to_value(self).map_err(vrcx_0_application_core::Error::Json)?;
        config.set_json(LIVE_SUBTITLES_CONFIG_KEY, &value)
    }

    /// `key`: `None` keeps the saved one, empty removes it. A key is never
    /// carried over to a different service or address, which could belong to
    /// anyone.
    pub(super) fn updated(&self, settings: LiveSubtitlesSettings, key: Option<&str>) -> Self {
        let settings = settings.normalized();
        let server_key = match key.map(str::trim) {
            Some("") => String::new(),
            Some(key) => secrets::seal_secret(key),
            None if (settings.server_api, &settings.server_address)
                == (self.settings.server_api, &self.settings.server_address) =>
            {
                self.server_key.clone()
            }
            None => String::new(),
        };
        Self {
            settings,
            server_key,
        }
    }

    pub(super) fn open_key(&self) -> Option<String> {
        if self.server_key.is_empty() {
            return Some(String::new());
        }
        secrets::open_secret(&self.server_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_off_by_default() {
        let settings = LiveSubtitlesSettings::default();
        assert!(!settings.enabled);
        assert!(!settings.translate);
        assert!(!settings.history.enabled);
        assert_eq!(settings.clone().normalized(), settings);
    }

    #[test]
    fn stored_settings_survive_missing_and_out_of_range_values() {
        let stored: StoredSettings = serde_json::from_value(serde_json::json!({
            "enabled": true,
            "downloadModel": "gone",
            "language": "de-DE",
            "hudSeconds": 200,
            "translateSkip": ["EN", "en-US", ""]
        }))
        .unwrap();
        let settings = stored.settings.normalized();
        assert!(settings.enabled);
        assert_eq!(settings.download_model, DEFAULT_SPEECH_MODEL);
        assert_eq!(settings.language, "de");
        assert_eq!(settings.hud_seconds, 30);
        assert_eq!(settings.translate_skip, ["en"]);
    }

    #[test]
    fn history_rules_are_cleaned_and_keep_their_meaning() {
        let settings: SubtitleHistorySettings = serde_json::from_value(serde_json::json!({
            "keepHours": null,
            "rules": [
                { "kind": "user", "value": " usr_a ", "keepHours": 1 },
                { "kind": "user", "value": "usr_a", "keepHours": 0 },
                { "kind": "world", "value": " ", "keepHours": 1 },
                { "kind": "watchedGroups", "value": "ignored", "keepHours": 2 }
            ]
        }))
        .unwrap();
        let retention = settings.normalized().retention(&["grp_a".into()]);
        assert_eq!(retention.default_keep, SubtitleKeep::Forever);
        assert_eq!(
            retention.rules,
            [
                (SubtitleRuleMatch::User("usr_a".into()), SubtitleKeep::Never),
                (
                    SubtitleRuleMatch::Groups(vec!["grp_a".into()]),
                    SubtitleKeep::Seconds(7200)
                ),
            ]
        );
    }

    #[test]
    fn a_key_is_dropped_when_the_address_changes() {
        let stored = StoredSettings {
            settings: LiveSubtitlesSettings {
                server_address: "https://one.example/v1".into(),
                ..Default::default()
            },
            server_key: "sealed".into(),
        };
        let same = stored.updated(stored.settings.clone(), None);
        assert_eq!(same.server_key, "sealed");
        let moved = stored.updated(
            LiveSubtitlesSettings {
                server_address: "https://two.example/v1".into(),
                ..stored.settings.clone()
            },
            None,
        );
        assert!(moved.server_key.is_empty());
        let other_service = stored.updated(
            LiveSubtitlesSettings {
                server_api: SubtitleServerApi::Deepgram,
                ..stored.settings.clone()
            },
            None,
        );
        assert!(other_service.server_key.is_empty());
        assert!(stored
            .updated(stored.settings.clone(), Some(""))
            .server_key
            .is_empty());
    }

    #[test]
    fn the_original_stands_in_until_a_translation_arrives() {
        let content = SubtitleContent::Translation;
        assert_eq!(content.lines("hallo", "").0, "hallo");
        assert_eq!(content.lines("hallo", "hello").0, "hello");
        assert_eq!(
            SubtitleContent::Both.lines("hallo", "hello"),
            ("hallo".into(), "hello".into())
        );
        assert_eq!(SubtitleContent::Original.lines("hallo", "hello").1, "");
    }
}
