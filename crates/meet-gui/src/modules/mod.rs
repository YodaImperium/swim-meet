//! Registry of the app's modules. The sidebar lists one entry per module;
//! each module is one functional area of meet management. Module screens
//! live in `views.rs` and are placeholders until implemented.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleId {
    Import,
    MeetInfo,
    Clubs,
    Athletes,
    Entries,
    Heats,
    Results,
    Reports,
    Settings,
}

pub struct ModuleInfo {
    pub id: ModuleId,
    pub title: &'static str,
    pub description: &'static str,
}

pub const MODULES: &[ModuleInfo] = &[
    ModuleInfo {
        id: ModuleId::Import,
        title: "Import",
        description: "Load a meet file (DSV8, LENEX, SDIF) and parse it into the workspace.",
    },
    ModuleInfo {
        id: ModuleId::MeetInfo,
        title: "Meet",
        description: "Meet info: name, course, sessions, events.",
    },
    ModuleInfo {
        id: ModuleId::Clubs,
        title: "Clubs",
        description: "Participating clubs and their athletes.",
    },
    ModuleInfo {
        id: ModuleId::Athletes,
        title: "Athletes",
        description: "Athlete registry: names, club, birth year, gender.",
    },
    ModuleInfo {
        id: ModuleId::Entries,
        title: "Entries",
        description: "Entries per event with seed times.",
    },
    ModuleInfo {
        id: ModuleId::Heats,
        title: "Heats & Lanes",
        description: "Seeding, heat composition and lane assignment.",
    },
    ModuleInfo {
        id: ModuleId::Results,
        title: "Results",
        description: "Race results, splits, DQ/DNS codes.",
    },
    ModuleInfo {
        id: ModuleId::Reports,
        title: "Reports",
        description: "Start lists, entry lists, result sheets and exports.",
    },
    ModuleInfo {
        id: ModuleId::Settings,
        title: "Settings",
        description: "Application and meet defaults.",
    },
];

impl ModuleInfo {
    pub fn get(id: ModuleId) -> &'static ModuleInfo {
        MODULES.iter().find(|m| m.id == id).expect("known module")
    }
}
