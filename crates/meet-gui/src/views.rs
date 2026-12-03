//! One render function per screen. Module views are placeholders until
//! their functionality is implemented; `Meet` already reads from meet-core.

use gpui_kit::{AnyElement, Context, FontWeight, div, prelude::*, px, rgb};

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

/// A module screen: title header plus the module's body. Data modules render
/// live from the parsed `Meet`; only Reports/Settings are still placeholders.
pub fn module(id: ModuleId, app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let info = ModuleInfo::get(id);

    let body: AnyElement = match id {
        ModuleId::Import => crate::import::view(app, cx).into_any_element(),
        ModuleId::MeetInfo => crate::inspect::meet_info(app),
        ModuleId::Clubs => crate::inspect::clubs(app),
        ModuleId::Athletes => crate::inspect::athletes(app),
        ModuleId::Entries => crate::inspect::entries(app),
        ModuleId::Heats => crate::inspect::heats(app),
        ModuleId::Results => crate::inspect::results(app),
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
