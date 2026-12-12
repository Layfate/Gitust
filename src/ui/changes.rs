//! The Changes tab: the file list, the commit box and the diff.

use super::assets::Ic;
use super::state::{AppState, ChangeRow};
use super::theme::Palette;
use super::view::{Field, MainView, Split, arrow};
use super::widgets::*;
use crate::app::Intent;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px, size,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, Textarea};
use gpui_component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_component::{Disableable as _, Sizable as _, v_virtual_list};
use std::rc::Rc;

impl MainView {
    pub(crate) fn changes_view(
        &mut self,
        p: &Palette,
        st: &AppState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let app = self.app.clone();
        let total = st.staged_count + st.unstaged_count;
        let left = div()
            .w(px(st.changes_width))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .when(!st.repo_state.is_empty() || st.conflicted_count > 0, |d| d.child(self.operation_banner(p, st)))
            .child(if total == 0 {
                let app = app.clone();
                empty_state(
                    p,
                    Ic::Check,
                    "No local changes",
                    if st.repo_loading {
                        "Reading working tree…"
                    } else {
                        "Your working tree is clean. Edit some files and they'll show up here."
                    },
                )
                .child(
                    div()
                        .pt(px(6.))
                        .flex()
                        .gap(px(8.))
                        .when(st.stash_count > 0, |d| {
                            let app = app.clone();
                            d.child(
                                button("pop-stash-empty", "Pop stash")
                                    .icon(Ic::Stash)
                                    .on_click(move |_, _, _| app.dispatch(Intent::StashPop)),
                            )
                        })
                        .child(
                            button("open-editor", "Open in editor")
                                .icon(Ic::Folder)
                                .on_click(move |_, _, _| app.dispatch(Intent::OpenInExplorer)),
                        ),
                )
                .into_any_element()
            } else {
                self.file_list(st, cx)
            })
            .when(st.unstaged_count > 0 || st.stash_count > 0, |d| {
                let app = app.clone();
                d.child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .px(px(10.))
                        .pb(px(8.))
                        .when(total > 0, |d| {
                            let app = app.clone();
                            d.child(
                                Button::new("stash-all")
                                    .ghost()
                                    .small()
                                    .icon(Ic::Stash)
                                    .label("Stash all")
                                    .on_click(move |_, _, _| app.dispatch(Intent::Stash)),
                            )
                        })
                        .when(st.stash_count > 0 && total > 0, |d| {
                            d.child(
                                Button::new("pop-stash")
                                    .ghost()
                                    .small()
                                    .label(format!("Pop stash ({})", st.stash_count))
                                    .on_click(move |_, _, _| app.dispatch(Intent::StashPop)),
                            )
                        }),
                )
            })
            .child(self.commit_box(p, st, window, cx));
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(left)
            .child(self.splitter(p, Split::Changes, st.changes_width, cx))
            .child(self.diff_panel(p, st, false, window, cx))
            .into_any_element()
    }

    fn operation_banner(&self, p: &Palette, st: &AppState) -> AnyElement {
        let app = self.app.clone();
        let text = if st.conflicted_count > 0 {
            format!(
                "{} conflicted file(s). Pick a version with Use mine / Use theirs, or edit out the conflict markers and mark the file resolved.",
                st.conflicted_count
            )
        } else if st.repo_state == "Merging" {
            "Merge in progress. Commit to finish it, or abort to go back.".to_string()
        } else {
            format!("{} in progress. Continue once conflicts are resolved, or abort to go back.", st.repo_state)
        };
        div()
            .p(px(10.))
            .pb_0()
            .child(banner(p, text, if st.conflicted_count > 0 { p.red } else { p.yellow }).when(
                !st.repo_state.is_empty(),
                |d| {
                    let a2 = app.clone();
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .gap(px(6.))
                            .when(st.repo_state != "Merging" && st.conflicted_count == 0, |d| {
                                d.child(
                                    Button::new("continue-op")
                                        .primary()
                                        .small()
                                        .label("Continue")
                                        .on_click(move |_, _, _| a2.dispatch(Intent::ContinueOperation)),
                                )
                            })
                            .child(
                                button("abort-op", "Abort…")
                                    .on_click(move |_, _, _| app.dispatch(Intent::AbortOperation)),
                            ),
                    )
                },
            ))
            .into_any_element()
    }

    /// Up/Down move through files, Space stages or unstages the selected one.
    fn file_list(&mut self, st: &AppState, cx: &mut Context<Self>) -> AnyElement {
        let sizes: Rc<Vec<gpui::Size<gpui::Pixels>>> =
            Rc::new(st.changes.iter().map(|r| size(px(1.), px(if r.header { 36. } else { 28. }))).collect());
        let view = cx.entity();
        div()
            .id("files")
            .flex_1()
            .min_h_0()
            .track_focus(&self.files_focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if let Some(delta) = arrow(e) {
                    let row = this.app.step_change(delta);
                    if row >= 0 {
                        this.changes_scroll.scroll_to_item(row as usize, ScrollStrategy::Nearest);
                    }
                    cx.stop_propagation();
                } else if e.keystroke.key == "space" {
                    let (path, staged) = {
                        let st = this.ui.lock();
                        (st.selected_path.to_string(), st.selected_staged)
                    };
                    if !path.is_empty() {
                        this.go(if staged { Intent::Unstage(path) } else { Intent::Stage(path) });
                    }
                    cx.stop_propagation();
                }
            }))
            .child(
                v_virtual_list(view, "file-rows", sizes, |this: &mut MainView, range, _, cx| {
                    let p = super::theme::palette(cx).clone();
                    let ui = this.ui.clone();
                    let st = ui.lock();
                    range
                        .filter_map(|i| st.changes.get(i).map(|r| (i, r.clone())))
                        .map(|(i, r)| {
                            if r.header {
                                this.change_header(&p, i, &r)
                            } else {
                                let selected = st.selected_path == r.path && st.selected_staged == r.staged;
                                this.file_row(&p, i, r, selected, cx)
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .track_scroll(&self.changes_scroll),
            )
            .into_any_element()
    }

    fn change_header(&self, p: &Palette, i: usize, r: &ChangeRow) -> AnyElement {
        let app = self.app.clone();
        let staged = r.staged;
        div()
            .w_full()
            .h(px(36.))
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(14.))
            .pr(px(8.))
            .pt(px(6.))
            .child(div().text_size(px(FS_SM)).font_weight(FontWeight::BOLD).text_color(p.muted).child(r.title.clone()))
            .child(counter(p, r.count, false))
            .child(div().flex_1())
            .child(
                Button::new(("stage-group", i))
                    .ghost()
                    .small()
                    .label(if staged { "Unstage all" } else { "Stage all" })
                    .on_click(move |_, _, _| app.dispatch(if staged { Intent::UnstageAll } else { Intent::StageAll })),
            )
            .into_any_element()
    }

    fn file_row(&self, p: &Palette, i: usize, r: ChangeRow, selected: bool, cx: &mut Context<Self>) -> AnyElement {
        let app = self.app.clone();
        let path = r.path.to_string();
        let staged = r.staged;
        let conflicted = r.status == "U";
        let toggle = {
            let (app, path) = (app.clone(), path.clone());
            move || app.dispatch(if staged { Intent::Unstage(path.clone()) } else { Intent::Stage(path.clone()) })
        };
        let group: SharedString = format!("file-{i}").into();
        div()
            .id(("file", i))
            .w_full()
            .h(px(28.))
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(14.))
            .pr(px(6.))
            .cursor_pointer()
            .group(group.clone())
            .when(selected, |d| {
                d.bg(p.selected).child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(p.brand))
            })
            .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
            .on_click(cx.listener({
                let (path, toggle) = (path.clone(), toggle.clone());
                move |this, e: &gpui::ClickEvent, window, cx| {
                    if e.click_count() >= 2 {
                        toggle();
                    } else {
                        this.go(Intent::SelectChange(path.clone(), staged));
                    }
                    window.focus(&this.files_focus, cx);
                }
            }))
            .child(status_badge(p, &r.status))
            .child(
                div()
                    .flex_none()
                    .max_w(px(220.))
                    .min_w(px(40.))
                    .truncate()
                    .text_color(if r.status == "D" { p.muted } else { p.fg })
                    .child(r.name.clone()),
            )
            .child(label(r.dir.clone()).flex_1().text_size(px(FS_SM)).text_color(p.subtle))
            .child(
                div().when(!selected, |d| d.invisible().group_hover(group.clone(), |s| s.visible())).child(
                    Button::new(("stage-file", i))
                        .ghost()
                        .xsmall()
                        .icon(if staged { Ic::Minus } else { Ic::Plus })
                        .tooltip(if staged { "Unstage" } else { "Stage" })
                        .on_click({
                            let toggle = toggle.clone();
                            move |_, _, cx| {
                                cx.stop_propagation();
                                toggle()
                            }
                        }),
                ),
            )
            .context_menu({
                let status = r.status.clone();
                move |menu, _, _| {
                    let (a1, a2, a3, a4, a5) = (app.clone(), app.clone(), app.clone(), app.clone(), app.clone());
                    let (p2, p3, p4, p5) = (path.clone(), path.clone(), path.clone(), path.clone());
                    let toggle = toggle.clone();
                    let _ = a1;
                    menu.item(
                        PopupMenuItem::new(if conflicted {
                            "Mark resolved"
                        } else if staged {
                            "Unstage"
                        } else {
                            "Stage"
                        })
                        .on_click(move |_, _, _| toggle()),
                    )
                    .item(
                        PopupMenuItem::new("Use mine…")
                            .disabled(!conflicted)
                            .on_click(move |_, _, _| a2.dispatch(Intent::TakeSide(p2.clone(), true))),
                    )
                    .item(
                        PopupMenuItem::new("Use theirs…")
                            .disabled(!conflicted)
                            .on_click(move |_, _, _| a3.dispatch(Intent::TakeSide(p3.clone(), false))),
                    )
                    .item(
                        PopupMenuItem::new("Discard changes…")
                            .disabled(staged || status == "?" || conflicted)
                            .on_click(move |_, _, _| a4.dispatch(Intent::Discard(p4.clone()))),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Open file")
                            .on_click(move |_, _, _| a5.dispatch(Intent::OpenFile(p5.clone()))),
                    )
                }
            })
            .into_any_element()
    }

    fn commit_box(&self, p: &Palette, st: &AppState, _: &mut Window, _: &mut Context<Self>) -> AnyElement {
        let app = self.app.clone();
        let can_commit =
            (st.staged_count > 0 || st.amend) && st.conflicted_count == 0 && !st.busy && !st.commit_summary.is_empty();
        let chars = st.commit_summary.chars().count();
        let title = if st.amend {
            "Amend last commit".to_string()
        } else if st.staged_count > 0 {
            format!(
                "Commit {} {} to {}",
                st.staged_count,
                if st.staged_count == 1 { "file" } else { "files" },
                st.branch
            )
        } else {
            "Stage files to commit".to_string()
        };
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .bg(p.surface)
            .border_t_1()
            .border_color(p.border)
            .child(Input::new(self.editor(Field::CommitSummary).line()))
            .when(chars > 72, |d| {
                d.child(
                    div()
                        .text_size(px(FS_XS))
                        .text_color(p.yellow)
                        .child(format!("{chars} characters — summaries read best under 72.")),
                )
            })
            .child(Textarea::new(self.editor(Field::CommitBody).area()))
            .child(Checkbox::new("amend").label("Amend last commit").checked(st.amend).disabled(st.unborn).on_click({
                let app = app.clone();
                move |on: &bool, _, _| app.dispatch(Intent::AmendToggled(*on))
            }))
            .child(
                Button::new("commit")
                    .primary()
                    .w_full()
                    .label(title)
                    .disabled(!can_commit)
                    .on_click(move |_, _, _| app.dispatch(Intent::Commit)),
            )
            .child(
                div()
                    .text_size(px(FS_XS))
                    .text_color(p.subtle)
                    .text_center()
                    .child("Ctrl+Enter to commit · double-click a file to stage it"),
            )
            .into_any_element()
    }
}
