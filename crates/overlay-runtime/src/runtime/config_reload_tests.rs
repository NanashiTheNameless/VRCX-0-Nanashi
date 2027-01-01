use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vrcx_0_application_activity::notification::NotificationRemoteFuture;
use vrcx_0_application_activity::{
    ActivityActorRelation, ActivityCategory, ActivityContent, ActivityDelivery, ActivityEntry,
    ActivityRouter,
};
use vrcx_0_application_core::{
    ConfigStore, MemoryConfigStore, MemoryWorldCachePort, NoopWebClientPort, RuntimeAuthScope,
    TaskSupervisor, WebClient, WorldCache,
};
use vrcx_0_application_game::{NowPlayingSnapshot, PlayerState, RuntimeSnapshot};
use vrcx_0_contracts::activity::ActivityKind;
use vrcx_0_core::{friends::FriendRecord, presence::PresenceView};

use super::frame::StaticWristFrameProducer;
use super::surface_layout::{
    hmd_surface_config, HMD_STACK_INSET_PX, HMD_SURFACE_SIZE, HMD_SURFACE_WIDTH_METERS,
};
use super::{load_runtime_config, VrOverlayRuntime};
use crate::config::{
    HmdNotificationConfig, HmdNotificationPosition, HmdNotificationStyle,
    HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, HMD_NOTIFICATION_AVATARS_CONFIG_KEY,
    HMD_NOTIFICATION_OFFSET_SIDE_CM_CONFIG_KEY, HMD_NOTIFICATION_OFFSET_UP_CM_CONFIG_KEY,
    HMD_NOTIFICATION_OPACITY_CONFIG_KEY, HMD_NOTIFICATION_POSITION_CONFIG_KEY,
    HMD_NOTIFICATION_START_MODE_CONFIG_KEY, HMD_NOTIFICATION_STYLE_CONFIG_KEY,
    HMD_NOTIFICATION_TEXT_PERCENT_CONFIG_KEY, HMD_NOTIFICATION_TIMEOUT_CONFIG_KEY,
    HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, VR_OVERLAY_ANCHOR_CONFIG_KEY,
    VR_OVERLAY_CONTENT_TEXT_PERCENT_CONFIG_KEY, VR_OVERLAY_FEED_ORDER_CONFIG_KEY,
    VR_OVERLAY_FOOTER_TEXT_PERCENT_CONFIG_KEY, VR_OVERLAY_HEADER_TEXT_PERCENT_CONFIG_KEY,
    VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY, VR_OVERLAY_MAX_HEIGHT_CM_CONFIG_KEY,
    VR_OVERLAY_OFFSET_OUT_CM_CONFIG_KEY, VR_OVERLAY_OFFSET_SIDE_CM_CONFIG_KEY,
    VR_OVERLAY_OFFSET_UP_CM_CONFIG_KEY, VR_OVERLAY_SIZE_CONFIG_KEY,
    VR_OVERLAY_SWITCH_COOLDOWN_MS_CONFIG_KEY, VR_OVERLAY_TILT_DEGREES_CONFIG_KEY,
    VR_OVERLAY_WIDTH_CM_CONFIG_KEY,
};
use crate::tracker_watch::TrackerDisconnect;
use crate::VrOverlayRuntimeServices;
use vrcx_0_vr_overlay_backend::{OverlayPlacement, WristAnchor};

struct TestServices {
    config: Arc<dyn ConfigStore>,
    web: Arc<WebClient>,
    auth_scope: RuntimeAuthScope,
    world_cache: Arc<WorldCache>,
    tasks: TaskSupervisor,
    activity_router: ActivityRouter,
    game_log: RuntimeSnapshot,
    notes: HashMap<String, String>,
    friends: HashMap<String, (FriendRecord, PresenceView)>,
    cached: HashMap<String, crate::CachedUserStatus>,
}

impl VrOverlayRuntimeServices for TestServices {
    fn config(&self) -> &Arc<dyn ConfigStore> {
        &self.config
    }

    fn web_client(&self) -> &Arc<WebClient> {
        &self.web
    }

    fn auth_scope(&self) -> &RuntimeAuthScope {
        &self.auth_scope
    }

