use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use vrcx_0_application_core::RuntimeOperationStatus;

use async_trait::async_trait;
use serde::Serialize;
use tauri::{Emitter, Manager, Url};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::{Update, UpdaterExt};
use vrcx_0_application::auth::AuthenticatedRuntimePhaseSnapshot;
use vrcx_0_application_core::RuntimeEventSink;
use vrcx_0_application_core::{format_runtime_output_event, RuntimeOutputLevel, RuntimeOutputMode};
use vrcx_0_application_core::{
    BackendRuntimeMode, BackendRuntimePhase, BackendRuntimeTelemetry, BackendRuntimeTelemetryKind,
    RuntimeVrchatAuthFailurePayload,
};
use vrcx_0_application_core::{
    Error as ApplicationError, Result as ApplicationResult, UpdaterCheckRequest,
    UpdaterDownloadOutcome, UpdaterDownloadProgress, UpdaterInstallHandle, UpdaterMetadata,
    UpdaterPort, UpdaterProgressCallback,
};
use vrcx_0_application_core::{
    RuntimeTask, RuntimeTaskExecutor, RuntimeTaskHandle, TaskJoinFuture, TokioTaskHandle,
};
use vrcx_0_contracts::RuntimeEventPayload;
use vrcx_0_core::{proxy::with_remote_dns, realtime::RealtimeWsStatusPayload};
use vrcx_0_runtime_host_desktop::notification::{DesktopNotificationAction, DesktopNotifier};
use vrcx_0_runtime_host_desktop::RuntimeHostActions;

use crate::state::AppState;

use super::notification::{
    handle_runtime_auth_failure_notification, handle_runtime_auth_failure_recovery,
};

#[derive(Clone)]
struct TauriRuntimeEventSink {
    app_handle: tauri::AppHandle,
}

impl TauriRuntimeEventSink {
    fn new(app_handle: tauri::AppHandle) -> Self {
        Self { app_handle }
    }
}

impl RuntimeEventSink for TauriRuntimeEventSink {
    fn emit(&self, event: &str, payload: serde_json::Value) {
        log_gui_background_runtime_info(&self.app_handle, event, &payload);
        emit_to_main_window_if_visible(&self.app_handle, event, payload);
    }
}

#[derive(Clone)]
pub(super) struct TauriDesktopNotifier {
    app_handle: tauri::AppHandle,
}

impl TauriDesktopNotifier {
    pub(super) fn new(app_handle: tauri::AppHandle) -> Self {
        Self { app_handle }
    }
}

impl DesktopNotifier for TauriDesktopNotifier {
    fn show(
        &self,
        title: &str,
        body: Option<&str>,
        image: Option<&str>,
        play_sound: bool,
        attention: bool,
        action: Option<&DesktopNotificationAction>,
    ) -> Result<(), String> {
        if attention {
            if let Some(window) = self.app_handle.get_webview_window("main") {
                if let Err(error) =
                    window.request_user_attention(Some(tauri::UserAttentionType::Informational))
                {
                    tracing::debug!("[Desktop] taskbar flash failed: {error}");
                }
            }
        }

        #[cfg(windows)]
        if let Some(action) = action {
            return show_actionable_windows_notification(
                &self.app_handle,
                title,
                body,
                image,
                play_sound,
                attention,
                action.clone(),
            );
        }

        #[cfg(not(windows))]
        let _ = action;
        let mut notification = self.app_handle.notification().builder();
        notification = notification.title(title);
        if let Some(body) = body {
            notification = notification.body(body);
        }
        if let Some(icon) = image.filter(|value| !value.trim().is_empty()) {
            notification = notification.icon(icon);
        }
        if play_sound {
            use crate::commands::host::window::{
                default_desktop_notification_sound, queue_ready_notification_sound,
            };
            notification = notification.sound(if attention {
                queue_ready_notification_sound()
            } else {
                default_desktop_notification_sound()
            });
        }
        notification
            .show()
            .map_err(|error| format!("notification: {error}"))
    }
}

