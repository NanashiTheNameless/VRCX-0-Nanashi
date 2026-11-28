use super::*;
use crate::DesktopRuntimeHostOptions;
use vrcx_0_application::profile::DatabaseUpgradeRunStatus;
use vrcx_0_application_core::{DiscardTaskExecutor, NoopUpdaterPort};
use vrcx_0_platform::app_paths::{AppDataDirResolution, AppDataDirSource};

struct TestDir(std::path::PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn paired_background_sync_waits_for_database_upgrade_and_successful_retry() {
    vrcx_0_persistence::secrets::init_secrets(Some([7; 32]), true);
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = TestDir(std::env::temp_dir().join(format!(
        "vrcx-0-remote-sync-readiness-{}-{nonce}",
        std::process::id()
    )));
    let state = DesktopRuntimeHostState::new(DesktopRuntimeHostOptions {
        realtime_origin: "wss://example.invalid".into(),
        launched_from_autostart: false,
        app_data_dir: AppDataDirResolution {
            current_dir: dir.0.clone(),
            default_dir: dir.0.clone(),
            persisted_dir: None,
            cli_dir: Some(dir.0.clone()),
            source: AppDataDirSource::Cli,
        },
        app_version: "3.0.1-Nightly-0000001".into(),
        app_update_build_label: String::new(),
        app_update_build_badge: String::new(),
        app_update_check_disabled: true,
        updater_port: Arc::new(NoopUpdaterPort),
        database_maintenance_cache_dir: None,
        task_executor: Arc::new(DiscardTaskExecutor),
    })
    .unwrap();
    let context = state.runtime.desktop_assembly();
    context
        .config_store()
        .set_string(BACKEND_KEY, BACKEND_REMOTESYNC)
        .unwrap();
    context
        .config_store()
        .set_string(API_ORIGIN_KEY, "not-a-url")
        .unwrap();
    context
        .auth_scope()
        .set("usr_sync_test", "https://api.vrchat.cloud/api/1");
    state
        .remote_sync_secret_set(TOKEN_KEY, "test-token")
        .unwrap();
    state.remote_sync_key_create(None).unwrap();

    let db = context.database();
    {
        let conn = rusqlite::Connection::open(db.db_path()).unwrap();
        conn.execute_batch(
            "CREATE TABLE favorite_world (id INTEGER PRIMARY KEY, created_at INTEGER, world_id TEXT, group_name TEXT, sort_order INTEGER);
             INSERT INTO favorite_world VALUES (1, 1767225600, 'wrld_legacy', 'Old favorites', 0);",
        )
        .unwrap();
    }

    assert!(!state.remote_sync_background_ready().unwrap());
    assert!(!state.remote_sync_exit_flush_begin());
    assert!(state
        .remote_sync_run()
        .await
        .unwrap_err()
        .to_string()
        .contains("database upgrade"));

    db.begin_upgrade_with_progress(
        0,
        vrcx_0_persistence::VRCX0_SCHEMA_VERSION,
        None,
        None,
        None,
        |_, _| {},
    )
    .unwrap();
    db.fail_upgrade("injected upgrade failure".into()).unwrap();
    assert_eq!(
        state.database_upgrade.run().await.unwrap().status,
        DatabaseUpgradeRunStatus::Blocked
    );
    assert!(!state.remote_sync_background_ready().unwrap());
    assert!(!state.remote_sync_exit_flush_begin());
    assert!(state
        .remote_sync_run()
        .await
        .unwrap_err()
        .to_string()
        .contains("database upgrade"));

    assert_eq!(
        state.database_upgrade.retry().await.unwrap().status,
        DatabaseUpgradeRunStatus::Upgraded
    );
    assert!(state.remote_sync_background_ready().unwrap());
    let favorites = vrcx_0_persistence::favorites::favorite_list(
        db,
        None,
        vrcx_0_core::FavoriteEntityKind::World,
    )
    .unwrap();
    assert_eq!(favorites.len(), 1);
    assert_eq!(favorites[0].entity_id(), "wrld_legacy");
    assert_eq!(favorites[0].group_name, "Old favorites");
}