    fn world_cache(&self) -> &Arc<WorldCache> {
        &self.world_cache
    }

    fn tasks(&self) -> &TaskSupervisor {
        &self.tasks
    }

    fn activity_router(&self) -> ActivityRouter {
        self.activity_router.clone()
    }

    fn hmd_notifications_allowed(&self) -> bool {
        true
    }

    fn notification_friend_image(&self, _endpoint: &str, _user_id: &str) -> Option<String> {
        None
    }

    fn cached_notification_group_name(&self, _group_id: &str) -> Option<String> {
        None
    }

    fn notification_group_name<'a>(
        &'a self,
        _endpoint: &'a str,
        _group_id: &'a str,
    ) -> NotificationRemoteFuture<'a, String> {
        Box::pin(async { None })
    }

    fn set_hmd_afk(&self, _is_hmd_afk: bool) {}

    fn game_log_snapshot(&self) -> RuntimeSnapshot {
        self.game_log.clone()
    }

    fn user_notes(&self, _user_ids: &[String]) -> HashMap<String, String> {
        self.notes.clone()
    }

    fn friend_records(
        &self,
        _user_ids: &[String],
    ) -> HashMap<String, (FriendRecord, PresenceView)> {
        self.friends.clone()
    }

    fn cached_user_statuses(
        &self,
        _user_ids: &[String],
    ) -> HashMap<String, crate::CachedUserStatus> {
        self.cached.clone()
    }

    fn now_playing(&self) -> NowPlayingSnapshot {
        NowPlayingSnapshot::default()
    }

    fn game_started_at(&self) -> Option<i64> {
        None
    }
}

struct TestDir(std::path::PathBuf);

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn test_services() -> (TestDir, TestServices) {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = TestDir(std::env::temp_dir().join(format!(
        "vrcx-0-overlay-config-reload-{}-{nonce}",
        std::process::id()
    )));
    std::fs::create_dir_all(&dir.0).unwrap();
    let config: Arc<dyn ConfigStore> = Arc::new(MemoryConfigStore::default());
    let services = TestServices {
        config,
        web: Arc::new(WebClient::new(NoopWebClientPort)),
        auth_scope: RuntimeAuthScope::new(),
        world_cache: Arc::new(WorldCache::new(MemoryWorldCachePort::default())),
        tasks: TaskSupervisor::new(),
        activity_router: ActivityRouter::new(),
        game_log: RuntimeSnapshot::default(),
        notes: HashMap::new(),
        friends: HashMap::new(),
        cached: HashMap::new(),
    };
    (dir, services)
}

/// Fork: `test_services` also backs the wrist friend-indicator test, which needs
/// the raw `TestServices` rather than a runtime.
fn test_runtime() -> (TestDir, Arc<dyn ConfigStore>, VrOverlayRuntime) {
    let (dir, services) = test_services();
    let config = services.config.clone();
    let runtime = VrOverlayRuntime::new(Arc::new(services));
    (dir, config, runtime)
}

