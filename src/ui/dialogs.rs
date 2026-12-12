//! Modal dialogs and the command palette, drawn over the window while
//! `AppState::dialog` names one.

use super::assets::{Ic, LOGO};
use super::state::AppState;
use super::theme::Palette;
use super::view::{Field, MainView};
use super::widgets::*;
use crate::app::Intent;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, img,
    px, size,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, Textarea};
use gpui_component::{Disableable as _, Sizable as _, v_virtual_list};
use std::rc::Rc;

fn field_label(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_size(px(FS_SM)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted).child(text.into())
}

fn hint(p: &Palette, text: impl Into<SharedString>) -> Div {
    div().text_size(px(FS_SM)).text_color(p.subtle).child(text.into())
}

fn actions() -> Div {
    div().flex().justify_end().gap(px(8.))
}

impl MainView {
    fn close_button(&self, id: &'static str, text: &'static str, primary: bool) -> Button {
        let app = self.app.clone();
        Button::new(id)
            .label(text)
            .when(primary, |b| b.primary())
            .on_click(move |_, _, _| app.dispatch(Intent::CloseDialog))
    }

    fn tap(&self, intent: Intent) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
        let app = self.app.clone();
        move |_, _, _| app.dispatch(intent.clone())
    }

    pub(crate) fn dialog(
        &mut self,
        p: &Palette,
        st: &AppState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name = st.dialog.to_string();
        if name == "palette" {
            return self.palette(p, st, cx);
        }
        let (title, width, body): (SharedString, f32, AnyElement) = match name.as_str() {
            "clone" => ("Clone a repository".into(), 480., self.clone_body(p, st)),
            "new-branch" => ("Create a branch".into(), 480., self.new_branch_body(p, st)),
            "confirm" => (st.confirm_title.clone(), 480., self.confirm_body(p, st)),
            "error" => ("Something went wrong".into(), 620., self.error_body(p, st)),
            "settings" => ("Settings".into(), 560., self.settings_body(p, st)),
            "pull-diverged" => ("Your branch and the remote have diverged".into(), 520., self.diverged_body(p, st)),
            "input" => (st.input_title.clone(), 480., self.input_body(p, st)),
            "stashes" => ("Stashes".into(), 560., self.stashes_body(p, st)),
            "create-pr" => ("Create a pull request".into(), 560., self.create_pr_body(p, st)),
            "about" => ("About Gitust".into(), 460., self.about_body(p, st)),
            _ => return div().into_any_element(),
        };
        let _ = window;
        let app = self.app.clone();
        let confirm = name == "confirm";
        div()
            .id("modal")
            .absolute()
            .inset_0()
            .bg(p.scrim)
            .flex()
            .flex_col()
            .items_center()
            .pt(px(72.))
            .px(px(16.))
            .track_focus(&self.dialog_focus)
            .on_mouse_down(gpui::MouseButton::Left, {
                let app = app.clone();
                move |_, _, _| app.dispatch(Intent::CloseDialog)
            })
            .capture_key_down({
                let app = app.clone();
                move |e: &KeyDownEvent, _, cx| match e.keystroke.key.as_str() {
                    "escape" => {
                        app.dispatch(Intent::CloseDialog);
                        cx.stop_propagation();
                    }
                    "enter" if confirm => {
                        app.dispatch(Intent::ConfirmAccept);
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            })
            .child(
                div()
                    .id("card")
                    .w(px(width))
                    .max_w_full()
                    .max_h(gpui::relative(0.86))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(20.))
                    .rounded(px(12.))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.border)
                    .shadow_xl()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.fg)
                                    .child(title),
                            )
                            .child(icon_button("close-dialog", Ic::Close, "Close", move |_, _, _| {
                                app.dispatch(Intent::CloseDialog)
                            })),
                    )
                    .child(body),
            )
            .into_any_element()
    }

    fn clone_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(field_label(p, "Repository URL or owner/name"))
            .child(Input::new(self.editor(Field::CloneUrl).line()))
            .child(field_label(p, "Local path"))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().flex_1().child(Input::new(self.editor(Field::CloneDest).line())))
                    .child(Button::new("browse-dest").label("Browse…").on_click(self.tap(Intent::BrowseCloneDest))),
            )
            .child(
                div()
                    .text_size(px(FS_XS))
                    .text_color(p.subtle)
                    .child("Cloning uses your installed Git, so your credential manager and SSH keys just work."),
            )
            .child(
                actions().child(self.close_button("cancel", "Cancel", false)).child(
                    Button::new("start-clone")
                        .primary()
                        .label("Clone")
                        .disabled(st.clone_url.is_empty() || st.clone_dest.is_empty() || st.busy)
                        .on_click(self.tap(Intent::StartClone)),
                ),
            )
            .into_any_element()
    }

    fn new_branch_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(field_label(p, "Name"))
            .child(Input::new(self.editor(Field::NewBranch).line()))
            .child(hint(
                p,
                if st.unborn {
                    "The branch will be created when you make your first commit.".to_string()
                } else {
                    format!("Based on {}. Uncommitted changes come along with you.", st.branch)
                },
            ))
            .child(
                actions().child(self.close_button("cancel", "Cancel", false)).child(
                    Button::new("create-branch")
                        .primary()
                        .label("Create and switch")
                        .disabled(st.new_branch_name.is_empty() || st.busy)
                        .on_click(self.tap(Intent::CreateBranch(st.new_branch_name.to_string()))),
                ),
            )
            .into_any_element()
    }

    fn confirm_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(div().text_color(p.muted).child(st.confirm_text.clone()))
            .child(
                actions().child(self.close_button("cancel", "Cancel", false)).child(
                    Button::new("confirm-accept")
                        .map(|b| if st.confirm_danger { b.danger() } else { b.primary() })
                        .label(st.confirm_button.clone())
                        .on_click(self.tap(Intent::ConfirmAccept)),
                ),
            )
            .into_any_element()
    }

    fn error_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .id("error-detail")
                    .h(px(220.))
                    .overflow_y_scroll()
                    .p(px(10.))
                    .rounded(px(6.))
                    .bg(p.bg)
                    .border_1()
                    .border_color(p.border)
                    .font_family(p.mono.clone())
                    .text_size(px(FS_SM))
                    .text_color(p.fg)
                    .child(st.error_detail.clone()),
            )
            .child(actions().child(self.close_button("close", "Close", true)))
            .into_any_element()
    }

    fn settings_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        let segment = |i: i32, text: &'static str| {
            let active = st.theme_mode == i;
            div()
                .id(("theme", i as usize))
                .flex_1()
                .h(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .when(active, |d| d.bg(p.raised).border_1().border_color(p.border).font_weight(FontWeight::SEMIBOLD))
                .when(!active, |d| d.hover(|s| s.bg(p.hover)))
                .text_color(if active { p.fg } else { p.muted })
                .on_click(self.tap(Intent::SetTheme(i)))
                .child(text)
        };
        let key_row = |what: &'static str, keys: &'static str| {
            div()
                .flex()
                .gap(px(12.))
                .text_size(px(FS_SM))
                .child(div().flex_1().text_color(p.fg).child(what))
                .child(div().font_family(p.mono.clone()).text_color(p.muted).child(keys))
        };
        let others = st.gh_accounts.len().saturating_sub(1);
        let account = if st.gh_signed_in {
            format!(
                "Signed in as {}{} · tokens in the OS credential vault",
                st.gh_login,
                if others > 0 { format!(" (+{others} more, switch in the GitHub tab)") } else { String::new() }
            )
        } else {
            "Not signed in".to_string()
        };
        let app = self.app.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(section_label(p, "APPEARANCE"))
            .child(
                div()
                    .h(px(36.))
                    .p(px(3.))
                    .flex()
                    .gap(px(3.))
                    .rounded(px(7.))
                    .bg(p.surface_2)
                    .child(segment(0, "System"))
                    .child(segment(1, "Light"))
                    .child(segment(2, "Dark")),
            )
            .child(section_label(p, "CLONE FOLDER"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        label(st.clone_root.clone())
                            .flex_1()
                            .font_family(p.mono.clone())
                            .text_size(px(FS_SM))
                            .text_color(p.fg),
                    )
                    .child(Button::new("clone-root").label("Change…").on_click(self.tap(Intent::BrowseCloneRoot))),
            )
            .child(section_label(p, "GITHUB"))
            .child(div().flex().items_center().gap(px(8.)).child(label(account).flex_1().text_color(p.fg)).child(
                if st.gh_signed_in {
                    Button::new("sign-out")
                        .label(format!("Sign out {}", st.gh_login))
                        .on_click(self.tap(Intent::GhSignOut))
                } else {
                    Button::new("connect").label("Connect").on_click(move |_, _, _| {
                        app.dispatch(Intent::CloseDialog);
                        app.dispatch(Intent::Tab(3));
                    })
                },
            ))
            .child(section_label(p, "UPDATES"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        Checkbox::new("update-check")
                            .label("Check for a new version once a day")
                            .checked(st.update_check)
                            .on_click({
                                let app = self.app.clone();
                                move |on: &bool, _, _| app.dispatch(Intent::SetUpdateCheck(*on))
                            }),
                    )
                    .child(div().flex_1())
                    .when(!st.update_version.is_empty(), |d| {
                        d.child(
                            Button::new("get-update")
                                .primary()
                                .label(format!("Get {}", st.update_version))
                                .on_click(self.tap(Intent::OpenUrl(st.update_url.to_string()))),
                        )
                    })
                    .child(Button::new("check-now").label("Check now").on_click(self.tap(Intent::CheckUpdates))),
            )
            .child(section_label(p, "KEYBOARD"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(key_row("Command palette", "Ctrl+P"))
                    .child(key_row("Commit", "Ctrl+Enter"))
                    .child(key_row("Fetch · Pull · Push", "Ctrl+Shift+F · L · P"))
                    .child(key_row("New branch · Switch branch", "Ctrl+B · Ctrl+Shift+B"))
                    .child(key_row("Changes · History · Branches · GitHub", "Ctrl+1 … 4"))
                    .child(key_row("Refresh", "F5"))
                    .child(key_row("Terminal · File manager", "Ctrl+` · Ctrl+Shift+E")),
            )
            .child(hdivider(p))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(div().flex_1().text_size(px(FS_XS)).text_color(p.subtle).child(format!(
                        "Gitust {} · Rust + GPUI, no webview{}",
                        st.version,
                        if st.startup_time.is_empty() {
                            String::new()
                        } else {
                            format!(" · window ready in {}", st.startup_time)
                        }
                    )))
                    .child(self.close_button("done", "Done", true)),
            )
            .into_any_element()
    }

    fn diverged_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().text_color(p.fg).child(format!(
                "{} has {} commit(s) that {} doesn't, and the remote has {} you don't. Choose how to combine them:",
                st.branch, st.ahead, st.upstream, st.behind
            )))
            .child(div().text_color(p.muted).child(
                "Merge — keeps both histories as they are and adds a merge commit. The safe choice if you're unsure.",
            ))
            .child(div().text_color(p.muted).child(
                "Rebase — replays your commits on top of the remote for a straight history. Their SHAs change, so only rebase commits you haven't shared.",
            ))
            .child(
                actions()
                    .child(self.close_button("cancel", "Cancel", false))
                    .child(Button::new("rebase").label("Rebase").disabled(st.busy).on_click(self.tap(Intent::PullWith(2))))
                    .child(
                        Button::new("merge")
                            .primary()
                            .label("Merge")
                            .disabled(st.busy)
                            .on_click(self.tap(Intent::PullWith(1))),
                    ),
            )
            .into_any_element()
    }

    fn input_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(field_label(p, st.input_label.clone()))
            .child(Input::new(self.editor(Field::InputValue).line()))
            .when(st.input_has_message, |d| {
                d.child(field_label(p, "Message (optional: makes an annotated tag)"))
                    .child(Textarea::new(self.editor(Field::InputMessage).area()))
            })
            .when(!st.input_hint.is_empty(), |d| d.child(hint(p, st.input_hint.clone())))
            .child(
                actions().child(self.close_button("cancel", "Cancel", false)).child(
                    Button::new("input-accept")
                        .primary()
                        .label(st.input_button.clone())
                        .disabled(st.input_value.is_empty() || st.busy)
                        .on_click(self.tap(Intent::InputAccept)),
                ),
            )
            .into_any_element()
    }

    fn stashes_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .when(st.stashes.is_empty(), |d| d.child(div().text_color(p.muted).child("Nothing stashed.")))
            .when(!st.stashes.is_empty(), |d| {
                d.child(div().id("stash-list").max_h(px(308.)).overflow_y_scroll().flex().flex_col().children(
                    st.stashes.iter().map(|s| {
                        let i = s.index;
                        div()
                            .h(px(44.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .pr(px(4.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(label(s.message.clone()).text_color(p.fg))
                                    .child(
                                        div()
                                            .font_family(p.mono.clone())
                                            .text_size(px(FS_XS))
                                            .text_color(p.subtle)
                                            .child(format!("stash@{{{i}}}")),
                                    ),
                            )
                            .child(
                                Button::new(("apply", i as usize))
                                    .small()
                                    .label("Apply")
                                    .disabled(st.busy)
                                    .on_click(self.tap(Intent::StashApply(i))),
                            )
                            .child(
                                Button::new(("pop", i as usize))
                                    .small()
                                    .label("Pop")
                                    .disabled(st.busy)
                                    .on_click(self.tap(Intent::StashPopAt(i))),
                            )
                            .child(icon_button(
                                ("drop", i as usize),
                                Ic::Close,
                                "Drop this stash",
                                self.tap(Intent::StashDrop(i)),
                            ))
                    }),
                ))
            })
            .child(
                div()
                    .text_size(px(FS_XS))
                    .text_color(p.subtle)
                    .child("Apply keeps the stash; Pop applies and removes it."),
            )
            .child(actions().child(self.close_button("done", "Done", true)))
            .into_any_element()
    }

    fn create_pr_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .font_family(p.mono.clone())
                    .text_size(px(FS_SM))
                    .text_color(p.muted)
                    .child(format!("{} → {} on {}", st.branch, st.pr_base, st.github_slug)),
            )
            .child(field_label(p, "Title"))
            .child(Input::new(self.editor(Field::PrTitle).line()))
            .child(field_label(p, "Description"))
            .child(Textarea::new(self.editor(Field::PrBody).area()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(field_label(p, "Base branch"))
                    .child(div().w(px(180.)).child(Input::new(self.editor(Field::PrBase).line())))
                    .child(Checkbox::new("pr-draft").label("Draft").checked(st.pr_draft).on_click({
                        let ui = self.ui.clone();
                        move |on: &bool, _, _| {
                            let on = *on;
                            ui.update(|st| st.pr_draft = on);
                        }
                    })),
            )
            .child(
                actions().child(self.close_button("cancel", "Cancel", false)).child(
                    Button::new("submit-pr")
                        .primary()
                        .label(if st.pr_draft { "Create draft pull request" } else { "Create pull request" })
                        .disabled(st.pr_title.is_empty() || st.pr_base.is_empty() || st.busy)
                        .on_click(self.tap(Intent::SubmitPr)),
                ),
            )
            .into_any_element()
    }

    fn about_body(&self, p: &Palette, st: &AppState) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div().flex().items_center().gap(px(14.)).child(img(LOGO).size(px(56.)).flex_none()).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(FS_LG))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.fg)
                                .child(format!("Gitust {}", st.version)),
                        )
                        .child(div().text_color(p.muted).child("A tiny, native Git & GitHub client written in Rust.")),
                ),
            )
            .child(
                div()
                    .text_size(px(FS_SM))
                    .text_color(p.muted)
                    .child("Free and open source under the MIT or Apache-2.0 license, at your option."),
            )
            .child(
                div().flex().child(
                    Button::new("about-repo")
                        .icon(Ic::External)
                        .label("github.com/Layfate/Gitust")
                        .on_click(self.tap(Intent::OpenUrl("https://github.com/Layfate/Gitust".into()))),
                ),
            )
            .child(hdivider(p))
            .child(
                div()
                    .text_size(px(FS_XS))
                    .text_color(p.subtle)
                    .child("Built with GPUI and GPUI Component (Apache-2.0). Icons from Lucide (ISC)."),
            )
            .child(actions().child(self.close_button("close", "Close", true)))
            .into_any_element()
    }

    /// The command palette: a search field over a list; Up/Down pick, Enter runs.
    fn palette(&mut self, p: &Palette, st: &AppState, cx: &mut Context<Self>) -> AnyElement {
        let app = self.app.clone();
        let n = st.palette_items.len();
        let list: AnyElement = if n == 0 {
            div()
                .h(px(36.))
                .flex()
                .items_center()
                .justify_center()
                .text_color(p.subtle)
                .child("No matches")
                .into_any_element()
        } else {
            let sizes = Rc::new(vec![size(px(1.), px(36.)); n]);
            div()
                .h(px((n as f32 * 36.).min(396.)))
                .child(
                    v_virtual_list(cx.entity(), "palette-rows", sizes, |this: &mut MainView, range, _, cx| {
                        let p = super::theme::palette(cx).clone();
                        let ui = this.ui.clone();
                        let st = ui.lock();
                        range
                            .filter_map(|i| st.palette_items.get(i).map(|it| (i, it.clone())))
                            .map(|(i, it)| {
                                let selected = i as i32 == st.palette_index;
                                let (app, id) = (this.app.clone(), it.id.to_string());
                                div()
                                    .id(("palette", i))
                                    .w_full()
                                    .h(px(36.))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .px(px(12.))
                                    .rounded(px(6.))
                                    .cursor_pointer()
                                    .when(selected, |d| d.bg(p.selected))
                                    .when(!selected, |d| d.hover(|s| s.bg(p.hover)))
                                    .on_click(move |_, _, _| app.dispatch(Intent::PaletteRun(id.clone())))
                                    .child(
                                        div()
                                            .w(px(64.))
                                            .flex_none()
                                            .text_size(px(FS_XS))
                                            .text_color(p.subtle)
                                            .child(it.group.clone()),
                                    )
                                    .child(label(it.label.clone()).flex_1().text_color(p.fg))
                                    .child(
                                        div()
                                            .flex_none()
                                            .font_family(p.mono.clone())
                                            .text_size(px(FS_XS))
                                            .text_color(p.subtle)
                                            .child(it.hint.clone()),
                                    )
                                    .into_any_element()
                            })
                            .collect::<Vec<_>>()
                    })
                    .track_scroll(&self.palette_scroll),
                )
                .into_any_element()
        };
        div()
            .id("palette-scrim")
            .absolute()
            .inset_0()
            .bg(p.scrim)
            .flex()
            .flex_col()
            .items_center()
            .pt(px(72.))
            .px(px(16.))
            .on_mouse_down(gpui::MouseButton::Left, {
                let app = app.clone();
                move |_, _, _| app.dispatch(Intent::CloseDialog)
            })
            .capture_key_down(cx.listener(move |this, e: &KeyDownEvent, _, cx| {
                let key = e.keystroke.key.as_str();
                let step = match key {
                    "down" => 1,
                    "up" => -1,
                    "escape" => {
                        this.go(Intent::CloseDialog);
                        cx.stop_propagation();
                        return;
                    }
                    _ => return,
                };
                let ix = this.ui.update(|st| {
                    let last = st.palette_items.len() as i32 - 1;
                    st.palette_index = (st.palette_index + step).clamp(0, last.max(0));
                    st.palette_index
                });
                this.palette_scroll.scroll_to_item(ix as usize, ScrollStrategy::Nearest);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .w(px(600.))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(8.))
                    .rounded(px(12.))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.border)
                    .shadow_xl()
                    .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(Input::new(self.editor(Field::PaletteQuery).line()))
                    .child(list),
            )
            .into_any_element()
    }
}
