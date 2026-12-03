use gpui_kit::{
    AnyElement, Context, Window,
    component::{
        label::Label,
        sidebar::{Sidebar, SidebarMenu, SidebarMenuItem},
    },
    div,
    prelude::*,
    rgb,
};
use meet_core::model::Meet;

use crate::components::logo::Logo;
use crate::import::{ImportOutcome, detect_codec};
use crate::modules::{MODULES, ModuleId};
use crate::theme;
use crate::views;

/// Which screen the content area is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Module(ModuleId),
}

/// Root view of the app: a sidebar with the module list on the left and the
/// current module's view on the right. Owns the loaded meet (filled in by
/// the Import module once the codecs land).
pub struct SwimMeetApp {
    screen: Screen,
    meet: Option<Meet>,
    import: Option<ImportOutcome>,
    import_busy: bool,
}

impl SwimMeetApp {
    pub fn new() -> Self {
        Self {
            screen: Screen::Home,
            meet: None,
            import: None,
            import_busy: false,
        }
    }

    /// Called by the Import module once a file has been parsed successfully.
    pub fn load_meet(&mut self, meet: Meet) {
        self.meet = Some(meet);
    }

    pub(crate) fn import_outcome(&self) -> Option<&ImportOutcome> {
        self.import.as_ref()
    }

    pub(crate) fn import_busy(&self) -> bool {
        self.import_busy
    }

    /// Kicks off the OS file picker, then reads + parses the chosen file off
    /// the UI thread. Called from the Import module's button.
    pub(crate) fn start_import(&mut self, cx: &mut Context<Self>) {
        if self.import_busy {
            return;
        }
        self.import_busy = true;
        // Request the dialog synchronously here in the click handler: we are on
        // the main thread and the app is properly borrowed, which is the only
        // context in which the macOS backend reliably raises the panel.
        // (Calling it from inside a spawned task left the panel unraised.)
        let rx = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select a meet file".into()),
        });
        eprintln!("[import] picker requested");
        // The task MUST be detached: dropping a gpui Task cancels the future,
        // which would abort the import right after the click handler returns.
        cx.spawn(async move |this, cx| {
            let picked = rx.await.ok().and_then(std::result::Result::ok).flatten();
            eprintln!("[import] file picker returned: {}", picked.is_some());
            let Some(path) = picked.and_then(|v| v.into_iter().next()) else {
                let _ = this.update(cx, |app, cx| {
                    app.import_busy = false;
                    cx.notify();
                });
                return;
            };
            eprintln!("[import] chosen: {}", path.display());
            let outcome = cx
                .background_spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                    let size = bytes.len();
                    let codec = detect_codec(&path, &bytes)?;
                    match codec.parse(&bytes, &meet_core::ParseOptions::default()) {
                        Ok(report) => Ok(crate::import::ImportOutcome::from_report(path, size, report)),
                        Err(err) => Ok((crate::import::ImportOutcome::from_error(path, size, err), None)),
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.import_busy = false;
                match outcome {
                    Ok((outcome, meet)) => {
                        if let Some(meet) = meet {
                            app.load_meet(meet);
                        }
                        app.import = Some(outcome);
                    }
                    Err(msg) => {
                        app.import = Some(crate::import::ImportOutcome::failed(
                            std::path::PathBuf::new(),
                            msg,
                        ));
                    }
                }
                cx.notify(); // async completion: repaint the window explicitly
            });
        })
        .detach();
    }

    pub(crate) fn open_module(&mut self, id: ModuleId) {
        self.screen = Screen::Module(id);
    }

    fn go_home(&mut self) {
        self.screen = Screen::Home;
    }

    pub(crate) fn meet(&self) -> Option<&Meet> {
        self.meet.as_ref()
    }

    /// One-line summary shown on the home screen.
    pub(crate) fn meet_summary(&self) -> Option<String> {
        self.meet.as_ref().map(|meet| {
            format!(
                "{} — {} clubs, {} athletes, {} sessions, {} entries, {} results",
                meet.name,
                meet.clubs.len(),
                meet.athletes.len(),
                meet.sessions.len(),
                meet.entries.len(),
                meet.results.len()
            )
        })
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = self.screen;
        let mut menu = SidebarMenu::new().child(
            SidebarMenuItem::new("Home")
                .active(matches!(screen, Screen::Home))
                .on_click(cx.listener(|this, _event, _window, _cx| this.go_home())),
        );
        for module in MODULES {
            let id = module.id;
            menu = menu.child(
                SidebarMenuItem::new(module.title)
                    .active(screen == Screen::Module(id))
                    .on_click(cx.listener(move |this, _event, _window, _cx| {
                        this.open_module(id);
                    })),
            );
        }

        Sidebar::new("main-sidebar")
            .header(
                div()
                    .p_4()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_3()
                    .child(Logo::new(28.0).color(rgb(theme::ACCENT_A)))
                    .child(
                        Label::new("SwimMeet")
                            .text_xl()
                            .font_weight(gpui_kit::FontWeight::BOLD),
                    ),
            )
            .children(std::iter::once(menu))
    }
}

impl Default for SwimMeetApp {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for SwimMeetApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = self.screen;
        let content: AnyElement = match screen {
            Screen::Home => views::home(self, cx),
            Screen::Module(id) => views::module(id, self, cx),
        };

        div()
            .size_full()
            .flex()
            .flex_row()
            .bg(rgb(theme::SURFACE))
            .text_color(rgb(theme::TEXT))
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .h_full()
                    .overflow_y_scroll()
                    .child(content),
            )
    }
}
