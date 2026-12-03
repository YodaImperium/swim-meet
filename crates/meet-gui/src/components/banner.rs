use gpui_kit::{
    Bounds, IntoElement, TransformationMatrix, linear_color_stop, linear_gradient, point,
    prelude::*, px, rgb, size, *,
};

use crate::branding::{LOGO_ASSET_PATH, LOGO_SVG};
use crate::theme;

/// A decorative gradient banner with the app logo, painted with a raw
/// `canvas` element.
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
            |bounds, _, window, cx| {
                window.paint_quad(fill(
                    bounds,
                    linear_gradient(
                        120.0,
                        linear_color_stop(rgb(theme::ACCENT_A), 0.0),
                        linear_color_stop(rgb(theme::ACCENT_B), 1.0),
                    ),
                ));

                // Logo on the right, vertically centered, tinted white so it
                // reads on the gradient.
                let pad = px(20.0);
                let side = bounds.size.height - pad * 2.0;
                let origin = point(bounds.size.width - side - pad, pad);
                let _ = window.paint_svg(
                    Bounds::new(origin, size(side, side)),
                    LOGO_ASSET_PATH.into(),
                    Some(LOGO_SVG),
                    TransformationMatrix::default(),
                    rgb(0xff_ff_ff).into(),
                    cx,
                );
            },
        )
        .h(px(120.0))
        .w_full()
    }
}
