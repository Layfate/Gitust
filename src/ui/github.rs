//! The GitHub tab: sign-in, then repositories, pull requests, issues and notifications.

use super::assets::Ic;
use super::state::{AppState, GhItem, GhRepoItem};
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
use gpui_component::checkbox::Checkbox;
use gpui_component::input::Input;
use gpui_component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_component::spinner::Spinner;
use gpui_component::{Disableable as _, Sizable as _, v_virtual_list};
use std::rc::Rc;

impl MainView {
    pub(crate) fn github_view(&mut self, p: &Palette, st: &AppState, cx: &mut Context<Self>) -> AnyElement {
        if !st.gh_signed_in || st.gh_adding_account {
            return self.sign_in_panel(p, st, cx);
        }
        let app = self.app.clone();
        let tab = |i: i32, title: &'static str, ic: Ic| {
            let app = app.clone();
            tab_button(p, ("gh-tab", i as usize), title, ic, st.gh_tab == i, true, 0, move |_, _, _| {
                app.dispatch(Intent::GhTab(i))
            })
        };
        let list: AnyElement = if st.gh_tab == 0 {
            if st.gh_repos.is_empty() {
                empty_state(p, Ic::Repo, if st.gh_loading { "Loading repositories…" } else { "No repositories" }, "")
                    .into_any_element()
            } else {
                let sizes = Rc::new(vec![size(px(1.), px(66.)); st.gh_repos.len()]);
                div()
                    .flex_1()
                    .min_h_0()
                    .child(
                        v_virtual_list(cx.entity(), "gh-repos", sizes, |this: &mut MainView, range, _, cx| {
                            let p = super::theme::palette(cx).clone();
                            let ui = this.ui.clone();
                            let st = ui.lock();
                            range
                                .filter_map(|i| st.gh_repos.get(i).map(|r| this.gh_repo_row(&p, i, r.clone())))
                                .collect::<Vec<_>>()
                        })
                        .track_scroll(&self.gh_scroll),
                    )
                    .into_any_element()
            }
        } else if st.gh_items.is_empty() {
            let (ic, title, message) = match st.gh_tab {
                3 => (Ic::Bell, "Inbox zero", "No unread notifications."),
                1 => (Ic::Pr, "Nothing open", "No open items involving you here."),
                _ => (Ic::Issue, "Nothing open", "No open items involving you here."),
            };
            if st.gh_loading {
                empty_state(p, ic, "Loading…", "").into_any_element()
            } else {
                empty_state(p, ic, title, message).into_any_element()
            }
        } else {
            let sizes = Rc::new(vec![size(px(1.), px(56.)); st.gh_items.len()]);
            div()
                .flex_1()
                .min_h_0()
                .child(
                    v_virtual_list(cx.entity(), "gh-items", sizes, |this: &mut MainView, range, _, cx| {
                        let p = super::theme::palette(cx).clone();
                        let ui = this.ui.clone();
                        let st = ui.lock();
                        range
                            .filter_map(|i| st.gh_items.get(i).map(|r| this.gh_item_row(&p, i, r.clone())))
                            .collect::<Vec<_>>()
                    })
                    .track_scroll(&self.gh_scroll),
                )
                .into_any_element()
        };
        let accounts = st.gh_accounts.clone();
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .pl(px(10.))
                    .pr(px(12.))
                    .pt(px(6.))
                    .child(tab(0, "Repositories", Ic::Repo))
                    .child(tab(1, "Pull requests", Ic::Pr))
                    .child(tab(2, "Issues", Ic::Issue))
                    .child(tab(3, "Notifications", Ic::Bell))
                    .child(div().flex_1())
                    .when((st.gh_tab == 1 || st.gh_tab == 2) && !st.github_slug.is_empty(), |d| {
                        let app = app.clone();
                        d.child(
                            Checkbox::new("gh-scope")
                                .label(format!("Only {}", st.github_slug))
                                .checked(st.gh_this_repo)
                                .on_click(move |on: &bool, _, _| app.dispatch(Intent::GhScope(*on))),
                        )
                    })
                    .when(st.gh_loading, |d| {
                        d.child(div().pl(px(6.)).child(Spinner::new().with_size(px(16.)).color(p.muted)))
                    })
                    .child({
                        let app = app.clone();
                        icon_button("gh-refresh", Ic::Fetch, "Refresh", move |_, _, _| app.dispatch(Intent::GhRefresh))
                            .enabled(!st.gh_loading)
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(16.))
                    .pt(px(6.))
                    .pb(px(8.))
                    .child(div().flex_1().child(Input::new(self.editor(Field::GhQuery).line()).cleanable(true)))
                    .when(st.has_repo, |d| {
                        let app = app.clone();
                        d.child(
                            Checkbox::new("gh-pin")
                                .label("Use for this repository")
                                .checked(st.gh_account_pinned)
                                .on_click(move |on: &bool, _, _| app.dispatch(Intent::GhPinAccount(*on))),
                        )
                    })
                    .child({
                        let app = app.clone();
                        let current = st.gh_login.clone();
                        Button::new("gh-account")
                            .small()
                            .w(px(190.))
                            .icon(Ic::User)
                            .label(current.clone())
                            .dropdown_caret(true)
                            .dropdown_menu(move |menu, _, _| {
                                accounts.iter().fold(menu, |menu, login| {
                                    let (app, login) = (app.clone(), login.clone());
                                    menu.item(PopupMenuItem::new(login.clone()).checked(login == current).on_click(
                                        move |_, _, _| app.dispatch(Intent::GhSwitchAccount(login.to_string())),
                                    ))
                                })
                            })
                    })
                    .child({
                        let app = app.clone();
                        icon_button("gh-add-account", Ic::Plus, "Add another GitHub account", move |_, _, _| {
                            app.dispatch(Intent::GhAddAccount)
                        })
                    }),
            )
            .when(!st.gh_error.is_empty(), |d| {
                d.child(div().px(px(16.)).pb(px(8.)).child(banner(p, st.gh_error.clone(), p.red)))
            })
            .child(hdivider(p))
            .child(list)
            .into_any_element()
    }

    fn sign_in_panel(&self, p: &Palette, st: &AppState, cx: &mut Context<Self>) -> AnyElement {
        let app = self.app.clone();
        let tap = |intent: Intent| {
            let app = app.clone();
            move |_: &gpui::ClickEvent, _: &mut gpui::Window, _: &mut gpui::App| app.dispatch(intent.clone())
        };
        let waiting = st.signing_in && !st.device_code.is_empty();
        let token = self.editor(Field::Token).line().clone();
        let token_empty = token.read(cx).value().is_empty();
        let body = if waiting {
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(div().text_color(p.fg).child("Enter this code on GitHub:"))
                .child(
                    div()
                        .h(px(56.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.border_strong)
                        .font_family(p.mono.clone())
                        .text_size(px(26.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.fg)
                        .child(st.device_code.clone()),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(
                            Button::new("open-device")
                                .primary()
                                .flex_1()
                                .label(format!("Open {}", st.device_url))
                                .on_click(tap(Intent::OpenUrl(st.device_url.to_string()))),
                        )
                        .child(button("cancel-device", "Cancel").on_click(tap(Intent::GhCancelSignIn))),
                )
                .child(div().text_size(px(FS_SM)).text_color(p.subtle).child("Waiting for you to authorize Gitust…"))
        } else {
            let save_token = {
                let (app, token) = (app.clone(), token.clone());
                move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
                    app.dispatch(Intent::GhSignInToken(token.read(cx).value().to_string()))
                }
            };
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .when(st.device_flow_available, |d| {
                    d.child(
                        Button::new("sign-in-device")
                            .primary()
                            .w_full()
                            .label("Sign in with your browser")
                            .disabled(st.signing_in)
                            .on_click(tap(Intent::GhSignInDevice)),
                    )
                })
                .child(
                    Button::new("sign-in-cli")
                        .w_full()
                        .when(!st.device_flow_available, |b| b.primary())
                        .icon(Ic::Terminal)
                        .label("Use my GitHub CLI login (gh)")
                        .disabled(st.signing_in)
                        .on_click(tap(Intent::GhSignInCli)),
                )
                .child(
                    div()
                        .pt(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(hdivider(p).flex_1())
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(FS_XS))
                                .text_color(p.subtle)
                                .child("or paste a personal access token"),
                        )
                        .child(hdivider(p).flex_1()),
                )
                .child(
                    div().flex().gap(px(8.)).child(div().flex_1().child(Input::new(&token).mask_toggle())).child(
                        button("save-token", "Save").disabled(token_empty || st.signing_in).on_click(save_token),
                    ),
                )
                .child(
                    div()
                        .text_size(px(FS_XS))
                        .text_color(p.subtle)
                        .child("Token scopes used: repo, read:org, notifications. Fine-grained tokens work too."),
                )
        };
        div()
            .id("sign-in")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(24.))
            .child(
                div()
                    .w(px(480.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .p(px(24.))
                    .rounded(px(12.))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(icon(Ic::Cloud, 28., p.brand))
                            .child(
                                div()
                                    .text_size(px(FS_XL))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.fg)
                                    .child(if st.gh_adding_account {
                                        "Add another GitHub account"
                                    } else {
                                        "Connect GitHub"
                                    }),
                            ),
                    )
                    .child(div().text_color(p.muted).child(
                        "Optional. Local Git works fully without an account. Connecting lets you browse your repositories, pull requests, issues and notifications. The token is kept in your OS credential vault — never written to disk in plain text.",
                    ))
                    .child(body)
                    .when(!st.gh_error.is_empty(), |d| d.child(div().text_color(p.red).child(st.gh_error.clone())))
                    .when(st.gh_adding_account, |d| {
                        d.child(
                            div()
                                .flex()
                                .justify_end()
                                .child(button("cancel-add", "Cancel").on_click(tap(Intent::GhCancelAddAccount))),
                        )
                    }),
            )
            .into_any_element()
    }

    fn gh_repo_row(&self, p: &Palette, i: usize, r: GhRepoItem) -> AnyElement {
        let app = self.app.clone();
        let local = r.local_path.to_string();
        let clone_url = r.clone_url.to_string();
        let open_or_clone = {
            let (app, local, clone_url) = (app.clone(), local.clone(), clone_url.clone());
            move || {
                app.dispatch(if local.is_empty() {
                    Intent::ShowClone(clone_url.clone())
                } else {
                    Intent::OpenRepo(local.clone())
                })
            }
        };
        let mut meta = String::new();
        if !r.language.is_empty() {
            meta.push_str(&format!("{}  ·  ", r.language));
        }
        meta.push_str(&format!("★ {}  ·  updated {}", r.stars, r.updated));
        div()
            .w_full()
            .px(px(6.))
            .h(px(66.))
            .child(
                div()
                    .id(("gh-repo", i))
                    .h(px(62.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pl(px(12.))
                    .pr(px(10.))
                    .rounded(px(6.))
                    .hover(|s| s.bg(p.hover))
                    .on_click({
                        let f = open_or_clone.clone();
                        move |e, _, _| {
                            if e.click_count() >= 2 {
                                f()
                            }
                        }
                    })
                    .child(icon(if r.private { Ic::Lock } else { Ic::Repo }, 16., p.muted))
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
                                    .gap(px(6.))
                                    .child(
                                        label(r.full_name.clone()).font_weight(FontWeight::SEMIBOLD).text_color(p.fg),
                                    )
                                    .when(r.private, |d| d.child(chip("private", p.muted)))
                                    .when(r.fork, |d| d.child(chip("fork", p.muted)))
                                    .when(r.archived, |d| d.child(chip("archived", p.yellow)))
                                    .when(!local.is_empty(), |d| d.child(chip("cloned", p.green))),
                            )
                            .when(!r.description.is_empty(), |d| {
                                d.child(label(r.description.clone()).text_size(px(FS_SM)).text_color(p.muted))
                            })
                            .child(label(meta).text_size(px(FS_XS)).text_color(p.subtle)),
                    )
                    .child({
                        let f = open_or_clone.clone();
                        Button::new(("gh-open", i))
                            .small()
                            .when(local.is_empty(), |b| b.primary())
                            .label(if local.is_empty() { "Clone" } else { "Open" })
                            .on_click(move |_, _, _| f())
                    })
                    .child({
                        let url = r.html_url.to_string();
                        icon_button(("gh-web", i), Ic::External, "Open on GitHub", move |_, _, _| {
                            app.dispatch(Intent::OpenUrl(url.clone()))
                        })
                    }),
            )
            .into_any_element()
    }

    fn gh_item_row(&self, p: &Palette, i: usize, it: GhItem) -> AnyElement {
        let app = self.app.clone();
        let tone = p.gh_state(&it.state);
        let ic = match it.kind.as_str() {
            "pr" => Ic::Pr,
            "issue" => Ic::Issue,
            _ => Ic::Bell,
        };
        let ic_color = if it.kind == "notification" { if it.unread { p.accent } else { p.subtle } } else { tone };
        let group: SharedString = format!("gh-item-{i}").into();
        let url = it.url.to_string();
        div()
            .w_full()
            .px(px(6.))
            .h(px(56.))
            .child(
                div()
                    .id(("gh-item", i))
                    .h(px(52.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(12.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .group(group.clone())
                    .hover(|s| s.bg(p.hover))
                    .on_click(move |_, _, _| app.dispatch(Intent::OpenUrl(url.clone())))
                    .child(icon(ic, 16., ic_color))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(label(it.title.clone()).text_color(p.fg).font_weight(if it.unread {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            }))
                            .child(label(it.subtitle.clone()).text_size(px(FS_SM)).text_color(p.muted)),
                    )
                    .when(!it.state.is_empty(), |d| d.child(chip(it.state.clone(), tone)))
                    .child(div().invisible().group_hover(group, |s| s.visible()).child(icon(
                        Ic::External,
                        13.,
                        p.muted,
                    ))),
            )
            .into_any_element()
    }
}
