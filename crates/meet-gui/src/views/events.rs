//! Entries, Heats & Lanes, Results: all three share the same layout — an
//! event picker on the left, the event's data on the right.

use std::rc::Rc;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tag::TagVariant;
use gpui_kit::{AnyElement, Context, Div, div, prelude::*, px, rgb};
use meet_core::model::{Event, Heat, Meet, ResultStatus};

use crate::app::SwimMeetApp;
use crate::components::kit::{self, col};
use crate::logic::ranking::rank_event;
use crate::logic::seeding;
use crate::theme;
use crate::views::common::{
    athlete_club, athlete_name, club_code, entries_of_event, entry_counts, event_label, find_entry,
    find_event, format_time,
};

/// Left panel: sessions as section labels, each event a clickable row.
fn event_picker(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>, id: &'static str) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    if meet.sessions.is_empty() {
        return kit::empty_state("No sessions", "The parsed meet contains no sessions.");
    }
    let counts = entry_counts(meet);
    let selected = app.ui().selected_event;

    let mut col = div().flex().flex_col().gap_2().size_full();
    for session in &meet.sessions {
        col = col.child(kit::section_label(format!(
            "Session {} — {}",
            session.number, session.date
        )));
        for event in &session.events {
            let is_selected = selected == Some(event.id.0);
            let label = event_label(meet, event);
            let count = counts.get(&event.id.0).copied().unwrap_or(0);
            let mut row = div()
                .id((id, event.id.0 as usize))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::SURFACE_3)))
                .child(div().text_sm().flex_1().overflow_hidden().child(label))
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(theme::MUTED))
                        .child(format!("{count} entr.")),
                );
            if is_selected {
                row = row.bg(rgb(theme::ACCENT_A).alpha(0.16));
            }
            let event_id = event.id.0;
            col = col.child(row.on_click(cx.listener(
                move |this: &mut SwimMeetApp, _event, _window, _cx| {
                    this.ui_mut().selected_event = Some(event_id);
                },
            )));
        }
    }
    col.into_any_element()
}

fn split(id: &'static str, left: AnyElement, right: AnyElement) -> AnyElement {
    div()
        .size_full()
        .min_h_0()
        .child(
            gpui_kit::component::resizable::h_resizable(id)
                .child(
                    gpui_kit::component::resizable::resizable_panel()
                        .size(px(300.0))
                        .size_range(px(240.0)..px(460.0))
                        .child(left),
                )
                .child(gpui_kit::component::resizable::resizable_panel().child(right)),
        )
        .into_any_element()
}

fn no_event_selected() -> AnyElement {
    kit::empty_state(
        "No event selected",
        "Click an event on the left to see its data.",
    )
}

fn event_header(meet: &Meet, event: &Event, pill_text: String) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .child(
            div()
                .text_lg()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(event_label(meet, event)),
        )
        .child(kit::pill(pill_text, TagVariant::Secondary))
}

// ---------------------------------------------------------------- entries

pub fn entries(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    let left = event_picker(app, cx, "entries-events");
    let right = match app.ui().selected_event.and_then(|id| find_event(meet, id)) {
        None => no_event_selected(),
        Some(event) => entries_body(meet, event),
    };
    split("entries-split", left, right)
}

fn entries_body(meet: &Meet, event: &Event) -> AnyElement {
    let rows: Vec<Vec<String>> = entries_of_event(meet, event.id.0)
        .into_iter()
        .map(|e| {
            let athlete = meet.athletes.get(e.athlete_id.0 as usize);
            vec![
                athlete_name(meet, e.athlete_id),
                athlete.map_or_else(String::new, |a| club_code(meet, a.club_id)),
                if e.seed_time.millis == 0 {
                    "—".to_string()
                } else {
                    format_time(e.seed_time)
                },
                e.heat_lane
                    .map_or_else(String::new, |(h, l)| format!("{h}/{l}")),
            ]
        })
        .collect();
    let header = event_header(meet, event, format!("{} entries", rows.len()));
    div()
        .flex()
        .flex_col()
        .gap_3()
        .size_full()
        .child(header)
        .child(kit::data_table(
            "entries",
            &[
                col("Athlete", 200.0),
                col("Club", 80.0),
                col("Seed time", 110.0),
                col("Heat/Lane", 90.0),
            ],
            rows,
            None,
            None,
        ))
        .into_any_element()
}

