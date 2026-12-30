//! Saved subtitles: which lines are kept, for how long, and reading them back.
//!
//! They live in their own database file on this PC. Never add them to History
//! Sync or Settings Sync.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use vrcx_0_application_core::{Error, Result, RuntimeAuthScope};
use vrcx_0_application_realtime::RealtimeHostRuntime;
use vrcx_0_core::location::parse_location;
pub use vrcx_0_persistence::subtitle_log::SubtitleLogPage;
use vrcx_0_persistence::subtitle_log::{
    SubtitleLogStore, SubtitleRetention, SubtitleScene, SubtitleScenePerson, SUBTITLE_LOG_DB_FILE,
};

use super::lock;
use super::settings::{SubtitleHistoryRuleKind, SubtitleHistorySettings};
use crate::safety::{InstanceRoster, SafetyRuntime};

pub(super) const PRUNE_INTERVAL: Duration = Duration::from_secs(10 * 60);
const PAGE_LINES: u32 = 100;

struct Sources {
    safety: Arc<SafetyRuntime>,
    auth: RuntimeAuthScope,
    realtime: Weak<RealtimeHostRuntime>,
}

#[derive(Default)]
struct State {
    store: Option<SubtitleLogStore>,
    /// Lines of `counted_for`, so the settings page can ask every second.
    count: Option<u32>,
    counted_for: String,
    error: Option<String>,
}

pub(super) struct SubtitleHistory {
    path: PathBuf,
    sources: Mutex<Option<Sources>>,
    state: Mutex<State>,
}

impl SubtitleHistory {
    pub(super) fn new(data_dir: &Path) -> Self {
        Self {
            path: data_dir.join(SUBTITLE_LOG_DB_FILE),
            sources: Mutex::new(None),
            state: Mutex::default(),
        }
    }

    pub(super) fn attach(
        &self,
        safety: Arc<SafetyRuntime>,
        auth: RuntimeAuthScope,
        realtime: Weak<RealtimeHostRuntime>,
    ) {
        *lock(&self.sources) = Some(Sources {
            safety,
            auth,
            realtime,
        });
    }

    /// The signed-in account; lines are only saved and shown for it.
    fn owner(&self) -> Option<String> {
        let snapshot = lock(&self.sources).as_ref()?.auth.snapshot();
        (snapshot.active && !snapshot.current_user_id.is_empty())
            .then_some(snapshot.current_user_id)
    }

    /// `None` when it is not known where the user is, because no rule could be
    /// checked then.
    fn scene(&self) -> Option<SubtitleScene> {
        let owner_user_id = self.owner()?;
        let sources = lock(&self.sources);
        let sources = sources.as_ref()?;
        let InstanceRoster {
            location,
            world_name,
            players,
        } = sources.safety.instance_roster()?;
        let parsed = parse_location(&location);
        if !parsed.is_real_instance {
            return None;
        }
        let realtime = sources.realtime.upgrade();
        let people = players
            .into_iter()
            .filter(|player| player.user_id != owner_user_id)
            .map(|player| SubtitleScenePerson {
                friend: realtime
                    .as_ref()
                    .is_some_and(|realtime| realtime.is_current_friend(&player.user_id)),
                user_id: player.user_id,
                display_name: player.display_name,
                watched: player.watched,
            })
            .collect();
        Some(SubtitleScene {
            owner_user_id,
            location,
            world_id: parsed.world_id,
            world_name,
            group_id: parsed.group_id.unwrap_or_default(),
            access: parsed.access_type,
            people,
        })
    }

    /// The current instance, or empty when it is not known.
    pub(super) fn place(&self) -> String {
        lock(&self.sources)
            .as_ref()
            .and_then(|sources| sources.safety.instance_roster())
            .map(|roster| roster.location)
            .unwrap_or_default()
    }

    fn retention(&self, settings: &SubtitleHistorySettings) -> Option<SubtitleRetention> {
        let uses_watchlist = settings
            .rules
            .iter()
            .any(|rule| rule.kind == SubtitleHistoryRuleKind::WatchedGroups);
        if !uses_watchlist {
            return Some(settings.retention(&[]));
        }
        // Without the watchlist nothing may be decided: a missing group could
        // be the reason to keep a line, or the reason not to.
        let sources = lock(&self.sources);
        let watched: Vec<String> = sources
            .as_ref()?
            .safety
            .settings()
            .groups
            .into_iter()
            .filter(|entry| entry.enabled)
            .map(|entry| entry.id)
            .collect();
        Some(settings.retention(&watched))
    }