#[cfg(windows)]
fn show_actionable_windows_notification(
    app: &tauri::AppHandle,
    title: &str,
    body: Option<&str>,
    image: Option<&str>,
    play_sound: bool,
    attention: bool,
    action: DesktopNotificationAction,
) -> Result<(), String> {
    use tauri_winrt_notification::{IconCrop, Sound, Toast};

    let app_id = windows_notification_app_id(app)?;
    let app_handle = app.clone();
    let mut notification = Toast::new(&app_id)
        .title(title)
        .sound(play_sound.then_some(if attention {
            Sound::Reminder
        } else {
            Sound::Default
        }))
        .on_activated(move |_| {
            crate::desktop_notification_activation::queue_desktop_notification_activation(
                &app_handle,
                action.clone(),
            );
            Ok(())
        });
    if let Some(body) = body {
        notification = notification.text2(body);
    }
    if let Some(image) = image.filter(|value| !value.trim().is_empty()) {
        notification = notification.icon(std::path::Path::new(image), IconCrop::Circular, "");
    }
    notification
        .show()
        .map_err(|error| format!("notification: {error}"))
}

#[cfg(windows)]
fn windows_notification_app_id(app: &tauri::AppHandle) -> Result<String, String> {
    use tauri_winrt_notification::Toast;

    let executable = tauri::utils::platform::current_exe()
        .map_err(|error| format!("notification executable: {error}"))?;
    let executable_directory = executable
        .parent()
        .ok_or_else(|| "notification executable directory is unavailable".to_string())?
        .display()
        .to_string()
        .to_ascii_lowercase();
    if executable_directory.ends_with("\\target\\debug")
        || executable_directory.ends_with("\\target\\release")
    {
        return Ok(Toast::POWERSHELL_APP_ID.to_string());
    }
    Ok(app.config().identifier.clone())
}

fn emit_to_main_window_if_visible<S>(app_handle: &tauri::AppHandle, event: &str, payload: S) -> bool
where
    S: Serialize + Clone,
{
    if is_gui_background_runtime_hidden(app_handle) {
        return false;
    }
    let Some(window) = app_handle.get_webview_window("main") else {
        return false;
    };
    if window.is_visible().is_err() {
        return false;
    }
    match window.emit(event, payload) {
        Ok(()) => true,
        Err(error) => {
            tracing::debug!(error = %error, event, "skipped frontend event emit");
            false
        }
    }
}

fn is_gui_background_runtime_hidden(app_handle: &tauri::AppHandle) -> bool {
    let Some(state) = app_handle.try_state::<AppState>() else {
        return false;
    };
    let snapshot = state.runtime_host().backend_runtime_snapshot();
    snapshot.mode == BackendRuntimeMode::Background
        && snapshot.phase == BackendRuntimePhase::Running
}

fn log_gui_background_runtime_info(
    app_handle: &tauri::AppHandle,
    event: &str,
    payload: &serde_json::Value,
) {
    if event == RealtimeWsStatusPayload::EVENT_NAME {
        let Some(state) = app_handle.try_state::<AppState>() else {
            return;
        };
        let snapshot = state.runtime_host().backend_runtime_snapshot();
        if snapshot.mode != BackendRuntimeMode::Background
            || snapshot.phase != BackendRuntimePhase::Running
        {
            return;
        }
        log_runtime_output_event(RuntimeOutputMode::Background, event, payload);
        return;
    }

    if event != BackendRuntimeTelemetry::EVENT_NAME {
        return;
    }
    let Some(telemetry) = serde_json::from_value::<BackendRuntimeTelemetry>(payload.clone()).ok()
    else {
        return;
    };

    if telemetry.kind == BackendRuntimeTelemetryKind::RuntimeStopped {
        if telemetry.snapshot.mode == BackendRuntimeMode::Background {
            log_runtime_output_event(RuntimeOutputMode::Background, event, payload);
        }
        return;
    }
    let Some(state) = app_handle.try_state::<AppState>() else {
        return;
    };
    let current_snapshot = state.runtime_host().backend_runtime_snapshot();
    if current_snapshot.mode != BackendRuntimeMode::Background
        || !matches!(
            current_snapshot.phase,
            BackendRuntimePhase::Starting
                | BackendRuntimePhase::Authenticating
                | BackendRuntimePhase::Running
        )
    {
        return;
    }
    if telemetry.snapshot.mode != BackendRuntimeMode::Background
        || !is_background_runtime_info_phase(telemetry.snapshot.phase)
    {
        return;
    }

    log_runtime_output_event(RuntimeOutputMode::Background, event, payload);
}

