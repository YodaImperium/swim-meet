//! Lookup/formatting helpers over meet-core's model, shared by all views.

use std::collections::HashMap;

use meet_core::model::{AthleteId, ClubId, Entry, Event, Meet};

pub use crate::logic::{format_time, gender_str, stroke_str};

/// Events keyed by their raw u32 id (the model's id newtypes don't derive
/// Hash/Eq; they are arena indices anyway).
pub fn events_by_id(meet: &Meet) -> HashMap<u32, &Event> {
    meet.sessions
        .iter()
        .flat_map(|s| &s.events)
        .map(|e| (e.id.0, e))
        .collect()
}

pub fn find_event(meet: &Meet, event_id: u32) -> Option<&Event> {
    meet.sessions
        .iter()
        .flat_map(|s| &s.events)
        .find(|e| e.id.0 == event_id)
}

pub fn find_entry(meet: &Meet, entry_id: u32) -> Option<&Entry> {
    meet.entries.get(entry_id as usize)
}

pub fn athlete_name(meet: &Meet, id: AthleteId) -> String {
    meet.athletes.get(id.0 as usize).map_or_else(
        || format!("#{}", id.0),
        |a| format!("{}, {}", a.last_name.trim(), a.first_name.trim()),
    )
}

pub fn club_code(meet: &Meet, id: ClubId) -> String {
    meet.clubs
        .get(id.0 as usize)
        .map_or_else(|| format!("#{}", id.0), |c| c.code.clone())
}

pub fn athlete_club(meet: &Meet, id: AthleteId) -> Option<ClubId> {
    meet.athletes.get(id.0 as usize).map(|a| a.club_id)
}

/// "WK 3 · 100 m Freestyle · W"
pub fn event_label(_meet: &Meet, event: &Event) -> String {
    format!(
        "WK {} · {} m {} · {}",
        event.number,
        event.distance_m,
        stroke_str(&event.stroke),
        gender_str(&event.gender)
    )
}

/// event id -> number of entries.
pub fn entry_counts(meet: &Meet) -> HashMap<u32, usize> {
    let mut counts = HashMap::new();
    for e in &meet.entries {
        *counts.entry(e.event_id.0).or_insert(0) += 1;
    }
    counts
}

/// Entries of one event, fastest seed first (unseeded last).
pub fn entries_of_event(meet: &Meet, event_id: u32) -> Vec<&Entry> {
    let mut entries: Vec<&Entry> = meet
        .entries
        .iter()
        .filter(|e| e.event_id.0 == event_id)
        .collect();
    entries.sort_by_key(|e| {
        let m = e.seed_time.millis;
        if m == 0 { u32::MAX } else { m }
    });
    entries
}
