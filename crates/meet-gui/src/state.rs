//! UI state shared across module screens: row selections, the athlete search
//! field, the settings selects, and the persisted-in-memory app settings.

use gpui_kit::Entity;
use gpui_kit::component::input::InputState;
use gpui_kit::component::searchable_list::SearchableVec;
use gpui_kit::component::select::SelectState;

/// App settings surfaced in the Settings module.
#[derive(Debug, Clone, Copy)]
pub struct AppSettings {
    pub dark: bool,
    pub follow_system: bool,
    /// Lanes per heat used when seeding heats.
    pub lane_count: u8,
    pub default_course_25m: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            dark: true,
            follow_system: false,
            lane_count: 8,
            default_course_25m: true,
        }
    }
}

pub type LaneSelectState = SelectState<SearchableVec<String>>;
pub type CourseSelectState = SelectState<SearchableVec<String>>;

/// Transient UI state (selections, search text, widget entities).
pub struct UiState {
    pub selected_club: Option<u32>,
    pub selected_athlete: Option<u32>,
    pub selected_event: Option<u32>,
    pub selected_entry: Option<u32>,
    pub selected_report: Option<crate::views::reports::ReportKind>,
    pub search_text: String,
    pub athlete_search: Option<Entity<InputState>>,
    pub lane_select: Option<Entity<LaneSelectState>>,
    pub course_select: Option<Entity<CourseSelectState>>,
    pub settings: AppSettings,
}

impl UiState {
    pub fn new() -> Self {
        Self {
            selected_club: None,
            selected_athlete: None,
            selected_event: None,
            selected_entry: None,
            selected_report: None,
            search_text: String::new(),
            athlete_search: None,
            lane_select: None,
            course_select: None,
            settings: AppSettings::default(),
        }
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self::new()
    }
}