fn is_background_runtime_info_phase(phase: BackendRuntimePhase) -> bool {
    matches!(
        phase,
        BackendRuntimePhase::Starting
            | BackendRuntimePhase::Authenticating
            | BackendRuntimePhase::Running
    )
}

fn log_runtime_output_event(mode: RuntimeOutputMode, event: &str, payload: &serde_json::Value) {
    let Some(line) = format_runtime_output_event(mode, event, payload) else {
        return;
    };
    match line.level {
        RuntimeOutputLevel::Info => tracing::info!("{}", line.message),
        RuntimeOutputLevel::Warn => tracing::warn!("{}", line.message),
        RuntimeOutputLevel::Error => tracing::error!("{}", line.message),
    }
}

#[derive(Clone)]
struct TauriRuntimeHostActions {
    app_handle: tauri::AppHandle,
}

impl TauriRuntimeHostActions {
    fn new(app_handle: tauri::AppHandle) -> Self {
        Self { app_handle }
    }
}

impl RuntimeHostActions for TauriRuntimeHostActions {
    fn focus_main_window(&self) {
        if let Some(window) = self.app_handle.get_webview_window("main") {
            let _ = window.set_focus();
        }
    }

    fn set_tray_icon_notification(&self, notify: bool) {
        crate::commands::host::window::set_tray_icon_notification(&self.app_handle, notify);
    }

    fn vrchat_auth_failed(&self, failure: &RuntimeVrchatAuthFailurePayload) {
        handle_runtime_auth_failure_recovery(&self.app_handle, failure);
        handle_runtime_auth_failure_notification(&self.app_handle, failure);
    }

    fn refresh_tray_menu(&self) {
        if let Some(state) = self.app_handle.try_state::<AppState>() {
            if let Err(error) = super::refresh_tray_menu(&self.app_handle, &state) {
                tracing::warn!(error = %error, "failed to refresh tray menu");
            }
        }
    }

    #[cfg(windows)]
    fn open_activity_target(&self, action: DesktopNotificationAction) {
        crate::desktop_notification_activation::queue_desktop_notification_activation(
            &self.app_handle,
            action,
        );
    }
}

#[derive(Clone)]
pub(super) struct TauriRuntimeTaskExecutor;

fn block_on_task_join(future: TaskJoinFuture<'_>) -> Option<bool> {
    block_on_runtime_task(future)
}

pub(crate) fn block_on_runtime_task<F>(future: F) -> Option<F::Output>
where
    F: std::future::Future,
{
    match tokio::runtime::Handle::try_current() {
        Ok(handle) if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
            Some(tokio::task::block_in_place(|| handle.block_on(future)))
        }
        Ok(_) => None,
        Err(_) => Some(tauri::async_runtime::block_on(future)),
    }
}

impl RuntimeTaskExecutor for TauriRuntimeTaskExecutor {
    fn spawn(&self, task: RuntimeTask) -> Box<dyn RuntimeTaskHandle> {
        Box::new(TokioTaskHandle::new(
            tauri::async_runtime::handle().inner().spawn(task),
            block_on_task_join,
        ))
    }
}

pub(super) fn observe_tray_realtime_phase(app: &tauri::AppHandle, state: &AppState) {
    let tray_app = app.clone();
    state
        .runtime_host()
        .add_authenticated_runtime_phase_observer(Arc::new(
            move |snapshot: &AuthenticatedRuntimePhaseSnapshot| {
                crate::commands::host::window::set_tray_realtime_interrupted(
                    &tray_app,
                    snapshot.realtime_interrupted(),
                );
            },
        ));
}

pub(super) fn start_host_services(app: &tauri::AppHandle, state: &AppState) {
    state
        .runtime_host()
        .set_runtime_event_sink(TauriRuntimeEventSink::new(app.clone()));
    state
        .runtime_host()
        .set_runtime_host_actions(TauriRuntimeHostActions::new(app.clone()));
    state.runtime_host().start_data_services();
    state.runtime_host().start_game_services();
    state.runtime_host().start_desktop_services();
    crate::commands::application::remote_sync::start_background_sync(app);
}

/// How long a manifest found by a check is reused when that update is then
/// downloaded, so "Download" right after a check does not fetch it again.
const CHECKED_UPDATE_TTL: Duration = Duration::from_secs(10 * 60);

type CheckedUpdate = Option<(String, std::time::Instant, Update)>;

