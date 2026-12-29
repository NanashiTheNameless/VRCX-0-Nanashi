use crate::OverlaySize;

/// Fork: the newest live subtitles, oldest first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SubtitleSurfaceModel {
    pub size: OverlaySize,
    pub text_percent: u8,
    pub lines: Vec<SubtitleLine>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubtitleLine {
    pub text: String,
    /// Empty when there is none to show.
    pub translation: String,
}