// ---------------------------------------------------------------- heats

pub fn heats(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    let left = event_picker(app, cx, "heats-events");
    let right = match app.ui().selected_event.and_then(|id| find_event(meet, id)) {
        None => no_event_selected(),
        Some(event) => heats_body(cx, meet, event),
    };
    split("heats-split", left, right)
}

fn heats_toolbar(cx: &mut Context<SwimMeetApp>, meet: &Meet, event: &Event) -> Div {
    kit::toolbar()
        .child(
            div()
                .text_lg()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(event_label(meet, event)),
        )
        .child(div().flex_1())
        .child(
            Button::new("clear-heats")
                .label("Clear heats")
                .on_click(cx.listener(|this: &mut SwimMeetApp, _e, _w, cx| {
                    let ev = this.ui().selected_event;
                    if let (Some(ev), Some(meet)) = (ev, this.meet_mut()) {
                        seeding::clear_heats(meet, ev);
                    }
                    cx.notify();
                })),
        )
        .child(
            Button::new("seed-heats")
                .label("Seed heats")
                .primary()
                .on_click(cx.listener(|this: &mut SwimMeetApp, _e, _w, cx| {
                    let ev = this.ui().selected_event;
                    let lanes = this.ui().settings.lane_count as usize;
                    if let (Some(ev), Some(meet)) = (ev, this.meet_mut()) {
                        seeding::seed_event(meet, ev, lanes);
                    }
                    cx.notify();
                })),
        )
}

fn heats_body(cx: &mut Context<SwimMeetApp>, meet: &Meet, event: &Event) -> AnyElement {
    let toolbar = heats_toolbar(cx, meet, event);
    if event.heats.is_empty() {
        return div()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .child(toolbar)
            .child(kit::empty_state(
                "No heats assigned",
                "Press \"Seed heats\" to seed this event from the entry seed times.",
            ))
            .into_any_element();
    }
    div()
        .id("heats-scroll")
        .flex()
        .flex_col()
        .gap_4()
        .size_full()
        .overflow_y_scroll()
        .child(toolbar)
        .children(event.heats.iter().map(|heat| heat_card(meet, heat)))
        .into_any_element()
}

/// One heat as a card: lane pill + athlete + club + seed per lane.
fn heat_card(meet: &Meet, heat: &Heat) -> AnyElement {
    let used = heat.lanes.iter().filter(|l| l.is_some()).count();
    let mut card = kit::card().flex().flex_col().gap_1().child(
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(format!("Heat {}", heat.number)),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child(format!("{used}/{} lanes", heat.lanes.len())),
            ),
    );
    for (lane_ix, slot) in heat.lanes.iter().enumerate() {
        card = card.child(lane_row(
            meet,
            lane_ix + 1,
            slot.and_then(|eid| meet.entries.get(eid.0 as usize)),
        ));
    }
    card.into_any_element()
}

fn lane_row(meet: &Meet, lane_no: usize, entry: Option<&meet_core::model::Entry>) -> Div {
    let pill = match entry {
        Some(_) => kit::pill(format!("L{lane_no}"), TagVariant::Primary),
        None => kit::pill(format!("L{lane_no}"), TagVariant::Secondary),
    };
    let row = div()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .py_1()
        .child(pill);
    match entry {
        None => row.child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child("— empty —"),
        ),
        Some(entry) => {
            let club = athlete_club(meet, entry.athlete_id)
                .map_or_else(String::new, |c| club_code(meet, c));
            let seed = if entry.seed_time.millis == 0 {
                "—".to_string()
            } else {
                format_time(entry.seed_time)
            };
            row.child(
                div()
                    .text_sm()
                    .flex_1()
                    .overflow_hidden()
                    .child(athlete_name(meet, entry.athlete_id)),
            )
            .child(div().text_xs().text_color(rgb(theme::MUTED)).child(club))
            .child(div().text_sm().w(px(90.0)).child(seed))
        }
    }
}

