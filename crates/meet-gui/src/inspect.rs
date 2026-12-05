//! Read-only inspection views over the parsed `Meet`, one per module.
//! Everything renders through the tiny [`table`] helper; when a collection
//! is empty the view says so instead of showing a placeholder wall.

use std::collections::HashMap;

use gpui_kit::{AnyElement, div, prelude::*, rgb};
use meet_core::model::{
    Athlete, AthleteId, Course, Event, Gender, Meet, ResultStatus, Stroke, SwimTime,
};

use crate::app::SwimMeetApp;
use crate::theme;

/// `SwimTime` as `m:ss,cc` (or `h:mm:ss,cc`), DSV style with decimal comma.
pub fn format_time(t: SwimTime) -> String {
    let millis = t.millis;
    let hours = millis / 3_600_000;
    let mins = (millis % 3_600_000) / 60_000;
    let secs = (millis % 60_000) / 1_000;
    let centis = (millis % 1_000) / 10;
    if hours > 0 {
        format!("{hours}:{mins:02}:{secs:02},{centis:02}")
    } else {
        format!("{mins}:{secs:02},{centis:02}")
    }
}

fn gender_str(g: &Gender) -> &'static str {
    match g {
        Gender::Female => "W",
        Gender::Male => "M",
        Gender::Other => "X",
    }
}

fn stroke_str(s: &Stroke) -> &'static str {
    match s {
        Stroke::Back => "R",
        Stroke::Breast => "B",
        Stroke::Fly => "S",
        Stroke::Freestyle => "F",
        Stroke::IM => "L",
        Stroke::Special => "?",
    }
}

fn course_str(c: &Course) -> &'static str {
    match c {
        Course::Short25m => "25 m",
        Course::M50 => "50 m",
    }
}

/// Minimal table: bold header row with a bottom border, then one row per entry.
pub fn table(headers: &[&'static str], rows: Vec<Vec<String>>) -> AnyElement {
    let header = div()
        .flex()
        .flex_row()
        .gap_6()
        .pb_1()
        .border_b_1()
        .border_color(rgb(theme::BORDER))
        .children(headers.iter().map(|h| {
            div()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(*h)
        }));
    let body = div()
        .flex()
        .flex_col()
        .children(rows.into_iter().map(|row| {
            div()
                .flex()
                .flex_row()
                .gap_6()
                .py_1()
                .children(row.into_iter().map(|cell| div().text_sm().child(cell)))
        }));
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(header)
        .child(body)
        .into_any_element()
}

fn empty(msg: &str) -> AnyElement {
    div()
        .text_sm()
        .text_color(rgb(theme::MUTED))
        .child(msg.to_string())
        .into_any_element()
}

fn no_meet() -> AnyElement {
    empty("No meet loaded — import a file first (Import module).")
}

// Keyed by the raw u32 because the model's id newtypes don't derive Hash/Eq
// (meet-core is off-limits for GUI work); the ids are arena indices anyway.
fn events_by_id(meet: &Meet) -> HashMap<u32, &Event> {
    meet.sessions
        .iter()
        .flat_map(|s| &s.events)
        .map(|e| (e.id.0, e))
        .collect()
}

fn athlete_name(meet: &Meet, id: AthleteId) -> String {
    meet.athletes.get(id.0 as usize).map_or_else(
        || format!("#{}", id.0),
        |a| format!("{}, {}", a.last_name.trim(), a.first_name.trim()),
    )
}

fn club_code(meet: &Meet, id: meet_core::model::ClubId) -> String {
    meet.clubs
        .get(id.0 as usize)
        .map_or_else(|| format!("#{}", id.0), |c| c.code.clone())
}

pub fn meet_info(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return no_meet();
    };
    let mut col = div().flex().flex_col().gap_4();
    col = col.child(table(
        &["Property", "Value"],
        vec![
            vec!["Name".into(), meet.name.clone()],
            vec!["Course".into(), course_str(&meet.course).to_string()],
            vec!["Clubs".into(), meet.clubs.len().to_string()],
            vec!["Athletes".into(), meet.athletes.len().to_string()],
            vec!["Sessions".into(), meet.sessions.len().to_string()],
            vec!["Entries".into(), meet.entries.len().to_string()],
            vec!["Results".into(), meet.results.len().to_string()],
        ],
    ));
    if !meet.sessions.is_empty() {
        col = col.child(table(
            &["Session", "Date"],
            meet.sessions
                .iter()
                .map(|s| vec![s.number.to_string(), s.date.to_string()])
                .collect(),
        ));
        let events: Vec<Vec<String>> = meet
            .sessions
            .iter()
            .flat_map(|s| s.events.iter().map(move |e| (s.number, e)))
            .map(|(sn, e)| {
                vec![
                    sn.to_string(),
                    e.number.to_string(),
                    format!("{} m", e.distance_m),
                    stroke_str(&e.stroke).to_string(),
                    gender_str(&e.gender).to_string(),
                ]
            })
            .collect();
        if !events.is_empty() {
            col = col.child(table(
                &["Session", "Event", "Distance", "Stroke", "Gender"],
                events,
            ));
        }
    }
    col.into_any_element()
}

