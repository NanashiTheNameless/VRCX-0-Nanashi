use std::rc::Rc;

use slint::{
    platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor},
    ComponentHandle, ModelRc, PhysicalSize, VecModel,
};

use crate::{OverlaySize, RgbaFrame, SubtitleSurfaceModel};

use super::platform::{create_component_window, pixel_count, render_fitting_height};
use super::surface::SlintSurfaceHost;
use super::{SubtitleItem, SubtitlePanel};

/// Fork: draws live subtitles, as tall as their text needs.
pub struct SlintSubtitleHost {
    base_size: OverlaySize,
    size: OverlaySize,
    window: Rc<MinimalSoftwareWindow>,
    component: SubtitlePanel,
    buffer: Vec<PremultipliedRgbaColor>,
}

impl SlintSurfaceHost for SlintSubtitleHost {
    type Model = SubtitleSurfaceModel;
    const LABEL: &'static str = "subtitle";

    fn new(size: OverlaySize) -> Result<Self, String> {
        let (component, window) = create_component_window(SubtitlePanel::new)?;
        window.set_size(PhysicalSize::new(size.width, size.height));
        component.show().map_err(|error| error.to_string())?;
        Ok(Self {
            base_size: size,
            size,
            window,
            component,
            buffer: vec![PremultipliedRgbaColor::default(); pixel_count(size)?],
        })
    }

    fn size(&self) -> OverlaySize {
        self.size
    }

    fn accepts_size(&self, size: OverlaySize) -> bool {
        self.base_size == size
    }

    fn model_size(model: &SubtitleSurfaceModel) -> OverlaySize {
        model.size
    }

    fn window(&self) -> &slint::Window {
        self.component.window()
    }

    fn write_model(&mut self, model: &SubtitleSurfaceModel) {
        self.component
            .set_text_scale(f32::from(model.text_percent) / 100.0);
        let items: Vec<SubtitleItem> = model
            .lines
            .iter()
            .map(|line| SubtitleItem {
                text: line.text.as_str().into(),
                translation: line.translation.as_str().into(),
            })
            .collect();
        self.component
            .set_items(ModelRc::new(VecModel::from(items)));
    }

    fn render_if_needed(&mut self) -> Option<RgbaFrame> {
        let component = &self.component;
        render_fitting_height(&self.window, &mut self.buffer, &mut self.size, || {
            (component.get_required_height().ceil() as u32).max(1)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{SlintSubtitleRenderer, SubtitleLine};

    use super::*;

    fn model(text: &str, translation: &str, text_percent: u8) -> SubtitleSurfaceModel {
        SubtitleSurfaceModel {
            size: OverlaySize::new(960, 200),
            text_percent,
            lines: vec![SubtitleLine {
                text: text.into(),
                translation: translation.into(),
            }],
        }
    }

    fn height(model: &SubtitleSurfaceModel) -> u32 {
        SlintSubtitleRenderer::new()
            .render(model)
            .unwrap()
            .size
            .height
    }

    #[test]
    fn subtitles_grow_with_their_text() {
        let short = height(&model("Hello there", "", 100));
        assert!(height(&model("Hello there", "Hallo zusammen", 100)) > short);
        assert!(height(&model(&"many words ".repeat(20), "", 100)) > short);
        assert!(height(&model("Hello there", "", 200)) > short);
    }

    #[test]
    fn only_the_text_background_is_drawn() {
        let frame = SlintSubtitleRenderer::new()
            .render(&model("Hi", "", 100))
            .unwrap();
        assert!(frame.data.iter().any(|value| *value != 0));
        let corner = &frame.data[..4];
        assert_eq!(corner, [0, 0, 0, 0]);
    }
}
