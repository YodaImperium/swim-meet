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
    meet: Option<Meet<'static>>,
}

impl SwimMeetApp {
    pub fn new() -> Self {
        Self {
            screen: Screen::Home,
            meet: None,
        }
    }

    /// Called by the Import module once a file has been parsed successfully.
    #[allow(dead_code)] // wired up when the Import module lands
    pub fn load_meet(&mut self, meet: Meet<'static>) {
        self.meet = Some(meet);
        self.screen = Screen::Home;
    }

    pub(crate) fn open_module(&mut self, id: ModuleId) {
        self.screen = Screen::Module(id);
    }

    fn go_home(&mut self) {
        self.screen = Screen::Home;
    }

    pub(crate) fn meet(&self) -> Option<&Meet<'static>> {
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
