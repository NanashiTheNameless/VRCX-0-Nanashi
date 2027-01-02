//! Fork: live subtitles for VRChat (Windows only).
//!
//! VRChat's sound is split at pauses, turned into text by the engine the user
//! picked, and shown in the headset and on the wrist menu. Everything is off by
//! default. Sound is never saved. Text stays in memory until the app closes or
//! subtitles are turned off, unless the user also turns on saved subtitles,
//! which `history` keeps on this PC and which must never be synced.
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::sync::{mpsc, watch};
use vrcx_0_application_core::{
    ConfigStore, Error, GameProcessEvent, GameProcessEventSink, Result, RuntimeAuthScope,
    TaskSupervisor,
};
use vrcx_0_application_realtime::RealtimeHostRuntime;
use vrcx_0_host_desktop::process_status::vrchat_process_ids;
use vrcx_0_host_desktop::voice_capture::{
    capture_process_voice, voice_capture_supported, VOICE_SAMPLE_RATE,
};
use vrcx_0_host_desktop::voice_fingerprint::VoiceFingerprinter;
use vrcx_0_integrations::speech_models::{
    downloadable_model, speech_model, SpeechModel, SpeechModelError, SpeechStore, SPEECH_MODELS,
    SPEECH_RUNNERS, VOICE_MODEL,
};
use vrcx_0_integrations::transcription::{SpokenPart, TranscriptionClient, TranscriptionTarget};

use crate::safety::SafetyRuntime;
use crate::vr_overlay::{
    DesktopVrOverlayRuntime, VrSubtitleHud, VrSubtitleHudLine, VrSubtitleLogLine, VrSubtitleView,
};
use crate::GameIsolationRuntime;

mod history;
mod local_server;
mod queue;
mod recognition;
mod segmenter;
mod settings;
mod voices;

pub use history::SubtitleLogPage;
use history::{SubtitleHistory, PRUNE_INTERVAL};
use local_server::LocalSpeechServer;
use queue::SpeechQueue;
use recognition::Recognition;
use segmenter::PhraseSegmenter;
use settings::{base_language, StoredSettings};
pub use settings::{
    LiveSubtitlesSettings, SubtitleContent, SubtitleEngine, SubtitleHistoryRule,
    SubtitleHistoryRuleKind, SubtitleHistorySettings, SubtitlePosition, SubtitleServerApi,
    LIVE_SUBTITLES_CONFIG_KEY,
};
use voices::VoiceBook;

const MAX_LOG_LINES: usize = 200;
const MAX_HUD_LINES: usize = 3;
const TRANSLATION_QUEUE: usize = 16;
const TRANSLATION_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY_AFTER: Duration = Duration::from_secs(15);
const HEALTH_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleTranslation {
    pub text: String,
    /// Language of the original, when the service reports it.
    pub source_language: Option<String>,
}

