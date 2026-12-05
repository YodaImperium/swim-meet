//! One render function per screen. The home screen shows the module cards;
//! each module screen lives in its own file under `views/`.

pub mod browse;
pub mod common;
pub mod events;
pub mod meet;
pub mod reports;
pub mod settings;

use gpui_kit::{AnyElement, Context, FontWeight, div, prelude::*, px, rgb};

use crate::app::SwimMeetApp;
use crate::components::banner::Banner;
use crate::components::kit;
use crate::components::logo::Logo;
use crate::modules::{MODULES, ModuleId, ModuleInfo};
use crate::theme;

/// The home screen: banner, meet summary (stat chips when a meet is loaded),
/// and a card per module.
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
            .bg(rgb(theme::SURFACE_2))
            .border_1()
            .border_color(rgb(theme::BORDER))
            .rounded_lg()
            .cursor_pointer()
            .hover(|style| {
                style
                    .bg(rgb(theme::SURFACE_3))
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
                    .overflow_hidden()
                    .child(module.description),
            )
    });

    let stats: Option<AnyElement> = app.meet().map(|meet| {
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_3()
            .child(kit::stat_chip("Clubs", meet.clubs.len().to_string()))
            .child(kit::stat_chip("Athletes", meet.athletes.len().to_string()))
            .child(kit::stat_chip("Sessions", meet.sessions.len().to_string()))
            .child(kit::stat_chip("Entries", meet.entries.len().to_string()))
            .child(kit::stat_chip("Results", meet.results.len().to_string()))
            .into_any_element()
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
                .when_some(stats, ParentElement::child)
                .child(div().h(px(8.0)))
                .child(div().flex().flex_wrap().gap_4().children(cards)),
        )
        .into_any_element()
}

/// A module screen: logo + title header, then the module's body.
pub fn module(id: ModuleId, app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let info = ModuleInfo::get(id);

    let body: AnyElement = match id {
        ModuleId::Import => crate::import::view(app, cx).into_any_element(),
        ModuleId::MeetInfo => meet::view(app).into_any_element(),
        ModuleId::Clubs => browse::clubs(app, cx),
        ModuleId::Athletes => browse::athletes(app, cx),
        ModuleId::Entries => events::entries(app, cx),
        ModuleId::Heats => events::heats(app, cx),
        ModuleId::Results => events::results(app, cx),
        ModuleId::Reports => reports::view(app, cx),
        ModuleId::Settings => settings::view(app, cx),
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
                        .min_w_0()
                        .overflow_hidden()
                        .child(info.title),
                )
                .child(
                    div()
                        .ml_auto()
                        .pl_4()
                        .flex_shrink_0()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child(info.description),
                ),
        )
        .child(div().flex_1().p_6().min_h_0().child(body))
        .into_any_element()
}
