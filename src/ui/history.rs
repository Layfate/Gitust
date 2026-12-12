//! The History tab: the commit list with its branch graph, and the commit's diff.

use super::assets::Ic;
use super::state::{AppState, CommitItem};
use super::theme::Palette;
use super::view::{Field, MainView, Split, arrow};
use super::widgets::*;
use crate::app::Intent;
use crate::graph::{Edge, segment};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _,
    PathBuilder, ScrollStrategy, StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point, px, size,
};
use gpui_component::input::Input;
use gpui_component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_component::v_virtual_list;
use std::rc::Rc;

const LANE_W: f32 = 14.;
const ROW_H: f32 = 56.;

impl MainView {
    pub(crate) fn history_view(
        &mut self,
        p: &Palette,
        st: &AppState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let list: AnyElement = if st.commits.is_empty() {
            empty_state(
                p,
                Ic::Clock,
                if st.commits_loading {
                    "Loading history…"
                } else if st.unborn {
                    "No commits yet"
                } else {
                    "No matching commits"
                },
                if st.unborn { "Make your first commit from the Changes tab." } else { "" },
            )
            .into_any_element()
        } else {
            self.commit_list(st, cx)
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(
                div()
                    .w(px(st.history_width))
                    .flex_none()
                    .h_full()
                    .flex()
                    .flex_col()
                    .bg(p.bg)
                    .child(div().p(px(10.)).child(Input::new(self.editor(Field::HistoryQuery).line()).cleanable(true)))
                    .child(hdivider(p))
                    .child(list),
            )
            .child(self.splitter(p, Split::History, st.history_width, cx))
            .child(self.diff_panel(p, st, true, window, cx))
            .into_any_element()
    }

    fn commit_list(&mut self, st: &AppState, cx: &mut Context<Self>) -> AnyElement {
        let sizes: Rc<Vec<gpui::Size<gpui::Pixels>>> = Rc::new(vec![size(px(1.), px(ROW_H)); st.commits.len()]);
        let view = cx.entity();
        div()
            .id("commits")
            .flex_1()
            .min_h_0()
            .track_focus(&self.commits_focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                if let Some(delta) = arrow(e) {
                    let row = this.app.step_commit(delta);
                    if row >= 0 {
                        this.commits_scroll.scroll_to_item(row as usize, ScrollStrategy::Nearest);
                    }
                    cx.stop_propagation();
                }
            }))
            .child(
                v_virtual_list(view, "commit-rows", sizes, |this: &mut MainView, range, _, cx| {
                    let p = super::theme::palette(cx).clone();
                    let ui = this.ui.clone();
                    let st = ui.lock();
                    // Near the end of what's loaded: fetch the next page.
                    if range.end + 8 >= st.commits.len() && !st.commits_exhausted && !st.commits_loading {
                        this.go(Intent::LoadMoreCommits);
                    }
                    range
                        .filter_map(|i| st.commits.get(i).map(|c| (i, c.clone())))
                        .map(|(i, c)| this.commit_row(&p, &st, i, c, cx))
                        .collect::<Vec<_>>()
                })
                .track_scroll(&self.commits_scroll),
            )
            .into_any_element()
    }

    fn commit_row(&self, p: &Palette, st: &AppState, i: usize, c: CommitItem, cx: &mut Context<Self>) -> AnyElement {
        let selected = st.selected_commit == c.id;
        let lanes = st.graph_lanes.max(0) as usize;
        let id = c.id.to_string();
        let app = self.app.clone();
        div()
            .id(("commit", i))
            .w_full()
            .h(px(ROW_H))
            .relative()
            .flex()
            .items_center()
            .cursor_pointer()
            .when(selected, |d| {
                d.bg(p.selected).child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(p.brand))
            })
            .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
            .on_click(cx.listener({
                let id = id.clone();
                move |this, _, window, cx| {
                    this.go(Intent::SelectCommit(id.clone()));
                    window.focus(&this.commits_focus, cx);
                }
            }))
            .when(lanes > 0, |d| d.pl(px(6.)).child(graph_cell(p, &c, lanes)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .pl(px(if lanes > 0 { 6. } else { 14. }))
                    .pr(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                label(c.summary.clone())
                                    .flex_1()
                                    .text_color(p.fg)
                                    .when(selected, |d| d.font_weight(FontWeight::SEMIBOLD)),
                            )
                            .when(c.unpushed, |d| d.child(chip("↑ unpushed", p.brand))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(FS_SM))
                            .child(label(format!("{} · {}", c.author, c.when)).flex_1().text_color(p.muted))
                            .when(!c.refs.is_empty(), |d| d.child(chip(c.refs.clone(), p.accent)))
                            .child(
                                div()
                                    .flex_none()
                                    .font_family(p.mono.clone())
                                    .text_size(px(FS_XS))
                                    .text_color(p.subtle)
                                    .child(c.short_id.clone()),
                            ),
                    ),
            )
            .context_menu({
                let (github, branch, head_id, head_undoable, detached) =
                    (!st.github_slug.is_empty(), st.branch.clone(), st.head_id.clone(), st.head_undoable, st.detached);
                let merge = c.merge;
                move |menu, _, _| {
                    let (a1, a2, a3, a4, a5) = (app.clone(), app.clone(), app.clone(), app.clone(), app.clone());
                    let (i1, i2, i3, i4) = (id.clone(), id.clone(), id.clone(), id.clone());
                    let is_head = head_id == id;
                    menu.item(
                        PopupMenuItem::new("Open on GitHub")
                            .disabled(!github)
                            .on_click(move |_, _, _| a1.dispatch(Intent::OpenCommitOnGitHub(i1.clone()))),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(format!("Cherry-pick onto {branch}…"))
                            .disabled(merge || is_head || detached)
                            .on_click(move |_, _, _| a2.dispatch(Intent::CherryPick(i2.clone()))),
                    )
                    .item(
                        PopupMenuItem::new("Revert this commit…")
                            .disabled(merge)
                            .on_click(move |_, _, _| a3.dispatch(Intent::RevertCommit(i3.clone()))),
                    )
                    .item(
                        PopupMenuItem::new("Create tag…")
                            .on_click(move |_, _, _| a4.dispatch(Intent::CreateTag(i4.clone()))),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Undo this commit…")
                            .disabled(!(is_head && head_undoable))
                            .on_click(move |_, _, _| a5.dispatch(Intent::UndoCommit)),
                    )
                }
            })
            .into_any_element()
    }
}