    /// Runs `apply` on the saved lines. `create` makes the file when there is
    /// none yet; otherwise `None` is returned.
    fn with_store<T>(
        &self,
        create: bool,
        apply: impl FnOnce(&mut SubtitleLogStore) -> vrcx_0_persistence::Result<T>,
    ) -> Result<Option<T>> {
        let mut state = lock(&self.state);
        if state.store.is_none() && !create && !self.path.is_file() {
            return Ok(None);
        }
        let result = match state.store.take() {
            Some(store) => Ok(store),
            None => SubtitleLogStore::open(&self.path),
        }
        .and_then(|mut store| {
            let result = apply(&mut store);
            state.store = Some(store);
            result
        });
        match result {
            Ok(value) => {
                state.error = None;
                Ok(Some(value))
            }
            Err(error) => {
                let message = error.to_string();
                state.error = Some(message.clone());
                Err(Error::Custom(message))
            }
        }
    }

    fn forget_count(&self) {
        lock(&self.state).count = None;
    }

    /// Saves a line when saving is on and the rules allow it. A failure is
    /// kept for the settings page; subtitles go on without it.
    pub(super) fn save(
        &self,
        settings: &SubtitleHistorySettings,
        text: &str,
        voice: Option<u32>,
        created_at: i64,
    ) -> Option<i64> {
        if !settings.enabled {
            return None;
        }
        let retention = self.retention(settings)?;
        let scene = self.scene()?;
        let saved = self
            .with_store(true, |store| {
                store.add_line(&scene, text, voice, created_at, &retention)
            })
            .unwrap_or_else(|error| {
                tracing::warn!(error = %error, "a subtitle could not be saved");
                None
            })
            .flatten();
        if saved.is_some() {
            self.forget_count();
        }
        saved
    }

    pub(super) fn save_translation(&self, line_id: i64, translation: &str) {
        let saved = self.with_store(false, |store| store.set_translation(line_id, translation));
        if let Err(error) = saved {
            tracing::warn!(error = %error, "a subtitle translation could not be saved");
        }
    }

    /// Deletes lines that have run out, also while saving is off.
    pub(super) fn prune(&self, settings: &SubtitleHistorySettings, now: i64) {
        let Some(retention) = self.retention(settings) else {
            return;
        };
        match self.with_store(false, |store| store.prune(&retention, now)) {
            Ok(deleted) => {
                if deleted.unwrap_or_default() > 0 {
                    self.forget_count();
                }
            }
            Err(error) => {
                tracing::warn!(error = %error, "old subtitles could not be deleted");
            }
        }
    }

    pub(super) fn page(&self, search: &str, before_id: Option<i64>) -> Result<SubtitleLogPage> {
        let Some(owner) = self.owner() else {
            return Ok(SubtitleLogPage::default());
        };
        Ok(self
            .with_store(false, |store| {
                store.page(&owner, search, before_id, PAGE_LINES)
            })?
            .unwrap_or_default())
    }

    pub(super) fn delete(&self, line_id: i64) -> Result<()> {
        if let Some(owner) = self.owner() {
            self.with_store(false, |store| store.delete_line(&owner, line_id))?;
            self.forget_count();
        }
        Ok(())
    }

    pub(super) fn clear(&self) -> Result<()> {
        if let Some(owner) = self.owner() {
            self.with_store(false, |store| store.clear(&owner))?;
            self.forget_count();
        }
        Ok(())
    }

    pub(super) fn count(&self) -> u32 {
        let Some(owner) = self.owner() else {
            return 0;
        };
        {
            let state = lock(&self.state);
            if let Some(count) = state.count.filter(|_| state.counted_for == owner) {
                return count;
            }
        }
        let count = self
            .with_store(false, |store| store.count(&owner))
            .ok()
            .flatten()
            .unwrap_or_default();
        let mut state = lock(&self.state);
        state.count = Some(count);
        state.counted_for = owner;
        count
    }

    pub(super) fn error(&self) -> Option<String> {
        lock(&self.state).error.clone()
    }
}
