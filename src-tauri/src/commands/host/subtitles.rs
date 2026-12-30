#![allow(non_snake_case)]
//! Fork: live subtitles settings, downloads and status.
use tauri::{AppHandle, Manager, State};
use vrcx_0_application::discovery::TranslationTranslateInput;
use vrcx_0_runtime_host_desktop::subtitles::{
    ollama_model_names, LiveSubtitlesSettings, LiveSubtitlesView, SubtitleLogPage,
    SubtitleTranslation, SubtitleTranslator,
};

use crate::error::AppError;
use crate::state::AppState;

/// Translates subtitles with the app's own translation service, so its on
/// switch, provider and key apply here too.
pub(crate) struct AppSubtitleTranslator(pub(crate) AppHandle);

#[async_trait::async_trait]
impl SubtitleTranslator for AppSubtitleTranslator {
    async fn translate(
        &self,
        text: String,
        target_language: String,
    ) -> Result<SubtitleTranslation, String> {
        let result = self
            .0
            .state::<AppState>()
            .translate(TranslationTranslateInput {
                text,
                target_language: Some(target_language),
                overrides: None,
            })
            .await
            .map_err(|error| error.to_string())?;
        Ok(SubtitleTranslation {
            text: result.text,
            source_language: result.detected_source_language,
        })
    }
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_get(state: State<'_, AppState>) -> LiveSubtitlesView {
    state.runtime_host().live_subtitles().view()
}

/// `serverKey`: leave out to keep the saved key, empty to remove it.
#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_set(
    state: State<'_, AppState>,
    settings: LiveSubtitlesSettings,
    serverKey: Option<String>,
) -> Result<LiveSubtitlesView, AppError> {
    Ok(state
        .runtime_host()
        .live_subtitles()
        .save(settings, serverKey.as_deref())?)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_download(
    state: State<'_, AppState>,
    id: String,
) -> Result<LiveSubtitlesView, AppError> {
    Ok(state.runtime_host().start_subtitle_download(&id)?)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_download_cancel(state: State<'_, AppState>) -> LiveSubtitlesView {
    state.runtime_host().live_subtitles().cancel_download()
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_download_delete(
    state: State<'_, AppState>,
    id: String,
) -> Result<LiveSubtitlesView, AppError> {
    Ok(state.runtime_host().live_subtitles().delete_download(&id)?)
}

#[tauri::command]
#[specta::specta]
pub async fn app__live_subtitles_ollama_models(address: String) -> Result<Vec<String>, AppError> {
    ollama_model_names(&address).await.map_err(AppError::Custom)
}

/// Saved lines older than `beforeId`, newest first.
#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_history(
    state: State<'_, AppState>,
    search: String,
    beforeId: Option<i64>,
) -> Result<SubtitleLogPage, AppError> {
    Ok(state
        .runtime_host()
        .live_subtitles()
        .history_page(&search, beforeId)?)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_history_delete(
    state: State<'_, AppState>,
    lineId: i64,
) -> Result<(), AppError> {
    Ok(state
        .runtime_host()
        .live_subtitles()
        .history_delete(lineId)?)
}

#[tauri::command(async)]
#[specta::specta]
pub fn app__live_subtitles_history_clear(state: State<'_, AppState>) -> Result<(), AppError> {
    Ok(state.runtime_host().live_subtitles().history_clear()?)
}