/// The row's slice of the branch graph: its edges, then the commit's dot.
fn graph_cell(p: &Palette, c: &CommitItem, lanes: usize) -> AnyElement {
    let edges: Vec<_> = c
        .edges
        .iter()
        .map(|e| {
            (
                segment(&Edge { from: e.from, to: e.to, top: e.top, color: e.color }, LANE_W, ROW_H),
                p.lane(e.color as i32),
            )
        })
        .collect();
    let dot = p.lane(c.node);
    let merge = c.merge;
    let node_x = c.node as f32 * LANE_W + LANE_W / 2.;
    let d = if merge { 8. } else { 10. };
    let bg = p.bg;
    div()
        .w(px(lanes as f32 * LANE_W))
        .h_full()
        .flex_none()
        .relative()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let o = bounds.origin;
                    for (pts, color) in edges {
                        let at = |(x, y): (f32, f32)| point(o.x + px(x), o.y + px(y));
                        let mut b = PathBuilder::stroke(px(2.));
                        b.move_to(at(pts[0]));
                        b.cubic_bezier_to(at(pts[3]), at(pts[1]), at(pts[2]));
                        if let Ok(path) = b.build() {
                            window.paint_path(path, color);
                        }
                    }
                },
            )
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .left(px(node_x - d / 2.))
                .top(px((ROW_H - d) / 2.))
                .size(px(d))
                .rounded_full()
                .border_2()
                .border_color(dot)
                .bg(if merge { bg } else { dot }),
        )
        .into_any_element()
}