#[derive(Clone)]
pub struct TauriUpdaterPort {
    app_handle: tauri::AppHandle,
    checked: Arc<std::sync::Mutex<CheckedUpdate>>,
}

fn checked_update_key(request: &UpdaterCheckRequest) -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}",
        request.manifest_url,
        request.target,
        request.current_version,
        request.expected_version,
        request.allow_downgrades,
        request.proxy.as_deref().unwrap_or_default()
    )
}

impl TauriUpdaterPort {
    pub fn new(app_handle: tauri::AppHandle) -> Self {
        match update_cache_dir(&app_handle) {
            Ok(cache_dir) => {
                cleanup_update_cache_dir(&cache_dir, &app_handle.package_info().version)
            }
            Err(error) => tracing::warn!(
                error = %error,
                "failed to resolve update cache directory during startup cleanup"
            ),
        }
        Self {
            app_handle,
            checked: Arc::default(),
        }
    }

    fn remember_checked(&self, request: &UpdaterCheckRequest, update: Option<&Update>) {
        let mut checked = self
            .checked
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        *checked = update.map(|update| {
            (
                checked_update_key(request),
                std::time::Instant::now(),
                update.clone(),
            )
        });
    }

    fn take_checked(&self, request: &UpdaterCheckRequest) -> Option<Update> {
        let mut checked = self
            .checked
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        match checked.take() {
            Some((key, found_at, update))
                if key == checked_update_key(request)
                    && found_at.elapsed() < CHECKED_UPDATE_TTL =>
            {
                Some(update)
            }
            _ => None,
        }
    }
}

const UPDATER_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const UPDATER_READ_TIMEOUT: Duration = Duration::from_secs(30);
const UPDATE_ARTIFACT_PREFIX: &str = "vrcx-update-";
const UPDATE_ARTIFACT_SUFFIX: &str = ".bin";

struct TauriPendingUpdate {
    update: Update,
    artifact_path: PathBuf,
}

fn update_cache_dir(app_handle: &tauri::AppHandle) -> ApplicationResult<PathBuf> {
    app_handle
        .path()
        .app_cache_dir()
        .map(|path| path.join("updates"))
        .map_err(|error| {
            ApplicationError::Custom(format!("Failed to resolve update cache directory: {error}"))
        })
}

fn update_artifact_path(cache_dir: &Path, version: &str) -> PathBuf {
    let safe_version: String = version
        .chars()
        .take(128)
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let safe_version = if safe_version.is_empty() {
        "unknown"
    } else {
        &safe_version
    };
    cache_dir.join(format!(
        "{UPDATE_ARTIFACT_PREFIX}{safe_version}{UPDATE_ARTIFACT_SUFFIX}"
    ))
}

fn cached_artifact_version(path: &Path) -> Option<semver::Version> {
    let name = path.file_name()?.to_str()?;
    let version = name
        .strip_prefix(UPDATE_ARTIFACT_PREFIX)?
        .strip_suffix(UPDATE_ARTIFACT_SUFFIX)?;
    semver::Version::parse(version).ok()
}

fn remove_cache_entry(path: &Path) {
    let result = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };
    if let Err(error) = result {
        if error.kind() != ErrorKind::NotFound {
            tracing::warn!(
                path = %path.display(),
                error = %error,
                "failed to remove cached update entry"
            );
        }
    }
}

fn remove_cache_entries_except(cache_dir: &Path, keep: impl Fn(&Path) -> bool) {
    let entries = match fs::read_dir(cache_dir) {
        Ok(entries) => entries,
        Err(error) => {
            if error.kind() != ErrorKind::NotFound {
                tracing::warn!(
                    path = %cache_dir.display(),
                    error = %error,
                    "failed to read update cache directory"
                );
            }
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !keep(&path) {
            remove_cache_entry(&path);
        }
    }
}

fn cleanup_update_cache_dir(cache_dir: &Path, current_version: &semver::Version) {
    remove_cache_entries_except(cache_dir, |path| {
        path.is_file()
            && cached_artifact_version(path).is_some_and(|version| &version > current_version)
    });
}

async fn read_cached_update_artifact(update: &Update, artifact_path: &Path) -> bool {
    let Ok(bytes) = tokio::fs::read(artifact_path).await else {
        return false;
    };
    match update.verify(&bytes) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(
                path = %artifact_path.display(),
                error = %error,
                "discarding cached update artifact that failed verification"
            );
            remove_cache_entry(artifact_path);
            false
        }
    }
}

