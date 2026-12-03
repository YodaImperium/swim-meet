use gpui_kit::{App, Hsla, IntoElement, Window, prelude::*, px, svg};

use crate::branding::LOGO_ASSET_PATH;

/// The `SwimMeet` logo as a drop-in UI element.
///
/// gpui rasterizes SVGs into an alpha mask and tints them with the element's
/// text color, so the logo is monochrome by design: it inherits the color of
/// its surroundings unless [`Logo::color`] overrides it.
#[derive(IntoElement)]
pub struct Logo {
    size: f32,
    color: Option<Hsla>,
}

impl Logo {
    /// Logo with the given edge length in logical pixels.
    pub fn new(size: f32) -> Self {
        Self { size, color: None }
    }

    /// Tint the logo with an explicit color instead of the inherited text color.
    pub fn color(mut self, color: impl Into<Hsla>) -> Self {
        self.color = Some(color.into());
        self
    }
}

impl RenderOnce for Logo {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let mut logo = svg()
            .path(LOGO_ASSET_PATH)
            .w(px(self.size))
            .h(px(self.size));
        if let Some(color) = self.color {
            logo = logo.text_color(color);
        }
        logo
    }
}