pub fn clubs(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return no_meet();
    };
    if meet.clubs.is_empty() {
        return empty("No clubs parsed.");
    }
    table(
        &["Code", "Name", "Nation", "LSN"],
        meet.clubs
            .iter()
            .map(|c| {
                vec![
                    c.code.clone(),
                    c.name.trim().to_string(),
                    String::from_utf8_lossy(&c.nation).into_owned(),
                    c.parent.clone(),
                ]
            })
            .collect(),
    )
}

pub fn athletes(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return no_meet();
    };
    if meet.athletes.is_empty() {
        return empty("No athletes parsed.");
    }
    table(
        &["Start no.", "Name", "Club", "Year", "G"],
        meet.athletes
            .iter()
            .map(|a: &Athlete| {
                vec![
                    a.start_no.to_string(),
                    format!("{}, {}", a.last_name.trim(), a.first_name.trim()),
                    club_code(meet, a.club_id),
                    a.birth_year.to_string(),
                    gender_str(&a.gender).to_string(),
                ]
            })
            .collect(),
    )
}

pub fn entries(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return no_meet();
    };
    if meet.entries.is_empty() {
        return empty("No entries parsed.");
    }
    let events = events_by_id(meet);
    table(
        &["Event", "Athlete", "Seed time", "Heat/Lane"],
        meet.entries
            .iter()
            .map(|e| {
                let ev = events.get(&e.event_id.0);
                vec![
                    ev.map_or_else(|| format!("#{}", e.event_id.0), |ev| ev.number.to_string()),
                    athlete_name(meet, e.athlete_id),
                    format_time(e.seed_time),
                    e.heat_lane
                        .map_or_else(String::new, |(heat, lane)| format!("{heat}/{lane}")),
                ]
            })
            .collect(),
    )
}

pub fn heats(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return no_meet();
    };
    let rows: Vec<Vec<String>> = meet
        .sessions
        .iter()
        .flat_map(|s| s.events.iter().map(move |e| (s.number, e)))
        .filter(|(_, e)| !e.heats.is_empty())
        .flat_map(|(sn, e)| {
            e.heats.iter().map(move |h| {
                vec![
                    sn.to_string(),
                    e.number.to_string(),
                    h.number.to_string(),
                    format!("{} lanes", h.lanes.len()),
                ]
            })
        })
        .collect();
    if rows.is_empty() {
        return empty("No heats assigned yet.");
    }
    table(&["Session", "Event", "Heat", "Lanes"], rows)
}

pub fn results(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return no_meet();
    };
    if meet.results.is_empty() {
        return empty("No results parsed.");
    }
    let events = events_by_id(meet);
    let entry_event = |id: meet_core::model::EntryId| -> String {
        meet.entries
            .get(id.0 as usize)
            .and_then(|e| events.get(&e.event_id.0))
            .map_or_else(String::new, |e| e.number.to_string())
    };
    table(
        &["Event", "Athlete", "Status", "Time"],
        meet.results
            .iter()
            .map(|r| {
                let entry = meet.entries.get(r.entry_id.0 as usize);
                let athlete = entry.map_or_default(|e| athlete_name(meet, e.athlete_id));
                let status = match &r.status {
                    ResultStatus::Official => "OK".to_string(),
                    ResultStatus::Disqualified(code) => format!("DQ {}", code.0),
                    ResultStatus::Dns => "DNS".to_string(),
                    ResultStatus::Dnf => "DNF".to_string(),
                };
                vec![
                    entry.map_or_default(|e| entry_event(e.id)),
                    athlete,
                    status,
                    r.final_time.map_or_else(String::new, format_time),
                ]
            })
            .collect(),
    )
}