#[test]
fn reconciling_reloads_config_after_any_repository_write() {
    let (_dir, config, runtime) = test_runtime();
    assert!(!runtime.current_runtime_config().render.hide_private_worlds);

    config
        .set_bool(VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY, true)
        .unwrap();
    runtime.reconcile_current();
    assert!(runtime.current_runtime_config().render.hide_private_worlds);

    config
        .set_bool(VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    assert!(!runtime.current_runtime_config().render.hide_private_worlds);
}

#[test]
fn wrist_frames_show_live_friend_indicators_with_notes_and_sorting() {
    use crate::{build_wrist_surface_model, WristPage, WristPlayersSort};
    use vrcx_0_core::presence::{Place, PresencePlace};

    let (_dir, mut services) = test_services();
    services.game_log.players = vec![
        PlayerState {
            user_id: "usr_friend".into(),
            display_name: "Zoe".into(),
            join_time_ms: Some(20),
        },
        PlayerState {
            user_id: "usr_stranger".into(),
            display_name: "Ada".into(),
            join_time_ms: Some(10),
        },
    ];
    services
        .notes
        .insert("usr_friend".into(), "Local note".into());
    services.friends.insert(
        "usr_friend".into(),
        (
            FriendRecord {
                status_description: "World hopping".into(),
                last_platform: "standalonewindows".into(),
                ..Default::default()
            },
            PresenceView::Online {
                place: PresencePlace::new(&Place::Private),
                platform: "android".into(),
                online_since_ms: None,
            },
        ),
    );
    let mut config = super::VrOverlayRuntimeConfig {
        wrist_players_sort: WristPlayersSort::Name,
        ..Default::default()
    };
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Players);
    assert_eq!(frame.players[0].display_name, "Ada");
    assert!(!frame.players[0].is_friend);
    assert_eq!(frame.players[0].state, "online");
    assert!(frame.players[0].platform.is_empty());
    assert_eq!(frame.players[1].note, "Local note");
    let model = build_wrist_surface_model(frame);
    let cells = model.players;
    assert!(!cells[0].is_friend);
    assert_eq!(cells[0].status, "online");
    assert!(cells[1].is_friend);
    assert_eq!(cells[1].note, "Local note");
    assert_eq!(cells[1].status, "online / Quest / World hopping");

    services.cached.insert(
        "usr_stranger".into(),
        crate::CachedUserStatus {
            platform: "standalonewindows".into(),
            status_description: "Just visiting".into(),
            age_verified: true,
            languages: vec!["jpn".into(), "eng".into(), "deu".into()],
        },
    );
    services.cached.insert(
        "usr_me".into(),
        crate::CachedUserStatus {
            languages: vec!["eng".into(), "jpn".into(), "fra".into()],
            ..Default::default()
        },
    );
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Players);
    let cells = build_wrist_surface_model(frame).players;
    assert!(!cells[0].is_friend);
    assert_eq!(cells[0].status, "online / PC VR / 18+ / Just visiting");
    assert_eq!(cells[1].status, "online / Quest / World hopping");

    // Languages show once the signed-in user is known, and only shared ones.
    services
        .auth_scope
        .set("usr_me", "https://api.vrchat.cloud/api/1");
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Players);
    assert_eq!(frame.players[0].languages, vec!["JPN", "ENG"]);
    let cells = build_wrist_surface_model(frame).players;
    assert_eq!(
        cells[0].status,
        "online / PC VR / 18+ / JPN, ENG / Just visiting"
    );
    assert_eq!(cells[1].status, "online / Quest / World hopping");

    // Your own row lists all of your languages.
    services.game_log.players.push(PlayerState {
        user_id: "usr_me".into(),
        display_name: "Me".into(),
        join_time_ms: Some(5),
    });
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Players);
    assert!(frame.players[2].is_local);
    assert_eq!(frame.players[2].languages, vec!["ENG", "JPN", "FRA"]);
    assert_eq!(frame.players[0].languages, vec!["JPN", "ENG"]);
    services.game_log.players.pop();
    services.auth_scope.set("", "");
    services.cached.clear();

    config.wrist_players_sort = WristPlayersSort::Joined;
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Players);
    assert_eq!(frame.players[0].display_name, "Zoe");
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Notes);
    let model = build_wrist_surface_model(frame);
    let cells = model.players;
    assert_eq!(cells.len(), 1);
    assert_eq!(cells[0].note, "Local note");
    assert_eq!(cells[0].status, "online / Quest / World hopping");

    services.friends.get_mut("usr_friend").unwrap().1 = PresenceView::Offline { since_ms: None };
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Players);
    assert!(frame.players[0].is_friend);
    assert_eq!(frame.players[0].state, "offline");
    assert!(frame.players[0].platform.is_empty());

    services.friends.clear();
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Notes);
    assert!(!frame.players[0].is_friend);
    assert!(frame.players[0].status_description.is_empty());
    assert_eq!(frame.players[0].note, "Local note");
    let frame =
        super::frame::build_wrist_frame_input(&services, config, vec![], false, WristPage::Feed);
    assert!(frame.players.is_empty());
}

