//! The Settings screen: appearance (dark mode / follow system), meet
//! defaults (lane count used for seeding, default course), shortcuts, about.

use gpui_kit::component::select::Select;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tag::TagVariant;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{AnyElement, Context, Div, div, prelude::*, px, rgb};

use crate::app::SwimMeetApp;
use crate::components::kit;
use crate::components::logo::Logo;
use crate::theme;

pub fn view(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let appearance = appearance_card(app, cx);
    let defaults = defaults_card(app);
    let about = about_card();

    let shortcuts = kit::card()
        .flex()
        .flex_col()
        .gap_2()
        .child(kit::section_label("Shortcuts"))
        .child(shortcut_row("Ctrl+O", "Import a meet file"))
        .child(shortcut_row("Ctrl+Shift+H", "Back to home"))
        .child(shortcut_row("F5", "Seed heats of the selected event"));

    div()
        .flex()
        .flex_col()
        .gap_4()
        .max_w(px(640.0))
        .child(appearance)
        .child(defaults)
        .child(shortcuts)
        .child(about)
        .into_any_element()
}

fn appearance_card(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let settings = app.ui().settings;
    kit::card()
        .flex()
        .flex_col()
        .gap_3()
        .child(kit::section_label("Appearance"))
        .child(
            Switch::new("dark-mode")
                .checked(settings.dark)
                .label("Dark mode")
                .on_click(cx.listener(|this, checked: &bool, _window, cx| {
                    this.ui_mut().settings.dark = *checked;
                    this.ui_mut().settings.follow_system = false;
                    let mode = if *checked {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                    Theme::change(mode, None, cx);
                })),
        )
        .child(
            Switch::new("follow-system")
                .checked(settings.follow_system)
                .label("Follow system appearance")
                .on_click(cx.listener(|this, checked: &bool, _window, cx| {
                    this.ui_mut().settings.follow_system = *checked;
                    if *checked {
                        Theme::sync_system_appearance(None, cx);
                    }
                })),
        )
        .into_any_element()
}

fn defaults_card(app: &SwimMeetApp) -> AnyElement {
    let mut defaults = kit::card()
        .flex()
        .flex_col()
        .gap_3()
        .child(kit::section_label("Meet defaults"));
    if let Some(lane_select) = &app.ui().lane_select {
        defaults = defaults.child(setting_row(
            "Lanes per heat (used when seeding)",
            Select::new(lane_select).w(px(90.0)),
        ));
    }
    if let Some(course_select) = &app.ui().course_select {
        defaults = defaults.child(setting_row(
            "Default course",
            Select::new(course_select).w(px(90.0)),
        ));
    }
    defaults.into_any_element()
}

fn setting_row(label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .py_1()
        .child(div().text_sm().flex_1().child(label))
        .child(control)
}

fn shortcut_row(keys: &'static str, description: &'static str) -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .py_1()
        .child(kit::pill(keys, TagVariant::Secondary))
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child(description),
        )
}

fn about_card() -> AnyElement {
    kit::card()
        .flex()
        .flex_row()
        .items_center()
        .gap_4()
        .child(Logo::new(36.0).color(rgb(theme::ACCENT_A)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .text_lg()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .child("SwimMeet"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::MUTED))
                        .child("v0.1.0 — DSV8 / LENEX / SDIF meet files via the Rust meet-core"),
                ),
        )
        .into_any_element()
}
