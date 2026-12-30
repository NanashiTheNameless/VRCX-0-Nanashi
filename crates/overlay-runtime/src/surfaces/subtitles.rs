//! Fork: live subtitles in the headset, and the log the wrist menu shows.
use std::time::{Duration, Instant};

use vrcx_0_vr_overlay::{
    FeedAccent, FeedKind, FeedLine, FeedRelation, FeedSeverity, OverlaySize, OverlaySurfaceId,
    SubtitleLine, SubtitleSurfaceModel, SUBTITLE_SURFACE_ID,
};

use super::super::manager::VrOverlayManager;
use super::super::runtime::frame::{clear_slint_subtitle_renderer, render_slint_subtitle_frame};
use super::super::runtime::VrOverlayRuntime;
use super::super::service::HostVrOverlayService;

pub(crate) const SUBTITLE_PANEL_SIZE: OverlaySize = OverlaySize::new(960, 200);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SubtitleHudPosition {
    Top,
    Center,
    #[default]
    Bottom,
}

impl SubtitleHudPosition {
    /// Where the bottom edge sits; the text grows upward from it, so the
    /// bottom one stays above notifications at the bottom.
    pub(crate) fn bottom_edge_degrees(self) -> f32 {
        match self {
            Self::Top => 12.0,
            Self::Center => -3.0,
            Self::Bottom => -13.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleHudLine {
    pub text: String,
    pub translation: String,
    pub visible_until: Instant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleHud {
    pub position: SubtitleHudPosition,
    pub text_percent: u8,
    pub opacity_percent: u8,
    pub lines: Vec<SubtitleHudLine>,
}

/// Everything live subtitles show in VR; replaced as a whole on every change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubtitleView {
    /// `None` when subtitles are not running, which removes the surface.
    pub hud: Option<SubtitleHud>,
    /// Oldest first.
    pub log: Vec<WristSubtitleRow>,
}

#[derive(
    Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, specta::Type,
)]
#[serde(rename_all = "camelCase")]
pub struct WristSubtitleRow {
    pub created_at: i64,
    pub text: String,
    pub translation: String,
}

impl VrOverlayRuntime {
    pub fn set_subtitles(&self, view: SubtitleView) {
        let toggled = {
            let Ok(mut current) = self.subtitles.lock() else {
                return;
            };
            if *current == view {
                return;
            }
            let toggled = current.hud.is_some() != view.hud.is_some();
            *current = view;
            toggled
        };
        if toggled {
            // Adds or removes the surface.
            self.reconcile_current();
        } else {
            self.wake_refresh();
        }
    }

    pub(crate) fn subtitle_log(&self) -> Vec<WristSubtitleRow> {
        self.subtitles
            .lock()
            .map(|view| view.log.clone())
            .unwrap_or_default()
    }

    pub(crate) fn subtitle_hud(&self) -> Option<SubtitleHud> {
        self.subtitles.lock().ok()?.hud.clone()
    }

    /// Time until the next line has to disappear.
    pub(crate) fn subtitle_refresh_hint(&self, now: Instant) -> Option<Duration> {
        self.subtitles
            .lock()
            .ok()?
            .hud
            .as_ref()?
            .lines
            .iter()
            .filter(|line| line.visible_until > now)
            .map(|line| line.visible_until - now)
            .min()
    }

