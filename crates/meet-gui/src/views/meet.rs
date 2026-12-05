//! The Meet screen: header card with logo/name/course, stat chips, and one
//! accordion section per session listing its events.

use gpui_kit::component::accordion::Accordion;
use gpui_kit::component::tag::TagVariant;
use gpui_kit::{AnyElement, div, prelude::*, rgb};

use crate::app::SwimMeetApp;
use crate::components::kit::{self, col};
use crate::components::logo::Logo;
use crate::logic::{course_str, gender_str, stroke_str};
use crate::theme;
use crate::views::common::entry_counts;

pub fn view(app: &SwimMeetApp) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };

    let header = kit::card()
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .child(Logo::new(44.0).color(rgb(theme::ACCENT_A)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_2xl()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .child(meet.name.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(kit::pill(course_str(&meet.course), TagVariant::Info))
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::MUTED))
                                .child(format!("{} session(s)", meet.sessions.len())),
                        ),
                ),
        )
        .into_any_element();

    let stats = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_3()
        .child(kit::stat_chip("Clubs", meet.clubs.len().to_string()))
        .child(kit::stat_chip("Athletes", meet.athletes.len().to_string()))
        .child(kit::stat_chip("Entries", meet.entries.len().to_string()))
        .child(kit::stat_chip("Results", meet.results.len().to_string()));

    let counts = entry_counts(meet);
    let mut sessions = Accordion::new("sessions");
    for (idx, session) in meet.sessions.iter().enumerate() {
        let rows: Vec<Vec<String>> = session
            .events
            .iter()
            .map(|e| {
                vec![
                    e.number.to_string(),
                    format!("{} m", e.distance_m),
                    stroke_str(&e.stroke).to_string(),
                    gender_str(&e.gender).to_string(),
                    counts.get(&e.id.0).copied().unwrap_or(0).to_string(),
                    e.heats.len().to_string(),
                ]
            })
            .collect();
        sessions = sessions.item(|item| {
            item.title(format!(
                "Session {} — {} ({} events)",
                session.number,
                session.date,
                session.events.len()
            ))
            .open(idx == 0)
            .child(kit::data_table(
                "events",
                &[
                    col("Event", 60.0),
                    col("Distance", 80.0),
                    col("Stroke", 110.0),
                    col("Gender", 70.0),
                    col("Entries", 70.0),
                    col("Heats", 60.0),
                ],
                rows,
                None,
                None,
            ))
        });
    }

    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(header)
        .child(stats)
        .child(sessions)
        .into_any_element()
}