#[test]
fn a_config_write_stays_pending_while_no_surface_is_active_until_reconciled() {
    let (_dir, config, runtime) = test_runtime();
    runtime.reconcile_current();
    assert!(!runtime.has_pending_config_change());

    config
        .set_bool(VR_OVERLAY_HIDE_PRIVATE_WORLDS_CONFIG_KEY, true)
        .unwrap();
    assert!(!runtime.has_active_surface());
    assert!(runtime.has_pending_config_change());

    runtime.reconcile_current();
    assert!(!runtime.has_pending_config_change());
    assert!(runtime.current_runtime_config().render.hide_private_worlds);
}

#[test]
fn hmd_avatars_have_their_own_switch_that_defaults_on() {
    let (_dir, config, runtime) = test_runtime();
    assert!(runtime.current_runtime_config().hmd.avatars);

    config.set_bool("imageNotifications", false).unwrap();
    runtime.reconcile_current();
    assert!(runtime.current_runtime_config().hmd.avatars);

    config
        .set_bool(HMD_NOTIFICATION_AVATARS_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    assert!(!runtime.current_runtime_config().hmd.avatars);
}

#[test]
fn hmd_tracker_disconnect_alerts_default_on_and_can_be_turned_off() {
    let (_dir, config, runtime) = test_runtime();
    assert!(runtime.current_runtime_config().hmd.tracker_disconnect);

    config
        .set_bool(HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    assert!(!runtime.current_runtime_config().hmd.tracker_disconnect);
}

#[test]
fn hmd_notifications_sit_top_center_or_bottom_and_unknown_values_fall_back_to_bottom() {
    let (_dir, config, runtime) = test_runtime();
    for (value, position) in [
        ("top", HmdNotificationPosition::Top),
        ("center", HmdNotificationPosition::Center),
        ("bottom", HmdNotificationPosition::Bottom),
        ("topLeft", HmdNotificationPosition::Bottom),
        ("right", HmdNotificationPosition::Bottom),
    ] {
        config
            .set_string(HMD_NOTIFICATION_POSITION_CONFIG_KEY, value)
            .unwrap();
        runtime.reconcile_current();
        assert_eq!(runtime.current_runtime_config().hmd.position, position);
    }

    assert_eq!(
        runtime.current_runtime_config().hmd.style,
        HmdNotificationStyle::Standard
    );
    config
        .set_string(HMD_NOTIFICATION_STYLE_CONFIG_KEY, "compact")
        .unwrap();
    runtime.reconcile_current();
    assert_eq!(
        runtime.current_runtime_config().hmd.style,
        HmdNotificationStyle::Compact
    );
}

#[test]
fn the_newest_hmd_card_lands_on_the_same_angle_for_each_position() {
    let meters_per_px = HMD_SURFACE_WIDTH_METERS / HMD_SURFACE_SIZE.width as f32;
    for (position, angle) in [
        (HmdNotificationPosition::Top, 4.0_f32),
        (HmdNotificationPosition::Center, -6.0),
        (HmdNotificationPosition::Bottom, -18.0),
    ] {
        for (style, card_height_px) in [
            (HmdNotificationStyle::Standard, 112.0_f32),
            (HmdNotificationStyle::Compact, 60.0),
        ] {
            for text_percent in [100_u8, 150] {
                let OverlayPlacement::HeadLocked {
                    offset_x_meters,
                    offset_y_meters,
                    distance_meters,
                    anchor,
                } = hmd_surface_config(HmdNotificationConfig {
                    position,
                    style,
                    text_percent,
                    ..Default::default()
                })
                .placement
                else {
                    panic!("HMD notifications are head locked");
                };
                let scaled_height = card_height_px * f32::from(text_percent) / 100.0;
                let inset = (HMD_STACK_INSET_PX + scaled_height / 2.0) * meters_per_px;
                let newest_card_y = if position.stacks_upward() {
                    assert_eq!(anchor, Some(WristAnchor::Bottom));
                    offset_y_meters + inset
                } else {
                    assert_eq!(anchor, Some(WristAnchor::Top));
                    offset_y_meters - inset
                };
                assert_eq!(offset_x_meters, 0.0);
                let newest_card_angle = (newest_card_y / distance_meters).atan().to_degrees();
                assert!(
                    (newest_card_angle - angle).abs() < 0.01,
                    "{position:?} {style:?} {text_percent}: {newest_card_angle}"
                );
            }
        }
    }
}

#[test]
fn hmd_offsets_shift_every_position_and_are_clamped() {
    let placement = |hmd: HmdNotificationConfig| {
        let OverlayPlacement::HeadLocked {
            offset_x_meters,
            offset_y_meters,
            anchor,
            ..
        } = hmd_surface_config(hmd).placement
        else {
            panic!("HMD notifications are head locked");
        };
        (offset_x_meters, offset_y_meters, anchor)
    };
    for position in [
        HmdNotificationPosition::Top,
        HmdNotificationPosition::Center,
        HmdNotificationPosition::Bottom,
    ] {
        let base = HmdNotificationConfig {
            position,
            ..Default::default()
        };
        let (base_x, base_y, base_anchor) = placement(base);
        let (x, y, anchor) = placement(HmdNotificationConfig {
            side_cm: -20,
            up_cm: 15,
            ..base
        });
        assert!((x - base_x - -0.20).abs() < 1e-6, "{position:?}: {x}");
        assert!((y - base_y - 0.15).abs() < 1e-6, "{position:?}: {y}");
        assert_eq!(anchor, base_anchor);
    }

    let (_dir, config, runtime) = test_runtime();
    runtime.reconcile_current();
    let hmd = runtime.current_runtime_config().hmd;
    assert_eq!((hmd.side_cm, hmd.up_cm), (0, 0));
    for (side, up, expected) in [
        ("-20", "15", (-20, 15)),
        ("999", "-999", (50, -50)),
        ("abc", "", (0, 0)),
    ] {
        config
            .set_string(HMD_NOTIFICATION_OFFSET_SIDE_CM_CONFIG_KEY, side)
            .unwrap();
        config
            .set_string(HMD_NOTIFICATION_OFFSET_UP_CM_CONFIG_KEY, up)
            .unwrap();
        runtime.reconcile_current();
        let hmd = runtime.current_runtime_config().hmd;
        assert_eq!((hmd.side_cm, hmd.up_cm), expected);
    }
}

#[test]
fn hmd_notifications_default_to_ninety_percent_opacity() {
    let (_dir, config, runtime) = test_runtime();
    runtime.reconcile_current();
    assert_eq!(runtime.current_runtime_config().hmd.opacity_percent, 90);

    config
        .set_string(HMD_NOTIFICATION_OPACITY_CONFIG_KEY, "100")
        .unwrap();
    runtime.reconcile_current();
    assert_eq!(runtime.current_runtime_config().hmd.opacity_percent, 100);
}

#[test]
fn hmd_panel_keeps_the_original_angular_width() {
    let OverlayPlacement::HeadLocked {
        distance_meters, ..
    } = hmd_surface_config(HmdNotificationConfig::default()).placement
    else {
        panic!("HMD notifications are head locked");
    };
    let angular_width =
        |width: f32, distance: f32| (width / 2.0 / distance).atan().to_degrees() * 2.0;

    assert!(
        (angular_width(HMD_SURFACE_WIDTH_METERS, distance_meters) - angular_width(0.95, 1.15))
            .abs()
            < 0.05
    );
}

#[test]
fn hmd_toasts_follow_the_router_hmd_flag_and_the_hmd_switch() {
    let (_dir, config, _) = test_runtime();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, true)
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_START_MODE_CONFIG_KEY, "steamvr")
        .unwrap();
    let services: Arc<dyn VrOverlayRuntimeServices> = Arc::new(TestServices {
        config: config.clone(),
        web: Arc::new(WebClient::new(NoopWebClientPort)),
        auth_scope: RuntimeAuthScope::new(),
        world_cache: Arc::new(WorldCache::new(MemoryWorldCachePort::default())),
        tasks: TaskSupervisor::new(),
        activity_router: ActivityRouter::new(),
        game_log: RuntimeSnapshot::default(),
        notes: HashMap::new(),
        friends: HashMap::new(),
        cached: HashMap::new(),
    });
    let runtime = Arc::new(VrOverlayRuntime::new_with_frame_producer_factory(
        true,
        Some(Arc::clone(&services)),
        load_runtime_config(services.as_ref()),
        Box::new(|| Box::<StaticWristFrameProducer>::default()),
    ));
    runtime.update_process_status(true, true);
    let delivery = |source_id: &str, hmd: bool| ActivityDelivery {
        entry: ActivityEntry {
            sequence: 1,
            source_id: source_id.into(),
            kind: ActivityKind::Status,
            category: ActivityCategory::FavoriteMovement,
            created_at: 1790899200,
            actor_user_id: "usr_actor".into(),
            actor_display_name: "Actor".into(),
            content: ActivityContent::default(),
            actor_relation: ActivityActorRelation::Friend,
        },
        desktop: !hmd,
        vr: false,
        hmd,
        webhook: false,
        tts: false,
        widget: false,
    };
    let queued = || runtime.hmd_toasts.lock().unwrap().len();

    runtime.ingest_hmd_delivery(delivery("desktop-only", false));
    assert_eq!(queued(), 0);
    runtime.ingest_hmd_delivery(delivery("hmd", true));
    assert_eq!(queued(), 1);

    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    runtime.ingest_hmd_delivery(delivery("hmd-switched-off", true));
    assert_eq!(queued(), 0);
}