    pub(crate) fn push_subtitle_frame(
        &self,
        manager: &mut VrOverlayManager<HostVrOverlayService>,
        now: Instant,
    ) {
        let surface_id = OverlaySurfaceId::new(SUBTITLE_SURFACE_ID);
        let Some(hud) = self.subtitle_hud() else {
            return;
        };
        let Some(model) = subtitle_model(&hud, now) else {
            if let Err(error) = manager.hide_surface(&surface_id) {
                tracing::warn!(error = %error, "failed to hide the subtitle overlay");
            }
            clear_slint_subtitle_renderer();
            return;
        };
        let result = render_slint_subtitle_frame(&model).and_then(|frame| {
            manager
                .update_surface_frame(&surface_id, frame)
                .and_then(|()| {
                    manager.set_surface_alpha(&surface_id, f32::from(hud.opacity_percent) / 100.0)
                })
                .and_then(|()| manager.show_surface(&surface_id))
        });
        if let Err(error) = result {
            tracing::warn!(error = %error, "failed to show subtitles in the headset");
        }
    }
}

fn subtitle_model(hud: &SubtitleHud, now: Instant) -> Option<SubtitleSurfaceModel> {
    let lines: Vec<SubtitleLine> = hud
        .lines
        .iter()
        .filter(|line| line.visible_until > now)
        .map(|line| SubtitleLine {
            text: line.text.clone(),
            translation: line.translation.clone(),
        })
        .collect();
    (!lines.is_empty()).then_some(SubtitleSurfaceModel {
        size: SUBTITLE_PANEL_SIZE,
        text_percent: hud.text_percent,
        lines,
    })
}

/// Wrist rows for the newest subtitles. Feed rows hold one line, so longer
/// text continues on rows without a time, always in reading order.
pub(crate) fn subtitle_feed_rows(
    log: &[WristSubtitleRow],
    columns: usize,
    max_rows: usize,
    newest_at_bottom: bool,
    time_text: impl Fn(i64) -> String,
) -> Vec<FeedLine> {
    if log.is_empty() {
        return vec![row(String::new(), "No subtitles yet.".into(), false)];
    }
    let mut groups: Vec<Vec<FeedLine>> = Vec::new();
    let mut count = 0;
    for entry in log.iter().rev() {
        let translated = !entry.translation.is_empty();
        let mut lines: Vec<(String, bool)> = wrap(&entry.text, columns)
            .into_iter()
            .map(|line| (line, false))
            .collect();
        if translated {
            lines.extend(
                wrap(&entry.translation, columns)
                    .into_iter()
                    .map(|line| (line, true)),
            );
        }
        if count > 0 && count + lines.len() > max_rows {
            break;
        }
        count += lines.len();
        groups.push(
            lines
                .into_iter()
                .enumerate()
                .map(|(index, (line, translation))| {
                    let time = if index == 0 {
                        time_text(entry.created_at)
                    } else {
                        String::new()
                    };
                    row(time, line, translation)
                })
                .collect(),
        );
    }
    if newest_at_bottom {
        groups.reverse();
    }
    groups.into_iter().flatten().collect()
}

fn row(time_text: String, detail: String, translation: bool) -> FeedLine {
    FeedLine {
        time_text,
        kind: FeedKind::System,
        actor_text: String::new(),
        detail,
        relation: FeedRelation::None,
        severity: FeedSeverity::Normal,
        accent: if translation {
            FeedAccent::Online
        } else {
            FeedAccent::None
        },
        badges: Vec::new(),
        status_dot: None,
    }
}

/// The overlay font is monospaced; East Asian characters come from another
/// font and take about twice the room.
fn columns_of(character: char) -> usize {
    match u32::from(character) {
        0x1100..=0x115F
        | 0x2E80..=0xA4CF
        | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF
        | 0xFE30..=0xFE6F
        | 0xFF00..=0xFF60
        | 0xFFE0..=0xFFE6
        | 0x1F300..=0x1FAFF
        | 0x20000..=0x3FFFD => 2,
        _ => 1,
    }
}

fn wrap(text: &str, columns: usize) -> Vec<String> {
    let columns = columns.max(8);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for word in text.split_whitespace() {
        let width: usize = word.chars().map(columns_of).sum();
        if used > 0 && used + 1 + width <= columns {
            line.push(' ');
            line.push_str(word);
            used += 1 + width;
            continue;
        }
        if used > 0 {
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        // A word longer than a row, or text without spaces, is split anywhere.
        for character in word.chars() {
            let width = columns_of(character);
            if used + width > columns {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            line.push(character);
            used += width;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(created_at: i64, text: &str, translation: &str) -> WristSubtitleRow {
        WristSubtitleRow {
            created_at,
            text: text.into(),
            translation: translation.into(),
        }
    }

    fn rows(log: &[WristSubtitleRow], max_rows: usize, newest_at_bottom: bool) -> Vec<String> {
        subtitle_feed_rows(log, 12, max_rows, newest_at_bottom, |time| time.to_string())
            .into_iter()
            .map(|row| format!("{}|{}", row.time_text, row.detail))
            .collect()
    }

    #[test]
    fn long_subtitles_continue_on_rows_without_a_time() {
        let log = [entry(1, "one", ""), entry(2, "hello there friend", "hallo")];
        assert_eq!(
            rows(&log, 24, false),
            ["2|hello there", "|friend", "|hallo", "1|one"]
        );
        assert_eq!(
            rows(&log, 24, true),
            ["1|one", "2|hello there", "|friend", "|hallo"]
        );
    }

    #[test]
    fn the_oldest_subtitles_are_left_out_whole() {
        let log = [entry(1, "hello there friend", ""), entry(2, "two", "")];
        assert_eq!(rows(&log, 2, false), ["2|two"]);
    }

    #[test]
    fn text_without_spaces_is_split_to_fit() {
        assert_eq!(
            wrap("あいうえおかきくけこ", 8),
            ["あいうえ", "おかきく", "けこ"]
        );
        assert_eq!(wrap("abcdefghij kl", 8), ["abcdefgh", "ij kl"]);
        assert!(wrap("  ", 8).is_empty());
    }

    #[test]
    fn an_empty_log_says_so() {
        assert_eq!(rows(&[], 24, false), ["|No subtitles yet."]);
    }

    #[test]
    fn expired_lines_leave_the_headset() {
        let now = Instant::now();
        let mut hud = SubtitleHud {
            position: SubtitleHudPosition::Bottom,
            text_percent: 100,
            opacity_percent: 90,
            lines: vec![
                SubtitleHudLine {
                    text: "old".into(),
                    translation: String::new(),
                    visible_until: now,
                },
                SubtitleHudLine {
                    text: "new".into(),
                    translation: String::new(),
                    visible_until: now + Duration::from_secs(1),
                },
            ],
        };
        let model = subtitle_model(&hud, now).unwrap();
        assert_eq!(model.lines.len(), 1);
        assert_eq!(model.lines[0].text, "new");
        hud.lines.pop();
        assert!(subtitle_model(&hud, now).is_none());
    }
}
