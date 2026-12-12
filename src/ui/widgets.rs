//! Small building blocks shared by the views.

use super::assets::Ic;
use super::theme::Palette;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, Svg, Window, div, px, svg,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{Disableable as _, Sizable as _};

pub const FS_XS: f32 = 11.;
pub const FS_SM: f32 = 12.;
pub const FS: f32 = 13.;
pub const FS_LG: f32 = 15.;
pub const FS_XL: f32 = 20.;

pub fn icon(ic: Ic, size: f32, color: Hsla) -> Svg {
    svg().path(ic.path()).size(px(size)).flex_none().text_color(color)
}

pub fn hdivider(p: &Palette) -> Div {
    div().h(px(1.)).w_full().flex_none().bg(p.border)
}

pub fn vdivider(p: &Palette) -> Div {
    div().w(px(1.)).h_full().flex_none().bg(p.border)
}

/// A one-line label that shrinks with an ellipsis.
pub fn label(text: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(text.into())
}

pub fn section_label(p: &Palette, text: &'static str) -> Div {
    div().text_size(px(FS_XS)).font_weight(FontWeight::BOLD).text_color(p.subtle).child(text)
}

pub fn chip(text: impl Into<SharedString>, tone: Hsla) -> Div {
    div()
        .flex_none()
        .h(px(18.))
        .px(px(7.))
        .flex()
        .items_center()
        .rounded_full()
        .bg(tone.opacity(0.14))
        .border_1()
        .border_color(tone.opacity(0.38))
        .text_color(tone)
        .text_size(px(FS_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(text.into())
}

pub fn counter(p: &Palette, value: i32, strong: bool) -> Div {
    div()
        .flex_none()
        .h(px(18.))
        .min_w(px(18.))
        .px(px(5.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(if strong { p.brand } else { p.surface_2 })
        .text_color(if strong { p.accent_fg } else { p.muted })
        .text_size(px(FS_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .child(value.to_string())
}

pub fn status_badge(p: &Palette, status: &str) -> Div {
    let tone = p.status(status);
    let glyph = match status {
        "?" => "+",
        "U" => "!",
        s => s,
    };
    div()
        .flex_none()
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border(px(1.5))
        .border_color(tone)
        .bg(tone.opacity(0.12))
        .text_color(tone)
        .text_size(px(10.))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(SharedString::from(glyph.to_string()))
}

/// A tinted notice with a coloured bar; extra children (buttons) go on the right.
pub fn banner(p: &Palette, text: impl Into<SharedString>, tone: Hsla) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(6.))
        .bg(tone.opacity(0.12))
        .border_1()
        .border_color(tone.opacity(0.35))
        .child(div().w(px(3.)).flex_none().rounded(px(1.5)).bg(tone))
        .child(div().flex_1().min_w_0().text_color(p.fg).child(text.into()))
}

/// Icon, title and message, centred; callers add buttons as children.
pub fn empty_state(p: &Palette, ic: Ic, title: impl Into<SharedString>, message: impl Into<SharedString>) -> Div {
    let message: SharedString = message.into();
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .p(px(24.))
        .child(icon(ic, 40., p.subtle))
        .child(
            div()
                .text_size(px(FS_LG))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.fg)
                .text_center()
                .child(title.into()),
        )
        .when(!message.is_empty(), |d| d.child(div().text_color(p.muted).text_center().max_w(px(420.)).child(message)))
}

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// A borderless icon button with a tooltip.
pub fn icon_button(
    id: impl Into<ElementId>,
    ic: Ic,
    tooltip: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(id).ghost().small().icon(ic).tooltip(tooltip).on_click(on_click)
}

#[allow(clippy::too_many_arguments)]
/// The header's big actions ("Fetch / Fetched 3m ago").
pub fn toolbar_button(
    p: &Palette,
    id: &'static str,
    ic: Ic,
    title: SharedString,
    subtitle: SharedString,
    badge: i32,
    emphasize: bool,
    enabled: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let handler: Handler = Box::new(on_click);
    div()
        .id(id)
        .flex_none()
        .h(px(44.))
        .min_w(px(116.))
        .pl(px(10.))
        .pr(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .when(enabled, |d| {
            let pressed = p.pressed;
            d.cursor_pointer()
                .hover(|s| s.bg(p.hover))
                .active(move |s| s.bg(pressed))
                .on_click(move |e, w, cx| handler(e, w, cx))
        })
        .child(icon(
            ic,
            16.,
            if !enabled {
                p.subtle
            } else if emphasize {
                p.brand
            } else {
                p.fg
            },
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if enabled { p.fg } else { p.subtle })
                        .child(title),
                )
                .when(!subtitle.is_empty(), |d| {
                    d.child(div().text_size(px(FS_XS)).text_color(p.muted).whitespace_nowrap().child(subtitle))
                }),
        )
        .when(badge > 0, |d| {
            d.child(
                div()
                    .h(px(18.))
                    .min_w(px(18.))
                    .px(px(5.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(p.brand)
                    .text_color(p.accent_fg)
                    .text_size(px(FS_XS))
                    .font_weight(FontWeight::BOLD)
                    .child(badge.to_string()),
            )
        })
}

#[allow(clippy::too_many_arguments)]
/// A tab with an icon, an optional counter and the brand underline when active.
pub fn tab_button(
    p: &Palette,
    id: impl Into<ElementId>,
    title: &'static str,
    ic: Ic,
    active: bool,
    enabled: bool,
    count: i32,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let hover = p.hover;
    div()
        .id(id)
        .flex_none()
        .h(px(38.))
        .relative()
        .flex()
        .items_center()
        .when(!enabled, |d| d.opacity(0.4))
        .child(
            div()
                .mx(px(2.))
                .h(px(30.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(7.))
                .rounded(px(6.))
                .when(enabled && !active, |d| d.hover(move |s| s.bg(hover)))
                .child(icon(ic, 14., if active { p.fg } else { p.muted }))
                .child(
                    div()
                        .text_color(if active { p.fg } else { p.muted })
                        .when(active, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .child(title),
                )
                .when(count > 0, |d| d.child(counter(p, count, active))),
        )
        .when(active, |d| {
            d.child(div().absolute().bottom_0().left(px(8.)).right(px(8.)).h(px(2.)).rounded(px(1.)).bg(p.brand))
        })
        .when(enabled, |d| d.cursor_pointer().on_click(on_click))
}

/// Default (outlined) button in the app's density.
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Button {
    Button::new(id).label(text)
}

/// `Button` with `enabled` instead of `disabled`.
pub trait EnabledExt {
    fn enabled(self, on: bool) -> Self;
}

impl EnabledExt for Button {
    fn enabled(self, on: bool) -> Self {
        self.disabled(!on)
    }
}
