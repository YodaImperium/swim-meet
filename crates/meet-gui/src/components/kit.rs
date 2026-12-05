//! Small UI kit shared by the module screens: cards, toolbars, stat chips,
//! empty states, and a selectable data table. Built from plain divs so row
//! clicks and selection highlighting stay simple; gpui-kit components are
//! used where they fit (Tag, Button, Switch, ...).

use std::rc::Rc;

use gpui_kit::component::tag::{Tag, TagVariant};
use gpui_kit::{AnyElement, App, Div, SharedString, Window, div, prelude::*, px, rgb};

use crate::theme;

/// A bordered, rounded card surface.
pub fn card() -> Div {
    div()
        .bg(rgb(theme::SURFACE_2))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .rounded_lg()
        .p_5()
}

/// A horizontal toolbar row.
pub fn toolbar() -> Div {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .pb_4()
        .border_b_1()
        .border_color(rgb(theme::BORDER))
}

/// A small muted section label.
pub fn section_label(text: impl Into<String>) -> Div {
    div()
        .text_xs()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(rgb(theme::MUTED))
        .pb_1()
        .child(text.into())
}

/// A stat chip: big value, small label — used for meet/club summaries.
pub fn stat_chip(label: &'static str, value: impl Into<String>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_4()
        .min_w(px(110.0))
        .bg(rgb(theme::SURFACE_2))
        .border_1()
        .border_color(rgb(theme::BORDER))
        .rounded_lg()
        .child(
            div()
                .text_2xl()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .child(value.into()),
        )
        .child(div().text_xs().text_color(rgb(theme::MUTED)).child(label))
        .into_any_element()
}

/// Centered empty state with a title and a description.
pub fn empty_state(title: impl Into<String>, description: impl Into<String>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .py_16()
        .w_full()
        .child(
            div()
                .text_lg()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child(description.into()),
        )
        .into_any_element()
}

/// Shown by data modules when no meet is loaded yet.
pub fn no_meet() -> AnyElement {
    empty_state(
        "No meet loaded",
        "Import a meet file first (Import module, or drag & drop a file onto the window).",
    )
}

/// A colored pill. `Tag` from gpui-component does the painting.
pub fn pill(text: impl Into<String>, variant: TagVariant) -> Tag {
    let mut tag = Tag::new().child(text.into());
    tag = tag.with_variant(variant);
    tag
}

/// One column of a [`data_table`].
pub struct Col {
    pub header: &'static str,
    pub width: f32,
}

pub fn col(header: &'static str, width: f32) -> Col {
    Col { header, width }
}

pub type RowClick = Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>;

/// A lightweight data table: header row + clickable, selectable rows.
/// `rows` cells must align with `columns`; `selected` is the highlighted row
/// index; `on_row` fires on row click with the row index.
pub fn data_table(
    id: &'static str,
    columns: &[Col],
    rows: Vec<Vec<String>>,
    selected: Option<usize>,
    on_row: Option<&RowClick>,
) -> AnyElement {
    let header = div()
        .flex()
        .flex_row()
        .pb_2()
        .mb_1()
        .border_b_1()
        .border_color(rgb(theme::BORDER))
        .children(columns.iter().map(|c| {
            div()
                .w(px(c.width))
                .pr_2()
                .text_xs()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(rgb(theme::MUTED))
                .child(c.header)
        }));

    let body = div()
        .flex()
        .flex_col()
        .children(rows.into_iter().enumerate().map(|(idx, cells)| {
            let mut row = div()
                .id((id, idx))
                .flex()
                .flex_row()
                .py_2()
                .px_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(|style| style.bg(rgb(theme::SURFACE_3)))
                .children(cells.into_iter().zip(columns.iter()).map(|(cell, c)| {
                    div()
                        .w(px(c.width))
                        .pr_2()
                        .text_sm()
                        .overflow_hidden()
                        .child(cell)
                }));
            if idx % 2 == 1 {
                row = row.bg(rgb(theme::SURFACE_2).alpha(0.55));
            }
            if selected == Some(idx) {
                row = row.bg(rgb(theme::ACCENT_A).alpha(0.16));
            }
            if let Some(on_row) = on_row {
                let on_row = Rc::clone(on_row);
                row = row.on_click(move |_event, window, cx| on_row(&idx, window, cx));
            }
            row
        }));

    div()
        .id(SharedString::from(format!("{id}-scroll")))
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .child(header)
        .child(body)
        .into_any_element()
}