// ---------------------------------------------------------------- results

pub fn results(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };
    let left = event_picker(app, cx, "results-events");
    let right = match app.ui().selected_event.and_then(|id| find_event(meet, id)) {
        None => no_event_selected(),
        Some(event) => results_body(app, cx, meet, event),
    };
    split("results-split", left, right)
}

fn results_body(
    app: &SwimMeetApp,
    cx: &mut Context<SwimMeetApp>,
    meet: &Meet,
    event: &Event,
) -> AnyElement {
    let ranked = rank_event(meet, event.id.0);
    let entry_ids: Vec<u32> = ranked.iter().map(|r| r.entry.id.0).collect();
    let selected = app
        .ui()
        .selected_entry
        .and_then(|id| entry_ids.iter().position(|&x| x == id));
    let rows: Vec<Vec<String>> = ranked
        .iter()
        .map(|r| {
            let club = athlete_club(meet, r.entry.athlete_id)
                .map_or_else(String::new, |c| club_code(meet, c));
            let (status, time) = match r.result {
                Some(res) => {
                    let s = match &res.status {
                        ResultStatus::Official => String::new(),
                        ResultStatus::Disqualified(c) => format!("DQ {}", c.0),
                        ResultStatus::Dns => "DNS".to_string(),
                        ResultStatus::Dnf => "DNF".to_string(),
                    };
                    (s, res.final_time.map_or_else(String::new, format_time))
                }
                None => (String::new(), String::new()),
            };
            vec![
                r.place.map_or_else(|| "–".to_string(), |p| p.to_string()),
                athlete_name(meet, r.entry.athlete_id),
                club,
                time,
                status,
            ]
        })
        .collect();
    let on_row: kit::RowClick = Rc::new(cx.listener(
        move |this: &mut SwimMeetApp, row: &usize, _window, _cx| {
            this.ui_mut().selected_entry = Some(entry_ids[*row]);
        },
    ));

    div()
        .id("results-scroll")
        .flex()
        .flex_col()
        .gap_4()
        .size_full()
        .overflow_y_scroll()
        .child(event_header(meet, event, format!("{} ranked", rows.len())))
        .child(kit::data_table(
            "results",
            &[
                col("Place", 50.0),
                col("Athlete", 200.0),
                col("Club", 80.0),
                col("Time", 110.0),
                col("Status", 90.0),
            ],
            rows,
            selected,
            Some(&on_row),
        ))
        .child(splits_panel(meet, app.ui().selected_entry))
        .into_any_element()
}

/// Splits of the currently selected result row.
fn splits_panel(meet: &Meet, selected_entry: Option<u32>) -> AnyElement {
    let Some(entry) = selected_entry.and_then(|id| find_entry(meet, id)) else {
        return kit::empty_state("No row selected", "Click a result row to see its splits.");
    };
    let Some(result) = meet.results.iter().find(|r| r.entry_id.0 == entry.id.0) else {
        return kit::empty_state("No result", "This entry has no result yet.");
    };
    let rows: Vec<Vec<String>> = result
        .splits
        .iter()
        .map(|s| {
            vec![
                format!("{} m", s.distance_m),
                format_time(s.split_time),
                format_time(s.cumulative_time),
            ]
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(kit::section_label("Splits"))
        .child(kit::data_table(
            "splits",
            &[
                col("Distance", 90.0),
                col("Split", 100.0),
                col("Cumulative", 110.0),
            ],
            rows,
            None,
            None,
        ))
        .into_any_element()
}