async fn persist_update_artifact(artifact_path: &Path, bytes: &[u8]) -> ApplicationResult<()> {
    let partial_path = artifact_path.with_extension("part");
    let written = match tokio::fs::write(&partial_path, bytes).await {
        Ok(()) => tokio::fs::rename(&partial_path, artifact_path).await,
        Err(error) => Err(error),
    };
    written.map_err(|error| {
        remove_cache_entry(&partial_path);
        ApplicationError::Custom(format!(
            "Failed to persist downloaded update artifact: {error}"
        ))
    })
}

async fn read_verified_update_artifact(
    update: &Update,
    artifact_path: &Path,
) -> ApplicationResult<Vec<u8>> {
    let bytes = tokio::fs::read(artifact_path).await.map_err(|error| {
        ApplicationError::UpdateArtifactInvalid(format!(
            "cached update file could not be read: {error}"
        ))
    })?;
    if let Err(error) = update.verify(&bytes) {
        remove_cache_entry(artifact_path);
        return Err(ApplicationError::UpdateArtifactInvalid(format!(
            "cached update file failed signature verification: {error}"
        )));
    }
    Ok(bytes)
}

fn updater_metadata_from(update: &Update) -> UpdaterMetadata {
    UpdaterMetadata {
        current_version: update.current_version.clone(),
        version: update.version.clone(),
        date: update
            .raw_json
            .get("pub_date")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        body: update.body.clone(),
    }
}

fn is_update_transport_error(error: &tauri_plugin_updater::Error) -> bool {
    matches!(error, tauri_plugin_updater::Error::Reqwest(error)
        if error.is_request() || error.is_body() || error.is_decode() || error.is_timeout())
}

async fn find_update(
    app_handle: &tauri::AppHandle,
    request: &UpdaterCheckRequest,
) -> ApplicationResult<Option<Update>> {
    let endpoint = vrcx_0_host_desktop::updater_policy::validate_update_request(
        &request.manifest_url,
        &request.target,
    )
    .map_err(|error| ApplicationError::Custom(error.to_string()))?;
    let current_version = semver::Version::parse(&request.current_version).map_err(|error| {
        ApplicationError::Custom(format!("Invalid current update version: {error}"))
    })?;
    let expected_version = semver::Version::parse(&request.expected_version).map_err(|error| {
        ApplicationError::Custom(format!("Invalid expected update version: {error}"))
    })?;
    vrcx_0_host_desktop::updater_policy::validate_update_version(&request.expected_version)
        .map_err(|error| ApplicationError::Custom(error.to_string()))?;
    if !request.allow_downgrades && expected_version <= current_version {
        return Err(ApplicationError::Custom(
            "Expected update version must be newer than the current version.".into(),
        ));
    }
    let expected_manifest_version = expected_version.clone();
    let exit_app_handle = app_handle.clone();
    let mut builder = app_handle
        .updater_builder()
        .on_before_exit(move || {
            crate::commands::host::window::stop_runtime_services(&exit_app_handle);
            exit_app_handle.cleanup_before_exit();
        })
        .endpoints(vec![endpoint])
        .map_err(|error| {
            ApplicationError::Custom(format!("Failed to configure update endpoint: {error}"))
        })?
        .target(request.target.clone())
        .version_comparator(move |_native_version, release| {
            release.version == expected_manifest_version
        })
        .configure_client(|client| {
            client
                .connect_timeout(UPDATER_CONNECT_TIMEOUT)
                .read_timeout(UPDATER_READ_TIMEOUT)
        });

    if let Some(proxy_url) = request
        .proxy
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        let proxy: Url = with_remote_dns(proxy_url).parse().map_err(|error| {
            ApplicationError::Custom(format!("Invalid update proxy URL: {error}"))
        })?;
        builder = builder.proxy(proxy);
    }

    let updater = builder.build().map_err(|error| {
        ApplicationError::Custom(format!("Failed to initialize updater: {error}"))
    })?;
    let mut attempt = 1;
    loop {
        match updater.check().await {
            Err(error)
                if attempt < UPDATE_CHECK_ATTEMPTS && is_retryable_update_check_error(&error) =>
            {
                tracing::warn!(attempt, error = %error, "Update check failed; retrying");
                tokio::time::sleep(UPDATE_CHECK_RETRY_DELAY * attempt).await;
                attempt += 1;
            }
            result => {
                return result.map_err(|error| {
                    ApplicationError::Custom(format!("Failed to check for updates: {error}"))
                })
            }
        }
    }
}

