use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension};
pub use vrcx_0_contracts::{LegacyVrcxDiscovery, LegacyVrcxMigrationStatus, LegacyVrcxSource};

// Highest upstream VRCX schema generation VRCX-0 knows how to import directly.
// This is intentionally separate from VRCX-0's own schema generation (see
// `VRCX0_SCHEMA_VERSION`): the two version spaces must never be compared.
pub const MAX_IMPORTABLE_UPSTREAM_VERSION: i64 = 18;

pub fn discover_legacy_vrcx_migration(
    target_db: &Path,
    target_config: &Path,
) -> LegacyVrcxDiscovery {
    if target_db.exists() || target_config.exists() {
        return LegacyVrcxDiscovery::without_source(LegacyVrcxMigrationStatus::unavailable());
    }

    discover_supported_legacy_source()
}

pub fn discover_supported_legacy_source() -> LegacyVrcxDiscovery {
    match discover_legacy_source() {
        Ok(Some(source)) => match validate_legacy_source(&source) {
            Ok(()) => {
                let status = LegacyVrcxMigrationStatus::from_source(&source);
                LegacyVrcxDiscovery {
                    importable_source: Some(source),
                    status,
                }
            }
            Err(reason) => LegacyVrcxDiscovery::without_source(LegacyVrcxMigrationStatus::blocked(
                Some(&source),
                reason,
            )),
        },
        Ok(None) => LegacyVrcxDiscovery::without_source(LegacyVrcxMigrationStatus::unavailable()),
        Err(reason) => {
            LegacyVrcxDiscovery::without_source(LegacyVrcxMigrationStatus::blocked(None, reason))
        }
    }
}

pub fn validate_legacy_source(source: &LegacyVrcxSource) -> Result<(), String> {
    let version = read_legacy_database_version(&source.db_path)?;
    if version != source.version {
        return Err(format!(
            "Legacy VRCX database version changed from {} to {}.",
            source.version, version
        ));
    }

    if version > MAX_IMPORTABLE_UPSTREAM_VERSION {
        return import_from_upstream_version(version);
    }

    Ok(())
}

// Single extension point for upstream VRCX databases newer than
// `MAX_IMPORTABLE_UPSTREAM_VERSION`. Today every such version is rejected (the
// migration status carries `version` so the frontend can surface it). When a
// concrete future upstream schema is reverse-engineered, raise the ceiling and
// add its transform into the VRCX-0 layout to the upgrade path (see
// `DatabaseMaintenanceTask::ImportUpstreamPrintFavorites` for upstream 17).
fn import_from_upstream_version(version: i64) -> Result<(), String> {
    Err(format!(
        "Legacy VRCX database version {version} is newer than the highest importable version {MAX_IMPORTABLE_UPSTREAM_VERSION}; importing it is not supported yet."
    ))
}

fn discover_legacy_source() -> Result<Option<LegacyVrcxSource>, String> {
    for legacy_dir in legacy_vrcx_dirs() {
        let config_path = resolve_legacy_config_path(&legacy_dir);
        let Some(db_path) = resolve_legacy_database_path(&legacy_dir, config_path.as_deref())
        else {
            continue;
        };
        let version = read_legacy_database_version(&db_path)?;
        return Ok(Some(LegacyVrcxSource {
            db_path,
            config_path,
            version,
        }));
    }

    Ok(None)
}

/// VRCX's Persistent World Info file, read only by the import in Settings >
/// Integrations > Persistent World Info.
pub fn legacy_vrcx_world_data_file() -> Option<PathBuf> {
    legacy_vrcx_dirs()
        .into_iter()
        .map(|dir| dir.join("VRCX-WorldData.db"))
        .find(|path| path.is_file())
}

pub(crate) fn legacy_vrcx_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    #[cfg(target_os = "windows")]
    {
        if let Some(path) = std::env::var_os("APPDATA").map(PathBuf::from) {
            dirs.push(path.join("VRCX"));
        }
        if let Some(path) = dirs::config_dir() {
            dirs.push(path.join("VRCX"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(path) = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
            dirs.push(path.join("VRCX"));
        } else if let Some(home) = home_dir() {
            dirs.push(home.join(".config").join("VRCX"));
        }

        if let Some(prefix) = std::env::var_os("WINEPREFIX")
            .map(PathBuf::from)
            .filter(|path| !path.as_os_str().is_empty())
        {
            append_wine_profile_dirs(&mut dirs, &prefix);
        }
        if let Some(home) = home_dir() {
            append_wine_profile_dirs(&mut dirs, &home.join(".local/share/vrcx"));
            append_wine_profile_dirs(&mut dirs, &home.join(".wine"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = home_dir() {
            dirs.push(
                home.join("Library")
                    .join("Application Support")
                    .join("VRCX"),
            );
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
    {
        if let Some(path) = dirs::config_dir() {
            dirs.push(path.join("VRCX"));
        }
    }

    dedupe_paths(dirs)
}

#[cfg(target_os = "linux")]
fn append_wine_profile_dirs(directories: &mut Vec<PathBuf>, prefix: &Path) {
    let users = prefix.join("drive_c/users");
    if let Some(user) = std::env::var_os("USER").or_else(|| std::env::var_os("USERNAME")) {
        directories.push(users.join(user).join("AppData/Roaming/VRCX"));
    }
    if let Ok(entries) = std::fs::read_dir(&users) {
        let mut profiles: Vec<_> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path().join("AppData/Roaming/VRCX"))
            .filter(|path| path.is_dir())
            .collect();
        profiles.sort();
        directories.extend(profiles);
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(dirs::home_dir)
}

fn dedupe_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = Vec::<PathBuf>::new();
    for path in paths {
        if !seen.iter().any(|item| item == &path) {
            seen.push(path);
        }
    }
    seen
}

pub(crate) fn resolve_legacy_config_path(legacy_dir: &Path) -> Option<PathBuf> {
    let json_path = legacy_dir.join("VRCX.json");
    if json_path.exists() {
        return Some(json_path);
    }

    let extensionless_path = legacy_dir.join("VRCX");
    extensionless_path.exists().then_some(extensionless_path)
}

fn resolve_legacy_database_path(legacy_dir: &Path, config_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(config_path) = config_path {
        if let Some(config_db) = legacy_database_location(config_path).filter(|path| path.exists())
        {
            return Some(config_db);
        }
    }

    let default_db = legacy_dir.join("VRCX.sqlite3");
    default_db.exists().then_some(default_db)
}

fn legacy_database_location(config_path: &Path) -> Option<PathBuf> {
    let content = std::fs::read_to_string(config_path).ok()?;
    let data: HashMap<String, String> =
        serde_json::from_str(crate::storage::without_utf8_bom(&content)).ok()?;
    data.get("VRCX_DatabaseLocation")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

pub(crate) fn read_legacy_database_version(db_path: &Path) -> Result<i64, String> {
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| format!("Failed to open legacy VRCX database: {e}"))?;

    let has_configs: i64 = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'configs')",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("Failed to inspect legacy VRCX database: {e}"))?;

    if has_configs == 0 {
        return Err("Legacy VRCX database does not contain a configs table.".to_string());
    }

    let value: Option<String> = conn
        .query_row(
            "SELECT value FROM configs WHERE key = 'config:vrcx_databaseversion' LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to read legacy VRCX database version: {e}"))?;

    let Some(value) = value else {
        return Ok(0);
    };

    value
        .trim()
        .parse::<i64>()
        .map_err(|_| format!("Legacy VRCX database version value is invalid: {value}."))
}

#[cfg(test)]
mod validate_tests;
