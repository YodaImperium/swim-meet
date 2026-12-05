//! Plain-text report generation (start lists, result sheets, entry lists).
//! Pure functions over the model; the Reports view renders these as previews,
//! and a PDF/print pipeline can consume the same text later.

use std::fmt::Write as _;

use meet_core::model::{ClubId, Event, Meet, ResultStatus};

use super::{format_time, gender_str, ranking::rank_event, stroke_str};

fn event_label(_meet: &Meet, event: &Event) -> String {
    format!(
        "Event {} — {} m {} {}",
        event.number,
        event.distance_m,
        stroke_str(&event.stroke),
        gender_str(&event.gender)
    )
}

fn athlete_name(meet: &Meet, entry: &meet_core::model::Entry) -> String {
    meet.athletes.get(entry.athlete_id.0 as usize).map_or_else(
        || format!("#{}", entry.athlete_id.0),
        |a| format!("{}, {}", a.last_name.trim(), a.first_name.trim()),
    )
}

fn club_code(meet: &Meet, club_id: ClubId) -> String {
    meet.clubs
        .get(club_id.0 as usize)
        .map_or_else(|| format!("#{}", club_id.0), |c| c.code.clone())
}

fn find_event(meet: &Meet, event_id: u32) -> Option<&Event> {
    meet.sessions
        .iter()
        .flat_map(|s| &s.events)
        .find(|e| e.id.0 == event_id)
}

/// Start list for one event: heats with lane assignments and seed times.
pub fn start_list(meet: &Meet, event_id: u32) -> String {
    let mut out = String::new();
    let Some(event) = find_event(meet, event_id) else {
        return format!("event #{event_id} not found\n");
    };
    let _ = writeln!(out, "START LIST — {}", event_label(meet, event));
    let _ = writeln!(out, "{}", meet.name);
    if event.heats.is_empty() {
        let _ = writeln!(out, "\n(no heats assigned yet — use Heats & Lanes to seed)");
    }
    for heat in &event.heats {
        let _ = writeln!(out, "\nHeat {}", heat.number);
        for (lane_ix, slot) in heat.lanes.iter().enumerate() {
            let Some(entry_id) = slot else {
                let _ = writeln!(out, "  lane {:>2}: -", lane_ix + 1);
                continue;
            };
            let Some(entry) = meet.entries.get(entry_id.0 as usize) else {
                continue;
            };
            let name = athlete_name(meet, entry);
            let club = meet
                .athletes
                .get(entry.athlete_id.0 as usize)
                .map_or_else(String::new, |a| club_code(meet, a.club_id));
            let seed = if entry.seed_time.millis == 0 {
                "-".to_string()
            } else {
                format_time(entry.seed_time)
            };
            let _ = writeln!(
                out,
                "  lane {:>2}: {:<30} {:<8} seed {seed}",
                lane_ix + 1,
                name,
                club
            );
        }
    }
    out
}

/// Result sheet for one event: ranking with times and statuses.
pub fn result_sheet(meet: &Meet, event_id: u32) -> String {
    let mut out = String::new();
    let Some(event) = find_event(meet, event_id) else {
        return format!("event #{event_id} not found\n");
    };
    let _ = writeln!(out, "RESULTS — {}", event_label(meet, event));
    let _ = writeln!(out, "{}", meet.name);
    let ranked = rank_event(meet, event_id);
    if ranked.is_empty() {
        let _ = writeln!(out, "\n(no entries)");
        return out;
    }
    for it in &ranked {
        let name = athlete_name(meet, it.entry);
        let club = meet
            .athletes
            .get(it.entry.athlete_id.0 as usize)
            .map_or_else(String::new, |a| club_code(meet, a.club_id));
        let place = it
            .place
            .map_or_else(|| "  ".to_string(), |p| format!("{p:>2}"));
        let (status, time) = match it.result {
            Some(r) => {
                let s = match &r.status {
                    ResultStatus::Official => String::new(),
                    ResultStatus::Disqualified(c) => format!("DQ {}", c.0),
                    ResultStatus::Dns => "DNS".to_string(),
                    ResultStatus::Dnf => "DNF".to_string(),
                };
                let t = r.final_time.map_or_else(String::new, format_time);
                (s, t)
            }
            None => (String::new(), String::new()),
        };
        let _ = writeln!(out, "{place}  {name:<30} {club:<8} {time:>10} {status}");
    }
    out
}

/// Entry list (Meldeliste) of one club: all its athletes' entries with seeds.
pub fn entry_list_for_club(meet: &Meet, club_id: u32) -> String {
    let mut out = String::new();
    let Some(club) = meet.clubs.get(club_id as usize) else {
        return format!("club #{club_id} not found\n");
    };
    let _ = writeln!(out, "ENTRY LIST — {} ({})", club.name.trim(), club.code);
    let _ = writeln!(out, "{}", meet.name);
    let mut rows: Vec<String> = Vec::new();
    for entry in &meet.entries {
        let Some(athlete) = meet.athletes.get(entry.athlete_id.0 as usize) else {
            continue;
        };
        if athlete.club_id.0 != club_id {
            continue;
        }
        let event = find_event(meet, entry.event_id.0);
        let ev = event.map_or_else(
            || format!("#{}", entry.event_id.0),
            |e| format!("{} {}m {}", e.number, e.distance_m, stroke_str(&e.stroke)),
        );
        let seed = if entry.seed_time.millis == 0 {
            "-".to_string()
        } else {
            format_time(entry.seed_time)
        };
        rows.push(format!(
            "{:>3}. {:<30} {:<18} seed {seed}",
            athlete.start_no,
            format!(
                "{}, {}",
                athlete.last_name.trim(),
                athlete.first_name.trim()
            ),
            ev
        ));
    }
    if rows.is_empty() {
        let _ = writeln!(out, "\n(no entries)");
    }
    for r in rows {
        let _ = writeln!(out, "{r}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::seeding::seed_event;
    use crate::logic::testutil::{meet_with_results, meet_with_seeds};
    use meet_core::model::ResultStatus;

    #[test]
    fn start_list_contains_heats_and_lanes() {
        let mut meet = meet_with_seeds(&[60_000, 61_000, 62_000]);
        seed_event(&mut meet, 0, 2);
        let text = start_list(&meet, 0);
        assert!(text.contains("START LIST"));
        assert!(text.contains("Heat 1"));
        assert!(text.contains("lane  1"));
        assert!(text.contains("L0, F0")); // fastest (60s) athlete in lane 1 of heat 2
    }

    #[test]
    fn result_sheet_ranks_and_marks_dns() {
        let meet = meet_with_results(vec![
            (Some(61_000), ResultStatus::Official),
            (Some(60_000), ResultStatus::Official),
            (None, ResultStatus::Dns),
        ]);
        let text = result_sheet(&meet, 0);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines.iter().any(|l| l.contains("1:00,00")));
        assert!(text.contains("DNS"));
        // winner listed before the 61s swimmer
        let i60 = text.find("1:00,00").unwrap();
        let i61 = text.find("1:01,00").unwrap();
        assert!(i60 < i61);
    }

    #[test]
    fn entry_list_filters_by_club() {
        let meet = meet_with_seeds(&[60_000]);
        let text = entry_list_for_club(&meet, 0);
        assert!(text.contains("ENTRY LIST"));
        assert!(text.contains("TEST"));
        assert!(text.contains("1:00,00"));
        assert!(entry_list_for_club(&meet, 99).contains("not found"));
    }
}