const UPDATE_CHECK_ATTEMPTS: u32 = 3;
const UPDATE_CHECK_RETRY_DELAY: std::time::Duration = std::time::Duration::from_secs(2);

// GitHub's release downloads answer 5xx now and then, which the updater
// reports as a missing release JSON.
fn is_retryable_update_check_error(error: &tauri_plugin_updater::Error) -> bool {
    matches!(error, tauri_plugin_updater::Error::ReleaseNotFound)
        || is_update_transport_error(error)
}

#[async_trait]
impl UpdaterPort for TauriUpdaterPort {
    async fn check(
        &self,
        request: UpdaterCheckRequest,
    ) -> ApplicationResult<Option<UpdaterMetadata>> {
        let update = find_update(&self.app_handle, &request).await?;
        self.remember_checked(&request, update.as_ref());
        Ok(update.as_ref().map(updater_metadata_from))
    }

    async fn download(
        &self,
        request: UpdaterCheckRequest,
        on_progress: UpdaterProgressCallback,
    ) -> ApplicationResult<UpdaterDownloadOutcome> {
        let mut retried = false;
        let mut checked = self.take_checked(&request);
        let (update, bytes) = loop {
            let found = match checked.take() {
                Some(update) => Some(update),
                None => find_update(&self.app_handle, &request).await?,
            };
            let Some(update) = found else {
                return Err(ApplicationError::Custom(
                    "No installable update was found.".into(),
                ));
            };
            let cache_dir = update_cache_dir(&self.app_handle)?;
            let artifact_path = update_artifact_path(&cache_dir, &update.version);
            if read_cached_update_artifact(&update, &artifact_path).await {
                on_progress(UpdaterDownloadProgress::Finished);
                return Ok(UpdaterDownloadOutcome {
                    metadata: updater_metadata_from(&update),
                    handle: UpdaterInstallHandle(Box::new(TauriPendingUpdate {
                        update,
                        artifact_path,
                    })),
                });
            }
            let mut first_chunk = true;
            let progress_started = on_progress.clone();
            let progress_finished = on_progress.clone();
            let result = update
                .download(
                    move |chunk_length, content_length| {
                        if first_chunk {
                            first_chunk = false;
                            progress_started(UpdaterDownloadProgress::Started { content_length });
                        }
                        progress_started(UpdaterDownloadProgress::Progress { chunk_length });
                    },
                    move || {
                        progress_finished(UpdaterDownloadProgress::Finished);
                    },
                )
                .await;
            match result {
                Ok(bytes) => break (update, bytes),
                Err(error)
                    if cfg!(target_os = "linux")
                        && !retried
                        && is_update_transport_error(&error) =>
                {
                    tracing::warn!(error = %error, "update transport failed; retrying");
                    retried = true;
                    on_progress(UpdaterDownloadProgress::Started {
                        content_length: None,
                    });
                }
                Err(error) => {
                    return Err(ApplicationError::Custom(format!(
                        "Failed to download update: {error}"
                    )));
                }
            }
        };
        let metadata = updater_metadata_from(&update);
        let cache_dir = update_cache_dir(&self.app_handle)?;
        let artifact_path = update_artifact_path(&cache_dir, &update.version);
        tokio::fs::create_dir_all(&cache_dir)
            .await
            .map_err(|error| {
                ApplicationError::Custom(format!(
                    "Failed to create update cache directory: {error}"
                ))
            })?;
        persist_update_artifact(&artifact_path, &bytes).await?;
        drop(bytes);
        remove_cache_entries_except(&cache_dir, |path| path == artifact_path);

        Ok(UpdaterDownloadOutcome {
            metadata,
            handle: UpdaterInstallHandle(Box::new(TauriPendingUpdate {
                update,
                artifact_path,
            })),
        })
    }

