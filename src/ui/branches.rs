//! The Branches tab: local branches, remote branches and tags.

use super::assets::Ic;
use super::state::{AppState, BranchItem};
use super::theme::Palette;
use super::view::{Field, MainView};
use super::widgets::*;
use crate::app::Intent;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px, size,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_component::{Sizable as _, v_virtual_list};
use std::rc::Rc;

fn kind(b: &BranchItem) -> u8 {
    if b.is_tag {
        2
    } else if b.is_remote {
        1
    } else {
        0
    }
}

/// Whether row `i` starts a new section (local, remote, tags).
fn starts_section(list: &[BranchItem], i: usize) -> bool {
    i == 0 || kind(&list[i]) != kind(&list[i - 1])
}

impl MainView {
    pub(crate) fn branches_view(&mut self, p: &Palette, st: &AppState, cx: &mut Context<Self>) -> AnyElement {
        let app = self.app.clone();
        let list: AnyElement = if st.branches.is_empty() {
            empty_state(
                p,
                Ic::Branch,
                if st.unborn { "No branches yet" } else { "No matching branches" },
                if st.unborn { "Branches appear after your first commit." } else { "" },
            )
            .into_any_element()
        } else {
            let sizes: Rc<Vec<gpui::Size<gpui::Pixels>>> = Rc::new(
                (0..st.branches.len())
                    .map(|i| {
                        let head = if starts_section(&st.branches, i) { if i == 0 { 26. } else { 38. } } else { 0. };
                        size(px(1.), px(50. + head))
                    })
                    .collect(),
            );
            let view = cx.entity();
            div()
                .flex_1()
                .min_h_0()
                .child(
                    v_virtual_list(view, "branch-rows", sizes, |this: &mut MainView, range, _, cx| {
                        let p = super::theme::palette(cx).clone();
                        let ui = this.ui.clone();
                        let st = ui.lock();
                        range
                            .filter(|&i| i < st.branches.len())
                            .map(|i| this.branch_row(&p, &st, i))
                            .collect::<Vec<_>>()
                    })
                    .track_scroll(&self.branches_scroll),
                )
                .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(16.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().flex_1().child(Input::new(self.editor(Field::BranchQuery).line()).cleanable(true)))
                    .child(
                        Button::new("new-branch")
                            .primary()
                            .icon(Ic::Plus)
                            .label("New branch")
                            .on_click(move |_, _, _| app.dispatch(Intent::ShowDialog("new-branch".into()))),
                    ),
            )
            .child(list)
            .into_any_element()
    }

    fn branch_row(&self, p: &Palette, st: &AppState, i: usize) -> AnyElement {
        let b = st.branches[i].clone();
        let app = self.app.clone();
        let section = starts_section(&st.branches, i).then(|| match kind(&b) {
            2 => "TAGS",
            1 => "REMOTE BRANCHES",
            _ => "LOCAL BRANCHES",
        });
        let name = b.name.to_string();
        let (remote, tag, head) = (b.is_remote, b.is_tag, b.is_head);
        let group: SharedString = format!("branch-{i}").into();
        let mut detail = b.summary.to_string();
        if !b.when.is_empty() {
            detail.push_str(&format!("  · {}", b.when));
        }
        if !b.upstream.is_empty() {
            detail.push_str(&if tag { format!("  · {}", b.upstream) } else { format!("  · tracks {}", b.upstream) });
        }
        let ab = {
            let mut s = String::new();
            if b.ahead > 0 {
                s.push_str(&format!("↑{}", b.ahead));
            }
            if b.ahead > 0 && b.behind > 0 {
                s.push(' ');
            }
            if b.behind > 0 {
                s.push_str(&format!("↓{}", b.behind));
            }
            s
        };
        let row = div()
            .id(("branch", i))
            .h(px(50.))
            .flex()
            .items_center()
            .gap(px(10.))
            .pl(px(12.))
            .pr(px(10.))
            .rounded(px(6.))
            .group(group.clone())
            .hover(|s| s.bg(p.hover))
            .on_click({
                let (app, name) = (app.clone(), name.clone());
                move |e, _, _| {
                    if e.click_count() >= 2 && !head && !tag {
                        app.dispatch(Intent::Checkout(name.clone(), remote));
                    }
                }
            })
            .child(icon(
                if tag {
                    Ic::Tag
                } else if remote {
                    Ic::Cloud
                } else {
                    Ic::Branch
                },
                16.,
                if head { p.brand } else { p.muted },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                label(b.name.clone())
                                    .font_family(p.mono.clone())
                                    .text_color(p.fg)
                                    .when(head, |d| d.font_weight(FontWeight::BOLD)),
                            )
                            .when(head, |d| d.child(chip("current", p.brand)))
                            .when(!ab.is_empty(), |d| d.child(chip(ab, p.accent))),
                    )
                    .child(label(detail).text_size(px(FS_SM)).text_color(p.muted)),
            )
            .when(!head && !tag, |d| {
                let (app, name) = (app.clone(), name.clone());
                d.child(
                    div().invisible().group_hover(group.clone(), |s| s.visible()).child(
                        Button::new(("switch", i))
                            .small()
                            .label("Switch")
                            .on_click(move |_, _, _| app.dispatch(Intent::Checkout(name.clone(), remote))),
                    ),
                )
            })
            .context_menu({
                let (branch, remote_name) = (st.branch.clone(), st.remote.clone());
                move |menu, _, _| {
                    let a = |intent: Intent| {
                        let app = app.clone();
                        move |_: &gpui::ClickEvent, _: &mut gpui::Window, _: &mut gpui::App| {
                            app.dispatch(intent.clone())
                        }
                    };
                    menu.item(
                        PopupMenuItem::new("Switch to this branch")
                            .disabled(head)
                            .on_click(a(Intent::Checkout(name.clone(), remote))),
                    )
                    .item(
                        PopupMenuItem::new(format!("Merge into {branch}…"))
                            .disabled(head)
                            .on_click(a(Intent::MergeBranch(name.clone()))),
                    )
                    .item(
                        PopupMenuItem::new("Rename…")
                            .disabled(remote || tag)
                            .on_click(a(Intent::RenameBranch(name.clone()))),
                    )
                    .item(
                        PopupMenuItem::new(format!("Push tag to {remote_name}"))
                            .disabled(!tag || remote_name.is_empty())
                            .on_click(a(Intent::PushTag(name.clone()))),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new(if tag { "Delete tag…" } else { "Delete branch…" })
                            .disabled(!(tag || (!head && !remote)))
                            .on_click(a(if tag {
                                Intent::DeleteTag(name.clone())
                            } else {
                                Intent::DeleteBranch(name.clone())
                            })),
                    )
                }
            });
        div()
            .w_full()
            .flex()
            .flex_col()
            .when_some(section, |d, title| {
                d.child(
                    div()
                        .pl(px(12.))
                        .pt(px(if i == 0 { 2. } else { 14. }))
                        .h(px(if i == 0 { 26. } else { 38. }))
                        .flex()
                        .items_end()
                        .pb(px(6.))
                        .child(section_label(p, title)),
                )
            })
            .child(row)
            .into_any_element()
    }
}