#[test]
fn wrist_placement_loads_clamps_and_falls_back_to_the_size_preset() {
    let (_dir, config, runtime) = test_runtime();
    runtime.reconcile_current();
    let placement = runtime.current_runtime_config().wrist_placement;
    assert_eq!(placement.width_cm, 40);
    assert_eq!(placement.max_height_cm, 80);
    assert_eq!(placement.anchor, WristAnchor::Bottom);
    let render = runtime.current_runtime_config().render;
    assert_eq!(
        (render.canvas_width_px, render.canvas_max_height_px),
        (512, 1024)
    );
    assert_eq!(render.content_text_percent, 100);
    assert!(!render.feed_newest_at_bottom);
    assert_eq!(runtime.current_runtime_config().hmd.text_percent, 100);
    assert_eq!(
        runtime.current_runtime_config().wrist_switch_cooldown_ms,
        1_000
    );

    config
        .set_string(VR_OVERLAY_SIZE_CONFIG_KEY, "large")
        .unwrap();
    runtime.reconcile_current();
    assert_eq!(
        runtime.current_runtime_config().wrist_placement.width_cm,
        48
    );

    for (key, value) in [
        (VR_OVERLAY_WIDTH_CM_CONFIG_KEY, "500"),
        (VR_OVERLAY_ANCHOR_CONFIG_KEY, "top"),
        (VR_OVERLAY_OFFSET_SIDE_CM_CONFIG_KEY, "-3"),
        (VR_OVERLAY_OFFSET_UP_CM_CONFIG_KEY, "7"),
        (VR_OVERLAY_OFFSET_OUT_CM_CONFIG_KEY, "-200"),
        (VR_OVERLAY_TILT_DEGREES_CONFIG_KEY, "30"),
        (VR_OVERLAY_MAX_HEIGHT_CM_CONFIG_KEY, "25"),
        (VR_OVERLAY_HEADER_TEXT_PERCENT_CONFIG_KEY, "150"),
        (VR_OVERLAY_FOOTER_TEXT_PERCENT_CONFIG_KEY, "10"),
        (VR_OVERLAY_CONTENT_TEXT_PERCENT_CONFIG_KEY, "999"),
        (HMD_NOTIFICATION_TEXT_PERCENT_CONFIG_KEY, "125"),
        (VR_OVERLAY_FEED_ORDER_CONFIG_KEY, "newestBottom"),
        (VR_OVERLAY_SWITCH_COOLDOWN_MS_CONFIG_KEY, "9000"),
    ] {
        config.set_string(key, value).unwrap();
    }
    runtime.reconcile_current();
    let placement = runtime.current_runtime_config().wrist_placement;
    assert_eq!(placement.width_cm, 80);
    assert_eq!(placement.anchor, WristAnchor::Top);
    assert_eq!(placement.side_cm, -3);
    assert_eq!(placement.up_cm, 7);
    assert_eq!(placement.out_cm, -50);
    assert_eq!(placement.tilt_degrees, 30);
    assert_eq!(placement.max_height_cm, 25);
    let config = runtime.current_runtime_config();
    assert_eq!(config.render.canvas_width_px, 1024);
    assert_eq!(config.render.canvas_max_height_px, 320);
    assert_eq!(config.render.header_text_percent, 150);
    assert_eq!(config.render.footer_text_percent, 50);
    assert_eq!(config.render.content_text_percent, 200);
    assert_eq!(config.hmd.text_percent, 125);
    assert!(config.render.feed_newest_at_bottom);
    assert_eq!(config.wrist_switch_cooldown_ms, 5_000);
}

