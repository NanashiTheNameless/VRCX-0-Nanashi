mod badge;
mod desktop_widget;
mod hmd;
mod platform;
mod subtitles;
mod surface;
mod wrist;

slint::include_modules!();

pub use desktop_widget::SlintDesktopWidgetHost;
pub use hmd::SlintHmdHost;
pub use subtitles::SlintSubtitleHost;
pub use surface::{
    SlintHmdRenderer, SlintSubtitleRenderer, SlintSurfaceHost, SlintSurfaceRenderer,
    SlintWristRenderer,
};
pub use wrist::SlintWristHost;

#[cfg(test)]
mod tests;
