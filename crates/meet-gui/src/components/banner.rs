use gpui_kit::{IntoElement, linear_color_stop, linear_gradient, prelude::*, *};

use crate::theme;

/// A decorative gradient banner painted with a raw `canvas` element.
///
/// This is the extension point for fancy graphics: the paint closure below
/// is the only place that touches the low-level drawing API, so module
/// views never have to. Swap it for waves, charts, animated scenes, ...
#[derive(IntoElement)]
pub struct Banner;

impl RenderOnce for Banner {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        canvas(
            |bounds, _window, _cx| bounds,
            |bounds, _, window, _cx| {
                window.paint_quad(fill(
                    bounds,
                    linear_gradient(
                        120.0,
                        linear_color_stop(rgb(theme::ACCENT_A), 0.0),
                        linear_color_stop(rgb(theme::ACCENT_B), 1.0),
                    ),
                ));
            },
        )
        .h(px(120.0))
        .w_full()
    }
}
