//! Clubs and Athletes: master-detail screens. Left: a selectable table;
//! right: a detail card for the selected row. Athletes additionally get a
//! search box wired to an `InputState` owned by the app.

use std::rc::Rc;

use gpui_kit::component::input::Input;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::{AnyElement, Context, div, prelude::*, px, rgb};
use meet_core::model::Meet;

use crate::app::SwimMeetApp;
use crate::components::kit::{self, col};
use crate::theme;
use crate::views::common::{
    club_code, entry_counts, events_by_id, find_entry, format_time, gender_str,
};

/// Split layout: fixed-width left panel, flexible right detail pane.
fn master_detail(id: &'static str, left: AnyElement, right: AnyElement) -> AnyElement {
    div()
        .size_full()
        .min_h_0()
        .child(
            h_resizable(id)
                .child(
                    resizable_panel()
                        .size(px(460.0))
                        .size_range(px(340.0)..px(720.0))
                        .child(div().size_full().min_h_0().p_4().child(left)),
                )
                .child(resizable_panel().child(div().size_full().min_h_0().p_4().child(right))),
        )
        .into_any_element()
}

pub fn clubs(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    if meet.clubs.is_empty() {
        return kit::empty_state("No clubs", "The parsed meet contains no clubs.");
    }

    let counts = entry_counts(meet);
    let ids: Vec<u32> = meet.clubs.iter().map(|c| c.id.0).collect();
    let rows: Vec<Vec<String>> = meet
        .clubs
        .iter()
        .map(|c| {
            let athletes = meet
                .athletes
                .iter()
                .filter(|a| a.club_id.0 == c.id.0)
                .count();
            let entries = meet
                .entries
                .iter()
                .filter(|e| {
                    meet.athletes
                        .get(e.athlete_id.0 as usize)
                        .is_some_and(|a| a.club_id.0 == c.id.0)
                })
                .count();
            let _ = &counts;
            vec![
                c.code.clone(),
                c.name.trim().to_string(),
                String::from_utf8_lossy(&c.nation).into_owned(),
                athletes.to_string(),
                entries.to_string(),
            ]
        })
        .collect();
    let selected = app
        .ui()
        .selected_club
        .and_then(|id| ids.iter().position(|&x| x == id));
    let on_row: kit::RowClick = Rc::new(cx.listener(
        move |this: &mut SwimMeetApp, row: &usize, _window, _cx| {
            this.ui_mut().selected_club = Some(ids[*row]);
        },
    ));

    let left = div()
        .flex()
        .flex_col()
        .gap_3()
        .size_full()
        .child(kit::section_label(format!("{} clubs", meet.clubs.len())))
        .child(kit::data_table(
            "clubs",
            &[
                col("Code", 70.0),
                col("Name", 170.0),
                col("Nat", 45.0),
                col("Athl.", 55.0),
                col("Entr.", 55.0),
            ],
            rows,
            selected,
            Some(&on_row),
        ));

    master_detail("clubs-split", left.into_any_element(), club_detail(app))
}

fn club_detail(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    let Some(club_id) = app.ui().selected_club else {
        return kit::empty_state(
            "No club selected",
            "Click a club on the left to see its details and athletes.",
        );
    };
    let Some(club) = meet.clubs.iter().find(|c| c.id.0 == club_id) else {
        return kit::empty_state(
            "Club not found",
            "The selection no longer exists in the meet.",
        );
    };

    let header = kit::card()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_xl()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .child(club.name.trim().to_string()),
                )
                .child(kit::pill(
                    club.code.clone(),
                    gpui_kit::component::tag::TagVariant::Primary,
                ))
                .child(kit::pill(
                    String::from_utf8_lossy(&club.nation).into_owned(),
                    gpui_kit::component::tag::TagVariant::Secondary,
                )),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child(if club.parent.is_empty() {
                    "no parent club (LSN)".to_string()
                } else {
                    format!("parent: {}", club.parent)
                }),
        )
        .into_any_element();

    let athletes: Vec<Vec<String>> = meet
        .athletes
        .iter()
        .filter(|a| a.club_id.0 == club_id)
        .map(|a| {
            vec![
                a.start_no.to_string(),
                format!("{}, {}", a.last_name.trim(), a.first_name.trim()),
                a.birth_year.to_string(),
                gender_str(&a.gender).to_string(),
            ]
        })
        .collect();

    let athlete_table = kit::data_table(
        "club-athletes",
        &[
            col("Start no.", 70.0),
            col("Name", 220.0),
            col("Year", 60.0),
            col("G", 40.0),
        ],
        athletes,
        None,
        None,
    );

    div()
        .flex()
        .flex_col()
        .gap_4()
        .size_full()
        .child(header)
        .child(kit::section_label("Athletes"))
        .child(athlete_table)
        .into_any_element()
}

