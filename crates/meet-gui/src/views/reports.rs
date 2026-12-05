//! The Reports screen: report cards on the left, a plain-text preview of the
//! selected report on the right. Text generation lives in `logic::reports`
//! so a future PDF/print pipeline can reuse it.

use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::{AnyElement, Context, div, prelude::*, px, rgb};
use meet_core::model::Meet;

use crate::app::SwimMeetApp;
use crate::components::kit;
use crate::logic::reports as report_text;
use crate::theme;
use crate::views::common::{event_label, find_event};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    StartList,
    ResultSheet,
    ClubEntries,
}

impl ReportKind {
    fn title(self) -> &'static str {
        match self {
            Self::StartList => "Start list",
            Self::ResultSheet => "Result sheet",
            Self::ClubEntries => "Entry list (club)",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::StartList => "Heats with lane assignments and seed times for the selected event.",
            Self::ResultSheet => {
                "Ranked results with times and DQ/DNS/DNF status for the selected event."
            }
            Self::ClubEntries => "All entries of the selected club with seed times (Meldeliste).",
        }
    }

    const ALL: [Self; 3] = [Self::StartList, Self::ResultSheet, Self::ClubEntries];
}

pub fn view(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let Some(meet) = app.meet() else {
        return kit::no_meet();
    };

    // Reports operate on the event/club selected in the other modules; fall
    // back to the first event / first club so the preview always has content.
    let event_id = app
        .ui()
        .selected_event
        .filter(|id| find_event(meet, *id).is_some())
        .or_else(|| {
            meet.sessions
                .iter()
                .flat_map(|s| &s.events)
                .map(|e| e.id.0)
                .next()
        });
    let club_id = app
        .ui()
        .selected_club
        .filter(|id| meet.clubs.iter().any(|c| c.id.0 == *id))
        .or_else(|| meet.clubs.first().map(|c| c.id.0));

    let selected = app.ui().selected_report.unwrap_or(ReportKind::StartList);
    let left = report_cards(app, cx, selected);
    let right = preview_panel(meet, selected, event_id, club_id);

    div()
        .size_full()
        .min_h_0()
        .child(
            h_resizable("reports-split")
                .child(
                    resizable_panel()
                        .size(px(300.0))
                        .size_range(px(240.0)..px(460.0))
                        .child(div().size_full().min_h_0().p_4().child(left)),
                )
                .child(resizable_panel().child(div().size_full().min_h_0().p_4().child(right))),
        )
        .into_any_element()
}

fn report_cards(
    app: &SwimMeetApp,
    cx: &mut Context<SwimMeetApp>,
    selected: ReportKind,
) -> AnyElement {
    let cards = ReportKind::ALL.iter().enumerate().map(|(card_ix, kind)| {
        let is_selected = *kind == selected;
        let mut card = kit::card()
            .id(("report-card", card_ix))
            .w_full()
            .cursor_pointer()
            .hover(|style| style.border_color(rgb(theme::ACCENT_A)))
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(kind.title()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(theme::MUTED))
                    .child(kind.description()),
            );
        if is_selected {
            card = card.border_color(rgb(theme::ACCENT_A));
        }
        let kind = *kind;
        card.on_click(
            cx.listener(move |this: &mut SwimMeetApp, _event, _window, _cx| {
                this.ui_mut().selected_report = Some(kind);
            }),
        )
        .into_any_element()
    });
    let _ = app;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .size_full()
        .child(kit::section_label("Reports"))
        .children(cards)
        .into_any_element()
}

fn preview_panel(
    meet: &Meet,
    selected: ReportKind,
    event_id: Option<u32>,
    club_id: Option<u32>,
) -> AnyElement {
    let text = match selected {
        ReportKind::StartList => event_id.map_or_else(
            || "no event in meet".to_string(),
            |id| report_text::start_list(meet, id),
        ),
        ReportKind::ResultSheet => event_id.map_or_else(
            || "no event in meet".to_string(),
            |id| report_text::result_sheet(meet, id),
        ),
        ReportKind::ClubEntries => club_id.map_or_else(
            || "no club in meet".to_string(),
            |id| report_text::entry_list_for_club(meet, id),
        ),
    };
    let header_text = match selected {
        ReportKind::StartList | ReportKind::ResultSheet => event_id
            .and_then(|id| find_event(meet, id))
            .map_or_else(|| "no event".to_string(), |e| event_label(meet, e)),
        ReportKind::ClubEntries => club_id
            .and_then(|id| meet.clubs.iter().find(|c| c.id.0 == id))
            .map_or_else(
                || "no club".to_string(),
                |c| format!("{} ({})", c.name.trim(), c.code),
            ),
    };

    div()
        .flex()
        .flex_col()
        .gap_3()
        .size_full()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_lg()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(selected.title()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(header_text),
                ),
        )
        .child(
            kit::card()
                .id("report-preview")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(div().p_2().text_xs().child(text)),
        )
        .into_any_element()
}