#[test]
fn tracker_disconnect_toasts_follow_their_own_switch_and_the_hmd_switch() {
    let (_dir, config, _) = test_runtime();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, true)
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_START_MODE_CONFIG_KEY, "steamvr")
        .unwrap();
    let services: Arc<dyn VrOverlayRuntimeServices> = Arc::new(TestServices {
        config: config.clone(),
        web: Arc::new(WebClient::new(NoopWebClientPort)),
        auth_scope: RuntimeAuthScope::new(),
        world_cache: Arc::new(WorldCache::new(MemoryWorldCachePort::default())),
        tasks: TaskSupervisor::new(),
        activity_router: ActivityRouter::new(),
        game_log: RuntimeSnapshot::default(),
        notes: HashMap::new(),
        friends: HashMap::new(),
        cached: HashMap::new(),
    });
    let runtime = Arc::new(VrOverlayRuntime::new_with_frame_producer_factory(
        true,
        Some(Arc::clone(&services)),
        load_runtime_config(services.as_ref()),
        Box::new(|| Box::<StaticWristFrameProducer>::default()),
    ));
    runtime.update_process_status(true, true);
    let disconnect = TrackerDisconnect {
        count: 1,
        battery_percent: Some(12),
    };
    let queued = || runtime.hmd_toasts.lock().unwrap().len();

    runtime.deliver_tracker_disconnect_toast(disconnect);
    assert_eq!(queued(), 1);

    runtime.clear_hmd_notifications();
    config
        .set_bool(HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    runtime.deliver_tracker_disconnect_toast(disconnect);
    assert_eq!(queued(), 0);

    config
        .set_bool(HMD_NOTIFICATION_TRACKER_DISCONNECT_CONFIG_KEY, true)
        .unwrap();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, false)
        .unwrap();
    runtime.reconcile_current();
    runtime.deliver_tracker_disconnect_toast(disconnect);
    assert_eq!(queued(), 0);
}