pub fn athletes(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    if meet.athletes.is_empty() {
        return kit::empty_state("No athletes", "The parsed meet contains no athletes.");
    }

    let query = app
        .ui()
        .athlete_search
        .as_ref()
        .map_or_else(String::new, |s| s.read(cx).value().to_string())
        .to_lowercase();

    let counts = entry_counts(meet);
    let events = events_by_id(meet);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut filtered_ids: Vec<u32> = Vec::new();
    for a in &meet.athletes {
        let name = format!("{}, {}", a.last_name.trim(), a.first_name.trim());
        let club = club_code(meet, a.club_id);
        let haystack = format!(
            "{} {} {} {}",
            name.to_lowercase(),
            club.to_lowercase(),
            a.start_no,
            a.birth_year
        );
        if !query.is_empty() && !haystack.contains(&query) {
            continue;
        }
        let entries = meet
            .entries
            .iter()
            .filter(|e| e.athlete_id.0 == a.id.0)
            .count();
        let _ = (&counts, &events);
        filtered_ids.push(a.id.0);
        rows.push(vec![
            a.start_no.to_string(),
            name,
            club,
            a.birth_year.to_string(),
            gender_str(&a.gender).to_string(),
            entries.to_string(),
        ]);
    }

    let selected = app
        .ui()
        .selected_athlete
        .and_then(|id| filtered_ids.iter().position(|&x| x == id));
    let row_ids = filtered_ids.clone();
    let on_row: kit::RowClick = Rc::new(cx.listener(
        move |this: &mut SwimMeetApp, row: &usize, _window, _cx| {
            this.ui_mut().selected_athlete = Some(row_ids[*row]);
        },
    ));

    let mut toolbar = kit::toolbar().child(div().text_sm().text_color(rgb(theme::MUTED)).child(
        format!("{} of {} athletes", filtered_ids.len(), meet.athletes.len()),
    ));
    if let Some(search) = &app.ui().athlete_search {
        toolbar = toolbar.child(div().ml_auto().child(Input::new(search).w(px(240.0))));
    }

    let left = div()
        .flex()
        .flex_col()
        .gap_3()
        .size_full()
        .child(toolbar)
        .child(kit::data_table(
            "athletes",
            &[
                col("Start no.", 70.0),
                col("Name", 180.0),
                col("Club", 70.0),
                col("Year", 55.0),
                col("G", 35.0),
                col("Entr.", 50.0),
            ],
            rows,
            selected,
            Some(&on_row),
        ));

    master_detail(
        "athletes-split",
        left.into_any_element(),
        athlete_detail(app),
    )
}

fn athlete_detail(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    let Some(athlete_id) = app.ui().selected_athlete else {
        return kit::empty_state(
            "No athlete selected",
            "Click an athlete on the left to see their entries and results.",
        );
    };
    let Some(athlete) = meet.athletes.iter().find(|a| a.id.0 == athlete_id) else {
        return kit::empty_state("Athlete not found", "The selection no longer exists.");
    };

    let header = kit::card()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_xl()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .child(format!(
                    "{}, {}",
                    athlete.last_name.trim(),
                    athlete.first_name.trim()
                )),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .gap_2()
                .child(kit::pill(
                    format!("start no. {}", athlete.start_no),
                    gpui_kit::component::tag::TagVariant::Secondary,
                ))
                .child(kit::pill(
                    club_code(meet, athlete.club_id),
                    gpui_kit::component::tag::TagVariant::Primary,
                ))
                .child(kit::pill(
                    format!("{} · {}", athlete.birth_year, gender_str(&athlete.gender)),
                    gpui_kit::component::tag::TagVariant::Info,
                )),
        )
        .into_any_element();

    div()
        .flex()
        .flex_col()
        .gap_4()
        .size_full()
        .child(header)
        .child(kit::section_label("Entries"))
        .child(athlete_entries_table(meet, athlete_id))
        .child(kit::section_label("Results"))
        .child(athlete_results_table(meet, athlete_id))
        .into_any_element()
}

fn athlete_entries_table(meet: &Meet, athlete_id: u32) -> AnyElement {
    let events = events_by_id(meet);
    let rows: Vec<Vec<String>> = meet
        .entries
        .iter()
        .filter(|e| e.athlete_id.0 == athlete_id)
        .map(|e| {
            let ev = events.get(&e.event_id.0);
            vec![
                ev.map_or_else(|| format!("#{}", e.event_id.0), |ev| ev.number.to_string()),
                format_time(e.seed_time),
                e.heat_lane
                    .map_or_else(String::new, |(h, l)| format!("heat {h} · lane {l}")),
            ]
        })
        .collect();
    kit::data_table(
        "athlete-entries",
        &[
            col("Event", 70.0),
            col("Seed", 100.0),
            col("Heat/Lane", 140.0),
        ],
        rows,
        None,
        None,
    )
}

fn athlete_results_table(meet: &Meet, athlete_id: u32) -> AnyElement {
    let events = events_by_id(meet);
    let athlete_entry_ids: Vec<u32> = meet
        .entries
        .iter()
        .filter(|e| e.athlete_id.0 == athlete_id)
        .map(|e| e.id.0)
        .collect();
    let rows: Vec<Vec<String>> = meet
        .results
        .iter()
        .filter(|r| athlete_entry_ids.contains(&r.entry_id.0))
        .map(|r| {
            let entry = find_entry(meet, r.entry_id.0);
            let ev = entry.and_then(|e| events.get(&e.event_id.0));
            let status = match &r.status {
                meet_core::model::ResultStatus::Official => "OK".to_string(),
                meet_core::model::ResultStatus::Disqualified(c) => format!("DQ {}", c.0),
                meet_core::model::ResultStatus::Dns => "DNS".to_string(),
                meet_core::model::ResultStatus::Dnf => "DNF".to_string(),
            };
            vec![
                ev.map_or_else(String::new, |e| e.number.to_string()),
                status,
                r.final_time.map_or_else(String::new, format_time),
            ]
        })
        .collect();
    kit::data_table(
        "athlete-results",
        &[col("Event", 70.0), col("Status", 90.0), col("Time", 110.0)],
        rows,
        None,
        None,
    )
}