/// The app's translation service, supplied by the Tauri shell.
#[async_trait::async_trait]
pub trait SubtitleTranslator: Send + Sync {
    async fn translate(
        &self,
        text: String,
        target_language: String,
    ) -> std::result::Result<SubtitleTranslation, String>;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum LiveSubtitlesState {
    #[default]
    Off,
    Unsupported,
    WaitingForGame,
    /// The picked model is not on this PC yet.
    NeedsDownload,
    Starting,
    Listening,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveSubtitlesStatus {
    pub state: LiveSubtitlesState,
    /// The last problem, if it still applies.
    pub message: Option<String>,
    /// Phrases skipped because the engine could not keep up.
    pub skipped_phrases: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SpeechDownloadProgress {
    pub model_id: String,
    pub received_mb: u32,
    pub total_mb: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SpeechDownloadError {
    pub model_id: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SpeechModelView {
    pub id: String,
    pub name: String,
    pub source: String,
    pub license: String,
    pub size_mb: u32,
    pub languages: Vec<String>,
    pub installed: bool,
    /// What is still to be downloaded to use it, its program included.
    pub download_mb: u32,
    pub runner_name: String,
    pub runner_source: String,
    pub runner_license: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SpeechRunnerView {
    pub id: String,
    pub name: String,
    pub size_mb: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveSubtitlesView {
    pub supported: bool,
    pub settings: LiveSubtitlesSettings,
    pub server_key_saved: bool,
    pub status: LiveSubtitlesStatus,
    pub models: Vec<SpeechModelView>,
    /// What telling voices apart needs.
    pub voice_model: SpeechModelView,
    /// Why voices are not told apart right now.
    pub voice_error: Option<String>,
    /// Only the programs that are on this PC.
    pub runners: Vec<SpeechRunnerView>,
    pub download: Option<SpeechDownloadProgress>,
    pub download_error: Option<SpeechDownloadError>,
    /// Saved lines of the signed-in account.
    pub history_lines: u32,
    /// Why saved subtitles do not work right now.
    pub history_error: Option<String>,
}

#[derive(Clone, Debug)]
struct SubtitleLine {
    id: u64,
    created_at: i64,
    text: String,
    translation: String,
    /// Number of the voice, when voices are told apart.
    voice: Option<u32>,
    hud_until: Instant,
    /// Its row in the saved history, when it was saved.
    saved_id: Option<i64>,
}

#[derive(Default)]
struct SubtitleLines {
    finished: VecDeque<SubtitleLine>,
    preview: Option<SubtitleLine>,
}

impl SubtitleLines {
    fn visible(&self, limit: usize) -> impl Iterator<Item = &SubtitleLine> {
        let total = self.finished.len() + usize::from(self.preview.is_some());
        self.finished
            .iter()
            .chain(&self.preview)
            .skip(total.saturating_sub(limit))
    }

    fn update_preview(&mut self, text: String, hud_until: Instant) {
        let preview = self.preview.get_or_insert_with(|| SubtitleLine {
            id: 0,
            created_at: vrcx_0_core::time::now_unix_seconds(),
            text: String::new(),
            translation: String::new(),
            voice: None,
            hud_until,
            saved_id: None,
        });
        preview.text = text;
        preview.hud_until = hud_until;
    }

    fn finish(&mut self, line: SubtitleLine) {
        self.preview = None;
        if self.finished.len() >= MAX_LOG_LINES {
            self.finished.pop_front();
        }
        self.finished.push_back(line);
    }
}

#[derive(Default)]
struct DownloadState {
    model: Option<&'static SpeechModel>,
    received: Arc<AtomicU64>,
    total: u64,
    canceled: Arc<AtomicBool>,
    error: Option<SpeechDownloadError>,
}

struct Inner {
    config: Arc<dyn ConfigStore>,
    store: SpeechStore,
    history: SubtitleHistory,
    overlay: Arc<DesktopVrOverlayRuntime>,
    isolation: GameIsolationRuntime,
    settings: Mutex<StoredSettings>,
    status: Mutex<LiveSubtitlesStatus>,
    lines: Mutex<SubtitleLines>,
    next_line: AtomicU64,
    voices: Mutex<VoiceBook>,
    voice_error: Mutex<Option<String>>,
    download: Mutex<DownloadState>,
    translator: Mutex<Option<Arc<dyn SubtitleTranslator>>>,
    game_running: AtomicBool,
    /// Bumped whenever a running session has to start over.
    revision: watch::Sender<u64>,
}

pub struct LiveSubtitlesRuntime {
    inner: Arc<Inner>,
}

/// Names of the models an Ollama server has installed.
pub async fn ollama_model_names(address: &str) -> std::result::Result<Vec<String>, String> {
    vrcx_0_integrations::transcription::ollama_models(address)
        .await
        .map_err(|error| error.to_string())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn megabytes(bytes: u64) -> u32 {
    bytes.div_ceil(1_000_000) as u32
}

struct Session {
    client: TranscriptionClient,
    server: Option<LocalSpeechServer>,
    fingerprinter: Option<Arc<Mutex<VoiceFingerprinter>>>,
}

enum SessionError {
    NeedsDownload,
    Failed(String),
}

/// Stops the recording thread when the session ends for any reason.
struct StopOnDrop(Arc<AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

impl LiveSubtitlesRuntime {
    pub(crate) fn new(
        config: Arc<dyn ConfigStore>,
        data_dir: &Path,
        overlay: Arc<DesktopVrOverlayRuntime>,
        isolation: GameIsolationRuntime,
    ) -> Self {
        let settings = StoredSettings::load(config.as_ref());
        let inner = Arc::new(Inner {
            config,
            store: SpeechStore::new(data_dir),
            history: SubtitleHistory::new(data_dir),
            overlay,
            isolation: isolation.clone(),
            settings: Mutex::new(settings),
            status: Mutex::default(),
            lines: Mutex::default(),
            next_line: AtomicU64::new(0),
            voices: Mutex::default(),
            voice_error: Mutex::default(),
            download: Mutex::default(),
            translator: Mutex::new(None),
            game_running: AtomicBool::new(false),
            revision: watch::Sender::new(0),
        });
        let observed = Arc::downgrade(&inner);
        isolation.add_observer(Arc::new(move |_| {
            if let Some(inner) = observed.upgrade() {
                inner.restart();
            }
        }));
        Self { inner }
    }

    pub(crate) fn start(&self, tasks: &TaskSupervisor) {
        if !voice_capture_supported() {
            return;
        }
        let inner = Arc::clone(&self.inner);
        tasks.spawn_cancellable(move |stop| async move {
            tokio::select! {
                () = stop.stopped() => {}
                () = inner.run() => {}
            }
            inner.set_state(LiveSubtitlesState::Off, None);
        });
        // Saved lines run out even while subtitles are off.
        let inner = Arc::clone(&self.inner);
        tasks.spawn_cancellable(move |stop| async move {
            let prune = async {
                loop {
                    let pruned = Arc::clone(&inner);
                    let _ = tokio::task::spawn_blocking(move || pruned.prune_history()).await;
                    tokio::time::sleep(PRUNE_INTERVAL).await;
                }
            };
            tokio::select! {
                () = stop.stopped() => {}
                () = prune => {}
            }
        });
    }

    /// Where saved lines get the current instance and its players from.
    pub(crate) fn attach_presence(
        &self,
        safety: Arc<SafetyRuntime>,
        auth: RuntimeAuthScope,
        realtime: &Arc<RealtimeHostRuntime>,
    ) {
        self.inner
            .history
            .attach(safety, auth, Arc::downgrade(realtime));
    }

    /// Saved lines older than `before_id`, newest first.
    pub fn history_page(&self, search: &str, before_id: Option<i64>) -> Result<SubtitleLogPage> {
        self.inner.history.page(search, before_id)
    }

    pub fn history_delete(&self, line_id: i64) -> Result<()> {
        self.inner.history.delete(line_id)
    }

    pub fn history_clear(&self) -> Result<()> {
        self.inner.history.clear()
    }

    pub fn set_translator(&self, translator: Arc<dyn SubtitleTranslator>) {
        *lock(&self.inner.translator) = Some(translator);
    }

    pub fn view(&self) -> LiveSubtitlesView {
        self.inner.view()
    }

    /// `server_key`: `None` keeps the saved key, empty removes it.
    pub fn save(
        &self,
        settings: LiveSubtitlesSettings,
        server_key: Option<&str>,
    ) -> Result<LiveSubtitlesView> {
        let inner = &self.inner;
        {
            let mut current = lock(&inner.settings);
            let next = current.updated(settings, server_key);
            if *current == next {
                drop(current);
                return Ok(inner.view());
            }
            next.save(inner.config.as_ref())?;
            let restart = needs_restart(&current, &next);
            let history_changed = current.settings.history != next.settings.history;
            *current = next;
            drop(current);
            if history_changed {
                inner.prune_history();
            }
            if restart {
                inner.restart();
            }
        }
        let (enabled, separate_voices) = {
            let stored = lock(&inner.settings);
            (stored.settings.enabled, stored.settings.separate_voices)
        };
        if !enabled {
            *lock(&inner.lines) = SubtitleLines::default();
        }
        if !enabled || !separate_voices {
            lock(&inner.voices).clear();
            *lock(&inner.voice_error) = None;
        }
        inner.show();
        Ok(inner.view())
    }

    /// Downloads a model. Only runs while subtitles are on and use it.
    pub fn start_download(&self, id: &str, tasks: &TaskSupervisor) -> Result<LiveSubtitlesView> {
        let settings = lock(&self.inner.settings).settings.clone();
        if !voice_capture_supported() {
            return Err(Error::Custom("Live subtitles need Windows.".into()));
        }
        let model = models_in_use(&settings)
            .find(|model| model.id == id)
            .ok_or_else(|| {
                Error::Custom("Turn on live subtitles and pick a model to download first.".into())
            })?;
        let runner = model.runner(settings.use_graphics_card);
        let (received, canceled) = {
            let mut download = lock(&self.inner.download);
            if download.model.is_some() {
                return Err(Error::Custom("A download is already running.".into()));
            }
            *download = DownloadState {
                model: Some(model),
                total: self.inner.store.missing_bytes(model, runner),
                ..Default::default()
            };
            (
                Arc::clone(&download.received),
                Arc::clone(&download.canceled),
            )
        };
        let inner = Arc::clone(&self.inner);
        tasks.spawn_cancellable(move |stop| async move {
            let store = inner.store.clone();
            let progress = move |bytes| received.store(bytes, Ordering::Release);
            let result = tokio::select! {
                () = stop.stopped() => Err(SpeechModelError::Canceled),
                result = store.install(model, runner, &canceled, &progress) => result,
            };
            *lock(&inner.download) = DownloadState {
                error: match &result {
                    Ok(()) | Err(SpeechModelError::Canceled) => None,
                    Err(error) => Some(SpeechDownloadError {
                        model_id: model.id.into(),
                        message: error.to_string(),
                    }),
                },
                ..Default::default()
            };
            inner.restart();
        });
        Ok(self.inner.view())
    }

    pub fn cancel_download(&self) -> LiveSubtitlesView {
        lock(&self.inner.download)
            .canceled
            .store(true, Ordering::Release);
        self.inner.view()
    }

    /// Deletes a downloaded model or program by its id.
    pub fn delete_download(&self, id: &str) -> Result<LiveSubtitlesView> {
        let inner = &self.inner;
        if lock(&inner.download).model.is_some() {
            return Err(Error::Custom("Wait for the download to finish.".into()));
        }
        let settings = lock(&inner.settings).settings.clone();
        let used = models_in_use(&settings)
            .any(|model| model.id == id || model.runner(settings.use_graphics_card).id == id);
        if used {
            return Err(Error::Custom(
                "This is in use. Turn it off or pick another model first.".into(),
            ));
        }
        if let Some(model) = downloadable_model(id) {
            inner.store.delete_model(model).map_err(Error::Io)?;
        } else if let Some(runner) = SPEECH_RUNNERS.iter().find(|runner| runner.id == id) {
            inner.store.delete_runner(runner).map_err(|error| {
                if runner.id == VOICE_MODEL.runner(false).id {
                    // Windows keeps a library that was used locked.
                    Error::Custom(format!(
                        "Restart the app, then delete {} again ({error}).",
                        runner.name
                    ))
                } else {
                    Error::Io(error)
                }
            })?;
        }
        Ok(inner.view())
    }
}

impl GameProcessEventSink for LiveSubtitlesRuntime {
    fn on_game_process_event(&self, event: GameProcessEvent) -> Result<()> {
        let running = event.is_game_running;
        if self.inner.game_running.swap(running, Ordering::AcqRel) != running {
            self.inner.restart();
        }
        Ok(())
    }
}

/// The downloads the settings ask for.
fn models_in_use(settings: &LiveSubtitlesSettings) -> impl Iterator<Item = &'static SpeechModel> {
    let recognition = speech_model(&settings.download_model)
        .filter(|_| settings.enabled && settings.engine == SubtitleEngine::Download);
    let voices = (settings.enabled && settings.separate_voices).then_some(&VOICE_MODEL);
    recognition.into_iter().chain(voices)
}

/// Display and translation choices apply to a running session as they are.
fn needs_restart(current: &StoredSettings, next: &StoredSettings) -> bool {
    let engine = |stored: &StoredSettings| {
        let settings = &stored.settings;
        (
            settings.enabled,
            settings.engine,
            settings.download_model.clone(),
            settings.use_graphics_card,
            settings.ollama_address.clone(),
            settings.ollama_model.clone(),
            (
                settings.server_api,
                settings.server_address.clone(),
                settings.server_model.clone(),
            ),
            settings.language.clone(),
            settings.separate_voices,
            stored.server_key.clone(),
        )
    };
    engine(current) != engine(next)
}

/// Whether a translation adds anything for this reader.
fn useful_translation(
    original: &str,
    translation: SubtitleTranslation,
    target: &str,
    skip: &[String],
) -> Option<String> {
    let text = translation.text.trim();
    if text.is_empty() || text.to_lowercase() == original.trim().to_lowercase() {
        return None;
    }
    if let Some(source) = translation.source_language.as_deref().map(base_language) {
        if source == base_language(target) || skip.contains(&source) {
            return None;
        }
    }
    Some(text.to_string())
}

impl Inner {
    fn restart(&self) {
        self.revision
            .send_modify(|revision| *revision = revision.wrapping_add(1));
    }

    fn set_state(&self, state: LiveSubtitlesState, message: Option<String>) {
        lock(&self.lines).preview = None;
        *lock(&self.status) = LiveSubtitlesStatus {
            state,
            message,
            skipped_phrases: 0,
        };
        self.show();
    }

    fn set_message(&self, message: Option<String>) {
        lock(&self.status).message = message;
    }

    fn is_listening(&self) -> bool {
        lock(&self.status).state == LiveSubtitlesState::Listening
    }

    fn view(&self) -> LiveSubtitlesView {
        let stored = lock(&self.settings).clone();
        let settings = stored.settings;
        let mut status = lock(&self.status).clone();
        if !voice_capture_supported() {
            status.state = LiveSubtitlesState::Unsupported;
        }
        let model_view = |model: &SpeechModel| {
            let runner = model.runner(settings.use_graphics_card);
            SpeechModelView {
                id: model.id.into(),
                name: model.name.into(),
                source: model.source.into(),
                license: model.license.into(),
                size_mb: megabytes(model.files().map(|file| file.bytes).sum()),
                languages: model.languages.iter().map(ToString::to_string).collect(),
                installed: self.store.has_model(model),
                download_mb: megabytes(self.store.missing_bytes(model, runner)),
                runner_name: runner.name.into(),
                runner_source: runner.source.into(),
                runner_license: runner.license.into(),
            }
        };
        let download = lock(&self.download);
        LiveSubtitlesView {
            supported: voice_capture_supported(),
            server_key_saved: !stored.server_key.is_empty(),
            status,
            models: SPEECH_MODELS.iter().map(model_view).collect(),
            voice_model: model_view(&VOICE_MODEL),
            voice_error: lock(&self.voice_error).clone(),
            runners: SPEECH_RUNNERS
                .iter()
                .filter(|runner| self.store.has_runner(runner))
                .map(|runner| SpeechRunnerView {
                    id: runner.id.into(),
                    name: runner.name.into(),
                    size_mb: megabytes(self.store.runner_size(runner)),
                })
                .collect(),
            download: download.model.map(|model| SpeechDownloadProgress {
                model_id: model.id.into(),
                received_mb: megabytes(download.received.load(Ordering::Acquire)),
                total_mb: megabytes(download.total),
            }),
            download_error: download.error.clone(),
            history_lines: self.history.count(),
            history_error: self.history.error(),
            settings,
        }
    }

    /// Sends the current lines to the headset and the wrist menu.
    fn show(&self) {
        let settings = lock(&self.settings).settings.clone();
        let now = Instant::now();
        let lines = lock(&self.lines);
        let log = lines
            .visible(MAX_LOG_LINES)
            .map(|line| {
                let (text, translation) =
                    settings.wrist_content.lines(&line.text, &line.translation);
                let text = with_voice(line.voice, text);
                VrSubtitleLogLine {
                    created_at: line.created_at,
                    text,
                    translation,
                }
            })
            .collect();
        let hud = (settings.enabled && settings.hud_enabled && self.is_listening()).then(|| {
            VrSubtitleHud {
                position: settings.hud_position,
                text_percent: settings.hud_text_percent,
                opacity_percent: settings.hud_opacity_percent,
                lines: lines
                    .visible(MAX_HUD_LINES)
                    .filter(|line| line.hud_until > now)
                    .map(|line| {
                        let (text, translation) =
                            settings.hud_content.lines(&line.text, &line.translation);
                        let text = with_voice(line.voice, text);
                        VrSubtitleHudLine {
                            text,
                            translation,
                            visible_until: line.hud_until,
                        }
                    })
                    .collect(),
            }
        });
        drop(lines);
        self.overlay.set_subtitles(VrSubtitleView { hud, log });
    }

    fn hud_until(&self) -> Instant {
        let seconds = lock(&self.settings).settings.hud_seconds;
        Instant::now() + Duration::from_secs(u64::from(seconds))
    }

    fn show_preview(&self, parts: &[SpokenPart]) {
        if parts.is_empty() {
            return;
        }
        let text = parts
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        {
            let stored = lock(&self.settings);
            let settings = &stored.settings;
            if !settings.enabled || settings.engine != SubtitleEngine::Download {
                return;
            }
            let until = Instant::now() + Duration::from_secs(u64::from(settings.hud_seconds));
            lock(&self.lines).update_preview(text, until);
        }
        self.show();
    }

    fn publish(&self, parts: &[SpokenPart]) -> Option<(u64, i64)> {
        let stored = lock(&self.settings);
        if !stored.settings.enabled {
            return None;
        }
        let hud_until =
            Instant::now() + Duration::from_secs(u64::from(stored.settings.hud_seconds));
        let created_at = vrcx_0_core::time::now_unix_seconds();
        let first_id = self
            .next_line
            .fetch_add(parts.len() as u64, Ordering::Relaxed);
        let mut lines = lock(&self.lines);
        let had_preview = lines.preview.take().is_some();
        for (index, part) in parts.iter().enumerate() {
            lines.finish(SubtitleLine {
                id: first_id + index as u64,
                created_at,
                text: part.text.clone(),
                translation: String::new(),
                voice: None,
                hud_until,
                saved_id: None,
            });
        }
        drop(lines);
        drop(stored);
        if had_preview || !parts.is_empty() {
            self.show();
        }
        Some((first_id, created_at))
    }

    fn finish_line(&self, id: u64, text: &str, voice: Option<u32>, created_at: i64) {
        let history = {
            let stored = lock(&self.settings);
            if !stored.settings.enabled {
                return;
            }
            stored.settings.history.clone()
        };
        let saved_id = self.history.save(&history, text, voice, created_at);
        if let Some(line) = lock(&self.lines)
            .finished
            .iter_mut()
            .find(|line| line.id == id)
        {
            line.voice = voice;
            line.saved_id = saved_id;
        }
        if voice.is_some() {
            self.show();
        }
    }

    /// Adds a translation and gives the reader the full time to read it.
    fn add_translation(&self, id: u64, translation: String) {
        let hud_until = self.hud_until();
        let mut saved_id = None;
        if let Some(line) = lock(&self.lines)
            .finished
            .iter_mut()
            .find(|line| line.id == id)
        {
            line.translation.clone_from(&translation);
            line.hud_until = hud_until;
            saved_id = line.saved_id;
        }
        if let Some(saved_id) = saved_id {
            self.history.save_translation(saved_id, &translation);
        }
        self.show();
    }

    fn prune_history(&self) {
        let history = lock(&self.settings).settings.history.clone();
        self.history
            .prune(&history, vrcx_0_core::time::now_unix_seconds());
    }

    async fn run(&self) {
        let mut changes = self.revision.subscribe();
        loop {
            changes.borrow_and_update();
            let enabled = lock(&self.settings).settings.enabled && !self.isolation.is_enabled();
            let retry = if !enabled {
                self.set_state(LiveSubtitlesState::Off, None);
                false
            } else if !self.game_running.load(Ordering::Acquire) {
                self.set_state(LiveSubtitlesState::WaitingForGame, None);
                false
            } else {
                self.set_state(LiveSubtitlesState::Starting, None);
                let ended = tokio::select! {
                    _ = changes.changed() => continue,
                    ended = self.session() => ended,
                };
                match ended {
                    SessionError::NeedsDownload => {
                        self.set_state(LiveSubtitlesState::NeedsDownload, None);
                        false
                    }
                    SessionError::Failed(message) => {
                        tracing::warn!(error = %message, "live subtitles stopped");
                        self.set_state(LiveSubtitlesState::Failed, Some(message));
                        true
                    }
                }
            };
            tokio::select! {
                _ = changes.changed() => {}
                () = tokio::time::sleep(RETRY_AFTER), if retry => {}
            }
        }
    }

    async fn open_session(&self) -> std::result::Result<Session, SessionError> {
        let stored = lock(&self.settings).clone();
        let settings = &stored.settings;
        let language = settings.language.clone();
        let (server, target) = match settings.engine {
            SubtitleEngine::Download => {
                let model =
                    speech_model(&settings.download_model).ok_or(SessionError::NeedsDownload)?;
                let runner = model.runner(settings.use_graphics_card);
                if self.store.missing_bytes(model, runner) > 0 {
                    return Err(SessionError::NeedsDownload);
                }
                let server = LocalSpeechServer::start(&self.store, model, runner, language)
                    .await
                    .map_err(SessionError::Failed)?;
                let target = server.target.clone();
                (Some(server), target)
            }
            SubtitleEngine::Ollama => {
                if settings.ollama_model.is_empty() {
                    return Err(SessionError::Failed("Pick an Ollama model.".into()));
                }
                let target = TranscriptionTarget {
                    address: settings.ollama_address.clone(),
                    model: settings.ollama_model.clone(),
                    language,
                    ..Default::default()
                };
                (None, target)
            }
            SubtitleEngine::Server => {
                let api_key = stored.open_key().ok_or_else(|| {
                    SessionError::Failed(
                        "The saved API key cannot be read on this PC. Enter it again.".into(),
                    )
                })?;
                let target = TranscriptionTarget {
                    api: settings.server_api.into(),
                    address: settings.server_address.clone(),
                    api_key,
                    model: settings.server_model.clone(),
                    language,
                    // Its speakers start over with every phrase, so they only
                    // show where to split it.
                    split_speakers: settings.separate_voices,
                    ..Default::default()
                };
                (None, target)
            }
        };
        let client = TranscriptionClient::new(target)
            .map_err(|error| SessionError::Failed(error.to_string()))?;
        let fingerprinter = if settings.separate_voices {
            self.load_fingerprinter().await
        } else {
            None
        };
        Ok(Session {
            client,
            server,
            fingerprinter,
        })
    }

    /// Subtitles go on without voice numbers when this does not work.
    async fn load_fingerprinter(&self) -> Option<Arc<Mutex<VoiceFingerprinter>>> {
        let runner = VOICE_MODEL.runner(false);
        *lock(&self.voice_error) = None;
        if self.store.missing_bytes(&VOICE_MODEL, runner) > 0 {
            return None;
        }
        let library = self.store.runner_program(runner);
        let model = self.store.model_path(&VOICE_MODEL.model);
        let loaded =
            tokio::task::spawn_blocking(move || VoiceFingerprinter::load(&library, &model)).await;
        let error = match loaded {
            Ok(Ok(fingerprinter)) => return Some(Arc::new(Mutex::new(fingerprinter))),
            Ok(Err(error)) => error.to_string(),
            Err(error) => error.to_string(),
        };
        tracing::warn!(error = %error, "voices cannot be told apart");
        *lock(&self.voice_error) = Some(error);
        None
    }

    /// The number of the voice that said `part` of `phrase`.
    async fn identify_voice(
        &self,
        fingerprinter: &Arc<Mutex<VoiceFingerprinter>>,
        phrase: &Arc<Vec<f32>>,
        part: &SpokenPart,
    ) -> Option<u32> {
        let range = sample_range(part, phrase.len());
        let seconds = range.len() as f32 / VOICE_SAMPLE_RATE as f32;
        if !VoiceBook::worth_checking(seconds) {
            return None;
        }
        let fingerprinter = Arc::clone(fingerprinter);
        let phrase = Arc::clone(phrase);
        let fingerprint = tokio::task::spawn_blocking(move || {
            lock(&fingerprinter).fingerprint(&phrase[range], VOICE_SAMPLE_RATE as u32)
        })
        .await
        .ok()??;
        let place = self.history.place();
        lock(&self.voices).identify(&place, &fingerprint, seconds)
    }

    /// Runs until something goes wrong; the caller drops it when settings
    /// change or VRChat closes.
    async fn session(&self) -> SessionError {
        let Session {
            client,
            mut server,
            fingerprinter,
        } = match self.open_session().await {
            Ok(session) => session,
            Err(error) => return error,
        };
        let stop = Arc::new(AtomicBool::new(false));
        let _stop_recording = StopOnDrop(Arc::clone(&stop));
        let phrases = Arc::new(SpeechQueue::default());
        let local = server.is_some();
        let recorder = tokio::task::spawn_blocking({
            let phrases = Arc::clone(&phrases);
            move || record(&stop, &phrases, local)
        });
        self.set_state(LiveSubtitlesState::Listening, None);

        let (translation_sender, mut translations) = mpsc::channel(TRANSLATION_QUEUE);
        let write = async {
            let mut recognition = Recognition::default();
            loop {
                let (speech, skipped) = phrases.next().await;
                lock(&self.status).skipped_phrases = skipped;
                let request = client.transcribe(&speech.samples, VOICE_SAMPLE_RATE as u32);
                let parts = match recognition.recognize(&speech, request).await {
                    Ok(parts) => parts,
                    Err(error) => {
                        self.set_message(Some(error.to_string()));
                        self.publish(&[]);
                        continue;
                    }
                };
                if !speech.finished {
                    self.show_preview(&parts);
                    continue;
                }
                self.set_message(None);
                let Some((first_id, created_at)) = self.publish(&parts) else {
                    continue;
                };
                let phrase = Arc::new(speech.samples);
                for (index, part) in parts.into_iter().enumerate() {
                    let id = first_id + index as u64;
                    let voice = match &fingerprinter {
                        Some(fingerprinter) => {
                            self.identify_voice(fingerprinter, &phrase, &part).await
                        }
                        None => None,
                    };
                    self.finish_line(id, &part.text, voice, created_at);
                    if lock(&self.settings).settings.translate {
                        let _ = translation_sender.try_send((id, part.text));
                    }
                }
            }
        };
        let translate = async {
            while let Some((id, text)) = translations.recv().await {
                match self.translate(&text).await {
                    Ok(Some(translation)) => self.add_translation(id, translation),
                    Ok(None) => {}
                    Err(error) => self.set_message(Some(format!("Translation: {error}"))),
                }
            }
        };
        let watch_server = async {
            loop {
                tokio::time::sleep(HEALTH_INTERVAL).await;
                if server.as_mut().is_some_and(|server| !server.is_running()) {
                    return;
                }
            }
        };
        tokio::select! {
            ended = recorder => SessionError::Failed(match ended {
                Ok(Ok(())) => "VRChat's sound stopped".into(),
                Ok(Err(error)) => error,
                Err(error) => error.to_string(),
            }),
            () = watch_server => SessionError::Failed("The speech program stopped.".into()),
            () = write => SessionError::Failed("Recording stopped.".into()),
            () = translate => SessionError::Failed("Translation stopped.".into()),
        }
    }

    async fn translate(&self, text: &str) -> std::result::Result<Option<String>, String> {
        let settings = lock(&self.settings).settings.clone();
        let translator = lock(&self.translator).clone();
        let Some(translator) = translator.filter(|_| settings.translate) else {
            return Ok(None);
        };
        let target = settings.translate_to;
        let translation = tokio::time::timeout(
            TRANSLATION_TIMEOUT,
            translator.translate(text.to_string(), target.clone()),
        )
        .await
        .map_err(|_| "no answer in time".to_string())??;
        Ok(useful_translation(
            text,
            translation,
            &target,
            &settings.translate_skip,
        ))
    }
}

fn with_voice(voice: Option<u32>, text: String) -> String {
    match voice {
        Some(voice) => format!("Voice {voice}: {text}"),
        None => text,
    }
}

/// Where `part` is in a phrase of `length` samples.
fn sample_range(part: &SpokenPart, length: usize) -> std::ops::Range<usize> {
    let Some((start, end)) = part.range else {
        return 0..length;
    };
    let sample =
        |seconds: f32| ((seconds.max(0.0) * VOICE_SAMPLE_RATE as f32) as usize).min(length);
    let start = sample(start);
    start..sample(end).max(start)
}

/// Records VRChat and queues its phrases; runs on a blocking thread.
fn record(
    stop: &AtomicBool,
    phrases: &SpeechQueue,
    local: bool,
) -> std::result::Result<(), String> {
    let process_id = vrchat_process_ids()
        .into_iter()
        .next()
        .ok_or("VRChat is not running")?;
    let mut segmenter = PhraseSegmenter::new(local);
    capture_process_voice(
        process_id,
        &|| stop.load(Ordering::Acquire),
        &mut |samples| {
            for phrase in segmenter.push(samples) {
                phrases.push(phrase);
            }
            if let Some(preview) = segmenter.take_preview() {
                phrases.push(preview);
            }
        },
    )
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn translation(text: &str, source: Option<&str>) -> SubtitleTranslation {
        SubtitleTranslation {
            text: text.into(),
            source_language: source.map(Into::into),
        }
    }

    #[test]
    fn one_live_line_is_revised_then_replaced_in_both_views() {
        let mut lines = SubtitleLines::default();
        let until = Instant::now() + Duration::from_secs(6);
        let finished = |id, text: &str| SubtitleLine {
            id,
            created_at: 1,
            text: text.into(),
            translation: String::new(),
            voice: Some(2),
            hud_until: until,
            saved_id: Some(id as i64),
        };
        lines.finish(finished(1, "first"));
        lines.finish(finished(2, "second"));
        lines.finish(finished(3, "third"));
        lines.update_preview("how".into(), until);
        lines.update_preview("how are".into(), until);
        assert_eq!(lines.finished.len(), 3);
        let preview = lines.preview.as_ref().unwrap();
        assert!(preview.voice.is_none() && preview.saved_id.is_none());
        assert_eq!(lines.visible(MAX_LOG_LINES).count(), 4);
        assert_eq!(
            lines
                .visible(MAX_HUD_LINES)
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            ["second", "third", "how are"]
        );
        lines.finish(finished(4, "How are you?"));
        assert!(lines.preview.is_none());
        assert_eq!(lines.visible(MAX_LOG_LINES).count(), 4);
        assert_eq!(
            lines.visible(MAX_HUD_LINES).last().unwrap().text,
            "How are you?"
        );
    }

    #[test]
    fn translations_the_reader_does_not_need_are_dropped() {
        let skip = vec!["de".to_string()];
        let useful = |translated| useful_translation("Hello", translated, "en-US", &skip);
        assert_eq!(useful(translation("hello ", None)), None);
        assert_eq!(useful(translation("", Some("fr"))), None);
        assert_eq!(useful(translation("Hi", Some("EN"))), None);
        assert_eq!(useful(translation("Hi", Some("de-AT"))), None);
        assert_eq!(useful(translation("Hi", Some("fr"))).as_deref(), Some("Hi"));
        assert_eq!(useful(translation("Hi", None)).as_deref(), Some("Hi"));
    }

    #[test]
    fn only_engine_changes_restart_a_session() {
        let current = StoredSettings::default();
        let mut next = current.clone();
        next.settings.hud_seconds = 12;
        next.settings.translate = true;
        assert!(!needs_restart(&current, &next));
        next.settings.language = "ja".into();
        assert!(needs_restart(&current, &next));
        let mut next = current.clone();
        next.settings.separate_voices = true;
        assert!(needs_restart(&current, &next));
    }

    #[test]
    fn only_what_is_turned_on_can_be_downloaded() {
        let ids = |settings: &LiveSubtitlesSettings| {
            models_in_use(settings)
                .map(|model| model.id)
                .collect::<Vec<_>>()
        };
        let mut settings = LiveSubtitlesSettings {
            separate_voices: true,
            ..Default::default()
        };
        assert!(ids(&settings).is_empty());
        settings.enabled = true;
        assert_eq!(ids(&settings), [&settings.download_model, VOICE_MODEL.id]);
        settings.engine = SubtitleEngine::Server;
        assert_eq!(ids(&settings), [VOICE_MODEL.id]);
        settings.separate_voices = false;
        assert!(ids(&settings).is_empty());
    }

    #[test]
    fn parts_never_reach_outside_their_phrase() {
        let part = |range| SpokenPart {
            text: String::new(),
            range,
        };
        let second = VOICE_SAMPLE_RATE;
        assert_eq!(sample_range(&part(None), second), 0..second);
        assert_eq!(
            sample_range(&part(Some((0.5, 9.0))), second),
            second / 2..second
        );
        assert_eq!(
            sample_range(&part(Some((3.0, 2.0))), second),
            second..second
        );
    }
}