    async fn install(&self, handle: UpdaterInstallHandle) -> ApplicationResult<()> {
        let pending = handle
            .0
            .downcast::<TauriPendingUpdate>()
            .map_err(|_| ApplicationError::Custom("Invalid pending update handle.".into()))?;
        vrcx_0_host_desktop::updater_policy::validate_update_version(&pending.update.version)
            .map_err(|error| ApplicationError::Custom(error.to_string()))?;
        let bytes = read_verified_update_artifact(&pending.update, &pending.artifact_path).await?;
        pending.update.install(bytes).map_err(|error| {
            ApplicationError::Custom(format!("Failed to install pending update: {error}"))
        })
    }
}

pub(super) fn start_mcp_server_if_enabled(app: &tauri::AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        match state.mcp_controller().start_from_config().await {
            Ok(status) => {
                if matches!(status.state, vrcx_0_mcp::McpServerState::Running) {
                    state.runtime_host().record_sync(
                        "mcpServer",
                        RuntimeOperationStatus::Running,
                        format!(
                            "MCP server listening on port {}.",
                            status.port.unwrap_or_default()
                        ),
                        0,
                    );
                }
            }
            Err(error) => {
                state
                    .runtime_host()
                    .record_sync_failure("mcpServer", error.to_string());
            }
        }
    });
}

#[cfg(test)]
mod updater_artifact_tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn missing_release_json_is_retried_but_bad_signatures_are_not() {
        assert!(is_retryable_update_check_error(
            &tauri_plugin_updater::Error::ReleaseNotFound
        ));
        assert!(!is_retryable_update_check_error(
            &tauri_plugin_updater::Error::EmptyEndpoints
        ));
    }

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(name: &str) -> Self {
            let nonce = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "vrcx-0-updater-{name}-{}-{nonce}",
                std::process::id()
            ));
            fs::create_dir_all(&path).expect("create updater test directory");
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn update_artifact_path_stays_inside_cache_directory() {
        let cache_dir = PathBuf::from("update-cache");
        let path = update_artifact_path(&cache_dir, "../../2.15.0\\payload");

        assert_eq!(path.parent(), Some(cache_dir.as_path()));
        assert_eq!(
            path.file_name().and_then(|name| name.to_str()),
            Some("vrcx-update-.._.._2.15.0_payload.bin")
        );
    }

    #[tokio::test]
    async fn completed_download_replaces_a_partial_artifact() {
        let dir = TestDir::new("persist");
        let artifact_path = update_artifact_path(&dir.0, "3.0.2");
        let partial_path = artifact_path.with_extension("part");
        fs::write(&partial_path, b"interrupted download").unwrap();

        persist_update_artifact(&artifact_path, b"complete download")
            .await
            .unwrap();

        assert_eq!(fs::read(&artifact_path).unwrap(), b"complete download");
        assert!(!partial_path.exists());
    }

    #[tokio::test]
    async fn failed_artifact_rename_removes_the_partial_download() {
        let dir = TestDir::new("persist-failure");
        let artifact_path = update_artifact_path(&dir.0, "3.0.2");
        fs::create_dir(&artifact_path).unwrap();

        assert!(
            persist_update_artifact(&artifact_path, b"complete download")
                .await
                .is_err()
        );

        assert!(!artifact_path.with_extension("part").exists());
        assert!(artifact_path.is_dir());
    }

    #[test]
    fn startup_cleanup_keeps_only_artifacts_newer_than_the_running_version() {
        let dir = TestDir::new("cleanup");
        let cache_dir = dir.0.join("updates");
        fs::create_dir_all(cache_dir.join("nested")).expect("create update cache");
        let current = update_artifact_path(&cache_dir, "2.36.0");
        let newer = update_artifact_path(&cache_dir, "2.37.0-beta.1");
        let partial = newer.with_extension("part");
        let stray = cache_dir.join("stale.bin");
        for path in [&current, &newer, &partial, &stray] {
            fs::write(path, b"artifact").expect("write cache entry");
        }

        cleanup_update_cache_dir(&cache_dir, &semver::Version::parse("2.36.0").unwrap());

        assert!(newer.exists());
        assert!(!current.exists());
        assert!(!partial.exists());
        assert!(!stray.exists());
        assert!(!cache_dir.join("nested").exists());
    }

    #[test]
    fn startup_cleanup_tolerates_a_missing_cache_directory() {
        let dir = TestDir::new("missing");
        cleanup_update_cache_dir(
            &dir.0.join("updates"),
            &semver::Version::parse("2.36.0").unwrap(),
        );
        assert!(dir.0.exists());
    }
}
