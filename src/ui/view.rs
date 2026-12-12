//! The main window: sidebar, repository header, tabs, the active view, the
//! status bar and whichever dialog is open.

use super::assets::{Ic, LOGO};
use super::state::{AppState, UiHandle};
use super::theme::{self, Palette};
use super::widgets::*;
use super::{MenuState, install_menus};
use crate::app::{App as Controller, Intent};
use futures::StreamExt as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, img, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_component::menu::{AppMenuBar, ContextMenuExt as _, PopupMenuItem};
use gpui_component::progress::Progress;
use gpui_component::spinner::Spinner;
use gpui_component::{Sizable as _, VirtualListScrollHandle};
use std::sync::Arc;

/// A text field whose value lives in [`AppState`] (two-way: typing writes the
/// state; the controller changing the state rewrites the field).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Field {
    CommitSummary,
    CommitBody,
    HistoryQuery,
    BranchQuery,
    GhQuery,
    CloneUrl,
    CloneDest,
    NewBranch,
    InputValue,
    InputMessage,
    PrTitle,
    PrBody,
    PrBase,
    /// Not stored: the palette query only drives the controller's search.
    PaletteQuery,
    /// Not stored: a token goes straight to sign-in.
    Token,
}

impl Field {
    fn get(self, st: &AppState) -> Option<SharedString> {
        Some(match self {
            Field::CommitSummary => st.commit_summary.clone(),
            Field::CommitBody => st.commit_body.clone(),
            Field::HistoryQuery => st.history_query.clone(),
            Field::BranchQuery => st.branch_query.clone(),
            Field::GhQuery => st.gh_query.clone(),
            Field::CloneUrl => st.clone_url.clone(),
            Field::CloneDest => st.clone_dest.clone(),
            Field::NewBranch => st.new_branch_name.clone(),
            Field::InputValue => st.input_value.clone(),
            Field::InputMessage => st.input_message.clone(),
            Field::PrTitle => st.pr_title.clone(),
            Field::PrBody => st.pr_body.clone(),
            Field::PrBase => st.pr_base.clone(),
            Field::PaletteQuery | Field::Token => return None,
        })
    }

    fn put(self, st: &mut AppState, v: SharedString) {
        match self {
            Field::CommitSummary => st.commit_summary = v,
            Field::CommitBody => st.commit_body = v,
            Field::HistoryQuery => st.history_query = v,
            Field::BranchQuery => st.branch_query = v,
            Field::GhQuery => st.gh_query = v,
            Field::CloneUrl => st.clone_url = v,
            Field::CloneDest => st.clone_dest = v,
            Field::NewBranch => st.new_branch_name = v,
            Field::InputValue => st.input_value = v,
            Field::InputMessage => st.input_message = v,
            Field::PrTitle => st.pr_title = v,
            Field::PrBody => st.pr_body = v,
            Field::PrBase => st.pr_base = v,
            Field::PaletteQuery | Field::Token => {}
        }
    }
}

#[derive(Clone)]
pub(crate) enum Editor {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
}

impl Editor {
    pub(crate) fn value(&self, cx: &App) -> SharedString {
        match self {
            Editor::Line(e) => e.read(cx).value(),
            Editor::Area(e) => e.read(cx).value(),
        }
    }

    fn set(&self, v: SharedString, window: &mut Window, cx: &mut App) {
        match self {
            Editor::Line(e) => e.update(cx, |s, cx| s.set_value(v, window, cx)),
            Editor::Area(e) => e.update(cx, |s, cx| s.set_value(v, window, cx)),
        }
    }

    pub(crate) fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Editor::Line(e) => e.update(cx, |s, cx| s.focus(window, cx)),
            Editor::Area(e) => e.update(cx, |s, cx| s.focus(window, cx)),
        }
    }

    pub(crate) fn line(&self) -> &Entity<InputState> {
        match self {
            Editor::Line(e) => e,
            Editor::Area(_) => panic!("not a single-line input"),
        }
    }

    pub(crate) fn area(&self) -> &Entity<TextareaState> {
        match self {
            Editor::Area(e) => e,
            Editor::Line(_) => panic!("not a text area"),
        }
    }
}