#[test]
fn the_startup_notice_waits_for_a_quiet_moment_and_shows_once_per_steamvr_session() {
    let (_dir, config, runtime) = test_runtime();
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, true)
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_START_MODE_CONFIG_KEY, "steamvr")
        .unwrap();
    config
        .set_string(HMD_NOTIFICATION_TIMEOUT_CONFIG_KEY, "30000")
        .unwrap();
    let services = Arc::clone(runtime.services.as_ref().unwrap());
    let runtime = VrOverlayRuntime::new_with_frame_producer_factory(
        true,
        Some(Arc::clone(&services)),
        load_runtime_config(services.as_ref()),
        Box::new(|| Box::<StaticWristFrameProducer>::default()),
    );
    runtime.update_process_status(false, true);
    let start = Instant::now();
    let advance = |seconds| {
        runtime.advance_startup_notice(true, start + Duration::from_secs(seconds));
    };
    let queued = || runtime.hmd_toasts.lock().unwrap().len();

    advance(0);
    runtime.deliver_tracker_disconnect_toast(TrackerDisconnect {
        count: 1,
        battery_percent: None,
    });
    advance(5);
    assert_eq!(queued(), 1);

    runtime.clear_hmd_notifications();
    advance(6);
    assert_eq!(queued(), 1);

    runtime.clear_hmd_notifications();
    advance(60);
    assert_eq!(queued(), 0);

    runtime.update_process_status(false, false);
    runtime.update_process_status(false, true);
    advance(100);
    advance(105);
    assert_eq!(queued(), 1);

    runtime.update_process_status(false, false);
    config
        .set_bool(HMD_NOTIFICATIONS_ENABLED_CONFIG_KEY, false)
        .unwrap();
    runtime.update_process_status(false, true);
    advance(200);
    advance(205);
    assert_eq!(queued(), 0);
}
