// gpui code is idiomatic with glob imports (`use gpui_kit::*`).
#![allow(clippy::wildcard_imports)]

mod app;
mod branding;
mod components;
mod import;
mod logic;
mod modules;
mod state;
mod theme;
mod views;

use gpui_kit::component::Theme;
use gpui_kit::{component::ThemeMode, *};

use app::SwimMeetApp;
use branding::AppAssets;

fn main() {
    application().with_assets(AppAssets).run(|cx| {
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
                // Groups the window under this app id in desktop environments
                // (Linux) and taskbars; the OS-level icon itself comes from
                // packaging, derived from assets/logo.svg.
                app_id: Some("com.swimmeet.app".to_string()),
                ..Default::default()
            },
            cx,
            |window, cx| cx.new(|cx| SwimMeetApp::new(window, cx)),
        )
        .expect("failed to open window");
        // Bring the app (and any panels it opens, e.g. the file picker) to the
        // front — without this, launched from a terminal the NSOpenPanel can
        // open behind the terminal window and look like it never opened.
        cx.activate(true);
    });
}