pub(crate) struct Bound {
    pub(crate) editor: Editor,
    last: SharedString,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Split {
    Changes,
    History,
}

pub struct MainView {
    pub(crate) app: Arc<Controller>,
    pub(crate) ui: UiHandle,
    pub(crate) fields: Vec<(Field, Bound)>,
    pub(crate) files_focus: FocusHandle,
    pub(crate) commits_focus: FocusHandle,
    pub(crate) dialog_focus: FocusHandle,
    pub(crate) changes_scroll: VirtualListScrollHandle,
    pub(crate) commits_scroll: VirtualListScrollHandle,
    pub(crate) diff_scroll: VirtualListScrollHandle,
    pub(crate) branches_scroll: VirtualListScrollHandle,
    pub(crate) gh_scroll: VirtualListScrollHandle,
    pub(crate) palette_scroll: VirtualListScrollHandle,
    /// Splitter being dragged: which, pointer x and width when it started.
    drag: Option<(Split, f32, f32)>,
    menu_bar: Option<Entity<AppMenuBar>>,
    seen_dialog: SharedString,
    seen_diff_rev: u64,
    seen_theme: i32,
    seen_title: String,
    seen_menus: MenuState,
    _subs: Vec<Subscription>,
}

impl MainView {
    pub fn new(app: Arc<Controller>, ui: UiHandle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut subs = Vec::new();
        let mut fields = Vec::new();
        let line = |placeholder: &str, window: &mut Window, cx: &mut Context<Self>| {
            let p = SharedString::from(placeholder.to_string());
            Editor::Line(cx.new(|cx| InputState::new(window, cx).placeholder(p)))
        };
        let area = |placeholder: &str, rows: usize, window: &mut Window, cx: &mut Context<Self>| {
            let p = SharedString::from(placeholder.to_string());
            Editor::Area(cx.new(|cx| TextareaState::new(window, cx).rows(rows).placeholder(p)))
        };
        let specs: Vec<(Field, Editor)> = vec![
            (Field::CommitSummary, line("Summary (required)", window, cx)),
            (Field::CommitBody, area("Description", 4, window, cx)),
            (Field::HistoryQuery, line("Filter by message, author or SHA", window, cx)),
            (Field::BranchQuery, line("Filter branches", window, cx)),
            (Field::GhQuery, line("Filter", window, cx)),
            (
                Field::CloneUrl,
                line("https://github.com/owner/repo  ·  git@host:owner/repo.git  ·  owner/repo", window, cx),
            ),
            (Field::CloneDest, line("", window, cx)),
            (Field::NewBranch, line("feature/my-change", window, cx)),
            (Field::InputValue, line("", window, cx)),
            (Field::InputMessage, area("", 3, window, cx)),
            (Field::PrTitle, line("", window, cx)),
            (Field::PrBody, area("", 5, window, cx)),
            (Field::PrBase, line("", window, cx)),
            (Field::PaletteQuery, line("Type a command, repository or branch…", window, cx)),
            (
                Field::Token,
                Editor::Line(
                    cx.new(|cx| InputState::new(window, cx).masked(true).placeholder("ghp_… or github_pat_…")),
                ),
            ),
        ];
        for (field, editor) in specs {
            match &editor {
                Editor::Line(e) => {
                    subs.push(cx.subscribe_in(e, window, move |this, _, ev: &InputEvent, window, cx| {
                        this.on_input(field, ev, window, cx)
                    }))
                }
                Editor::Area(e) => {
                    subs.push(cx.subscribe_in(e, window, move |this, _, ev: &InputEvent, window, cx| {
                        this.on_input(field, ev, window, cx)
                    }))
                }
            }
            fields.push((field, Bound { editor, last: SharedString::default() }));
        }

        // The controller wakes the window from any thread; redraws happen here.
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<()>();
        ui.set_waker(move || {
            let _ = tx.unbounded_send(());
        });
        cx.spawn_in(window, async move |this, cx| {
            while rx.next().await.is_some() {
                if this.update_in(cx, |view, window, cx| view.sync(window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        // Follow the OS light/dark switch while the theme is "System".
        subs.push(cx.observe_window_appearance(window, |this, window, cx| {
            let mode = this.ui.lock().theme_mode;
            if mode == 0 {
                theme::apply(0, Some(window), cx);
            }
        }));

        let menu_bar = (!cfg!(target_os = "macos")).then(|| AppMenuBar::new(cx));
        let theme_mode = ui.lock().theme_mode;
        theme::apply(theme_mode, Some(window), cx);

        Self {
            app,
            ui,
            fields,
            files_focus: cx.focus_handle(),
            commits_focus: cx.focus_handle(),
            dialog_focus: cx.focus_handle(),
            changes_scroll: VirtualListScrollHandle::new(),
            commits_scroll: VirtualListScrollHandle::new(),
            diff_scroll: VirtualListScrollHandle::new(),
            branches_scroll: VirtualListScrollHandle::new(),
            gh_scroll: VirtualListScrollHandle::new(),
            palette_scroll: VirtualListScrollHandle::new(),
            drag: None,
            menu_bar,
            seen_dialog: SharedString::default(),
            seen_diff_rev: 0,
            seen_theme: theme_mode,
            seen_title: String::new(),
            seen_menus: MenuState::default(),
            _subs: subs,
        }
    }

    pub(crate) fn go(&self, intent: Intent) {
        self.app.dispatch(intent);
    }

    pub(crate) fn editor(&self, f: Field) -> &Editor {
        &self.fields.iter().find(|(k, _)| *k == f).expect("every field has an editor").1.editor
    }

    /// The controller changed something: bring the fields, focus, theme,
    /// title and menus in line with the state, then redraw.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ui.woken();
        let (updates, dialog, diff_rev, theme_mode, title, menus) = {
            let st = self.ui.lock();
            let mut updates = Vec::new();
            for (f, b) in &mut self.fields {
                if let Some(v) = f.get(&st)
                    && v != b.last
                {
                    b.last = v.clone();
                    updates.push((b.editor.clone(), v));
                }
            }
            let title = if st.has_repo {
                format!("{} · {} — Gitust", st.repo_name, st.branch)
            } else {
                "Gitust".to_string()
            };
            (updates, st.dialog.clone(), st.diff_rev, st.theme_mode, title, MenuState::of(&st))
        };
        for (editor, v) in updates {
            if editor.value(cx) != v {
                editor.set(v, window, cx);
            }
        }
        if dialog != self.seen_dialog {
            self.seen_dialog = dialog.clone();
            self.dialog_opened(&dialog, window, cx);
        }
        if diff_rev != self.seen_diff_rev {
            self.seen_diff_rev = diff_rev;
            self.diff_scroll.scroll_to_item(0, gpui::ScrollStrategy::Top);
        }
        if theme_mode != self.seen_theme {
            self.seen_theme = theme_mode;
            theme::apply(theme_mode, Some(window), cx);
        }
        if title != self.seen_title {
            window.set_window_title(&title);
            self.seen_title = title;
        }
        if menus != self.seen_menus {
            install_menus(&menus, cx);
            if let Some(bar) = &self.menu_bar {
                bar.update(cx, |b, cx| b.reload(cx));
            }
            self.seen_menus = menus;
        }
        cx.notify();
    }

    fn dialog_opened(&mut self, dialog: &str, window: &mut Window, cx: &mut Context<Self>) {
        let focus = match dialog {
            "clone" => Some(Field::CloneUrl),
            "new-branch" => Some(Field::NewBranch),
            "input" => Some(Field::InputValue),
            "create-pr" => Some(Field::PrTitle),
            "palette" => {
                let e = self.editor(Field::PaletteQuery).clone();
                e.set(SharedString::default(), window, cx);
                Some(Field::PaletteQuery)
            }
            _ => None,
        };
        match focus {
            Some(f) => self.editor(f).clone().focus(window, cx),
            None if !dialog.is_empty() => window.focus(&self.dialog_focus, cx),
            None => {}
        }
    }

    fn on_input(&mut self, field: Field, ev: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            InputEvent::Change => {
                let v = self.editor(field).value(cx);
                if let Some((_, b)) = self.fields.iter_mut().find(|(k, _)| *k == field) {
                    b.last = v.clone();
                }
                self.ui.update(|st| field.put(st, v.clone()));
                let text = v.to_string();
                match field {
                    Field::HistoryQuery => self.go(Intent::HistoryFilter(text)),
                    Field::BranchQuery => self.go(Intent::BranchFilter(text)),
                    Field::GhQuery => self.go(Intent::GhFilter(text)),
                    Field::CloneUrl => self.go(Intent::CloneUrlEdited(text)),
                    Field::PaletteQuery => {
                        self.ui.update(|st| st.palette_index = 0);
                        self.go(Intent::PaletteQuery(text));
                    }
                    _ => {}
                }
            }
            InputEvent::PressEnter { secondary, .. } => match field {
                Field::CommitSummary => {
                    if self.can_commit() {
                        self.go(Intent::Commit);
                    }
                }
                Field::CommitBody if *secondary => self.go(Intent::Commit),
                Field::CloneUrl | Field::CloneDest => self.go(Intent::StartClone),
                Field::NewBranch => {
                    let name = self.editor(Field::NewBranch).value(cx).to_string();
                    self.go(Intent::CreateBranch(name));
                }
                Field::InputValue => self.go(Intent::InputAccept),
                Field::PaletteQuery => self.palette_run_selected(),
                Field::Token => {
                    let t = self.editor(Field::Token).value(cx).to_string();
                    self.go(Intent::GhSignInToken(t));
                }
                _ => {}
            },
            _ => {}
        }
        let _ = window;
    }

    pub(crate) fn can_commit(&self) -> bool {
        let st = self.ui.lock();
        (st.staged_count > 0 || st.amend) && st.conflicted_count == 0 && !st.busy && !st.commit_summary.is_empty()
    }

    pub(crate) fn palette_run_selected(&self) {
        let id = {
            let st = self.ui.lock();
            usize::try_from(st.palette_index).ok().and_then(|i| st.palette_items.get(i)).map(|i| i.id.to_string())
        };
        if let Some(id) = id {
            self.go(Intent::PaletteRun(id));
        }
    }

    // ───────────────────────────── splitter ─────────────────────────────

    pub(crate) fn splitter(&self, p: &Palette, which: Split, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let active = self.drag.is_some_and(|d| d.0 == which);
        let (accent, border) = (p.accent, p.border);
        div()
            .id(match which {
                Split::Changes => "split-changes",
                Split::History => "split-history",
            })
            .w(px(7.))
            .h_full()
            .flex_none()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .group("splitter")
            .child(
                div()
                    .h_full()
                    .w(px(if active { 2. } else { 1. }))
                    .bg(if active { accent } else { border })
                    .group_hover("splitter", move |s| s.w(px(2.)).bg(accent)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &gpui::MouseDownEvent, _, cx| {
                    this.drag = Some((which, f32::from(e.position.x), width));
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    fn on_drag_move(&mut self, e: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        let Some((which, x0, w0)) = self.drag else { return };
        if !e.dragging() {
            self.end_drag(cx);
            return;
        }
        let w = (w0 + f32::from(e.position.x) - x0).clamp(260.0, 720.0);
        self.ui.update(|st| match which {
            Split::Changes => st.changes_width = w,
            Split::History => st.history_width = w,
        });
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            self.go(Intent::PanelResized);
            cx.notify();
        }
    }

    // ───────────────────────────── chrome ─────────────────────────────

    fn sidebar(&self, p: &Palette, st: &AppState) -> AnyElement {
        let app = self.app.clone();
        let recents = st.recent.clone();
        div()
            .w(px(252.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .bg(p.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .p(px(14.))
                    .pb(px(12.))
                    .child(img(LOGO).size(px(26.)).flex_none())
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(FS_LG))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.fg)
                            .child("Gitust"),
                    )
                    .child(icon_button("palette", Ic::Command, "Command palette (Ctrl+P)", {
                        let app = app.clone();
                        move |_, _, _| app.dispatch(Intent::ShowDialog("palette".into()))
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .px(px(10.))
                    .child(button("open", "Open").icon(Ic::Folder).flex_1().on_click({
                        let app = app.clone();
                        move |_, _, _| app.dispatch(Intent::OpenRepoDialog)
                    }))
                    .child(button("clone", "Clone").icon(Ic::Download).flex_1().on_click({
                        let app = app.clone();
                        move |_, _, _| app.dispatch(Intent::ShowClone(String::new()))
                    })),
            )
            .child(div().pl(px(16.)).pt(px(18.)).pb(px(6.)).child(section_label(p, "REPOSITORIES")))
            .child(if recents.is_empty() {
                div()
                    .flex_1()
                    .p(px(16.))
                    .text_color(p.subtle)
                    .child("Repositories you open or clone appear here.")
                    .into_any_element()
            } else {
                div()
                    .id("recents")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(8.))
                    .children(recents.into_iter().enumerate().map(|(i, r)| self.repo_row(p, i, r)))
                    .into_any_element()
            })
            .child(hdivider(p))
            .child(
                div()
                    .id("account")
                    .h(px(56.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .pl(px(14.))
                    .pr(px(8.))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.hover))
                    .on_click({
                        let app = app.clone();
                        move |_, _, _| app.dispatch(Intent::Tab(3))
                    })
                    .child(
                        div()
                            .size(px(28.))
                            .flex_none()
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if st.gh_signed_in { p.brand.opacity(0.18) } else { p.surface_2 })
                            .child(icon(Ic::User, 15., if st.gh_signed_in { p.brand } else { p.muted })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.))
                            .child(
                                label(if st.gh_signed_in { st.gh_login.clone() } else { "Not signed in".into() })
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.fg),
                            )
                            .child(
                                label(if st.gh_signed_in { "GitHub" } else { "Connect GitHub (optional)" })
                                    .text_size(px(FS_XS))
                                    .text_color(p.subtle),
                            ),
                    )
                    .child(icon_button("settings", Ic::Settings, "Settings (Ctrl+,)", {
                        let app = app.clone();
                        move |_, _, cx| {
                            cx.stop_propagation();
                            app.dispatch(Intent::ShowDialog("settings".into()))
                        }
                    })),
            )
            .into_any_element()
    }

    fn repo_row(&self, p: &Palette, i: usize, r: super::state::RepoItem) -> AnyElement {
        let app = self.app.clone();
        let path = r.path.to_string();
        let group: SharedString = format!("repo-{i}").into();
        div()
            .id(("repo", i))
            .h(px(44.))
            .mb(px(2.))
            .flex()
            .items_center()
            .gap(px(9.))
            .pl(px(10.))
            .pr(px(6.))
            .rounded(px(6.))
            .cursor_pointer()
            .group(group.clone())
            .when(r.current, |d| d.bg(p.selected))
            .when(!r.current, |d| d.hover(|s| s.bg(p.hover)))
            .on_click({
                let (app, path) = (app.clone(), path.clone());
                move |_, _, _| app.dispatch(Intent::OpenRepo(path.clone()))
            })
            .child(icon(Ic::Repo, 15., if r.current { p.brand } else { p.muted }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        label(r.name.clone())
                            .text_color(if r.missing { p.subtle } else { p.fg })
                            .when(r.current, |d| d.font_weight(FontWeight::SEMIBOLD)),
                    )
                    .child(
                        label(if r.missing { "Not found on disk".into() } else { r.path.clone() })
                            .text_size(px(FS_XS))
                            .text_color(if r.missing { p.red } else { p.subtle }),
                    ),
            )
            .when(r.pinned, |d| {
                d.child(div().group_hover(group.clone(), |s| s.invisible()).child(icon(Ic::Pin, 12., p.subtle)))
            })
            .child(div().invisible().group_hover(group.clone(), |s| s.visible()).child(icon_button(
                ("remove-recent", i),
                Ic::Close,
                "Remove from list",
                {
                    let (app, path) = (app.clone(), path.clone());
                    move |_, _, cx| {
                        cx.stop_propagation();
                        app.dispatch(Intent::RemoveRecent(path.clone()))
                    }
                },
            )))
            .context_menu({
                let pinned = r.pinned;
                move |menu, _, _| {
                    let (a1, a2, a3) = (app.clone(), app.clone(), app.clone());
                    let (p1, p2, p3) = (path.clone(), path.clone(), path.clone());
                    menu.item(
                        PopupMenuItem::new("Open").on_click(move |_, _, _| a1.dispatch(Intent::OpenRepo(p1.clone()))),
                    )
                    .item(
                        PopupMenuItem::new(if pinned { "Unpin" } else { "Pin to top" })
                            .on_click(move |_, _, _| a2.dispatch(Intent::TogglePin(p2.clone()))),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("Remove from list")
                            .on_click(move |_, _, _| a3.dispatch(Intent::RemoveRecent(p3.clone()))),
                    )
                }
            })
            .into_any_element()
    }

    fn repo_header(&self, p: &Palette, st: &AppState) -> AnyElement {
        let app = self.app.clone();
        let tap = |intent: Intent| {
            let app = app.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, _: &mut App| app.dispatch(intent.clone())
        };
        let branch_text = format!(
            "{}{}",
            st.branch,
            if st.detached {
                " (detached HEAD)"
            } else if st.unborn {
                " (no commits yet)"
            } else {
                ""
            }
        );
        let checks_tone = match st.branch_pr_checks.as_str() {
            "failing" => p.red,
            "passing" => p.green,
            _ => p.yellow,
        };
        let has_remote = !st.remote.is_empty();
        let fetch_sub: SharedString = if !has_remote {
            "No remote".into()
        } else if !st.last_fetched.is_empty() {
            format!("Fetched {}", st.last_fetched).into()
        } else {
            st.remote.clone()
        };
        let pull_sub: SharedString = if !st.has_upstream {
            "No upstream".into()
        } else if st.behind > 0 {
            format!("{} incoming", st.behind).into()
        } else {
            "Up to date".into()
        };
        let push_sub: SharedString = if st.has_upstream {
            if st.ahead > 0 { format!("{} outgoing", st.ahead).into() } else { "Nothing to push".into() }
        } else if !has_remote {
            "No remote".into()
        } else {
            format!("to {}", st.remote).into()
        };
        div()
            .h(px(60.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(18.))
            .pr(px(10.))
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .flex_1()
                    .min_w(px(180.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                label(st.repo_name.clone())
                                    .text_size(px(FS_LG))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.fg),
                            )
                            .when(!st.repo_state.is_empty(), |d| d.child(chip(st.repo_state.clone(), p.yellow))),
                    )
                    .child(
                        div()
                            .id("branch-switch")
                            .h(px(18.))
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .min_w_0()
                            .cursor_pointer()
                            .group("branch")
                            .on_click(tap(Intent::ShowDialog("switch-branch".into())))
                            .child(icon(Ic::Branch, 13., p.brand))
                            .child(
                                label(branch_text)
                                    .font_family(p.mono.clone())
                                    .text_size(px(FS_SM))
                                    .text_color(p.muted)
                                    .group_hover("branch", |s| s.text_color(p.fg)),
                            )
                            .when(st.has_upstream && (st.ahead > 0 || st.behind > 0), |d| {
                                let mut t = String::new();
                                if st.ahead > 0 {
                                    t.push_str(&format!("↑{} ", st.ahead));
                                }
                                if st.behind > 0 {
                                    t.push_str(&format!("↓{}", st.behind));
                                }
                                d.child(
                                    div()
                                        .flex_none()
                                        .text_color(p.brand)
                                        .text_size(px(FS_SM))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t),
                                )
                            })
                            .when(st.has_upstream, |d| {
                                d.child(label(format!("→ {}", st.upstream)).text_size(px(FS_XS)).text_color(p.subtle))
                            })
                            .when(!st.branch_pr_label.is_empty(), |d| {
                                let text = if st.branch_pr_checks.is_empty() {
                                    st.branch_pr_label.to_string()
                                } else {
                                    format!("{} · checks {}", st.branch_pr_label, st.branch_pr_checks)
                                };
                                d.child(
                                    div()
                                        .id("branch-pr")
                                        .cursor_pointer()
                                        .on_click({
                                            let (app, url) = (app.clone(), st.branch_pr_url.to_string());
                                            move |_, _, cx| {
                                                cx.stop_propagation();
                                                app.dispatch(Intent::OpenUrl(url.clone()))
                                            }
                                        })
                                        .child(chip(text, checks_tone)),
                                )
                            })
                            .when(st.stash_count > 0, |d| {
                                d.child(
                                    div()
                                        .id("stash-chip")
                                        .cursor_pointer()
                                        .on_click({
                                            let app = app.clone();
                                            move |_, _, cx| {
                                                cx.stop_propagation();
                                                app.dispatch(Intent::ShowStashes)
                                            }
                                        })
                                        .child(chip(format!("{} stashed", st.stash_count), p.purple)),
                                )
                            }),
                    ),
            )
            .child(toolbar_button(
                p,
                "fetch",
                Ic::Fetch,
                "Fetch".into(),
                fetch_sub,
                0,
                false,
                has_remote && !st.busy,
                tap(Intent::Fetch),
            ))
            .child(toolbar_button(
                p,
                "pull",
                Ic::Pull,
                "Pull".into(),
                pull_sub,
                st.behind,
                st.behind > 0,
                st.has_upstream && !st.busy,
                tap(Intent::Pull),
            ))
            .child(toolbar_button(
                p,
                "push",
                Ic::Push,
                if st.has_upstream { "Push".into() } else { "Publish".into() },
                push_sub,
                st.ahead,
                st.ahead > 0 || (!st.has_upstream && has_remote),
                has_remote && !st.busy && !st.detached && !st.unborn,
                tap(Intent::Push),
            ))
            .child(div().w(px(1.)).h(px(28.)).mx(px(4.)).bg(p.border))
            .child(icon_button("terminal", Ic::Terminal, "Open in terminal (Ctrl+`)", tap(Intent::OpenTerminal)))
            .child(icon_button("explorer", Ic::Folder, "Show in file manager", tap(Intent::OpenInExplorer)))
            .when(!st.github_slug.is_empty(), |d| {
                d.child(icon_button("on-github", Ic::External, "Open on GitHub", tap(Intent::OpenOnGitHub))).child(
                    icon_button("create-pr", Ic::Pr, "Create pull request", tap(Intent::CreatePr))
                        .enabled(!st.detached && !st.unborn),
                )
            })
            .into_any_element()
    }

    fn trust_banner(&self, p: &Palette, st: &AppState) -> AnyElement {
        let app = self.app.clone();
        div()
            .px(px(10.))
            .pt(px(10.))
            .child(
                banner(
                    p,
                    format!(
                        "This repository's Git settings run programs on your computer ({}). Gitust won't run Git commands here until you review and trust it.",
                        st.untrusted_summary
                    ),
                    p.red,
                )
                .items_center()
                .child(button("review-trust", "Review…").on_click(move |_, _, _| app.dispatch(Intent::ReviewTrust))),
            )
            .into_any_element()
    }

    fn tabs_bar(&self, p: &Palette, st: &AppState) -> AnyElement {
        let app = self.app.clone();
        let go = |t: i32| {
            let app = app.clone();
            move |_: &gpui::ClickEvent, _: &mut Window, _: &mut App| app.dispatch(Intent::Tab(t))
        };
        div()
            .h(px(40.))
            .flex_none()
            .flex()
            .items_end()
            .px(px(10.))
            .border_b_1()
            .border_color(p.border)
            .child(tab_button(
                p,
                "tab-changes",
                "Changes",
                Ic::Changes,
                st.tab == 0,
                st.has_repo,
                st.staged_count + st.unstaged_count,
                go(0),
            ))
            .child(tab_button(p, "tab-history", "History", Ic::Clock, st.tab == 1, st.has_repo, 0, go(1)))
            .child(tab_button(p, "tab-branches", "Branches", Ic::Branch, st.tab == 2, st.has_repo, 0, go(2)))
            .child(tab_button(p, "tab-github", "GitHub", Ic::Cloud, st.tab == 3, true, 0, go(3)))
            .child(div().flex_1())
            .when(st.has_repo, |d| {
                d.child(div().h_full().flex().items_center().child(icon_button(
                    "refresh",
                    Ic::Fetch,
                    "Refresh (F5)",
                    {
                        let app = app.clone();
                        move |_, _, _| app.dispatch(Intent::Refresh)
                    },
                )))
            })
            .into_any_element()
    }

    fn status_bar(&self, p: &Palette, st: &AppState) -> AnyElement {
        let app = self.app.clone();
        div()
            .h(px(28.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .bg(p.surface)
            .border_t_1()
            .border_color(p.border)
            .text_size(px(FS_SM))
            .map(|d| {
                if st.busy {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(Spinner::new().with_size(px(14.)).color(p.accent))
                            .child(label(st.busy_text.clone()).flex_1().text_color(p.fg))
                            .when(st.busy_progress >= 0.0, |d| {
                                d.child(div().w(px(140.)).child(Progress::new("busy").value(st.busy_progress * 100.0)))
                            })
                            .when(st.busy_cancellable, |d| {
                                d.child(
                                    div()
                                        .id("cancel-op")
                                        .px(px(4.))
                                        .cursor_pointer()
                                        .text_color(p.accent)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .hover(|s| s.text_color(p.red))
                                        .on_click({
                                            let app = app.clone();
                                            move |_, _, _| app.dispatch(Intent::CancelOp)
                                        })
                                        .child("Cancel"),
                                )
                            }),
                    )
                } else {
                    let error = st.status_error;
                    d.child(
                        div()
                            .id("status")
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .when(error, |d| {
                                let app = app.clone();
                                d.cursor_pointer()
                                    .on_click(move |_, _, _| app.dispatch(Intent::ShowDialog("error".into())))
                                    .child(div().size(px(8.)).flex_none().rounded_full().bg(p.red))
                            })
                            .child(
                                label(if error {
                                    format!("{}  — click for details", st.status_text)
                                } else {
                                    st.status_text.to_string()
                                })
                                .text_color(if error { p.red } else { p.muted }),
                            ),
                    )
                }
            })
            .when(!st.update_version.is_empty(), |d| {
                let (app, url) = (app.clone(), st.update_url.to_string());
                d.child(
                    div()
                        .id("update")
                        .flex_none()
                        .px(px(4.))
                        .cursor_pointer()
                        .text_color(p.brand)
                        .font_weight(FontWeight::SEMIBOLD)
                        .hover(|s| s.text_color(p.fg))
                        .on_click(move |_, _, _| app.dispatch(Intent::OpenUrl(url.clone())))
                        .child(format!("Gitust {} is available", st.update_version)),
                )
            })
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().size(px(7.)).rounded_full().bg(if st.gh_signed_in { p.green } else { p.subtle }))
                    .child(div().text_color(p.subtle).child(if st.gh_signed_in {
                        format!("GitHub · {}", st.gh_login)
                    } else {
                        "GitHub · not connected".to_string()
                    })),
            )
            .into_any_element()
    }

    fn welcome(&self, p: &Palette) -> AnyElement {
        let app = self.app.clone();
        let shortcut = |keys: &'static str, what: &'static str| {
            div()
                .flex()
                .gap(px(12.))
                .text_size(px(FS_SM))
                .child(div().w(px(130.)).text_right().font_family(p.mono.clone()).text_color(p.muted).child(keys))
                .child(div().text_color(p.fg).child(what))
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(18.))
            .p(px(32.))
            .child(img(LOGO).size(px(72.)))
            .child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).text_color(p.fg).child("Welcome to Gitust"))
            .child(
                div()
                    .max_w(px(520.))
                    .text_center()
                    .text_color(p.muted)
                    .child("A fast, native Git & GitHub client. Open a local repository or clone one to get started."),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(Button::new("welcome-open").primary().label("Open repository").icon(Ic::Folder).on_click({
                        let app = app.clone();
                        move |_, _, _| app.dispatch(Intent::OpenRepoDialog)
                    }))
                    .child(Button::new("welcome-clone").label("Clone repository").icon(Ic::Download).on_click({
                        let app = app.clone();
                        move |_, _, _| app.dispatch(Intent::ShowClone(String::new()))
                    })),
            )
            .child(
                div()
                    .pt(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(shortcut("Ctrl+P", "Command palette"))
                    .child(shortcut("Ctrl+O", "Open repository"))
                    .child(shortcut("Ctrl+Shift+N", "Clone repository"))
                    .child(shortcut("Ctrl+1 … 4", "Switch tabs")),
            )
            .into_any_element()
    }
}

impl Focusable for MainView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.dialog_focus.clone()
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(cx).clone();
        let ui = self.ui.clone();
        let st = ui.lock();
        let tab = st.tab;
        let body: AnyElement = if !st.has_repo && tab != 3 {
            self.welcome(&p)
        } else {
            match tab {
                0 => self.changes_view(&p, &st, window, cx),
                1 => self.history_view(&p, &st, window, cx),
                2 => self.branches_view(&p, &st, cx),
                _ => self.github_view(&p, &st, cx),
            }
        };
        let dialog = (!st.dialog.is_empty()).then(|| self.dialog(&p, &st, window, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.fg)
            .text_size(px(FS))
            .key_context("Gitust")
            .capture_any_mouse_up(cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_drag(cx)))
            .on_mouse_move(cx.listener(Self::on_drag_move))
            .when_some(self.menu_bar.clone(), |d, bar| {
                d.child(div().flex_none().border_b_1().border_color(p.border).bg(p.surface).child(bar))
            })
            .child(
                div().flex_1().min_h_0().flex().child(self.sidebar(&p, &st)).child(vdivider(&p)).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .when(st.has_repo, |d| d.child(self.repo_header(&p, &st)))
                        .when(st.has_repo && !st.untrusted_summary.is_empty(), |d| d.child(self.trust_banner(&p, &st)))
                        .child(self.tabs_bar(&p, &st))
                        .child(div().flex_1().min_h_0().flex().flex_col().child(body)),
                ),
            )
            .child(self.status_bar(&p, &st))
            .when_some(dialog, |d, dlg| d.child(dlg))
    }
}

/// A row's keyboard handler: Up/Down step through a list.
pub(crate) fn arrow(e: &KeyDownEvent) -> Option<i32> {
    match e.keystroke.key.as_str() {
        "down" => Some(1),
        "up" => Some(-1),
        _ => None,
    }
}
