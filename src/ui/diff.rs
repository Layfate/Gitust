//! The diff panel shared by Changes (a file) and History (a commit).

use super::assets::Ic;
use super::state::{AppState, DiffLine};
use super::theme::Palette;
use super::view::MainView;
use super::widgets::*;
use crate::app::Intent;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontStyle, FontWeight, HighlightStyle, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, StyledText, Window, div, px, size,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::spinner::Spinner;
use gpui_component::{Sizable as _, v_virtual_list};
use std::rc::Rc;

/// Width of one monospace character at the diff's 12px, for the scroll width.
const CHAR_W: f32 = 6.7;

fn row_height(kind: i32, select_mode: bool) -> f32 {
    match kind {
        4 => 32.,
        3 if select_mode => 26.,
        _ => 19.,
    }
}

impl MainView {
    pub(crate) fn diff_panel(
        &mut self,
        p: &Palette,
        st: &AppState,
        commit_mode: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let empty = st.diff.is_empty();
        let body: AnyElement = if st.diff_loading {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .child(Spinner::new().with_size(px(28.)).color(p.muted))
                .into_any_element()
        } else if !st.diff_too_large.is_empty() {
            let app = self.app.clone();
            empty_state(
                p,
                Ic::Changes,
                format!("Large file ({})", st.diff_too_large),
                "The diff is hidden to keep Gitust fast.",
            )
            .child(button("full-diff", "Show diff anyway").on_click(move |_, _, _| app.dispatch(Intent::LoadFullDiff)))
            .into_any_element()
        } else if st.diff_binary && empty {
            empty_state(p, Ic::Changes, "Binary file", "This file has no text diff.").into_any_element()
        } else if empty {
            let (ic, title, message) = if commit_mode {
                if st.selected_commit.is_empty() {
                    (Ic::Commit, "Select a commit", "Pick a commit on the left to see what it changed.")
                } else {
                    (Ic::Commit, "No file changes", "This commit doesn't change any file contents.")
                }
            } else if st.diff_title.is_empty() {
                (Ic::Changes, "Select a file", "Pick a changed file on the left to see its diff.")
            } else {
                (Ic::Changes, "No content changes", "Only metadata (like file mode) changed.")
            };
            empty_state(p, ic, title, message).into_any_element()
        } else {
            self.diff_list(st, !commit_mode && st.diff_can_select, cx)
        };

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .when(!commit_mode && !st.diff_title.is_empty(), |d| d.child(self.file_header(p, st)))
            .when(commit_mode && !st.selected_commit.is_empty(), |d| d.child(commit_header(p, st)))
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .when(st.diff_truncated, |d| {
                d.child(
                    div()
                        .h(px(30.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(p.surface)
                        .text_size(px(FS_SM))
                        .text_color(p.muted)
                        .child("Diff truncated to keep things fast — open the file in your editor to see everything."),
                )
            })
            .into_any_element()
    }

    fn file_header(&self, p: &Palette, st: &AppState) -> AnyElement {
        let app = self.app.clone();
        let path = st.selected_path.to_string();
        let staged = st.selected_staged;
        let status = st.diff_status.clone();
        let n = st.diff_selected_count;
        let lines = |n: i32| if n == 1 { "line" } else { "lines" };
        let discardable = !staged && (status == "M" || status == "D");
        div()
            .h(px(46.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(14.))
            .pr(px(10.))
            .border_b_1()
            .border_color(p.border)
            .child(status_badge(p, &status))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(label(st.diff_title.clone()).font_weight(FontWeight::SEMIBOLD).text_color(p.fg))
                    .when(!st.diff_dir.is_empty(), |d| {
                        d.child(label(st.diff_dir.clone()).text_size(px(FS_XS)).text_color(p.subtle))
                    }),
            )
            .when(st.diff_adds > 0, |d| d.child(stat(p, format!("+{}", st.diff_adds), p.green)))
            .when(st.diff_dels > 0, |d| d.child(stat(p, format!("−{}", st.diff_dels), p.red)))
            .when(n > 0, |d| {
                let a = app.clone();
                d.child(
                    Button::new("stage-lines")
                        .primary()
                        .label(format!("{} {n} {}", if staged { "Unstage" } else { "Stage" }, lines(n)))
                        .on_click(move |_, _, _| a.dispatch(Intent::StageSelectedLines)),
                )
            })
            .when(n > 0 && discardable, |d| {
                let a = app.clone();
                d.child(
                    Button::new("discard-lines")
                        .ghost()
                        .label(format!("Discard {n} {}", lines(n)))
                        .on_click(move |_, _, _| a.dispatch(Intent::DiscardSelectedLines)),
                )
            })
            .when(n > 0, |d| {
                let a = app.clone();
                d.child(icon_button("clear-lines", Ic::Close, "Clear line selection", move |_, _, _| {
                    a.dispatch(Intent::ClearLineSelection)
                }))
            })
            .when(status == "U", |d| {
                let (a1, a2, p1, p2) = (app.clone(), app.clone(), path.clone(), path.clone());
                d.child(
                    button("use-mine", "Use mine")
                        .on_click(move |_, _, _| a1.dispatch(Intent::TakeSide(p1.clone(), true))),
                )
                .child(
                    button("use-theirs", "Use theirs")
                        .on_click(move |_, _, _| a2.dispatch(Intent::TakeSide(p2.clone(), false))),
                )
            })
            .child({
                let (a, path) = (app.clone(), path.clone());
                button(
                    "stage-file-header",
                    if status == "U" {
                        "Mark resolved"
                    } else if staged {
                        "Unstage file"
                    } else {
                        "Stage file"
                    },
                )
                .on_click(move |_, _, _| {
                    a.dispatch(if staged { Intent::Unstage(path.clone()) } else { Intent::Stage(path.clone()) })
                })
            })
            .when(!staged && status != "?" && status != "U", |d| {
                let (a, path) = (app.clone(), path.clone());
                d.child(icon_button("discard-file", Ic::Undo, "Discard changes", move |_, _, _| {
                    a.dispatch(Intent::Discard(path.clone()))
                }))
            })
            .child(icon_button("open-file", Ic::External, "Open file", move |_, _, _| {
                app.dispatch(Intent::OpenFile(path.clone()))
            }))
            .into_any_element()
    }

    fn diff_list(&mut self, st: &AppState, select_mode: bool, cx: &mut Context<Self>) -> AnyElement {
        let gutter = if select_mode { 270. } else { 140. };
        let width = st.diff_max_chars as f32 * CHAR_W + gutter;
        let sizes: Rc<Vec<gpui::Size<gpui::Pixels>>> =
            Rc::new(st.diff.iter().map(|l| size(px(width), px(row_height(l.kind, select_mode)))).collect());
        let view = cx.entity();
        div()
            .flex_1()
            .min_h_0()
            .child(
                v_virtual_list(view, "diff-rows", sizes, move |this: &mut MainView, range, _, cx| {
                    let p = super::theme::palette(cx).clone();
                    let ui = this.ui.clone();
                    let st = ui.lock();
                    let (staged, status) = (st.selected_staged, st.diff_status.clone());
                    range
                        .filter_map(|i| st.diff.get(i).map(|l| (i, l)))
                        .map(|(i, l)| diff_row(this, &p, i, l, select_mode, staged, &status, width))
                        .collect::<Vec<_>>()
                })
                .track_scroll(&self.diff_scroll),
            )
            .into_any_element()
    }
}

fn stat(p: &Palette, text: String, tone: Hsla) -> AnyElement {
    div()
        .flex_none()
        .font_family(p.mono.clone())
        .text_size(px(FS_SM))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(tone)
        .child(text)
        .into_any_element()
}

fn commit_header(p: &Palette, st: &AppState) -> AnyElement {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(16.))
        .pb(px(12.))
        .border_b_1()
        .border_color(p.border)
        .child(
            div().text_size(px(FS_LG)).font_weight(FontWeight::BOLD).text_color(p.fg).child(st.detail_summary.clone()),
        )
        .when(!st.detail_body.is_empty(), |d| {
            d.child(
                div()
                    .id("commit-body")
                    .max_h(px(140.))
                    .overflow_y_scroll()
                    .text_color(p.muted)
                    .child(st.detail_body.clone()),
            )
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .text_size(px(FS_SM))
                .child(label(st.detail_meta.clone()).flex_1().text_color(p.subtle))
                .child(div().flex_none().text_color(p.muted).child(format!(
                    "{} {}",
                    st.diff_files,
                    if st.diff_files == 1 { "file" } else { "files" }
                )))
                .child(stat(p, format!("+{}", st.diff_adds), p.green))
                .child(stat(p, format!("−{}", st.diff_dels), p.red)),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn diff_row(
    view: &MainView,
    p: &Palette,
    i: usize,
    l: &DiffLine,
    select_mode: bool,
    staged: bool,
    status: &SharedString,
    width: f32,
) -> AnyElement {
    let k = l.kind;
    let bg = match k {
        1 if l.selected => Some(p.add_gutter),
        1 => Some(p.add_bg),
        2 if l.selected => Some(p.del_gutter),
        2 => Some(p.del_bg),
        3 => Some(p.hunk_bg),
        4 => Some(p.surface),
        6 => Some(p.del_gutter),
        7 => Some(p.ours_bg),
        8 => Some(p.theirs_bg),
        _ => None,
    };
    let row = div()
        .id(("diff", i))
        .h(px(row_height(k, select_mode)))
        .min_w(px(width))
        .w_full()
        .flex()
        .items_center()
        .when_some(bg, |d, bg| d.bg(bg));

    if k == 4 {
        let tag = l.old_no.clone();
        let tone = match tag.as_str() {
            "added" => p.green,
            "deleted" => p.red,
            "renamed" => p.purple,
            _ => p.yellow,
        };
        return row
            .gap(px(8.))
            .pl(px(12.))
            .child(icon(Ic::Changes, 14., p.muted))
            .child(div().flex_none().font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(l.text.clone()))
            .when(!tag.is_empty(), |d| d.child(chip(tag, tone)))
            .into_any_element();
    }

    let gutter_bg = match k {
        1 => Some(p.add_gutter),
        2 => Some(p.del_gutter),
        _ => None,
    };
    let pickable = select_mode && l.selectable;
    let number = |text: SharedString| {
        div()
            .w(px(46.))
            .h_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .pr(px(8.))
            .when_some(gutter_bg, |d, bg| d.bg(bg))
            .font_family(p.mono.clone())
            .text_size(px(11.))
            .text_color(p.subtle)
            .child(text)
    };
    let app = view.app.clone();
    row.when(pickable, |d| {
        let app = app.clone();
        d.cursor_pointer().on_click(move |e, _, _| app.dispatch(Intent::ToggleDiffLine(i as i32, e.modifiers().shift)))
    })
    .when(select_mode, |d| {
        d.child(
            div()
                .w(px(24.))
                .h_full()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .when_some(gutter_bg, |d, bg| d.bg(bg))
                .when(pickable, |d| d.child(line_check(p, l.selected))),
        )
    })
    .child(number(l.old_no.clone()))
    .child(number(l.new_no.clone()))
    .child(
        div()
            .w(px(20.))
            .flex_none()
            .text_center()
            .font_family(p.mono.clone())
            .text_size(px(12.))
            .text_color(if k == 1 { p.green } else { p.red })
            .child(match k {
                1 => "+",
                2 => "−",
                _ => "",
            }),
    )
    .when(select_mode && k == 3, |d| {
        let a = app.clone();
        d.child(
            div().pr(px(10.)).child(
                Button::new(("stage-hunk", i))
                    .small()
                    .label(if staged { "Unstage hunk" } else { "Stage hunk" })
                    .on_click(move |_, _, _| a.dispatch(Intent::StageHunk(i as i32))),
            ),
        )
    })
    .when(select_mode && k == 3 && !staged && (status == "M" || status == "D"), |d| {
        let a = app.clone();
        d.child(
            div().pr(px(10.)).child(
                Button::new(("discard-hunk", i))
                    .ghost()
                    .small()
                    .icon(Ic::Undo)
                    .tooltip("Discard hunk")
                    .on_click(move |_, _, _| a.dispatch(Intent::DiscardHunk(i as i32))),
            ),
        )
    })
    .child(line_text(p, l))
    .into_any_element()
}

/// The line's text: syntax-coloured runs with changed words highlighted, or plain.
fn line_text(p: &Palette, l: &DiffLine) -> AnyElement {
    let k = l.kind;
    let base = div().flex_1().whitespace_nowrap().font_family(p.mono.clone()).text_size(px(12.));
    if l.segs.is_empty() {
        let color = match k {
            3 => p.muted,
            5 => p.subtle,
            6 => p.red,
            _ => p.fg,
        };
        return base.text_color(color).when(k == 5, |d| d.italic()).child(l.text.clone()).into_any_element();
    }
    let emph = if k == 1 { p.add_emph } else { p.del_emph };
    let mut text = String::new();
    let mut runs = Vec::with_capacity(l.segs.len());
    for s in &l.segs {
        let start = text.len();
        text.push_str(&s.text);
        runs.push((
            start..text.len(),
            HighlightStyle {
                color: Some(p.syntax(s.tok)),
                background_color: s.emph.then_some(emph),
                font_style: (s.tok == 5).then_some(FontStyle::Italic),
                ..Default::default()
            },
        ));
    }
    base.text_color(p.fg).child(StyledText::new(text).with_highlights(runs)).into_any_element()
}

/// The line-staging checkbox in the diff gutter.
fn line_check(p: &Palette, checked: bool) -> AnyElement {
    div()
        .size(px(13.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.))
        .when(checked, |d| d.bg(p.accent).child(icon(Ic::Check, 10., p.accent_fg)))
        .when(!checked, |d| d.border(px(1.5)).border_color(p.border_strong).bg(p.bg.opacity(0.6)))
        .into_any_element()
}
