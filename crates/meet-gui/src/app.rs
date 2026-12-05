use gpui_kit::{
    AnyElement, Context, Window,
    component::{
        IndexPath,
        input::{InputEvent, InputState},
        label::Label,
        searchable_list::SearchableVec,
        select::{SelectEvent, SelectState},
        sidebar::{Sidebar, SidebarMenu, SidebarMenuItem},
    },
    div,
    prelude::*,
    rgb,
};
use meet_core::model::Meet;

use std::path::PathBuf;

use crate::components::logo::Logo;
use crate::import::{ImportOptions, ImportOutcome, ParseAttempt, detect_codec, parse_safely};
use crate::logic::seeding;
use crate::modules::{MODULES, ModuleId};
use crate::state::{DraftStatus, UiState};
use crate::theme;
use crate::views;

gpui_kit::actions!(swimmeet, [OpenFile, GoHome, SeedHeats]);

/// Which screen the content area is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Home,
    Module(ModuleId),
}

/// Root view of the app: a sidebar with the module list on the left and the
/// current module's view on the right. Owns the loaded meet, the Import
/// module's state, and the shared UI state (selections, search, settings).
pub struct SwimMeetApp {
    screen: Screen,
    meet: Option<Meet>,
    import: Option<ImportOutcome>,
    import_busy: bool,
    import_options: ImportOptions,
    ui: UiState,
}

