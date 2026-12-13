//! One render function per screen. Module views are placeholders until
//! their functionality is implemented; `Meet` already reads from meet-core.

use gpui_kit::{AnyElement, Context, FontWeight, div, prelude::*, px, rgb};
use meet_core::model::Course;

use crate::app::SwimMeetApp;
use crate::components::banner::Banner;
use crate::components::logo::Logo;
use crate::modules::{MODULES, ModuleId, ModuleInfo};
use crate::theme;

/// The home screen: banner plus a card per module.
pub fn home(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let subtitle = match app.meet_summary() {
        Some(summary) => summary,
        None => "No meet loaded — open Import to parse a DSV8 / LENEX / SDIF file.".to_string(),
    };

    let cards = MODULES.iter().enumerate().map(|(idx, module)| {
        let id = module.id;
        div()
            .id(idx)
            .w_64()
            .h_32()
            .p_4()
            .flex()
            .flex_col()
            .justify_between()
            .bg(rgb(theme::SURFACE))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .rounded_lg()
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(rgb(theme::BORDER))
                    .border_color(rgb(theme::ACCENT_A))
            })
            .on_click(cx.listener(move |this, _event, _window, _cx| {
                this.open_module(id);
            }))
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(module.title),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::MUTED))
                    .child(module.description),
            )
    });

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(Banner)
        .child(
            div()
                .p_6()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(subtitle),
                )
                .child(div().h(px(8.0)))
                .child(div().flex().flex_wrap().gap_4().children(cards)),
        )
        .into_any_element()
}

/// A module screen: title, description, and (for Meet) live data from
/// meet-core. Everything else is a placeholder.
pub fn module(id: ModuleId, app: &SwimMeetApp, _cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let info = ModuleInfo::get(id);

    let body: AnyElement = match id {
        ModuleId::MeetInfo => meet_overview(app).into_any_element(),
        _ => div()
            .text_sm()
            .text_color(rgb(theme::MUTED))
            .child(format!(
                "{} — placeholder, not implemented yet.",
                info.description
            ))
            .into_any_element(),
    };

    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            div()
                .px_6()
                .py_4()
                .border_b_1()
                .border_color(rgb(theme::BORDER))
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(Logo::new(22.0).color(rgb(theme::ACCENT_A)))
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(info.title),
                ),
        )
        .child(div().flex_1().p_6().child(body))
        .into_any_element()
}

fn meet_overview(app: &SwimMeetApp) -> impl gpui_kit::IntoElement {
    let rows: Vec<(String, String)> = match app.meet() {
        Some(meet) => vec![
            ("Name".to_string(), meet.name.to_string()),
            (
                "Course".to_string(),
                match meet.course {
                    Course::Short25m => "25 m".to_string(),
                    Course::M50 => "50 m".to_string(),
                    Course::Other(m) => format!("{m} m"),
                    Course::OpenWater => "Freiwasser".to_string(),
                },
            ),
            ("Clubs".to_string(), meet.clubs.len().to_string()),
            ("Athletes".to_string(), meet.athletes.len().to_string()),
            ("Sessions".to_string(), meet.sessions.len().to_string()),
            ("Entries".to_string(), meet.entries.len().to_string()),
            ("Results".to_string(), meet.results.len().to_string()),
        ],
        None => vec![(
            "Meet".to_string(),
            "none loaded — open the Import module".to_string(),
        )],
    };

    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(rows.into_iter().map(|(label, value)| {
            div()
                .flex()
                .flex_row()
                .gap_4()
                .child(
                    div()
                        .w_32()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(label),
                )
                .child(div().text_sm().child(value))
        }))
}
