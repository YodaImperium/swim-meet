// gpui code is idiomatic with glob imports (`use gpui_kit::*`).
#![allow(clippy::wildcard_imports)]

mod app;
mod components;
mod modules;
mod theme;
mod views;

use gpui_kit::{component::ThemeMode, *};
use gpui_kit::component::Theme;

use app::SwimMeetApp;

fn main() {
    application().run(|cx| {
        init(cx);
        // Force dark mode; the kit ships light/dark themes and can follow the OS.
        Theme::change(ThemeMode::Dark, None, cx);

        let bounds = Bounds::centered(None, size(px(1200.0), px(760.0)), cx);
        open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("SwimMeet".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| SwimMeetApp::new()),
        )
        .expect("failed to open window");
    });
}