impl SwimMeetApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut app = Self {
            screen: Screen::Home,
            meet: None,
            import: None,
            import_busy: false,
            import_options: ImportOptions::default(),
            ui: UiState::new(),
        };
        cx.bind_keys(vec![
            gpui_kit::KeyBinding::new("ctrl-o", OpenFile, None),
            gpui_kit::KeyBinding::new("ctrl-shift-h", GoHome, None),
            gpui_kit::KeyBinding::new("f5", SeedHeats, None),
        ]);
        app.init_widgets(window, cx);
        app
    }

    /// Create the text inputs / selects owned by the app and subscribe them to
    /// the UI state (search text, result draft, settings).
    fn init_widgets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let athlete_search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Search athletes..."));
        let lane_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    "4".to_string(),
                    "5".to_string(),
                    "6".to_string(),
                    "7".to_string(),
                    "8".to_string(),
                    "9".to_string(),
                    "10".to_string(),
                ]),
                Some(IndexPath::new(4)), // "8"
                window,
                cx,
            )
        });
        let course_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["25 m".to_string(), "50 m".to_string()]),
                Some(IndexPath::new(0)),
                window,
                cx,
            )
        });
        let result_time_input = cx.new(|cx| InputState::new(window, cx).placeholder("1:23,45"));
        let dq_code_input = cx.new(|cx| InputState::new(window, cx).placeholder("DQ code"));
        let result_status_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    "OK".to_string(),
                    "DQ".to_string(),
                    "DNS".to_string(),
                    "DNF".to_string(),
                ]),
                Some(IndexPath::new(0)),
                window,
                cx,
            )
        });

        self.ui.athlete_search = Some(athlete_search.clone());
        self.ui.lane_select = Some(lane_select.clone());
        self.ui.course_select = Some(course_select.clone());
        self.ui.result_time_input = Some(result_time_input.clone());
        self.ui.dq_code_input = Some(dq_code_input.clone());
        self.ui.result_status_select = Some(result_status_select.clone());

        cx.subscribe(&athlete_search, |this, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.ui.search_text = state.read(cx).value().to_string();
            }
        })
        .detach();
        cx.subscribe(
            &lane_select,
            |this, _state, event: &SelectEvent<SearchableVec<String>>, _cx| {
                if let SelectEvent::Confirm(Some(value)) = event
                    && let Ok(n) = value.parse::<u8>()
                {
                    this.ui.settings.lane_count = n;
                }
            },
        )
        .detach();
        cx.subscribe(
            &course_select,
            |this, _state, event: &SelectEvent<SearchableVec<String>>, _cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.ui.settings.default_course_25m = value == "25 m";
                }
            },
        )
        .detach();
        cx.subscribe(&result_time_input, |this, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.ui.draft_time = state.read(cx).value().to_string();
                this.ui.draft_error = None;
            }
        })
        .detach();
        cx.subscribe(&dq_code_input, |this, state, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                this.ui.draft_dq_code = state.read(cx).value().to_string();
            }
        })
        .detach();
        cx.subscribe(
            &result_status_select,
            |this, _state, event: &SelectEvent<SearchableVec<String>>, _cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.ui.draft_status = match value.as_str() {
                        "DQ" => DraftStatus::Dq,
                        "DNS" => DraftStatus::Dns,
                        "DNF" => DraftStatus::Dnf,
                        _ => DraftStatus::Official,
                    };
                }
            },
        )
        .detach();
    }

    /// Seed the currently selected event with the configured lane count.
    pub(crate) fn seed_selected_event(&mut self) {
        let ev = self.ui.selected_event;
        let lanes = self.ui.settings.lane_count as usize;
        if let (Some(ev), Some(meet)) = (ev, self.meet_mut()) {
            seeding::seed_event(meet, ev, lanes);
        }
    }

    /// Called by the Import module once a file has been parsed successfully.
    pub fn load_meet(&mut self, meet: Meet) {
        self.meet = Some(meet);
    }

    pub(crate) fn meet(&self) -> Option<&Meet> {
        self.meet.as_ref()
    }

    pub(crate) fn meet_mut(&mut self) -> Option<&mut Meet> {
        self.meet.as_mut()
    }

    pub(crate) fn ui(&self) -> &UiState {
        &self.ui
    }

    pub(crate) fn ui_mut(&mut self) -> &mut UiState {
        &mut self.ui
    }

    pub(crate) fn import_outcome(&self) -> Option<&ImportOutcome> {
        self.import.as_ref()
    }

    pub(crate) fn import_busy(&self) -> bool {
        self.import_busy
    }

    pub(crate) fn import_options(&self) -> &ImportOptions {
        &self.import_options
    }

    pub(crate) fn import_options_mut(&mut self) -> &mut ImportOptions {
        &mut self.import_options
    }

    /// Kicks off the OS file picker, then imports the chosen file.
    /// Called from the Import module's button.
    pub(crate) fn start_import(&mut self, cx: &mut Context<Self>) {
        if self.import_busy {
            return;
        }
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
            if let Some(path) = picked.and_then(|v| v.into_iter().next()) {
                eprintln!("[import] chosen: {}", path.display());
                let _ = this.update(cx, |app, cx| app.import_file(path, cx));
            }
        })
        .detach();
    }

    /// Read + parse `path` off the UI thread with the current import options,
    /// then store the outcome (and the meet, on success). Also called for
    /// drag & drop. A panicking codec (WIP in meet-core) is reported as a
    /// failure, never crashes the app.
    pub(crate) fn import_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.import_busy {
            return;
        }
        self.import_busy = true;
        let options = self.import_options.to_parse_options();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                    let size = bytes.len();
                    let codec = detect_codec(&path, &bytes)?;
                    match parse_safely(codec, &bytes, &options) {
                        ParseAttempt::Ok(report) => {
                            Ok(ImportOutcome::from_report(path, size, codec.name(), report))
                        }
                        ParseAttempt::Failed(err) => Ok((
                            ImportOutcome::from_error(path, size, codec.name(), err),
                            None,
                        )),
                        ParseAttempt::Panicked => Ok((
                            ImportOutcome::failed(
                                path,
                                codec.name(),
                                format!(
                                    "the {} parser is not implemented yet (panicked on this input)",
                                    codec.name()
                                ),
                            ),
                            None,
                        )),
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
                        app.import = Some(ImportOutcome::failed(PathBuf::new(), "-", msg));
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

impl Render for SwimMeetApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = self.screen;
        let content: AnyElement = match screen {
            Screen::Home => views::home(self, cx),
            Screen::Module(id) => views::module(id, self, cx),
        };

        div()
            .id("app-root")
            .size_full()
            .flex()
            .flex_row()
            .bg(rgb(theme::SURFACE))
            .text_color(rgb(theme::TEXT))
            // Drag & drop a meet file anywhere onto the window to import it.
            .on_drop(
                cx.listener(|this, paths: &gpui_kit::ExternalPaths, _window, cx| {
                    if let Some(path) = paths.paths().first().cloned() {
                        this.import_file(path, cx);
                    }
                }),
            )
            .on_action(cx.listener(|this, _: &OpenFile, _window, cx| this.start_import(cx)))
            .on_action(cx.listener(|this, _: &GoHome, _window, _cx| this.go_home()))
            .on_action(cx.listener(|this, _: &SeedHeats, _window, cx| {
                this.seed_selected_event();
                cx.notify();
            }))
            .child(self.render_sidebar(cx))
            .child(
                div()
                    .id("content")
                    .flex_1()
                    .h_full()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(content),
            )
    }
}
