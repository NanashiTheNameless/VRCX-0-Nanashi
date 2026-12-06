use std::path::{Path, PathBuf};

use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};
use vrcx_0_platform::app_paths::{
    app_data_paths_match, commit_app_data_dir_pointer, prepare_app_data_dir_migration_target,
    AppDataDirResolution, AppDataDirSource,
};
use vrcx_0_runtime_host_desktop::data_dir::{first_run_import_location, FirstRunImportLocation};

const DEFAULT_BUTTON: &str = "Default";
const AUTOMATIC_BUTTON: &str = "Automatic";
const OTHER_BUTTON: &str = "Choose folder...";

enum Choice {
    Default,
    Automatic,
    Other,
}

/// Before the first-run import copies data that the other app keeps in a custom
/// location, asks where this app should keep its own data, and points the
/// data directory there. Closing the prompt keeps the default folder.
pub(super) fn choose_first_run_data_dir(app: &tauri::App, resolution: &mut AppDataDirResolution) {
    if resolution.source != AppDataDirSource::Default {
        return;
    }
    let location = match first_run_import_location(&resolution.current_dir) {
        Ok(Some(location)) => location,
        Ok(None) => return,
        Err(error) => {
            // The import reports the same problem when it runs.
            tracing::warn!(error = %error, "could not check the first-run import location");
            return;
        }
    };
    loop {
        let selected = match ask(app, &location, &resolution.default_dir) {
            Choice::Default => return,
            Choice::Automatic => match location.automatic_port.clone() {
                Some(path) => path,
                None => return,
            },
            Choice::Other => {
                let mut picker = app
                    .dialog()
                    .file()
                    .set_title("Choose where VRCX-0-Nanashi keeps its data");
                if let Some(parent) = location.custom_location.parent() {
                    picker = picker.set_directory(parent);
                }
                match picker
                    .blocking_pick_folder()
                    .and_then(|path| path.into_path().ok())
                {
                    Some(path) => path,
                    None => continue,
                }
            }
        };
        match use_data_dir(resolution, &location, &selected) {
            Ok(()) => return,
            Err(message) => {
                tracing::warn!(path = %selected.display(), error = %message, "rejected first-run data folder");
                app.dialog()
                    .message(format!(
                        "VRCX-0-Nanashi cannot keep its data in:\n{}\n\n{message}\n\nChoose another option.",
                        selected.display()
                    ))
                    .kind(MessageDialogKind::Warning)
                    .title("VRCX-0-Nanashi")
                    .blocking_show();
            }
        }
    }
}

fn ask(app: &tauri::App, location: &FirstRunImportLocation, default_dir: &Path) -> Choice {
    let source_app = location.source_app;
    let mut message = format!(
        "VRCX-0-Nanashi will import your {source_app} data. {source_app} keeps it in a custom location:\n{}\n\n\
         Where should VRCX-0-Nanashi keep its own data?\n\n\
         {DEFAULT_BUTTON}: {}\n",
        location.custom_location.display(),
        default_dir.display()
    );
    if let Some(port) = &location.automatic_port {
        message.push_str(&format!("{AUTOMATIC_BUTTON}: {}\n", port.display()));
    }
    message.push_str(&format!(
        "{OTHER_BUTTON}: pick another folder\n\n\
         {source_app}'s files are only read. You can move the data later in Settings > Advanced > Storage & cleanup > Data location."
    ));
    // The last button is what closing the dialog returns, so closing keeps the default.
    let buttons = if location.automatic_port.is_some() {
        MessageDialogButtons::YesNoCancelCustom(
            AUTOMATIC_BUTTON.into(),
            OTHER_BUTTON.into(),
            DEFAULT_BUTTON.into(),
        )
    } else {
        MessageDialogButtons::OkCancelCustom(OTHER_BUTTON.into(), DEFAULT_BUTTON.into())
    };
    let result = app
        .dialog()
        .message(message)
        .kind(MessageDialogKind::Info)
        .title("VRCX-0-Nanashi")
        .buttons(buttons)
        .blocking_show_with_result();
    match result {
        MessageDialogResult::Custom(label) if label == AUTOMATIC_BUTTON => Choice::Automatic,
        MessageDialogResult::Custom(label) if label == OTHER_BUTTON => Choice::Other,
        _ => Choice::Default,
    }
}

fn use_data_dir(
    resolution: &mut AppDataDirResolution,
    location: &FirstRunImportLocation,
    selected: &Path,
) -> Result<(), String> {
    if app_data_paths_match(selected, &resolution.default_dir) {
        return Ok(());
    }
    if overlaps(selected, &location.source_directory) {
        return Err(format!(
            "It must be separate from the {} folder:\n{}",
            location.source_app,
            location.source_directory.display()
        ));
    }
    let validation = prepare_app_data_dir_migration_target(selected, &resolution.current_dir)
        .map_err(|error| error.to_string())?;
    let resolved = PathBuf::from(&validation.path);
    commit_app_data_dir_pointer(&resolution.default_dir, &resolved)
        .map_err(|error| error.to_string())?;
    tracing::info!(path = %resolved.display(), "first-run import will use the chosen data folder");
    resolution.current_dir = resolved.clone();
    resolution.persisted_dir = Some(resolved);
    resolution.source = AppDataDirSource::Persisted;
    Ok(())
}

fn overlaps(left: &Path, right: &Path) -> bool {
    let resolve = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let (left, right) = (resolve(left), resolve(right));
    left.starts_with(&right) || right.starts_with(&left)
}
